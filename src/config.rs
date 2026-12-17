//! Configuration: everything the user can customize lives here.
//!
//! The config is a TOML file. Every field has a default, so a config file only
//! needs the values the user wants to change.

use crate::camps::{self, CampDef};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The fully commented reference config shipped with the app.
pub const DEFAULT_CONFIG_TOML: &str = include_str!("../assets/config.default.toml");

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub hotkeys: Hotkeys,
    pub timers: Timers,
    #[serde(rename = "widget")]
    pub widgets: Vec<WidgetConfig>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct General {
    /// Name of a built-in theme or a theme file (without .toml) in the `themes` folder.
    pub theme: String,
    /// Live Client Data API endpoint (only reachable while you are in a game).
    pub api_url: String,
    /// How often to ask the game for new data, in milliseconds.
    pub poll_interval_ms: u64,
    /// "auto": sample data while edit mode is on and no game is running.
    /// "always": always sample data. "never": never.
    pub demo_mode: DemoMode,
    /// Hide all widgets while no game is running (ignored in edit mode).
    pub hide_when_no_game: bool,
    /// Show short pop-up notes like "Config reloaded". Errors are always shown.
    pub show_notices: bool,
    /// Opacity of the whole overlay, 0.0 to 1.0.
    pub opacity: f32,
    /// Zoom factor for everything (1.0 = 100%).
    pub ui_scale: f32,
    /// Snap widgets to a grid while dragging them in edit mode.
    pub snap_to_grid: bool,
    /// Grid cell size in pixels.
    pub grid_size: f32,
    /// Optional .ttf/.otf font file used for all overlay text. Empty = built-in font.
    pub font_path: String,
    /// "auto": cover the primary monitor. "manual": use window_x/y/width/height.
    pub window_mode: WindowMode,
    pub window_x: f32,
    pub window_y: f32,
    pub window_width: f32,
    pub window_height: f32,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DemoMode {
    Auto,
    Always,
    Never,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WindowMode {
    Auto,
    Manual,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Hotkeys {
    /// Toggle edit mode (drag/resize widgets, settings panel).
    pub toggle_edit: String,
    /// Show/hide the whole overlay.
    pub toggle_visible: String,
    /// Reload config.toml and themes from disk.
    pub reload_config: String,
    /// Close the overlay. Empty = no hotkey.
    pub quit: String,
    /// Make camp timers clickable for a few seconds, to start a timer with the mouse.
    pub timer_clicks: String,
}

/// Settings for camp and objective timers (the camp_timers widget).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Timers {
    /// How long the timer_clicks hotkey keeps the timers clickable, in seconds.
    /// Every click restarts this wait. While it lasts, clicks do not reach the game.
    pub click_mode_secs: f32,
    /// Turn a timer's colour to "soon" this many seconds before it is up.
    pub soon_secs: f32,
    /// A hotkey per camp that starts (or restarts) its timer, e.g. blue = "Ctrl+Shift+1".
    pub hotkeys: BTreeMap<String, String>,
    /// Seconds until each camp comes back after it is killed. "elder" = Elder Dragon.
    pub respawn_secs: BTreeMap<String, f32>,
    /// When each camp first appears, on the game clock, in seconds.
    pub spawn_secs: BTreeMap<String, f32>,
    /// When an objective that spawns once leaves the map if nobody takes it.
    pub leave_secs: BTreeMap<String, f32>,
}

impl Default for Timers {
    fn default() -> Self {
        let mut respawn_secs: BTreeMap<String, f32> =
            camps::CAMPS.iter().filter(|c| c.respawn > 0.0).map(|c| (c.id.to_string(), c.respawn)).collect();
        respawn_secs.insert("elder".into(), camps::ELDER_RESPAWN);
        Self {
            click_mode_secs: 4.0,
            soon_secs: 30.0,
            hotkeys: camps::CAMPS.iter().map(|c| (c.id.to_string(), String::new())).collect(),
            respawn_secs,
            spawn_secs: camps::CAMPS.iter().map(|c| (c.id.to_string(), c.first_spawn)).collect(),
            leave_secs: camps::CAMPS.iter().filter(|c| c.leaves > 0.0).map(|c| (c.id.to_string(), c.leaves)).collect(),
        }
    }
}

impl Timers {
    pub fn respawn(&self, c: &CampDef) -> f32 {
        self.respawn_of(c.id, c.respawn)
    }

    pub fn respawn_of(&self, id: &str, default: f32) -> f32 {
        self.respawn_secs.get(id).copied().filter(|v| *v >= 0.0).unwrap_or(default)
    }

    pub fn spawn(&self, c: &CampDef) -> f32 {
        self.spawn_secs.get(c.id).copied().filter(|v| *v >= 0.0).unwrap_or(c.first_spawn)
    }

    pub fn leaves(&self, c: &CampDef) -> f32 {
        self.leave_secs.get(c.id).copied().filter(|v| *v >= 0.0).unwrap_or(c.leaves)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WidgetKind {
    /// Game clock (mm:ss).
    Clock,
    /// A list of "label: value" rows; pick rows with `fields`.
    Stats,
    /// Players of one or both teams with KDA, CS, level, respawn timers…
    Scoreboard,
    /// Kills, towers, dragons and barons per team.
    TeamScore,
    /// Recent game events (kills, objectives, turrets…).
    EventFeed,
    /// Your CS compared to a CS-per-minute goal, with a progress bar.
    CsTracker,
    /// Your own text with {placeholders}.
    CustomText,
    /// Jungle camp and objective timers.
    CampTimers,
}

impl WidgetKind {
    pub const ALL: [WidgetKind; 8] = [
        WidgetKind::Clock,
        WidgetKind::Stats,
        WidgetKind::Scoreboard,
        WidgetKind::TeamScore,
        WidgetKind::EventFeed,
        WidgetKind::CsTracker,
        WidgetKind::CustomText,
        WidgetKind::CampTimers,
    ];

    pub fn label(self) -> &'static str {
        match self {
            WidgetKind::Clock => "Clock",
            WidgetKind::Stats => "Stats",
            WidgetKind::Scoreboard => "Scoreboard",
            WidgetKind::TeamScore => "Team score",
            WidgetKind::EventFeed => "Event feed",
            WidgetKind::CsTracker => "CS tracker",
            WidgetKind::CustomText => "Custom text",
            WidgetKind::CampTimers => "Camp timers",
        }
    }

    /// The kind-specific options this kind uses (the others are left out when saving).
    pub fn option_keys(self) -> &'static [&'static str] {
        match self {
            WidgetKind::Clock | WidgetKind::TeamScore => &[],
            WidgetKind::Stats => &["fields", "columns"],
            WidgetKind::Scoreboard => &["scoreboard_columns", "show_allies", "show_enemies"],
            WidgetKind::EventFeed => &["max_events", "event_lifetime_secs", "event_types"],
            WidgetKind::CsTracker => &["cs_target"],
            WidgetKind::CustomText => &["text"],
            WidgetKind::CampTimers => &["camps", "columns", "hide_ready"],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct WidgetConfig {
    /// Unique name of the widget.
    pub id: String,
    pub kind: WidgetKind,
    pub enabled: bool,
    /// Heading shown at the top of the widget. Empty = no heading.
    pub title: String,
    /// Position of the top-left corner and size, in pixels.
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// Text alignment (clock, custom_text, team_score).
    pub align: Align,
    /// A hotkey that hides/shows just this widget while you play. Empty = none.
    /// Widgets can share a hotkey to hide/show them together.
    pub toggle_hotkey: String,

    // ---- Style overrides: leave out to use the theme's value ----
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_size: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_width: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corner_radius: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub padding: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,

    // ---- Options for specific widget kinds ----
    /// stats: which values to show, in order (see the variable list).
    pub fields: Vec<String>,
    /// stats: number of columns of rows.
    pub columns: u32,
    /// scoreboard: which columns to show, in order.
    pub scoreboard_columns: Vec<String>,
    /// scoreboard: show your team / the enemy team.
    pub show_allies: bool,
    pub show_enemies: bool,
    /// event_feed: how many events to list.
    pub max_events: usize,
    /// event_feed: hide events older than this many seconds of game time. 0 = keep.
    pub event_lifetime_secs: f32,
    /// event_feed: which event types to show. Empty = all.
    pub event_types: Vec<String>,
    /// cs_tracker: CS-per-minute goal.
    pub cs_target: f32,
    /// custom_text: the text, with {placeholders}.
    pub text: String,
    /// camp_timers: which camps and objectives to list, in order.
    pub camps: Vec<String>,
    /// camp_timers: only list camps with a running timer.
    pub hide_ready: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            general: General::default(),
            hotkeys: Hotkeys::default(),
            timers: Timers::default(),
            widgets: default_widgets(),
        }
    }
}

impl Default for General {
    fn default() -> Self {
        Self {
            theme: "midnight".into(),
            api_url: "https://127.0.0.1:2999/liveclientdata/allgamedata".into(),
            poll_interval_ms: 500,
            demo_mode: DemoMode::Auto,
            hide_when_no_game: true,
            show_notices: true,
            opacity: 1.0,
            ui_scale: 1.0,
            snap_to_grid: true,
            grid_size: 10.0,
            font_path: String::new(),
            window_mode: WindowMode::Auto,
            window_x: 0.0,
            window_y: 0.0,
            window_width: 1920.0,
            window_height: 1080.0,
        }
    }
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            toggle_edit: "Ctrl+Shift+E".into(),
            toggle_visible: "Ctrl+Shift+H".into(),
            reload_config: "Ctrl+Shift+R".into(),
            quit: String::new(),
            timer_clicks: "Ctrl+Shift+T".into(),
        }
    }
}

impl Default for WidgetConfig {
    fn default() -> Self {
        Self {
            id: "widget".into(),
            kind: WidgetKind::CustomText,
            enabled: true,
            title: String::new(),
            x: 100.0,
            y: 100.0,
            width: 200.0,
            height: 80.0,
            align: Align::Left,
            toggle_hotkey: String::new(),
            font_size: None,
            background: None,
            border: None,
            border_width: None,
            corner_radius: None,
            padding: None,
            text_color: None,
            accent: None,
            opacity: None,
            fields: vec![],
            columns: 1,
            scoreboard_columns: vec![
                "champion".into(),
                "level".into(),
                "kda".into(),
                "cs".into(),
                "respawn".into(),
            ],
            show_allies: true,
            show_enemies: true,
            max_events: 6,
            event_lifetime_secs: 0.0,
            event_types: vec![],
            cs_target: 8.0,
            text: String::new(),
            camps: camps::DEFAULT_CAMPS.iter().map(|s| s.to_string()).collect(),
            hide_ready: false,
        }
    }
}

impl WidgetConfig {
    /// A new widget of `kind` with sensible defaults for that kind.
    pub fn new_of_kind(kind: WidgetKind, id: String) -> Self {
        let base = WidgetConfig { id, kind, ..Default::default() };
        match kind {
            WidgetKind::Clock => WidgetConfig {
                title: String::new(),
                width: 120.0,
                height: 50.0,
                align: Align::Center,
                font_size: Some(26.0),
                ..base
            },
            WidgetKind::Stats => WidgetConfig {
                title: "My stats".into(),
                width: 200.0,
                height: 140.0,
                fields: ["kda", "cs", "cs_per_min", "gold", "kill_participation"]
                    .map(String::from)
                    .to_vec(),
                ..base
            },
            WidgetKind::Scoreboard => WidgetConfig {
                title: "Scoreboard".into(),
                width: 340.0,
                height: 290.0,
                ..base
            },
            WidgetKind::TeamScore => WidgetConfig {
                width: 260.0,
                height: 70.0,
                align: Align::Center,
                ..base
            },
            WidgetKind::EventFeed => WidgetConfig {
                title: "Events".into(),
                width: 280.0,
                height: 170.0,
                ..base
            },
            WidgetKind::CsTracker => WidgetConfig {
                title: "CS goal".into(),
                width: 220.0,
                height: 70.0,
                ..base
            },
            WidgetKind::CustomText => WidgetConfig {
                width: 220.0,
                height: 50.0,
                text: "{champion} · Lv {level} · {gold}g".into(),
                ..base
            },
            WidgetKind::CampTimers => WidgetConfig {
                title: "Timers".into(),
                width: 300.0,
                height: 165.0,
                columns: 2,
                ..base
            },
        }
    }
}

pub fn default_widgets() -> Vec<WidgetConfig> {
    vec![
        WidgetConfig {
            x: 900.0,
            y: 10.0,
            ..WidgetConfig::new_of_kind(WidgetKind::Clock, "clock".into())
        },
        WidgetConfig {
            x: 20.0,
            y: 300.0,
            ..WidgetConfig::new_of_kind(WidgetKind::Stats, "my_stats".into())
        },
        WidgetConfig {
            id: "champion_stats".into(),
            title: "Champion".into(),
            x: 20.0,
            y: 450.0,
            width: 220.0,
            height: 120.0,
            columns: 2,
            fields: ["ad", "ap", "armor", "mr", "attack_speed", "move_speed", "ability_haste", "crit"]
                .map(String::from)
                .to_vec(),
            ..WidgetConfig::new_of_kind(WidgetKind::Stats, String::new())
        },
        WidgetConfig {
            x: 1560.0,
            y: 120.0,
            enabled: false,
            ..WidgetConfig::new_of_kind(WidgetKind::Scoreboard, "scoreboard".into())
        },
        WidgetConfig {
            x: 830.0,
            y: 70.0,
            ..WidgetConfig::new_of_kind(WidgetKind::TeamScore, "team_score".into())
        },
        WidgetConfig {
            x: 20.0,
            y: 120.0,
            event_lifetime_secs: 120.0,
            ..WidgetConfig::new_of_kind(WidgetKind::EventFeed, "events".into())
        },
        WidgetConfig {
            x: 20.0,
            y: 590.0,
            ..WidgetConfig::new_of_kind(WidgetKind::CsTracker, "cs_goal".into())
        },
        WidgetConfig {
            x: 20.0,
            y: 670.0,
            enabled: false,
            ..WidgetConfig::new_of_kind(WidgetKind::CustomText, "note".into())
        },
        WidgetConfig {
            x: 1600.0,
            y: 430.0,
            ..WidgetConfig::new_of_kind(WidgetKind::CampTimers, "timers".into())
        },
    ]
}

impl Config {
    pub fn from_toml(text: &str) -> Result<Self, String> {
        toml::from_str::<Config>(text).map_err(|e| e.to_string())
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("could not read {}: {e}", path.display()))?;
        Self::from_toml(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The config as TOML text. Each widget lists only the options its kind uses,
    /// so the file stays short and easy to read.
    pub fn to_toml(&self) -> Result<String, String> {
        let mut v = toml::Value::try_from(self).map_err(|e| e.to_string())?;
        let all_keys: Vec<&str> = WidgetKind::ALL.iter().flat_map(|k| k.option_keys().iter().copied()).collect();
        if let Some(list) = v.get_mut("widget").and_then(|w| w.as_array_mut()) {
            for (table, w) in list.iter_mut().zip(&self.widgets) {
                if let Some(table) = table.as_table_mut() {
                    let keep = w.kind.option_keys();
                    table.retain(|k, _| !all_keys.contains(&k) || keep.contains(&k));
                }
            }
        }
        toml::to_string_pretty(&v).map_err(|e| e.to_string())
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let body = self.to_toml()?;
        let text = format!(
            "# Glance config. Saved from the in-game editor.\n\
             # Every option is explained in config.reference.toml (same folder).\n\n{body}"
        );
        std::fs::write(path, text).map_err(|e| format!("could not write {}: {e}", path.display()))
    }

    /// Make values safe to use (no zero sizes, unique ids, …).
    pub fn sanitize(&mut self) {
        let g = &mut self.general;
        g.poll_interval_ms = g.poll_interval_ms.clamp(100, 10_000);
        g.opacity = g.opacity.clamp(0.05, 1.0);
        g.ui_scale = g.ui_scale.clamp(0.5, 3.0);
        g.grid_size = g.grid_size.clamp(2.0, 200.0);
        self.timers.click_mode_secs = self.timers.click_mode_secs.clamp(1.0, 30.0);
        self.timers.soon_secs = self.timers.soon_secs.clamp(0.0, 300.0);
        let mut seen = std::collections::HashSet::new();
        for (i, w) in self.widgets.iter_mut().enumerate() {
            w.width = w.width.max(20.0);
            w.height = w.height.max(16.0);
            w.columns = w.columns.clamp(1, 6);
            if w.id.trim().is_empty() || !seen.insert(w.id.clone()) {
                w.id = format!("{}_{i}", w.id.trim().trim_end_matches('_'));
                w.id = w.id.trim_start_matches('_').to_string();
                seen.insert(w.id.clone());
            }
        }
    }
}

/// Where config.toml lives.
///
/// 1. `--config <path>` on the command line.
/// 2. `config.toml` next to the program (portable mode), if it exists.
/// 3. The per-user config folder (e.g. `%APPDATA%\Glance\config\config.toml` on Windows).
pub fn resolve_config_path(cli: Option<PathBuf>) -> PathBuf {
    if let Some(p) = cli {
        return p;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let portable = dir.join("config.toml");
            if portable.exists() {
                return portable;
            }
        }
    }
    if let Some(dirs) = directories::ProjectDirs::from("", "", "Glance") {
        let path = dirs.config_dir().join("config.toml");
        if let Some(old) = directories::ProjectDirs::from("", "", OLD_NAME) {
            migrate_old_config(old.config_dir(), &path);
        }
        return path;
    }
    PathBuf::from("config.toml")
}

/// The app's name before it was renamed to Glance.
const OLD_NAME: &str = "lol-overlay";

/// Bring the settings over from the folder of the old name, once: only when the
/// new folder has no config.toml yet. The old folder is left as it was.
fn migrate_old_config(old_dir: &Path, new_config: &Path) {
    let old_config = old_dir.join("config.toml");
    if new_config.exists() || !old_config.exists() {
        return;
    }
    let Some(new_dir) = new_config.parent() else { return };
    if std::fs::create_dir_all(new_dir.join("themes")).is_err() {
        return;
    }
    let _ = std::fs::copy(&old_config, new_config);
    if let Ok(entries) = std::fs::read_dir(old_dir.join("themes")) {
        for e in entries.flatten().filter(|e| e.path().is_file()) {
            let _ = std::fs::copy(e.path(), new_dir.join("themes").join(e.file_name()));
        }
    }
}

/// Create config.toml from the reference file on first run, and always refresh
/// config.reference.toml so the docs match this version of the app.
pub fn ensure_files(config_path: &Path) -> std::io::Result<bool> {
    let dir = config_path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    std::fs::create_dir_all(dir.join("themes"))?;
    let _ = std::fs::write(dir.join("config.reference.toml"), DEFAULT_CONFIG_TOML);
    let created = !config_path.exists();
    if created {
        std::fs::write(config_path, DEFAULT_CONFIG_TOML)?;
    }
    Ok(created)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_config_matches_defaults() {
        let parsed = Config::from_toml(DEFAULT_CONFIG_TOML).expect("config.default.toml parses");
        let def = Config::default();
        assert_eq!(parsed.general, def.general);
        assert_eq!(parsed.hotkeys, def.hotkeys);
        assert_eq!(parsed.timers, def.timers);
        assert_eq!(parsed.widgets.len(), def.widgets.len());
        for (a, b) in parsed.widgets.iter().zip(&def.widgets) {
            assert_eq!(a, b, "widget {} differs", b.id);
        }
    }

    #[test]
    #[ignore]
    fn print_default_toml() {
        println!("{}", Config::default().to_toml().unwrap());
    }

    #[test]
    fn empty_file_gives_defaults() {
        assert_eq!(Config::from_toml("").unwrap(), Config::default());
    }

    #[test]
    fn save_round_trips() {
        let mut c = Config::default();
        c.widgets[0].background = Some("#11223344".into());
        c.timers.hotkeys.insert("blue".into(), "Ctrl+Shift+1".into());
        let text = c.to_toml().unwrap();
        assert_eq!(Config::from_toml(&text).unwrap(), c);
    }

    #[test]
    fn saved_widgets_list_only_their_options() {
        let text = Config::default().to_toml().unwrap();
        let v: toml::Value = toml::from_str(&text).unwrap();
        let widgets = v["widget"].as_array().unwrap();
        let clock = widgets.iter().find(|w| w["id"].as_str() == Some("clock")).unwrap();
        assert!(clock.get("fields").is_none() && clock.get("camps").is_none());
        let stats = widgets.iter().find(|w| w["id"].as_str() == Some("my_stats")).unwrap();
        assert!(stats.get("fields").is_some() && stats.get("scoreboard_columns").is_none());
        let timers = widgets.iter().find(|w| w["kind"].as_str() == Some("camp_timers")).unwrap();
        assert!(timers.get("camps").is_some() && timers.get("text").is_none());
        // Keys keep the order of the struct, not alphabetical order.
        assert!(text.find("id = \"clock\"").unwrap() < text.find("kind = \"clock\"").unwrap());
    }

    #[test]
    fn sanitize_fixes_ids_and_sizes() {
        let mut c = Config::default();
        c.widgets[1].id = c.widgets[0].id.clone();
        c.widgets[2].width = -5.0;
        c.sanitize();
        let ids: std::collections::HashSet<_> = c.widgets.iter().map(|w| &w.id).collect();
        assert_eq!(ids.len(), c.widgets.len());
        assert!(c.widgets[2].width >= 20.0);
    }

    #[test]
    fn old_settings_are_brought_over_once() {
        let base = std::env::temp_dir().join(format!("glance-migrate-{}", std::process::id()));
        let (old, new) = (base.join("old"), base.join("new"));
        std::fs::create_dir_all(old.join("themes")).unwrap();
        std::fs::write(old.join("config.toml"), "[general]\ntheme = \"frost\"\n").unwrap();
        std::fs::write(old.join("themes").join("mine.toml"), "name = \"Mine\"\n").unwrap();
        let new_config = new.join("config.toml");
        migrate_old_config(&old, &new_config);
        assert_eq!(Config::load(&new_config).unwrap().general.theme, "frost");
        assert!(new.join("themes").join("mine.toml").exists());
        // Never overwrites settings that are already in the new folder.
        std::fs::write(&new_config, "[general]\ntheme = \"neon\"\n").unwrap();
        migrate_old_config(&old, &new_config);
        assert_eq!(Config::load(&new_config).unwrap().general.theme, "neon");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn friendly_error_on_bad_value() {
        let err = Config::from_toml("[general]\nopacity = \"high\"\n").unwrap_err();
        assert!(err.contains("opacity"), "{err}");
    }
}
