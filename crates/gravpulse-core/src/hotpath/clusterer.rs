use std::collections::{BTreeMap, BTreeSet};

use crate::hotpath::entities::{HotPathCluster, ToolInvocation, ToolKind};

/// Normalizes a redacted shell command into a parameterized template and extracts
/// placeholder parameter names.
pub fn normalize_shell_command(cmd: &str) -> (String, Vec<String>) {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return (String::new(), Vec::new());
    }

    // Strip leading `cd <dir> && ` wrapper so identical commands run from different directories cluster together.
    let stripped = if let Some(rest) = trimmed.strip_prefix("cd ") {
        if let Some(idx) = rest.find("&&") {
            rest[idx + 2..].trim()
        } else {
            trimmed
        }
    } else {
        trimmed
    };

    let mut out = Vec::new();
    let mut params = BTreeSet::new();

    for token in stripped.split_whitespace() {
        let clean = token.trim_matches(|c| c == '"' || c == '\'' || c == ';' || c == ',');
        if clean.starts_with("http://") || clean.starts_with("https://") {
            out.push("<URL>".to_string());
            params.insert("URL".to_string());
        } else if clean.contains("://") && clean.contains("[REDACTED") {
            out.push("<DB_URL>".to_string());
            params.insert("DATABASE_URL".to_string());
        } else if clean.starts_with('$') && clean.len() > 1 {
            let var_name = clean
                .trim_matches(|c| c == '$' || c == '{' || c == '}');
            if !var_name.is_empty() {
                params.insert(var_name.to_string());
            }
            out.push(token.to_string());
        } else if is_hex_or_uuid(clean) {
            out.push("<ID>".to_string());
            params.insert("ID".to_string());
        } else if !clean.is_empty() && clean.chars().all(|c| c.is_ascii_digit()) && clean.len() >= 2 {
            out.push("<NUM>".to_string());
            params.insert("NUM".to_string());
        } else if clean.starts_with('/') && clean.matches('/').count() >= 3 {
            let file_hint = clean.rsplit('/').next().unwrap_or("path");
            if file_hint.contains('.') {
                out.push(format!("<PATH>/{file_hint}"));
            } else {
                out.push("<PATH>".to_string());
            }
            params.insert("TARGET_PATH".to_string());
        } else {
            out.push(token.to_string());
        }
    }

    (out.join(" "), params.into_iter().collect())
}

fn is_hex_or_uuid(token: &str) -> bool {
    let clean = token.trim_matches(|c| c == '"' || c == '\'' || c == ',');
    if clean.len() < 8 {
        return false;
    }
    let hex_only = clean.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-');
    let has_digit = clean.bytes().any(|b| b.is_ascii_digit());
    let has_alpha = clean
        .bytes()
        .any(|b| matches!(b, b'a'..=b'f' | b'A'..=b'F'));
    hex_only && has_digit && has_alpha
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// Computes a 64-bit SimHash over normalized token 1-grams and 2-grams.
pub fn simhash_64(normalized: &str) -> u64 {
    let tokens: Vec<&str> = normalized.split_whitespace().collect();
    if tokens.is_empty() {
        return 0;
    }
    let mut weights = [0i32; 64];
    let mut add_feature = |feature: &str, weight: i32| {
        let h = fnv1a_64(feature.as_bytes());
        for (bit, slot) in weights.iter_mut().enumerate() {
            if (h >> bit) & 1 == 1 {
                *slot += weight;
            } else {
                *slot -= weight;
            }
        }
    };

    for (idx, tok) in tokens.iter().enumerate() {
        // Weight leading executable & subcommand higher so unrelated tools don't collide.
        let w = if idx < 2 { 3 } else { 1 };
        add_feature(tok, w);
        if let Some(next) = tokens.get(idx + 1) {
            let bigram = format!("{tok} {next}");
            add_feature(&bigram, 2);
        }
    }

    let mut fp = 0u64;
    for (bit, &score) in weights.iter().enumerate() {
        if score >= 0 {
            fp |= 1u64 << bit;
        }
    }
    fp
}

pub fn hamming_distance(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

/// Derives a readable kebab-case skill slug from a normalized command template.
pub fn derive_slug(normalized: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    for raw in normalized.split_whitespace() {
        if raw.starts_with('-') || raw.starts_with('<') || raw.starts_with('$') || raw == "&&" || raw == "|" {
            continue;
        }
        let cleaned: String = raw
            .rsplit('/')
            .next()
            .unwrap_or(raw)
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
        let trimmed = cleaned.trim_matches('-').to_string();
        if !trimmed.is_empty() && trimmed != "bash" && trimmed != "sh" && trimmed != "env" {
            parts.push(trimmed);
        }
        if parts.len() >= 3 {
            break;
        }
    }
    if parts.is_empty() {
        "custom-script".to_string()
    } else {
        parts.join("-")
    }
}

struct ClusterAccumulator {
    fingerprint: u64,
    representative_template: String,
    executable: String,
    invocations: u64,
    error_count: u64,
    attributed_cost_usd: f64,
    provider_counts: BTreeMap<String, u64>,
    provider_costs_usd: BTreeMap<String, f64>,
    parameters: BTreeSet<String>,
    sample_commands: Vec<String>,
}

const TRIVIAL_BUILTINS: &[&str] = &[
    "ls", "pwd", "echo", "cat", "clear", "true", "false", "which", "cd", "whoami", "date", "head",
    "tail",
];

fn is_trivial_exploration(normalized: &str, executable: &str) -> bool {
    if normalized.contains('|') || normalized.contains("&&") || normalized.contains(';') {
        return false;
    }
    TRIVIAL_BUILTINS.contains(&executable)
}

/// Clusters repeated shell/script invocations using executable prefix + SimHash Hamming distance.
pub fn cluster_hot_paths(
    invocations: &[ToolInvocation],
    min_invocations: u64,
    window_days: u32,
) -> Vec<HotPathCluster> {
    let mut buckets: Vec<ClusterAccumulator> = Vec::new();

    for inv in invocations {
        if inv.tool_kind != ToolKind::Shell {
            continue;
        }
        let (normalized, params) = normalize_shell_command(&inv.payload_redacted);
        if normalized.is_empty() {
            continue;
        }
        let executable = normalized
            .split_whitespace()
            .next()
            .unwrap_or("")
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if is_trivial_exploration(&normalized, &executable) {
            continue;
        }
        let fp = simhash_64(&normalized);

        let matched = buckets.iter_mut().find(|b| {
            b.executable == executable
                && (b.representative_template == normalized || hamming_distance(b.fingerprint, fp) <= 6)
        });

        let provider_label = inv.provider.display_name().to_string();

        if let Some(bucket) = matched {
            bucket.invocations += 1;
            if inv.is_error {
                bucket.error_count += 1;
            }
            bucket.attributed_cost_usd += inv.attributed_cost_usd;
            *bucket.provider_counts.entry(provider_label.clone()).or_insert(0) += 1;
            *bucket.provider_costs_usd.entry(provider_label).or_insert(0.0) += inv.attributed_cost_usd;
            for p in params {
                bucket.parameters.insert(p);
            }
            if bucket.sample_commands.len() < 5
                && !bucket.sample_commands.contains(&inv.payload_redacted)
            {
                bucket.sample_commands.push(inv.payload_redacted.clone());
            }
        } else {
            let mut provider_counts = BTreeMap::new();
            provider_counts.insert(provider_label.clone(), 1);
            let mut provider_costs_usd = BTreeMap::new();
            provider_costs_usd.insert(provider_label, inv.attributed_cost_usd);
            buckets.push(ClusterAccumulator {
                fingerprint: fp,
                representative_template: normalized,
                executable,
                invocations: 1,
                error_count: u64::from(inv.is_error),
                attributed_cost_usd: inv.attributed_cost_usd,
                provider_counts,
                provider_costs_usd,
                parameters: params.into_iter().collect(),
                sample_commands: vec![inv.payload_redacted.clone()],
            });
        }
    }

    buckets.retain(|b| b.invocations >= min_invocations);
    buckets.sort_by(|a, b| {
        b.invocations
            .cmp(&a.invocations)
            .then_with(|| {
                b.attributed_cost_usd
                    .partial_cmp(&a.attributed_cost_usd)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });

    let monthly_scale = if window_days > 0 {
        30.0 / f64::from(window_days)
    } else {
        1.0
    };

    buckets
        .into_iter()
        .enumerate()
        .map(|(idx, b)| {
            let retry_rate = if b.invocations > 0 {
                (b.error_count as f64 / b.invocations as f64) * 100.0
            } else {
                0.0
            };
            let slug = derive_slug(&b.representative_template);
            // Promoting an ad-hoc shell loop to a deterministic skill typically avoids ~85% of re-derivation/retry cost.
            let est_monthly_savings = b.attributed_cost_usd * monthly_scale * 0.85;
            HotPathCluster {
                cluster_id: format!("cluster-{:02}", idx + 1),
                slug,
                normalized_template: b.representative_template,
                invocations: b.invocations,
                error_count: b.error_count,
                retry_rate,
                attributed_cost_usd: b.attributed_cost_usd,
                estimated_monthly_savings_usd: est_monthly_savings,
                provider_counts: b.provider_counts,
                provider_costs_usd: b.provider_costs_usd,
                parameters: b.parameters.into_iter().collect(),
                sample_commands: b.sample_commands,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::value_objects::Provider;

    fn shell_inv(cmd: &str, is_error: bool, cost: f64) -> ToolInvocation {
        ToolInvocation {
            provider: Provider::Claude,
            session_id: "s1".to_string(),
            project: Some("gravpulse".to_string()),
            timestamp: None,
            tool_kind: ToolKind::Shell,
            tool_name: "Bash".to_string(),
            payload_redacted: cmd.to_string(),
            is_error,
            attributed_cost_usd: cost,
            estimated_tokens: 1200,
        }
    }

    #[test]
    fn clusters_similar_psql_commands_and_computes_retry_rate() {
        let invs = vec![
            shell_inv("cd /app && psql \"$DATABASE_URL\" -c \"SELECT version FROM schema_migrations LIMIT 10\"", false, 0.45),
            shell_inv("psql \"$DATABASE_URL\" -c \"SELECT version FROM schema_migrations LIMIT 25\"", true, 0.55),
            shell_inv("psql \"$DATABASE_URL\" -c \"SELECT version FROM schema_migrations LIMIT 50\"", false, 0.40),
            shell_inv("cargo test --workspace", false, 0.20),
        ];

        let clusters = cluster_hot_paths(&invs, 2, 14);
        assert_eq!(clusters.len(), 1);
        assert_eq!(clusters[0].invocations, 3);
        assert_eq!(clusters[0].error_count, 1);
        assert!((clusters[0].retry_rate - 33.333).abs() < 0.1);
        assert!((clusters[0].attributed_cost_usd - 1.40).abs() < 0.001);
        assert!(clusters[0].parameters.contains(&"DATABASE_URL".to_string()));
    }
}
