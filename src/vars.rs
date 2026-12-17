//! Named values ("variables") computed from the game data. Used by the `stats`
//! widget (`fields`) and the `custom_text` widget (`{placeholders}`).

use crate::game::AllGameData;

/// (name, label shown in stats widgets, description for the editor)
pub const VARIABLES: &[(&str, &str, &str)] = &[
    ("time", "Time", "Game clock"),
    ("champion", "Champion", "Your champion"),
    ("name", "Name", "Your Riot ID name"),
    ("level", "Level", "Champion level"),
    ("gold", "Gold", "Current gold"),
    ("kills", "Kills", "Your kills"),
    ("deaths", "Deaths", "Your deaths"),
    ("assists", "Assists", "Your assists"),
    ("kda", "KDA", "Kills / deaths / assists"),
    ("kda_ratio", "KDA ratio", "(kills + assists) / deaths"),
    ("cs", "CS", "Creep score"),
    ("cs_per_min", "CS/min", "Creep score per minute"),
    ("ward_score", "Vision", "Vision score"),
    ("kill_participation", "KP", "Share of your team's kills you took part in"),
    ("team_kills", "Team kills", "Kills of your team"),
    ("enemy_kills", "Enemy kills", "Kills of the enemy team"),
    ("health", "Health", "Current / max health"),
    ("resource", "Mana", "Current / max mana, energy…"),
    ("ad", "AD", "Attack damage"),
    ("ap", "AP", "Ability power"),
    ("armor", "Armor", "Armor"),
    ("mr", "MR", "Magic resist"),
    ("attack_speed", "AS", "Attack speed"),
    ("move_speed", "MS", "Move speed"),
    ("crit", "Crit", "Critical strike chance"),
    ("ability_haste", "AH", "Ability haste"),
    ("attack_range", "Range", "Attack range"),
    ("life_steal", "Life steal", "Life steal"),
    ("omnivamp", "Omnivamp", "Omnivamp"),
    ("lethality", "Lethality", "Lethality"),
    ("armor_pen", "Armor pen", "Percent armor penetration"),
    ("magic_pen", "Magic pen", "Flat magic penetration"),
    ("magic_pen_percent", "Magic pen %", "Percent magic penetration"),
    ("tenacity", "Tenacity", "Tenacity"),
    ("heal_shield_power", "Heal/shield", "Heal and shield power"),
    ("game_mode", "Mode", "Game mode"),
];

pub fn label(name: &str) -> &str {
    VARIABLES.iter().find(|(n, ..)| *n == name).map(|(_, l, _)| *l).unwrap_or(name)
}

pub fn format_time(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    format!("{:02}:{:02}", s / 60, s % 60)
}

/// The API reports some values as 0–1 fractions and others as percents.
fn pct(v: f64) -> String {
    let p = if v.abs() <= 1.0 { v * 100.0 } else { v };
    format!("{p:.0}%")
}

/// Percent penetration is reported as a multiplier (1.0 = none, 0.7 = 30%).
fn pen_pct(v: f64) -> String {
    if v <= 0.0 || v > 1.0 {
        return "0%".into();
    }
    format!("{:.0}%", (1.0 - v) * 100.0)
}

/// The value of one variable as display text, or `None` if the name is unknown
/// or the value is not available (e.g. while spectating).
pub fn value(d: &AllGameData, game_time: f64, name: &str) -> Option<String> {
    let me = d.me();
    let ap = d.active_player.as_ref();
    let cs = ap.map(|a| &a.champion_stats);
    let my_team = d.my_team();
    let enemy_team = if my_team == "ORDER" { "CHAOS" } else { "ORDER" };
    let minutes = (game_time / 60.0).max(1.0 / 60.0);
    Some(match name {
        "time" => format_time(game_time),
        "game_mode" => d.game_data.game_mode.clone(),
        "team_kills" => d.team_kills(my_team).to_string(),
        "enemy_kills" => d.team_kills(enemy_team).to_string(),
        "champion" => me?.champion_name.clone(),
        "name" => {
            let a = ap?;
            if !a.riot_id_game_name.is_empty() {
                a.riot_id_game_name.clone()
            } else {
                a.summoner_name.split('#').next().unwrap_or_default().to_string()
            }
        }
        "level" => ap.map(|a| a.level).or(me.map(|p| p.level))?.to_string(),
        "gold" => format!("{:.0}", ap?.current_gold.floor()),
        "kills" => me?.scores.kills.to_string(),
        "deaths" => me?.scores.deaths.to_string(),
        "assists" => me?.scores.assists.to_string(),
        "kda" => {
            let s = &me?.scores;
            format!("{}/{}/{}", s.kills, s.deaths, s.assists)
        }
        "kda_ratio" => {
            let s = &me?.scores;
            if s.deaths == 0 {
                if s.kills + s.assists == 0 { "0.00".into() } else { "Perfect".into() }
            } else {
                format!("{:.2}", (s.kills + s.assists) as f64 / s.deaths as f64)
            }
        }
        "cs" => me?.scores.creep_score.to_string(),
        "cs_per_min" => format!("{:.1}", me?.scores.creep_score as f64 / minutes),
        "ward_score" => format!("{:.0}", me?.scores.ward_score),
        "kill_participation" => {
            let s = &me?.scores;
            let team = d.team_kills(my_team);
            if team == 0 {
                "0%".into()
            } else {
                format!("{:.0}%", 100.0 * (s.kills + s.assists) as f64 / team as f64)
            }
        }
        "health" => {
            let c = cs?;
            format!("{:.0} / {:.0}", c.current_health, c.max_health)
        }
        "resource" => {
            let c = cs?;
            if c.resource_max <= 0.0 {
                "—".into()
            } else {
                format!("{:.0} / {:.0}", c.resource_value, c.resource_max)
            }
        }
        "ad" => format!("{:.0}", cs?.attack_damage),
        "ap" => format!("{:.0}", cs?.ability_power),
        "armor" => format!("{:.0}", cs?.armor),
        "mr" => format!("{:.0}", cs?.magic_resist),
        "attack_speed" => format!("{:.2}", cs?.attack_speed),
        "move_speed" => format!("{:.0}", cs?.move_speed),
        "crit" => pct(cs?.crit_chance),
        "ability_haste" => format!("{:.0}", cs?.ability_haste),
        "attack_range" => format!("{:.0}", cs?.attack_range),
        "life_steal" => pct(cs?.life_steal),
        "omnivamp" => pct(cs?.omnivamp),
        "lethality" => format!("{:.0}", cs?.physical_lethality),
        "armor_pen" => pen_pct(cs?.armor_penetration_percent),
        "magic_pen" => format!("{:.0}", cs?.magic_penetration_flat),
        "magic_pen_percent" => pen_pct(cs?.magic_penetration_percent),
        "tenacity" => pct(cs?.tenacity),
        "heal_shield_power" => pct(cs?.heal_shield_power),
        _ => return None,
    })
}

/// Label for a variable; "resource" uses the champion's resource name.
pub fn display_label(d: &AllGameData, name: &str) -> String {
    if name == "resource" {
        if let Some(t) = d.active_player.as_ref().map(|a| a.champion_stats.resource_type.as_str()) {
            if !t.is_empty() && t != "NONE" {
                let mut s = t.to_lowercase();
                if let Some(first) = s.get_mut(0..1) {
                    first.make_ascii_uppercase();
                }
                return s;
            }
        }
    }
    label(name).to_string()
}

/// Replace `{name}` placeholders. Unknown names are left as they are; `{{` gives `{`.
pub fn fill_template(template: &str, d: &AllGameData, game_time: f64) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(stripped) = after.strip_prefix('{') {
            out.push('{');
            rest = stripped;
            continue;
        }
        match after.find('}') {
            Some(end) => {
                let key = after[..end].trim();
                match value(d, game_time, key) {
                    Some(v) => out.push_str(&v),
                    None if VARIABLES.iter().any(|(n, ..)| *n == key) => out.push('–'),
                    None => {
                        out.push('{');
                        out.push_str(&after[..=end]);
                    }
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{AllGameData, SAMPLE_GAME_JSON};

    fn d() -> AllGameData {
        AllGameData::from_json(SAMPLE_GAME_JSON).unwrap()
    }

    #[test]
    fn every_variable_has_a_value_in_the_sample() {
        let d = d();
        for (name, ..) in VARIABLES {
            let v = value(&d, 1112.5, name);
            assert!(v.as_deref().is_some_and(|s| !s.is_empty()), "{name} has no value");
        }
    }

    #[test]
    fn time_format() {
        assert_eq!(format_time(0.0), "00:00");
        assert_eq!(format_time(1112.5), "18:32");
        assert_eq!(format_time(3725.0), "62:05");
    }

    #[test]
    fn template_filling() {
        let d = d();
        assert_eq!(fill_template("t={time}", &d, 61.0), "t=01:01");
        assert_eq!(fill_template("{unknown} {{x}", &d, 0.0), "{unknown} {x}");
        assert_eq!(fill_template("open {time", &d, 0.0), "open {time");
        assert!(fill_template("{champion}", &d, 0.0).contains("Ahri"));
    }

    #[test]
    fn spectator_values_are_missing_not_wrong() {
        let mut d = d();
        d.active_player = None;
        assert_eq!(value(&d, 100.0, "kda"), None);
        assert_eq!(value(&d, 100.0, "time").as_deref(), Some("01:40"));
        assert_eq!(fill_template("{kda}", &d, 0.0), "–");
    }

    #[test]
    fn penetration_and_percent() {
        assert_eq!(pen_pct(1.0), "0%");
        assert_eq!(pen_pct(0.6), "40%");
        assert_eq!(pct(0.25), "25%");
        assert_eq!(pct(30.0), "30%");
    }
}
