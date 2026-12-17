//! The overlay window: drawing widgets, edit mode, hotkeys and config reloading.

use crate::camps;
use crate::config::{Align, Config, DemoMode, Timers, WidgetConfig, WidgetKind, WindowMode};
use crate::game::{self, AllGameData, PollSettings, Poller, Status};
use crate::theme::{self, color_to_hex, parse_color, ThemeFile};
use crate::vars;
use crate::widgets::{self, DrawCtx, EVENT_TYPES, SCOREBOARD_COLUMNS};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
    ViewportCommand,
};
use global_hotkey::{hotkey::HotKey, GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Debug, PartialEq)]
enum Action {
    ToggleEdit,
    ToggleVisible,
    Reload,
    Quit,
    /// Make camp timers clickable for a few seconds.
    TimerClicks,
    /// Start (or restart) the timer of this camp.
    Camp(String),
    /// Hide/show this widget (by id) while playing.
    ToggleWidget(String),
}

/// The notice Riot asks third-party apps to show.
pub const LEGAL_NOTICE: &str = "Glance isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.";

struct Message {
    text: String,
    error: bool,
    until: Instant,
}

/// State of a drag in edit mode.
#[derive(Clone, Copy)]
struct Drag {
    index: usize,
    resize: bool,
    start_pointer: Pos2,
    start_rect: Rect,
}

pub struct StartOptions {
    pub config_path: PathBuf,
    pub config: Config,
    pub load_error: Option<String>,
    pub first_run: bool,
    pub start_in_edit: bool,
    pub force_demo: bool,
}

pub struct OverlayApp {
    config_path: PathBuf,
    config: Config,
    /// The config as it is on disk; edits differ from it until saved.
    saved: Config,
    config_mtime: Option<SystemTime>,
    last_file_check: Instant,
    themes: BTreeMap<String, ThemeFile>,
    poller: Poller,
    edit_mode: bool,
    visible: bool,
    force_demo: bool,
    started: Instant,
    messages: Vec<Message>,
    // Hotkeys
    hotkey_manager: Option<GlobalHotKeyManager>,
    registered: Vec<HotKey>,
    hotkey_actions: HashMap<u32, Vec<Action>>,
    hotkey_rx: Receiver<GlobalHotKeyEvent>,
    hotkey_errors: Vec<String>,
    /// The hotkey settings that are registered right now.
    hotkey_snapshot: Vec<(String, String)>,
    // Camp timers
    /// Timers the player started: camp id -> game time when the camp is back.
    manual_timers: HashMap<String, f64>,
    last_game_time: f64,
    /// The next dragon is the Elder (so a manual dragon timer uses its respawn time).
    last_data_has_elder: bool,
    /// While set (and in the future), camp timers can be clicked.
    click_until: Option<Instant>,
    /// Widgets hidden with their own hotkey (until shown again or restart).
    hidden: HashSet<String>,
    // Window
    applied_window: Option<(WindowMode, [f32; 4])>,
    passthrough: Option<bool>,
    applied_zoom: f32,
    applied_font: Option<String>,
    // Editor
    selected: Option<usize>,
    drag: Option<Drag>,
    new_kind: WidgetKind,
    reload_blocked_notice: bool,
}

impl OverlayApp {
    pub fn new(cc: &eframe::CreationContext<'_>, opts: StartOptions) -> Self {
        let ctx = cc.egui_ctx.clone();
        // Transparent background everywhere.
        ctx.all_styles_mut(|s| {
            s.visuals.window_shadow = egui::Shadow::NONE;
            s.visuals.panel_fill = Color32::TRANSPARENT;
        });

        let mut config = opts.config;
        config.sanitize();
        let poller = {
            let ctx = ctx.clone();
            Poller::start(poll_settings(&config), move || ctx.request_repaint())
        };

        // Forward hotkey presses to a channel and wake the UI immediately.
        let (tx, rx) = channel();
        {
            let ctx = ctx.clone();
            GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
                let _ = tx.send(e);
                ctx.request_repaint();
            }));
        }
        let (hotkey_manager, manager_error) = match GlobalHotKeyManager::new() {
            Ok(m) => (Some(m), None),
            Err(e) => (None, Some(format!("Global hotkeys are not available: {e}"))),
        };

        let mut app = Self {
            config_mtime: file_mtime(&opts.config_path),
            config_path: opts.config_path,
            saved: config.clone(),
            config,
            last_file_check: Instant::now(),
            themes: BTreeMap::new(),
            poller,
            edit_mode: opts.start_in_edit,
            visible: true,
            force_demo: opts.force_demo,
            started: Instant::now(),
            messages: vec![],
            hotkey_manager,
            registered: vec![],
            hotkey_actions: HashMap::new(),
            hotkey_rx: rx,
            hotkey_errors: manager_error.into_iter().collect(),
            hotkey_snapshot: vec![],
            manual_timers: HashMap::new(),
            last_game_time: 0.0,
            last_data_has_elder: false,
            click_until: None,
            hidden: HashSet::new(),
            applied_window: None,
            passthrough: None,
            applied_zoom: 0.0,
            applied_font: None,
            selected: None,
            drag: None,
            new_kind: WidgetKind::Stats,
            reload_blocked_notice: false,
        };
        app.reload_themes();
        app.register_hotkeys();
        if let Some(e) = opts.load_error {
            app.error(format!("Config error, using defaults: {e}"));
        }
        if opts.first_run {
            app.info(format!("Created {}", app.config_path.display()));
            app.edit_mode = true;
        }
        if !app.hotkey_errors.is_empty() && app.hotkey_manager.is_none() {
            // Without hotkeys there is no other way to reach the settings.
            app.edit_mode = true;
        }
        app
    }

    // ---------- messages ----------

    fn info(&mut self, text: impl Into<String>) {
        if !self.config.general.show_notices {
            return;
        }
        let text = text.into();
        // A repeated note replaces the old one instead of stacking up.
        self.messages.retain(|m| m.error || m.text != text);
        self.messages.push(Message { text, error: false, until: Instant::now() + Duration::from_millis(2500) });
    }

    fn error(&mut self, text: impl Into<String>) {
        self.messages.push(Message { text: text.into(), error: true, until: Instant::now() + Duration::from_secs(12) });
    }

    // ---------- config & themes ----------

    fn themes_dir(&self) -> PathBuf {
        self.config_path.parent().map(|p| p.join("themes")).unwrap_or_else(|| PathBuf::from("themes"))
    }

    fn reload_themes(&mut self) {
        let (themes, errors) = theme::load_themes(Some(&self.themes_dir()));
        self.themes = themes;
        for e in errors {
            self.error(e);
        }
        if !self.themes.contains_key(&self.config.general.theme) {
            let name = self.config.general.theme.clone();
            self.error(format!("Theme \"{name}\" not found; using midnight. Themes: {}", self.theme_names().join(", ")));
        }
    }

    fn theme_names(&self) -> Vec<String> {
        self.themes.keys().cloned().collect()
    }

    fn current_theme(&self) -> ThemeFile {
        self.themes
            .get(&self.config.general.theme)
            .or_else(|| self.themes.get("midnight"))
            .cloned()
            .unwrap_or_default()
    }

    fn dirty(&self) -> bool {
        self.config != self.saved
    }

    fn reload_config(&mut self, manual: bool) {
        match Config::load(&self.config_path) {
            Ok(mut c) => {
                c.sanitize();
                self.config = c.clone();
                self.saved = c;
                self.selected = self.selected.filter(|i| *i < self.config.widgets.len());
                self.reload_themes();
                self.register_hotkeys_if_changed();
                *self.poller.settings.lock().unwrap() = poll_settings(&self.config);
                self.info(if manual { "Config reloaded" } else { "Config changed on disk — reloaded" });
            }
            Err(e) => self.error(format!("Config not loaded (keeping the previous one): {e}")),
        }
        self.config_mtime = file_mtime(&self.config_path);
        self.reload_blocked_notice = false;
    }

    fn save_config(&mut self) {
        self.config.sanitize();
        match self.config.save(&self.config_path) {
            Ok(()) => {
                self.saved = self.config.clone();
                self.config_mtime = file_mtime(&self.config_path);
                self.info(format!("Saved {}", self.config_path.display()));
                self.register_hotkeys_if_changed();
            }
            Err(e) => self.error(e),
        }
    }

    /// Reload config.toml when it changes on disk (checked once a second).
    fn watch_config_file(&mut self) {
        if self.last_file_check.elapsed() < Duration::from_secs(1) {
            return;
        }
        self.last_file_check = Instant::now();
        let mtime = file_mtime(&self.config_path);
        if mtime.is_some() && mtime != self.config_mtime {
            if self.dirty() {
                if !self.reload_blocked_notice {
                    self.error("config.toml changed on disk, but you have unsaved edits. Press Revert to load the file, or Save to overwrite it.");
                    self.reload_blocked_notice = true;
                }
            } else {
                self.reload_config(false);
            }
        }
    }

    // ---------- hotkeys ----------

    /// Every hotkey in the config: (setting name, key text, what it does).
    fn hotkey_list(&self) -> Vec<(String, String, Action)> {
        let h = &self.config.hotkeys;
        let mut list = vec![
            ("toggle_edit".to_string(), h.toggle_edit.clone(), Action::ToggleEdit),
            ("toggle_visible".to_string(), h.toggle_visible.clone(), Action::ToggleVisible),
            ("reload_config".to_string(), h.reload_config.clone(), Action::Reload),
            ("quit".to_string(), h.quit.clone(), Action::Quit),
            ("timer_clicks".to_string(), h.timer_clicks.clone(), Action::TimerClicks),
        ];
        for (id, key) in &self.config.timers.hotkeys {
            list.push((format!("timers.hotkeys.{id}"), key.clone(), Action::Camp(id.clone())));
        }
        for w in &self.config.widgets {
            list.push((format!("{} toggle_hotkey", w.id), w.toggle_hotkey.clone(), Action::ToggleWidget(w.id.clone())));
        }
        list.retain(|(_, key, _)| !key.trim().is_empty());
        list
    }

    fn register_hotkeys_if_changed(&mut self) {
        let now: Vec<(String, String)> = self.hotkey_list().into_iter().map(|(n, k, _)| (n, k)).collect();
        if now != self.hotkey_snapshot {
            self.register_hotkeys();
        }
    }

    fn register_hotkeys(&mut self) {
        let list = self.hotkey_list();
        self.hotkey_snapshot = list.iter().map(|(n, k, _)| (n.clone(), k.clone())).collect();
        let Some(manager) = &self.hotkey_manager else { return };
        let _ = manager.unregister_all(&self.registered);
        self.registered.clear();
        self.hotkey_actions.clear();
        self.hotkey_errors.clear();
        for (name, text, action) in list {
            match text.trim().parse::<HotKey>() {
                Ok(hk) => {
                    // The same key can be used for several things (e.g. to hide
                    // a group of widgets at once): register it once.
                    if let Some(actions) = self.hotkey_actions.get_mut(&hk.id()) {
                        actions.push(action);
                        continue;
                    }
                    match manager.register(hk) {
                        Ok(()) => {
                            self.registered.push(hk);
                            self.hotkey_actions.insert(hk.id(), vec![action]);
                        }
                        Err(e) => self.hotkey_errors.push(format!(
                            "Hotkey {text} ({name}) could not be set up: another program is probably using it. Pick another one. ({e})"
                        )),
                    }
                }
                Err(e) => self.hotkey_errors.push(format!("{name} = \"{text}\" is not a valid hotkey: {e}")),
            }
        }
        for e in self.hotkey_errors.clone() {
            self.error(e);
        }
    }

    fn handle_hotkeys(&mut self, ctx: &egui::Context, have_data: bool, game_time: f64) {
        while let Ok(ev) = self.hotkey_rx.try_recv() {
            if ev.state != HotKeyState::Pressed {
                continue;
            }
            for action in self.hotkey_actions.get(&ev.id).cloned().unwrap_or_default() {
                match action {
                    Action::ToggleEdit => self.set_edit_mode(ctx, !self.edit_mode),
                    Action::ToggleVisible => {
                        self.visible = !self.visible;
                        self.info(if self.visible { "Overlay shown" } else { "Overlay hidden" });
                    }
                    Action::Reload => self.reload_config(true),
                    Action::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
                    Action::TimerClicks => self.toggle_timer_clicks(),
                    Action::Camp(id) => {
                        if have_data {
                            self.start_camp_timer(&id, game_time);
                        } else {
                            self.info("Camp timers start once a game is running");
                        }
                    }
                    Action::ToggleWidget(id) => {
                        let shown = !self.hidden.remove(&id);
                        if shown {
                            self.hidden.insert(id.clone());
                        }
                        self.info(format!("{id} {}", if shown { "hidden" } else { "shown" }));
                    }
                }
            }
        }
    }

    // ---------- camp timers ----------

    fn start_camp_timer(&mut self, id: &str, game_time: f64) {
        let Some(def) = camps::find(id) else { return };
        let mut secs = self.config.timers.respawn(def);
        if def.id == "dragon" && self.last_data_has_elder {
            secs = self.config.timers.respawn_of("elder", camps::ELDER_RESPAWN);
        }
        if secs <= 0.0 {
            self.info(format!("{} does not come back", def.label));
            return;
        }
        self.manual_timers.insert(id.to_string(), game_time + secs as f64);
        self.info(format!("{} timer started ({})", def.label, vars::format_time(secs as f64)));
    }

    fn timer_clicks_active(&self) -> bool {
        !self.edit_mode && self.click_until.is_some_and(|u| Instant::now() < u)
    }

    fn toggle_timer_clicks(&mut self) {
        if self.timer_clicks_active() {
            self.click_until = None;
            self.info("Timer clicks off: clicks go to the game again");
            return;
        }
        let has_widget = self
            .config
            .widgets
            .iter()
            .any(|w| w.enabled && w.kind == WidgetKind::CampTimers && !self.hidden.contains(&w.id));
        if !has_widget {
            self.error("No camp timers on screen. Add a \"Camp timers\" widget in edit mode first.");
            return;
        }
        self.visible = true;
        self.click_until = Some(Instant::now() + Duration::from_secs_f32(self.config.timers.click_mode_secs));
    }

    fn set_edit_mode(&mut self, ctx: &egui::Context, on: bool) {
        if on == self.edit_mode {
            return;
        }
        self.edit_mode = on;
        self.drag = None;
        if on {
            self.visible = true;
            self.click_until = None;
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        } else if self.dirty() {
            self.save_config();
        } else {
            self.register_hotkeys_if_changed();
        }
    }

    // ---------- window ----------

    fn apply_window_settings(&mut self, ctx: &egui::Context) {
        let g = &self.config.general;
        let wanted = match g.window_mode {
            WindowMode::Manual => Some([g.window_x, g.window_y, g.window_width.max(100.0), g.window_height.max(100.0)]),
            WindowMode::Auto => ctx
                .input(|i| i.viewport().monitor_size)
                .filter(|s| s.x > 0.0 && s.y > 0.0)
                .map(|s| [0.0, 0.0, s.x, s.y]),
        };
        if let Some(r) = wanted {
            let key = (g.window_mode, r);
            if self.applied_window != Some(key) {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(r[0], r[1])));
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(r[2], r[3])));
                self.applied_window = Some(key);
            }
        }
        // Clicks go through the overlay except in edit mode and while camp
        // timers are clickable.
        let pass = !self.edit_mode && !self.timer_clicks_active();
        if self.passthrough != Some(pass) {
            ctx.send_viewport_cmd(ViewportCommand::MousePassthrough(pass));
            self.passthrough = Some(pass);
        }
        if (self.applied_zoom - g.ui_scale).abs() > f32::EPSILON {
            ctx.set_zoom_factor(g.ui_scale);
            self.applied_zoom = g.ui_scale;
        }
        if self.applied_font.as_deref() != Some(g.font_path.as_str()) {
            let path = g.font_path.clone();
            self.applied_font = Some(path.clone());
            let mut fonts = egui::FontDefinitions::default();
            if !path.trim().is_empty() {
                match std::fs::read(path.trim()) {
                    Ok(bytes) => {
                        fonts.font_data.insert("custom".into(), egui::FontData::from_owned(bytes).into());
                        for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                            fonts.families.entry(fam).or_default().insert(0, "custom".into());
                        }
                    }
                    Err(e) => self.error(format!("font_path \"{path}\": {e}")),
                }
            }
            ctx.set_fonts(fonts);
        }
    }

    // ---------- data ----------

    fn current_data(&self) -> (Option<AllGameData>, f64, Status) {
        let shared = self.poller.shared.lock().unwrap().clone();
        let demo = || {
            let d = game::demo_data(self.started.elapsed().as_secs_f64());
            let t = d.game_data.game_time;
            (Some(d), t)
        };
        let (data, t) = match self.config.general.demo_mode {
            _ if self.force_demo => demo(),
            DemoMode::Always => demo(),
            _ if shared.status == Status::InGame && shared.data.is_some() => {
                let d = shared.data.unwrap();
                // Advance the clock between polls so it ticks smoothly.
                let since = shared.received.elapsed().as_secs_f64().min(3.0);
                let t = d.game_data.game_time + since;
                (Some(d), t)
            }
            DemoMode::Auto if self.edit_mode => demo(),
            _ => (None, 0.0),
        };
        (data, t, shared.status)
    }
}

fn poll_settings(c: &Config) -> PollSettings {
    PollSettings { url: c.general.api_url.clone(), interval: Duration::from_millis(c.general.poll_interval_ms) }
}

fn file_mtime(p: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

fn snap(v: f32, grid: f32, on: bool) -> f32 {
    if on { (v / grid).round() * grid } else { v.round() }
}

fn widget_rect(w: &WidgetConfig) -> Rect {
    Rect::from_min_size(Pos2::new(w.x, w.y), Vec2::new(w.width, w.height))
}

/// Where a widget is drawn: its configured rect, pushed back inside the screen
/// if it would hang off an edge (e.g. a layout made for a bigger screen, or
/// Windows display scaling above 100%).
fn placed_rect(w: &WidgetConfig, screen: Rect) -> Rect {
    let r = widget_rect(w);
    if screen.width() < 50.0 || screen.height() < 50.0 {
        return r;
    }
    let size = r.size().min(screen.size());
    let x = r.left().min(screen.right() - size.x).max(screen.left());
    let y = r.top().min(screen.bottom() - size.y).max(screen.top());
    Rect::from_min_size(Pos2::new(x, y), size)
}

impl eframe::App for OverlayApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let (data, game_time, status) = self.current_data();
        if let Some(d) = &data {
            // A new game (the clock went back): forget the old camp timers.
            if game_time + 10.0 < self.last_game_time {
                self.manual_timers.clear();
            }
            self.last_game_time = game_time;
            self.last_data_has_elder = camps::next_is_elder(d);
        }
        self.handle_hotkeys(&ctx, data.is_some(), game_time);
        if self.click_until.is_some() && !self.timer_clicks_active() {
            self.click_until = None;
            if !self.edit_mode {
                self.info("Timer clicks off: clicks go to the game again");
            }
        }
        self.watch_config_file();
        self.apply_window_settings(&ctx);
        // Clicking the overlay must never take the keyboard away from the game.
        platform::keep_game_focused(frame, !self.edit_mode);

        // The visible area: the window, limited to the monitor in "auto" mode
        // (the window can briefly be bigger than the monitor at start-up).
        let mut screen = ui.max_rect();
        if self.config.general.window_mode == WindowMode::Auto {
            if let Some(m) = ctx.input(|i| i.viewport().monitor_size).filter(|m| m.x > 0.0 && m.y > 0.0) {
                screen = screen.intersect(Rect::from_min_size(Pos2::ZERO, m));
            }
        }

        if self.edit_mode {
            self.draw_edit_background(ui, screen);
        }

        let show = self.visible && (self.edit_mode || data.is_some() || !self.config.general.hide_when_no_game);
        if show {
            let waiting = match &status {
                Status::Starting => "Connecting…".to_string(),
                Status::NoGame => "Waiting for a game…".to_string(),
                Status::InGame => String::new(),
                Status::Error(e) => e.clone(),
            };
            let cx = DrawCtx {
                data: data.as_ref(),
                game_time,
                waiting_text: &waiting,
                manual_timers: &self.manual_timers,
                timers: &self.config.timers,
            };
            let base = self.current_theme().to_style();
            let mut hits = vec![];
            for w in self.config.widgets.iter().filter(|w| w.enabled) {
                if !self.edit_mode && self.hidden.contains(&w.id) {
                    continue;
                }
                let st = base.for_widget(w, self.config.general.opacity);
                hits.extend(widgets::draw(ui, placed_rect(w, screen), w, &st, &cx));
            }
            if self.timer_clicks_active() && data.is_some() {
                self.timer_click_interactions(ui, screen, &hits, game_time, base.accent);
            }
        }

        if self.edit_mode {
            self.edit_interactions(ui, screen);
            self.settings_window(&ctx, &status, data.is_some(), game_time);
        }
        self.draw_messages(ui, screen);

        // Keep the clock ticking and hotkeys responsive without burning CPU.
        let idle = !self.edit_mode && data.is_none();
        ctx.request_repaint_after(Duration::from_millis(if idle { 500 } else { 250 }));
    }
}

// ================= edit mode =================

impl OverlayApp {
    /// Timer-click mode: each camp row is a button. Left click starts the
    /// timer, right click clears it.
    fn timer_click_interactions(&mut self, ui: &mut egui::Ui, screen: Rect, hits: &[widgets::Hit], t: f64, accent: Color32) {
        let mut clicked = None;
        for (n, (id, rect)) in hits.iter().enumerate() {
            let r = ui.interact(*rect, ui.scope_id().with(("camp", n)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let stroke = if r.hovered() { Stroke::new(2.0, accent) } else { Stroke::new(1.0, accent.gamma_multiply(0.5)) };
            ui.painter().rect_stroke(*rect, CornerRadius::same(3), stroke, StrokeKind::Outside);
            if r.clicked() {
                clicked = Some((id.clone(), true));
            } else if r.secondary_clicked() {
                clicked = Some((id.clone(), false));
            }
        }
        if let Some((id, start)) = clicked {
            if start {
                self.start_camp_timer(&id, t);
            } else if self.manual_timers.remove(&id).is_some() {
                self.info("Timer cleared");
            }
            self.click_until = Some(Instant::now() + Duration::from_secs_f32(self.config.timers.click_mode_secs));
        }
        let left = self.click_until.map(|u| u.saturating_duration_since(Instant::now()).as_secs_f32()).unwrap_or(0.0);
        let text = format!(
            "TIMER CLICKS: click a camp to start its timer, right-click to clear it. Clicks go back to the game in {:.0} s{}",
            left.ceil(),
            if self.config.hotkeys.timer_clicks.is_empty() { String::new() } else { format!(" (or press {})", self.config.hotkeys.timer_clicks) }
        );
        let p = ui.painter();
        let galley = p.layout_no_wrap(text, egui::FontId::proportional(15.0), Color32::WHITE);
        let size = galley.size() + Vec2::new(24.0, 14.0);
        let rect = Rect::from_min_size(Pos2::new(screen.center().x - size.x / 2.0, screen.bottom() - size.y - 40.0), size);
        p.rect_filled(rect, CornerRadius::same(6), Color32::from_rgba_unmultiplied(20, 24, 32, 235));
        p.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.5, accent), StrokeKind::Inside);
        p.galley(rect.min + Vec2::new(12.0, 7.0), galley, Color32::WHITE);
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }

    fn draw_edit_background(&self, ui: &egui::Ui, screen: Rect) {
        let p = ui.painter();
        p.rect_filled(screen, 0.0, Color32::from_black_alpha(70));
        let g = &self.config.general;
        if g.snap_to_grid && g.grid_size >= 8.0 {
            let dot = Color32::from_white_alpha(28);
            let step = g.grid_size * (40.0 / g.grid_size).ceil().max(1.0);
            let mut x = screen.left();
            while x < screen.right() {
                let mut y = screen.top();
                while y < screen.bottom() {
                    p.circle_filled(Pos2::new(x, y), 1.0, dot);
                    y += step;
                }
                x += step;
            }
        }
        let hint = format!(
            "EDIT MODE — drag widgets to move, drag the corner to resize. {} to leave (saves automatically).",
            if self.config.hotkeys.toggle_edit.is_empty() { "Use the settings panel".to_string() } else { self.config.hotkeys.toggle_edit.clone() }
        );
        p.text(
            Pos2::new(screen.center().x, screen.bottom() - 24.0),
            egui::Align2::CENTER_CENTER,
            hint,
            egui::FontId::proportional(14.0),
            Color32::from_white_alpha(220),
        );
    }

    fn edit_interactions(&mut self, ui: &mut egui::Ui, screen: Rect) {
        let accent = self.current_theme().to_style().accent;
        let (grid, snap_on) = (self.config.general.grid_size, self.config.general.snap_to_grid);
        let pointer = ui.input(|i| i.pointer.interact_pos());

        // Apply an ongoing drag.
        if let (Some(d), Some(pos)) = (self.drag, pointer) {
            if let Some(w) = self.config.widgets.get_mut(d.index) {
                let delta = pos - d.start_pointer;
                if d.resize {
                    w.width = snap(d.start_rect.width() + delta.x, grid, snap_on).max(20.0);
                    w.height = snap(d.start_rect.height() + delta.y, grid, snap_on).max(16.0);
                } else {
                    w.x = snap(d.start_rect.left() + delta.x, grid, snap_on);
                    w.y = snap(d.start_rect.top() + delta.y, grid, snap_on);
                }
            }
        }
        if ui.input(|i| !i.pointer.any_down()) {
            self.drag = None;
        }

        // Top-most widget first, so overlapping widgets pick the one on top.
        let mut order: Vec<usize> = (0..self.config.widgets.len()).filter(|i| self.config.widgets[*i].enabled).collect();
        order.reverse();
        let mut taken = false;
        for i in order {
            let w = &self.config.widgets[i];
            let rect = placed_rect(w, screen);
            let handle = Rect::from_min_size(rect.max - Vec2::splat(14.0), Vec2::splat(14.0));
            let selected = self.selected == Some(i);

            // Outline + name tag.
            let p = ui.painter();
            let stroke = if selected { Stroke::new(2.0, accent) } else { Stroke::new(1.0, Color32::from_white_alpha(120)) };
            p.rect_stroke(rect.expand(2.0), CornerRadius::same(4), stroke, StrokeKind::Outside);
            p.rect_filled(handle, CornerRadius::same(3), if selected { accent } else { Color32::from_white_alpha(140) });
            let tag = format!("{} · {}", w.id, w.kind.label());
            let galley = p.layout_no_wrap(tag, egui::FontId::proportional(11.0), Color32::WHITE);
            let tag_rect = Rect::from_min_size(rect.min - Vec2::new(2.0, galley.size().y + 6.0), galley.size() + Vec2::new(8.0, 2.0));
            p.rect_filled(tag_rect, CornerRadius::same(3), if selected { accent.gamma_multiply(0.9) } else { Color32::from_black_alpha(180) });
            p.galley(tag_rect.min + Vec2::new(4.0, 1.0), galley, Color32::WHITE);

            if taken {
                continue;
            }
            // The body is registered first so the corner handle, registered
            // last, sits on top of it and wins the drag.
            let br = ui.interact(rect, ui.scope_id().with(("move", i)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::Grab);
            let hr = ui.interact(handle, ui.scope_id().with(("resize", i)), Sense::drag()).on_hover_cursor(CursorIcon::ResizeNwSe);
            let start = ui.input(|inp| inp.pointer.press_origin());
            if hr.drag_started() {
                if let Some(sp) = start {
                    self.drag = Some(Drag { index: i, resize: true, start_pointer: sp, start_rect: rect });
                }
                self.selected = Some(i);
                taken = true;
            } else if br.drag_started() {
                if let Some(sp) = start {
                    self.drag = Some(Drag { index: i, resize: false, start_pointer: sp, start_rect: rect });
                }
                self.selected = Some(i);
                taken = true;
            } else if br.clicked() || hr.clicked() {
                self.selected = Some(i);
                taken = true;
            }
            if hr.hovered() || br.hovered() || hr.dragged() || br.dragged() {
                taken = true;
            }
        }

        // Arrow keys nudge the selected widget (Shift = one grid step).
        if let Some(i) = self.selected {
            if !ui.ctx().egui_wants_keyboard_input() {
                let (dx, dy, shift) = ui.input(|inp| {
                    let mut d = (0.0f32, 0.0f32);
                    if inp.key_pressed(egui::Key::ArrowLeft) { d.0 -= 1.0 }
                    if inp.key_pressed(egui::Key::ArrowRight) { d.0 += 1.0 }
                    if inp.key_pressed(egui::Key::ArrowUp) { d.1 -= 1.0 }
                    if inp.key_pressed(egui::Key::ArrowDown) { d.1 += 1.0 }
                    (d.0, d.1, inp.modifiers.shift)
                });
                if dx != 0.0 || dy != 0.0 {
                    let step = if shift { grid } else { 1.0 };
                    if let Some(w) = self.config.widgets.get_mut(i) {
                        w.x += dx * step;
                        w.y += dy * step;
                    }
                }
            }
        }
    }

    fn draw_messages(&mut self, ui: &egui::Ui, screen: Rect) {
        let now = Instant::now();
        self.messages.retain(|m| m.until > now);
        let mut y = screen.top() + 12.0;
        for m in self.messages.iter().rev().take(3) {
            let p = ui.painter();
            let galley = p.layout(m.text.clone(), egui::FontId::proportional(14.0), Color32::WHITE, 700.0);
            let size = galley.size() + Vec2::new(20.0, 12.0);
            let rect = Rect::from_min_size(Pos2::new(screen.center().x - size.x / 2.0, y), size);
            let bg = if m.error { Color32::from_rgba_unmultiplied(170, 30, 30, 235) } else { Color32::from_rgba_unmultiplied(20, 24, 32, 225) };
            p.rect_filled(rect, CornerRadius::same(6), bg);
            p.galley(rect.min + Vec2::new(10.0, 6.0), galley, Color32::WHITE);
            y += size.y + 6.0;
        }
    }

    fn settings_window(&mut self, ctx: &egui::Context, status: &Status, have_data: bool, game_time: f64) {
        let mut open = true;
        let mut do_save = false;
        let mut do_revert = false;
        let mut do_leave = false;
        let mut do_quit = false;
        let mut do_hotkeys = false;
        let theme_names = self.theme_names();
        // As tall as the screen allows, so a widget's options fit without scrolling.
        let screen = ctx.content_rect();
        let height = (screen.height() - 160.0).clamp(300.0, 860.0);
        egui::Window::new("Glance settings")
            .default_pos(Pos2::new(screen.center().x - 230.0, screen.top() + 80.0))
            .default_size(Vec2::new(460.0, height))
            .resizable(true)
            .collapsible(true)
            .open(&mut open)
            .show(ctx, |ui| {
                let status_text = match status {
                    Status::Starting => "Connecting…".to_string(),
                    Status::NoGame => "No game running (showing sample data)".to_string(),
                    Status::InGame => "In game — live data".to_string(),
                    Status::Error(e) => format!("Game found, but: {e}"),
                };
                ui.label(egui::RichText::new(status_text).small());
                ui.horizontal(|ui| {
                    let save = egui::Button::new(if self.dirty() { "Save*" } else { "Save" });
                    if ui.add_enabled(self.dirty(), save).clicked() { do_save = true; }
                    if ui.button("Revert").on_hover_text("Reload config.toml from disk").clicked() { do_revert = true; }
                    if ui.button("Done").on_hover_text("Leave edit mode (saves changes)").clicked() { do_leave = true; }
                    if ui.button("Quit").clicked() { do_quit = true; }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Config:").small());
                    let path = self.config_path.display().to_string();
                    if ui.link(egui::RichText::new(&path).small()).on_hover_text("Click to copy the path").clicked() {
                        ui.ctx().copy_text(path);
                    }
                });
                ui.separator();
                // Riot asks for this notice where players can always see it.
                egui::Panel::bottom("legal_notice").show(ui, |ui| {
                    ui.label(egui::RichText::new(LEGAL_NOTICE).small().weak());
                });
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    self.widgets_section(ui);
                    self.selected_section(ui);
                    self.general_section(ui, &theme_names);
                    if self.hotkeys_section(ui) { do_hotkeys = true; }
                    if self.camp_timers_section(ui, have_data, game_time) { do_hotkeys = true; }
                    ui.add_space(8.0);
                });
            });
        if do_save { self.save_config(); }
        if do_revert { self.reload_config(true); }
        if do_hotkeys { self.register_hotkeys(); }
        if do_leave || !open { self.set_edit_mode(ctx, false); }
        if do_quit {
            if self.dirty() { self.save_config(); }
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        *self.poller.settings.lock().unwrap() = poll_settings(&self.config);
    }

    fn general_section(&mut self, ui: &mut egui::Ui, theme_names: &[String]) {
        egui::CollapsingHeader::new("General").default_open(false).show(ui, |ui| {
            let g = &mut self.config.general;
            egui::Grid::new("general").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.label("Theme");
                egui::ComboBox::from_id_salt("theme").selected_text(&g.theme).show_ui(ui, |ui| {
                    for n in theme_names {
                        ui.selectable_value(&mut g.theme, n.clone(), n);
                    }
                });
                ui.end_row();
                ui.label("Opacity");
                ui.add(egui::Slider::new(&mut g.opacity, 0.05..=1.0));
                ui.end_row();
                ui.label("UI scale");
                ui.add(egui::Slider::new(&mut g.ui_scale, 0.5..=3.0).step_by(0.05));
                ui.end_row();
                ui.label("Sample data");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut g.demo_mode, DemoMode::Auto, "auto");
                    ui.radio_value(&mut g.demo_mode, DemoMode::Always, "always");
                    ui.radio_value(&mut g.demo_mode, DemoMode::Never, "never");
                });
                ui.end_row();
                ui.label("");
                ui.checkbox(&mut g.hide_when_no_game, "Hide when no game is running");
                ui.end_row();
                ui.label("");
                ui.checkbox(&mut g.show_notices, "Show pop-up notes (errors always show)");
                ui.end_row();
                ui.label("Grid");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut g.snap_to_grid, "snap");
                    ui.add(egui::DragValue::new(&mut g.grid_size).range(2.0..=200.0).suffix(" px"));
                });
                ui.end_row();
                ui.label("Update every");
                ui.add(egui::DragValue::new(&mut g.poll_interval_ms).range(100..=10_000).speed(10).suffix(" ms"));
                ui.end_row();
                ui.label("Font file");
                ui.add(egui::TextEdit::singleline(&mut g.font_path).hint_text("built-in font").desired_width(220.0));
                ui.end_row();
                ui.label("Window");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut g.window_mode, WindowMode::Auto, "whole screen");
                    ui.radio_value(&mut g.window_mode, WindowMode::Manual, "manual");
                });
                ui.end_row();
                if g.window_mode == WindowMode::Manual {
                    ui.label("Position / size");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut g.window_x).prefix("x "));
                        ui.add(egui::DragValue::new(&mut g.window_y).prefix("y "));
                        ui.add(egui::DragValue::new(&mut g.window_width).range(100.0..=10_000.0).prefix("w "));
                        ui.add(egui::DragValue::new(&mut g.window_height).range(100.0..=10_000.0).prefix("h "));
                    });
                    ui.end_row();
                }
            });
        });
    }

    /// Returns true when the user asks to apply the hotkeys.
    fn hotkeys_section(&mut self, ui: &mut egui::Ui) -> bool {
        let mut apply = false;
        egui::CollapsingHeader::new("Hotkeys").show(ui, |ui| {
            let h = &mut self.config.hotkeys;
            egui::Grid::new("hotkeys").num_columns(2).show(ui, |ui| {
                for (label, v) in [
                    ("Edit mode", &mut h.toggle_edit),
                    ("Show / hide", &mut h.toggle_visible),
                    ("Reload config", &mut h.reload_config),
                    ("Quit", &mut h.quit),
                    ("Click camp timers", &mut h.timer_clicks),
                ] {
                    ui.label(label);
                    ui.add(egui::TextEdit::singleline(v).hint_text("none").desired_width(160.0));
                    ui.end_row();
                }
            });
            ui.label(egui::RichText::new("Format: Ctrl+Shift+E, Alt+F9, Ctrl+Numpad5 …  Empty = off. Each widget can also have its own hide/show hotkey (click the widget).").small());
            if ui.button("Apply hotkeys").clicked() {
                apply = true;
            }
            for e in &self.hotkey_errors {
                ui.colored_label(Color32::from_rgb(240, 96, 93), e);
            }
        });
        apply
    }

    fn widgets_section(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Widgets").default_open(true).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Tick to turn a widget on or off.").small());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("All off").clicked() {
                        self.config.widgets.iter_mut().for_each(|w| w.enabled = false);
                    }
                    if ui.small_button("All on").clicked() {
                        self.config.widgets.iter_mut().for_each(|w| w.enabled = true);
                    }
                });
            });
            let mut action: Option<(usize, &str)> = None;
            for (i, w) in self.config.widgets.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut w.enabled, "");
                    let label = format!("{}  ({})", w.id, w.kind.label());
                    if ui.selectable_label(self.selected == Some(i), label).clicked() {
                        self.selected = Some(i);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Delete").clicked() { action = Some((i, "delete")); }
                        if ui.small_button("Copy").on_hover_text("Duplicate").clicked() { action = Some((i, "dup")); }
                        if ui.small_button("Up").on_hover_text("Move up the list (drawn further behind)").clicked() { action = Some((i, "up")); }
                        if ui.small_button("Down").on_hover_text("Move down the list (drawn more on top)").clicked() { action = Some((i, "down")); }
                    });
                });
            }
            if let Some((i, what)) = action {
                let ws = &mut self.config.widgets;
                match what {
                    "delete" => {
                        ws.remove(i);
                        self.selected = None;
                    }
                    "dup" => {
                        let mut copy = ws[i].clone();
                        copy.id = unique_id(ws, &copy.id);
                        copy.x += 20.0;
                        copy.y += 20.0;
                        ws.insert(i + 1, copy);
                        self.selected = Some(i + 1);
                    }
                    "up" if i > 0 => {
                        ws.swap(i, i - 1);
                        self.selected = Some(i - 1);
                    }
                    "down" if i + 1 < ws.len() => {
                        ws.swap(i, i + 1);
                        self.selected = Some(i + 1);
                    }
                    _ => {}
                }
            }
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("new_kind").selected_text(self.new_kind.label()).show_ui(ui, |ui| {
                    for k in WidgetKind::ALL {
                        ui.selectable_value(&mut self.new_kind, k, k.label());
                    }
                });
                if ui.button("+ Add widget").clicked() {
                    let base = format!("{:?}", self.new_kind).to_lowercase();
                    let id = unique_id(&self.config.widgets, &base);
                    let center = ui.ctx().content_rect().center();
                    let mut w = WidgetConfig::new_of_kind(self.new_kind, id);
                    w.x = (center.x - w.width / 2.0).round();
                    w.y = (center.y - w.height / 2.0).round();
                    self.config.widgets.push(w);
                    self.selected = Some(self.config.widgets.len() - 1);
                }
            });
        });
    }

    /// Returns true when the hotkeys should be applied.
    fn camp_timers_section(&mut self, ui: &mut egui::Ui, have_data: bool, game_time: f64) -> bool {
        let mut apply = false;
        let mut start: Option<String> = None;
        egui::CollapsingHeader::new("Camp timers").show(ui, |ui| {
            let click_key = if self.config.hotkeys.timer_clicks.is_empty() { "the Click camp timers hotkey".to_string() } else { self.config.hotkeys.timer_clicks.clone() };
            ui.label(egui::RichText::new(format!(
                "Jungle camps start only when you start them: press the camp's hotkey, or press {click_key} and click the camp (right-click clears it). Dragon, Baron, Herald and Voidgrubs follow the game's kill announcements."
            )).small());
            let tm: &mut Timers = &mut self.config.timers;
            ui.horizontal(|ui| {
                ui.label("Clickable for");
                ui.add(egui::DragValue::new(&mut tm.click_mode_secs).range(1.0..=30.0).speed(0.1).suffix(" s"));
                ui.label("\"Soon\" colour");
                ui.add(egui::DragValue::new(&mut tm.soon_secs).range(0.0..=300.0).suffix(" s before"));
            });
            egui::Grid::new("camp_grid").num_columns(4).spacing([8.0, 4.0]).striped(true).show(ui, |ui| {
                ui.label(egui::RichText::new("Camp").small().strong());
                ui.label(egui::RichText::new("Hotkey").small().strong());
                ui.label(egui::RichText::new("Respawn").small().strong());
                ui.label("");
                ui.end_row();
                for c in camps::CAMPS {
                    ui.label(c.label);
                    let key = tm.hotkeys.entry(c.id.to_string()).or_default();
                    ui.add_sized([110.0, 20.0], egui::TextEdit::singleline(key).hint_text("none"));
                    if c.respawn > 0.0 {
                        let secs = tm.respawn_secs.entry(c.id.to_string()).or_insert(c.respawn);
                        ui.add(egui::DragValue::new(secs).range(1.0..=1200.0).suffix(" s"));
                    } else {
                        ui.label(egui::RichText::new("once").weak());
                    }
                    if c.respawn > 0.0 && ui.add_enabled(have_data, egui::Button::new("Start").small()).on_disabled_hover_text("Needs a game (or sample data)").clicked() {
                        start = Some(c.id.to_string());
                    }
                    ui.end_row();
                }
                ui.label("Elder Dragon");
                ui.label("");
                let secs = tm.respawn_secs.entry("elder".into()).or_insert(camps::ELDER_RESPAWN);
                ui.add(egui::DragValue::new(secs).range(1.0..=1200.0).suffix(" s"));
                ui.end_row();
            });
            ui.horizontal(|ui| {
                if ui.button("Apply hotkeys").clicked() {
                    apply = true;
                }
                if ui.button("Clear running timers").clicked() {
                    self.manual_timers.clear();
                }
                if ui.button("Default times").on_hover_text("Season 2026 Summoner's Rift times").clicked() {
                    let d = Timers::default();
                    let tm = &mut self.config.timers;
                    tm.respawn_secs = d.respawn_secs;
                    tm.spawn_secs = d.spawn_secs;
                    tm.leave_secs = d.leave_secs;
                }
            });
            ui.label(egui::RichText::new("First spawn times are in config.toml under [timers.spawn_secs]. Riot sometimes changes these times in a patch; edit them here if a timer is off.").small().weak());
        });
        if let Some(id) = start {
            self.start_camp_timer(&id, game_time);
        }
        apply
    }

    fn selected_section(&mut self, ui: &mut egui::Ui) {
        let Some(i) = self.selected.filter(|i| *i < self.config.widgets.len()) else {
            ui.label(egui::RichText::new("Click a widget (or pick one above) to edit it.").italics());
            return;
        };
        let theme = self.current_theme();
        let w = &mut self.config.widgets[i];
        egui::CollapsingHeader::new(format!("Widget: {}", w.id)).id_salt("selected").default_open(true).show(ui, |ui| {
            egui::Grid::new("sel_basic").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.label("Name (id)");
                ui.text_edit_singleline(&mut w.id);
                ui.end_row();
                ui.label("Type");
                egui::ComboBox::from_id_salt("sel_kind").selected_text(w.kind.label()).show_ui(ui, |ui| {
                    for k in WidgetKind::ALL {
                        ui.selectable_value(&mut w.kind, k, k.label());
                    }
                });
                ui.end_row();
                ui.label("Title");
                ui.add(egui::TextEdit::singleline(&mut w.title).hint_text("no title"));
                ui.end_row();
                ui.label("Hide/show hotkey");
                ui.add(egui::TextEdit::singleline(&mut w.toggle_hotkey).hint_text("none, e.g. Ctrl+Shift+S"))
                    .on_hover_text("Press it in game to hide or show this widget. Give several widgets the same key to hide them together. Works after you leave edit mode.");
                ui.end_row();
                ui.label("Position");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut w.x).prefix("x "));
                    ui.add(egui::DragValue::new(&mut w.y).prefix("y "));
                });
                ui.end_row();
                ui.label("Size");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut w.width).range(20.0..=4000.0).prefix("w "));
                    ui.add(egui::DragValue::new(&mut w.height).range(16.0..=4000.0).prefix("h "));
                });
                ui.end_row();
                ui.label("Align");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut w.align, Align::Left, "left");
                    ui.radio_value(&mut w.align, Align::Center, "center");
                    ui.radio_value(&mut w.align, Align::Right, "right");
                });
                ui.end_row();
            });
            ui.add_space(4.0);
            kind_options(ui, w);
            ui.add_space(4.0);
            style_options(ui, w, &theme);
        });
    }
}

fn unique_id(ws: &[WidgetConfig], base: &str) -> String {
    let base = base.trim_end_matches(|c: char| c.is_ascii_digit() || c == '_');
    let base = if base.is_empty() { "widget" } else { base };
    (1..).map(|n| format!("{base}_{n}")).find(|id| ws.iter().all(|w| &w.id != id)).unwrap()
}

/// On/off list: every choice has a checkbox. The ones that are on keep their
/// order (Up/Down); the ones that are off are listed below, ready to tick.
/// `choices` are (name, label, description).
fn check_list(ui: &mut egui::Ui, list: &mut Vec<String>, choices: &[(&str, &str, &str)]) {
    let find = |n: &str| choices.iter().find(|(name, _, _)| *name == n);
    let mut remove = None;
    let mut swap = None;
    for (i, item) in list.iter().enumerate() {
        let (label, desc) = find(item).map(|(_, l, d)| (*l, *d)).unwrap_or((item.as_str(), "unknown name"));
        ui.horizontal(|ui| {
            let mut on = true;
            if ui.checkbox(&mut on, label).on_hover_text(format!("{item}: {desc}")).changed() {
                remove = Some(i);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Down").clicked() && i + 1 < list.len() { swap = Some((i, i + 1)); }
                if ui.small_button("Up").clicked() && i > 0 { swap = Some((i, i - 1)); }
            });
        });
    }
    if let Some(i) = remove { list.remove(i); }
    if let Some((a, b)) = swap { list.swap(a, b); }
    let off: Vec<_> = choices.iter().filter(|(n, _, _)| !list.iter().any(|x| x == n)).collect();
    if !off.is_empty() {
        ui.label(egui::RichText::new("Off (tick to add):").small().weak());
        ui.horizontal_wrapped(|ui| {
            for (name, label, desc) in off {
                let mut on = false;
                if ui.checkbox(&mut on, *label).on_hover_text(format!("{name}: {desc}")).changed() {
                    list.push(name.to_string());
                }
            }
        });
    }
}

fn kind_options(ui: &mut egui::Ui, w: &mut WidgetConfig) {
    let var_choices: Vec<(&str, &str, &str)> = vars::VARIABLES.to_vec();
    match w.kind {
        WidgetKind::Clock | WidgetKind::TeamScore => {}
        WidgetKind::Stats => {
            ui.label(egui::RichText::new("Rows").strong());
            check_list(ui, &mut w.fields, &var_choices);
            ui.horizontal(|ui| {
                ui.label("Columns");
                ui.add(egui::DragValue::new(&mut w.columns).range(1..=6));
            });
        }
        WidgetKind::Scoreboard => {
            ui.horizontal(|ui| {
                ui.checkbox(&mut w.show_allies, "Your team");
                ui.checkbox(&mut w.show_enemies, "Enemy team");
            });
            ui.label(egui::RichText::new("Columns").strong());
            let cols: Vec<(&str, &str, &str)> = SCOREBOARD_COLUMNS
                .iter()
                .map(|(n, head)| (*n, scoreboard_column_label(n), *head))
                .collect();
            check_list(ui, &mut w.scoreboard_columns, &cols);
        }
        WidgetKind::EventFeed => {
            ui.horizontal(|ui| {
                ui.label("Lines");
                ui.add(egui::DragValue::new(&mut w.max_events).range(1..=50));
                ui.label("Hide after");
                ui.add(egui::DragValue::new(&mut w.event_lifetime_secs).range(0.0..=3600.0).suffix(" s"));
            });
            let mut all = w.event_types.is_empty();
            if ui.checkbox(&mut all, "All event types").on_hover_text("Untick to choose which events to show").changed() {
                w.event_types = if all { vec![] } else { EVENT_TYPES.iter().map(|s| s.to_string()).collect() };
            }
            if !all {
                ui.horizontal_wrapped(|ui| {
                    for t in EVENT_TYPES {
                        let mut on = w.event_types.iter().any(|x| x == t);
                        if ui.checkbox(&mut on, *t).changed() {
                            if on { w.event_types.push(t.to_string()) } else { w.event_types.retain(|x| x != t) }
                        }
                    }
                });
            }
        }
        WidgetKind::CampTimers => {
            ui.horizontal(|ui| {
                ui.label("Columns");
                ui.add(egui::DragValue::new(&mut w.columns).range(1..=6));
                ui.checkbox(&mut w.hide_ready, "Only running timers");
            });
            ui.label(egui::RichText::new("Camps").strong());
            let choices: Vec<(&str, &str, &str)> =
                camps::CAMPS.iter().map(|c| (c.id, c.label, camp_hint(c.group))).collect();
            check_list(ui, &mut w.camps, &choices);
        }
        WidgetKind::CsTracker => {
            ui.horizontal(|ui| {
                ui.label("Goal (CS per minute)");
                ui.add(egui::DragValue::new(&mut w.cs_target).range(1.0..=15.0).speed(0.1));
            });
        }
        WidgetKind::CustomText => {
            ui.label("Text — use {placeholders}:");
            ui.add(egui::TextEdit::multiline(&mut w.text).desired_rows(3).desired_width(f32::INFINITY));
            ui.collapsing("Insert a placeholder", |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (name, _, desc) in vars::VARIABLES {
                        if ui.small_button(*name).on_hover_text(*desc).clicked() {
                            w.text.push_str(&format!("{{{name}}}"));
                        }
                    }
                });
            });
        }
    }
}

fn scoreboard_column_label(name: &str) -> &'static str {
    match name {
        "champion" => "Champion",
        "name" => "Player name",
        "level" => "Level",
        "kda" => "K/D/A",
        "cs" => "CS",
        "ward_score" => "Vision score",
        "respawn" => "Respawn timer",
        "position" => "Role",
        _ => "?",
    }
}

fn camp_hint(g: camps::Group) -> &'static str {
    match g {
        camps::Group::Objective => "starts by itself from the game's kill announcements",
        _ => "starts when you press its hotkey or click it",
    }
}

fn style_options(ui: &mut egui::Ui, w: &mut WidgetConfig, theme: &ThemeFile) {
    egui::CollapsingHeader::new("Style (overrides the theme)").id_salt("style").show(ui, |ui| {
        egui::Grid::new("style_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            num_override(ui, "Font size", &mut w.font_size, theme.font_size, 6.0..=96.0);
            num_override(ui, "Padding", &mut w.padding, theme.padding, 0.0..=40.0);
            num_override(ui, "Corner radius", &mut w.corner_radius, theme.corner_radius, 0.0..=40.0);
            num_override(ui, "Border width", &mut w.border_width, theme.border_width, 0.0..=10.0);
            num_override(ui, "Opacity", &mut w.opacity, 1.0, 0.0..=1.0);
            color_override(ui, "Background", &mut w.background, &theme.background);
            color_override(ui, "Border", &mut w.border, &theme.border);
            color_override(ui, "Text", &mut w.text_color, &theme.text);
            color_override(ui, "Accent", &mut w.accent, &theme.accent);
        });
        if ui.button("Reset style to theme").clicked() {
            w.font_size = None;
            w.padding = None;
            w.corner_radius = None;
            w.border_width = None;
            w.opacity = None;
            w.background = None;
            w.border = None;
            w.text_color = None;
            w.accent = None;
        }
    });
}

fn num_override(ui: &mut egui::Ui, label: &str, v: &mut Option<f32>, default: f32, range: std::ops::RangeInclusive<f32>) {
    let mut on = v.is_some();
    if ui.checkbox(&mut on, label).changed() {
        *v = if on { Some(default) } else { None };
    }
    match v {
        Some(x) => {
            ui.add(egui::DragValue::new(x).range(range).speed(0.1));
        }
        None => {
            ui.label(egui::RichText::new(format!("theme ({default})")).weak());
        }
    }
    ui.end_row();
}

fn color_override(ui: &mut egui::Ui, label: &str, v: &mut Option<String>, default: &str) {
    let mut on = v.is_some();
    if ui.checkbox(&mut on, label).changed() {
        *v = if on { Some(default.to_string()) } else { None };
    }
    match v {
        Some(hex) => {
            let mut c = parse_color(hex).unwrap_or(Color32::WHITE);
            ui.horizontal(|ui| {
                if egui::color_picker::color_edit_button_srgba(ui, &mut c, egui::color_picker::Alpha::OnlyBlend).changed() {
                    *hex = color_to_hex(c);
                }
                ui.label(egui::RichText::new(hex.as_str()).monospace().small());
            });
        }
        None => {
            ui.label(egui::RichText::new("theme").weak());
        }
    }
    ui.end_row();
}

mod platform {
    /// Windows: with `on`, clicking the overlay does not make it the active
    /// window, so the game keeps the keyboard. Off in edit mode, where you type
    /// into the settings panel. (winit rewrites the window style when other
    /// settings change, so this is checked every frame; it costs next to nothing.)
    #[cfg(windows)]
    pub fn keep_game_focused(frame: &eframe::Frame, on: bool) {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE};
        let Ok(handle) = frame.window_handle() else { return };
        let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
        let hwnd = h.hwnd.get() as windows_sys::Win32::Foundation::HWND;
        let flag = WS_EX_NOACTIVATE as isize;
        // SAFETY: hwnd is this app's own live window, from eframe.
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let wanted = if on { style | flag } else { style & !flag };
            if wanted != style {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, wanted);
            }
        }
    }

    #[cfg(not(windows))]
    pub fn keep_game_focused(_frame: &eframe::Frame, _on: bool) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config;

    #[test]
    fn snapping() {
        assert_eq!(snap(14.0, 10.0, true), 10.0);
        assert_eq!(snap(16.0, 10.0, true), 20.0);
        assert_eq!(snap(16.4, 10.0, false), 16.0);
    }

    #[test]
    fn off_screen_widgets_are_pulled_in() {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let w = WidgetConfig { x: 1560.0, y: 700.0, width: 340.0, height: 290.0, ..Default::default() };
        let r = placed_rect(&w, screen);
        assert!(screen.contains_rect(r), "{r:?}");
        assert_eq!(r.size(), Vec2::new(340.0, 290.0));
        let inside = WidgetConfig { x: 10.0, y: 10.0, ..Default::default() };
        assert_eq!(placed_rect(&inside, screen), widget_rect(&inside));
    }

    #[test]
    fn unique_ids() {
        let ws = config::default_widgets();
        assert_eq!(unique_id(&ws, "clock"), "clock_1");
        assert_eq!(unique_id(&ws, "clock_1"), "clock_1");
        assert_eq!(unique_id(&ws, ""), "widget_1");
    }

    #[test]
    fn default_hotkeys_parse() {
        let h = config::Hotkeys::default();
        for s in [&h.toggle_edit, &h.toggle_visible, &h.reload_config] {
            assert!(s.parse::<HotKey>().is_ok(), "{s}");
        }
    }
}
