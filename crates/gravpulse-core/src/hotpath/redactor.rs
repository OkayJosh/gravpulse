/// Result of pre-write deterministic secret and PII redaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactionResult {
    pub text: String,
    pub redacted_count: usize,
}

const KNOWN_SECRET_PREFIXES: &[(&str, &str)] = &[
    ("sk-ant-", "[REDACTED_ANTHROPIC_KEY]"),
    ("sk-proj-", "[REDACTED_OPENAI_KEY]"),
    ("sk-live-", "[REDACTED_SECRET_KEY]"),
    ("sk-test-", "[REDACTED_SECRET_KEY]"),
    ("sk-", "[REDACTED_API_KEY]"),
    ("ghp_", "[REDACTED_GH_TOKEN]"),
    ("gho_", "[REDACTED_GH_TOKEN]"),
    ("ghu_", "[REDACTED_GH_TOKEN]"),
    ("github_pat_", "[REDACTED_GH_PAT]"),
    ("AKIA", "[REDACTED_AWS_KEY]"),
    ("ASIA", "[REDACTED_AWS_KEY]"),
    ("AIza", "[REDACTED_GOOGLE_KEY]"),
    ("xoxb-", "[REDACTED_SLACK_TOKEN]"),
    ("xoxp-", "[REDACTED_SLACK_TOKEN]"),
    ("xoxa-", "[REDACTED_SLACK_TOKEN]"),
    ("eyJ", "[REDACTED_JWT]"),
];

const SENSITIVE_ENV_KEYS: &[&str] = &[
    "API_KEY",
    "SECRET",
    "TOKEN",
    "PASSWORD",
    "PASSWD",
    "PRIVATE_KEY",
    "ACCESS_KEY",
    "AUTH",
    "CREDENTIAL",
    "DATABASE_URL",
    "POSTGRES_URL",
    "REDIS_URL",
    "MONGO_URI",
];

/// Computes Shannon entropy (bits per character) for an ASCII/UTF-8 token.
pub fn shannon_entropy(s: &str) -> f64 {
    if s.is_empty() {
        return 0.0;
    }
    let mut counts = [0u32; 256];
    let bytes = s.as_bytes();
    for &b in bytes {
        counts[b as usize] += 1;
    }
    let len = bytes.len() as f64;
    let mut entropy = 0.0;
    for &c in &counts {
        if c > 0 {
            let p = c as f64 / len;
            entropy -= p * p.log2();
        }
    }
    entropy
}

fn is_sensitive_key(key: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    SENSITIVE_ENV_KEYS.iter().any(|k| upper.contains(k))
}

fn looks_like_url_with_creds(token: &str) -> Option<String> {
    let scheme_end = token.find("://")?;
    let rest = &token[scheme_end + 3..];
    let at_pos = rest.find('@')?;
    let creds = &rest[..at_pos];
    if creds.is_empty() || creds.contains('/') {
        return None;
    }
    let scheme = &token[..scheme_end];
    let after_at = &rest[at_pos + 1..];
    let host_end = after_at
        .find(['/', '?', ':'])
        .unwrap_or(after_at.len());
    let tail = &after_at[host_end..];
    Some(format!("{scheme}://[REDACTED_CREDS]@[REDACTED_HOST]{tail}"))
}

fn looks_like_high_entropy_secret(token: &str) -> bool {
    if token.len() < 24 {
        return false;
    }
    // Skip file paths, flags, and normal slash-delimited identifiers.
    if token.contains('/') || token.starts_with("--") || token.contains(' ') {
        return false;
    }
    let has_upper = token.bytes().any(|b| b.is_ascii_uppercase());
    let has_lower = token.bytes().any(|b| b.is_ascii_lowercase());
    let has_digit = token.bytes().any(|b| b.is_ascii_digit());
    let char_classes = (has_upper as u8) + (has_lower as u8) + (has_digit as u8);
    char_classes >= 2 && shannon_entropy(token) > 4.5
}

fn redact_single_value(raw: &str, count: &mut usize) -> String {
    let trimmed = raw.trim_matches(|c| c == '"' || c == '\'' || c == ',' || c == ';');
    let prefix_len = raw.find(trimmed).unwrap_or(0);
    let suffix_start = prefix_len + trimmed.len();
    let prefix = &raw[..prefix_len];
    let suffix = &raw[suffix_start..];

    if trimmed.is_empty() {
        return raw.to_string();
    }

    if let Some(redacted_uri) = looks_like_url_with_creds(trimmed) {
        *count += 1;
        return format!("{prefix}{redacted_uri}{suffix}");
    }

    for (secret_prefix, placeholder) in KNOWN_SECRET_PREFIXES {
        if trimmed.starts_with(secret_prefix) && trimmed.len() >= secret_prefix.len() + 8 {
            *count += 1;
            return format!("{prefix}{placeholder}{suffix}");
        }
    }

    if looks_like_high_entropy_secret(trimmed) {
        *count += 1;
        return format!("{prefix}[REDACTED_HIGH_ENTROPY]{suffix}");
    }

    raw.to_string()
}

/// Deterministically scrubs API keys, bearer tokens, credential URIs, sensitive env values,
/// private key blocks, and high-entropy opaque secrets (>4.5 bits) before persistence.
pub fn redact_secrets(input: &str) -> RedactionResult {
    if input.is_empty() {
        return RedactionResult {
            text: String::new(),
            redacted_count: 0,
        };
    }

    let mut count = 0usize;

    // Redact PEM private key blocks immediately.
    if input.contains("BEGIN") && input.contains("PRIVATE KEY") {
        count += 1;
        return RedactionResult {
            text: "[REDACTED_PRIVATE_KEY_BLOCK]".to_string(),
            redacted_count: count,
        };
    }

    let mut out = String::with_capacity(input.len());
    let mut prev_was_bearer = false;
    let mut idx = 0;
    let bytes = input.as_bytes();

    while idx < bytes.len() {
        // Preserve whitespace (including newlines and indentation) verbatim so multiline bash scripts stay valid.
        let ws_start = idx;
        while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        if idx > ws_start {
            out.push_str(&input[ws_start..idx]);
        }
        if idx >= bytes.len() {
            break;
        }

        let tok_start = idx;
        while idx < bytes.len() && !bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        let token = &input[tok_start..idx];

        if prev_was_bearer {
            prev_was_bearer = false;
            count += 1;
            out.push_str("[REDACTED_BEARER_TOKEN]");
            continue;
        }

        if token.eq_ignore_ascii_case("Bearer") || token.eq_ignore_ascii_case("Basic") {
            prev_was_bearer = true;
            out.push_str(token);
            continue;
        }

        // Check KEY=VALUE assignments (e.g. OPENAI_API_KEY=sk-... or --token=abc123)
        if let Some(eq_idx) = token.find('=') {
            let key = &token[..eq_idx];
            let val = &token[eq_idx + 1..];
            if !val.is_empty()
                && !val.starts_with('$')
                && !val.starts_with('<')
                && is_sensitive_key(key)
            {
                count += 1;
                out.push_str(key);
                out.push_str("=[REDACTED]");
                continue;
            }
            let redacted_val = redact_single_value(val, &mut count);
            out.push_str(key);
            out.push('=');
            out.push_str(&redacted_val);
            continue;
        }

        out.push_str(&redact_single_value(token, &mut count));
    }

    RedactionResult {
        text: out,
        redacted_count: count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_known_provider_keys_and_bearer_tokens() {
        let cmd = "curl -H 'Authorization: Bearer mySuperSecretToken987654' -H 'x-api-key: sk-ant-api03-1234567890abcdef1234567890' https://api.example.com/v1";
        let res = redact_secrets(cmd);
        assert!(!res.text.contains("mySuperSecretToken987654"));
        assert!(!res.text.contains("sk-ant-api03"));
        assert!(res.redacted_count >= 2);
    }

    #[test]
    fn redacts_database_connection_uris_and_env_assignments() {
        let cmd = "DATABASE_URL=postgres://admin:p4ssw0rd@prod-db.internal:5432/app psql postgres://user:secret@10.0.1.5:5432/main";
        let res = redact_secrets(cmd);
        assert!(!res.text.contains("p4ssw0rd"));
        assert!(!res.text.contains("secret"));
        assert!(!res.text.contains("10.0.1.5"));
        assert!(res.text.contains("DATABASE_URL=[REDACTED]"));
        assert!(res.text.contains("[REDACTED_CREDS]@[REDACTED_HOST]"));
        assert_eq!(res.redacted_count, 2);
    }

    #[test]
    fn redacts_high_entropy_unknown_tokens_but_preserves_paths() {
        let cmd = "python3 /home/user/projects/gravpulse/scripts/check_migrations.py --key aB9xK2mP7qR4vW8zN1cT6yL3jH5fD0";
        let res = redact_secrets(cmd);
        assert!(res.text.contains("/home/user/projects/gravpulse/scripts/check_migrations.py"));
        assert!(!res.text.contains("aB9xK2mP7qR4vW8zN1cT6yL3jH5fD0"));
        assert_eq!(res.redacted_count, 1);
    }

    #[test]
    fn preserves_env_var_references_without_false_positives() {
        let cmd = "psql \"$DATABASE_URL\" -c \"SELECT 1\"";
        let res = redact_secrets(cmd);
        assert_eq!(res.redacted_count, 0);
        assert_eq!(res.text, cmd);
    }
}
