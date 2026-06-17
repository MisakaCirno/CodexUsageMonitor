use crate::settings;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CredentialStatus {
    Valid,
    Expired,
    NotFound,
    ParseError,
    Unsupported,
}

#[derive(Debug)]
pub(crate) struct CodexCredentials {
    pub access_token: Option<String>,
    pub account_id: Option<String>,
    pub auth_path: PathBuf,
    pub auth_mode: Option<String>,
    pub last_refresh: Option<String>,
    pub status: CredentialStatus,
    pub message: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CodexAuthJson {
    auth_mode: Option<String>,
    tokens: Option<CodexTokens>,
    last_refresh: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CodexTokens {
    access_token: Option<String>,
    account_id: Option<String>,
}

pub(crate) fn settings_error_credentials(error: String) -> CodexCredentials {
    CodexCredentials {
        access_token: None,
        account_id: None,
        auth_path: settings::default_codex_auth_path(),
        auth_mode: None,
        last_refresh: None,
        status: CredentialStatus::ParseError,
        message: Some(format!("Failed to load settings: {error}")),
    }
}

pub(crate) fn read_codex_credentials(app_settings: &settings::AppSettings) -> CodexCredentials {
    let auth_path = settings::resolve_codex_auth_path(app_settings);
    let base = |status, message| CodexCredentials {
        access_token: None,
        account_id: None,
        auth_path: auth_path.clone(),
        auth_mode: None,
        last_refresh: None,
        status,
        message,
    };

    if !auth_path.exists() {
        return base(
            CredentialStatus::NotFound,
            Some(
                "Codex auth.json was not found. Run `codex login` with ChatGPT OAuth first."
                    .to_string(),
            ),
        );
    }

    let content = match fs::read_to_string(&auth_path) {
        Ok(content) => content,
        Err(error) => {
            return base(
                CredentialStatus::ParseError,
                Some(format!("Failed to read Codex auth.json: {error}")),
            );
        }
    };

    parse_codex_credentials_json(&auth_path, &content)
}

pub(crate) fn credential_status_key(status: CredentialStatus) -> &'static str {
    match status {
        CredentialStatus::Valid => "valid",
        CredentialStatus::Expired => "expired",
        CredentialStatus::NotFound => "not_found",
        CredentialStatus::ParseError => "parse_error",
        CredentialStatus::Unsupported => "unsupported",
    }
}

fn parse_codex_credentials_json(auth_path: &Path, content: &str) -> CodexCredentials {
    let parsed: CodexAuthJson = match serde_json::from_str(content) {
        Ok(parsed) => parsed,
        Err(error) => {
            return CodexCredentials {
                access_token: None,
                account_id: None,
                auth_path: auth_path.to_path_buf(),
                auth_mode: None,
                last_refresh: None,
                status: CredentialStatus::ParseError,
                message: Some(format!("Failed to parse Codex auth.json: {error}")),
            };
        }
    };

    let auth_mode = parsed.auth_mode;
    let last_refresh = parsed.last_refresh;

    if auth_mode.as_deref() != Some("chatgpt") {
        return CodexCredentials {
            access_token: None,
            account_id: None,
            auth_path: auth_path.to_path_buf(),
            auth_mode,
            last_refresh,
            status: CredentialStatus::Unsupported,
            message: Some("Codex is not using ChatGPT OAuth mode.".to_string()),
        };
    }

    let tokens = match parsed.tokens {
        Some(tokens) => tokens,
        None => {
            return CodexCredentials {
                access_token: None,
                account_id: None,
                auth_path: auth_path.to_path_buf(),
                auth_mode,
                last_refresh,
                status: CredentialStatus::ParseError,
                message: Some("Codex auth.json has no tokens object.".to_string()),
            };
        }
    };

    let access_token = match tokens.access_token {
        Some(token) if !token.is_empty() => token,
        _ => {
            return CodexCredentials {
                access_token: None,
                account_id: tokens.account_id,
                auth_path: auth_path.to_path_buf(),
                auth_mode,
                last_refresh,
                status: CredentialStatus::ParseError,
                message: Some("Codex OAuth access_token is missing.".to_string()),
            };
        }
    };

    CodexCredentials {
        access_token: Some(access_token),
        account_id: tokens.account_id,
        auth_path: auth_path.to_path_buf(),
        auth_mode,
        last_refresh,
        status: CredentialStatus::Valid,
        message: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chatgpt_oauth_credentials_without_returning_token() {
        let path = PathBuf::from("auth.json");
        let parsed = parse_codex_credentials_json(
            &path,
            r#"{
              "auth_mode": "chatgpt",
              "last_refresh": "2026-06-17T00:00:00Z",
              "tokens": {
                "access_token": "secret-token",
                "account_id": "acct_123"
              }
            }"#,
        );

        assert_eq!(parsed.status, CredentialStatus::Valid);
        assert_eq!(parsed.access_token.as_deref(), Some("secret-token"));
        assert_eq!(parsed.account_id.as_deref(), Some("acct_123"));
        assert_eq!(parsed.auth_mode.as_deref(), Some("chatgpt"));
    }

    #[test]
    fn rejects_api_key_mode() {
        let path = PathBuf::from("auth.json");
        let parsed = parse_codex_credentials_json(
            &path,
            r#"{
              "auth_mode": "api_key",
              "tokens": {
                "access_token": "secret-token"
              }
            }"#,
        );

        assert_eq!(parsed.status, CredentialStatus::Unsupported);
        assert!(parsed.access_token.is_none());
    }
}
