// Hide the console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod camps;
mod config;
mod game;
mod theme;
mod vars;
mod widgets;

use config::{Config, WindowMode};
use eframe::egui;
use std::path::PathBuf;

const HELP: &str = "\
Glance — a customizable in-game overlay for League of Legends

USAGE: glance [OPTIONS]

OPTIONS:
  --config <path>   Use this config file instead of the default location
  --edit            Start in edit mode (move/resize widgets, settings panel)
  --demo            Always show sample game data (for trying out layouts)
  --help            Show this text

Glance isn't endorsed by Riot Games and doesn't reflect the views or opinions
of Riot Games or anyone officially involved in producing or managing Riot Games
properties. Riot Games, and all associated properties are trademarks or registered
trademarks of Riot Games, Inc.
";

struct Cli {
    config: Option<PathBuf>,
    edit: bool,
    demo: bool,
}

fn parse_args() -> Result<Cli, String> {
    let mut cli = Cli { config: None, edit: false, demo: false };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--config" | "-c" => {
                cli.config = Some(args.next().ok_or("--config needs a file path")?.into());
            }
            "--edit" | "-e" => cli.edit = true,
            "--demo" | "-d" => cli.demo = true,
            "--help" | "-h" => {
                println!("{HELP}");
                std::process::exit(0);
            }
            other => return Err(format!("unknown option {other}\n\n{HELP}")),
        }
    }
    Ok(cli)
}

fn main() -> eframe::Result {
    let cli = match parse_args() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    // Only one overlay at a time: a second copy would fight over the hotkeys.
    // Holding a local port open is a lock that the OS frees even after a crash.
    let _instance_lock = match std::net::TcpListener::bind(("127.0.0.1", 47811)) {
        Ok(l) => l,
        Err(_) => {
            eprintln!("Glance is already running.");
            std::process::exit(1);
        }
    };
    // TLS for the game's local HTTPS API. ring is deprecated in rustls only for
    // lacking post-quantum key exchange, which does not matter for 127.0.0.1;
    // it builds everywhere without extra tools (unlike aws-lc).
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();

    let config_path = config::resolve_config_path(cli.config);
    let first_run = match config::ensure_files(&config_path) {
        Ok(created) => created,
        Err(e) => {
            eprintln!("could not create {}: {e}", config_path.display());
            false
        }
    };
    let (config, load_error) = match Config::load(&config_path) {
        Ok(c) => (c, None),
        Err(e) => (Config::default(), Some(e)),
    };

    let g = &config.general;
    let (pos, size) = match g.window_mode {
        WindowMode::Manual => ([g.window_x, g.window_y], [g.window_width, g.window_height]),
        // Resized to the monitor on the first frame.
        WindowMode::Auto => ([0.0, 0.0], [1920.0, 1080.0]),
    };
    let viewport = egui::ViewportBuilder::default()
        .with_title("Glance")
        .with_app_id("glance")
        .with_transparent(true)
        .with_decorations(false)
        .with_always_on_top()
        .with_mouse_passthrough(true)
        .with_taskbar(false)
        .with_resizable(false)
        // Don't steal keyboard focus from the game when starting.
        .with_active(false)
        .with_position(pos)
        .with_inner_size(size);
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        persist_window: false,
        ..Default::default()
    };
    let start = app::StartOptions {
        config_path,
        config,
        load_error,
        first_run,
        start_in_edit: cli.edit,
        force_demo: cli.demo,
    };
    eframe::run_native("Glance", options, Box::new(|cc| Ok(Box::new(app::OverlayApp::new(cc, start)))))
}
