//! Drawing of each widget kind.

use crate::camps::{self, CampState, Group};
use crate::config::{Align, Timers, WidgetConfig, WidgetKind};
use crate::game::{AllGameData, GameEvent, Player};
use std::collections::HashMap;
use crate::theme::Style;
use crate::vars;
use eframe::egui::{
    self, text::LayoutJob, Align2, Color32, CornerRadius, FontId, Layout, Pos2, Rect, Shadow, Stroke,
    StrokeKind, TextFormat, Ui, UiBuilder, Vec2,
};

/// Scoreboard column names.
pub const SCOREBOARD_COLUMNS: &[(&str, &str)] = &[
    ("champion", "Champion"),
    ("name", "Player"),
    ("level", "Lv"),
    ("kda", "KDA"),
    ("cs", "CS"),
    ("ward_score", "Vis"),
    ("respawn", "Dead"),
    ("position", "Role"),
];

/// Event types the feed understands.
pub const EVENT_TYPES: &[&str] = &[
    "ChampionKill",
    "Multikill",
    "FirstBlood",
    "Ace",
    "TurretKilled",
    "FirstBrick",
    "InhibKilled",
    "InhibRespawned",
    "DragonKill",
    "HeraldKill",
    "BaronKill",
    "HordeKill",
    "AtakhanKill",
    "GameStart",
    "MinionsSpawning",
    "GameEnd",
];

/// What every widget needs to know about the current game.
pub struct DrawCtx<'a> {
    pub data: Option<&'a AllGameData>,
    pub game_time: f64,
    /// Shown instead of data when there is none.
    pub waiting_text: &'a str,
    /// Camp timers the player started: camp id -> game time when it is back.
    pub manual_timers: &'a HashMap<String, f64>,
    pub timers: &'a Timers,
}

/// Something in a widget the player can click (a camp timer row): (camp id, area).
pub type Hit = (String, Rect);

/// Draw one widget into `rect`. Returns the clickable rows it drew, if any.
pub fn draw(ui: &mut Ui, rect: Rect, w: &WidgetConfig, st: &Style, cx: &DrawCtx) -> Vec<Hit> {
    let mut hits = vec![];
    paint_frame(ui, rect, st);
    let inner = rect.shrink(st.padding);
    if inner.width() < 4.0 || inner.height() < 4.0 {
        return hits;
    }
    let layout = Layout::top_down(match w.align {
        Align::Left => egui::Align::Min,
        Align::Center => egui::Align::Center,
        Align::Right => egui::Align::Max,
    });
    let mut child = ui.new_child(UiBuilder::new().max_rect(inner).layout(layout).id_salt(&w.id));
    child.set_clip_rect(inner.expand(1.0).intersect(ui.clip_rect()));
    let ui = &mut child;
    ui.style_mut().interaction.selectable_labels = false;
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
    ui.visuals_mut().override_text_color = Some(st.text);
    ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);

    if !w.title.is_empty() {
        ui.label(egui::RichText::new(&w.title).size(st.title_font_size).color(st.accent).strong());
    }
    let Some(d) = cx.data else {
        ui.label(egui::RichText::new(cx.waiting_text).size(st.font_size * 0.85).color(st.text_muted));
        return hits;
    };
    match w.kind {
        WidgetKind::Clock => clock(ui, w, st, cx.game_time),
        WidgetKind::Stats => stats(ui, w, st, d, cx.game_time),
        WidgetKind::Scoreboard => scoreboard(ui, w, st, d),
        WidgetKind::TeamScore => team_score(ui, st, d),
        WidgetKind::EventFeed => event_feed(ui, w, st, d, cx.game_time),
        WidgetKind::CsTracker => cs_tracker(ui, w, st, d, cx.game_time),
        WidgetKind::CustomText => {
            let text = vars::fill_template(&w.text, d, cx.game_time);
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            ui.label(egui::RichText::new(text).size(st.font_size));
        }
        WidgetKind::CampTimers => camp_timers(ui, w, st, d, cx, &mut hits),
    }
    hits
}

fn paint_frame(ui: &Ui, rect: Rect, st: &Style) {
    let p = ui.painter();
    let r = CornerRadius::same(st.corner_radius.round().clamp(0.0, 255.0) as u8);
    if st.shadow && st.background.a() > 0 {
        let shadow = Shadow {
            offset: [0, 3],
            blur: 10,
            spread: 0,
            color: Color32::from_black_alpha((st.background.a() as f32 * 0.45) as u8),
        };
        p.add(shadow.as_shape(rect, r));
    }
    p.rect(rect, r, st.background, Stroke::new(st.border_width, st.border), StrokeKind::Inside);
}

fn font(size: f32) -> FontId {
    FontId::proportional(size)
}

fn clock(ui: &mut Ui, w: &WidgetConfig, st: &Style, game_time: f64) {
    // Centre the time vertically in the space left under the title.
    let rect = ui.available_rect_before_wrap();
    let galley = ui.painter().layout_no_wrap(vars::format_time(game_time), font(st.font_size), st.text);
    let (x, anchor) = match w.align {
        Align::Left => (rect.left(), Align2::LEFT_CENTER),
        Align::Center => (rect.center().x, Align2::CENTER_CENTER),
        Align::Right => (rect.right(), Align2::RIGHT_CENTER),
    };
    let pos = anchor.anchor_size(Pos2::new(x, rect.center().y), galley.size()).min;
    ui.painter().galley(pos, galley, st.text);
}

fn stats(ui: &mut Ui, w: &WidgetConfig, st: &Style, d: &AllGameData, t: f64) {
    if w.fields.is_empty() {
        ui.label(egui::RichText::new("No fields chosen").color(st.text_muted).size(st.font_size * 0.85));
        return;
    }
    let cols = w.columns.max(1) as usize;
    egui::Grid::new(("stats", &w.id))
        .num_columns(cols * 2)
        .spacing([10.0, 2.0])
        .show(ui, |ui| {
            for (i, field) in w.fields.iter().enumerate() {
                let value = vars::value(d, t, field).unwrap_or_else(|| "–".into());
                let label = vars::display_label(d, field);
                ui.label(egui::RichText::new(label).size(st.font_size * 0.85).color(st.text_muted));
                ui.label(egui::RichText::new(value).size(st.font_size).color(st.text).strong());
                if (i + 1) % cols == 0 {
                    ui.end_row();
                }
            }
        });
}

fn short_name(p: &Player) -> &str {
    if !p.riot_id_game_name.is_empty() {
        &p.riot_id_game_name
    } else {
        p.summoner_name.split('#').next().unwrap_or("")
    }
}

fn role(pos: &str) -> &str {
    match pos {
        "TOP" => "Top",
        "JUNGLE" => "Jg",
        "MIDDLE" => "Mid",
        "BOTTOM" => "Bot",
        "UTILITY" => "Sup",
        "" | "NONE" => "",
        other => other,
    }
}

fn scoreboard(ui: &mut Ui, w: &WidgetConfig, st: &Style, d: &AllGameData) {
    let mine = d.my_team().to_string();
    let me = d.me().map(|p| p.riot_id.clone());
    let cols: Vec<&str> = w
        .scoreboard_columns
        .iter()
        .map(|s| s.as_str())
        .filter(|c| SCOREBOARD_COLUMNS.iter().any(|(n, _)| n == c))
        .collect();
    if cols.is_empty() {
        ui.label(egui::RichText::new("No columns chosen").color(st.text_muted));
        return;
    }
    // Let columns grow to fit names instead of cutting them off.
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
    let small = st.font_size * 0.8;
    let mut teams = vec![];
    if w.show_allies {
        teams.push((mine.clone(), st.ally));
    }
    if w.show_enemies {
        let enemy = if mine == "ORDER" { "CHAOS" } else { "ORDER" };
        teams.push((enemy.to_string(), st.enemy));
    }
    egui::Grid::new(("scoreboard", &w.id))
        .num_columns(cols.len())
        .spacing([8.0, 1.0])
        .show(ui, |ui| {
            for c in &cols {
                let head = SCOREBOARD_COLUMNS.iter().find(|(n, _)| n == c).map(|(_, l)| *l).unwrap_or("");
                ui.label(egui::RichText::new(head).size(small).color(st.text_muted));
            }
            ui.end_row();
            for (ti, (team, color)) in teams.iter().enumerate() {
                if ti > 0 {
                    // A thin empty row between the teams (add_space is not allowed in grids).
                    for _ in &cols {
                        ui.label(egui::RichText::new(" ").size(4.0));
                    }
                    ui.end_row();
                }
                for p in d.all_players.iter().filter(|p| &p.team == team) {
                    let dim = if p.is_dead { 0.45 } else { 1.0 };
                    let txt = st.text.gamma_multiply(dim);
                    let is_me = me.as_deref() == Some(p.riot_id.as_str()) && !p.riot_id.is_empty();
                    for c in &cols {
                        let s = &p.scores;
                        let rt = match *c {
                            "champion" => {
                                let r = egui::RichText::new(&p.champion_name).color(color.gamma_multiply(dim));
                                if is_me { r.strong().underline() } else { r }
                            }
                            // Names of your own team only: Riot's rules forbid revealing players
                            // the game may hide (the champion column shows who is who).
                            "name" if p.team == mine => egui::RichText::new(short_name(p)).color(txt),
                            "name" => egui::RichText::new("–").color(st.text_muted),
                            "level" => egui::RichText::new(p.level.to_string()).color(txt),
                            "kda" => egui::RichText::new(format!("{}/{}/{}", s.kills, s.deaths, s.assists)).color(txt),
                            "cs" => egui::RichText::new(s.creep_score.to_string()).color(txt),
                            // Only your team's vision score: the game doesn't show you the enemy's.
                            "ward_score" if p.team == mine => egui::RichText::new(format!("{:.0}", s.ward_score)).color(txt),
                            "ward_score" => egui::RichText::new("–").color(st.text_muted),
                            "respawn" => {
                                if p.is_dead {
                                    egui::RichText::new(format!("{:.0}s", p.respawn_timer.ceil())).color(st.bad)
                                } else {
                                    egui::RichText::new("")
                                }
                            }
                            "position" => egui::RichText::new(role(&p.position)).color(st.text_muted),
                            _ => egui::RichText::new(""),
                        };
                        ui.label(rt.size(st.font_size * 0.9));
                    }
                    ui.end_row();
                }
            }
        });
}

/// Which team a structure name like "Turret_T2_L_03_A" or "Barracks_T1_R1" belongs to.
fn structure_team(name: &str) -> Option<&'static str> {
    if name.contains("_T1_") || name.ends_with("_T1") {
        Some("ORDER")
    } else if name.contains("_T2_") || name.ends_with("_T2") {
        Some("CHAOS")
    } else {
        None
    }
}

fn other_team(team: &str) -> &'static str {
    if team == "ORDER" { "CHAOS" } else { "ORDER" }
}

/// Per-team counts of objectives taken, from the event list.
#[derive(Default, Debug, PartialEq)]
pub struct Objectives {
    pub towers: u32,
    pub dragons: u32,
    pub barons: u32,
}

pub fn objectives(d: &AllGameData, team: &str) -> Objectives {
    let mut o = Objectives::default();
    for e in &d.events.events {
        let killer_team = e.killer.as_deref().and_then(|k| d.player_by_name(k)).map(|p| p.team.as_str());
        match e.name.as_str() {
            "TurretKilled" => {
                // The turret belongs to one team, so the other team scored it.
                if let Some(owner) = e.turret.as_deref().and_then(structure_team) {
                    if other_team(owner) == team {
                        o.towers += 1;
                    }
                }
            }
            "DragonKill" if killer_team == Some(team) => o.dragons += 1,
            "BaronKill" if killer_team == Some(team) => o.barons += 1,
            _ => {}
        }
    }
    o
}

fn team_score(ui: &mut Ui, st: &Style, d: &AllGameData) {
    let mine = d.my_team();
    let theirs = other_team(mine);
    let (a, b) = (objectives(d, mine), objectives(d, theirs));
    let big = font(st.font_size * 1.5);
    let mut job = LayoutJob::default();
    job.append(&d.team_kills(mine).to_string(), 0.0, TextFormat::simple(big.clone(), st.ally));
    job.append("  vs  ", 0.0, TextFormat::simple(font(st.font_size * 0.8), st.text_muted));
    job.append(&d.team_kills(theirs).to_string(), 0.0, TextFormat::simple(big, st.enemy));
    ui.label(job);
    let small = font(st.font_size * 0.75);
    let mut line = LayoutJob::default();
    for (i, (label, x, y)) in [("Towers", a.towers, b.towers), ("Drakes", a.dragons, b.dragons), ("Barons", a.barons, b.barons)]
        .into_iter()
        .enumerate()
    {
        if i > 0 {
            line.append("  ·  ", 0.0, TextFormat::simple(small.clone(), st.text_muted));
        }
        line.append(&format!("{label} "), 0.0, TextFormat::simple(small.clone(), st.text_muted));
        line.append(&x.to_string(), 0.0, TextFormat::simple(small.clone(), st.ally));
        line.append("–", 0.0, TextFormat::simple(small.clone(), st.text_muted));
        line.append(&y.to_string(), 0.0, TextFormat::simple(small.clone(), st.enemy));
    }
    ui.label(line);
}

/// One event as coloured text pieces, or None for events we don't show.
pub fn describe_event(e: &GameEvent, d: &AllGameData, st: &Style) -> Vec<(String, Color32)> {
    let mine = d.my_team();
    let team_color = |team: &str| if team == mine { st.ally } else { st.enemy };
    let side = |team: &str| if team == mine { "Ally" } else { "Enemy" };
    // A name from an event -> (display text, colour).
    let who = |name: Option<&String>| -> (String, Color32) {
        let name = name.map(|s| s.as_str()).unwrap_or("");
        if let Some(p) = d.player_by_name(name) {
            (p.champion_name.clone(), team_color(&p.team))
        } else if name.starts_with("Turret") {
            ("Turret".into(), st.text_muted)
        } else if name.contains("Minion") {
            ("Minion".into(), st.text_muted)
        } else if name.starts_with("SRU_") {
            ("Monster".into(), st.text_muted)
        } else if name.is_empty() {
            ("Someone".into(), st.text_muted)
        } else {
            (name.to_string(), st.text_muted)
        }
    };
    let t = st.text;
    let monster = |label: &str| {
        let (k, c) = who(e.killer.as_ref());
        let mut v = vec![(k, c), (format!(" took {label}"), t)];
        if e.stolen {
            v.push((" (stolen!)".into(), st.accent));
        }
        v
    };
    match e.name.as_str() {
        "ChampionKill" => {
            let (k, kc) = who(e.killer.as_ref());
            let (v, vc) = who(e.victim.as_ref());
            vec![(k, kc), (" killed ".into(), st.text_muted), (v, vc)]
        }
        "Multikill" => {
            let (k, kc) = who(e.killer.as_ref());
            let label = match e.kill_streak.unwrap_or(2) {
                2 => "Double kill",
                3 => "Triple kill",
                4 => "Quadra kill",
                5 => "PENTAKILL",
                _ => "Multikill",
            };
            vec![(k, kc), (format!(" {label}!"), st.accent)]
        }
        "FirstBlood" => {
            let (k, kc) = who(e.recipient.as_ref());
            vec![("First blood: ".into(), st.accent), (k, kc)]
        }
        "Ace" => {
            let team = e.acing_team.as_deref().unwrap_or("");
            vec![(format!("{} team ACE", side(team)), team_color(team))]
        }
        "TurretKilled" => match e.turret.as_deref().and_then(structure_team) {
            Some(owner) => vec![
                (format!("{} turret destroyed", side(owner)), team_color(other_team(owner))),
            ],
            None => vec![("Turret destroyed".into(), t)],
        },
        "FirstBrick" => {
            let (k, kc) = who(e.killer.as_ref());
            vec![("First turret: ".into(), st.accent), (k, kc)]
        }
        "InhibKilled" | "InhibRespawned" => {
            let owner = e
                .inhib
                .as_deref()
                .or(e.inhib_respawned.as_deref())
                .and_then(structure_team);
            let what = if e.name == "InhibKilled" { "destroyed" } else { "respawned" };
            match owner {
                Some(o) => {
                    let c = if e.name == "InhibKilled" { team_color(other_team(o)) } else { team_color(o) };
                    vec![(format!("{} inhibitor {what}", side(o)), c)]
                }
                None => vec![(format!("Inhibitor {what}"), t)],
            }
        }
        "DragonKill" => {
            let kind = e.dragon_type.clone().unwrap_or_default();
            let label = if kind.is_empty() || kind == "Elder" {
                if kind == "Elder" { "Elder Dragon".to_string() } else { "a dragon".to_string() }
            } else {
                format!("{kind} Drake")
            };
            monster(&label)
        }
        "HeraldKill" => monster("Rift Herald"),
        "BaronKill" => monster("Baron"),
        "HordeKill" => monster("Voidgrubs"),
        "AtakhanKill" => monster("Atakhan"),
        "GameStart" => vec![("Game started".into(), st.text_muted)],
        "MinionsSpawning" => vec![("Minions spawned".into(), st.text_muted)],
        "GameEnd" => match e.result.as_deref() {
            Some("Win") => vec![("Victory!".into(), st.good)],
            Some("Lose") => vec![("Defeat".into(), st.bad)],
            _ => vec![("Game over".into(), t)],
        },
        other => vec![(other.to_string(), st.text_muted)],
    }
}

fn event_feed(ui: &mut Ui, w: &WidgetConfig, st: &Style, d: &AllGameData, t: f64) {
    let shown: Vec<&GameEvent> = d
        .events
        .events
        .iter()
        .rev()
        .filter(|e| w.event_types.is_empty() || w.event_types.iter().any(|n| n == &e.name))
        .filter(|e| w.event_lifetime_secs <= 0.0 || t - e.time <= w.event_lifetime_secs as f64)
        .take(w.max_events.max(1))
        .collect();
    if shown.is_empty() {
        ui.label(egui::RichText::new("No recent events").size(st.font_size * 0.85).color(st.text_muted));
        return;
    }
    let f = font(st.font_size * 0.9);
    for e in shown {
        let mut job = LayoutJob::default();
        job.append(&vars::format_time(e.time), 0.0, TextFormat::simple(font(st.font_size * 0.75), st.text_muted));
        job.append("  ", 0.0, TextFormat::simple(f.clone(), st.text));
        for (text, color) in describe_event(e, d, st) {
            job.append(&text, 0.0, TextFormat::simple(f.clone(), color));
        }
        ui.label(job);
    }
}

/// "m:ss", rounded up so a timer reads 0:00 only when the camp is up.
fn countdown_text(secs: f64) -> String {
    let s = secs.max(0.0).ceil() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn camp_timers(ui: &mut Ui, w: &WidgetConfig, st: &Style, d: &AllGameData, cx: &DrawCtx, hits: &mut Vec<Hit>) {
    let muted = |s: &str| egui::RichText::new(s.to_string()).size(st.font_size * 0.85).color(st.text_muted);
    if !camps::map_has_camps(d) {
        ui.label(muted("No jungle camps on this map"));
        return;
    }
    let t = cx.game_time;
    let rows: Vec<_> = w
        .camps
        .iter()
        .filter_map(|id| camps::find(id))
        .map(|def| {
            let (label, state) = camps::state(def, d, t, cx.manual_timers.get(def.id).copied(), cx.timers);
            (def, label, state)
        })
        .filter(|(_, _, s)| !w.hide_ready || s.countdown().is_some())
        .collect();
    if rows.is_empty() {
        ui.label(muted(if w.hide_ready { "No timers running" } else { "No camps chosen" }));
        return;
    }
    let cols = w.columns.max(1) as usize;
    let soon = cx.timers.soon_secs as f64;
    // Full names; the widget's edge cuts off anything too wide.
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
    egui::Grid::new(("camps", &w.id))
        .num_columns(cols * 2)
        .spacing([10.0, 2.0])
        .show(ui, |ui| {
            for (i, (def, label, state)) in rows.iter().enumerate() {
                let label_color = match def.group {
                    Group::Ours => st.ally,
                    Group::Enemy => st.enemy,
                    Group::River => st.text_muted,
                    Group::Objective => st.text,
                };
                let (value, color) = match state {
                    CampState::FirstSpawn { in_secs } | CampState::Respawning { in_secs } => {
                        (countdown_text(*in_secs), if *in_secs <= soon { st.accent } else { st.text })
                    }
                    CampState::Up => ("up".to_string(), st.good),
                    CampState::Taken => ("taken".to_string(), st.text_muted),
                    CampState::Gone => ("gone".to_string(), st.text_muted),
                };
                let a = ui.label(egui::RichText::new(*label).size(st.font_size * 0.85).color(label_color));
                let b = ui.label(egui::RichText::new(value).size(st.font_size).color(color).strong().monospace());
                hits.push((def.id.to_string(), a.rect.union(b.rect).expand(2.0)));
                if (i + 1) % cols == 0 {
                    ui.end_row();
                }
            }
        });
}

fn cs_tracker(ui: &mut Ui, w: &WidgetConfig, st: &Style, d: &AllGameData, t: f64) {
    let Some(me) = d.me() else {
        ui.label(egui::RichText::new("Spectating — no CS of your own").color(st.text_muted));
        return;
    };
    let cs = me.scores.creep_score as f64;
    let minutes = (t / 60.0).max(1.0 / 60.0);
    let per_min = cs / minutes;
    let ratio = (per_min / (w.cs_target as f64).max(0.1)).clamp(0.0, 1.0) as f32;
    let color = if ratio >= 1.0 {
        st.good
    } else if ratio >= 0.8 {
        st.accent
    } else {
        st.bad
    };
    let mut job = LayoutJob::default();
    job.append(&format!("{cs:.0}"), 0.0, TextFormat::simple(font(st.font_size * 1.1), st.text));
    job.append(" CS  ", 0.0, TextFormat::simple(font(st.font_size * 0.8), st.text_muted));
    job.append(&format!("{per_min:.1}"), 0.0, TextFormat::simple(font(st.font_size), color));
    job.append(&format!(" / {:.1} per min", w.cs_target), 0.0, TextFormat::simple(font(st.font_size * 0.8), st.text_muted));
    ui.label(job);

    let bar_h = (st.font_size * 0.5).clamp(4.0, 14.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), bar_h), egui::Sense::hover());
    let r = CornerRadius::same((bar_h / 2.0) as u8);
    ui.painter().rect_filled(rect, r, st.text_muted.gamma_multiply(0.25));
    let mut fill = rect;
    fill.set_width(rect.width() * ratio);
    ui.painter().rect_filled(fill, r, color);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::SAMPLE_GAME_JSON;
    use crate::theme::ThemeFile;

    #[test]
    fn structure_teams() {
        assert_eq!(structure_team("Turret_T2_L_03_A"), Some("CHAOS"));
        assert_eq!(structure_team("Turret_T1_R_03_A"), Some("ORDER"));
        assert_eq!(structure_team("Barracks_T1_L1"), Some("ORDER"));
        assert_eq!(structure_team("Turret_Orchard"), None);
    }

    #[test]
    fn objectives_from_sample() {
        let d = AllGameData::from_json(SAMPLE_GAME_JSON).unwrap();
        let order = objectives(&d, "ORDER");
        let chaos = objectives(&d, "CHAOS");
        // The sample has 2 CHAOS turrets and 1 ORDER turret destroyed.
        assert_eq!(order.towers, 2);
        assert_eq!(chaos.towers, 1);
        assert_eq!(order.dragons + chaos.dragons, 3);
    }

    #[test]
    fn every_sample_event_has_text() {
        let d = AllGameData::from_json(SAMPLE_GAME_JSON).unwrap();
        let st = ThemeFile::default().to_style();
        for e in &d.events.events {
            let parts = describe_event(e, &d, &st);
            let text: String = parts.iter().map(|(s, _)| s.as_str()).collect();
            assert!(!text.is_empty());
            assert!(!text.contains("Someone"), "{} has no known actor: {text}", e.name);
        }
    }
}
