//! Tool approvals and agent questions as numbered plain-text prompts.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::Value;
use tokio::sync::mpsc::UnboundedReceiver;

use super::details;
use super::lines::{bell, say, say_inline, Input};
use crate::approval;
use crate::server::{
    method, ApprovalCallback, ApprovalDecision, CallbackAddress, CallbackOutput, Client,
    UserAnswer, UserQuestion, UserQuestionRequest, UserQuestionResult,
};

/// Ask the user about one `callback/call`, then answer it. Returns false at end of input.
pub async fn answer(
    client: &Arc<Client>,
    session_id: &str,
    params: &Value,
    input: &mut UnboundedReceiver<Input>,
) -> bool {
    let Some(raw) = params.get("callback") else {
        return true;
    };
    let Some(address) = CallbackAddress::parse(raw) else {
        return true;
    };
    // Lines typed before the prompt was shown must never answer it.
    let mut dropped = 0;
    while input.try_recv().is_ok() {
        dropped += 1;
    }
    if dropped > 0 {
        say(&format!(
            "Ignored {dropped} line(s) typed before this prompt."
        ));
    }
    let output = match raw.pointer("/detail/kind").and_then(Value::as_str) {
        Some("approval") => match ApprovalCallback::deserialize(raw) {
            Ok(callback) => approval(&callback, input).await,
            Err(_) => return true,
        },
        Some("user_input") => {
            let request = raw
                .pointer("/detail/request")
                .cloned()
                .and_then(|r| serde_json::from_value::<UserQuestionRequest>(r).ok());
            match request {
                Some(request) => questions(&request, input).await,
                None => return true,
            }
        }
        _ => return true,
    };
    let Some(output) = output else {
        return false;
    };
    if let Some(params) = address.result_params(Some(session_id), &output) {
        if let Err(error) = client.request(method::CALLBACK_RESULT, params).await {
            say(&format!("Error: could not send the answer: {error:#}"));
        }
    }
    true
}

async fn read(input: &mut UnboundedReceiver<Input>) -> Option<String> {
    match input.recv().await {
        Some(Input::Line(line)) => Some(line.trim().to_owned()),
        _ => None,
    }
}

async fn approval(
    callback: &ApprovalCallback,
    input: &mut UnboundedReceiver<Input>,
) -> Option<CallbackOutput> {
    let effect = &callback.detail.effect;
    let title = Some(effect.display.status_text.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&effect.tool_name);
    say("");
    say(&format!("Approval needed: {title}"));
    details::print(effect);
    let permissions: Vec<&str> = callback
        .detail
        .required_permissions
        .iter()
        .map(|p| p.label.as_str())
        .filter(|label| !label.is_empty())
        .collect();
    if !permissions.is_empty() {
        say(&format!("Permissions: {}", permissions.join(", ")));
    }
    let choices = approval::options(&callback.detail);
    say("Choices:");
    for (i, choice) in choices.iter().enumerate() {
        say(&format!("  {}. {}", i + 1, choice.label));
    }
    bell();
    loop {
        say_inline("Answer with a number, y to allow once, or n and an optional reason to deny: ");
        let line = read(input).await?;
        let (word, reason) = line.split_once(' ').unwrap_or((&line, ""));
        let pick = match word.to_lowercase().as_str() {
            "y" | "yes" => choices.iter().find(|c| c.label.starts_with("Allow once")),
            "n" | "no" => choices.iter().find(|c| c.label == "Deny"),
            number => number
                .parse::<usize>()
                .ok()
                .and_then(|n| n.checked_sub(1))
                .and_then(|i| choices.get(i)),
        };
        let Some(pick) = pick else {
            say("Not a valid answer.");
            continue;
        };
        say(&format!("Answered: {}", pick.label));
        return Some(CallbackOutput::Approval {
            decision: ApprovalDecision {
                kind: pick.decision,
            },
            feedback: Some(reason.trim().to_owned()).filter(|r| !r.is_empty()),
        });
    }
}

async fn questions(
    request: &UserQuestionRequest,
    input: &mut UnboundedReceiver<Input>,
) -> Option<CallbackOutput> {
    let mut answers = Vec::new();
    bell();
    for question in &request.questions {
        match ask(question, input).await? {
            Some(answer) => answers.push(answer),
            None => {
                say("Question cancelled.");
                let result = UserQuestionResult {
                    answers: Vec::new(),
                    cancelled: true,
                };
                return Some(CallbackOutput::UserInput { result });
            }
        }
    }
    if let Some(note) = &request.footer_note {
        say(note);
    }
    let result = UserQuestionResult {
        answers,
        cancelled: false,
    };
    Some(CallbackOutput::UserInput { result })
}

/// One question; `Some(None)` when the user cancels, `None` at end of input.
async fn ask(
    question: &UserQuestion,
    input: &mut UnboundedReceiver<Input>,
) -> Option<Option<UserAnswer>> {
    say("");
    say(&format!("Question from Vibe: {}", question.question));
    if !question.context.is_empty() {
        say(&question.context);
    }
    for (i, option) in question.options.iter().enumerate() {
        let recommended = if option.recommended {
            " (recommended)"
        } else {
            ""
        };
        let description = match option.description.as_str() {
            "" => String::new(),
            text => format!(": {text}"),
        };
        say(&format!(
            "  {}. {}{recommended}{description}",
            i + 1,
            option.label
        ));
    }
    let how = match (question.multi_select, question.hide_other) {
        (true, true) => "numbers separated by commas",
        (true, false) => "numbers separated by commas, or your own text",
        (false, true) => "a number",
        (false, false) => "a number, or your own text",
    };
    loop {
        say_inline(&format!("Answer with {how}, or /cancel: "));
        let line = read(input).await?;
        if line == "/cancel" {
            return Some(None);
        }
        let picks: Option<Vec<&str>> = line
            .split(',')
            .map(|part| {
                let index = part.trim().parse::<usize>().ok()?.checked_sub(1)?;
                question.options.get(index).map(|o| o.label.as_str())
            })
            .collect();
        let answer = match picks {
            Some(picks) if !picks.is_empty() && (question.multi_select || picks.len() == 1) => {
                (picks.join(", "), false)
            }
            _ if !question.hide_other && !line.is_empty() => (line.clone(), true),
            _ => {
                say("Not a valid answer.");
                continue;
            }
        };
        say(&format!("Answered: {}", answer.0));
        return Some(Some(UserAnswer {
            question: question.question.clone(),
            answer: answer.0,
            is_other: answer.1,
        }));
    }
}
