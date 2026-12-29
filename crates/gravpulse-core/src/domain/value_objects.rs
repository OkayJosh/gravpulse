use std::fmt;
use std::ops::Add;

/// Local AI coding tool / telemetry source provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Antigravity,
    Claude,
    Grok,
    Codex,
}

impl Provider {
    pub const ALL: [Self; 4] = [Self::Antigravity, Self::Claude, Self::Grok, Self::Codex];

    pub fn slug(self) -> &'static str {
        match self {
            Self::Antigravity => "antigravity",
            Self::Claude => "claude",
            Self::Grok => "grok",
            Self::Codex => "codex",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Antigravity => "Antigravity",
            Self::Claude => "Claude",
            Self::Grok => "Grok",
            Self::Codex => "Codex",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "antigravity" | "gemini" => Some(Self::Antigravity),
            "claude" | "claude-code" | "claude_code" | "anthropic" => Some(Self::Claude),
            "grok" | "grok-build" | "xai" => Some(Self::Grok),
            "codex" | "openai" => Some(Self::Codex),
            _ => None,
        }
    }
}

impl fmt::Display for Provider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.slug())
    }
}

/// Non-negative count of LLM tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash)]
pub struct TokenCount(pub u64);

impl TokenCount {
    pub const ZERO: Self = Self(0);

    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn value(self) -> u64 {
        self.0
    }

    pub fn saturating_add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }

    pub fn as_millions(self) -> f64 {
        self.0 as f64 / 1_000_000.0
    }
}

impl Add for TokenCount {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        self.saturating_add(rhs)
    }
}

/// Unique server-assigned request identifier used to deduplicate forked conversations.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RequestId(String);

impl RequestId {
    pub fn new(raw: impl Into<String>) -> Option<Self> {
        let trimmed = raw.into().trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(Self(trimmed))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Grouping key for a model on the ring: either a known built-in family or a dynamically
/// discovered newly released model with a normalized slug and human-readable label.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ModelGroup {
    pub slug: String,
    pub display_name: String,
    pub family: ModelFamily,
}

impl ModelGroup {
    pub fn from_family(family: ModelFamily) -> Self {
        Self {
            slug: family.slug().to_string(),
            display_name: family.display_name().to_string(),
            family,
        }
    }

    pub fn dynamic(slug: String, display_name: String) -> Self {
        Self {
            slug,
            display_name,
            family: ModelFamily::Other,
        }
    }
}

/// Raw model identifier string recorded in conversation metadata.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ModelId(String);

impl ModelId {
    pub fn new(raw: impl Into<String>) -> Self {
        let trimmed = raw.into().trim().to_string();
        if trimmed.is_empty() {
            Self("unknown".to_string())
        } else {
            Self(trimmed)
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn family(&self) -> ModelFamily {
        let s = self.0.to_ascii_lowercase();

        // Google Gemini (Antigravity)
        if s.contains("3.8-flash") {
            ModelFamily::Gemini38Flash
        } else if s.contains("4-neon") {
            ModelFamily::Gemini4Neon
        } else if s.contains("4-hydrogen") {
            ModelFamily::Gemini4Hydrogen
        } else if s.contains("4-argon") {
            ModelFamily::Gemini4Argon
        } else if s.contains("4-carbon") {
            ModelFamily::Gemini4Carbon
        }
        // Anthropic Claude (only match known generations so future e.g. claude-sonnet-6.0 track dynamically)
        else if s.contains("claude-opus-5-5") || s.contains("claude-opus-5.5") {
            ModelFamily::ClaudeOpus55
        } else if s.contains("claude-opus-5") || s.contains("claude-opus-4") || s.contains("opus-4") {
            ModelFamily::ClaudeOpus
        } else if s.contains("claude-sonnet-5") || s.contains("claude-sonnet-4") || s.contains("sonnet-4") {
            ModelFamily::ClaudeSonnet
        } else if s.contains("claude-haiku-5") || s.contains("claude-haiku-4") || s.contains("haiku-4") {
            ModelFamily::ClaudeHaiku
        } else if s.contains("claude-fable-5") || s.contains("claude-mythos-5") {
            ModelFamily::ClaudeFable
        }
        // xAI Grok
        else if s.contains("grok-build") || s.contains("grok-code") {
            ModelFamily::GrokBuild
        } else if s.contains("grok-4.3") || s.contains("grok-4.2") || s.contains("grok-4-2") {
            ModelFamily::Grok43
        } else if s.contains("grok-4.7") || s.contains("grok-4.6") || s.contains("grok-4") || s.contains("grok-3") {
            ModelFamily::Grok47
        }
        // OpenAI Codex / GPT
        else if s.contains("gpt-5.5") {
            ModelFamily::Gpt55
        } else if s.contains("gpt-5.4-mini") {
            ModelFamily::Gpt54Mini
        } else if s.contains("gpt-5.4") {
            ModelFamily::Gpt54
        } else if s.contains("gpt-5.3-codex") {
            ModelFamily::Gpt53Codex
        } else if s.contains("gpt-5.2-codex") || s.contains("gpt-5.2") {
            ModelFamily::Gpt52Codex
        } else if s.contains("gpt-5.1-codex-mini") {
            ModelFamily::Gpt51CodexMini
        } else if s.contains("gpt-5.1-codex") {
            ModelFamily::Gpt51Codex
        } else if s.contains("gpt-5.1") {
            ModelFamily::Gpt51
        } else if s.contains("gpt-5-codex") || s == "gpt-5" || s.starts_with("gpt-5-") {
            ModelFamily::Gpt5Codex
        } else if s.contains("gpt-4.1") {
            ModelFamily::Gpt41
        } else if s == "gpt-4" || s.starts_with("gpt-4-") || s.starts_with("gpt-4o") {
            ModelFamily::Gpt4
        } else {
            ModelFamily::Other
        }
    }

    /// Resolves a model ID into either its known `ModelFamily` group or a normalized dynamic
    /// group so newly released models are tracked automatically under their own name.
    pub fn group(&self) -> ModelGroup {
        let family = self.family();
        if family != ModelFamily::Other {
            return ModelGroup::from_family(family);
        }

        let slug = normalize_model_slug(&self.0);
        if slug.is_empty() || slug == "unknown" || slug == "other" {
            return ModelGroup::from_family(ModelFamily::Other);
        }

        let display_name = humanize_model_slug(&slug);
        ModelGroup::dynamic(slug, display_name)
    }
}

/// Decodes `%XX` percent-encoding (e.g. `MBA%20project` -> `MBA project`).
fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Normalizes a filesystem path or `file://` workspace URI into a concise repository label
/// (e.g. `/home/josh/scarlet-worktrees/fix/apps/desktop` -> `scarlet`,
/// `/home/josh/dependly-monorepo/dependlyapi` -> `dependly-monorepo`).
pub fn normalize_project_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let decoded = percent_decode(
        trimmed
            .strip_prefix("file://")
            .unwrap_or(trimmed)
            .trim_end_matches('/'),
    );
    let stripped = decoded.trim_end_matches('/');
    if stripped.is_empty() {
        return None;
    }

    let parts: Vec<&str> = stripped
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        return None;
    }

    // Handle `/home/<user>/...` or `/Users/<user>/...` roots cleanly.
    let home_offset = if (parts[0] == "home" || parts[0] == "Users") && parts.len() >= 3 {
        2
    } else {
        0
    };

    let rel = &parts[home_offset..];
    if rel.is_empty() {
        return None;
    }

    // Skip scratch / hidden dot folders when possible.
    if rel[0].starts_with('.') {
        return Some(rel[0].to_string());
    }

    // Unwrap `Documents/antigravity/<repo>` or `Documents/<repo>`.
    let candidate = if rel[0].eq_ignore_ascii_case("documents") && rel.len() >= 2 {
        if rel[1].eq_ignore_ascii_case("antigravity") && rel.len() >= 3 {
            rel[2]
        } else {
            rel[1]
        }
    } else {
        rel[0]
    };

    // Collapse `<repo>-worktrees` into `<repo>`.
    let normalized = candidate
        .strip_suffix("-worktrees")
        .unwrap_or(candidate)
        .trim();

    if normalized.is_empty() {
        None
    } else {
        Some(normalized.to_string())
    }
}

fn is_date_stamp(token: &str) -> bool {
    (token.len() == 8 && token.bytes().all(|b| b.is_ascii_digit()))
        || (token.len() == 4 && token.bytes().all(|b| b.is_ascii_digit()) && token.starts_with("20"))
}

fn is_transient_suffix(token: &str) -> bool {
    matches!(
        token,
        "tiered"
            | "high"
            | "medium"
            | "low"
            | "xhigh"
            | "max"
            | "minimal"
            | "trial"
            | "preview"
            | "latest"
            | "thinking"
            | "ultrathink"
            | "beta"
            | "exp"
    )
}

/// Normalizes a raw model identifier into a stable slug while stripping provider prefixes,
/// trailing snapshot dates, and reasoning/effort suffixes.
pub fn normalize_model_slug(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    let without_vendor = lower.rsplit('/').next().unwrap_or(&lower);

    let sanitized: String = without_vendor
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == '_' {
                if c == '_' {
                    '-'
                } else {
                    c
                }
            } else {
                '-'
            }
        })
        .collect();

    let mut parts: Vec<&str> = sanitized.split('-').filter(|s| !s.is_empty()).collect();

    while parts.len() > 1 {
        let last = parts[parts.len() - 1];
        if is_date_stamp(last) || is_transient_suffix(last) {
            parts.pop();
            continue;
        }
        if parts.len() >= 3
            && last.len() == 2
            && last.bytes().all(|b| b.is_ascii_digit())
            && parts[parts.len() - 2].len() == 2
            && parts[parts.len() - 2].bytes().all(|b| b.is_ascii_digit())
            && is_date_stamp(parts[parts.len() - 3])
        {
            parts.truncate(parts.len() - 3);
            continue;
        }
        break;
    }

    parts.join("-")
}

/// Converts a normalized slug like `claude-sonnet-6-0`, `gpt-6-codex`, or `gemma4`
/// into a concise human-readable label (`Claude Sonnet 6.0`, `GPT-6 Codex`, `Gemma 4`).
pub fn humanize_model_slug(slug: &str) -> String {
    let raw_tokens: Vec<&str> = slug.split('-').filter(|s| !s.is_empty()).collect();
    if raw_tokens.is_empty() {
        return "Other".to_string();
    }

    let mut out: Vec<String> = Vec::with_capacity(raw_tokens.len());
    let mut i = 0;
    while i < raw_tokens.len() {
        let tok = raw_tokens[i];

        if i + 1 < raw_tokens.len()
            && tok.len() == 1
            && tok.bytes().all(|b| b.is_ascii_digit())
            && raw_tokens[i + 1].len() == 1
            && raw_tokens[i + 1].bytes().all(|b| b.is_ascii_digit())
            && !out.is_empty()
        {
            out.push(format!("{}.{}", tok, raw_tokens[i + 1]));
            i += 2;
            continue;
        }

        if tok == "gpt"
            && i + 1 < raw_tokens.len()
            && raw_tokens[i + 1].starts_with(|c: char| c.is_ascii_digit())
        {
            out.push(format!("GPT-{}", raw_tokens[i + 1]));
            i += 2;
            continue;
        }

        let formatted = match tok {
            "gpt" => "GPT".to_string(),
            "ai" => "AI".to_string(),
            "llm" => "LLM".to_string(),
            other
                if other.starts_with("gemma")
                    && other.len() > 5
                    && other[5..].bytes().all(|b| b.is_ascii_digit()) =>
            {
                format!("Gemma {}", &other[5..])
            }
            other
                if other.starts_with("grok")
                    && other.len() > 4
                    && other[4..].bytes().all(|b| b.is_ascii_digit()) =>
            {
                format!("Grok {}", &other[4..])
            }
            other
                if other.starts_with("llama")
                    && other.len() > 5
                    && other[5..].bytes().all(|b| b.is_ascii_digit()) =>
            {
                format!("Llama {}", &other[5..])
            }
            other => {
                let mut chars = other.chars();
                match chars.next() {
                    Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                    None => String::new(),
                }
            }
        };
        if !formatted.is_empty() {
            out.push(formatted);
        }
        i += 1;
    }

    out.join(" ")
}

/// Logical model family used for pricing and ring grouping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ModelFamily {
    Gemini38Flash,
    Gemini4Neon,
    Gemini4Hydrogen,
    Gemini4Argon,
    Gemini4Carbon,
    ClaudeOpus55,
    ClaudeOpus,
    ClaudeSonnet,
    ClaudeHaiku,
    ClaudeFable,
    Grok47,
    Grok43,
    GrokBuild,
    Gpt55,
    Gpt54,
    Gpt54Mini,
    Gpt53Codex,
    Gpt52Codex,
    Gpt51Codex,
    Gpt51CodexMini,
    Gpt51,
    Gpt5Codex,
    Gpt41,
    Gpt4,
    Other,
}

impl ModelFamily {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Gemini38Flash => "Gemini 3.8 Flash",
            Self::Gemini4Neon => "Gemini 4 Neon",
            Self::Gemini4Hydrogen => "Gemini 4 Hydrogen",
            Self::Gemini4Argon => "Gemini 4 Argon",
            Self::Gemini4Carbon => "Gemini 4 Carbon",
            Self::ClaudeOpus55 => "Claude Opus 5.5",
            Self::ClaudeOpus => "Claude Opus",
            Self::ClaudeSonnet => "Claude Sonnet",
            Self::ClaudeHaiku => "Claude Haiku",
            Self::ClaudeFable => "Claude Fable",
            Self::Grok47 => "Grok 4.7",
            Self::Grok43 => "Grok 4.3",
            Self::GrokBuild => "Grok Build",
            Self::Gpt55 => "GPT-5.5",
            Self::Gpt54 => "GPT-5.4",
            Self::Gpt54Mini => "GPT-5.4 Mini",
            Self::Gpt53Codex => "GPT-5.3 Codex",
            Self::Gpt52Codex => "GPT-5.2 Codex",
            Self::Gpt51Codex => "GPT-5.1 Codex",
            Self::Gpt51CodexMini => "GPT-5.1 Codex Mini",
            Self::Gpt51 => "GPT-5.1",
            Self::Gpt5Codex => "GPT-5 Codex",
            Self::Gpt41 => "GPT-4.1",
            Self::Gpt4 => "GPT-4",
            Self::Other => "Other",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Gemini38Flash => "gemini-3.8-flash",
            Self::Gemini4Neon => "gemini-4-neon",
            Self::Gemini4Hydrogen => "gemini-4-hydrogen",
            Self::Gemini4Argon => "gemini-4-argon",
            Self::Gemini4Carbon => "gemini-4-carbon",
            Self::ClaudeOpus55 => "claude-opus-5.5",
            Self::ClaudeOpus => "claude-opus",
            Self::ClaudeSonnet => "claude-sonnet",
            Self::ClaudeHaiku => "claude-haiku",
            Self::ClaudeFable => "claude-fable",
            Self::Grok47 => "grok-4.7",
            Self::Grok43 => "grok-4.3",
            Self::GrokBuild => "grok-build",
            Self::Gpt55 => "gpt-5.5",
            Self::Gpt54 => "gpt-5.4",
            Self::Gpt54Mini => "gpt-5.4-mini",
            Self::Gpt53Codex => "gpt-5.3-codex",
            Self::Gpt52Codex => "gpt-5.2-codex",
            Self::Gpt51Codex => "gpt-5.1-codex",
            Self::Gpt51CodexMini => "gpt-5.1-codex-mini",
            Self::Gpt51 => "gpt-5.1",
            Self::Gpt5Codex => "gpt-5-codex",
            Self::Gpt41 => "gpt-4.1",
            Self::Gpt4 => "gpt-4",
            Self::Other => "other",
        }
    }
}

/// Calendar month key (e.g., `2026-11`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonthKey {
    year: i32,
    month: u32,
}

impl MonthKey {
    pub fn new(year: i32, month: u32) -> Option<Self> {
        if (1..=12).contains(&month) {
            Some(Self { year, month })
        } else {
            None
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        let (y, m) = raw.trim().split_once('-')?;
        let year = y.parse::<i32>().ok()?;
        let month = m.parse::<u32>().ok()?;
        Self::new(year, month)
    }

    pub fn year(self) -> i32 {
        self.year
    }

    pub fn month(self) -> u32 {
        self.month
    }

    pub fn previous(self) -> Self {
        if self.month == 1 {
            Self {
                year: self.year - 1,
                month: 12,
            }
        } else {
            Self {
                year: self.year,
                month: self.month - 1,
            }
        }
    }

    pub fn short_label(self) -> String {
        let name = match self.month {
            1 => "Jan",
            2 => "Feb",
            3 => "Mar",
            4 => "Apr",
            5 => "May",
            6 => "Jun",
            7 => "Jul",
            8 => "Aug",
            9 => "Sep",
            10 => "Oct",
            11 => "Nov",
            12 => "Dec",
            _ => "???",
        };
        format!("{name} {}", self.year)
    }
}

impl fmt::Display for MonthKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}", self.year, self.month)
    }
}

/// US Dollar monetary value (non-negative).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct UsdAmount(f64);

impl UsdAmount {
    pub const ZERO: Self = Self(0.0);

    pub fn new(amount: f64) -> Self {
        if amount.is_finite() && amount > 0.0 {
            Self(amount)
        } else {
            Self(0.0)
        }
    }

    pub fn value(self) -> f64 {
        self.0
    }

    pub fn rounded_cents(self) -> f64 {
        (self.0 * 100.0).round() / 100.0
    }
}

impl Add for UsdAmount {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        Self::new(self.0 + rhs.0)
    }
}

/// Percentage bounded to `[0.0, 100.0]` for share distributions.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct SharePercent(f64);

impl SharePercent {
    pub fn from_ratio(part: u64, total: u64) -> Self {
        if total == 0 {
            Self(0.0)
        } else {
            let pct = (part as f64 / total as f64) * 100.0;
            Self(pct.clamp(0.0, 100.0))
        }
    }

    pub fn value(self) -> f64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_parses_aliases() {
        assert_eq!(Provider::parse("antigravity"), Some(Provider::Antigravity));
        assert_eq!(Provider::parse("Claude-Code"), Some(Provider::Claude));
        assert_eq!(Provider::parse("grok-build"), Some(Provider::Grok));
        assert_eq!(Provider::parse("codex"), Some(Provider::Codex));
        assert_eq!(Provider::parse("unknown"), None);
    }

    #[test]
    fn normalizes_project_names_across_providers() {
        assert_eq!(
            normalize_project_name("file:///home/okayjosh/expedier").as_deref(),
            Some("expedier")
        );
        assert_eq!(
            normalize_project_name("/home/okayjosh/scarlet-worktrees/fedora-linux/apps/desktop")
                .as_deref(),
            Some("scarlet")
        );
        assert_eq!(
            normalize_project_name("/home/okayjosh/dependly-monorepo/dependlyapi").as_deref(),
            Some("dependly-monorepo")
        );
        assert_eq!(
            normalize_project_name("/home/okayjosh/Documents/antigravity/zealous-goodall")
                .as_deref(),
            Some("zealous-goodall")
        );
        assert_eq!(
            normalize_project_name("file:///home/okayjosh/MBA%20project").as_deref(),
            Some("MBA project")
        );
        assert_eq!(normalize_project_name(""), None);
    }

    #[test]
    fn month_key_handles_year_rollover() {
        let jan = MonthKey::new(2026, 1).unwrap();
        assert_eq!(jan.previous(), MonthKey::new(2025, 12).unwrap());
        assert_eq!(jan.to_string(), "2026-01");
        assert_eq!(jan.short_label(), "Jan 2026");

        let nov = MonthKey::parse("2026-11").unwrap();
        assert_eq!(nov.previous(), MonthKey::new(2026, 10).unwrap());
        assert!(MonthKey::new(2026, 13).is_none());
        assert!(MonthKey::parse("bad-input").is_none());
    }

    #[test]
    fn model_id_classifies_families_across_providers() {
        assert_eq!(
            ModelId::new("gemini-3.8-flash-tiered").family(),
            ModelFamily::Gemini38Flash
        );
        assert_eq!(
            ModelId::new("gemini-4-neon").family(),
            ModelFamily::Gemini4Neon
        );
        assert_eq!(
            ModelId::new("gemini-4-hydrogen-tiered-high").family(),
            ModelFamily::Gemini4Hydrogen
        );
        assert_eq!(
            ModelId::new("gemini-4-argon-trial").family(),
            ModelFamily::Gemini4Argon
        );
        assert_eq!(
            ModelId::new("claude-opus-5-5-medium").family(),
            ModelFamily::ClaudeOpus55
        );
        assert_eq!(
            ModelId::new("claude-sonnet-5-6").family(),
            ModelFamily::ClaudeSonnet
        );
        assert_eq!(
            ModelId::new("claude-opus-5-6").family(),
            ModelFamily::ClaudeOpus
        );
        assert_eq!(
            ModelId::new("claude-haiku-5-5").family(),
            ModelFamily::ClaudeHaiku
        );
        assert_eq!(ModelId::new("grok-4.7").family(), ModelFamily::Grok47);
        assert_eq!(ModelId::new("grok-4.20-fast").family(), ModelFamily::Grok43);
        assert_eq!(
            ModelId::new("grok-build-0.1").family(),
            ModelFamily::GrokBuild
        );
        assert_eq!(
            ModelId::new("grok-code-fast-1").family(),
            ModelFamily::GrokBuild
        );
        assert_eq!(ModelId::new("gpt-5.5").family(), ModelFamily::Gpt55);
        assert_eq!(
            ModelId::new("gpt-5.4-mini").family(),
            ModelFamily::Gpt54Mini
        );
        assert_eq!(ModelId::new("gpt-5.4").family(), ModelFamily::Gpt54);
        assert_eq!(
            ModelId::new("gpt-5.3-codex").family(),
            ModelFamily::Gpt53Codex
        );
        assert_eq!(
            ModelId::new("gpt-5.1-codex-mini").family(),
            ModelFamily::Gpt51CodexMini
        );
        assert_eq!(
            ModelId::new("gpt-5.1-codex-max").family(),
            ModelFamily::Gpt51Codex
        );
        assert_eq!(ModelId::new("gpt-5-codex").family(), ModelFamily::Gpt5Codex);
        assert_eq!(ModelId::new("gpt-4.1").family(), ModelFamily::Gpt41);
        assert_eq!(ModelId::new("").as_str(), "unknown");
    }

    #[test]
    fn newly_released_models_track_dynamically_with_clean_labels() {
        let g1 = ModelId::new("anthropic/claude-sonnet-6-0-20261215-high").group();
        assert_eq!(g1.slug, "claude-sonnet-6-0");
        assert_eq!(g1.display_name, "Claude Sonnet 6.0");

        let g2 = ModelId::new("gpt-6-codex-preview").group();
        assert_eq!(g2.slug, "gpt-6-codex");
        assert_eq!(g2.display_name, "GPT-6 Codex");

        let g3 = ModelId::new("grok-5-fast-2026-12-20").group();
        assert_eq!(g3.slug, "grok-5-fast");
        assert_eq!(g3.display_name, "Grok 5 Fast");

        let g4 = ModelId::new("gemma4").group();
        assert_eq!(g4.slug, "gemma4");
        assert_eq!(g4.display_name, "Gemma 4");

        let unknown = ModelId::new("").group();
        assert_eq!(unknown.slug, "other");
        assert_eq!(unknown.display_name, "Other");
    }

    #[test]
    fn request_id_rejects_empty_strings() {
        assert!(RequestId::new("").is_none());
        assert!(RequestId::new("   ").is_none());
        assert_eq!(RequestId::new(" req_123 ").unwrap().as_str(), "req_123");
    }

    #[test]
    fn share_percent_handles_zero_total() {
        assert_eq!(SharePercent::from_ratio(10, 0).value(), 0.0);
        assert_eq!(SharePercent::from_ratio(25, 100).value(), 25.0);
        assert_eq!(SharePercent::from_ratio(200, 100).value(), 100.0);
    }
}
