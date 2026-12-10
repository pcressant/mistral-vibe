//! Slash commands that print text instead of opening overlays.

use serde_json::{json, Value};

use super::lines::say;
use crate::config_write::{pick_ops, Scope};
use crate::server::{method, Client, RuntimeSnapshot};

pub enum Command {
    Quit,
    Handled,
    /// Not a command this mode knows: send the text as a message.
    Message,
}

const HELP: &str = "Accessible mode commands:
  /help              this list
  /model             list the models, numbered
  /model NUMBER      switch to that model (or /model ALIAS)
  /status            the session, model and folder
  /stop              interrupt the running turn (Ctrl+C does too)
  /quit or /exit     leave Vibe (Ctrl+D does too)
Multi-line messages: end a line with a backslash, or put the message between two lines of three double quotes.
Any other text, including other slash commands such as skills, is sent to Vibe.";

pub async fn run(line: &str, client: &Client, session_id: &str, cwd: &str) -> Command {
    let (name, arg) = line.split_once(' ').unwrap_or((line, ""));
    match name {
        "/quit" | "/exit" => Command::Quit,
        "/help" => {
            say(HELP);
            Command::Handled
        }
        "/status" => {
            let runtime = read_runtime(client, session_id).await;
            let model = active_model(&runtime).unwrap_or_else(|| "unknown".to_owned());
            say(&format!("Session: {session_id}"));
            say(&format!("Model: {model}"));
            say(&format!("Folder: {cwd}"));
            Command::Handled
        }
        "/model" => {
            model(client, session_id, arg.trim()).await;
            Command::Handled
        }
        _ => Command::Message,
    }
}

async fn read_runtime(client: &Client, session_id: &str) -> Value {
    client
        .request(method::RUNTIME_READ, json!({ "sessionId": session_id }))
        .await
        .unwrap_or_default()
}

fn active_model(runtime: &Value) -> Option<String> {
    let config = RuntimeSnapshot::config(runtime)?;
    let model = config.active_model?;
    Some(model.display_name.unwrap_or(model.alias))
}

async fn model(client: &Client, session_id: &str, arg: &str) {
    let runtime = read_runtime(client, session_id).await;
    let Some(config) = RuntimeSnapshot::config(&runtime) else {
        say("Error: could not read the models.");
        return;
    };
    let current = config.active_model.map(|m| m.alias).unwrap_or_default();
    let models: Vec<_> = config
        .models
        .into_iter()
        .filter(|m| m.requires.is_none())
        .collect();
    if arg.is_empty() {
        say("Models:");
        for (i, model) in models.iter().enumerate() {
            let name = model.display_name.as_deref().unwrap_or(&model.alias);
            let mark = if model.alias == current {
                ", current"
            } else {
                ""
            };
            say(&format!("  {}. {name} ({}{mark})", i + 1, model.alias));
        }
        say("Type /model and a number to switch.");
        return;
    }
    let by_number = arg.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
    let pick = match by_number {
        Some(i) => models.get(i),
        None => models.iter().find(|m| m.alias == arg),
    };
    let Some(pick) = pick else {
        say(&format!("No model {arg}. Type /model to list them."));
        return;
    };
    let picks = vec![json!({ "modelAlias": pick.alias })];
    let ops = pick_ops("/active_model", &pick.alias, Scope::Saved);
    let reason = "app-server config update";
    match crate::model_enforcement::write(client, session_id, picks, ops, reason).await {
        Ok(answer) if crate::config_write::is_parked(&answer) => {
            say(&format!(
                "Model {} applies after the running turn.",
                pick.alias
            ));
        }
        Ok(_) => say(&format!("Model: {}", pick.alias)),
        Err(stopped) => say(&format!("Error: {}", stopped.error)),
    }
}
