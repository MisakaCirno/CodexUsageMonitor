#[derive(Debug, Clone, Copy)]
pub struct EndpointDefinition {
    pub key: &'static str,
    pub method: HttpMethod,
    pub url: &'static str,
    pub auth_required: bool,
    pub timeout_seconds: u64,
    pub parser: ParserDefinition,
    pub purpose: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct ParserDefinition {
    pub name: &'static str,
    pub version: u16,
}

#[derive(Debug, Clone, Copy)]
pub enum HttpMethod {
    Get,
    JsonRpc,
}

impl HttpMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::JsonRpc => "JSON-RPC",
        }
    }
}

pub const WHAM_USAGE: EndpointDefinition = EndpointDefinition {
    key: "wham_usage",
    method: HttpMethod::Get,
    url: "https://chatgpt.com/backend-api/wham/usage",
    auth_required: true,
    timeout_seconds: 20,
    parser: ParserDefinition {
        name: "wham_usage",
        version: 2,
    },
    purpose: "Quota windows, reset timing, and usage percentage.",
};

pub const DAILY_WORKSPACE_USAGE: EndpointDefinition = EndpointDefinition {
    key: "daily_workspace_usage",
    method: HttpMethod::Get,
    url: "https://chatgpt.com/backend-api/wham/analytics/daily-workspace-usage-counts",
    auth_required: true,
    timeout_seconds: 20,
    parser: ParserDefinition {
        name: "daily_workspace_usage",
        version: 1,
    },
    purpose: "Daily workspace totals, client breakdown, and model activity.",
};

pub const RATE_LIMIT_RESET_CREDITS: EndpointDefinition = EndpointDefinition {
    key: "rate_limit_reset_credits",
    method: HttpMethod::Get,
    url: "https://chatgpt.com/backend-api/wham/rate-limit-reset-credits",
    auth_required: true,
    timeout_seconds: 20,
    parser: ParserDefinition {
        name: "rate_limit_reset_credits",
        version: 1,
    },
    purpose: "Reset-card count, status, grant time, and expiry time.",
};

pub const APP_SERVER_RATE_LIMITS: EndpointDefinition = EndpointDefinition {
    key: "app_server_rate_limits",
    method: HttpMethod::JsonRpc,
    url: "app-server://account/rateLimits/read",
    auth_required: false,
    timeout_seconds: 8,
    parser: ParserDefinition {
        name: "app_server_rate_limits",
        version: 1,
    },
    purpose: "Quota windows selected through the Codex app-server protocol.",
};

pub const APP_SERVER_RATE_LIMIT_RESET_CREDITS: EndpointDefinition = EndpointDefinition {
    key: "app_server_rate_limit_reset_credits",
    method: HttpMethod::JsonRpc,
    url: "app-server://account/rateLimits/read#reset-credits",
    auth_required: false,
    timeout_seconds: 8,
    parser: ParserDefinition {
        name: "app_server_rate_limit_reset_credits",
        version: 1,
    },
    purpose: "Earned reset-credit availability returned with app-server quota data.",
};

pub const CORE_ENDPOINTS: [EndpointDefinition; 2] = [WHAM_USAGE, DAILY_WORKSPACE_USAGE];
const ALL_ENDPOINTS: [EndpointDefinition; 5] = [
    WHAM_USAGE,
    DAILY_WORKSPACE_USAGE,
    RATE_LIMIT_RESET_CREDITS,
    APP_SERVER_RATE_LIMITS,
    APP_SERVER_RATE_LIMIT_RESET_CREDITS,
];

pub fn core_endpoints() -> &'static [EndpointDefinition] {
    &CORE_ENDPOINTS
}

pub fn endpoint_by_key(key: &str) -> Option<&'static EndpointDefinition> {
    ALL_ENDPOINTS.iter().find(|endpoint| endpoint.key == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_endpoints_have_stable_keys_and_parser_versions() {
        let endpoints = core_endpoints();

        assert_eq!(endpoints.len(), 2);
        assert_eq!(endpoints[0].key, "wham_usage");
        assert_eq!(endpoints[0].parser.name, "wham_usage");
        assert_eq!(endpoints[0].parser.version, 2);
        assert_eq!(endpoints[1].key, "daily_workspace_usage");
        assert_eq!(endpoints[1].parser.name, "daily_workspace_usage");
        assert_eq!(endpoints[1].parser.version, 1);
        assert_eq!(RATE_LIMIT_RESET_CREDITS.key, "rate_limit_reset_credits");
        assert_eq!(
            RATE_LIMIT_RESET_CREDITS.parser.name,
            "rate_limit_reset_credits"
        );
        assert_eq!(RATE_LIMIT_RESET_CREDITS.parser.version, 1);
        assert_eq!(APP_SERVER_RATE_LIMITS.method.as_str(), "JSON-RPC");
        assert_eq!(APP_SERVER_RATE_LIMITS.parser.version, 1);
    }

    #[test]
    fn finds_endpoint_by_key() {
        assert_eq!(
            endpoint_by_key("wham_usage").map(|endpoint| endpoint.url),
            Some(WHAM_USAGE.url)
        );
        assert_eq!(
            endpoint_by_key("rate_limit_reset_credits").map(|endpoint| endpoint.url),
            Some(RATE_LIMIT_RESET_CREDITS.url)
        );
        assert_eq!(
            endpoint_by_key("app_server_rate_limits").map(|endpoint| endpoint.url),
            Some(APP_SERVER_RATE_LIMITS.url)
        );
        assert!(endpoint_by_key("unknown").is_none());
    }
}
