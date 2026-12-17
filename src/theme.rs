//! Themes: colours, borders and font sizes for widgets.

use crate::config::WidgetConfig;
use eframe::egui::Color32;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// Themes compiled into the program. A file with the same name in the user's
/// `themes` folder replaces the built-in one.
pub const BUILTIN_THEMES: &[(&str, &str)] = &[
    ("midnight", include_str!("../assets/themes/midnight.toml")),
    ("gold_trim", include_str!("../assets/themes/gold_trim.toml")),
    ("crimson", include_str!("../assets/themes/crimson.toml")),
    ("frost", include_str!("../assets/themes/frost.toml")),
    ("neon", include_str!("../assets/themes/neon.toml")),
    ("minimal", include_str!("../assets/themes/minimal.toml")),
    ("high_contrast", include_str!("../assets/themes/high_contrast.toml")),
    ("light", include_str!("../assets/themes/light.toml")),
];

/// A theme exactly as written in a theme file.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct ThemeFile {
    pub name: String,
    pub background: String,
    pub border: String,
    pub border_width: f32,
    pub corner_radius: f32,
    pub padding: f32,
    pub text: String,
    pub text_muted: String,
    pub accent: String,
    pub good: String,
    pub bad: String,
    pub ally: String,
    pub enemy: String,
    pub font_size: f32,
    pub title_font_size: f32,
    pub shadow: bool,
}

impl Default for ThemeFile {
    fn default() -> Self {
        Self {
            name: "Fallback".into(),
            background: "#0E1621CC".into(),
            border: "#2B3A4AFF".into(),
            border_width: 1.0,
            corner_radius: 6.0,
            padding: 8.0,
            text: "#E8EDF2".into(),
            text_muted: "#8C99A6".into(),
            accent: "#C8AA6E".into(),
            good: "#4CC38A".into(),
            bad: "#F0605D".into(),
            ally: "#4FA3FF".into(),
            enemy: "#FF5C5C".into(),
            font_size: 15.0,
            title_font_size: 12.0,
            shadow: true,
        }
    }
}

/// Resolved, ready-to-draw style for one widget (theme + widget overrides).
#[derive(Clone, Debug)]
pub struct Style {
    pub background: Color32,
    pub border: Color32,
    pub border_width: f32,
    pub corner_radius: f32,
    pub padding: f32,
    pub text: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub good: Color32,
    pub bad: Color32,
    pub ally: Color32,
    pub enemy: Color32,
    pub font_size: f32,
    pub title_font_size: f32,
    pub shadow: bool,
}

/// Parse "#RGB", "#RGBA", "#RRGGBB" or "#RRGGBBAA".
pub fn parse_color(s: &str) -> Option<Color32> {
    let h = s.trim().trim_start_matches('#');
    let hex = |s: &str| u8::from_str_radix(s, 16).ok();
    let (r, g, b, a) = match h.len() {
        3 | 4 => {
            let d: Vec<u8> = h.chars().map(|c| c.to_digit(16).map(|v| v as u8 * 17)).collect::<Option<_>>()?;
            (d[0], d[1], d[2], *d.get(3).unwrap_or(&255))
        }
        6 => (hex(&h[0..2])?, hex(&h[2..4])?, hex(&h[4..6])?, 255),
        8 => (hex(&h[0..2])?, hex(&h[2..4])?, hex(&h[4..6])?, hex(&h[6..8])?),
        _ => return None,
    };
    Some(Color32::from_rgba_unmultiplied(r, g, b, a))
}

/// Color32 -> "#RRGGBBAA" (or "#RRGGBB" when opaque).
pub fn color_to_hex(c: Color32) -> String {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    if a == 255 {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
    }
}

fn color_or(s: &str, fallback: &str) -> Color32 {
    parse_color(s).or_else(|| parse_color(fallback)).unwrap_or(Color32::WHITE)
}

impl ThemeFile {
    pub fn to_style(&self) -> Style {
        let d = ThemeFile::default();
        Style {
            background: color_or(&self.background, &d.background),
            border: color_or(&self.border, &d.border),
            border_width: self.border_width.clamp(0.0, 10.0),
            corner_radius: self.corner_radius.clamp(0.0, 40.0),
            padding: self.padding.clamp(0.0, 40.0),
            text: color_or(&self.text, &d.text),
            text_muted: color_or(&self.text_muted, &d.text_muted),
            accent: color_or(&self.accent, &d.accent),
            good: color_or(&self.good, &d.good),
            bad: color_or(&self.bad, &d.bad),
            ally: color_or(&self.ally, &d.ally),
            enemy: color_or(&self.enemy, &d.enemy),
            font_size: self.font_size.clamp(6.0, 96.0),
            title_font_size: self.title_font_size.clamp(6.0, 96.0),
            shadow: self.shadow,
        }
    }

    /// Check a theme file for mistakes the user would want to know about.
    pub fn problems(&self) -> Vec<String> {
        let mut out = vec![];
        for (key, val) in [
            ("background", &self.background),
            ("border", &self.border),
            ("text", &self.text),
            ("text_muted", &self.text_muted),
            ("accent", &self.accent),
            ("good", &self.good),
            ("bad", &self.bad),
            ("ally", &self.ally),
            ("enemy", &self.enemy),
        ] {
            if parse_color(val).is_none() {
                out.push(format!("{key} = \"{val}\" is not a colour like \"#RRGGBB\" or \"#RRGGBBAA\""));
            }
        }
        out
    }
}

impl Style {
    /// The theme's style with one widget's overrides applied.
    pub fn for_widget(&self, w: &WidgetConfig, global_opacity: f32) -> Style {
        let mut s = self.clone();
        if let Some(v) = w.font_size {
            s.font_size = v.clamp(6.0, 96.0);
            s.title_font_size = (v * 0.8).max(6.0);
        }
        let over = |c: &mut Color32, v: &Option<String>| {
            if let Some(parsed) = v.as_deref().and_then(parse_color) {
                *c = parsed;
            }
        };
        over(&mut s.background, &w.background);
        over(&mut s.border, &w.border);
        over(&mut s.text, &w.text_color);
        over(&mut s.accent, &w.accent);
        if let Some(v) = w.border_width {
            s.border_width = v.clamp(0.0, 10.0);
        }
        if let Some(v) = w.corner_radius {
            s.corner_radius = v.clamp(0.0, 40.0);
        }
        if let Some(v) = w.padding {
            s.padding = v.clamp(0.0, 40.0);
        }
        let alpha = (w.opacity.unwrap_or(1.0) * global_opacity).clamp(0.0, 1.0);
        if alpha < 0.999 {
            for c in [
                &mut s.background,
                &mut s.border,
                &mut s.text,
                &mut s.text_muted,
                &mut s.accent,
                &mut s.good,
                &mut s.bad,
                &mut s.ally,
                &mut s.enemy,
            ] {
                *c = c.gamma_multiply(alpha);
            }
        }
        s
    }
}

/// All available themes: built-ins plus `*.toml` files in `themes_dir`.
/// Returns the themes and any problems found while loading them.
pub fn load_themes(themes_dir: Option<&Path>) -> (BTreeMap<String, ThemeFile>, Vec<String>) {
    let mut themes = BTreeMap::new();
    let mut errors = vec![];
    for (name, text) in BUILTIN_THEMES {
        match toml::from_str::<ThemeFile>(text) {
            Ok(t) => {
                themes.insert(name.to_string(), t);
            }
            Err(e) => errors.push(format!("built-in theme {name}: {e}")),
        }
    }
    if let Some(dir) = themes_dir {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("toml") {
                    continue;
                }
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else { continue };
                let parsed = std::fs::read_to_string(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|t| toml::from_str::<ThemeFile>(&t).map_err(|e| e.to_string()));
                match parsed {
                    Ok(t) => {
                        for p in t.problems() {
                            errors.push(format!("{}: {p}", path.display()));
                        }
                        themes.insert(stem.to_string(), t);
                    }
                    Err(e) => errors.push(format!("{}: {e}", path.display())),
                }
            }
        }
    }
    (themes, errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_colors() {
        assert_eq!(parse_color("#FF0000"), Some(Color32::from_rgb(255, 0, 0)));
        assert_eq!(parse_color("#f00"), Some(Color32::from_rgb(255, 0, 0)));
        assert_eq!(parse_color("00FF0080"), Some(Color32::from_rgba_unmultiplied(0, 255, 0, 128)));
        assert_eq!(parse_color("#12345"), None);
        assert_eq!(parse_color("#GG0000"), None);
    }

    #[test]
    fn hex_round_trip() {
        // Opaque colours round-trip exactly; translucent ones may move by 1
        // per channel because egui stores premultiplied alpha.
        assert_eq!(color_to_hex(parse_color("#C8AA6E").unwrap()), "#C8AA6E");
        let back = parse_color(&color_to_hex(parse_color("#0E1621CC").unwrap())).unwrap();
        let orig = parse_color("#0E1621CC").unwrap();
        for (a, b) in back.to_array().iter().zip(orig.to_array()) {
            assert!(a.abs_diff(b) <= 1);
        }
    }

    #[test]
    fn builtin_themes_are_valid() {
        let (themes, errors) = load_themes(None);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(themes.len(), BUILTIN_THEMES.len());
        for (name, t) in &themes {
            assert!(t.problems().is_empty(), "{name}: {:?}", t.problems());
            assert!(!t.name.is_empty(), "{name} has no display name");
        }
    }

    #[test]
    fn builtin_theme_files_have_every_key() {
        // A theme file that forgets a key silently falls back to defaults;
        // make sure the shipped ones are complete.
        for (name, text) in BUILTIN_THEMES {
            let table: toml::Table = toml::from_str(text).unwrap();
            for key in [
                "name", "background", "border", "border_width", "corner_radius", "padding", "text",
                "text_muted", "accent", "good", "bad", "ally", "enemy", "font_size",
                "title_font_size", "shadow",
            ] {
                assert!(table.contains_key(key), "{name} is missing {key}");
            }
            assert_eq!(table.len(), 16, "{name} has extra keys");
        }
    }
}
