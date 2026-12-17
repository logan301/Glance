# Glance

Glance is a lightweight, transparent, always-on-top desktop overlay for League of Legends written in Rust. It reads match data directly from the game and displays customizable widgets over your screen while you play. Mouse clicks pass through the overlay straight into the game, so it never interferes with your gameplay.

- **Transparent & Click-Through:** Runs directly over your game without blocking your mouse or inputs.
- **Camp & objective timers:** Jungle camps you start with a hotkey or a click; dragon, Baron, Herald and Voidgrubs follow the game's own kill announcements.
- **Everything on/off:** Every widget, row, column, camp and event type has its own checkbox, and any widget can get a hotkey to hide/show it mid-game.
- **Visual Edit Mode:** Drag to move, drag to resize, and customize options using an built-in UI panel.
- **Official data only:** Reads data from Riot's local game API without modifying game files or memory.
- **Highly Customizable:** Customize themes, colors, fonts, hotkeys, layout grid snapping, and individual widget styles.
- **Auto-Reloading Config:** Automatically reloads changes to `config.toml` instantly while the app is running.

---

## Is this allowed?

The app is built to follow Riot's rules for third-party apps: the [Developer General Policies](https://developer.riotgames.com/policies/general) (last updated May 29, 2025), the [League of Legends policy](https://developer.riotgames.com/docs/lol) and [Riot's stance on third-party applications](https://support.riotgames.com/en-us/riot/events/third-party-applications). Checked December 2026.

**What the app does**
- Reads Riot's official **Live Client Data API** (`https://127.0.0.1:2999`), which the game itself runs on your PC during a match. Riot documents this API for third-party apps.
- Draws in its own transparent window. It never touches the game's files or memory, never injects anything, and never presses keys or clicks for you.

**What it deliberately does not do**
- **No hidden information.** Riot: *"Products must not use or incorporate information not present in the game client that would give players a competitive edge"* and *"may not provide any game-session-specific information that would be previously unknown to the player."* So:
  - Jungle camp timers **never start by themselves**. You start them when you see a camp cleared (hotkey or click), exactly like a stopwatch.
  - Dragon, Baron, Herald and Voidgrub timers start only from the kill announcements the game shows every player, plus their fixed spawn times.
  - The scoreboard shows only what the in-game scoreboard (Tab) shows. Vision score and player names are shown for **your team only**.
  - No enemy ultimate or summoner spell timers. Riot banned enemy ultimate tracking in March 2025, *"automatically or manually"*.
- **No decisions made for you.** There are no "go do dragon now" style alerts. Timers only change colour shortly before a spawn.
- **No de-anonymizing.** It never shows names the game hides.
- **No ads and no paid features.** Riot forbids ads inside its games.

**If you share the app with other people:** Riot says *"All products must be registered in, and audited by Riot Games through the Developer Portal"*, and new features must be audited too. Registering is free at [developer.riotgames.com](https://developer.riotgames.com) and needs your own Riot account. Do this before you publish it.

No third-party app can promise you'll never be flagged. Riot's own advice: if you're unsure about an app, don't use it. This one only uses Riot's documented API and follows the rules above.

---

## Install

Follow these steps to build and run Glance from source:

1. Install Rust by downloading `rustup` from [https://rustup.rs](https://rustup.rs). On Windows, choose the default installation option, which also installs the required Visual Studio C++ build tools.

2. Download or copy the `glance` project folder to your computer, then open a terminal in that folder:
```bash
cd glance
```

3. Build the program in release mode:
```bash
cargo build --release
```

4. The built executable will be located inside the target folder:
- **Windows:** `target/release/glance.exe`
- **macOS / Linux:** `target/release/glance`

---

## First run

1. Open League of Legends and set your video display mode to **Borderless** or **Windowed** under **Settings > Video > Window Mode**. Overlays cannot draw on top of exclusive Fullscreen mode.
2. Start Glance (run the executable built in the step above).
   On the very first start the overlay opens in edit mode by itself.
3. Press `Ctrl+Shift+E` to enter **Edit Mode**.
4. Left-click and drag widgets to place them anywhere on your screen. Drag the bottom-right corner of any widget to resize it.
5. Use the "Glance settings" panel on screen to pick a theme or change widget options.
6. Press `Ctrl+Shift+E` again (or click **Done**) to leave edit mode. Your layout is saved automatically.

---

## Hotkeys

Hotkeys use modifier keys (`Ctrl`, `Shift`, `Alt`, `Super`) joined with `+` and a main key (e.g., `Ctrl+Shift+E`, `Alt+F9`, `Ctrl+Numpad5`). Set a hotkey to `""` in `config.toml` to disable it.

| Hotkey Setting | Default | Action |
| :--- | :--- | :--- |
| `toggle_edit` | `Ctrl+Shift+E` | Toggles edit mode (unlocks mouse, shows customizer UI and resize handles). |
| `toggle_visible` | `Ctrl+Shift+H` | Shows or hides the entire overlay window. |
| `reload_config` | `Ctrl+Shift+R` | Forces an immediate reload of `config.toml` from disk. |
| `quit` | `""` | Closes the overlay application. |
| `timer_clicks` | `Ctrl+Shift+T` | Makes the camp timers clickable for a few seconds. Click a camp to start its timer, right-click to clear it. Then clicks go back to the game by themselves. |

Two more kinds of hotkeys, both empty by default:
- **A hotkey per camp** under `[timers.hotkeys]` (e.g. `blue = "Ctrl+Shift+1"`) starts that camp's timer.
- **A hotkey per widget** (`toggle_hotkey`, or "Hide/show hotkey" in the panel) hides/shows that widget mid-game. Give several widgets the same key to hide them together.

A global hotkey is taken away from every other program while the overlay runs, including the game. So pick combinations League doesn't use (`Ctrl+Shift+…` is a safe choice).

---

## Customizing

### Turning things on and off

| What | In the settings panel (`Ctrl+Shift+E`) | In `config.toml` |
| :--- | :--- | :--- |
| A whole widget | Tick its box under **Widgets** (or **All on** / **All off**) | `enabled = true` / `false` |
| A widget, mid-game | Set its **Hide/show hotkey**, then press it in game | `toggle_hotkey = "Ctrl+Shift+S"` |
| Rows of a stats widget | Tick/untick rows; unticked ones wait under "Off" | `fields = [...]` |
| Scoreboard columns and teams | Tick/untick columns, "Your team", "Enemy team" | `scoreboard_columns`, `show_allies`, `show_enemies` |
| Event types | Untick "All event types", then tick the ones you want | `event_types = [...]` |
| Camps on the timer list | Tick/untick camps | `camps = [...]` |
| Only running timers | "Only running timers" | `hide_ready = true` |
| Pop-up notes | General → "Show pop-up notes" | `show_notices = false` |
| The whole overlay | `Ctrl+Shift+H` | `toggle_visible` hotkey |

### Edit mode
Pressing the edit hotkey (`Ctrl+Shift+E`) unlocks the overlay:
- Drag any widget box to move it.
- Drag the bottom-right corner of a widget box to resize it.
- Use the **Glance settings** panel to change themes, switch global options, add, duplicate, or delete widgets, and customize widget styling using interactive color pickers.
- Click **Save** to write your changes to `config.toml`.
- When no match is running, entering edit mode automatically displays sample demo data so you can arrange your screen layout ahead of time.

### The config file
The app looks for `config.toml` in the following order:
1. Custom path specified via the `--config <path>` command-line flag.
2. Next to the program executable (Portable Mode), if present.
3. Per-user system configuration directory:

| OS | Default Config Path |
| :--- | :--- |
| **Windows** | `%APPDATA%\Glance\config\config.toml` |
| **macOS** | `~/Library/Application Support/Glance/config.toml` |
| **Linux** | `~/.config/glance/config.toml` |

Used the app back when it was called lol-overlay? On the first start, Glance copies your old `config.toml` and themes into its new folder. The old folder is left as it was.

On its first run, the app automatically creates `config.toml`, a reference file named `config.reference.toml`, and a `themes/` directory at the configuration location. 

Saving edits or modifying `config.toml` on disk automatically reloads your layout. If your file contains syntax errors, your previous settings remain active and a red error banner will appear on your screen.

#### General Configuration Options (`[general]`)
- `theme`: Theme name (e.g. `"midnight"`).
- `api_url`: Live Client Data API address (default: `"https://127.0.0.1:2999/liveclientdata/allgamedata"`).
- `poll_interval_ms`: API fetch interval in milliseconds (`100` to `10000`).
- `demo_mode`: `"auto"` (sample data in edit mode when offline), `"always"`, or `"never"`.
- `hide_when_no_game`: `true` or `false` (hides widgets when out of game).
- `show_notices`: `true` or `false` (short pop-up notes; errors always show).
- `opacity`: Overall window opacity from `0.05` to `1.0`.
- `ui_scale`: Global UI scale multiplier from `0.5` to `3.0` (`1.0` = 100%).
- `snap_to_grid`: `true` or `false` to align widgets while dragging.
- `grid_size`: Grid size in pixels for snapping (e.g. `10`).
- `font_path`: Path to a custom `.ttf` or `.otf` font file (`""` for default font).
- `window_mode`: `"auto"` (primary monitor) or `"manual"` (uses `window_x`, `window_y`, `window_width`, `window_height`).

### Widgets
Add widgets using `[[widget]]` blocks. Widgets render in order from top to bottom (later widgets draw over earlier ones).

Common properties for all widgets: `id`, `kind`, `enabled`, `title`, `x`, `y`, `width`, `height`, `align` (`"left"`, `"center"`, or `"right"`), `toggle_hotkey` (hide/show hotkey, `""` = none).

When the app saves, each widget lists only the options its kind uses, so the file stays short.

Optional style overrides for any widget: `font_size`, `background`, `border`, `border_width`, `corner_radius`, `padding`, `text_color`, `accent`, `opacity`.

| Kind | Description | Specific Options |
| :--- | :--- | :--- |
| `clock` | Displays elapsed match time (`mm:ss`). | None |
| `stats` | Displays stat key-value rows. | `fields` (array of variables), `columns` (number from 1 to 6) |
| `scoreboard` | Table showing player metrics (what the in-game Tab scoreboard shows). | `scoreboard_columns` (array: `champion`, `name`, `level`, `kda`, `cs`, `ward_score`, `respawn`, `position`; `name` and `ward_score` are shown for your team only), `show_allies`, `show_enemies` |
| `team_score` | Kills, towers, dragons, and barons for both teams. | None |
| `event_feed` | Displays recent match announcements. | `max_events`, `event_lifetime_secs` (`0` = never hide), `event_types` (array of types; `[]` = all) |
| `cs_tracker` | Compares your CS against a target goal. | `cs_target` (CS per minute target number) |
| `custom_text` | Renders custom text with placeholder variables. | `text` (string containing placeholders like `{kda}`) |
| `camp_timers` | Jungle camp and objective timers. | `camps` (array, see below), `columns` (1 to 6), `hide_ready` (`true` = only running timers) |

*Valid Event Types:* `ChampionKill`, `Multikill`, `FirstBlood`, `Ace`, `TurretKilled`, `FirstBrick`, `InhibKilled`, `InhibRespawned`, `DragonKill`, `HeraldKill`, `BaronKill`, `HordeKill`, `AtakhanKill`, `GameStart`, `MinionsSpawning`, `GameEnd`.

### Camp timers

The `camp_timers` widget lists camps and objectives with a countdown, `up`, `taken` (spawns once and was taken) or `gone` (left the map). A timer turns the accent colour 30 seconds (`soon_secs`) before the camp is up.

**Starting a camp timer** (when you see a camp cleared):
1. Press `Ctrl+Shift+T`. A bar at the bottom says the timers are clickable.
2. Click the camp. Right-click clears a timer. Each click gives you 4 more seconds (`click_mode_secs`), then clicks go back to the game by themselves.

Or give a camp its own hotkey (settings panel → **Camp timers**, or `[timers.hotkeys]` in `config.toml`) and press it right after clearing the camp.

**Objectives start by themselves** from the game's kill announcements: dragon (and the Elder Dragon after a soul), Baron, Rift Herald and Voidgrubs. Before the first spawn they count down to it.

Camp names for `camps`: `dragon`, `grubs`, `herald`, `baron`, `scuttle_top`, `scuttle_bot`, `blue`, `gromp`, `wolves`, `raptors`, `red`, `krugs`, and the same six with `enemy_` in front (e.g. `enemy_blue`). Enemy camps are off by default; they also start only when you start them.

**Times** (Summoner's Rift, Season 2026; change them under `[timers.respawn_secs]`, `[timers.spawn_secs]` and `[timers.leave_secs]` if a patch changes them):

| Camp | First spawn | Respawn |
| :--- | :--- | :--- |
| Blue / Red buff | 1:30 | 5:00 |
| Gromp, Wolves, Raptors, Krugs | 1:30 | 2:15 |
| Scuttle crabs | 3:30 | 2:30 |
| Dragon | 5:00 | 5:00 (Elder: 6:00) |
| Voidgrubs | 8:00 | once, leave at 14:45 |
| Rift Herald | 15:00 | once, leaves at 19:45 |
| Baron | 20:00 | 6:00 |

Timers reset by themselves when a new game starts. They need Summoner's Rift; on ARAM the widget says there are no camps.

### Variables
Use these variables inside the `stats` widget fields list or inside `custom_text` string placeholders:

| Variable | Description | Variable | Description |
| :--- | :--- | :--- | :--- |
| `time` | Current match clock | `resource` | Current / Max Mana/Energy |
| `champion` | Champion name | `ad` | Attack Damage |
| `name` | Your Riot ID | `ap` | Ability Power |
| `level` | Current level | `armor` | Armor |
| `gold` | Current gold | `mr` | Magic Resist |
| `kills` | Total kills | `attack_speed` | Attack Speed |
| `deaths` | Total deaths | `move_speed` | Movement Speed |
| `assists` | Total assists | `crit` | Critical Strike Chance (%) |
| `kda` | Formatted K/D/A ratio | `ability_haste` | Ability Haste |
| `kda_ratio` | Calculated KDA ratio | `attack_range` | Attack Range |
| `cs` | Creep score | `life_steal` | Life Steal (%) |
| `cs_per_min` | Creep score per minute | `omnivamp` | Omnivamp (%) |
| `ward_score` | Vision score | `lethality` | Lethality |
| `kill_participation` | Kill Participation (%) | `armor_pen` | Armor Penetration (%) |
| `team_kills` | Total team kills | `magic_pen` | Flat Magic Penetration |
| `enemy_kills` | Total enemy kills | `magic_pen_percent` | Magic Penetration (%) |
| `health` | Current / Max Health | `tenacity` | Tenacity (%) |
| `game_mode` | Current Game Mode | `heal_shield_power` | Heal and Shield Power (%) |

### Custom text examples

```toml
# Example 1: KDA and CS/min summary
[[widget]]
id = "my_summary"
kind = "custom_text"
enabled = true
x = 20
y = 20
width = 200
height = 50
text = "KDA: {kda}\nCS/min: {cs_per_min}"
```

```toml
# Example 2: Combat Stats
[[widget]]
id = "my_offense"
kind = "custom_text"
enabled = true
x = 20
y = 80
width = 180
height = 50
text = "AD: {ad} | AP: {ap}\nCrit: {crit}"
```

```toml
# Example 3: Player info
[[widget]]
id = "player_header"
kind = "custom_text"
enabled = true
x = 20
y = 140
width = 220
height = 40
text = "{name} ({champion})"
```

### Themes
Built-in themes: `midnight` (default), `gold_trim`, `crimson`, `frost`, `neon`, `minimal`, `high_contrast`, and `light`.

To create a custom theme, place a file named `<name>.toml` inside your `themes/` folder and set `general.theme = "<name>"`. To override a built-in theme, name your file after the built-in theme.

Hex colors support `#RRGGBB` or `#RRGGBBAA` format (`00` = fully transparent, `FF` = fully solid).

Here is a complete custom theme file containing all 16 required fields:

```toml
name = "Custom Theme"
background = "#1A1A1AE6"
border = "#333333FF"
border_width = 1.0
corner_radius = 4.0
padding = 8.0
text = "#ffffff"
text_muted = "#aaaaaa"
accent = "#00aaff"
good = "#00ff00"
bad = "#ff0000"
ally = "#0088ff"
enemy = "#ff4444"
font_size = 15.0
title_font_size = 12.0
shadow = true
```

### Window/monitor settings
To place the overlay on a specific screen or secondary monitor, change `window_mode` to `"manual"` in `config.toml` and specify pixel coordinates:

```toml
[general]
window_mode = "manual"
window_x = 1920
window_y = 0
window_width = 1920
window_height = 1080
```

---

## Command-line options

| Option | Description |
| :--- | :--- |
| `--config <path>` | Specify a custom path to a `config.toml` file. |
| `--edit` | Launch the overlay directly in edit mode. |
| `--demo` | Force the overlay to display sample data constantly. |
| `--help` | Display command-line help and flag explanations. |

---

## Troubleshooting

**Overlay is not visible on top of League of Legends**
- Ensure your game video settings are set to **Borderless** or **Windowed**. Exclusive Fullscreen blocks overlays.
- Verify whether `hide_when_no_game` is set to `true` while you are outside an active match.
- Check if you accidentally toggled the overlay off using your `toggle_visible` hotkey.

**Widgets display "Waiting for game"**
- The overlay only receives live data during active matches.
- The local API is inactive while in the client lobby, champion select, or main menu.
- Replays or spectated matches may omit stats for your local champion.

**Hotkeys are not responding**
- Another application running on your PC might be capturing the same hotkey combination. Change the key binding in `config.toml`.
- On Linux, global hotkeys require an X11 display session. Global hotkeys are not supported on pure Wayland sessions.

**Red error message displayed on screen**
- Your `config.toml` has a formatting or syntax error. Read the red on-screen banner for the exact line number, fix the typo, and save the file.

**Mouse clicks do not pass through to the game**
- You are currently in Edit Mode. Press your edit hotkey (`Ctrl+Shift+E` by default) or click **Done** in the settings panel to exit edit mode and re-enable click-through.
- After leaving edit mode, click once into the game so it gets the keyboard back.
- You pressed the timer-click hotkey (`Ctrl+Shift+T`): the camp timers take clicks for a few seconds. Wait for the bar at the bottom to go away, or press the hotkey again.

**Nothing happens when I start it a second time** — only one copy can run at once; the first one is already running.

---

## Building from source / project layout

- `src/main.rs` — Application startup, window initialization, and event handling.
- `src/app.rs` — Main application state, render loops, and edit mode logic.
- `src/config.rs` — Configuration loading, saving, parsing, and auto-reloading logic.
- `src/theme.rs` — Built-in theme definitions and custom theme file parsing.
- `src/game.rs` — Live Client Data API reader; polls in a background thread.
- `src/vars.rs` — Stat variable processing and text placeholder evaluation.
- `src/widgets.rs` — Rendering logic for all overlay widgets.
- `src/camps.rs` — Camp and objective timer rules and default times.
- `assets/config.default.toml` — Default configuration template.
- `assets/themes/*.toml` — Built-in theme definitions.
- `tests/fixtures/allgamedata.json` — Sample API payload for offline demo rendering and testing.

---

## License

Distributed under the [MIT License](LICENSE).

Glance isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.
