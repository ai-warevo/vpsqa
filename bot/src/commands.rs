#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Start,
    Help,
    Login(Option<String>),
    Lock,
}

/// Only these four commands are reserved; everything else is either a shell
/// command (when unlocked) or a password attempt (when locked).
pub fn parse(text: &str) -> Option<Command> {
    let token_end = text.find(char::is_whitespace).unwrap_or(text.len());
    let (token, rest) = text.split_at(token_end);
    let name = token.strip_prefix('/')?;
    let name = name.split_once('@').map_or(name, |(name, _)| name);

    match name {
        "start" => Some(Command::Start),
        "help" => Some(Command::Help),
        "lock" => Some(Command::Lock),
        "login" => {
            let password = rest.trim_start();
            Some(Command::Login(
                (!password.is_empty()).then(|| password.to_string()),
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserved_commands_are_recognized() {
        assert_eq!(parse("/start"), Some(Command::Start));
        assert_eq!(parse("/help"), Some(Command::Help));
        assert_eq!(parse("/lock"), Some(Command::Lock));
        assert_eq!(parse("/login"), Some(Command::Login(None)));
        assert_eq!(
            parse("/login correct horse battery"),
            Some(Command::Login(Some("correct horse battery".to_string())))
        );
    }

    #[test]
    fn bot_suffix_and_plain_commands() {
        assert_eq!(parse("/start@aw_devops_bot"), Some(Command::Start));
        assert_eq!(
            parse("/login@aw_devops_bot secret"),
            Some(Command::Login(Some("secret".to_string())))
        );
    }

    #[test]
    fn everything_else_is_not_reserved() {
        assert_eq!(parse("/status"), None);
        assert_eq!(parse("/start extra"), Some(Command::Start));
        assert_eq!(parse("ls -la"), None);
        assert_eq!(parse(""), None);
        assert_eq!(parse(" /start"), None);
        assert_eq!(parse("/started"), None);
    }
}
