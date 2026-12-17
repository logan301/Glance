//! Camp and objective timers.
//!
//! Riot's rules for third-party apps say an app may only show what the player
//! already knows. So:
//! - Jungle camp timers (yours, the enemy's and the scuttle crabs) start only
//!   when YOU start them, with a hotkey or a click. The app never guesses them.
//! - Objective timers (dragon, baron, Rift Herald, Voidgrubs) start from the kill
//!   announcements the game shows to every player, and from the fixed spawn times.
//!
//! All times can be changed in config.toml under [timers], in case a patch
//! changes them. The defaults are Summoner's Rift times for Season 2026.

use crate::config::Timers;
use crate::game::AllGameData;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    /// Dragon, baron, herald, grubs: timers start from game events.
    Objective,
    /// Scuttle crabs.
    River,
    /// Camps on your side of the map.
    Ours,
    /// Camps on the enemy side of the map.
    Enemy,
}

pub struct CampDef {
    pub id: &'static str,
    pub label: &'static str,
    pub group: Group,
    /// Seconds until it comes back after being killed. 0 = it spawns only once.
    pub respawn: f32,
    /// When it first appears, on the game clock (seconds).
    pub first_spawn: f32,
    /// When it leaves the map if nobody takes it (game clock, seconds). 0 = never.
    pub leaves: f32,
}

const fn camp(id: &'static str, label: &'static str, group: Group, respawn: f32, first_spawn: f32) -> CampDef {
    CampDef { id, label, group, respawn, first_spawn, leaves: 0.0 }
}

use Group::*;

/// Every camp and objective the camp_timers widget knows, in display order.
pub const CAMPS: &[CampDef] = &[
    camp("dragon", "Dragon", Objective, 300.0, 300.0),
    CampDef { id: "grubs", label: "Voidgrubs", group: Objective, respawn: 0.0, first_spawn: 480.0, leaves: 885.0 },
    CampDef { id: "herald", label: "Herald", group: Objective, respawn: 0.0, first_spawn: 900.0, leaves: 1185.0 },
    camp("baron", "Baron", Objective, 360.0, 1200.0),
    camp("scuttle_top", "Top scuttle", River, 150.0, 210.0),
    camp("scuttle_bot", "Bot scuttle", River, 150.0, 210.0),
    camp("blue", "Blue", Ours, 300.0, 90.0),
    camp("gromp", "Gromp", Ours, 135.0, 90.0),
    camp("wolves", "Wolves", Ours, 135.0, 90.0),
    camp("raptors", "Raptors", Ours, 135.0, 90.0),
    camp("red", "Red", Ours, 300.0, 90.0),
    camp("krugs", "Krugs", Ours, 135.0, 90.0),
    camp("enemy_blue", "Enemy blue", Enemy, 300.0, 90.0),
    camp("enemy_gromp", "Enemy gromp", Enemy, 135.0, 90.0),
    camp("enemy_wolves", "Enemy wolves", Enemy, 135.0, 90.0),
    camp("enemy_raptors", "Enemy raptors", Enemy, 135.0, 90.0),
    camp("enemy_red", "Enemy red", Enemy, 300.0, 90.0),
    camp("enemy_krugs", "Enemy krugs", Enemy, 135.0, 90.0),
];

/// Respawn time of the Elder Dragon (it replaces the dragon once a team has its soul).
pub const ELDER_RESPAWN: f32 = 360.0;
/// Drakes a team needs for the dragon soul; after that the Elder Dragon spawns.
const SOUL_DRAKES: usize = 4;

/// The camps shown by a new camp_timers widget.
pub const DEFAULT_CAMPS: &[&str] = &[
    "dragon", "grubs", "herald", "baron", "scuttle_top", "scuttle_bot", "blue", "red", "gromp", "wolves",
    "raptors", "krugs",
];

pub fn find(id: &str) -> Option<&'static CampDef> {
    CAMPS.iter().find(|c| c.id == id)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum CampState {
    /// Not spawned yet for the first time.
    FirstSpawn { in_secs: f64 },
    /// Killed; back in this many seconds.
    Respawning { in_secs: f64 },
    /// Alive (as far as you know).
    Up,
    /// Taken, and it does not come back.
    Taken,
    /// Left the map without being taken.
    Gone,
}

impl CampState {
    /// Seconds until it is up, if it is counting down.
    pub fn countdown(self) -> Option<f64> {
        match self {
            CampState::FirstSpawn { in_secs } | CampState::Respawning { in_secs } => Some(in_secs),
            _ => None,
        }
    }
}

/// The current state of one camp, and the name to show for it.
///
/// `manual` is the game time at which a timer the player started runs out.
pub fn state(
    def: &CampDef,
    d: &AllGameData,
    t: f64,
    manual: Option<f64>,
    cfg: &Timers,
) -> (&'static str, CampState) {
    let mut label = def.label;
    let first = cfg.spawn(def) as f64;
    let leaves = cfg.leaves(def) as f64;

    // A timer the player started always wins while it runs.
    if let Some(at) = manual.filter(|at| *at > t) {
        if def.id == "dragon" && next_is_elder(d) {
            label = "Elder";
        }
        return (label, CampState::Respawning { in_secs: at - t });
    }

    fn events<'a>(d: &'a AllGameData, name: &'a str) -> impl Iterator<Item = &'a crate::game::GameEvent> {
        d.events.events.iter().filter(move |e| e.name == name)
    }
    let kills = |name: &'static str| events(d, name);
    let base = if t < first { CampState::FirstSpawn { in_secs: first - t } } else { CampState::Up };
    let st = match def.id {
        "dragon" => {
            let elder = next_is_elder(d);
            if elder {
                label = "Elder";
            }
            match kills("DragonKill").last() {
                Some(k) => {
                    let respawn = if elder { cfg.respawn_of("elder", ELDER_RESPAWN) } else { cfg.respawn(def) };
                    let back = k.time + respawn as f64;
                    if t < back { CampState::Respawning { in_secs: back - t } } else { CampState::Up }
                }
                None => base,
            }
        }
        "baron" => match kills("BaronKill").last() {
            Some(k) => {
                let back = k.time + cfg.respawn(def) as f64;
                if t < back { CampState::Respawning { in_secs: back - t } } else { CampState::Up }
            }
            None => base,
        },
        "herald" if kills("HeraldKill").next().is_some() => CampState::Taken,
        // One HordeKill event per grub; there are three.
        "grubs" if kills("HordeKill").count() >= 3 => CampState::Taken,
        _ => base,
    };
    // Objectives that spawn once leave the map at a set time.
    let st = match st {
        CampState::Up if leaves > 0.0 && t >= leaves => CampState::Gone,
        other => other,
    };
    (label, st)
}

/// True when the next dragon is the Elder Dragon: the last one was the Elder,
/// or a team has its dragon soul.
pub fn next_is_elder(d: &AllGameData) -> bool {
    let dragons: Vec<_> = d.events.events.iter().filter(|e| e.name == "DragonKill").collect();
    if dragons.last().and_then(|e| e.dragon_type.as_deref()) == Some("Elder") {
        return true;
    }
    ["ORDER", "CHAOS"].iter().any(|team| {
        dragons
            .iter()
            .filter(|e| e.dragon_type.as_deref() != Some("Elder"))
            .filter(|e| e.killer.as_deref().and_then(|k| d.player_by_name(k)).map(|p| p.team.as_str()) == Some(*team))
            .count()
            >= SOUL_DRAKES
    })
}

/// True on maps without Summoner's Rift camps (ARAM and the like).
pub fn map_has_camps(d: &AllGameData) -> bool {
    let map = d.game_data.map_name.as_str();
    let mode = d.game_data.game_mode.to_ascii_uppercase();
    !(map == "Map12" || mode.contains("ARAM") || mode == "CHERRY" || mode == "TFT")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{GameEvent, SAMPLE_GAME_JSON};

    fn sample() -> AllGameData {
        AllGameData::from_json(SAMPLE_GAME_JSON).unwrap()
    }

    fn ev(name: &str, time: f64, killer: &str, dragon: Option<&str>) -> GameEvent {
        GameEvent {
            name: name.into(),
            time,
            killer: Some(killer.into()),
            dragon_type: dragon.map(String::from),
            ..Default::default()
        }
    }

    #[test]
    fn ids_unique_and_defaults_known() {
        let mut ids: Vec<_> = CAMPS.iter().map(|c| c.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), CAMPS.len());
        for id in DEFAULT_CAMPS {
            assert!(find(id).is_some(), "{id}");
        }
    }

    #[test]
    fn camps_never_start_by_themselves() {
        // Jungle camps: only the first spawn and timers the player starts.
        let d = sample();
        let cfg = Timers::default();
        let blue = find("enemy_blue").unwrap();
        assert_eq!(state(blue, &d, 60.0, None, &cfg).1, CampState::FirstSpawn { in_secs: 30.0 });
        assert_eq!(state(blue, &d, 1000.0, None, &cfg).1, CampState::Up);
        assert_eq!(state(blue, &d, 1000.0, Some(1100.0), &cfg).1, CampState::Respawning { in_secs: 100.0 });
        assert_eq!(state(blue, &d, 1200.0, Some(1100.0), &cfg).1, CampState::Up);
    }

    #[test]
    fn dragon_from_events() {
        let d = sample(); // last dragon at 998.6, no soul yet
        let cfg = Timers::default();
        let dragon = find("dragon").unwrap();
        let (label, st) = state(dragon, &d, 1100.0, None, &cfg);
        assert_eq!(label, "Dragon");
        assert!(matches!(st, CampState::Respawning { in_secs } if (in_secs - 198.6).abs() < 1e-6));
        assert_eq!(state(dragon, &d, 1300.0, None, &cfg).1, CampState::Up);
        let empty = AllGameData::default();
        assert_eq!(state(dragon, &empty, 120.0, None, &cfg).1, CampState::FirstSpawn { in_secs: 180.0 });
    }

    #[test]
    fn elder_after_soul() {
        let mut d = sample();
        for (i, t) in [1300.0, 1600.0].iter().enumerate() {
            d.events.events.push(ev("DragonKill", *t, "JungleDiff", Some(if i == 0 { "Air" } else { "Fire" })));
        }
        // ORDER (JungleDiff) now has 4 drakes: soul, next is the Elder.
        assert!(next_is_elder(&d));
        let cfg = Timers::default();
        let (label, st) = state(find("dragon").unwrap(), &d, 1700.0, None, &cfg);
        assert_eq!(label, "Elder");
        assert_eq!(st, CampState::Respawning { in_secs: 1600.0 + 360.0 - 1700.0 });
    }

    #[test]
    fn once_only_objectives() {
        let d = sample(); // herald taken at 855.7; one grub at 395
        let cfg = Timers::default();
        assert_eq!(state(find("herald").unwrap(), &d, 1000.0, None, &cfg).1, CampState::Taken);
        assert_eq!(state(find("grubs").unwrap(), &d, 1000.0, None, &cfg).1, CampState::Gone);
        assert_eq!(state(find("grubs").unwrap(), &d, 600.0, None, &cfg).1, CampState::Up);
        let empty = AllGameData::default();
        assert_eq!(state(find("herald").unwrap(), &empty, 1200.0, None, &cfg).1, CampState::Gone);
        assert_eq!(state(find("baron").unwrap(), &empty, 1100.0, None, &cfg).1, CampState::FirstSpawn { in_secs: 100.0 });
    }

    #[test]
    fn edited_times_are_used() {
        let mut cfg = Timers::default();
        cfg.respawn_secs.insert("gromp".into(), 100.0);
        cfg.spawn_secs.insert("baron".into(), 1500.0);
        assert_eq!(cfg.respawn(find("gromp").unwrap()), 100.0);
        let empty = AllGameData::default();
        assert_eq!(state(find("baron").unwrap(), &empty, 1400.0, None, &cfg).1, CampState::FirstSpawn { in_secs: 100.0 });
    }

    #[test]
    fn aram_has_no_camps() {
        let mut d = sample();
        assert!(map_has_camps(&d));
        d.game_data.map_name = "Map12".into();
        assert!(!map_has_camps(&d));
    }
}
