//! Accessible mode: a linear, append-only conversation for screen readers and braille displays.

mod callbacks;
mod commands;
mod details;
mod lines;
mod render;
mod session;
mod turn;

use std::collections::VecDeque;
use std::process::ExitCode;
use std::sync::Arc;

use anyhow::{bail, Result};

use crate::cli::{StartModel, StartupResume};
use crate::server::{
    notification, server_method, signal, AgentConfig, Client, Connect, Connected, Connection,
    Launch, Notification,
};
use commands::Command;
use lines::{say, say_inline, Input};

pub const ENV_VAR: &str = "VIBE_ACCESSIBLE";

/// Everything the interactive flags resolved to.
pub struct Options {
    pub source: &'static str,
    pub cwd: String,
    pub launch: Launch,
    pub agent_config: AgentConfig,
    pub start_model: StartModel,
    pub resume: StartupResume,
    pub initial_prompt: Option<String>,
}

/// Where accessible mode was turned on, or `None` when it is off.
pub fn source(flag: bool) -> Option<&'static str> {
    if flag {
        return Some("--accessible");
    }
    let value = std::env::var(ENV_VAR).unwrap_or_default();
    let off = matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "" | "0" | "false" | "no" | "off"
    );
    (!off).then_some(ENV_VAR)
}

pub async fn run(options: Options) -> ExitCode {
    say(&format!("Accessible mode: on (from {})", options.source));
    let mut input = lines::spawn();
    let Connected {
        client,
        connection,
        mut notifications,
    } = match Connect::Spawn(options.launch.clone()).connect().await {
        Ok(connected) => connected,
        Err(error) => {
            say(&format!("Error: could not start the app server: {error:#}"));
            return ExitCode::from(1);
        }
    };
    let client = Arc::new(client);
    let result = converse(&client, &mut notifications, &mut input, options).await;
    let code = match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            say(&format!("Error: {error:#}"));
            ExitCode::from(1)
        }
    };
    client.close_stdin().await;
    if let Connection::Process(child) = connection {
        child.wait_with_grace().await;
    }
    say("Bye.");
    code
}

async fn converse(
    client: &Arc<Client>,
    notifications: &mut tokio::sync::mpsc::Receiver<Notification>,
    input: &mut tokio::sync::mpsc::UnboundedReceiver<Input>,
    options: Options,
) -> Result<()> {
    let mut signals = signal::install()?;
    session::initialize(client).await?;
    if !options.agent_config.trust_workspace {
        session::resolve_trust(client, &options.cwd, input).await?;
    }
    let session_id = session::open(
        client,
        options.agent_config,
        options.start_model,
        options.resume,
        input,
    )
    .await?;
    client.set_active_session(&session_id).await;
    say("Ready. Type a message, or /help for commands. Ctrl+D leaves.");
    let mut queue: VecDeque<String> = options.initial_prompt.into_iter().collect();
    let mut prompt_shown = false;
    loop {
        let message = match queue.pop_front() {
            Some(message) => message,
            None => {
                if !prompt_shown {
                    say_inline("> ");
                    prompt_shown = true;
                }
                tokio::select! {
                    line = input.recv() => match line {
                        Some(Input::Line(line)) => line,
                        _ => return Ok(()),
                    },
                    kind = signals.wait() => {
                        if kind.is_external_termination() {
                            return Ok(());
                        }
                        say("");
                        say("Type /quit or press Ctrl+D to leave.");
                        prompt_shown = false;
                        continue;
                    }
                    received = notifications.recv() => {
                        idle_notification(client, &session_id, received, input).await?;
                        continue;
                    }
                }
            }
        };
        prompt_shown = false;
        let message = message.trim();
        if message.is_empty() {
            continue;
        }
        if message.starts_with('/') {
            match commands::run(message, client, &session_id, &options.cwd).await {
                Command::Quit => return Ok(()),
                Command::Handled => continue,
                Command::Message if message == "/stop" => {
                    say("No turn is running.");
                    continue;
                }
                Command::Message => {}
            }
        }
        let mut io = turn::Io {
            client,
            session_id: &session_id,
            notifications,
            input,
            signals: &mut signals,
            queue: &mut queue,
        };
        if !turn::run(&mut io, message).await? {
            return Ok(());
        }
    }
}

/// A notification while no turn runs: a prompt still needs its answer, the rest is history.
async fn idle_notification(
    client: &Arc<Client>,
    session_id: &str,
    received: Option<Notification>,
    input: &mut tokio::sync::mpsc::UnboundedReceiver<Input>,
) -> Result<()> {
    let Some(received) = received else {
        bail!("the app server closed");
    };
    match received.method.as_str() {
        server_method::CALLBACK_CALL => {
            callbacks::answer(client, session_id, &received.params, input).await;
        }
        notification::SERVER_DISCONNECTED => bail!("the app server closed"),
        _ => {}
    }
    Ok(())
}
