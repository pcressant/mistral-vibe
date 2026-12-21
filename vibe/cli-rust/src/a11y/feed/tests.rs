use serde_json::json;

use super::Feed;
use crate::transcript::Transcript;

fn say(transcript: &mut Transcript, id: &str, text: &str) {
    transcript.add(&json!({"entry": {
        "id": id,
        "type": "message",
        "role": "assistant",
        "content": [{"type": "text", "text": text}],
    }}));
}

#[test]
fn a_cleared_conversation_is_forgotten_once_the_next_one_starts() {
    let mut transcript = Transcript::default();
    let mut feed = Feed::default();
    say(&mut transcript, "a", "one");
    say(&mut transcript, "b", "two");
    assert_eq!(feed.collect(&transcript), ["Vibe: one", "Vibe: two"]);

    transcript.clear();
    assert!(feed.collect(&transcript).is_empty());
    // The empty transcript keeps what was read, for a `/clear` that fails.
    assert_eq!(feed.done.len(), 2);

    say(&mut transcript, "c", "three");
    assert_eq!(feed.collect(&transcript), ["Vibe: three"]);
    assert_eq!(feed.done.len(), 1);
}

#[test]
fn a_failed_clear_does_not_read_the_conversation_again() {
    let mut transcript = Transcript::default();
    let mut feed = Feed::default();
    say(&mut transcript, "a", "one");
    feed.collect(&transcript);

    let previous = transcript.snapshot();
    transcript.clear();
    feed.collect(&transcript);
    transcript.restore(previous);
    assert!(feed.collect(&transcript).is_empty());
}
