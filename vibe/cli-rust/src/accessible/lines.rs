//! Line input for accessible mode: the terminal's own cooked line editing, read off-thread.

use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::sync::mpsc;

/// What the user typed: a full message (continuations joined), or end of input.
pub enum Input {
    Line(String),
    Eof,
}

/// Read stdin lines on a plain thread, so the event loop never blocks on the terminal.
pub fn spawn() -> mpsc::UnboundedReceiver<Input> {
    let (tx, rx) = mpsc::unbounded_channel();
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        let mut lines = stdin.lock().lines();
        loop {
            let Some(Ok(first)) = lines.next() else {
                let _ = tx.send(Input::Eof);
                return;
            };
            let message = match first.trim() {
                "\"\"\"" => read_block(&mut lines),
                _ => read_continued(first, &mut lines),
            };
            if tx.send(Input::Line(message)).is_err() {
                return;
            }
        }
    });
    rx
}

/// A trailing backslash continues the message on the next line.
fn read_continued(
    first: String,
    lines: &mut impl Iterator<Item = std::io::Result<String>>,
) -> String {
    let mut message = first;
    while message.ends_with('\\') {
        message.pop();
        message.push('\n');
        say_inline("... ");
        match lines.next() {
            Some(Ok(next)) => message.push_str(&next),
            _ => break,
        }
    }
    message
}

/// Lines between two `"""` lines form one message.
fn read_block(lines: &mut impl Iterator<Item = std::io::Result<String>>) -> String {
    let mut block = Vec::new();
    loop {
        say_inline("... ");
        match lines.next() {
            Some(Ok(line)) if line.trim() == "\"\"\"" => break,
            Some(Ok(line)) => block.push(line),
            _ => break,
        }
    }
    block.join("\n")
}

/// Whether anything was written since the last progress check.
static SPOKE: AtomicBool = AtomicBool::new(false);

/// Whether output was written since the last call; resets the flag.
pub fn spoke_since_last_check() -> bool {
    SPOKE.swap(false, Ordering::Relaxed)
}

/// Write a line to stdout and flush, so the screen reader hears it at once.
pub fn say(text: &str) {
    SPOKE.store(true, Ordering::Relaxed);
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{text}");
    let _ = out.flush();
}

/// Write without a newline: prompts the user answers on the same line.
pub fn say_inline(text: &str) {
    let mut out = std::io::stdout().lock();
    let _ = write!(out, "{text}");
    let _ = out.flush();
}

/// Ring the terminal bell: Vibe waits for the user.
pub fn bell() {
    say_inline("\x07");
}
