use std::{fmt, fs, os::unix::fs::PermissionsExt, path::Path};

use serde::Deserialize;

pub const MIN_PASSWORD_CHARS: usize = 16;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub bot_token: String,
    pub admin_id: i64,
    pub password: String,
}

#[derive(Debug)]
pub struct ConfigError(String);

impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    pub fn load_from(path: &Path) -> Result<Self, ConfigError> {
        let metadata = fs::metadata(path)
            .map_err(|error| ConfigError(format!("cannot read {}: {error}", path.display())))?;
        if !metadata.is_file() {
            return Err(ConfigError(format!(
                "{} is not a regular file",
                path.display()
            )));
        }
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err(ConfigError(format!(
                "{} must not be accessible by group or others",
                path.display()
            )));
        }

        let contents = fs::read_to_string(path)
            .map_err(|error| ConfigError(format!("cannot read {}: {error}", path.display())))?;
        Self::parse(&contents)
    }

    pub fn parse(contents: &str) -> Result<Self, ConfigError> {
        let mut config: Self = serde_json::from_str(contents)
            .map_err(|_| ConfigError("config is not valid JSON".to_string()))?;
        config.bot_token = config.bot_token.trim().to_string();

        if config.bot_token.is_empty() || config.bot_token.chars().any(char::is_whitespace) {
            return Err(ConfigError(
                "bot_token is empty or contains whitespace".to_string(),
            ));
        }
        if config.admin_id <= 0 {
            return Err(ConfigError("admin_id must be positive".to_string()));
        }
        if config.password.chars().count() < MIN_PASSWORD_CHARS {
            return Err(ConfigError(format!(
                "password must be at least {MIN_PASSWORD_CHARS} characters"
            )));
        }

        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        sync::atomic::{AtomicU64, Ordering},
    };

    use super::*;

    const VALID: &str = r#"{
        "bot_token": "123:placeholder",
        "admin_id": 12345678,
        "password": "0123456789abcdef"
    }"#;

    #[test]
    fn valid_config_parses() {
        let config = Config::parse(VALID).unwrap();
        assert_eq!(config.admin_id, 12345678);
        assert_eq!(config.password, "0123456789abcdef");
    }

    #[test]
    fn invalid_fields_are_rejected() {
        for (field, replacement) in [
            ("bot_token", "\"   \""),
            ("admin_id", "0"),
            ("password", "\"short\""),
        ] {
            let invalid = VALID.replace(
                match field {
                    "bot_token" => "\"123:placeholder\"",
                    "admin_id" => "12345678",
                    _ => "\"0123456789abcdef\"",
                },
                replacement,
            );
            assert!(Config::parse(&invalid).is_err(), "{field} must be rejected");
        }
    }

    #[test]
    fn config_file_must_not_be_group_or_world_accessible() {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "aw-devops-bot-config-{}-{}.json",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::write(&path, VALID).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();

        assert!(Config::load_from(&path).is_err());

        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        assert!(Config::load_from(&path).is_ok());
        fs::remove_file(&path).unwrap();
    }
}
