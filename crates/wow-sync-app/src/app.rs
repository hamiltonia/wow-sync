//! App state, actions, tray and the window shell. Pages live in `pages.rs`; wording and
//! derivations are the pure `model.rs`; the engine is reached only through `backend.rs`.

use crate::backend::{Backend, Outcome, Payload};
use crate::consent::Consent;
use crate::model::{self, Page, NAV};
use crate::theme::{Mode, Palette, ThemeChoice};
use crate::ui::{icon, u, zoom};
use crate::win;
use gpui::accesskit::{Role, Toggled};
use gpui::{
    actions, div, prelude::*, rgb, transparent_black, AnyElement, App, Context, Div, FocusHandle,
    FontWeight, KeyDownEvent, Render, ScrollHandle, SharedString, Stateful, Window,
    WindowAppearance,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use wow_sync_snap::{
    Activity, ComputerInfo, FolderCheck, GroupChoice, GroupListing, HistoryEntry, Keep,
    ProgressEvent, Setup, SnapError, StatusSnapshot, UnsavedChoice, VariantPreview,
};

actions!(
    wow_sync,
    [
        FocusNextStop,
        FocusPrevStop,
        RegionNext,
        RegionPrev,
        Go1,
        Go2,
        Go3,
        Go4,
        Go5,
        Go6,
        CheckKey,
        CloseKey,
        QuitKey,
        EscKey
    ]
);

pub fn bind_keys(cx: &mut App) {
    use gpui::KeyBinding as K;
    cx.bind_keys([
        K::new("tab", FocusNextStop, None),
        K::new("shift-tab", FocusPrevStop, None),
        K::new("f6", RegionNext, None),
        K::new("shift-f6", RegionPrev, None),
        K::new("ctrl-1", Go1, None),
        K::new("ctrl-2", Go2, None),
        K::new("ctrl-3", Go3, None),
        K::new("ctrl-4", Go4, None),
        K::new("ctrl-5", Go5, None),
        K::new("ctrl-6", Go6, None),
        K::new("ctrl-,", Go5, None),
        K::new("f5", CheckKey, None),
        K::new("ctrl-r", CheckKey, None),
        K::new("ctrl-w", CloseKey, None),
        K::new("ctrl-q", QuitKey, None),
        K::new("escape", EscKey, None),
    ]);
}

#[derive(Clone, Debug, PartialEq)]
pub enum Sheet {
    FirstClose,
    Quit(String),
    Confirm {
        text: String,
        label: String,
        act: Box<Act>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum SetupAct {
    PickDropbox,
    UseDropbox(usize),
    PickGame,
    Select(usize),
    Identity,
    Scope,
    NewGroup,
    Join(usize),
    SetUp,
    Retry,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Nav(Page),
    SaveAsk(String),
    Save(String),
    CheckNow,
    UndoSyncAsk(String),
    UndoSync(String),
    UndoRestoreAsk(String),
    UndoRestore(String),
    RestoreAsk {
        variant: String,
        id: String,
        what: String,
    },
    Restore {
        variant: String,
        id: String,
    },
    PickKeep {
        variant: String,
        keep: Keep,
    },
    ResolveSettings(String),
    ApplyGroupSettings(String),
    ShareSettingsAsk {
        variant: String,
        removed: u64,
        now: u64,
        group: u64,
    },
    ShareSettings(String),
    ResolveUnsaved {
        variant: String,
        choice: UnsavedChoice,
    },
    HistoryVariant(usize),
    RemoveComputerAsk(String),
    RemoveComputer(String),
    PickWow(String),
    UseWow,
    PickDropbox,
    UseDropbox,
    SwitchGroupAsk(GroupChoice),
    SwitchGroup(GroupChoice),
    Retention {
        addons: bool,
        delta: i32,
    },
    RemoveV04Ask,
    RemoveV04,
    ToggleAutostart,
    ToggleClosingQuits,
    Theme(ThemeChoice),
    ExplainCloseAgain,
    SetLogFilter(u8),
    CopyLog,
    OpenLogFile,
    LogJumpToLatest,
    CheckUpdates,
    OpenRelease,
    OpenDataFolder,
    OpenSharedFolder,
    DismissNotice,
    SheetHide,
    SheetCancel,
    SheetQuit,
    SheetKeepRunning,
    SheetQuitWhenSafe,
    SheetConfirm,
    Quit,
    Setup(SetupAct),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Bk {
    Primary,
    Secondary,
    Link,
}

/// The tray menu is built once. Its items keep their ids and only their text and enabled state
/// change: a menu rebuilt while the popup is open drops the item being clicked.
pub struct TrayItems {
    pub head: MenuItem,
    pub open: MenuItem,
    pub save: MenuItem,
    pub check: MenuItem,
    pub quit: MenuItem,
}

pub struct TrayState {
    pub icon: TrayIcon,
    pub key: String,
    pub items: TrayItems,
}

#[derive(Serialize, Deserialize, Default, Clone, Copy)]
#[serde(default)]
struct Prefs {
    closing_quits: bool,
    first_close_seen: bool,
}

pub struct Args {
    pub theme: ThemeChoice,
    pub page: Option<Page>,
    pub start_hidden: bool,
    pub hide_after: Option<u64>,
    pub dev: bool,
    /// Any of --dev, --install, --state or --provider: real game, Dropbox and state are never read.
    pub lab: bool,
    /// Why the lab fixture could not be enrolled, if it could not.
    pub lab_error: Option<String>,
    pub computer_name: String,
}

/// The first-run look for a game and Dropbox. A lab launch never calls `discover`.
fn lookup_for_setup(
    lab: bool,
    lab_error: Option<&str>,
    discover: impl FnOnce() -> Result<Payload, SnapError>,
) -> Result<Payload, SnapError> {
    if lab {
        let why = lab_error.map(|e| format!(" ({e})")).unwrap_or_default();
        return Err(SnapError::Refused(format!(
            "The test folders could not be used{why}. Developer mode does not search for the real game or Dropbox."
        )));
    }
    discover()
}

#[derive(Default)]
pub struct SetupState {
    pub started: bool,
    pub looking: bool,
    pub installs: Vec<(PathBuf, String)>,
    pub dropbox_found: Vec<PathBuf>,
    pub dropbox: Option<PathBuf>,
    pub selected: Option<usize>,
    pub preview: Option<(PathBuf, VariantPreview)>,
    pub previewing: bool,
    pub consent: Consent,
    pub groups: Vec<GroupListing>,
    /// `None` starts a new group; `Some(i)` joins `groups[i]`.
    pub group: Option<usize>,
    pub group_name: String,
    pub working: bool,
}

pub struct Shell {
    pub be: Option<Backend>,
    pub status: StatusSnapshot,
    pub seen_gen: Option<u64>,
    pub progress: Option<ProgressEvent>,
    seen_progress: u64,
    progress_drawn: Instant,
    status_polled: Instant,
    pub info: Option<ComputerInfo>,
    pub args_dev: bool,
    lab: bool,
    lab_error: Option<String>,
    pub computer_name: String,
    pub state_dir: PathBuf,
    pub page: Page,
    pub notice: Option<(bool, String)>,
    pub saving: Option<String>,
    pub keep: HashMap<String, Keep>,
    pub history: HashMap<String, (Vec<HistoryEntry>, Vec<HistoryEntry>)>,
    pub hist_variant: usize,
    pub groups: Vec<GroupListing>,
    pub wow_check: Option<(String, PathBuf, FolderCheck)>,
    pub dropbox_check: Option<(PathBuf, FolderCheck)>,
    pub setup: SetupState,
    pub autostart: bool,
    prefs: Prefs,
    pub closing_quits: bool,
    pub first_close_done: bool,
    pub updates: Option<crate::updates::UpdateService>,
    started: Instant,
    updates_ticked: Instant,
    pub quit_pending: bool,
    pub theme: ThemeChoice,
    pub system: Mode,
    pub sheet: Option<Sheet>,
    pub sheet_from: Option<String>,
    pub in_sheet: bool,
    pub log_filter: crate::log_tail::LogFilter,
    pub log_follow: bool,
    pub log_tail: crate::log_tail::LogTail,
    log_polled: Instant,
    pub handles: HashMap<String, FocusHandle>,
    pub rov: HashMap<String, usize>,
    pub rov_keys: HashMap<String, Vec<String>>,
    pub scrolls: HashMap<String, ScrollHandle>,
    pub pending_focus: Option<String>,
    pub content_first: Option<String>,
    pub capture_first: bool,
    pub last_key: String,
    pub opener: String,
    pub hwnd: isize,
    pub visible: bool,
    pub tray: Option<TrayState>,
    pub last_title: String,
    pub region: usize,
    pub window_w: f32,
}

pub fn log(msg: &str) {
    crate::diag_log::write(crate::diag_log::Level::Info, msg);
}

pub fn log_warn(msg: &str) {
    crate::diag_log::write(crate::diag_log::Level::Warn, msg);
}

pub fn log_error(msg: &str) {
    crate::diag_log::write(crate::diag_log::Level::Error, msg);
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// What the log may say about an action: its kind only, never the names or paths in it.
pub fn act_label(act: &Act) -> String {
    let d = format!("{act:?}");
    d.split(['(', ' ', '{'])
        .next()
        .unwrap_or_default()
        .to_string()
}

#[cfg(windows)]
pub fn hwnd_of(window: &Window) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
        _ => 0,
    }
}

#[cfg(not(windows))]
pub fn hwnd_of(_window: &Window) -> isize {
    0
}

fn mode_of(a: WindowAppearance) -> Mode {
    match a {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Mode::Dark,
        _ => Mode::Light,
    }
}

fn prefs_path(state: &Path) -> PathBuf {
    state.join("app-prefs.json")
}

fn load_prefs(state: &Path) -> Prefs {
    std::fs::read(prefs_path(state))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

enum TrayEv {
    Click,
    Menu(MenuId),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TrayItem {
    Open,
    Save,
    Check,
    Quit,
    Unknown,
}

impl Shell {
    pub fn new(
        args: Args,
        be: Backend,
        info: Option<ComputerInfo>,
        show_event: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let state_dir = be.state_dir().to_path_buf();
        let prefs = load_prefs(&state_dir);
        let status = be.status();
        let updates = (!args.dev)
            .then(|| {
                let store =
                    wow_sync_adapters::localstate::LocalState::open_at(&state_dir.join("updates"))
                        .ok()?;
                let source = wow_sync_adapters::update_http::GithubReleases::new().ok()?;
                Some(crate::updates::UpdateService::new(
                    std::sync::Arc::new(store),
                    std::sync::Arc::new(source),
                    crate::update::SemVer::parse(env!("CARGO_PKG_VERSION"))?,
                    crate::updates::system_clock(),
                    std::sync::Arc::new(log),
                ))
            })
            .flatten();
        let (start_hidden, hide_after, theme) = (args.start_hidden, args.hide_after, args.theme);
        let mut app = Shell {
            be: Some(be),
            status,
            seen_gen: None,
            progress: None,
            seen_progress: 0,
            progress_drawn: Instant::now(),
            status_polled: Instant::now(),
            info,
            args_dev: args.dev,
            lab: args.lab,
            lab_error: args.lab_error,
            computer_name: args.computer_name,
            state_dir,
            page: args.page.unwrap_or(Page::Overview),
            notice: None,
            saving: None,
            keep: HashMap::new(),
            history: HashMap::new(),
            hist_variant: 0,
            groups: Vec::new(),
            wow_check: None,
            dropbox_check: None,
            setup: SetupState {
                group_name: "My add-ons".into(),
                ..Default::default()
            },
            autostart: !args.dev && win::autostart_enabled(),
            closing_quits: prefs.closing_quits,
            first_close_done: prefs.first_close_seen,
            prefs,
            updates,
            started: Instant::now(),
            updates_ticked: Instant::now(),
            quit_pending: false,
            theme,
            system: mode_of(window.appearance()),
            sheet: None,
            sheet_from: None,
            in_sheet: false,
            log_filter: crate::log_tail::LogFilter::All,
            log_follow: true,
            log_tail: crate::log_tail::LogTail::new(
                crate::diag_log::current_path().unwrap_or_default(),
            ),
            log_polled: Instant::now(),
            handles: HashMap::new(),
            rov: HashMap::new(),
            rov_keys: HashMap::new(),
            scrolls: HashMap::new(),
            pending_focus: Some("@content".into()),
            content_first: None,
            capture_first: false,
            last_key: String::new(),
            opener: String::new(),
            hwnd: hwnd_of(window),
            visible: true,
            tray: None,
            last_title: String::new(),
            region: 0,
            window_w: 1040.0,
        };
        if !app.status.enrolled {
            app.start_setup(cx);
        }
        app.page_entered(app.page);
        let entity = cx.entity();
        window.on_window_should_close(cx, move |_, cx| {
            entity.update(cx, |t, cx| t.request_close(cx));
            false
        });
        cx.observe_window_appearance(window, |t, window, cx| {
            t.system = mode_of(window.appearance());
            cx.notify();
        })
        .detach();
        app.make_tray();
        if start_hidden {
            app.visible = false;
        }
        let started = Instant::now();
        cx.spawn(async move |this, cx| {
            let mut hid = false;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                let mut evs: Vec<TrayEv> = Vec::new();
                while let Ok(e) = TrayIconEvent::receiver().try_recv() {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = e
                    {
                        evs.push(TrayEv::Click);
                    }
                }
                while let Ok(e) = MenuEvent::receiver().try_recv() {
                    evs.push(TrayEv::Menu(e.id));
                }
                if win::show_requested(show_event) {
                    evs.push(TrayEv::Click);
                }
                let hide_now =
                    !hid && hide_after.is_some_and(|s| started.elapsed() >= Duration::from_secs(s));
                hid |= hide_now;
                if this
                    .update(cx, |t, cx| {
                        t.pump(cx);
                        for e in evs {
                            t.tray_event(e, cx);
                        }
                        if hide_now {
                            t.hide();
                        }
                    })
                    .is_err()
                {
                    break;
                }
                if let Some(show) = win::take_visibility_request() {
                    cx.update(|app| {
                        if show {
                            app.activate(true);
                        } else {
                            app.hide();
                        }
                    });
                }
            }
        })
        .detach();
        app
    }

    pub fn pal(&self) -> Palette {
        Palette::of(self.theme.resolve(self.system))
    }

    pub fn setup_mode(&self) -> bool {
        !self.status.enrolled
    }

    pub fn busy(&self) -> bool {
        self.be.as_ref().is_some_and(|b| b.pending() > 0)
            || self
                .status
                .variants
                .iter()
                .any(|v| v.activity != Activity::Idle)
    }

    // ---- engine data ----

    /// The engine only reports activity once it starts packing; the first save spends minutes
    /// reading files before that, so the window counts a save in flight as real work.
    fn overlay_saving(&mut self) {
        let Some(name) = self.saving.clone() else {
            return;
        };
        if let Some(v) = self
            .status
            .variants
            .iter_mut()
            .find(|v| v.variant == name && v.activity == Activity::Idle)
        {
            v.activity = Activity::Publishing;
        }
    }

    fn end_saving(&mut self) {
        self.saving = None;
        if let Some(be) = &self.be {
            self.status = be.status();
        }
        self.refresh_tray();
    }

    /// Reads what the engine has published. The window redraws only when the status generation
    /// moved, when a command finished, or (throttled) while real work reports progress.
    fn pump(&mut self, cx: &mut Context<Self>) {
        let Some(be) = &self.be else { return };
        let mut changed = false;
        let outcomes = be.take_outcomes();
        let pv = be.progress_version();
        if self.status_polled.elapsed() >= Duration::from_millis(200) {
            self.status_polled = Instant::now();
            let s = be.status();
            if model::status_moved(self.seen_gen, s.generation) {
                self.seen_gen = Some(s.generation);
                self.status = s;
                self.progress = be.progress();
                self.overlay_saving();
                self.refresh_tray();
                if self.page == Page::History && !self.busy() {
                    self.load_history();
                }
                changed = true;
            }
        }
        if pv != self.seen_progress
            && self.visible
            && self.progress_drawn.elapsed() >= Duration::from_millis(500)
        {
            self.seen_progress = pv;
            self.progress_drawn = Instant::now();
            self.progress = self.be.as_ref().and_then(|b| b.progress());
            changed = true;
        }
        for o in outcomes {
            self.outcome(o, cx);
            changed = true;
        }
        self.log_watch(&mut changed);
        self.update_watch();
        if self.quit_pending && !self.busy() {
            self.finish_quit(cx);
            return;
        }
        if changed {
            cx.notify();
        }
    }

    fn update_watch(&mut self) {
        if self.updates_ticked.elapsed() >= Duration::from_secs(30) {
            self.updates_ticked = Instant::now();
            if let Some(u) = &self.updates {
                u.tick(true, self.started.elapsed().as_millis() as i64);
            }
        }
    }

    fn log_watch(&mut self, changed: &mut bool) {
        if self.visible
            && self.page == Page::Log
            && self.log_polled.elapsed() >= Duration::from_millis(500)
        {
            self.log_polled = Instant::now();
            if self.log_tail.poll() {
                *changed = true;
            }
        }
    }

    fn finish_quit(&mut self, cx: &mut Context<Self>) {
        log("quit: nothing is running, exiting");
        if let Some(be) = self.be.take() {
            let r = be.stop(Duration::from_secs(5));
            log(&format!(
                "engine stopped: finished={} waited {} ms",
                r.finished, r.waited_ms
            ));
        }
        cx.quit();
    }

    /// Runs `f` on a worker thread; its result comes back as an `Outcome`.
    pub fn cmd<F>(&self, label: &str, f: F)
    where
        F: FnOnce(&wow_sync_snap::Service, &Path) -> Result<Payload, SnapError> + Send + 'static,
    {
        if let Some(be) = &self.be {
            be.run(label, f);
        }
    }

    pub fn refresh_info(&self) {
        self.cmd("info", |_, dir| {
            let s = Setup::open(dir)?;
            s.computer_info()
                .map(Payload::Enrolled)
                .ok_or(SnapError::NotFound("this computer's setup".into()))
        });
    }

    pub fn load_history(&self) {
        if let Some(v) = self.status.variants.get(self.hist_variant) {
            let v = v.variant.clone();
            self.cmd("history", move |svc, _| {
                crate::backend::history_both(svc, &v)
            });
        }
    }

    fn page_entered(&mut self, p: Page) {
        match p {
            Page::History => self.load_history(),
            Page::Settings | Page::Computers => {
                self.refresh_info();
                if p == Page::Settings {
                    if let Some(i) = &self.info {
                        let d = i.dropbox.clone();
                        self.cmd("groups", move |_, _| {
                            Ok(Payload::Groups {
                                groups: Setup::list_groups(&d),
                                dropbox: d,
                            })
                        });
                    }
                }
            }
            Page::Log => {
                self.log_follow = true;
                self.log_tail.poll();
            }
            _ => {}
        }
    }

    fn outcome(&mut self, o: Outcome, cx: &mut Context<Self>) {
        let quiet = matches!(
            o.label.as_str(),
            "info" | "history" | "groups" | "Look for the game" | "Preview" | "Groups for setup"
        );
        match o.result {
            Ok(p) => {
                match p {
                    Payload::Note(n) => self.notice = Some((false, n)),
                    Payload::History {
                        variant,
                        addons,
                        settings,
                    } => {
                        self.history.insert(variant, (addons, settings));
                    }
                    Payload::Groups { dropbox, groups } => {
                        if self.setup_mode() {
                            self.setup.groups = groups;
                            self.setup.group = None;
                            let _ = dropbox;
                        } else {
                            self.groups = groups;
                        }
                    }
                    Payload::Discovery { installs, dropbox } => {
                        self.setup.looking = false;
                        if o.label == "Look for the game" {
                            self.setup.installs = installs;
                            self.setup.dropbox_found = dropbox.clone();
                            self.setup.dropbox = dropbox.first().cloned();
                            self.setup.selected = (!self.setup.installs.is_empty()).then_some(0);
                            self.after_setup_pick();
                        } else {
                            for i in installs {
                                if !self.setup.installs.contains(&i) {
                                    self.setup.installs.push(i);
                                }
                            }
                            self.setup.selected = Some(self.setup.installs.len().saturating_sub(1));
                            self.after_setup_pick();
                        }
                    }
                    Payload::Preview { root, preview } => {
                        self.setup.previewing = false;
                        self.setup.preview = Some((root, preview));
                    }
                    Payload::WowCheck {
                        variant,
                        path,
                        check,
                    } => self.wow_check = Some((variant, path, check)),
                    Payload::DropboxCheck { path, check } => {
                        self.dropbox_check = Some((path, check))
                    }
                    Payload::Enrolled(info) => {
                        let was = self.setup_mode();
                        self.info = Some(info);
                        if was && o.label == "Set up" {
                            self.setup.working = false;
                            if let Some(be) = &self.be {
                                let _ = be.reload();
                                self.status = be.status();
                                self.seen_gen = Some(self.status.generation);
                            }
                            self.refresh_tray();
                            self.page = Page::Overview;
                            self.notice = Some((
                                false,
                                "This computer is set up. Press Save add-ons on the computer whose add-ons are right.".into(),
                            ));
                        }
                    }
                }
                if o.label.starts_with("Save add-ons") {
                    self.end_saving();
                }
                if !quiet {
                    self.refresh_info();
                    if self.page == Page::History {
                        self.load_history();
                    }
                }
            }
            Err(e) => {
                log_warn(&format!("{} failed: {e}", o.label));
                if o.label.starts_with("Save add-ons") {
                    self.end_saving();
                }
                self.setup.working = false;
                self.setup.looking = false;
                self.setup.previewing = false;
                if !matches!(o.label.as_str(), "info" | "history" | "groups") {
                    self.notice = Some((true, format!("{} didn't finish: {e}", o.label)));
                }
            }
        }
        let _ = cx;
    }

    // ---- actions ----

    pub fn do_act(&mut self, act: Act, _window: &mut Window, cx: &mut Context<Self>) {
        if self.sheet.is_some()
            && !matches!(
                act,
                Act::SheetHide
                    | Act::SheetCancel
                    | Act::SheetQuit
                    | Act::SheetKeepRunning
                    | Act::SheetQuitWhenSafe
                    | Act::SheetConfirm
            )
        {
            return;
        }
        log(&format!("act {}", act_label(&act)));
        if !matches!(act, Act::Nav(_)) {
            self.notice = None;
        }
        match act {
            Act::Nav(p) => self.nav(p),
            Act::SaveAsk(v) => {
                let label = self.variant_label(&v);
                self.ask(
                    format!(
                        "Save the {label} add-ons on this computer as the group's snapshot? Every computer in the group will follow it. Your settings are saved with it."
                    ),
                    "Save add-ons",
                    Act::Save(v),
                );
            }
            Act::Save(v) => {
                if self.busy() {
                    self.notice = Some((false, "Something is already running; wait for it to finish.".into()));
                } else {
                    self.saving = Some(v.clone());
                    self.overlay_saving();
                    self.refresh_tray();
                    self.cmd("Save add-ons", move |svc, _| {
                        let r = svc.save_addons(&v)?;
                        Ok(Payload::Note(format!(
                            "Saved {} add-on folders ({} files, {} on disk, {} in the snapshot).",
                            r.folders,
                            r.files,
                            model::fmt_size(r.bytes),
                            model::fmt_size(r.archive_size)
                        )))
                    });
                }
            }
            Act::CheckNow => {
                if let Some(be) = &self.be {
                    be.check_now();
                }
                self.notice = Some((false, "Checking now. Nothing changes unless something differs.".into()));
            }
            Act::UndoSyncAsk(v) => self.ask(
                format!(
                    "Undo the last sync of {}? This computer goes back to what it had before.",
                    self.variant_label(&v)
                ),
                "Undo last sync",
                Act::UndoSync(v),
            ),
            Act::UndoSync(v) => self.cmd("Undo last sync", move |svc, _| {
                svc.undo_last_sync(&v)?;
                Ok(Payload::Note("The last sync was undone on this computer.".into()))
            }),
            Act::UndoRestoreAsk(v) => self.ask(
                format!(
                    "Undo the restore of {}? Every computer follows the add-ons that were current before it.",
                    self.variant_label(&v)
                ),
                "Undo restore",
                Act::UndoRestore(v),
            ),
            Act::UndoRestore(v) => self.cmd("Undo restore", move |svc, _| {
                svc.undo_restore(&v)?;
                Ok(Payload::Note("The restore was undone.".into()))
            }),
            Act::RestoreAsk { variant, id, what } => self.ask(
                format!(
                    "Restore {} to {what}? Every computer in the group will follow. You can undo the restore afterwards.",
                    self.variant_label(&variant)
                ),
                "Restore",
                Act::Restore { variant, id },
            ),
            Act::Restore { variant, id } => self.cmd("Restore", move |svc, _| {
                svc.restore(&variant, &id)?;
                Ok(Payload::Note("Restored. Every computer will follow.".into()))
            }),
            Act::PickKeep { variant, keep } => {
                self.keep.insert(variant, keep);
            }
            Act::ResolveSettings(v) => {
                let keep = self.effective_keep(&v);
                self.cmd("Settings choice", move |svc, _| {
                    svc.resolve_settings_conflict(&v, keep)?;
                    Ok(Payload::Note("Your settings choice was applied.".into()))
                });
            }
            Act::ApplyGroupSettings(v) => {
                self.cmd("Apply the group's settings", move |svc, _| {
                    svc.apply_current(&v)?;
                    Ok(Payload::Note("The group's settings were applied here.".into()))
                });
            }
            Act::ShareSettingsAsk {
                variant,
                removed,
                now,
                group,
            } => self.ask(
                model::share_settings_question(removed, now, group),
                "Share these settings",
                Act::ShareSettings(variant),
            ),
            Act::ShareSettings(v) => self.cmd("Share settings", move |svc, _| {
                svc.share_settings_as_is(&v)?;
                Ok(Payload::Note("This computer's settings were shared with the group.".into()))
            }),
            Act::ResolveUnsaved { variant, choice } => {
                self.cmd("Add-ons choice", move |svc, _| {
                    svc.resolve_unsaved_addons(&variant, choice)?;
                    Ok(Payload::Note(match choice {
                        UnsavedChoice::UseShared => "Using the shared add-ons.".into(),
                        UnsavedChoice::SaveMine => "Saved this computer's add-ons.".into(),
                    }))
                });
            }
            Act::HistoryVariant(i) => {
                self.hist_variant = i;
                self.load_history();
            }
            Act::RemoveComputerAsk(name) => {
                let this = name == self.status.computer_name;
                let text = if this {
                    "Remove this computer from the group? It stops syncing until you set it up again.".to_string()
                } else {
                    format!("Remove {name} from the group? It keeps its own files but stops taking part until it is set up again.")
                };
                self.ask(text, "Remove computer", Act::RemoveComputer(name));
            }
            Act::RemoveComputer(name) => {
                let n = name.clone();
                self.cmd("Remove computer", move |svc, dir| {
                    Setup::open(dir)?.remove_computer(&n)?;
                    svc.reload()?;
                    Ok(Payload::Note(format!("{n} was removed from the group.")))
                });
            }
            Act::PickWow(v) => self.pick(PickKind::Wow(v), cx),
            Act::UseWow => {
                if let Some((v, p, c)) = self.wow_check.take().filter(|(_, _, c)| c.ok) {
                    let _ = c;
                    self.cmd("Change WoW folder", move |svc, dir| {
                        Setup::open(dir)?.change_wow_folder(&v, &p)?;
                        svc.reload()?;
                        Ok(Payload::Note("The WoW folder was changed.".into()))
                    });
                }
            }
            Act::PickDropbox => self.pick(PickKind::Dropbox, cx),
            Act::UseDropbox => {
                if let Some((p, _)) = self.dropbox_check.take().filter(|(_, c)| c.ok) {
                    self.cmd("Change Dropbox folder", move |svc, dir| {
                        Setup::open(dir)?.change_dropbox_folder(&p)?;
                        svc.reload()?;
                        Ok(Payload::Note("The Dropbox folder was changed.".into()))
                    });
                }
            }
            Act::SwitchGroupAsk(choice) => {
                let name = match &choice {
                    GroupChoice::New { name } => format!("a new group, {name}"),
                    GroupChoice::Join { group } => format!("the group {group}"),
                };
                self.ask(
                    format!("Move this computer to {name}? It will follow that group's snapshots, not this one's."),
                    "Switch group",
                    Act::SwitchGroup(choice),
                );
            }
            Act::SwitchGroup(choice) => self.cmd("Switch group", move |svc, dir| {
                Setup::open(dir)?.switch_group(choice)?;
                svc.reload()?;
                Ok(Payload::Note("This computer switched group.".into()))
            }),
            Act::Retention { addons, delta } => self.retention(addons, delta),
            Act::RemoveV04Ask => {
                let text = match self
                    .info
                    .as_ref()
                    .and_then(|i| wow_sync_snap::setup::v04_summary(&i.dropbox))
                {
                    Some(s) => {
                        let list: Vec<String> = s
                            .groups
                            .iter()
                            .map(|(n, b)| format!("{n} ({})", wow_sync_snap::util::human_bytes(*b)))
                            .collect();
                        format!(
                            "Delete the folder {} from Dropbox? It holds the v0.4 groups: {}. Computers still running v0.4.1 will stop syncing. This cannot be undone.",
                            s.folder.display(),
                            list.join(", ")
                        )
                    }
                    None => "Delete the old v0.4 folder from Dropbox? Computers still running v0.4.1 will stop syncing. This cannot be undone.".into(),
                };
                self.ask(text, "Remove old v0.4 data", Act::RemoveV04);
            }
            Act::RemoveV04 => self.cmd("Remove old v0.4 data", |svc, _| {
                svc.remove_v04_data()?;
                Ok(Payload::Note("The old v0.4 data was removed from Dropbox.".into()))
            }),
            Act::ToggleAutostart => {
                if self.args_dev {
                    self.notice = Some((false, "Start with Windows is not changed in developer mode.".into()));
                } else {
                    let want = !self.autostart;
                    let cmd = std::env::current_exe()
                        .map(|p| format!("\"{}\" --start-hidden", p.display()))
                        .unwrap_or_default();
                    if win::set_autostart(want, &cmd) {
                        self.autostart = want;
                    } else {
                        self.notice = Some((true, "Windows would not change the start-up setting.".into()));
                    }
                }
            }
            Act::ToggleClosingQuits => {
                self.closing_quits = !self.closing_quits;
                self.save_prefs();
            }
            Act::Theme(t) => self.theme = t,
            Act::ExplainCloseAgain => {
                self.first_close_done = false;
                self.save_prefs();
                self.notice = Some((false, "The close explanation will show next time.".into()));
            }
            Act::SetLogFilter(f) => {
                self.log_filter = if f == 1 {
                    crate::log_tail::LogFilter::WarningsAndErrors
                } else {
                    crate::log_tail::LogFilter::All
                };
                self.log_follow = true;
            }
            Act::LogJumpToLatest => self.log_follow = true,
            Act::CopyLog => {
                self.log_tail.poll();
                let text = self.log_tail.copy_text(self.log_filter);
                let n = text.lines().count();
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                self.notice = Some((false, format!("Copied {n} log line{}.", if n == 1 { "" } else { "s" })));
            }
            Act::OpenLogFile => {
                if !win::reveal_file(self.log_tail.path()) {
                    self.notice = Some((true, "The log file could not be opened.".into()));
                }
            }
            Act::CheckUpdates => {
                if let Some(u) = &self.updates {
                    u.check_now();
                } else {
                    self.notice = Some((false, "Update checks are off in developer mode.".into()));
                }
            }
            Act::OpenRelease => {
                if let Some(url) = self.updates.as_ref().and_then(|u| u.view().release_url) {
                    cx.open_url(&url);
                }
            }
            Act::OpenDataFolder => {
                if !win::open_folder(&self.state_dir) {
                    self.notice = Some((true, "The data folder could not be opened.".into()));
                }
            }
            Act::OpenSharedFolder => {
                let p = self.info.as_ref().map(|i| i.dropbox.clone());
                if !p.is_some_and(|p| win::open_folder(&p)) {
                    self.notice = Some((true, "The shared folder could not be opened.".into()));
                }
            }
            Act::DismissNotice => self.notice = None,
            Act::SheetHide => {
                self.first_close_done = true;
                self.save_prefs();
                self.close_sheet();
                self.hide();
            }
            Act::SheetCancel => self.close_sheet(),
            Act::SheetQuit => {
                self.first_close_done = true;
                self.closing_quits = true;
                self.save_prefs();
                self.close_sheet();
                self.start_quit(cx);
            }
            Act::SheetQuitWhenSafe => {
                self.begin_quit();
            }
            Act::SheetKeepRunning => {
                log("quit cancelled: keep running");
                self.quit_pending = false;
                if let Some(be) = &self.be {
                    be.resume();
                }
                self.close_sheet();
            }
            Act::SheetConfirm => {
                if let Some(Sheet::Confirm { act, .. }) = self.sheet.take() {
                    self.pending_focus = self.sheet_from.take();
                    self.do_act(*act, _window, cx);
                }
            }
            Act::Quit => self.start_quit(cx),
            Act::Setup(a) => self.setup_act(a, cx),
        }
        cx.notify();
    }

    fn variant_label(&self, v: &str) -> String {
        self.status
            .variant(v)
            .map(|x| x.label.clone())
            .unwrap_or_else(|| v.to_string())
    }

    pub fn effective_keep(&self, v: &str) -> Keep {
        self.keep.get(v).copied().unwrap_or_else(|| {
            self.status
                .variant(v)
                .and_then(|s| s.prompt.as_ref())
                .and_then(model::prompt_default)
                .unwrap_or(Keep::Theirs)
        })
    }

    fn ask(&mut self, text: String, label: &str, act: Act) {
        self.sheet_from = Some(self.opener.clone());
        self.sheet = Some(Sheet::Confirm {
            text,
            label: label.into(),
            act: Box::new(act),
        });
    }

    fn retention(&mut self, addons: bool, delta: i32) {
        let Some(i) = &self.info else { return };
        let cur = if addons {
            i.retention_addons
        } else {
            i.retention_settings
        } as i64;
        let want = model::parse_retention(&(cur + delta as i64).to_string());
        match want {
            Err(e) => self.notice = Some((true, e.to_string())),
            Ok(n) => {
                let (a, s) = if addons {
                    (n, i.retention_settings)
                } else {
                    (i.retention_addons, n)
                };
                self.cmd("Keep snapshots", move |svc, _| {
                    svc.set_retention(a, s)?;
                    Ok(Payload::Note(format!(
                        "Keeping {a} add-on and {s} settings snapshots."
                    )))
                });
            }
        }
    }

    fn save_prefs(&mut self) {
        self.prefs = Prefs {
            closing_quits: self.closing_quits,
            first_close_seen: self.first_close_done,
        };
        if let Ok(b) = serde_json::to_vec(&self.prefs) {
            if std::fs::write(prefs_path(&self.state_dir), b).is_err() {
                log_warn("could not save the window preferences");
            }
        }
    }

    fn close_sheet(&mut self) {
        self.sheet = None;
        self.pending_focus = self.sheet_from.take();
    }

    pub fn nav(&mut self, p: Page) {
        self.page = p;
        if let Some(i) = NAV.iter().position(|n| *n == p) {
            self.rov.insert("nav".into(), i);
        }
        self.page_entered(p);
        self.pending_focus = Some("@content".into());
    }

    fn start_quit(&mut self, cx: &mut Context<Self>) {
        log("quit requested");
        if self.busy() {
            let what = self
                .status
                .variants
                .iter()
                .find(|v| v.activity != Activity::Idle)
                .map(|v| model::headline(v, None).text)
                .unwrap_or_else(|| "Syncing…".into());
            if self.sheet.is_none() {
                self.sheet_from = Some(self.opener.clone());
            }
            self.sheet = Some(Sheet::Quit(format!(
                "{what} Quit now stops it safely first; the next start picks it up again."
            )));
            self.show();
        } else {
            self.quit_pending = true;
        }
        cx.notify();
    }

    fn begin_quit(&mut self) {
        self.quit_pending = true;
        if let Some(be) = &self.be {
            be.cancel();
        }
    }

    pub fn request_close(&mut self, cx: &mut Context<Self>) {
        log("close requested");
        if self.sheet.is_some() {
            return;
        }
        match close_step(self.setup_mode(), self.first_close_done, self.closing_quits) {
            CloseStep::FirstCloseSheet => {
                self.sheet_from = Some(self.opener.clone());
                self.sheet = Some(Sheet::FirstClose);
                cx.notify();
            }
            CloseStep::Quit => self.start_quit(cx),
            CloseStep::Hide => self.hide(),
        }
    }

    pub fn hide(&mut self) {
        self.visible = false;
        win::set_visible(self.hwnd, false);
        log("window hidden");
    }

    pub fn show(&mut self) {
        self.visible = true;
        win::set_visible(self.hwnd, true);
        log("window shown");
    }

    // ---- folder pickers ----

    fn pick(&mut self, kind: PickKind, cx: &mut Context<Self>) {
        let prompt = match kind {
            PickKind::Dropbox | PickKind::SetupDropbox => "Choose your Dropbox folder",
            _ => "Choose the World of Warcraft folder",
        };
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        cx.spawn(async move |this, cx| {
            let Some(p) = (match rx.await {
                Ok(Ok(Some(v))) => v.into_iter().next(),
                _ => None,
            }) else {
                return;
            };
            this.update(cx, |s, cx| {
                s.picked(kind, p);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn picked(&mut self, kind: PickKind, p: PathBuf) {
        match kind {
            PickKind::Wow(v) => {
                self.wow_check = None;
                self.cmd("Check WoW folder", move |_, dir| {
                    let check = Setup::open(dir)?.check_wow_folder(&v, &p);
                    Ok(Payload::WowCheck {
                        variant: v,
                        path: p,
                        check,
                    })
                });
            }
            PickKind::Dropbox => {
                self.dropbox_check = None;
                self.cmd("Check Dropbox folder", move |_, dir| {
                    let check = Setup::open(dir)?.check_dropbox_folder(&p);
                    Ok(Payload::DropboxCheck { path: p, check })
                });
            }
            PickKind::SetupDropbox => {
                self.setup.dropbox = Some(p);
                self.after_setup_pick();
            }
            PickKind::SetupGame => {
                self.setup.looking = true;
                self.cmd("Chosen game folder", move |_, _| {
                    match wow_sync_snap::discover::install_from_choice(&p) {
                        Some((d, _)) => Ok(Payload::Discovery {
                            installs: d
                                .variants
                                .iter()
                                .map(|v| (d.root.clone(), v.clone()))
                                .collect(),
                            dropbox: Vec::new(),
                        }),
                        None => Err(SnapError::NotFound(
                            "a World of Warcraft folder there".into(),
                        )),
                    }
                });
            }
        }
    }

    // ---- first-run setup ----

    pub fn start_setup(&mut self, _cx: &mut Context<Self>) {
        self.setup.started = true;
        self.setup.looking = true;
        let (lab, lab_error) = (self.lab, self.lab_error.clone());
        self.cmd("Look for the game", move |_, _| {
            lookup_for_setup(lab, lab_error.as_deref(), || {
                let found = Setup::discover_wow();
                log(&format!(
                    "searching local fixed drives: {}",
                    found.drives.iter().collect::<String>()
                ));
                for p in &found.probes {
                    log(&format!(
                        "probe [{}] {}: {}",
                        p.source,
                        p.path.display(),
                        p.result.word()
                    ));
                }
                let mut installs = Vec::new();
                for d in &found.installs {
                    for v in &d.variants {
                        installs.push((d.root.clone(), v.clone()));
                    }
                }
                Ok(Payload::Discovery {
                    installs,
                    dropbox: Setup::find_dropbox(),
                })
            })
        });
    }

    /// A game version or Dropbox folder was chosen: look at them read-only.
    fn after_setup_pick(&mut self) {
        if let Some(d) = self.setup.dropbox.clone() {
            self.cmd("Groups for setup", move |_, _| {
                Ok(Payload::Groups {
                    groups: Setup::list_groups(&d),
                    dropbox: d,
                })
            });
        }
        self.setup.preview = None;
        self.setup.consent.clear();
        if let Some((root, folder)) = self
            .setup
            .selected
            .and_then(|i| self.setup.installs.get(i).cloned())
        {
            self.setup.previewing = true;
            self.cmd("Preview", move |_, _| {
                Ok(Payload::Preview {
                    preview: Setup::preview_variant(&root, &folder),
                    root,
                })
            });
        }
    }

    fn setup_act(&mut self, a: SetupAct, cx: &mut Context<Self>) {
        match a {
            SetupAct::PickDropbox => self.pick(PickKind::SetupDropbox, cx),
            SetupAct::UseDropbox(i) => {
                self.setup.dropbox = self.setup.dropbox_found.get(i).cloned();
                self.after_setup_pick();
            }
            SetupAct::PickGame => self.pick(PickKind::SetupGame, cx),
            SetupAct::Select(i) => {
                self.setup.selected = Some(i);
                self.after_setup_pick();
            }
            SetupAct::Retry => self.start_setup(cx),
            SetupAct::Identity => self.setup.consent.identity = !self.setup.consent.identity,
            SetupAct::Scope => self.setup.consent.scope = !self.setup.consent.scope,
            SetupAct::NewGroup => self.setup.group = None,
            SetupAct::Join(i) => self.setup.group = Some(i),
            SetupAct::SetUp => self.enroll(),
        }
    }

    fn enroll(&mut self) {
        use wow_sync_snap::{EnrollRequest, GuidedConfirmation};
        let s = &self.setup;
        let (Some(dropbox), Some((root, folder)), Some((_, prev))) = (
            s.dropbox.clone(),
            s.selected.and_then(|i| s.installs.get(i).cloned()),
            s.preview.clone(),
        ) else {
            return;
        };
        let group = match s.group.and_then(|i| s.groups.get(i)) {
            Some(g) => GroupChoice::Join {
                group: g.group.clone(),
            },
            None => GroupChoice::New {
                name: s.group_name.clone(),
            },
        };
        let confirmation = (!prev.recognized).then(|| GuidedConfirmation {
            identity: s.consent.identity,
            scope: s.consent.scope,
            digest: prev.digest.clone(),
        });
        let req = EnrollRequest {
            dropbox,
            install_root: root,
            folder,
            group,
            computer_name: self.computer_name.clone(),
            confirmation,
        };
        self.setup.working = true;
        self.setup.consent.clear();
        self.cmd("Set up", move |_, dir| {
            Setup::open(dir)?.enroll(req).map(Payload::Enrolled)
        });
    }

    // ---- tray ----

    fn make_tray(&mut self) {
        let key = model::tray_key(&self.status);
        match self.build_tray(&key) {
            Some(t) => self.tray = Some(t),
            None => log("tray creation failed"),
        }
    }

    fn build_tray(&self, key: &str) -> Option<TrayState> {
        let l = model::tray_labels(&self.status);
        let menu = Menu::new();
        let head = MenuItem::new(l.head.clone(), false, None);
        let open = MenuItem::new("Open WoW Sync", true, None);
        let save = MenuItem::new("Save add-ons…", l.save_on, None);
        let check = MenuItem::new("Check now", l.check_on, None);
        let quit = MenuItem::new(model::QUIT_LABEL, true, None);
        let sep = PredefinedMenuItem::separator();
        let _ = menu.append_items(&[&head, &open, &save, &check, &sep, &quit]);
        let px = crate::art::tray_rgba(model::tray_shape(&self.status));
        let img = tray_icon::Icon::from_rgba(px, 32, 32).ok()?;
        let icon = TrayIconBuilder::new()
            .with_tooltip(model::tray_tooltip(&self.status))
            .with_icon(img)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .ok()?;
        Some(TrayState {
            icon,
            key: key.to_string(),
            items: TrayItems {
                head,
                open,
                save,
                check,
                quit,
            },
        })
    }

    /// Only when the headline's words or shape changed: a quiet check never reaches here with a
    /// new key, and progress numbers are not part of the key.
    fn refresh_tray(&mut self) {
        let key = model::tray_key(&self.status);
        if self.tray.as_ref().is_some_and(|t| t.key != key) {
            let l = model::tray_labels(&self.status);
            let tip = model::tray_tooltip(&self.status);
            let px = crate::art::tray_rgba(model::tray_shape(&self.status));
            if let Some(t) = self.tray.as_mut() {
                if let Ok(img) = tray_icon::Icon::from_rgba(px, 32, 32) {
                    let _ = t.icon.set_icon(Some(img));
                }
                let _ = t.icon.set_tooltip(Some(tip.clone()));
                t.items.head.set_text(&l.head);
                t.items.save.set_enabled(l.save_on);
                t.items.check.set_enabled(l.check_on);
                t.key = key;
            }
            log(&format!("tray updated: {tip}"));
        }
    }

    fn tray_event(&mut self, e: TrayEv, cx: &mut Context<Self>) {
        let Some(t) = &self.tray else {
            return;
        };
        match e {
            TrayEv::Click => {
                log("tray: left click");
                self.show();
            }
            TrayEv::Menu(id) => {
                let i = &t.items;
                let item = if id == *i.open.id() {
                    TrayItem::Open
                } else if id == *i.save.id() {
                    TrayItem::Save
                } else if id == *i.check.id() {
                    TrayItem::Check
                } else if id == *i.quit.id() {
                    TrayItem::Quit
                } else {
                    TrayItem::Unknown
                };
                log(&format!("tray: {item:?}"));
                match item {
                    TrayItem::Open => self.show(),
                    TrayItem::Save => {
                        self.show();
                        self.nav(Page::Overview);
                        if self.status.variants.len() == 1 && self.sheet.is_none() {
                            let v = self.status.variants[0].variant.clone();
                            self.ask_save(v);
                        } else {
                            self.notice = Some((
                                false,
                                "Choose Save add-ons on the game version you mean.".into(),
                            ));
                        }
                    }
                    TrayItem::Check => {
                        if let Some(be) = &self.be {
                            be.check_now();
                        }
                    }
                    TrayItem::Quit => self.start_quit(cx),
                    TrayItem::Unknown => log_warn("tray: an item this version does not know"),
                }
            }
        }
        cx.notify();
    }

    fn ask_save(&mut self, v: String) {
        let label = self.variant_label(&v);
        self.ask(
            format!("Save the {label} add-ons on this computer as the group's snapshot? Every computer in the group will follow it. Your settings are saved with it."),
            "Save add-ons",
            Act::Save(v),
        );
    }

    // ---- focus plumbing ----

    pub fn handle(&mut self, key: &str, cx: &mut Context<Self>) -> FocusHandle {
        self.handles
            .entry(key.to_string())
            .or_insert_with(|| cx.focus_handle())
            .clone()
    }

    fn trapped(&self) -> bool {
        self.sheet.is_some() && !self.in_sheet
    }

    pub fn focusable(&mut self, key: &str, tab: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let h = self.handle(key, cx).tab_stop(tab && !self.trapped());
        if self.capture_first && !self.trapped() {
            self.content_first = Some(key.to_string());
            self.capture_first = false;
        }
        let pal = self.pal();
        div()
            .id(SharedString::from(key.to_string()))
            .track_focus(&h)
            .tab_stop(tab && !self.trapped())
            .border_2()
            .border_color(transparent_black())
            .rounded(u(6.))
            .focus_visible(move |s| s.border_color(rgb(pal.focus)))
    }

    pub fn clickable(&mut self, key: &str, act: Act, cx: &mut Context<Self>) -> Stateful<Div> {
        let k = key.to_string();
        self.focusable(key, true, cx)
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| {
                this.last_key = k.clone();
                this.do_act(act.clone(), window, cx)
            }))
    }

    pub fn btn(
        &mut self,
        key: &str,
        label: &str,
        kind: Bk,
        act: Act,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let pal = self.pal();
        let base = self.clickable(key, act, cx);
        Self::style_btn(base, label, kind, true, pal)
            .role(Role::Button)
            .aria_label(SharedString::from(label.to_string()))
    }

    pub fn btn_off(
        &mut self,
        key: &str,
        label: &str,
        reason: &str,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let pal = self.pal();
        let base = self.focusable(key, true, cx);
        Self::style_btn(base, label, Bk::Secondary, false, pal)
            .role(Role::Button)
            .aria_label(SharedString::from(format!("{label}, {reason}")))
    }

    fn style_btn(
        base: Stateful<Div>,
        label: &str,
        kind: Bk,
        enabled: bool,
        pal: Palette,
    ) -> Stateful<Div> {
        let b = base
            .flex()
            .items_center()
            .justify_center()
            .px(u(14.))
            .h(u(36.))
            .flex_none()
            .child(SharedString::from(label.to_string()));
        if !enabled {
            return b.text_color(rgb(pal.disabled)).bg(rgb(pal.surface));
        }
        match kind {
            Bk::Primary => b.bg(rgb(pal.accent)).text_color(rgb(pal.on_accent)),
            Bk::Secondary => b
                .bg(rgb(pal.surface))
                .border_color(rgb(pal.control_border))
                .text_color(rgb(pal.text))
                .hover(move |s| s.bg(rgb(pal.hover))),
            Bk::Link => b
                .px(u(4.))
                .text_color(rgb(pal.accent))
                .hover(move |s| s.bg(rgb(pal.hover))),
        }
    }

    /// A checkbox or switch row.
    pub fn toggle(
        &mut self,
        key: &str,
        label: &str,
        on: bool,
        switch: bool,
        act: Act,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let pal = self.pal();
        let boxed = div()
            .size(u(20.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .border_2()
            .border_color(rgb(pal.control_border))
            .rounded(u(if switch { 10. } else { 4. }))
            .bg(rgb(if on { pal.accent } else { pal.surface }))
            .child(if on {
                icon(crate::art::Icon::Check, 14., pal.on_accent).into_any_element()
            } else {
                div().into_any_element()
            });
        let me = cx.entity();
        let a11y_act = act.clone();
        let a11y_key = key.to_string();
        self.clickable(key, act, cx)
            .on_a11y_action(gpui::accesskit::Action::Click, move |_, window, app| {
                let act = a11y_act.clone();
                let key = a11y_key.clone();
                me.update(app, |this, cx| {
                    this.last_key = key;
                    this.do_act(act, window, cx)
                });
            })
            .role(if switch { Role::Switch } else { Role::CheckBox })
            .aria_label(SharedString::from(label.to_string()))
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .flex()
            .items_center()
            .gap(u(10.))
            .px(u(6.))
            .py(u(6.))
            .text_color(rgb(pal.text))
            .child(boxed)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(SharedString::from(label.to_string())),
            )
    }

    /// A roving-focus list row: one tab stop per group, arrows move, Enter/Space/click activate.
    #[allow(clippy::too_many_arguments)]
    pub fn rov_row(
        &mut self,
        group: &str,
        i: usize,
        n: usize,
        key: &str,
        a11y: String,
        act: Act,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let hkey = format!("{group}:{key}");
        self.rov_keys
            .entry(group.to_string())
            .or_default()
            .push(hkey.clone());
        let cur = self
            .rov
            .get(group)
            .copied()
            .unwrap_or(0)
            .min(n.saturating_sub(1));
        let (g1, g2, hk) = (group.to_string(), group.to_string(), hkey.clone());
        self.focusable(&hkey, i == cur, cx)
            .role(Role::ListItem)
            .aria_label(SharedString::from(a11y))
            .aria_position_in_set(i + 1)
            .aria_size_of_set(n)
            .cursor_pointer()
            .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
                this.rov_key(&g1, i, ev, window, cx)
            }))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.rov.insert(g2.clone(), i);
                this.last_key = hk.clone();
                this.do_act(act.clone(), window, cx)
            }))
    }

    pub fn rov_key(
        &mut self,
        group: &str,
        i: usize,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let horizontal = matches!(group, "theme" | "logfilter" | "histvar" | "keep");
        let keys = self.rov_keys.get(group).cloned().unwrap_or_default();
        let n = keys.len();
        if n == 0 {
            return;
        }
        let new = match (ev.keystroke.key.as_str(), horizontal) {
            ("down", false) | ("right", true) => (i + 1).min(n - 1),
            ("up", false) | ("left", true) => i.saturating_sub(1),
            ("home", _) => 0,
            ("end", _) => n - 1,
            _ => return,
        };
        self.rov.insert(group.to_string(), new);
        if let Some(h) = self.handles.get(&keys[new]).cloned() {
            window.focus(&h, cx);
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub fn scroll(&mut self, group: &str) -> ScrollHandle {
        self.scrolls.entry(group.to_string()).or_default().clone()
    }

    pub fn muted(&self, text: impl Into<String>) -> Div {
        div()
            .text_size(u(13.))
            .text_color(rgb(self.pal().muted))
            .child(SharedString::from(text.into()))
    }

    fn region_keys(&self) -> Vec<String> {
        let mut v = vec![format!(
            "nav:{}",
            NAV[*self.rov.get("nav").unwrap_or(&0)].title()
        )];
        if let Some(c) = &self.content_first {
            v.push(c.clone());
        }
        v
    }

    fn move_region(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        if self.sheet.is_some() {
            return;
        }
        let keys = self.region_keys();
        let n = keys.len() as isize;
        self.region = ((self.region as isize + delta).rem_euclid(n)) as usize;
        if let Some(h) = self.handles.get(&keys[self.region]).cloned() {
            window.focus(&h, cx);
        }
    }

    fn go(&mut self, i: usize, cx: &mut Context<Self>) {
        if self.sheet.is_some() || self.setup_mode() {
            return;
        }
        self.nav(NAV[i]);
        cx.notify();
    }

    fn in_sheet_key(&self, h: &FocusHandle) -> bool {
        ["sheet-default", "sheet-other"]
            .iter()
            .any(|k| self.handles.get(*k).map(|x| x == h).unwrap_or(false))
    }

    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.sheet.clone() {
            Some(Sheet::Quit(_)) => self.do_act(Act::SheetKeepRunning, window, cx),
            Some(_) => self.do_act(Act::SheetCancel, window, cx),
            None => {}
        }
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vs = window.viewport_size();
        self.window_w = f32::from(vs.width) / zoom();
        self.rov_keys.clear();
        self.content_first = None;
        let pal = self.pal();
        let setup_mode = self.setup_mode();
        let panel = (setup_mode && self.setup.preview.is_some()).then(|| {
            let d = self
                .setup
                .preview
                .as_ref()
                .map(|(_, p)| p.digest.clone())
                .unwrap_or_default();
            format!("setup|{:?}|{d}", self.setup.selected)
        });
        self.setup.consent.observe(panel);
        let title = if setup_mode {
            model::window_title("Set up this computer")
        } else {
            model::window_title(self.page.title())
        };
        if title != self.last_title {
            window.set_window_title(&title);
            self.last_title = title;
        }

        self.capture_first = true;
        let content = if setup_mode {
            self.setup_view(cx)
        } else {
            self.content_view(cx)
        };
        let content_first = self.content_first.clone();
        self.capture_first = false;

        let body: AnyElement = if setup_mode {
            let sheet = self.sheet_view(cx);
            let quit = self.btn(
                "quit-window",
                model::QUIT_LABEL,
                Bk::Secondary,
                Act::Quit,
                cx,
            );
            div()
                .size_full()
                .flex()
                .flex_col()
                .child(content)
                .children(sheet.map(|s| div().px(u(20.)).pb(u(8.)).child(s)))
                .child(div().flex().justify_end().p(u(8.)).child(quit))
                .into_any_element()
        } else {
            let header = self.header_view(cx);
            let sidebar = self.sidebar_view(cx);
            div()
                .size_full()
                .flex()
                .flex_col()
                .child(header)
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_row()
                        .child(sidebar)
                        .child(content),
                )
                .into_any_element()
        };

        if self.sheet.is_none() {
            if let Some((k, _)) = self
                .handles
                .iter()
                .find(|(k, h)| h.is_focused(window) && !k.starts_with("sheet-"))
            {
                self.opener = k.clone();
            }
        }
        if let Some(k) = self.pending_focus.take() {
            let key = if k == "@content" {
                content_first.clone().unwrap_or_default()
            } else {
                k
            };
            let h = self
                .handles
                .get(&key)
                .or_else(|| content_first.as_ref().and_then(|c| self.handles.get(c)))
                .cloned();
            if let Some(h) = h {
                window.focus(&h, cx);
            }
        }
        if self.sheet.is_some() && !self.handles.is_empty() {
            if let Some(h) = self.handles.get("sheet-default").cloned() {
                if !h.is_focused(window)
                    && !self
                        .handles
                        .values()
                        .any(|x| x.is_focused(window) && self.in_sheet_key(x))
                {
                    window.focus(&h, cx);
                }
            }
        }

        div()
            .id("root")
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(pal.bg))
            .text_color(rgb(pal.text))
            .text_size(u(14.))
            .on_action(cx.listener(|_, _: &FocusNextStop, w, cx| w.focus_next(cx)))
            .on_action(cx.listener(|_, _: &FocusPrevStop, w, cx| w.focus_prev(cx)))
            .on_action(cx.listener(|t, _: &RegionNext, w, cx| t.move_region(1, w, cx)))
            .on_action(cx.listener(|t, _: &RegionPrev, w, cx| t.move_region(-1, w, cx)))
            .on_action(cx.listener(|t, _: &Go1, _, cx| t.go(0, cx)))
            .on_action(cx.listener(|t, _: &Go2, _, cx| t.go(1, cx)))
            .on_action(cx.listener(|t, _: &Go3, _, cx| t.go(2, cx)))
            .on_action(cx.listener(|t, _: &Go4, _, cx| t.go(3, cx)))
            .on_action(cx.listener(|t, _: &Go5, _, cx| t.go(4, cx)))
            .on_action(cx.listener(|t, _: &Go6, _, cx| t.go(5, cx)))
            .on_action(cx.listener(|t, _: &CheckKey, w, cx| {
                if t.sheet.is_none() && t.status.enrolled {
                    t.do_act(Act::CheckNow, w, cx)
                }
            }))
            .on_action(cx.listener(|t, _: &CloseKey, _, cx| t.request_close(cx)))
            .on_action(cx.listener(|t, _: &QuitKey, w, cx| t.do_act(Act::Quit, w, cx)))
            .on_action(cx.listener(|t, _: &EscKey, w, cx| t.escape(w, cx)))
            .child(div().flex_1().min_h_0().child(body))
    }
}

#[derive(Clone, Debug)]
pub enum PickKind {
    Wow(String),
    Dropbox,
    SetupDropbox,
    SetupGame,
}

impl Shell {
    fn header_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let pal = self.pal();
        let h = model::overall(&self.status, self.progress.as_ref());
        let context = format!(
            "{} · group {}",
            self.status.computer_name, self.status.group
        );
        let checking = self.busy();
        let check = if checking {
            self.btn_off("hdr-check", "Check now", "unavailable while working", cx)
        } else {
            self.btn("hdr-check", "Check now", Bk::Secondary, Act::CheckNow, cx)
        };
        let bar = self.progress_bar(&self.progress.clone(), &self.status.clone());
        div()
            .id("header")
            .role(Role::Banner)
            .aria_label("Status")
            .min_h(u(76.))
            .py(u(10.))
            .flex_none()
            .flex()
            .items_center()
            .gap(u(14.))
            .px(u(20.))
            .bg(rgb(pal.surface))
            .border_b_1()
            .border_color(rgb(pal.divider))
            .child(
                div()
                    .size(u(40.))
                    .flex_none()
                    .rounded(u(20.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgb(pal.fill(h.tone)))
                    .child(icon(crate::art::tone_icon(h.tone), 24., pal.fg(h.tone))),
            )
            .child(
                div()
                    .id("headline")
                    .role(Role::Status)
                    .aria_label(SharedString::from(h.text.clone()))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(u(2.))
                    .child(
                        div()
                            .text_size(u(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(pal.fg(h.tone)))
                            .child(SharedString::from(h.text.clone())),
                    )
                    .child(self.muted(context))
                    .when_some(h.detail.clone(), |d, t| d.child(self.muted(t)))
                    .children(bar),
            )
            .child(check)
            .into_any_element()
    }

    /// A progress bar for the variant that is doing real work, if it has reported a count.
    pub fn progress_bar(
        &self,
        p: &Option<ProgressEvent>,
        s: &StatusSnapshot,
    ) -> Option<AnyElement> {
        let pal = self.pal();
        let p = p.as_ref()?;
        let v = s.variant(&p.variant)?;
        model::progress_line(v, Some(p))?;
        let frac = if p.total > 0 {
            (p.done as f32 / p.total as f32).clamp(0.0, 1.0)
        } else {
            0.3
        };
        let name = model::progress_line(v, Some(p)).unwrap_or_default();
        Some(
            div()
                .id(SharedString::from(format!("progress-{}", p.variant)))
                .role(Role::ProgressIndicator)
                .aria_label(SharedString::from(name))
                .mt(u(4.))
                .h(u(6.))
                .w(u(280.))
                .rounded(u(3.))
                .bg(rgb(pal.divider))
                .child(
                    div()
                        .h_full()
                        .w(u(280.0 * frac))
                        .rounded(u(3.))
                        .bg(rgb(pal.accent)),
                )
                .into_any_element(),
        )
    }

    fn sidebar_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let pal = self.pal();
        let mut col = div()
            .id("sidebar")
            .role(Role::Navigation)
            .aria_label("Sections")
            .w(u(200.))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .gap(u(2.))
            .p(u(8.))
            .bg(rgb(pal.sidebar))
            .border_r_1()
            .border_color(rgb(pal.divider));
        for (i, p) in NAV.iter().copied().enumerate() {
            let current = self.page == p;
            let key = format!("nav:{}", p.title());
            let cur_idx = self.rov.get("nav").copied().unwrap_or(0);
            self.rov_keys
                .entry("nav".into())
                .or_default()
                .push(key.clone());
            let g = "nav".to_string();
            let k2 = key.clone();
            let row = self
                .focusable(&key, i == cur_idx, cx)
                .role(Role::Button)
                .aria_label(SharedString::from(if current {
                    format!("{}, current page", p.title())
                } else {
                    p.title().to_string()
                }))
                .when(current, |d| d.aria_selected(true))
                .cursor_pointer()
                .h(u(38.))
                .flex()
                .items_center()
                .px(u(12.))
                .text_color(rgb(pal.text))
                .when(current, |d| {
                    d.bg(rgb(pal.selected)).font_weight(FontWeight::SEMIBOLD)
                })
                .hover(move |s| s.bg(rgb(pal.hover)))
                .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
                    this.rov_key(&g, i, ev, window, cx)
                }))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.last_key = k2.clone();
                    this.do_act(Act::Nav(p), window, cx)
                }))
                .child(SharedString::from(p.title()));
            col = col.child(row);
        }
        let quit = self.btn(
            "quit-window",
            model::QUIT_LABEL,
            Bk::Secondary,
            Act::Quit,
            cx,
        );
        col.child(div().flex_1()).child(quit).into_any_element()
    }

    fn content_view(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let pal = self.pal();
        let sheet = self.sheet_view(cx);
        let page = self.page_view(cx);
        let mut col = div()
            .id("content-scroll")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .p(u(20.))
            .flex()
            .flex_col()
            .gap(u(14.));
        if let Some((bad, n)) = self.notice.clone() {
            let dismiss = self.btn(
                "notice-dismiss",
                "Dismiss",
                Bk::Secondary,
                Act::DismissNotice,
                cx,
            );
            col = col.child(
                div()
                    .id("action-notice")
                    .role(if bad { Role::Alert } else { Role::Status })
                    .aria_label(SharedString::from(n.clone()))
                    .p(u(12.))
                    .rounded(u(8.))
                    .bg(rgb(pal.surface))
                    .border_1()
                    .border_color(rgb(if bad {
                        pal.fg(crate::theme::Tone::Error)
                    } else {
                        pal.divider
                    }))
                    .flex()
                    .items_center()
                    .gap(u(12.))
                    .child(div().flex_1().min_w_0().child(SharedString::from(n)))
                    .child(dismiss),
            );
        }
        col = col.child(page);
        // The sheet sits above the scrolled page so it is visible however far the page is scrolled.
        let mut outer = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(rgb(pal.bg))
            .flex()
            .flex_col();
        if let Some(s) = sheet {
            outer = outer.child(div().px(u(20.)).pt(u(20.)).child(s));
        }
        outer.child(col).into_any_element()
    }

    fn sheet_view(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let pal = self.pal();
        let sheet = self.sheet.clone()?;
        let (msg, first, other) = match &sheet {
            Sheet::FirstClose => (
                "WoW Sync keeps running in the tray and keeps your add-ons in sync. To stop it, choose Quit WoW Sync from the tray menu.".to_string(),
                ("Hide window".to_string(), Act::SheetHide),
                Some((model::QUIT_LABEL.to_string(), Act::SheetQuit)),
            ),
            Sheet::Quit(_) if self.quit_pending => (
                "Stopping safely, then WoW Sync closes.".to_string(),
                ("Keep running".to_string(), Act::SheetKeepRunning),
                None,
            ),
            Sheet::Quit(t) => (
                t.clone(),
                ("Quit when safe".to_string(), Act::SheetQuitWhenSafe),
                Some(("Keep running".to_string(), Act::SheetKeepRunning)),
            ),
            Sheet::Confirm { text, label, .. } => (
                text.clone(),
                (label.clone(), Act::SheetConfirm),
                Some(("Cancel".to_string(), Act::SheetCancel)),
            ),
        };
        self.in_sheet = true;
        let a = self.btn("sheet-default", &first.0, Bk::Primary, first.1, cx);
        let b = other.map(|o| self.btn("sheet-other", &o.0, Bk::Secondary, o.1, cx));
        self.in_sheet = false;
        Some(
            div()
                .id("sheet")
                .role(Role::Dialog)
                .aria_label(SharedString::from(msg.clone()))
                .p(u(16.))
                .rounded(u(8.))
                .bg(rgb(pal.surface))
                .border_2()
                .border_color(rgb(pal.accent))
                .flex()
                .items_center()
                .gap(u(16.))
                .child(div().flex_1().min_w_0().child(SharedString::from(msg)))
                .child(a)
                .children(b)
                .into_any_element(),
        )
    }
}

#[derive(Debug, PartialEq, Eq)]
enum CloseStep {
    FirstCloseSheet,
    Quit,
    Hide,
}

fn close_step(setup_mode: bool, first_close_done: bool, closing_quits: bool) -> CloseStep {
    match (setup_mode, first_close_done, closing_quits) {
        (true, _, _) => CloseStep::Hide,
        (false, false, _) => CloseStep::FirstCloseSheet,
        (false, true, true) => CloseStep::Quit,
        (false, true, false) => CloseStep::Hide,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_the_set_up_screen_hides_and_the_main_window_follows_its_preference() {
        for done in [false, true] {
            for quits in [false, true] {
                assert_eq!(close_step(true, done, quits), CloseStep::Hide);
            }
        }
        assert_eq!(close_step(false, false, false), CloseStep::FirstCloseSheet);
        assert_eq!(close_step(false, true, true), CloseStep::Quit);
        assert_eq!(close_step(false, true, false), CloseStep::Hide);
    }

    #[test]
    fn the_action_log_names_only_the_kind_and_never_a_name_or_path() {
        let secret = "Account#Secret";
        let acts = [
            Act::SaveAsk(secret.into()),
            Act::RemoveComputer(secret.into()),
            Act::PickWow("C:\\Users\\Someone".into()),
            Act::Setup(SetupAct::Join(3)),
        ];
        for a in &acts {
            let l = act_label(a);
            assert!(!l.contains(secret) && !l.contains("Someone"), "{l}");
            assert!(!l.contains('(') && !l.contains('3'), "{l}");
        }
        assert_eq!(act_label(&acts[0]), "SaveAsk");
    }

    #[test]
    fn r13fix5_h1_a_lab_launch_never_calls_real_discovery_and_shows_why_it_stopped() {
        let r = lookup_for_setup(true, Some("This folder has no .flavor.info"), || {
            panic!("real discovery must not run in a lab launch")
        });
        let e = match r {
            Err(e) => e,
            Ok(_) => panic!("a lab launch ends in the error"),
        }
        .to_string();
        assert!(e.contains(".flavor.info"), "{e}");
        assert!(
            e.contains("does not search for the real game or Dropbox"),
            "{e}"
        );
        let ran = std::cell::Cell::new(false);
        let _ = lookup_for_setup(false, None, || {
            ran.set(true);
            Ok(Payload::Note(String::new()))
        });
        assert!(ran.get(), "an ordinary launch still looks for the game");
    }

    #[test]
    fn the_quit_sheet_is_outside_the_scrolled_content() {
        let src = include_str!("app.rs");
        let start = src.find("fn content_view").unwrap();
        let body = &src[start..src[start..].find("fn sheet_view").unwrap() + start];
        let scroll = body.find("overflow_y_scroll").unwrap();
        let sheet_child = body.find("child(s)").unwrap();
        let page_child = body.find("col = col.child(page)").unwrap();
        assert!(sheet_child > page_child && sheet_child > scroll);
    }
}
