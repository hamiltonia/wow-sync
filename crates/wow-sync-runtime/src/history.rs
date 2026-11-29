//! Change history (run-010 goal 1) and live progress events (goal 2): public types and
//! signatures. Records hold names, versions, counts and sizes only: never absolute paths,
//! profile/account/character names or file contents.

use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use wow_sync_adapters::localstate::LocalState;

/// Most relative paths kept per record; the rest are counted in `paths_more`.
pub const MAX_RECORD_PATHS: usize = 50;
/// Records kept on disk (oldest dropped first).
pub const MAX_RECORDS: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChangeKind {
    Applied,
    InstalledNew,
    Removed,
    RolledBack,
    Kept,
    Published,
    SettingsApplied,
    SettingsPublished,
    RecoveryRestored,
}

impl ChangeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ChangeKind::Applied => "applied",
            ChangeKind::InstalledNew => "installed-new",
            ChangeKind::Removed => "removed",
            ChangeKind::RolledBack => "rolled-back",
            ChangeKind::Kept => "kept",
            ChangeKind::Published => "published",
            ChangeKind::SettingsApplied => "settings-applied",
            ChangeKind::SettingsPublished => "settings-published",
            ChangeKind::RecoveryRestored => "recovery-restored",
        }
    }
}

/// Where a change came from. Friendly names only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChangeSource {
    ThisComputer,
    Computer(String),
}

/// Why the change happened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChangeReason {
    NewerRelease,
    /// The owner's choice, made on the named computer (`None` = this computer).
    Choice(Option<String>),
    SettingsMaster,
    PeerPush,
    /// An explicit share of saved settings made on this (non-master) computer.
    SharedFromHere,
    /// Saved settings brought back from a recovery copy or an earlier copy by a restore, on the
    /// computer that restored and on the computers that received it.
    RestoredFromRecovery,
    Removal,
    Rollback,
    Recovery,
}

/// A version label: the TOC `## Version` when present, else a short content id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum VersionLabel {
    /// Not present before (a new add-on).
    New,
    /// Not present after (a removal).
    Removed,
    Toc(String),
    ContentId(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct FileCounts {
    pub added: u32,
    pub changed: u32,
    pub removed: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeRecord {
    pub unix_ms: i64,
    /// Identifies the pass; records with the same id are grouped together.
    pub pass_id: u64,
    pub kind: ChangeKind,
    /// Add-on display name (or "Saved settings").
    pub name: String,
    /// The add-on's folders, names only.
    pub folders: Vec<String>,
    pub source: ChangeSource,
    pub old_version: VersionLabel,
    pub new_version: VersionLabel,
    pub files: FileCounts,
    /// New size minus old size, in bytes (may be negative).
    pub byte_delta: i64,
    pub reason: ChangeReason,
    /// Changed paths relative to the add-on folder, at most [`MAX_RECORD_PATHS`].
    pub paths: Vec<String>,
    /// How many further paths were not listed.
    pub paths_more: u32,
    /// Duration of this package's apply, in milliseconds (0 for older records).
    #[serde(default)]
    pub ms: u32,
    /// Settings changes only: the identity in plain words ("account-wide", or the character
    /// name), for the Activity detail row. Never written to a log.
    #[serde(default)]
    pub identity: Option<String>,
}

/// One pass's records, summarised for the Activity page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassGroup {
    pub pass_id: u64,
    pub unix_ms: i64,
    pub records: Vec<ChangeRecord>,
    pub byte_delta: i64,
}

/// An entry of the unified history: a structured record, or a legacy `audit.jsonl` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistoryItem {
    Change(ChangeRecord),
    Legacy(crate::control::ActivityEntry),
}

const CHANGES_FILE: &str = "changes.jsonl";
/// The file is rewritten to its newest [`MAX_RECORDS`] lines once it grows past this.
const TRIM_BYTES: u64 = 4 * 1024 * 1024;

/// Appends a record to the bounded, crash-safe store in the state dir: one JSON line, synced.
/// A line torn by a crash is skipped when reading and never joined to the next one.
pub fn record_change(state: &LocalState, record: &ChangeRecord) {
    let Ok(mut line) = serde_json::to_string(record) else {
        return;
    };
    line.push('\n');
    let path = state.path().join(CHANGES_FILE);
    let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .read(true)
        .open(&path)
    else {
        return;
    };
    let size = f.metadata().map(|m| m.len()).unwrap_or(0);
    if size > 0 {
        let mut last = [0u8; 1];
        let torn = f.seek(SeekFrom::End(-1)).is_ok()
            && f.read_exact(&mut last).is_ok()
            && last[0] != b'\n';
        if torn {
            line.insert(0, '\n');
        }
    }
    if f.write_all(line.as_bytes()).is_err() || f.sync_all().is_err() {
        return;
    }
    if size + line.len() as u64 > TRIM_BYTES {
        trim(state);
    }
}

const APPLY_SOURCES_FILE: &str = "apply-sources.json";

/// Remembers where the packages of the apply that is starting come from (folder key to
/// source), so crash recovery can still say who the install was from. Best effort.
pub(crate) fn save_apply_sources(
    state: &LocalState,
    sources: &std::collections::BTreeMap<String, ChangeSource>,
) {
    if let Ok(bytes) = serde_json::to_vec(sources) {
        let _ = state.write_atomic(APPLY_SOURCES_FILE, &bytes);
    }
}

/// The sources saved by the last apply; empty when none or unreadable.
pub(crate) fn load_apply_sources(
    state: &LocalState,
) -> std::collections::BTreeMap<String, ChangeSource> {
    state
        .read(APPLY_SOURCES_FILE, 1024 * 1024)
        .ok()
        .flatten()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn trim(state: &LocalState) {
    let Ok(text) = std::fs::read(state.path().join(CHANGES_FILE)) else {
        return;
    };
    let text = String::from_utf8_lossy(&text);
    let lines: Vec<&str> = text
        .lines()
        .filter(|l| serde_json::from_str::<ChangeRecord>(l).is_ok())
        .collect();
    let keep = &lines[lines.len().saturating_sub(MAX_RECORDS)..];
    let mut out = keep.join("\n");
    out.push('\n');
    let _ = state.write_atomic(CHANGES_FILE, out.as_bytes());
}

/// Oldest first, at most [`MAX_RECORDS`]; unreadable lines are skipped.
fn read_all(state: &LocalState) -> Vec<ChangeRecord> {
    let Ok(bytes) = std::fs::read(state.path().join(CHANGES_FILE)) else {
        return Vec::new();
    };
    let mut all: Vec<ChangeRecord> = String::from_utf8_lossy(&bytes)
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    if all.len() > MAX_RECORDS {
        all.drain(..all.len() - MAX_RECORDS);
    }
    all
}

/// Newest first, at most `limit`.
pub fn recent_changes(state: &LocalState, limit: usize) -> Vec<ChangeRecord> {
    let mut all = read_all(state);
    all.reverse();
    all.truncate(limit);
    all
}

/// Newest first, at most `limit`, for one add-on (display name or any of its folders, case
/// insensitive).
pub fn changes_for_package(state: &LocalState, package: &str, limit: usize) -> Vec<ChangeRecord> {
    let mut all = read_all(state);
    all.reverse();
    all.retain(|r| {
        r.name.eq_ignore_ascii_case(package)
            || r.folders.iter().any(|f| f.eq_ignore_ascii_case(package))
    });
    all.truncate(limit);
    all
}

fn group(records: Vec<ChangeRecord>, limit: usize) -> Vec<PassGroup> {
    let mut groups: Vec<PassGroup> = Vec::new();
    for r in records {
        match groups.iter_mut().find(|g| g.pass_id == r.pass_id) {
            Some(g) => {
                g.byte_delta += r.byte_delta;
                g.unix_ms = g.unix_ms.max(r.unix_ms);
                g.records.push(r);
            }
            None => {
                if groups.len() == limit {
                    continue;
                }
                groups.push(PassGroup {
                    pass_id: r.pass_id,
                    unix_ms: r.unix_ms,
                    byte_delta: r.byte_delta,
                    records: vec![r],
                });
            }
        }
    }
    groups.sort_by_key(|g| std::cmp::Reverse(g.unix_ms));
    groups
}

/// Records grouped by pass, newest pass first, at most `limit` groups. Records inside a group
/// are in the order they were written.
pub fn changes_by_pass(state: &LocalState, limit: usize) -> Vec<PassGroup> {
    let mut all = read_all(state);
    all.reverse();
    let mut groups = group(all, limit);
    for g in &mut groups {
        g.records.reverse();
    }
    groups
}

/// Structured records and older `audit.jsonl` lines together, newest first. Legacy lines
/// without a timestamp are the oldest and come last.
pub fn history(state: &LocalState, limit: usize) -> Vec<HistoryItem> {
    let records = recent_changes(state, limit);
    let activity = crate::control::read_activity(state, limit);
    let for_package =
        |e: &crate::control::ActivityEntry| e.package.as_deref().map(str::to_ascii_lowercase);
    let is_applied = |e: &crate::control::ActivityEntry| {
        e.kind == "applied" && e.text == "applied" && e.unix_ms.is_some()
    };
    let covered = |e: &crate::control::ActivityEntry| {
        let Some(t) = e.unix_ms else { return false };
        if let ("published", text) = (e.kind.as_str(), e.text.as_str()) {
            // A publish that shared nothing new is not a change.
            return text.ends_with("(0 new objects)");
        }
        let Some(p) = for_package(e).filter(|_| is_applied(e)) else {
            return false;
        };
        // The line is written when the pass ends, however long the apply took: it is covered by
        // a record of the package made after the package's previous such line.
        let previous = activity
            .iter()
            .filter(|o| is_applied(o) && for_package(o).as_deref() == Some(p.as_str()))
            .filter_map(|o| o.unix_ms)
            .filter(|u| *u < t)
            .max()
            .unwrap_or(i64::MIN);
        records.iter().any(|r| {
            r.unix_ms > previous
                && r.unix_ms <= t + 60_000
                && (r.folders.iter().any(|f| f.eq_ignore_ascii_case(&p))
                    || r.name.eq_ignore_ascii_case(&p))
        })
    };
    let mut items: Vec<(Option<i64>, HistoryItem)> = records
        .iter()
        .cloned()
        .map(|r| (Some(r.unix_ms), HistoryItem::Change(r)))
        .collect();
    items.extend(
        activity
            .iter()
            .filter(|e| !covered(e))
            .cloned()
            .map(|e| (e.unix_ms, HistoryItem::Legacy(e))),
    );
    // Stable: equal times keep the structured record before the legacy line.
    items.sort_by_key(|i| std::cmp::Reverse(i.0));
    items.truncate(limit);
    items.into_iter().map(|(_, i)| i).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Scanning,
    Deciding,
    Staging,
    Installing,
    /// Used instead of `Installing` while a package is being removed.
    Removing,
    Publishing,
    /// Saving, sharing or using add-on settings: `items_done` / `items_total` count settings
    /// units, `current` is the add-on display name and `source` the computer they come from.
    Settings,
    Idle,
}

/// What is about to arrive, shown before a large apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncomingSummary {
    pub addons: u32,
    /// `None` when the incoming add-ons come from more than one computer.
    pub source: Option<ChangeSource>,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressEvent {
    /// Increases by one per emitted event.
    pub seq: u64,
    pub pass_id: u64,
    pub phase: Phase,
    /// The add-on being worked on, if any.
    pub current: Option<String>,
    pub items_done: u64,
    pub items_total: u64,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub source: Option<ChangeSource>,
    /// Set on the first event of an apply that is large enough to summarise.
    pub incoming: Option<IncomingSummary>,
    /// Packages that just started applying; the app drops their stale
    /// "Waiting for your decision" text.
    pub decision_satisfied: Vec<String>,
    /// Set on the event emitted the moment a package's record is written.
    pub completed: Option<ChangeRecord>,
}

/// Smallest gap between two throttled events: about two per second.
const MIN_INTERVAL: Duration = Duration::from_millis(500);

/// Cloneable progress stream. The service emits; the app subscribes. Each pass emits a first
/// event with phase Scanning and items_done 0, and ends with one of phase Idle. Emission never
/// blocks: subscribers whose receiver was dropped are removed.
#[derive(Clone)]
pub struct ProgressHub {
    inner: Arc<Mutex<HubInner>>,
}

impl Default for ProgressHub {
    fn default() -> Self {
        ProgressHub::new()
    }
}

struct HubInner {
    subscribers: Vec<Sender<ProgressEvent>>,
    latest: Option<ProgressEvent>,
    seq: u64,
    last_emit: Option<Instant>,
    min_interval: Duration,
    log: Option<LogSink>,
    quit_at: Option<Instant>,
    last_phase: Option<Phase>,
    last_periodic: Option<Instant>,
    periodic: Duration,
}

/// Receives the plain-text lines the hub writes about long steps and quitting.
pub type LogSink = Arc<dyn Fn(&str) + Send + Sync>;

/// How often a long step writes a progress line to the log.
const PERIODIC: Duration = Duration::from_secs(10);

impl Phase {
    /// Plain words for what the step is doing, for the status line and the log.
    pub fn label(self) -> &'static str {
        match self {
            Phase::Scanning => "scanning add-ons",
            Phase::Deciding => "deciding what to change",
            Phase::Staging => "preparing downloads",
            Phase::Installing => "installing",
            Phase::Removing => "removing",
            Phase::Publishing => "publishing changes",
            Phase::Settings => "syncing settings",
            Phase::Idle => "idle",
        }
    }

    /// Steps that change files or the shared folder and can run for a long time.
    pub fn is_long_write(self) -> bool {
        matches!(
            self,
            Phase::Staging
                | Phase::Installing
                | Phase::Removing
                | Phase::Publishing
                | Phase::Settings
        )
    }
}

impl ProgressEvent {
    /// "publishing changes: BagBrother, 20 of 45"; no counts when none are known.
    pub fn describe(&self) -> String {
        let mut s = self.phase.label().to_string();
        if let Some(c) = self.current.as_deref().filter(|c| !c.is_empty()) {
            s.push_str(&format!(": {c}"));
        }
        if self.items_total > 0 {
            s.push_str(&format!(", {} of {}", self.items_done, self.items_total));
        }
        s
    }
}

/// What a pending quit is waiting for, so the window can say "Finishing ...".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuitWait {
    /// The step, such as "publishing changes".
    pub step: String,
    /// The add-on it is on, if any.
    pub current: Option<String>,
    pub items_done: u64,
    pub items_total: u64,
    pub bytes_done: u64,
    pub bytes_total: u64,
    /// Milliseconds since the quit was requested.
    pub waited_ms: u64,
}

impl QuitWait {
    /// "Finishing publishing changes: BagBrother, 20 of 45".
    pub fn text(&self) -> String {
        let mut s = format!("Finishing {}", self.step);
        if let Some(c) = self.current.as_deref().filter(|c| !c.is_empty()) {
            s.push_str(&format!(": {c}"));
        }
        if self.items_total > 0 {
            s.push_str(&format!(", {} of {}", self.items_done, self.items_total));
        }
        s
    }
}

impl ProgressHub {
    pub fn new() -> ProgressHub {
        ProgressHub::with_min_interval(MIN_INTERVAL)
    }

    /// A hub whose throttled events are at least `min_interval` apart.
    pub fn with_min_interval(min_interval: Duration) -> ProgressHub {
        ProgressHub {
            inner: Arc::new(Mutex::new(HubInner {
                subscribers: Vec::new(),
                latest: None,
                seq: 0,
                last_emit: None,
                min_interval,
                log: None,
                quit_at: None,
                last_phase: None,
                last_periodic: None,
                periodic: PERIODIC,
            })),
        }
    }

    /// Where start, periodic, finish and quit lines go. The sink must not call the hub.
    pub fn set_log_sink(&self, sink: LogSink) {
        if let Ok(mut g) = self.inner.lock() {
            g.log = Some(sink);
        }
    }

    /// Changes the gap between periodic progress lines (tests).
    pub fn set_periodic(&self, every: Duration) {
        if let Ok(mut g) = self.inner.lock() {
            g.periodic = every;
        }
    }

    /// Changes the gap between throttled events (tests).
    pub fn set_min_interval(&self, gap: Duration) {
        if let Ok(mut g) = self.inner.lock() {
            g.min_interval = gap;
        }
    }

    /// The user asked to quit: starts the clock and logs what, if anything, it waits for.
    pub fn request_quit(&self) {
        let Ok(mut g) = self.inner.lock() else { return };
        if g.quit_at.is_some() {
            return;
        }
        g.quit_at = Some(Instant::now());
        Self::write_log(&g, "quit requested");
        if let Some(e) = g.latest.as_ref().filter(|e| e.phase.is_long_write()) {
            let line = format!("waiting for {}", e.describe());
            Self::write_log(&g, &line);
        }
    }

    /// The user chose to keep running.
    pub fn cancel_quit(&self) {
        if let Ok(mut g) = self.inner.lock() {
            if g.quit_at.take().is_some() {
                Self::write_log(&g, "quit cancelled");
            }
        }
    }

    /// Logs "ready to quit after N ms" and returns N; `None` if no quit was requested.
    pub fn quit_ready(&self) -> Option<u64> {
        let mut g = self.inner.lock().ok()?;
        let ms = g.quit_at.take()?.elapsed().as_millis() as u64;
        Self::write_log(&g, &format!("ready to quit after {ms} ms"));
        Some(ms)
    }

    /// What a requested quit is waiting for right now; `None` when no quit is pending or
    /// nothing long is running.
    pub fn quit_wait(&self) -> Option<QuitWait> {
        let g = self.inner.lock().ok()?;
        let at = g.quit_at?;
        let e = g.latest.as_ref().filter(|e| e.phase.is_long_write())?;
        Some(QuitWait {
            step: e.phase.label().to_string(),
            current: e.current.clone(),
            items_done: e.items_done,
            items_total: e.items_total,
            bytes_done: e.bytes_done,
            bytes_total: e.bytes_total,
            waited_ms: at.elapsed().as_millis() as u64,
        })
    }

    fn write_log(g: &HubInner, line: &str) {
        if let Some(l) = &g.log {
            l(line);
        }
    }

    /// Receives every event emitted after this call.
    pub fn subscribe(&self) -> Receiver<ProgressEvent> {
        let (tx, rx) = channel();
        if let Ok(mut g) = self.inner.lock() {
            g.subscribers.push(tx);
        }
        rx
    }

    /// The most recent event, for a late subscriber.
    pub fn latest(&self) -> Option<ProgressEvent> {
        self.inner.lock().ok().and_then(|g| g.latest.clone())
    }

    /// Delivers the event now. Its `seq` is replaced by the next number.
    pub fn emit(&self, event: ProgressEvent) {
        if let Ok(mut g) = self.inner.lock() {
            Self::send(&mut g, event);
        }
    }

    /// Like [`emit`](Self::emit), but drops the event when another was delivered less than the
    /// minimum interval ago. For frequent updates inside one phase; returns whether it was sent.
    pub fn emit_throttled(&self, event: ProgressEvent) -> bool {
        let Ok(mut g) = self.inner.lock() else {
            return false;
        };
        if g.last_emit.is_some_and(|t| t.elapsed() < g.min_interval) {
            return false;
        }
        Self::send(&mut g, event);
        true
    }

    fn send(g: &mut HubInner, mut event: ProgressEvent) {
        g.seq += 1;
        event.seq = g.seq;
        g.last_emit = Some(Instant::now());
        let phase = event.phase;
        if g.last_phase != Some(phase) {
            if let Some(prev) = g.last_phase.filter(|p| p.is_long_write()) {
                Self::write_log(g, &format!("finished {}", prev.label()));
            }
            if phase.is_long_write() {
                Self::write_log(g, &format!("started {}", phase.label()));
                g.last_periodic = Some(Instant::now());
            }
            g.last_phase = Some(phase);
        } else if phase.is_long_write() && g.last_periodic.is_none_or(|t| t.elapsed() >= g.periodic)
        {
            Self::write_log(g, &event.describe());
            g.last_periodic = Some(Instant::now());
        }
        g.subscribers.retain(|s| s.send(event.clone()).is_ok());
        g.latest = Some(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(name: &str, ms: i64) -> ChangeRecord {
        ChangeRecord {
            unix_ms: ms,
            pass_id: 1,
            kind: ChangeKind::Applied,
            name: name.into(),
            folders: vec![name.into()],
            source: ChangeSource::ThisComputer,
            old_version: VersionLabel::New,
            new_version: VersionLabel::Toc("1".into()),
            files: FileCounts::default(),
            byte_delta: 0,
            reason: ChangeReason::NewerRelease,
            paths: vec![],
            paths_more: 0,
            ms: 0,
            identity: None,
        }
    }

    fn ev(phase: Phase) -> ProgressEvent {
        ProgressEvent {
            seq: 0,
            pass_id: 1,
            phase,
            current: None,
            items_done: 0,
            items_total: 0,
            bytes_done: 0,
            bytes_total: 0,
            source: None,
            incoming: None,
            decision_satisfied: vec![],
            completed: None,
        }
    }

    fn captured(hub: &ProgressHub) -> Arc<Mutex<Vec<String>>> {
        let lines = Arc::new(Mutex::new(Vec::new()));
        let sink = lines.clone();
        hub.set_log_sink(Arc::new(move |l: &str| {
            sink.lock().unwrap().push(l.to_string())
        }));
        lines
    }

    #[test]
    fn a_pending_quit_logs_what_it_waits_for_and_how_long_it_waited() {
        let hub = ProgressHub::with_min_interval(Duration::ZERO);
        let lines = captured(&hub);
        let mut e = ev(Phase::Publishing);
        e.current = Some("BagBrother".into());
        e.items_done = 20;
        e.items_total = 45;
        hub.emit(e);
        assert!(
            hub.quit_wait().is_none(),
            "nothing waits before a quit is requested"
        );
        hub.request_quit();
        let w = hub.quit_wait().unwrap();
        assert_eq!(
            w.text(),
            "Finishing publishing changes: BagBrother, 20 of 45"
        );
        hub.emit(ev(Phase::Idle));
        assert!(hub.quit_wait().is_none(), "idle waits for nothing");
        assert!(hub.quit_ready().is_some());
        let got = lines.lock().unwrap().clone();
        assert!(got.contains(&"quit requested".to_string()), "{got:?}");
        assert!(
            got.contains(&"waiting for publishing changes: BagBrother, 20 of 45".to_string()),
            "{got:?}"
        );
        assert!(
            got.iter().any(|l| l.starts_with("ready to quit after ")),
            "{got:?}"
        );
    }

    #[test]
    fn long_steps_log_a_start_a_finish_and_progress_lines_between() {
        let hub = ProgressHub::with_min_interval(Duration::ZERO);
        hub.set_periodic(Duration::ZERO);
        let lines = captured(&hub);
        let mut e = ev(Phase::Publishing);
        e.items_total = 3;
        hub.emit(e.clone());
        e.items_done = 1;
        e.current = Some("Alpha".into());
        hub.emit(e);
        hub.emit(ev(Phase::Idle));
        assert_eq!(
            lines.lock().unwrap().clone(),
            [
                "started publishing changes",
                "publishing changes: Alpha, 1 of 3",
                "finished publishing changes"
            ]
        );
    }

    #[test]
    fn progress_lines_are_not_a_flood() {
        let hub = ProgressHub::with_min_interval(Duration::ZERO);
        let lines = captured(&hub);
        for i in 0..50 {
            let mut e = ev(Phase::Publishing);
            e.items_done = i;
            e.items_total = 50;
            hub.emit(e);
        }
        assert_eq!(
            lines.lock().unwrap().len(),
            1,
            "only the start line within 10 s"
        );
    }

    #[test]
    fn a_record_written_before_identities_existed_still_reads() {
        let mut v = serde_json::to_value(rec("Alpha", 5)).unwrap();
        v.as_object_mut().unwrap().remove("identity");
        let old: ChangeRecord = serde_json::from_value(v).unwrap();
        assert_eq!(old.identity, None);
    }

    #[test]
    fn throttled_events_are_dropped_inside_the_interval_but_forced_ones_are_not() {
        let hub = ProgressHub::with_min_interval(Duration::from_secs(60));
        let rx = hub.subscribe();
        hub.emit(ev(Phase::Scanning));
        assert!(!hub.emit_throttled(ev(Phase::Installing)));
        hub.emit(ev(Phase::Idle));
        let got: Vec<_> = rx.try_iter().map(|e| (e.seq, e.phase)).collect();
        assert_eq!(got, vec![(1, Phase::Scanning), (2, Phase::Idle)]);
    }

    #[test]
    fn a_torn_last_line_is_skipped_and_the_next_record_is_not_joined_to_it() {
        let dir = wow_sync_adapters::testkit::TempDir::new();
        let st = LocalState::open_at(dir.path()).unwrap();
        record_change(&st, &rec("one", 1));
        let p = st.path().join(CHANGES_FILE);
        let mut f = std::fs::OpenOptions::new().append(true).open(&p).unwrap();
        f.write_all(b"{\"unix_ms\":2,\"pass").unwrap();
        drop(f);
        record_change(&st, &rec("three", 3));
        let names: Vec<_> = recent_changes(&st, 10)
            .into_iter()
            .map(|r| r.name)
            .collect();
        assert_eq!(names, vec!["three", "one"]);
    }

    #[test]
    fn a_long_apply_does_not_list_each_package_twice() {
        let dir = wow_sync_adapters::testkit::TempDir::new();
        let st = LocalState::open_at(dir.path()).unwrap();
        let line = |t: i64| {
            st.append_audit(&format!("{t}\tapplied\tAlpha\tapplied"))
                .unwrap();
        };
        // An older line with no record of its own, then two long applies.
        line(1_000_000);
        record_change(&st, &rec("Alpha", 5_000_000));
        line(5_000_000 + 450_000);
        record_change(&st, &rec("Alpha", 9_000_000));
        line(9_000_000 + 300_000);
        let h = history(&st, 50);
        let legacy = h
            .iter()
            .filter(|i| matches!(i, HistoryItem::Legacy(_)))
            .count();
        let changes = h
            .iter()
            .filter(|i| matches!(i, HistoryItem::Change(_)))
            .count();
        assert_eq!((legacy, changes), (1, 2), "{h:?}");
        assert!(matches!(&h[2], HistoryItem::Legacy(e) if e.unix_ms == Some(1_000_000)));
    }

    #[test]
    fn a_record_without_a_duration_still_reads() {
        let dir = wow_sync_adapters::testkit::TempDir::new();
        let st = LocalState::open_at(dir.path()).unwrap();
        let mut v = serde_json::to_value(rec("old", 1)).unwrap();
        v.as_object_mut().unwrap().remove("ms");
        std::fs::write(st.path().join(CHANGES_FILE), format!("{v}\n")).unwrap();
        assert_eq!(recent_changes(&st, 10)[0].ms, 0);
    }
}
