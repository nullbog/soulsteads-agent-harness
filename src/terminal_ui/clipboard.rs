use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use std::io::{self, Write};

/// Called only from an explicitly submitted local terminal command, never
/// from a model event, saved journal data, paste event, or tool result.
pub(super) fn send(answer: &str, code: bool) -> Result<(), String> {
    let bytes = if code {
        last_code_block(answer).ok_or("The latest answer has no code block.")?
    } else {
        answer.to_owned()
    };
    let frame = frame(&bytes)
        .ok_or("That answer is too large for terminal clipboard copy (8 KiB limit).")?;
    let mut tty = io::stderr().lock();
    write!(tty, "{frame}")
        .and_then(|()| tty.flush())
        .map_err(|_| "Could not send the clipboard copy to the terminal.".into())
}

fn frame(text: &str) -> Option<String> {
    if text.len() > 8 * 1024 {
        return None;
    }
    // OSC 52 write only, never queries the clipboard. Payload is encoded, so
    // answer text cannot terminate the sequence or inject another command.
    Some(format!(
        "\x1b]52;c;{}\x1b\\",
        soulsteads_harness::image::base64_encode(text.as_bytes())
    ))
}

fn last_code_block(markdown: &str) -> Option<String> {
    let mut buf = None;
    let mut last = None;
    for event in Parser::new(markdown) {
        match event {
            Event::Start(Tag::CodeBlock(_)) => buf = Some(String::new()),
            Event::Text(text) => {
                if let Some(buf) = buf.as_mut() {
                    buf.push_str(&text);
                }
            }
            Event::End(TagEnd::CodeBlock) => {
                last = buf.take();
            }
            _ => {}
        }
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipboard_frame_never_contains_raw_answer_controls() {
        let text = "a\x1b\\\x07b";
        let frame = frame(text).unwrap();
        assert!(!frame.contains(text));
        assert_eq!(frame.matches('\x1b').count(), 2);
        assert_eq!(frame, "\x1b]52;c;YRtcB2I=\x1b\\");
    }
    #[test]
    fn copy_code_preserves_content_but_not_markdown_fences() {
        assert_eq!(
            last_code_block("```sh\nfirst\n```\n\n```sh\n  echo a_b\n```").as_deref(),
            Some("  echo a_b\n")
        );
        assert_eq!(last_code_block("Inline `x` only."), None);
    }
}
