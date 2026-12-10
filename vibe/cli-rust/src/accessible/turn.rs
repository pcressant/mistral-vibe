//! One turn: send the message, write what happens as lines, answer prompts, end with a bell.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{bail, Result};
use serde_json::{json, Value};
use tokio::sync::mpsc::{Receiver, UnboundedReceiver};

use super::callbacks;
use super::lines::{bell, say, spoke_since_last_check, Input};
use super::render::Renderer;
use crate::server::signal::ShutdownSignal;
use crate::server::{
    method, notification, server_method, Client, ContentBlock, Notification, PublicTurn,
    TurnStartParams,
};

const PROGRESS_EVERY: Duration = Duration::from_secs(20);

/// What the turn loop reads from.
pub struct Io<'a> {
    pub client: &'a Arc<Client>,
    pub session_id: &'a str,
    pub notifications: &'a mut Receiver<Notification>,
    pub input: &'a mut UnboundedReceiver<Input>,
    pub signals: &'a mut ShutdownSignal,
    pub queue: &'a mut VecDeque<String>,
}

/// Run one turn to its end; `Ok(false)` when the user left during it.
pub async fn run(io: &mut Io<'_>, message: &str) -> Result<bool> {
    let params = TurnStartParams {
        idempotency_key: None,
        session_id: io.session_id.to_owned(),
        message: vec![ContentBlock::Text {
            text: message.to_owned(),
        }],
        injected: false,
        client_user_message_id: None,
        auto_title: None,
        user_display_content: None,
        mention_stats: None,
    };
    let response = io
        .client
        .request(method::TURN_START, serde_json::to_value(&params)?)
        .await?;
    let turn_id = crate::headless::turn_id_from(&response)?;
    let started = crate::clock::now();
    let mut renderer = Renderer::new(io.session_id);
    let mut interrupted = false;
    let mut input_open = true;
    let mut progress = crate::clock::interval_real(PROGRESS_EVERY);
    progress.tick().await;
    say("Working...");
    spoke_since_last_check();
    loop {
        tokio::select! {
            received = io.notifications.recv() => {
                let Some(received) = received else { bail!("the app server closed") };
                let params = &received.params;
                match received.method.as_str() {
                    notification::HISTORY_ENTRY_ADDED => renderer.added(params),
                    notification::HISTORY_ENTRY_UPDATED => renderer.updated(params),
                    server_method::CALLBACK_CALL => {
                        if !callbacks::answer(io.client, io.session_id, params, io.input).await {
                            interrupt(io, &turn_id).await;
                            return Ok(false);
                        }
                    }
                    notification::TURN_COMPLETED if is_turn(params, &turn_id) => {
                        let tools = renderer.tool_calls;
                        renderer.end_turn();
                        finish(params, started, tools, interrupted);
                        return Ok(input_open);
                    }
                    notification::SERVER_DISCONNECTED => bail!("the app server closed"),
                    _ => {}
                }
            }
            line = io.input.recv(), if input_open => match line {
                Some(Input::Line(line)) if line.trim() == "/stop" => {
                    interrupted = true;
                    say("Interrupting...");
                    interrupt(io, &turn_id).await;
                }
                Some(Input::Line(line)) if line.trim().is_empty() => {}
                Some(Input::Line(line)) => {
                    io.queue.push_back(line);
                    say("Queued for after this turn.");
                }
                // Piped input may end before the turn: let the turn finish, then leave.
                None | Some(Input::Eof) => input_open = false,
            },
            kind = io.signals.wait() => {
                interrupt(io, &turn_id).await;
                if kind.is_external_termination() {
                    return Ok(false);
                }
                interrupted = true;
                say("Interrupting...");
            }
            _ = progress.tick() => {
                if !spoke_since_last_check() {
                    say(&format!("Still working ({} s).", crate::clock::since(started).as_secs()));
                    spoke_since_last_check();
                }
            }
        }
    }
}

fn is_turn(params: &Value, turn_id: &str) -> bool {
    params.pointer("/turn/id").and_then(Value::as_str) == Some(turn_id)
}

/// The end-of-turn line, then the bell: Vibe waits for the user.
fn finish(params: &Value, started: crate::clock::UiInstant, tools: usize, interrupted: bool) {
    let turn = PublicTurn::read(params);
    let seconds = crate::clock::since(started).as_secs();
    if let Some(answer) = turn.hook_answer() {
        say(&format!("Vibe: {answer}"));
    }
    let tools = match tools {
        1 => ", 1 tool call".to_owned(),
        n if n > 1 => format!(", {n} tool calls"),
        _ => String::new(),
    };
    if turn.status() == Some("failed") {
        let error = turn.error_message().unwrap_or("unknown error");
        say(&format!("Turn failed ({seconds} s): {error}"));
    } else if interrupted {
        say(&format!("Turn interrupted ({seconds} s{tools})."));
    } else {
        say(&format!("Turn finished ({seconds} s{tools})."));
    }
    bell();
}

async fn interrupt(io: &Io<'_>, turn_id: &str) {
    let params = json!({ "sessionId": io.session_id, "expectedTurnId": turn_id });
    if let Err(error) = io.client.request(method::TURN_INTERRUPT, params).await {
        tracing::warn!("accessible turn interrupt failed: {error:#}");
    }
}
