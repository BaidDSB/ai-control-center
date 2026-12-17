//! MODULE: src/config/ui_prefs.rs
//! OWNS: Surface theme modes, UI style presets (Classic 1.9 / Modern 2.0), accents, and desktop prefs.
//! DEPENDS_ON: platform::detect_os_prefers_light_theme, serde
//! INVARIANTS: Every field uses #[serde(default)]; OLED/Grey/Light each retain independent accents.
//! TESTS: tests/config_tests.rs

use crate::platform::detect_os_prefers_light_theme;
use serde::{Deserialize, Serialize};

pub const DEFAULT_ACCENT_OLED: [u8; 3] = [56, 189, 248];
pub const DEFAULT_ACCENT_GREY: [u8; 3] = [96, 165, 250];
pub const DEFAULT_ACCENT_LIGHT: [u8; 3] = [29, 78, 216];

/// Visual presentation preset allowing live switching between the v1.9.0 and v2.0.0 looks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiStyle {
    Classic19,
    #[default]
    Modern20,
}

impl UiStyle {
    pub fn label(self) -> &'static str {
        match self {
            Self::Classic19 => "Classic 1.9",
            Self::Modern20 => "Modern 2.0",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::Classic19 => Self::Modern20,
            Self::Modern20 => Self::Classic19,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    OledBlack,
    DarkGrey,
    WarmLight,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::OledBlack => "OLED Black",
            Self::DarkGrey => "Dark Grey",
            Self::WarmLight => "Warm Matte Light",
        }
    }

    pub fn from_os_preference() -> Self {
        if detect_os_prefers_light_theme() {
            Self::WarmLight
        } else {
            Self::OledBlack
        }
    }
}

/// Persisted user interface and desktop ergonomics preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPrefs {
    pub app_title: String,
    pub ui_style: UiStyle,
    pub theme_mode: ThemeMode,
    pub theme_user_selected: bool,
    pub accent_oled_rgb: [u8; 3],
    pub accent_grey_rgb: [u8; 3],
    pub accent_light_rgb: [u8; 3],
    pub show_vram_sparkline: bool,
    pub use_external_consoles: bool,
    pub minimize_to_tray: bool,
    pub auto_unload_enabled: bool,
    pub auto_unload_seconds: u32,
}

impl Default for UiPrefs {
    fn default() -> Self {
        Self {
            app_title: String::new(),
            ui_style: UiStyle::Modern20,
            theme_mode: ThemeMode::OledBlack,
            theme_user_selected: false,
            accent_oled_rgb: DEFAULT_ACCENT_OLED,
            accent_grey_rgb: DEFAULT_ACCENT_GREY,
            accent_light_rgb: DEFAULT_ACCENT_LIGHT,
            show_vram_sparkline: false,
            use_external_consoles: false,
            minimize_to_tray: false,
            auto_unload_enabled: true,
            auto_unload_seconds: 600,
        }
    }
}

impl UiPrefs {
    /// Returns the effective surface theme (OS default until the user explicitly picks one).
    pub fn effective_theme(&self) -> ThemeMode {
        if self.theme_user_selected {
            self.theme_mode
        } else {
            ThemeMode::from_os_preference()
        }
    }

    /// Returns the saved accent RGB for `mode`.
    pub fn accent_for(&self, mode: ThemeMode) -> [u8; 3] {
        match mode {
            ThemeMode::OledBlack => self.accent_oled_rgb,
            ThemeMode::DarkGrey => self.accent_grey_rgb,
            ThemeMode::WarmLight => self.accent_light_rgb,
        }
    }

    /// Updates the saved accent RGB strictly for `mode`.
    pub fn set_accent_for(&mut self, mode: ThemeMode, rgb: [u8; 3]) {
        match mode {
            ThemeMode::OledBlack => self.accent_oled_rgb = rgb,
            ThemeMode::DarkGrey => self.accent_grey_rgb = rgb,
            ThemeMode::WarmLight => self.accent_light_rgb = rgb,
        }
    }

    /// Returns active auto-unload timeout in seconds (`0` when disabled).
    pub fn effective_auto_unload_seconds(&self) -> u32 {
        if self.auto_unload_enabled {
            self.auto_unload_seconds
        } else {
            0
        }
    }
}

/// Formats seconds as `MM:SS` (e.g., `600` -> `"10:00"`).
pub fn format_mm_ss(total_secs: u32) -> String {
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins:02}:{secs:02}")
}

/// Parses `MM:SS` or plain integer seconds into `u32` (clamped to 24 hours).
pub fn parse_mm_ss(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Some(0);
    }
    if let Some((m_s, s_s)) = trimmed.split_once(':') {
        let mins = m_s.trim().parse::<u32>().ok()?;
        let secs = s_s.trim().parse::<u32>().ok()?;
        if secs >= 60 {
            return None;
        }
        return Some(mins.saturating_mul(60).saturating_add(secs).min(86_400));
    }
    trimmed.parse::<u32>().ok().map(|s| s.min(86_400))
}