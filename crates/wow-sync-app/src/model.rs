//! Pure view-model: the headline, tray text and wording derived from the engine's status. No
//! GPUI types, so every rule here is unit tested (R-12, R-13).

use crate::art::{shape_of, TrayShape};
use crate::theme::Tone;
use wow_sync_snap::{
    Activity, ComputerRow, HistoryEntry, Keep, Kind, Phase, ProgressEvent, Prompt, SnapshotInfo,
    StatusSnapshot, VariantStatus,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Overview,
    History,
    Computers,
    Log,
    Settings,
    About,
}

pub const NAV: [Page; 6] = [
    Page::Overview,
    Page::History,
    Page::Computers,
    Page::Log,
    Page::Settings,
    Page::About,
];

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Page::Overview => "Overview",
            Page::History => "History",
            Page::Computers => "Computers",
            Page::Log => "Log",
            Page::Settings => "Settings",
            Page::About => "About",
        }
    }

    pub fn parse(s: &str) -> Option<Page> {
        let s = s.to_ascii_lowercase();
        NAV.iter()
            .copied()
            .find(|p| p.title().to_ascii_lowercase() == s)
    }
}

pub fn window_title(page: &str) -> String {
    format!("{page} - WoW Sync")
}

/// A headline: the words, their tone and an optional second line. The words never carry
/// progress numbers, so the tray and the header do not change while a long job counts up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head {
    pub text: String,
    pub tone: Tone,
    pub detail: Option<String>,
    rank: u8,
}

fn activity_words(a: Activity) -> &'static str {
    match a {
        Activity::Idle => "",
        Activity::Publishing => "saving to Dropbox",
        Activity::Verifying => "checking the files",
        Activity::Downloading => "getting the shared copy",
        Activity::Extracting => "unpacking the shared copy",
        Activity::Swapping => "applying to this computer",
    }
}

fn phase_matches(p: Phase, a: Activity) -> bool {
    matches!(
        (p, a),
        (Phase::Publishing, Activity::Publishing)
            | (Phase::Verifying, Activity::Verifying)
            | (Phase::Downloading, Activity::Downloading)
            | (Phase::Extracting, Activity::Extracting)
            | (Phase::Swapping, Activity::Swapping)
    )
}

/// The one name for ending the program, in the tray menu, both window layouts and the sheet.
pub const QUIT_LABEL: &str = "Quit WoW Sync";

pub fn kind_word(k: Kind) -> &'static str {
    match k {
        Kind::Addons => "add-ons",
        Kind::Settings => "settings",
    }
}

/// "add-ons: 12 of 340 done" while real work counts; `None` when nothing is counting.
pub fn progress_line(v: &VariantStatus, p: Option<&ProgressEvent>) -> Option<String> {
    let p = p.filter(|p| p.variant == v.variant && phase_matches(p.phase, v.activity))?;
    let what = kind_word(p.kind);
    Some(match (p.files_total > 0, p.total > 0) {
        (true, true) => format!(
            "{what}: {} of {} files · {} of {}",
            p.files_done,
            p.files_total,
            fmt_size(p.done),
            fmt_size(p.total)
        ),
        (true, false) => format!("{what}: {} of {} files", p.files_done, p.files_total),
        (false, true) => format!("{what}: {} of {}", fmt_size(p.done), fmt_size(p.total)),
        _ => format!("{what}: working"),
    })
}

/// The confirmation before a deliberate large settings deletion is shared with the group.
pub fn share_settings_question(removed: u64, now: u64, group: u64) -> String {
    format!(
        "Share this computer's settings as they are? {removed} files will be removed from the settings of every computer in the group (this computer has {now}; the group has {group}). The previous settings stay in History, where you can restore them."
    )
}

/// One variant's headline. Only `Activity != Idle` reads "Syncing…": a quiet check changes
/// nothing here.
pub fn headline(v: &VariantStatus, progress: Option<&ProgressEvent>) -> Head {
    let mk = |text: &str, tone, rank, detail: Option<String>| Head {
        text: text.to_string(),
        tone,
        detail,
        rank,
    };
    if v.needs_app_update {
        return mk(
            "Problem: update WoW Sync, the shared data was written by a newer version",
            Tone::Error,
            9,
            None,
        );
    }
    if v.activity != Activity::Idle {
        return mk(
            &format!("Syncing… {}", activity_words(v.activity)),
            Tone::Working,
            7,
            progress_line(v, progress),
        );
    }
    if let Some(e) = &v.last_error {
        return mk(&format!("Problem: {e}"), Tone::Error, 8, None);
    }
    if let Some(p) = &v.problem {
        return mk(&format!("Problem: {p}"), Tone::Error, 8, None);
    }
    if v.prompt.is_some() {
        return mk("Needs your choice", Tone::Help, 6, None);
    }
    if v.waiting_for_wow {
        return mk("Waiting for WoW to close", Tone::Waiting, 4, None);
    }
    if v.waiting_for_dropbox {
        return mk("Waiting for Dropbox", Tone::Waiting, 3, None);
    }
    if v.no_snapshot_yet {
        return mk(
            "No snapshot yet — press Save add-ons on the computer whose add-ons are right",
            Tone::Help,
            5,
            None,
        );
    }
    if v.addons_changed_here {
        return mk("Add-ons changed here — not saved", Tone::Help, 2, None);
    }
    let detail = v
        .settings_changed_here
        .then(|| "Settings changed here — shared when WoW closes.".to_string());
    mk("Up to date", Tone::Ok, 0, detail)
}

/// The headline for the whole computer: the variant that most needs attention.
pub fn overall(s: &StatusSnapshot, progress: Option<&ProgressEvent>) -> Head {
    if !s.enrolled {
        return Head {
            text: "Set up this computer".into(),
            tone: Tone::Unknown,
            detail: None,
            rank: 0,
        };
    }
    if s.removed_from_group {
        return Head {
            text: "This computer was removed from its group".into(),
            tone: Tone::Error,
            detail: Some("Set it up again from Settings to take part.".into()),
            rank: 10,
        };
    }
    s.variants
        .iter()
        .map(|v| headline(v, progress))
        .max_by_key(|h| h.rank)
        .unwrap_or(Head {
            text: "Up to date".into(),
            tone: Tone::Ok,
            detail: None,
            rank: 0,
        })
}

pub fn tray_shape(s: &StatusSnapshot) -> TrayShape {
    if !s.enrolled {
        return TrayShape::SetupDot;
    }
    shape_of(overall(s, None).tone)
}

pub fn tray_tooltip(s: &StatusSnapshot) -> String {
    let t = format!("WoW Sync — {}", overall(s, None).text);
    if t.chars().count() > 120 {
        let cut: String = t.chars().take(117).collect();
        format!("{cut}…")
    } else {
        t
    }
}

pub struct TrayLabels {
    pub head: String,
    pub save_on: bool,
    pub check_on: bool,
}

pub fn tray_labels(s: &StatusSnapshot) -> TrayLabels {
    let h = overall(s, None);
    let live = s.enrolled && !s.removed_from_group;
    TrayLabels {
        head: h.text,
        save_on: live,
        check_on: live,
    }
}

/// What the tray shows. It holds no progress numbers and ignores everything a quiet check could
/// touch, so it only changes when the headline's words or shape change.
pub fn tray_key(s: &StatusSnapshot) -> String {
    format!("{:?}|{}", tray_shape(s), tray_tooltip(s))
}

/// The window redraws from status only when the engine's generation moved.
pub fn status_moved(seen: Option<u64>, now: u64) -> bool {
    seen != Some(now)
}

/// The settings choice a prompt starts on: the newer copy (ties take the group's).
pub fn default_keep(theirs: &SnapshotInfo, mine: &SnapshotInfo) -> Keep {
    if mine.created_unix_ms > theirs.created_unix_ms {
        Keep::Mine
    } else {
        Keep::Theirs
    }
}

pub fn prompt_default(p: &Prompt) -> Option<Keep> {
    match p {
        Prompt::SettingsConflict { theirs, mine } => Some(default_keep(theirs, mine)),
        Prompt::UnsavedAddons { .. } => None,
    }
}

/// Retention is at least 1 (R-09).
pub fn parse_retention(s: &str) -> Result<usize, &'static str> {
    match s.trim().parse::<usize>() {
        Ok(n) if n >= 1 => Ok(n),
        Ok(_) => Err("Keep at least 1 snapshot."),
        Err(_) => Err("Enter a whole number, 1 or more."),
    }
}

pub fn fmt_size(bytes: u64) -> String {
    const K: f64 = 1024.0;
    let b = bytes as f64;
    if b < K {
        format!("{bytes} B")
    } else if b < K * K {
        format!("{:.0} KiB", b / K)
    } else if b < K * K * K {
        format!("{:.1} MiB", b / (K * K))
    } else {
        format!("{:.2} GiB", b / (K * K * K))
    }
}

pub fn fmt_age(now_ms: i64, then_ms: i64) -> String {
    if then_ms <= 0 {
        return "never".into();
    }
    let s = (now_ms - then_ms).max(0) / 1000;
    match s {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", s / 60),
        3600..=86_399 => format!("{} h ago", s / 3600),
        _ => format!("{} d ago", s / 86_400),
    }
}

pub fn snapshot_line(now_ms: i64, i: &SnapshotInfo) -> String {
    format!(
        "saved by {} · {} · {} · {} {}",
        i.computer_name,
        fmt_age(now_ms, i.created_unix_ms),
        fmt_size(i.size),
        i.files,
        if i.files == 1 { "file" } else { "files" }
    )
}

/// A computer's row: never "current" when stale.
pub fn computer_line(now_ms: i64, c: &ComputerRow) -> String {
    if c.is_this {
        // For this computer `last_seen_unix_ms` is its own last save or apply.
        return if c.last_seen_unix_ms > 0 {
            format!(
                "This computer · {} · last save or apply {}",
                c.state,
                fmt_age(now_ms, c.last_seen_unix_ms)
            )
        } else {
            format!("This computer · {}", c.state)
        };
    }
    if c.stale {
        format!("Last seen {}", fmt_age(now_ms, c.last_seen_unix_ms))
    } else if c.last_seen_unix_ms <= 0 {
        "Not heard from yet".to_string()
    } else {
        format!(
            "{} · reported {}",
            c.state,
            fmt_age(now_ms, c.last_seen_unix_ms)
        )
    }
}

/// Restore is offered only for a settings snapshot that is restorable and not already current.
pub fn offers_restore(h: &HistoryEntry, restorable_kind: bool) -> bool {
    restorable_kind && h.restorable && !h.is_current && h.info.kind == Kind::Settings
}

pub fn history_flags(h: &HistoryEntry) -> Vec<&'static str> {
    let mut v = Vec::new();
    if h.is_current {
        v.push("current");
    }
    if h.is_base {
        v.push("on this computer");
    }
    if h.protected_by_link {
        v.push("kept because settings link to it");
    }
    if h.conflict {
        v.push("waiting for a choice");
    }
    if h.restore_of.is_some() {
        v.push("a restore");
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use wow_sync_snap::Role;

    fn v() -> VariantStatus {
        VariantStatus {
            variant: "_forever_".into(),
            label: "Forever".into(),
            ..Default::default()
        }
    }

    fn snap(ms: i64) -> SnapshotInfo {
        SnapshotInfo {
            id: format!("s{ms}"),
            kind: Kind::Settings,
            computer_name: "PC".into(),
            created_unix_ms: ms,
            size: 10,
            files: 1,
            role: Role::Normal,
        }
    }

    fn status(vs: Vec<VariantStatus>) -> StatusSnapshot {
        StatusSnapshot {
            generation: 1,
            enrolled: true,
            computer_name: "PC".into(),
            group: "g".into(),
            variants: vs,
            removed_from_group: false,
        }
    }

    #[test]
    fn r13fix3_n1_the_share_confirmation_names_the_counts_and_history() {
        let t = share_settings_question(10, 3, 13);
        assert!(t.contains("10 files will be removed"), "{t}");
        assert!(t.contains("every computer in the group"), "{t}");
        assert!(t.contains("this computer has 3; the group has 13"), "{t}");
        assert!(t.contains("stay in History"), "{t}");
        let l = crate::app::act_label(&crate::app::Act::ShareSettingsAsk {
            variant: "Secret#1".into(),
            removed: 10,
            now: 3,
            group: 13,
        });
        assert_eq!(l, "ShareSettingsAsk");
    }

    #[test]
    fn each_headline_state_reads_from_the_status_alone() {
        let idle = headline(&v(), None);
        assert_eq!((idle.text.as_str(), idle.tone), ("Up to date", Tone::Ok));

        let mut s = v();
        s.activity = Activity::Publishing;
        let h = headline(&s, None);
        assert!(h.text.starts_with("Syncing…"), "{}", h.text);
        assert_eq!(h.tone, Tone::Working);

        let mut s = v();
        s.waiting_for_wow = true;
        assert_eq!(headline(&s, None).text, "Waiting for WoW to close");

        let mut s = v();
        s.waiting_for_dropbox = true;
        assert_eq!(headline(&s, None).text, "Waiting for Dropbox");

        let mut s = v();
        s.addons_changed_here = true;
        assert_eq!(headline(&s, None).text, "Add-ons changed here — not saved");

        let mut s = v();
        s.prompt = Some(Prompt::UnsavedAddons { shared: snap(1) });
        assert_eq!(headline(&s, None).text, "Needs your choice");

        let mut s = v();
        s.last_error = Some("the folder is locked".into());
        let h = headline(&s, None);
        assert_eq!(h.text, "Problem: the folder is locked");
        assert_eq!(h.tone, Tone::Error);

        let mut s = v();
        s.problem = Some("the settings folder is missing".into());
        let h = headline(&s, None);
        assert_eq!(h.text, "Problem: the settings folder is missing");
        assert_eq!(h.tone, Tone::Error);

        let mut s = v();
        s.needs_app_update = true;
        assert!(headline(&s, None)
            .text
            .starts_with("Problem: update WoW Sync"));
    }

    #[test]
    fn no_snapshot_yet_names_the_computer_to_press_save_on() {
        let mut s = v();
        s.no_snapshot_yet = true;
        assert_eq!(
            headline(&s, None).text,
            "No snapshot yet — press Save add-ons on the computer whose add-ons are right"
        );
    }

    #[test]
    fn a_quiet_check_changes_neither_the_headline_nor_the_tray() {
        let before = status(vec![v()]);
        // A quiet check records a time and compares files; no visible field moves.
        let after = before.clone();
        assert_eq!(tray_key(&after), tray_key(&before));
        assert_eq!(overall(&before, None), overall(&after, None));
        assert!(!status_moved(Some(before.generation), after.generation));
        assert!(status_moved(Some(before.generation), before.generation + 1));
        assert!(status_moved(None, 0), "the first status always draws");
    }

    #[test]
    fn syncing_shows_only_for_real_work_and_progress_numbers_stay_out_of_the_tray() {
        let idle = status(vec![v()]);
        assert!(!tray_tooltip(&idle).contains("Syncing"));
        let mut w = v();
        w.activity = Activity::Downloading;
        let working = status(vec![w.clone()]);
        assert!(tray_tooltip(&working).contains("Syncing"));
        let p1 = ProgressEvent {
            variant: w.variant.clone(),
            kind: Kind::Addons,
            phase: Phase::Downloading,
            done: 1,
            total: 90,
            files_done: 0,
            files_total: 0,
        };
        let p2 = ProgressEvent {
            done: 60,
            ..p1.clone()
        };
        assert_ne!(progress_line(&w, Some(&p1)), progress_line(&w, Some(&p2)));
        assert_eq!(
            overall(&working, Some(&p1)).text,
            overall(&working, Some(&p2)).text
        );
        let other = ProgressEvent {
            phase: Phase::Publishing,
            ..p1
        };
        assert!(progress_line(&w, Some(&other)).is_none());
    }

    #[test]
    fn saving_progress_reads_files_and_bytes() {
        let mut s = v();
        s.activity = Activity::Publishing;
        let p = ProgressEvent {
            variant: s.variant.clone(),
            kind: Kind::Addons,
            phase: Phase::Publishing,
            done: 1_200_000_000,
            total: 3_300_000_000,
            files_done: 1204,
            files_total: 35852,
        };
        let line = progress_line(&s, Some(&p)).unwrap();
        assert!(
            line.starts_with("add-ons: 1204 of 35852 files · "),
            "{line}"
        );
        let bytes_only = ProgressEvent {
            files_done: 0,
            files_total: 0,
            ..p
        };
        let line = progress_line(&s, Some(&bytes_only)).unwrap();
        assert!(!line.contains("files"), "{line}");
    }

    #[test]
    fn the_worst_variant_leads_and_an_unset_computer_says_so() {
        let mut bad = v();
        bad.variant = "_classic_".into();
        bad.last_error = Some("x".into());
        let s = status(vec![v(), bad]);
        assert_eq!(overall(&s, None).tone, Tone::Error);
        assert_eq!(tray_shape(&s), TrayShape::Cross);
        let mut un = status(vec![]);
        un.enrolled = false;
        assert_eq!(overall(&un, None).text, "Set up this computer");
        assert_eq!(tray_shape(&un), TrayShape::SetupDot);
    }

    #[test]
    fn prompts_select_the_documented_defaults() {
        let older = snap(100);
        let newer = snap(200);
        assert_eq!(default_keep(&newer, &older), Keep::Theirs);
        assert_eq!(default_keep(&older, &newer), Keep::Mine);
        assert_eq!(default_keep(&older, &older), Keep::Theirs);
        let p = Prompt::SettingsConflict {
            theirs: older,
            mine: newer,
        };
        assert_eq!(prompt_default(&p), Some(Keep::Mine));
        let u = Prompt::UnsavedAddons { shared: snap(1) };
        assert_eq!(
            prompt_default(&u),
            None,
            "unsaved add-ons need an explicit choice"
        );
    }

    #[test]
    fn retention_below_one_is_refused() {
        assert_eq!(parse_retention("0"), Err("Keep at least 1 snapshot."));
        assert!(parse_retention("-2").is_err());
        assert!(parse_retention("abc").is_err());
        assert_eq!(parse_retention(" 3 "), Ok(3));
        assert_eq!(parse_retention("1"), Ok(1));
    }

    #[test]
    fn a_stale_computer_is_never_current() {
        let row = ComputerRow {
            name: "Laptop".into(),
            is_this: false,
            last_seen_unix_ms: 1_000,
            stale: true,
            addons_base: None,
            settings_base: None,
            up_to_date: Some(true),
            state: "Up to date".into(),
        };
        let line = computer_line(10_000_000, &row);
        assert!(line.starts_with("Last seen"), "{line}");
        assert!(!line.contains("Up to date"));
    }

    #[test]
    fn this_computer_shows_its_own_state_and_last_save_or_apply() {
        let mut row = ComputerRow {
            name: "Desktop".into(),
            is_this: true,
            last_seen_unix_ms: 0,
            stale: false,
            addons_base: None,
            settings_base: None,
            up_to_date: Some(true),
            state: "Up to date".into(),
        };
        let none_yet = computer_line(10_000_000, &row);
        assert_eq!(none_yet, "This computer · Up to date");
        assert!(!none_yet.contains("Not heard from yet"));
        row.last_seen_unix_ms = 10_000_000 - 120_000;
        let line = computer_line(10_000_000, &row);
        assert!(
            line.starts_with("This computer · Up to date · last save or apply "),
            "{line}"
        );
        assert!(!line.contains("Not heard from yet"));
    }

    #[test]
    fn restore_is_hidden_on_the_current_entry_and_on_add_ons() {
        let entry = |current: bool, restorable: bool, kind: Kind| HistoryEntry {
            info: SnapshotInfo { kind, ..snap(1) },
            is_current: current,
            restorable,
            linked_addons: None,
            restore_of: None,
            protected_by_link: false,
            conflict: false,
            is_base: false,
        };
        assert!(offers_restore(&entry(false, true, Kind::Settings), true));
        assert!(!offers_restore(&entry(true, true, Kind::Settings), true));
        assert!(!offers_restore(&entry(false, false, Kind::Settings), true));
        assert!(!offers_restore(&entry(false, true, Kind::Addons), true));
        assert!(!offers_restore(&entry(false, true, Kind::Settings), false));
    }

    #[test]
    fn ending_the_program_is_always_named_quit() {
        assert_eq!(QUIT_LABEL, "Quit WoW Sync");
        assert!(!QUIT_LABEL.contains("Close") && !QUIT_LABEL.contains("Exit"));
    }

    #[test]
    fn a_snapshot_of_one_file_says_1_file() {
        let one = snapshot_line(10_000, &snap(9_000));
        assert!(one.ends_with(" 1 file"), "{one}");
        let mut many = snap(9_000);
        many.files = 2;
        assert!(snapshot_line(10_000, &many).ends_with(" 2 files"));
        many.files = 0;
        assert!(snapshot_line(10_000, &many).ends_with(" 0 files"));
    }
}
