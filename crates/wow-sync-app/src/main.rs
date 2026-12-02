//! WoW Sync. A normal start reads the remembered setup, or detects the game and Dropbox
//! read-only and shows the setup form.
//!
//! Developer mode runs on the install you point it at (use a copy or a synthetic one):
//!   wow-sync --dev --install <root> --state <dir> --provider <dir> [--name N]
//!            [--folder _forever_] [--start-hidden] [--hide-after-secs N]
//! Window-state options for evidence: --theme --page --zoom.
//! The diagnostic log is on by default: <state dir>\logs\wow-sync.log (rotated to .1 at 1 MiB;
//! the state dir is %LOCALAPPDATA%\WoWSync\state, or --state). $WOWSYNC_LOG overrides the path.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod art;
mod assets;
mod backend;
mod brand;
mod consent;
mod diag_log;
mod log_tail;
mod log_ui;
mod model;
mod pages;
mod platform;
mod theme;
mod ui;
mod update;
mod updates;
mod win;

use std::path::PathBuf;

use gpui::{px, size, AppContext, Bounds, QuitMode, TitlebarOptions, WindowBounds, WindowOptions};
use wow_sync_snap::{EnrollRequest, GroupChoice, Setup, SnapError};

use app::{Args, Shell};
use backend::Backend;
use model::Page;
use theme::ThemeChoice;

struct Cli {
    args: Args,
    zoom: f32,
    dev: bool,
    install: Option<PathBuf>,
    provider: Option<PathBuf>,
    state: Option<PathBuf>,
    folder: String,
}

fn computer_name() -> String {
    #[cfg(windows)]
    let name = std::env::var("COMPUTERNAME").ok();
    #[cfg(not(windows))]
    let name = platform::host_name();
    name.filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "This computer".into())
}

fn parse() -> Cli {
    let v: Vec<String> = std::env::args().skip(1).collect();
    let val = |n: &str| {
        v.iter()
            .position(|a| a == n)
            .and_then(|i| v.get(i + 1))
            .cloned()
    };
    let dev = v.iter().any(|a| a == "--dev");
    Cli {
        args: Args {
            theme: val("--theme")
                .and_then(|s| ThemeChoice::parse(&s))
                .unwrap_or(ThemeChoice::System),
            page: val("--page").and_then(|s| Page::parse(&s)),
            start_hidden: v.iter().any(|a| a == "--start-hidden"),
            hide_after: val("--hide-after-secs").and_then(|s| s.parse().ok()),
            dev,
            lab: false,
            lab_error: None,
            computer_name: val("--name").unwrap_or_else(computer_name),
        },
        zoom: val("--zoom")
            .and_then(|s| s.parse::<f32>().ok())
            .unwrap_or(1.0)
            .clamp(0.75, 3.0),
        dev,
        install: val("--install").map(PathBuf::from),
        provider: val("--provider").map(PathBuf::from),
        state: val("--state").map(PathBuf::from),
        folder: val("--folder").unwrap_or_else(|| "_forever_".into()),
    }
}

fn state_dir() -> PathBuf {
    #[cfg(not(windows))]
    if let Some(home) = platform::home_dir() {
        return platform::mac_state_dir(&home);
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("WoWSync").join("state")
}

/// Developer mode skips the setup form: it enrols the given install against the given
/// provider folder, joining the first group found there.
fn dev_enroll(state: &std::path::Path, cli: &Cli) -> Option<String> {
    let (Some(root), Some(provider)) = (&cli.install, &cli.provider) else {
        return Some("--install and --provider are both needed".into());
    };
    let _ = std::fs::create_dir_all(provider);
    let Ok(setup) = Setup::open(state) else {
        app::log_error("dev: could not open the setup state");
        return Some("could not open the setup state".into());
    };
    if setup.config().is_some() {
        return None;
    }
    let group = Setup::list_groups(provider)
        .into_iter()
        .next()
        .map(|g| GroupChoice::Join { group: g.group })
        .unwrap_or(GroupChoice::New {
            name: "My add-ons".into(),
        });
    let request = |group| EnrollRequest {
        dropbox: provider.clone(),
        install_root: root.clone(),
        folder: cli.folder.clone(),
        group,
        computer_name: cli.args.computer_name.clone(),
        confirmation: None,
    };
    let mut result = setup.enroll(request(group));
    // Another computer starting at the same moment may have made the group first: join it.
    if matches!(result, Err(SnapError::Refused(_))) {
        if let Some(g) = Setup::list_groups(provider).into_iter().next() {
            result = setup.enroll(request(GroupChoice::Join { group: g.group }));
        }
    }
    match result {
        Ok(i) => {
            app::log(&format!("dev: enrolled in group {}", i.group));
            None
        }
        Err(e) => {
            app::log_error(&format!("dev: enrol failed: {e}"));
            Some(e.to_string())
        }
    }
}

const USAGE: &str =
    "WoW Sync - keeps World of Warcraft add-ons and settings the same on your computers.

Usage: wow-sync [options]

Options:
  --help, -h            Show this text and exit (nothing is read or written).
  --version, -V         Show the version and exit.
  --start-hidden        Start in the tray without opening the window.
  --theme <name>        system, light or dark.
  --zoom <factor>       Interface scale, 0.75 to 3.
  --page <name>         Page to open first.
  --hide-after-secs <n> Hide the window after n seconds.

Developer options (all of --install, --state and --provider are needed together):
  --dev                 Developer mode.
  --install <folder>    Game install to use.
  --state <folder>      Where this run keeps its own state.
  --provider <folder>   Shared folder to use instead of Dropbox.
  --name <name>         Computer name.
  --folder <name>       Game version folder (default _forever_).
";

#[derive(Debug, PartialEq, Eq)]
enum Early {
    Run,
    Print { text: String, error: bool },
}

/// Answers `--help`, `--version` and unknown options before anything is read or written.
fn early(args: &[String]) -> Early {
    const WITH_VALUE: [&str; 9] = [
        "--install",
        "--state",
        "--provider",
        "--name",
        "--folder",
        "--theme",
        "--page",
        "--zoom",
        "--hide-after-secs",
    ];
    const FLAGS: [&str; 2] = ["--dev", "--start-hidden"];
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--help" | "-h" | "-?" | "/?" => {
                return Early::Print {
                    text: USAGE.into(),
                    error: false,
                }
            }
            "--version" | "-V" => {
                return Early::Print {
                    text: format!("WoW Sync {}\n", env!("CARGO_PKG_VERSION")),
                    error: false,
                }
            }
            _ if WITH_VALUE.contains(&a) => {
                if i + 1 >= args.len() {
                    return Early::Print {
                        text: format!("{a} needs a value.\n\n{USAGE}"),
                        error: true,
                    };
                }
                i += 1;
            }
            _ if FLAGS.contains(&a) => {}
            _ => {
                return Early::Print {
                    text: format!("Unknown option: {a}\n\n{USAGE}"),
                    error: true,
                }
            }
        }
        i += 1;
    }
    Early::Run
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if let Early::Print { text, error } = early(&argv) {
        win::console_print(&text, error);
        std::process::exit(if error { 2 } else { 0 });
    }
    std::panic::set_hook(Box::new(|info| app::log_error(&format!("PANIC {info}"))));
    let cli = parse();
    ui::set_zoom(cli.zoom);

    let developer = cli.dev && cli.install.is_some();
    let lab = cli.dev || cli.install.is_some() || cli.state.is_some() || cli.provider.is_some();
    let state = cli.state.clone().unwrap_or_else(|| {
        if lab {
            std::env::temp_dir().join(format!("wowsync-state-{}", std::process::id()))
        } else {
            state_dir()
        }
    });
    let _ = std::fs::create_dir_all(&state);
    diag_log::init(&state);
    app::log(&format!(
        "WoW Sync {} starting, dev={developer}, state {}",
        env!("CARGO_PKG_VERSION"),
        state.display()
    ));
    let key = format!(
        "{:x}{}",
        state
            .to_string_lossy()
            .bytes()
            .fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64)
                .wrapping_mul(0x100000001b3)),
        std::env::var("WOWSYNC_INSTANCE").unwrap_or_default()
    );
    let Some(show_event) = win::single_instance(&key) else {
        app::log("second instance signalled the first; exiting");
        return;
    };

    let lab_error = if lab { dev_enroll(&state, &cli) } else { None };
    let be = match Backend::start(&state, developer, app::log) {
        Ok(b) => b,
        Err(e) => {
            app::log_error(&format!("could not start the sync service: {e}"));
            return;
        }
    };
    let info = be.setup().ok().and_then(|s| s.computer_info());
    app::log("sync service started");

    let mut args = cli.args;
    args.dev = developer;
    args.lab = lab;
    args.lab_error = lab_error;
    gpui_platform::application()
        .with_assets(assets::Assets)
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            app::bind_keys(cx);
            let bounds = Bounds::centered(None, size(px(1040.), px(720.)), cx);
            let hidden = args.start_hidden;
            let handle = cx
                .open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(bounds)),
                        window_min_size: Some(size(px(760.), px(520.))),
                        show: !hidden,
                        titlebar: Some(TitlebarOptions {
                            title: Some("WoW Sync".into()),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                    move |window, cx| {
                        cx.new(|cx| Shell::new(args, be, info, show_event, window, cx))
                    },
                )
                .expect("open_window");
            if hidden {
                handle.update(cx, |app, _, _| app.hide()).ok();
            } else {
                cx.activate(true);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::{early, Early};

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn r13fix4_help_and_version_answer_without_starting() {
        for a in ["--help", "-h", "/?"] {
            match early(&args(&[a])) {
                Early::Print { text, error } => {
                    assert!(!error);
                    assert!(text.contains("Usage: wow-sync"), "{text}");
                }
                Early::Run => panic!("{a} must not start the program"),
            }
        }
        match early(&args(&["--version"])) {
            Early::Print { text, error } => {
                assert!(!error);
                assert!(text.starts_with("WoW Sync "), "{text}");
            }
            Early::Run => panic!("--version must not start the program"),
        }
        // Help wins even beside real options.
        assert!(matches!(
            early(&args(&["--dev", "--state", "x", "--help"])),
            Early::Print { error: false, .. }
        ));
    }

    #[test]
    fn r13fix4_unknown_options_are_refused_and_real_ones_run() {
        assert!(matches!(
            early(&args(&["--bogus"])),
            Early::Print { error: true, .. }
        ));
        assert!(matches!(
            early(&args(&["--state"])),
            Early::Print { error: true, .. }
        ));
        assert_eq!(
            early(&args(&[
                "--dev",
                "--install",
                "a",
                "--state",
                "b",
                "--provider",
                "c"
            ])),
            Early::Run
        );
        assert_eq!(early(&args(&["--start-hidden"])), Early::Run);
        assert_eq!(early(&[]), Early::Run);
    }
}
