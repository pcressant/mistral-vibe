//! Opening accessible mode's session: initialize, ask about folder trust, start or resume.

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use tokio::sync::mpsc::UnboundedReceiver;

use super::lines::{bell, say, say_inline, Input};
use super::render;
use crate::cli::{StartModel, StartupResume};
use crate::server::{
    method, AgentConfig, Client, ClientCapabilities, ClientInfo, InitializeParams,
    SessionStartParams, CALLBACK_KINDS, HISTORY_LIMIT,
};
use crate::startup::{continue_params, resume_params};

pub async fn initialize(client: &Client) -> Result<()> {
    let init = InitializeParams {
        client_info: ClientInfo {
            name: "vibe_accessible".into(),
            entrypoint: Some("cli".into()),
            version: env!("CARGO_PKG_VERSION").into(),
            title: Some("Vibe CLI (accessible mode)".into()),
            terminal_emulator: crate::terminal_detect::detect().into(),
        },
        capabilities: ClientCapabilities {
            callback_kinds: CALLBACK_KINDS.iter().map(|k| (*k).into()).collect(),
            ..Default::default()
        },
    };
    client
        .request(method::INITIALIZE, serde_json::to_value(&init)?)
        .await?;
    client
        .notify(method::INITIALIZED, json!({}))
        .await
        .context("initialized")
}

/// Ask once whether to trust a folder whose project config would otherwise be ignored.
pub async fn resolve_trust(
    client: &Client,
    cwd: &str,
    input: &mut UnboundedReceiver<Input>,
) -> Result<()> {
    let status = client
        .request(method::WORKSPACE_TRUST_STATUS, json!({ "cwd": cwd }))
        .await?;
    let Some(details) = status.get("details").filter(|d| !d.is_null()) else {
        return Ok(());
    };
    let folder = details["cwd"].as_str().unwrap_or(cwd);
    let files: Vec<&str> = ["detectedFiles", "repoDetectedFiles"]
        .iter()
        .filter_map(|key| details[key].as_array())
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    say(&format!("Folder trust: {folder} is not trusted."));
    if !files.is_empty() {
        say(&format!(
            "It contains project configuration: {}",
            files.join(", ")
        ));
    }
    let repo = details["repoRoot"].as_str();
    say("  1. Trust this folder");
    if let Some(repo) = repo {
        say(&format!("  2. Trust the whole repository {repo}"));
    }
    say("  0. Do not trust (project configuration is ignored)");
    bell();
    let decision = loop {
        say_inline("Answer with a number: ");
        let Some(Input::Line(line)) = input.recv().await else {
            bail!("input closed");
        };
        match (line.trim(), repo) {
            ("1", _) => break "trust_cwd",
            ("2", Some(_)) => break "trust_repo",
            ("0", _) => break "decline",
            _ => say("Not a valid answer."),
        }
    };
    let params = json!({ "decision": decision, "cwd": folder, "sessionId": null });
    client
        .request(method::WORKSPACE_TRUST_DECISION, params)
        .await?;
    Ok(())
}

/// Open the session the flags ask for; return its id.
pub async fn open(
    client: &Client,
    config: AgentConfig,
    start: StartModel,
    resume: StartupResume,
    input: &mut UnboundedReceiver<Input>,
) -> Result<String> {
    let (lifecycle, params) = match resume {
        StartupResume::None => {
            let params = SessionStartParams {
                agent_config: config,
                history_limit: HISTORY_LIMIT,
                session_only: start.model.is_some() || start.thinking.is_some(),
                model: start.model,
                reasoning_effort: start.thinking,
                kind: None,
            };
            (method::SESSION_START, serde_json::to_value(&params)?)
        }
        StartupResume::Continue => (method::SESSION_CONTINUE, continue_params(&config)),
        StartupResume::ById(id) => (method::SESSION_RESUME, resume_params(&id, &config)),
        StartupResume::Picker => {
            let id = pick_session(client, input).await?;
            (method::SESSION_RESUME, resume_params(&id, &config))
        }
    };
    let result = client
        .request_err(lifecycle, params)
        .await
        .map_err(|error| anyhow::anyhow!(error.message))?;
    let state = &result["state"];
    let id = state
        .pointer("/session/id")
        .and_then(Value::as_str)
        .context("the server did not name the session")?;
    if lifecycle != method::SESSION_START {
        let title = state.pointer("/session/title").and_then(Value::as_str);
        say(&format!("Resumed session: {}", title.unwrap_or(id)));
        render::replay(&state["history"]);
    }
    Ok(id.to_owned())
}

/// The saved sessions as a numbered list; the user picks one.
async fn pick_session(client: &Client, input: &mut UnboundedReceiver<Input>) -> Result<String> {
    let list = client
        .request(method::SESSION_LIST, json!({ "limit": 20 }))
        .await?;
    let sessions: Vec<&Value> = list["items"].as_array().into_iter().flatten().collect();
    if sessions.is_empty() {
        bail!("there is no saved session to resume");
    }
    say("Saved sessions, most recent first:");
    for (i, session) in sessions.iter().enumerate() {
        let title = session["title"].as_str().filter(|t| !t.is_empty());
        let preview = session["preview"].as_str().unwrap_or_default();
        let cwd = session["cwd"].as_str().unwrap_or_default();
        say(&format!(
            "  {}. {} ({cwd})",
            i + 1,
            title.unwrap_or(preview)
        ));
    }
    loop {
        say_inline("Session number to resume: ");
        let Some(Input::Line(line)) = input.recv().await else {
            bail!("input closed");
        };
        let pick = line
            .trim()
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1));
        match pick
            .and_then(|i| sessions.get(i))
            .and_then(|s| s["id"].as_str())
        {
            Some(id) => return Ok(id.to_owned()),
            None => say("Not a valid number."),
        }
    }
}
