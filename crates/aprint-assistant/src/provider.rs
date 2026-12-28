//! Provider codes stored in preferences. The discriminant is never written.

/// One LLM vendor the studio can call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Off,
    OpenAi,
    Anthropic,
    Gemini,
    Mistral,
    Ollama,
    Cursor,
    OpenAiCompat,
}

impl Provider {
    pub const ALL: [Provider; 8] = [
        Provider::Off,
        Provider::OpenAi,
        Provider::Anthropic,
        Provider::Gemini,
        Provider::Mistral,
        Provider::Ollama,
        Provider::Cursor,
        Provider::OpenAiCompat,
    ];

    pub const CODES: [&'static str; 8] = [
        "off",
        "openai",
        "anthropic",
        "gemini",
        "mistral",
        "ollama",
        "cursor",
        "openai_compat",
    ];

    pub fn code(self) -> &'static str {
        match self {
            Provider::Off => "off",
            Provider::OpenAi => "openai",
            Provider::Anthropic => "anthropic",
            Provider::Gemini => "gemini",
            Provider::Mistral => "mistral",
            Provider::Ollama => "ollama",
            Provider::Cursor => "cursor",
            Provider::OpenAiCompat => "openai_compat",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "off" => Some(Provider::Off),
            "openai" => Some(Provider::OpenAi),
            "anthropic" => Some(Provider::Anthropic),
            "gemini" => Some(Provider::Gemini),
            "mistral" => Some(Provider::Mistral),
            "ollama" => Some(Provider::Ollama),
            "cursor" => Some(Provider::Cursor),
            "openai_compat" => Some(Provider::OpenAiCompat),
            _ => None,
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Provider::Off | Provider::OpenAiCompat => "",
            Provider::Cursor => "grok-4.7",
            Provider::OpenAi => "gpt-4.1",
            Provider::Anthropic => "claude-sonnet-4-20250514",
            Provider::Gemini => "gemini-2.5-pro",
            Provider::Mistral => "mistral-large-latest",
            Provider::Ollama => "llama3.2",
        }
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            Provider::Off => "",
            Provider::OpenAi => "https://api.openai.com/v1",
            Provider::Anthropic => "https://api.anthropic.com",
            Provider::Gemini => "https://generativelanguage.googleapis.com/v1beta",
            Provider::Mistral => "https://api.mistral.ai/v1",
            Provider::Ollama => "http://127.0.0.1:11434/v1",
            Provider::Cursor => "https://api.grok.com/v1",
            Provider::OpenAiCompat => "",
        }
    }

    pub fn needs_key(self) -> bool {
        !matches!(self, Provider::Off | Provider::Ollama)
    }

    pub fn needs_base_url(self) -> bool {
        matches!(
            self,
            Provider::Ollama | Provider::Cursor | Provider::OpenAiCompat
        )
    }

    pub fn is_openai_compat(self) -> bool {
        matches!(
            self,
            Provider::OpenAi | Provider::Mistral | Provider::Ollama | Provider::OpenAiCompat
        )
    }

    /// URL the studio should call. Cursor's old Cloud Agents address becomes
    /// the OpenAI-compatible Grok endpoint.
    pub fn resolved_base_url(self, stored: &str) -> String {
        let stored = stored.trim().trim_end_matches('/');
        if self == Provider::Cursor
            && (stored.is_empty()
                || stored.eq_ignore_ascii_case("https://api.cursor.com")
                || stored.eq_ignore_ascii_case("https://api.cursor.com/v1"))
        {
            return self.default_base_url().to_string();
        }
        if stored.is_empty() {
            self.default_base_url().to_string()
        } else {
            stored.to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Provider;

    #[test]
    fn codes_roundtrip() {
        for provider in Provider::ALL {
            assert_eq!(Provider::from_code(provider.code()), Some(provider));
        }
        assert_eq!(Provider::CODES.len(), Provider::ALL.len());
        assert!(Provider::from_code("claude").is_none());
        assert_eq!(
            Provider::Cursor.default_base_url(),
            "https://api.grok.com/v1"
        );
        assert_eq!(Provider::Cursor.default_model(), "grok-4.7");
        assert_eq!(
            Provider::Cursor.resolved_base_url("https://api.cursor.com"),
            "https://api.grok.com/v1"
        );
    }
}
