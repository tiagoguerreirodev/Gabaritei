//! The CLI agents and the reasoning effort levels they share.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Which local CLI runs a job. Pi is the only one; the enum keeps stored settings loading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Agent {
    /// Pi (`pi`, pi.dev), run with the app's own agent folder. Drafts saved while Claude Code and
    /// Codex were agents still name them; they load as Pi.
    #[serde(alias = "claude", alias = "codex")]
    Pi,
}

impl Agent {
    pub const ALL: [Agent; 1] = [Agent::Pi];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pi => "pi",
        }
    }

    /// The executable's base name (without a platform extension).
    pub fn binary(self) -> &'static str {
        self.as_str()
    }

    /// Display name in the UI.
    pub fn label(self) -> &'static str {
        match self {
            Self::Pi => "Pi",
        }
    }
}

/// Reasoning effort, named like Pi's thinking levels (verified in `docs/ai-cli.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Effort {
    Off,
    Minimal,
    Low,
    Medium,
    High,
    /// "Extra alto" in the UI.
    Xhigh,
    /// Also reads `ultra`, the level that settings saved by older builds may hold.
    #[serde(alias = "ultra")]
    Max,
}

impl Effort {
    /// Lowest to highest, for both the picker and its nearest supported choice.
    pub(super) const ALL: [Self; 7] = [
        Self::Off,
        Self::Minimal,
        Self::Low,
        Self::Medium,
        Self::High,
        Self::Xhigh,
        Self::Max,
    ];

    pub(super) fn rank(self) -> u8 {
        self as u8
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Minimal => "minimal",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_match_what_the_cli_and_the_ui_use() {
        assert_eq!(serde_json::to_value(Agent::Pi).unwrap(), "pi");
        assert_eq!(serde_json::to_value(Effort::Xhigh).unwrap(), "xhigh");
        for effort in Effort::ALL {
            let json = serde_json::to_value(effort).unwrap();
            assert_eq!(json, effort.as_str());
        }
    }

    #[test]
    fn ultra_effort_becomes_max() {
        let effort: Effort = serde_json::from_str("\"ultra\"").unwrap();
        assert_eq!(effort, Effort::Max);
    }
}
