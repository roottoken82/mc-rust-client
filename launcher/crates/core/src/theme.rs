//! Versioned theme contract shared by the Rust launcher and the Java mods.
//!
//! Semantic color tokens only — no UI code may hardcode colors outside a
//! [`Theme`]. Presets are fully materialized (identical values on both sides;
//! the Java mirror copies these exact strings).

use serde::{Deserialize, Serialize};

/// Format tag for theme import/export JSON.
pub const THEME_FORMAT: &str = "rosty-theme";
/// Bump on any breaking change to the theme schema (import/export + sync).
pub const THEME_VERSION: u32 = 1;

/// The built-in preset id for the default theme.
pub const PRESET_CLASSIC: &str = "classic";
pub const PRESET_DRACULA: &str = "dracula";
pub const PRESET_TOKYO_NIGHT: &str = "tokyo_night";
pub const PRESET_CATPPUCCIN_MOCHA: &str = "catppuccin_mocha";
pub const PRESET_NORD: &str = "nord";
pub const PRESET_OCEANIC: &str = "oceanic";
pub const PRESET_ULTRAVIOLET: &str = "ultraviolet";
pub const PRESET_PORCELAIN: &str = "porcelain";
pub const PRESET_FRUTIGER_AERO: &str = "frutiger_aero";
pub const PRESET_GLASS: &str = "glass";

/// All built-in preset ids in display order.
pub const PRESET_IDS: &[&str] = &[
    PRESET_CLASSIC,
    PRESET_DRACULA,
    PRESET_TOKYO_NIGHT,
    PRESET_CATPPUCCIN_MOCHA,
    PRESET_NORD,
    PRESET_OCEANIC,
    PRESET_ULTRAVIOLET,
    PRESET_PORCELAIN,
    PRESET_FRUTIGER_AERO,
    PRESET_GLASS,
];

/// Semantic color tokens. All values are `#RRGGBB` (opaque).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeColors {
    pub background: String,
    pub sidebar: String,
    pub card: String,
    pub elevated: String,
    pub text: String,
    pub text_secondary: String,
    pub border: String,
    /// Gradient start (primary).
    pub accent_start: String,
    /// Gradient end.
    pub accent_end: String,
    /// Hover surface.
    pub hover: String,
    /// Keyboard-focus ring / outline.
    pub focus: String,
    /// Selected item / active state.
    pub selection: String,
    pub success: String,
    pub warning: String,
    pub error: String,
}

impl ThemeColors {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        background: &'static str,
        sidebar: &'static str,
        card: &'static str,
        elevated: &'static str,
        text: &'static str,
        text_secondary: &'static str,
        border: &'static str,
        accent_start: &'static str,
        accent_end: &'static str,
        hover: &'static str,
        focus: &'static str,
        selection: &'static str,
        success: &'static str,
        warning: &'static str,
        error: &'static str,
    ) -> Self {
        Self {
            background: background.to_string(),
            sidebar: sidebar.to_string(),
            card: card.to_string(),
            elevated: elevated.to_string(),
            text: text.to_string(),
            text_secondary: text_secondary.to_string(),
            border: border.to_string(),
            accent_start: accent_start.to_string(),
            accent_end: accent_end.to_string(),
            hover: hover.to_string(),
            focus: focus.to_string(),
            selection: selection.to_string(),
            success: success.to_string(),
            warning: warning.to_string(),
            error: error.to_string(),
        }
    }
}

/// A complete theme: identity + colors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub id: String,
    pub name: String,
    /// `Some(preset_id)` for built-ins, `None` for user-created themes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    pub colors: ThemeColors,
}

impl Theme {
    pub fn is_builtin(&self) -> bool {
        self.preset.is_some()
    }
}

impl Default for Theme {
    fn default() -> Self {
        classic()
    }
}

impl Default for ThemeColors {
    fn default() -> Self {
        classic().colors
    }
}

/// The default theme (Classic, red-orange gradient).
pub fn classic() -> Theme {
    builtin(PRESET_CLASSIC).expect("classic preset exists")
}

/// All built-in themes in display order.
pub fn builtin_themes() -> Vec<Theme> {
    PRESET_IDS.iter().filter_map(|id| builtin(id)).collect()
}

/// Look up a built-in theme by preset id (or by theme id).
pub fn builtin(id: &str) -> Option<Theme> {
    let theme = match id {
        PRESET_CLASSIC => Theme {
            id: PRESET_CLASSIC.to_string(),
            name: "Classic".to_string(),
            preset: Some(PRESET_CLASSIC.to_string()),
            colors: ThemeColors::new(
                "#000000", "#0B0B0D", "#141416", "#1E1E22", "#FFFFFF", "#A1A1AA", "#29292E",
                "#F01425", "#FF7A18", "#232327", "#F01425", "#F01425", "#22C55E", "#F59E0B",
                "#EF4444",
            ),
        },
        PRESET_DRACULA => Theme {
            id: PRESET_DRACULA.to_string(),
            name: "Dracula".to_string(),
            preset: Some(PRESET_DRACULA.to_string()),
            colors: ThemeColors::new(
                "#282A36", "#21222C", "#282A36", "#343746", "#F8F8F2", "#6272A4", "#44475A",
                "#BD93F9", "#FF79C6", "#343746", "#BD93F9", "#BD93F9", "#50FA7B", "#F1FA8C",
                "#FF5555",
            ),
        },
        PRESET_TOKYO_NIGHT => Theme {
            id: PRESET_TOKYO_NIGHT.to_string(),
            name: "Tokyo Night".to_string(),
            preset: Some(PRESET_TOKYO_NIGHT.to_string()),
            colors: ThemeColors::new(
                "#1A1B26", "#16161E", "#24283B", "#2F3448", "#C0CAF5", "#565F89", "#414868",
                "#7AA2F7", "#BB9AF7", "#2F3448", "#7AA2F7", "#7AA2F7", "#9ECE6A", "#E0AF68",
                "#F7768E",
            ),
        },
        PRESET_CATPPUCCIN_MOCHA => Theme {
            id: PRESET_CATPPUCCIN_MOCHA.to_string(),
            name: "Catppuccin Mocha".to_string(),
            preset: Some(PRESET_CATPPUCCIN_MOCHA.to_string()),
            colors: ThemeColors::new(
                "#1E1E2E", "#181825", "#313244", "#45475A", "#CDD6F4", "#6C7086", "#45475A",
                "#CBA6F7", "#F5C2E7", "#45475A", "#CBA6F7", "#CBA6F7", "#A6E3A1", "#F9E2AF",
                "#F38BA8",
            ),
        },
        PRESET_NORD => Theme {
            id: PRESET_NORD.to_string(),
            name: "Nord".to_string(),
            preset: Some(PRESET_NORD.to_string()),
            colors: ThemeColors::new(
                "#2E3440", "#272C36", "#3B4252", "#434C5E", "#ECEFF4", "#81A1C1", "#4C566A",
                "#88C0D0", "#81A1C1", "#434C5E", "#88C0D0", "#88C0D0", "#A3BE8C", "#EBCB8B",
                "#BF616A",
            ),
        },
        PRESET_OCEANIC => Theme {
            id: PRESET_OCEANIC.to_string(),
            name: "Oceanic".to_string(),
            preset: Some(PRESET_OCEANIC.to_string()),
            colors: ThemeColors::new(
                "#071B26", "#06141C", "#102B3A", "#17374A", "#EAFBFF", "#7FA8B8", "#1C4152",
                "#00C2C7", "#3A82FF", "#17374A", "#00C2C7", "#00C2C7", "#4CDBC4", "#F7B733",
                "#FF5D5D",
            ),
        },
        PRESET_ULTRAVIOLET => Theme {
            id: PRESET_ULTRAVIOLET.to_string(),
            name: "Ultraviolet".to_string(),
            preset: Some(PRESET_ULTRAVIOLET.to_string()),
            colors: ThemeColors::new(
                "#100B1C", "#0C0815", "#211632", "#2C1F45", "#F5EDFF", "#9D86C4", "#32204D",
                "#8B5CF6", "#D946EF", "#2C1F45", "#8B5CF6", "#8B5CF6", "#22C55E", "#F59E0B",
                "#EF4444",
            ),
        },
        PRESET_PORCELAIN => Theme {
            id: PRESET_PORCELAIN.to_string(),
            name: "Porcelain".to_string(),
            preset: Some(PRESET_PORCELAIN.to_string()),
            colors: ThemeColors::new(
                "#F5F3EF", "#ECEAE4", "#FFFFFF", "#FAF9F7", "#242424", "#6E6A63", "#E3E0D8",
                "#C54B32", "#EA7635", "#FAF9F7", "#C54B32", "#C54B32", "#16A34A", "#D97706",
                "#DC2626",
            ),
        },
        PRESET_FRUTIGER_AERO => Theme {
            id: PRESET_FRUTIGER_AERO.to_string(),
            name: "Frutiger Aero".to_string(),
            preset: Some(PRESET_FRUTIGER_AERO.to_string()),
            colors: ThemeColors::new(
                "#BDE3F5", "#D8EEF8", "#EAF6FB", "#FFFFFF", "#0B3B54", "#4A7285", "#A8D4E8",
                "#3FA9F5", "#7FE0C3", "#D2EEFA", "#0B8ED0", "#3FA9F5", "#0E6B34", "#7A4D00",
                "#B91C1C",
            ),
        },
        PRESET_GLASS => Theme {
            id: PRESET_GLASS.to_string(),
            name: "Glass".to_string(),
            preset: Some(PRESET_GLASS.to_string()),
            colors: ThemeColors::new(
                "#0F1117", "#161A24", "#1C2230", "#242B3D", "#F4F6FB", "#9AA5B8", "#2E3648",
                "#5EEAD4", "#818CF8", "#242B3D", "#5EEAD4", "#5EEAD4", "#4ADE80", "#FBBF24",
                "#F87171",
            ),
        },
        _ => return None,
    };
    Some(theme)
}
