use std::fmt;
use std::ops::Add;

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
        } else if s.contains("claude-opus") {
            ModelFamily::ClaudeOpus55
        } else {
            ModelFamily::Other
        }
    }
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

    /// Returns the immediately preceding calendar month, handling January -> December rollover.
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
    fn model_id_classifies_families() {
        assert_eq!(
            ModelId::new("gemini-3.8-flash-tiered").family(),
            ModelFamily::Gemini38Flash
        );
        assert_eq!(
            ModelId::new("gemini-3.8-flash-n").family(),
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
        assert_eq!(ModelId::new("").as_str(), "unknown");
    }

    #[test]
    fn request_id_rejects_empty_strings() {
        assert!(RequestId::new("").is_none());
        assert!(RequestId::new("   ").is_none());
        assert_eq!(
            RequestId::new(" req_123 ").unwrap().as_str(),
            "req_123"
        );
    }

    #[test]
    fn share_percent_handles_zero_total() {
        assert_eq!(SharePercent::from_ratio(10, 0).value(), 0.0);
        assert_eq!(SharePercent::from_ratio(25, 100).value(), 25.0);
        assert_eq!(SharePercent::from_ratio(200, 100).value(), 100.0);
    }
}
