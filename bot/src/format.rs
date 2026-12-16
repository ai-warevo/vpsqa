use std::time::Duration;

use crate::shell::{RunStatus, ShellResult};

pub const MAX_TEXT_UNITS: usize = 3500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    Text(String),
    Document {
        filename: String,
        caption: String,
        bytes: Vec<u8>,
    },
}

pub fn render(result: &ShellResult, message_id: i32) -> Reply {
    let header = status_line(&result.status, result.duration);
    let text = std::str::from_utf8(&result.output).ok().and_then(|output| {
        if output
            .chars()
            .any(|character| character.is_control() && !matches!(character, '\n' | '\r' | '\t'))
        {
            return None;
        }

        let text = if output.is_empty() {
            header.clone()
        } else {
            format!("{header}\n\n{output}")
        };
        (text.encode_utf16().count() <= MAX_TEXT_UNITS).then_some(text)
    });

    match text {
        Some(text) => Reply::Text(text),
        None => Reply::Document {
            filename: format!("command-{message_id}.log"),
            caption: header,
            bytes: result.output.clone(),
        },
    }
}

pub fn status_line(status: &RunStatus, duration: Duration) -> String {
    let status = match status {
        RunStatus::Exit(code) => format!("exit {code}"),
        RunStatus::Signal(signal) => format!("signal {signal}"),
        RunStatus::Timeout => "timeout".to_string(),
        RunStatus::OutputLimit => "output limit (truncated)".to_string(),
        RunStatus::SpawnFailed => "spawn failed".to_string(),
    };
    format!("{status} · {:.1}s", duration.as_secs_f64())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(status: RunStatus, duration: Duration, output: impl Into<Vec<u8>>) -> ShellResult {
        ShellResult {
            status,
            duration,
            output: output.into(),
        }
    }

    fn header(status: RunStatus, duration: Duration) -> String {
        status_line(&status, duration)
    }

    #[test]
    fn empty_output_is_a_short_text_with_status() {
        let duration = Duration::from_millis(1200);
        let reply = render(&result(RunStatus::Exit(0), duration, Vec::new()), 42);
        assert_eq!(reply, Reply::Text("exit 0 · 1.2s".to_string()));
    }

    #[test]
    fn status_labels_cover_every_result() {
        let duration = Duration::from_millis(500);
        assert_eq!(status_line(&RunStatus::Exit(3), duration), "exit 3 · 0.5s");
        assert_eq!(
            status_line(&RunStatus::Signal(9), duration),
            "signal 9 · 0.5s"
        );
        assert_eq!(status_line(&RunStatus::Timeout, duration), "timeout · 0.5s");
        assert_eq!(
            status_line(&RunStatus::OutputLimit, duration),
            "output limit (truncated) · 0.5s"
        );
        assert_eq!(
            status_line(&RunStatus::SpawnFailed, duration),
            "spawn failed · 0.5s"
        );
    }

    #[test]
    fn exact_text_limit_includes_header_and_separator() {
        let duration = Duration::from_secs(1);
        let status = RunStatus::Exit(0);
        let header = header(status, duration);
        let prefix = format!("{header}\n\n");
        let room = MAX_TEXT_UNITS - prefix.encode_utf16().count();

        let fits = result(status, duration, "a".repeat(room));
        assert!(
            matches!(render(&fits, 1), Reply::Text(text) if text.encode_utf16().count() == MAX_TEXT_UNITS)
        );

        let too_long = result(status, duration, "a".repeat(room + 1));
        assert!(
            matches!(render(&too_long, 7), Reply::Document { filename, .. } if filename == "command-7.log")
        );
    }

    #[test]
    fn invalid_utf8_and_control_characters_go_to_a_file() {
        let duration = Duration::from_secs(1);
        let invalid = result(RunStatus::Exit(0), duration, vec![0xff, 0xfe]);
        assert!(matches!(render(&invalid, 2), Reply::Document { .. }));

        let nul = result(RunStatus::Exit(0), duration, b"a\0b".to_vec());
        assert!(matches!(render(&nul, 3), Reply::Document { .. }));

        let allowed = result(RunStatus::Exit(0), duration, b"a\n\r\tb".to_vec());
        assert!(matches!(render(&allowed, 4), Reply::Text(_)));
    }

    #[test]
    fn output_limit_marks_truncation_in_caption() {
        let duration = Duration::from_secs(2);
        let reply = render(
            &result(
                RunStatus::OutputLimit,
                duration,
                vec![b'a'; MAX_TEXT_UNITS + 1],
            ),
            9,
        );
        let Reply::Document {
            filename,
            caption,
            bytes,
        } = reply
        else {
            panic!("expected a document");
        };
        assert_eq!(filename, "command-9.log");
        assert_eq!(caption, "output limit (truncated) · 2.0s");
        assert_eq!(bytes.len(), MAX_TEXT_UNITS + 1);
    }
}
