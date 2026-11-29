//! The diagnostic log: one plain-text line per event, on by default, in `<state>\logs`.
//!
//! Lines are written synchronously and unbuffered (open, append, close), so the log holds no
//! memory and loses nothing in a crash. The file is rotated to `wow-sync.log.1` at 1 MiB.
//! The user-profile prefix is written as `~`, and line breaks in a message are flattened so
//! add-on folder names cannot forge lines. Callers pass folder names and reasons only: never
//! add-on or settings contents, and never account, realm or character names.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

pub const ROTATE_AT: u64 = 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Info,
    Warn,
    Error,
}

impl Level {
    fn word(self) -> &'static str {
        match self {
            Level::Info => "INFO",
            Level::Warn => "WARN",
            Level::Error => "ERROR",
        }
    }
}

struct Sink {
    path: PathBuf,
    state: PathBuf,
    profile: Option<String>,
    /// Folders the person chose, with the word the log shows instead.
    roots: Vec<(String, &'static str)>,
}

static SINK: OnceLock<Mutex<Sink>> = OnceLock::new();

/// Makes the log show `label` (for example `<wow>`) wherever `path` appears. Later calls add
/// folders; a folder changed in Settings keeps hiding its old location too.
pub fn hide_root(path: &Path, label: &'static str) {
    if let Some(m) = SINK.get() {
        add_root(&mut lock(m).roots, path, label);
    }
}

fn add_root(roots: &mut Vec<(String, &'static str)>, path: &Path, label: &'static str) {
    let p = path
        .to_string_lossy()
        .trim_end_matches(['\\', '/'])
        .to_string();
    if p.len() >= 3 && !roots.iter().any(|(r, _)| *r == p) {
        roots.push((p, label));
    }
}

/// Replaces each chosen folder with its label, in either slash style and any letter case.
pub fn hide_roots(msg: &str, roots: &[(String, &'static str)]) -> String {
    let mut sorted: Vec<&(String, &'static str)> = roots.iter().collect();
    sorted.sort_by_key(|(r, _)| std::cmp::Reverse(r.len()));
    let mut chars: Vec<char> = msg.chars().collect();
    for (r, label) in sorted {
        let root: Vec<char> = r.chars().collect();
        chars = replace_root(&chars, &root, label);
    }
    chars.into_iter().collect()
}

fn is_sep(c: char) -> bool {
    c == '\\' || c == '/'
}

fn same_char(a: char, b: char) -> bool {
    (is_sep(a) && is_sep(b)) || a == b || a.to_lowercase().eq(b.to_lowercase())
}

/// Replaces `root` (spaces and all) wherever it starts a path, ignoring letter case and slash
/// style. It must end at a path boundary, so `D:\Games\WoW2` is not a match for `D:\Games\WoW`.
fn replace_root(msg: &[char], root: &[char], label: &str) -> Vec<char> {
    let mut out = Vec::with_capacity(msg.len());
    let mut i = 0;
    while i < msg.len() {
        let end = i + root.len();
        let hit = !root.is_empty()
            && end <= msg.len()
            && root
                .iter()
                .zip(&msg[i..end])
                .all(|(a, b)| same_char(*a, *b))
            && msg
                .get(end)
                .is_none_or(|c| !(c.is_alphanumeric() || *c == '_' || *c == '-'));
        if hit {
            out.extend(label.chars());
            i = end;
        } else {
            out.push(msg[i]);
            i += 1;
        }
    }
    out
}

fn ends_segment(c: char, label: &str) -> bool {
    // Account and realm folders may contain spaces; a character folder cannot.
    is_sep(c) || "\"'),;".contains(c) || (label == "<character>" && c.is_whitespace())
}

/// Account, realm and character folders under `WTF\Account\` are shown as placeholders, so an
/// error about a saved-settings file never names them.
pub fn hide_wtf_names(msg: &str) -> String {
    let c: Vec<char> = msg.chars().collect();
    let lower: Vec<char> = c.iter().map(|x| x.to_ascii_lowercase()).collect();
    let key: Vec<char> = "wtf?account?".chars().collect();
    let mut out = String::with_capacity(msg.len());
    let mut i = 0;
    while i < c.len() {
        let hit = (i == 0 || !c[i - 1].is_alphanumeric())
            && i + key.len() <= c.len()
            && key
                .iter()
                .zip(&lower[i..])
                .all(|(k, l)| if *k == '?' { is_sep(*l) } else { k == l });
        if !hit {
            out.push(c[i]);
            i += 1;
            continue;
        }
        out.extend(&c[i..i + key.len()]);
        i += key.len();
        for label in ["<account>", "<realm>", "<character>"] {
            let start = i;
            while i < c.len() && !ends_segment(c[i], label) {
                i += 1;
            }
            let seg: String = c[start..i].iter().collect();
            if seg.is_empty() {
                break;
            }
            if seg.eq_ignore_ascii_case("SavedVariables") {
                out.push_str(&seg);
                break;
            }
            out.push_str(label);
            if i < c.len() && is_sep(c[i]) {
                out.push(c[i]);
                i += 1;
            } else {
                break;
            }
        }
    }
    out
}

/// Any other absolute path (a drive letter or a network share) is shown as `<path>`, through
/// to its end. A quoted path ends at its closing quote; otherwise it ends at a closing
/// bracket that has no opening one inside the path, or at `: `, `; ` or `, ` (so a folder
/// name with spaces is covered). If nothing bounds it, the rest of the line goes.
pub fn hide_other_paths(msg: &str) -> String {
    let chars: Vec<char> = msg.chars().collect();
    let mut out = String::with_capacity(msg.len());
    let mut i = 0;
    while i < chars.len() {
        let drive = chars[i].is_ascii_alphabetic()
            && (i == 0 || !chars[i - 1].is_alphanumeric())
            && chars.get(i + 1) == Some(&':')
            && matches!(chars.get(i + 2), Some('\\' | '/'));
        let share = chars[i] == '\\'
            && chars.get(i + 1) == Some(&'\\')
            && (i == 0 || !(chars[i - 1].is_alphanumeric() || chars[i - 1] == '\\'));
        if !(drive || share) {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let quote = i
            .checked_sub(1)
            .map(|p| chars[p])
            .filter(|q| "\"'".contains(*q));
        let mut depth = 0usize;
        while i < chars.len() {
            let c = chars[i];
            let next = chars.get(i + 1);
            let bounded = match quote {
                Some(q) => c == q,
                None => {
                    c == '"'
                        || c == '\''
                        || (c == ')' && depth == 0)
                        || (":;,".contains(c) && next.is_none_or(|n| n.is_whitespace()))
                }
            };
            if bounded {
                break;
            }
            match c {
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                _ => {}
            }
            i += 1;
        }
        out.push_str("<path>");
    }
    out
}

/// Where the log goes: `WOWSYNC_LOG` when set, otherwise `<state>\logs\wow-sync.log`.
pub fn log_path(state: &Path, env: Option<&str>) -> PathBuf {
    match env.filter(|s| !s.is_empty()) {
        Some(p) => PathBuf::from(p),
        None => state.join("logs").join("wow-sync.log"),
    }
}

/// Starts logging to the default location for `state`. Safe to call once; later calls are
/// ignored.
pub fn init(state: &Path) {
    let path = log_path(state, std::env::var("WOWSYNC_LOG").ok().as_deref());
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let profile = std::env::var("USERPROFILE").ok().filter(|s| !s.is_empty());
    let _ = SINK.set(Mutex::new(Sink {
        path,
        state: state.to_path_buf(),
        profile,
        roots: Vec::new(),
    }));
}

/// The folder holding this instance's state and logs, once logging has started.
pub fn state_dir() -> Option<PathBuf> {
    SINK.get().map(|m| lock(m).state.clone())
}

/// The file the app is writing its log to, once logging has started.
pub fn current_path() -> Option<PathBuf> {
    SINK.get().map(|m| lock(m).path.clone())
}

fn lock(m: &Mutex<Sink>) -> std::sync::MutexGuard<'_, Sink> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn write(level: Level, msg: &str) {
    match SINK.get() {
        Some(m) => {
            let s = lock(m);
            let msg = hide_roots(msg, &s.roots);
            append(&s.path, s.profile.as_deref(), level, &msg);
        }
        None => {
            // Before `init` only an explicit override is honoured.
            if let Ok(p) = std::env::var("WOWSYNC_LOG") {
                let profile = std::env::var("USERPROFILE").ok();
                append(Path::new(&p), profile.as_deref(), level, msg);
            }
        }
    }
}

fn append(path: &Path, profile: Option<&str>, level: Level, msg: &str) {
    rotate_if_needed(path, ROTATE_AT);
    let line = format_line(unix_now(), std::process::id(), level, msg, profile);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = f.write_all(line.as_bytes());
    }
}

/// Moves a full log to `<name>.1`, replacing the one before it.
pub fn rotate_if_needed(path: &Path, limit: u64) {
    let full = std::fs::metadata(path).is_ok_and(|m| m.len() >= limit);
    if !full {
        return;
    }
    let mut older = path.as_os_str().to_owned();
    older.push(".1");
    let older = PathBuf::from(older);
    let _ = std::fs::remove_file(&older);
    let _ = std::fs::rename(path, &older);
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// `2026-11-23T16:45:43Z pid=1234 INFO message\n`
pub fn format_line(unix: u64, pid: u32, level: Level, msg: &str, profile: Option<&str>) -> String {
    let flat: String = msg
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    format!(
        "{} pid={pid} {} {}\n",
        utc(unix),
        level.word(),
        redact_all(&flat, profile)
    )
}

/// Redacts a line that is about to be shown or copied. The Log tab reads old lines too (from
/// before redaction existed, or written by an earlier version), so every line passes here
/// whatever its age.
pub fn redact_for_display(line: &str) -> String {
    match SINK.get() {
        Some(m) => {
            let s = lock(m);
            redact_line(line, &s.roots, s.profile.as_deref())
        }
        None => redact_line(line, &[], std::env::var("USERPROFILE").ok().as_deref()),
    }
}

pub fn redact_line(line: &str, roots: &[(String, &'static str)], profile: Option<&str>) -> String {
    redact_all(&hide_roots(line, roots), profile)
}

/// The profile becomes `~`; any other absolute path becomes `<path>`.
fn redact_all(msg: &str, profile: Option<&str>) -> String {
    hide_other_paths(&hide_wtf_names(&redact(msg, profile)))
}

/// Replaces the user-profile folder with `~`, in either slash style and any letter case.
pub fn redact(msg: &str, profile: Option<&str>) -> String {
    let Some(p) = profile.map(|p| p.trim_end_matches(['\\', '/'])) else {
        return msg.to_string();
    };
    if p.is_empty() {
        return msg.to_string();
    }
    let fwd = p.replace('\\', "/");
    let mut out = msg.to_string();
    for needle in [p.to_string(), fwd] {
        out = replace_ci(&out, &needle, "~");
    }
    out
}

fn replace_ci(hay: &str, needle: &str, with: &str) -> String {
    let (h, n) = (hay.to_lowercase(), needle.to_lowercase());
    // Lower-casing can change byte lengths for non-ASCII text; then match exactly instead.
    if h.len() != hay.len() || n.len() != needle.len() {
        return hay.replace(needle, with);
    }
    let mut out = String::with_capacity(hay.len());
    let mut i = 0;
    while let Some(k) = h[i..].find(&n) {
        out.push_str(&hay[i..i + k]);
        out.push_str(with);
        i += k + n.len();
    }
    out.push_str(&hay[i..]);
    out
}

/// UTC `YYYY-MM-DDTHH:MM:SSZ` from Unix seconds.
pub fn utc(unix: u64) -> String {
    let (days, rem) = ((unix / 86_400) as i64, unix % 86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wowsync-log-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn timestamps_are_utc() {
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(951_782_400 + 86_399), "2000-02-29T23:59:59Z");
        assert_eq!(utc(1_795_452_343), "2026-11-23T16:45:43Z");
    }

    #[test]
    fn a_line_has_time_pid_level_and_no_line_breaks_from_the_message() {
        let l = format_line(0, 42, Level::Warn, "a\r\n2026 pid=1 INFO forged", None);
        assert_eq!(l.matches('\n').count(), 1);
        assert!(l.starts_with("1970-01-01T00:00:00Z pid=42 WARN a"));
    }

    #[test]
    fn the_inspection_and_tray_lines_show_paths_under_the_profile_as_a_tilde() {
        let p = Some("C:\\Users\\Someone");
        for msg in [
            "inspect start C:\\Users\\Someone\\Games\\World of Warcraft\\_forever_",
            "inspect done C:\\Users\\Someone\\Games\\wow\\_forever_ in 6100 ms: 102 add-on(s) eligible",
            "inspect cancelled c:/users/someone/Games/wow/_forever_",
            "inspect failed C:\\Users\\Someone\\AppData\\Local\\WoW Sync: local problem",
        ] {
            let line = format_line(0, 1, Level::Info, msg, p);
            assert!(!line.to_lowercase().contains("someone"), "{line}");
            assert!(line.contains("~"), "{line}");
        }
        assert!(format_line(0, 1, Level::Info, "tray: quit", p).ends_with("tray: quit\n"));
    }

    #[test]
    fn the_profile_prefix_becomes_a_tilde_in_both_slash_styles() {
        let p = Some("C:\\Users\\Someone");
        assert_eq!(
            redact("x C:\\Users\\Someone\\AppData\\y and c:/users/someone/z", p),
            "x ~\\AppData\\y and ~/z"
        );
        assert_eq!(redact("D:\\Games", p), "D:\\Games");
        assert_eq!(redact("keep", None), "keep");
        assert_eq!(redact("keep", Some("")), "keep");
    }

    #[test]
    fn chosen_folders_and_other_absolute_paths_never_reach_the_log() {
        let roots = vec![
            ("D:\\Games\\World of Warcraft".to_string(), "<wow>"),
            ("E:\\Sync\\WoW".to_string(), "<provider>"),
        ];
        let m = hide_roots(
            "checking d:/games/world of warcraft/_retail_ and E:\\Sync\\WoW\\groups",
            &roots,
        );
        assert_eq!(m, "checking <wow>/_retail_ and <provider>\\groups");
        let line = format_line(
            0,
            1,
            Level::Warn,
            "X:\\Other Place\\_retail_ is not a game folder; \\\\nas\\share\\wow too",
            None,
        );
        assert!(!line.contains("X:") && !line.contains("nas"), "{line}");
        assert!(line.contains("<path>"), "{line}");
        assert_eq!(
            hide_other_paths("no paths: a:b 12:30"),
            "no paths: a:b 12:30"
        );
    }

    #[test]
    fn paths_with_spaces_are_hidden_to_their_end() {
        let roots = vec![(
            "C:\\Program Files (x86)\\World of Warcraft".to_string(),
            "<wow>",
        )];
        let m = hide_roots(
            "bad c:/program files (X86)/world of warcraft\\_retail_ and C:\\Program Files (x86)\\World of Warcraft2",
            &roots,
        );
        assert_eq!(
            m,
            "bad <wow>\\_retail_ and C:\\Program Files (x86)\\World of Warcraft2"
        );
        for msg in [
            "cannot read \"D:\\My Games\\Retail Copy\\_retail_\" now",
            "cannot read 'D:\\My Games\\Retail Copy' (busy)",
            "failed at D:\\My Games (old)\\Retail Copy\\x.lua: locked",
            "see (\\\\nas\\wow share\\x) and \"\\\\nas2\\a b\"",
            "unbounded E:\\Some Where\\else",
        ] {
            let l = format_line(0, 1, Level::Warn, msg, None);
            for leak in [
                "Games",
                "Retail",
                "Copy",
                "nas",
                "wow share",
                "a b",
                "Where",
                "else",
            ] {
                assert!(!l.contains(leak), "{leak} in {l}");
            }
            assert!(l.contains("<path>"), "{l}");
        }
        let l = format_line(
            0,
            1,
            Level::Warn,
            "failed at D:\\My Games (old)\\x.lua: locked",
            None,
        );
        assert!(l.trim_end().ends_with("<path>: locked"), "{l}");
    }

    #[test]
    fn a_folder_chosen_after_start_is_hidden_at_once() {
        let mut roots = Vec::new();
        add_root(&mut roots, Path::new("D:\\Old Games\\WoW"), "<wow>");
        let before = "scan D:\\New Games\\WoW\\_retail_";
        assert_eq!(hide_roots(before, &roots), before);
        add_root(&mut roots, Path::new("D:\\New Games\\WoW\\"), "<wow>");
        add_root(&mut roots, Path::new("D:\\New Games\\WoW"), "<wow>");
        assert_eq!(roots.len(), 2);
        assert_eq!(hide_roots(before, &roots), "scan <wow>\\_retail_");
        assert_eq!(hide_roots("D:\\Old Games\\WoW\\x", &roots), "<wow>\\x");
    }

    #[test]
    fn account_realm_and_character_folders_never_reach_the_log() {
        let l = format_line(
            0,
            1,
            Level::Error,
            "sync cycle failed: FsError at <wow>\\_retail_\\WTF\\Account\\MYACC123\\Area52\\Thrall\\SavedVariables\\Foo.lua: locked; \
             also x/wtf/account/OTHER/SavedVariables/Bar.lua and WTF\\Account\\Quoted\\x",
            None,
        );
        for leak in ["MYACC123", "Area52", "Thrall", "OTHER", "Quoted"] {
            assert!(!l.contains(leak), "{leak} in {l}");
        }
        assert!(
            l.contains("WTF\\Account\\<account>\\<realm>\\<character>\\SavedVariables\\Foo.lua"),
            "{l}"
        );
        assert!(l.contains("<account>/SavedVariables"), "{l}");
        assert_eq!(hide_wtf_names("an Account of WTF"), "an Account of WTF");
    }

    #[test]
    fn spaced_account_and_realm_folder_names_are_hidden_whole() {
        for (sep, msg) in [
            ('\\', "locked <wow>\\_retail_\\WTF\\Account\\Zed Quux\\Argent Dawn\\Thrall\\SavedVariables\\a.lua is bad"),
            ('/', "locked <wow>/_retail_/WTF/Account/Zed Quux/Argent Dawn/Thrall/SavedVariables/a.lua is bad"),
        ] {
            let l = format_line(0, 1, Level::Warn, msg, None);
            for leak in ["Zed", "Quux", "Argent", "Dawn", "Thrall"] {
                assert!(!l.contains(leak), "{leak} in {l}");
            }
            let want = format!(
                "WTF{sep}Account{sep}<account>{sep}<realm>{sep}<character>{sep}SavedVariables{sep}a.lua is bad"
            );
            assert!(l.contains(&want), "{l}");
        }
    }

    #[test]
    fn the_default_path_is_in_the_state_dir_and_the_env_overrides_it() {
        let s = Path::new("state");
        assert_eq!(log_path(s, None), s.join("logs").join("wow-sync.log"));
        assert_eq!(log_path(s, Some("")), log_path(s, None));
        assert_eq!(log_path(s, Some("own.log")), PathBuf::from("own.log"));
    }

    #[test]
    fn a_full_log_rotates_to_one_previous_file() {
        let d = temp("rot");
        let p = d.join("wow-sync.log");
        let mut old = p.as_os_str().to_owned();
        old.push(".1");
        let old = PathBuf::from(old);
        std::fs::write(&p, vec![b'a'; 100]).unwrap();
        std::fs::write(&old, b"stale").unwrap();
        rotate_if_needed(&p, 101);
        assert!(p.exists(), "under the limit stays");
        rotate_if_needed(&p, 100);
        assert!(!p.exists());
        assert_eq!(std::fs::read(&old).unwrap().len(), 100);
        append(&p, None, Level::Info, "fresh");
        assert!(std::fs::read_to_string(&p).unwrap().contains("INFO fresh"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
