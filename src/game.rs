//! Game data from Riot's Live Client Data API, and the background thread that polls it.
//!
//! The API is served by the game client on https://127.0.0.1:2999 only while a
//! match is running. It uses a self-signed certificate, so certificate checks are
//! turned off — that is safe here because the address is always your own PC.

use serde::Deserialize;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const SAMPLE_GAME_JSON: &str = include_str!("../tests/fixtures/allgamedata.json");

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AllGameData {
    pub active_player: Option<ActivePlayer>,
    pub all_players: Vec<Player>,
    pub events: Events,
    pub game_data: GameData,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ActivePlayer {
    pub champion_stats: ChampionStats,
    pub current_gold: f64,
    pub level: u32,
    pub riot_id: String,
    pub riot_id_game_name: String,
    pub summoner_name: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ChampionStats {
    pub ability_haste: f64,
    pub ability_power: f64,
    pub armor: f64,
    pub armor_penetration_flat: f64,
    pub armor_penetration_percent: f64,
    pub attack_damage: f64,
    pub attack_range: f64,
    pub attack_speed: f64,
    pub crit_chance: f64,
    pub current_health: f64,
    pub heal_shield_power: f64,
    pub life_steal: f64,
    pub magic_penetration_flat: f64,
    pub magic_penetration_percent: f64,
    pub magic_resist: f64,
    pub max_health: f64,
    pub move_speed: f64,
    pub omnivamp: f64,
    pub physical_lethality: f64,
    pub resource_max: f64,
    pub resource_type: String,
    pub resource_value: f64,
    pub tenacity: f64,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Player {
    pub champion_name: String,
    pub is_bot: bool,
    pub is_dead: bool,
    pub items: Vec<Item>,
    pub level: u32,
    pub position: String,
    pub respawn_timer: f64,
    pub riot_id: String,
    pub riot_id_game_name: String,
    pub summoner_name: String,
    pub scores: Scores,
    pub team: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    pub display_name: String,
    #[serde(rename = "itemID")]
    pub item_id: u32,
    pub count: u32,
    pub slot: u32,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Scores {
    pub assists: u32,
    pub creep_score: u32,
    pub deaths: u32,
    pub kills: u32,
    pub ward_score: f64,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Events {
    #[serde(rename = "Events")]
    pub events: Vec<GameEvent>,
}

/// One entry of the event list. Riot adds fields per event type, so everything
/// except the name and time is optional.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct GameEvent {
    #[serde(rename = "EventID")]
    pub id: i64,
    #[serde(rename = "EventName")]
    pub name: String,
    #[serde(rename = "EventTime")]
    pub time: f64,
    #[serde(rename = "KillerName")]
    pub killer: Option<String>,
    #[serde(rename = "VictimName")]
    pub victim: Option<String>,
    #[serde(rename = "Assisters")]
    pub assisters: Vec<String>,
    #[serde(rename = "Recipient")]
    pub recipient: Option<String>,
    #[serde(rename = "DragonType")]
    pub dragon_type: Option<String>,
    #[serde(rename = "Stolen", deserialize_with = "de_loose_bool")]
    pub stolen: bool,
    #[serde(rename = "TurretKilled")]
    pub turret: Option<String>,
    #[serde(rename = "InhibKilled")]
    pub inhib: Option<String>,
    #[serde(rename = "InhibRespawned")]
    pub inhib_respawned: Option<String>,
    #[serde(rename = "KillStreak")]
    pub kill_streak: Option<u32>,
    #[serde(rename = "AcingTeam")]
    pub acing_team: Option<String>,
    #[serde(rename = "Acer")]
    pub acer: Option<String>,
    #[serde(rename = "Result")]
    pub result: Option<String>,
}

/// Riot sends `"Stolen": "False"` (a string); accept strings and real booleans.
fn de_loose_bool<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum B {
        Bool(bool),
        Str(String),
        Other(serde::de::IgnoredAny),
    }
    Ok(match B::deserialize(d)? {
        B::Bool(b) => b,
        B::Str(s) => s.eq_ignore_ascii_case("true"),
        B::Other(_) => false,
    })
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GameData {
    pub game_mode: String,
    pub game_time: f64,
    pub map_name: String,
}

impl AllGameData {
    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| e.to_string())
    }

    /// The `allPlayers` entry for you (the active player), if any.
    pub fn me(&self) -> Option<&Player> {
        let ap = self.active_player.as_ref()?;
        let keys = [&ap.riot_id, &ap.summoner_name, &ap.riot_id_game_name];
        self.all_players.iter().find(|p| {
            keys.iter().any(|k| {
                !k.is_empty() && (*k == &p.riot_id || *k == &p.summoner_name || *k == &p.riot_id_game_name)
            })
        })
    }

    /// Your team ("ORDER"/"CHAOS"). Spectators get "ORDER" as the "ally" side.
    pub fn my_team(&self) -> &str {
        self.me().map(|p| p.team.as_str()).unwrap_or("ORDER")
    }

    /// Find a player by the name used in events (Riot ID game name or summoner name).
    pub fn player_by_name(&self, name: &str) -> Option<&Player> {
        if name.is_empty() {
            return None;
        }
        self.all_players.iter().find(|p| {
            p.riot_id_game_name == name || p.summoner_name == name || p.riot_id == name
        })
    }

    /// Total kills of a team.
    pub fn team_kills(&self, team: &str) -> u32 {
        self.all_players.iter().filter(|p| p.team == team).map(|p| p.scores.kills).sum()
    }
}

/// Connection status shown when there is no data.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    /// Have not asked yet.
    Starting,
    /// The API is not reachable: no game is running.
    NoGame,
    /// Connected, data is fresh.
    InGame,
    /// Reachable but the answer could not be read (loading screen, API change…).
    Error(String),
}

/// What the polling thread shares with the UI.
#[derive(Clone, Debug)]
pub struct Shared {
    pub status: Status,
    pub data: Option<AllGameData>,
    /// When `data` arrived; used to advance the clock smoothly between polls.
    pub received: Instant,
}

/// Settings the UI can change while the thread runs.
#[derive(Clone, Debug)]
pub struct PollSettings {
    pub url: String,
    pub interval: Duration,
}

pub struct Poller {
    pub shared: Arc<Mutex<Shared>>,
    pub settings: Arc<Mutex<PollSettings>>,
}

impl Poller {
    /// Start polling in a background thread. `on_update` is called after each
    /// poll (used to wake up the UI).
    pub fn start(settings: PollSettings, on_update: impl Fn() + Send + 'static) -> Self {
        let shared = Arc::new(Mutex::new(Shared {
            status: Status::Starting,
            data: None,
            received: Instant::now(),
        }));
        let settings = Arc::new(Mutex::new(settings));
        let (s2, set2) = (shared.clone(), settings.clone());
        std::thread::Builder::new()
            .name("game-poller".into())
            .spawn(move || poll_loop(s2, set2, on_update))
            .expect("could not start polling thread");
        Self { shared, settings }
    }
}

fn make_agent(timeout: Duration) -> ureq::Agent {
    use ureq::tls::TlsConfig;
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        // The game's certificate is self-signed and the host is always localhost.
        .tls_config(TlsConfig::builder().disable_verification(true).build())
        .build()
        .into()
}

fn poll_loop(shared: Arc<Mutex<Shared>>, settings: Arc<Mutex<PollSettings>>, on_update: impl Fn()) {
    let agent = make_agent(Duration::from_millis(1500));
    loop {
        let PollSettings { url, interval } = settings.lock().unwrap().clone();
        let (status, data) = fetch(&agent, &url);
        {
            let mut s = shared.lock().unwrap();
            s.status = status;
            if data.is_some() || s.status == Status::NoGame {
                s.data = data;
                s.received = Instant::now();
            }
        }
        on_update();
        // Poll slower while no game is running, to stay idle.
        let wait = if shared.lock().unwrap().status == Status::NoGame {
            interval.max(Duration::from_secs(2))
        } else {
            interval
        };
        std::thread::sleep(wait);
    }
}

fn fetch(agent: &ureq::Agent, url: &str) -> (Status, Option<AllGameData>) {
    let mut resp = match agent.get(url).call() {
        Ok(r) => r,
        Err(_) => return (Status::NoGame, None),
    };
    if !resp.status().is_success() {
        // 404 / 503 happen during the loading screen.
        return (Status::Error(format!("game answered HTTP {}", resp.status().as_u16())), None);
    }
    let body = match resp.body_mut().read_to_string() {
        Ok(b) => b,
        Err(e) => return (Status::Error(e.to_string()), None),
    };
    match AllGameData::from_json(&body) {
        Ok(d) if d.all_players.is_empty() => (Status::Error("waiting for the game to load".into()), None),
        Ok(d) => (Status::InGame, Some(d)),
        Err(e) => (Status::Error(format!("could not read game data: {e}")), None),
    }
}

/// Sample game for demo mode: the bundled example, with the clock and gold
/// moving so the layout can be judged "live".
pub fn demo_data(elapsed: f64) -> AllGameData {
    thread_local! {
        static BASE: AllGameData = AllGameData::from_json(SAMPLE_GAME_JSON).unwrap_or_default();
    }
    let mut d = BASE.with(|b| b.clone());
    let base_time = d.game_data.game_time;
    d.game_data.game_time = base_time + elapsed;
    if let Some(ap) = d.active_player.as_mut() {
        ap.current_gold += (elapsed * 2.1) % 3000.0;
    }
    let extra_cs = (elapsed / 7.0) as u32;
    if let Some(name) = d.active_player.as_ref().map(|a| a.riot_id.clone()) {
        for p in d.all_players.iter_mut() {
            if p.riot_id == name || p.summoner_name == name {
                p.scores.creep_score += extra_cs;
            }
            if p.is_dead {
                p.respawn_timer = (p.respawn_timer - elapsed).rem_euclid(30.0);
            }
        }
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> AllGameData {
        AllGameData::from_json(SAMPLE_GAME_JSON).expect("fixture parses")
    }

    #[test]
    fn fixture_parses_and_is_consistent() {
        let d = sample();
        assert_eq!(d.all_players.len(), 10);
        let me = d.me().expect("active player is in allPlayers");
        assert_eq!(me.champion_name, "Ahri");
        assert_eq!(d.my_team(), "ORDER");
        assert_eq!(d.team_kills("ORDER"), 14);
        assert_eq!(d.team_kills("CHAOS"), 9);
        assert_eq!(d.all_players.iter().filter(|p| p.is_dead).count(), 2);
        assert!(d.events.events.len() >= 20);
        assert!(d.events.events.windows(2).all(|w| w[0].time <= w[1].time));
        assert!((d.game_data.game_time - 1112.5).abs() < 0.01);
    }

    #[test]
    fn event_names_match_players() {
        let d = sample();
        for e in &d.events.events {
            for name in e.killer.iter().chain(e.victim.iter()).chain(e.assisters.iter()) {
                if e.name == "ChampionKill" || e.name == "Multikill" {
                    assert!(d.player_by_name(name).is_some(), "unknown name {name} in {}", e.name);
                }
            }
        }
    }

    #[test]
    fn stolen_accepts_strings_and_bools() {
        let e: GameEvent = serde_json::from_str(r#"{"EventName":"DragonKill","EventTime":1.0,"Stolen":"True"}"#).unwrap();
        assert!(e.stolen);
        let e: GameEvent = serde_json::from_str(r#"{"EventName":"DragonKill","EventTime":1.0,"Stolen":false}"#).unwrap();
        assert!(!e.stolen);
    }

    #[test]
    fn tolerates_missing_fields() {
        let d = AllGameData::from_json(r#"{"gameData":{"gameTime":5.0}}"#).unwrap();
        assert!(d.active_player.is_none());
        assert!(d.me().is_none());
        assert_eq!(d.my_team(), "ORDER");
    }

    #[test]
    fn demo_moves_clock() {
        let a = demo_data(0.0);
        let b = demo_data(10.0);
        assert!(b.game_data.game_time > a.game_data.game_time);
    }
}
