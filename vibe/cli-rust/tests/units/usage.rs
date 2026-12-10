//! The `/usage` body: session cost, context window and monthly allowance.

use vibe_rs::commands::simple::usage_text;
use vibe_rs::server::SessionStats;
use vibe_rs::ui::footer_gauge::Usage;

fn stats() -> SessionStats {
    SessionStats {
        session_prompt_tokens: 1_234_567,
        session_completion_tokens: 89_012,
        ..Default::default()
    }
}

#[test]
fn usage_text_names_session_context_and_allowance() {
    let text = usage_text(
        &stats(),
        (123_456, 200_000),
        false,
        Some(Usage {
            percent: 41.6,
            payg: false,
        }),
    );
    assert!(
        text.contains(
            "1.23M _(1,234,567)_ prompt + 89k _(89,012)_ completion = 1.32M _(1,323,579)_ tokens"
        ),
        "{text}"
    );
    assert!(text.contains("Context window**: 123k/200k (61%)"), "{text}");
    assert!(text.contains("Monthly allowance**: 42% used"), "{text}");
}

#[test]
fn usage_text_marks_pay_as_you_go_past_the_allowance() {
    let text = usage_text(
        &stats(),
        (0, 200_000),
        true,
        Some(Usage {
            percent: 130.0,
            payg: true,
        }),
    );
    assert!(text.contains("Context window**: –/200k"), "{text}");
    assert!(
        text.contains("130% used; past 100% is billed as pay-as-you-go"),
        "{text}"
    );
}

#[test]
fn usage_text_falls_back_without_a_budget_or_a_window() {
    let text = usage_text(&stats(), (0, 0), false, None);
    assert!(text.contains("Context window**: unknown"), "{text}");
    assert!(
        text.contains("Monthly allowance**: not available for this key or plan"),
        "{text}"
    );
}
