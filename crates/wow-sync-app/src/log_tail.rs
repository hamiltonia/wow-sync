//! The Log tab's data: the last lines of the diagnostic log file the app itself writes.
//!
//! The file is the single source (it honours `WOWSYNC_LOG` because `diag_log::log_path` does),
//! so the tab shows exactly what "Open log file" opens. Only bytes appended since the last
//! poll are read, never the whole file, and at most `MAX_LINES` lines are kept in memory.
//! Lines are privacy-filtered as they are written and again as they are read here, because the
//! file can hold older lines from before the filter or from an earlier version.

use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const MAX_LINES: usize = 2000;
/// The first read takes the end of the file only.
const FIRST_READ: u64 = 256 * 1024;
/// One poll never reads more than this, so a huge burst cannot stall the window.
const MAX_CHUNK: u64 = 1024 * 1024;
/// A line is cut here; a real log line is far shorter.
const MAX_LINE: usize = 2000;
const HEAD_BYTES: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LogFilter {
    All,
    WarningsAndErrors,
}

pub struct LogTail {
    path: PathBuf,
    offset: u64,
    started: bool,
    partial: Vec<u8>,
    /// The first bytes of the file as last seen, to tell a replaced file from a grown one.
    head: Vec<u8>,
    lines: VecDeque<String>,
    /// Counts lines ever added, so the view can tell when there is something new.
    pub added: u64,
    /// Applied to every line as it is read, so old unredacted lines are never shown or copied.
    redact: Box<dyn Fn(&str) -> String>,
}

impl LogTail {
    pub fn new(path: PathBuf) -> Self {
        Self::with_redactor(path, Box::new(crate::diag_log::redact_for_display))
    }

    pub fn with_redactor(path: PathBuf, redact: Box<dyn Fn(&str) -> String>) -> Self {
        Self {
            path,
            offset: 0,
            started: false,
            partial: Vec::new(),
            head: Vec::new(),
            lines: VecDeque::new(),
            added: 0,
            redact,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    /// The first bytes of the file now.
    fn read_head(&self, len: u64) -> Vec<u8> {
        let mut buf = vec![0u8; HEAD_BYTES.min(len as usize)];
        match std::fs::File::open(&self.path).and_then(|mut f| f.read_exact(&mut buf)) {
            Ok(()) => buf,
            Err(_) => Vec::new(),
        }
    }

    /// Reads what was appended since the last call. Returns whether lines were added.
    pub fn poll(&mut self) -> bool {
        let Ok(meta) = std::fs::metadata(&self.path) else {
            return false;
        };
        let len = meta.len();
        let head = self.read_head(len);
        // A new file that has already grown past the old offset is caught by its first bytes.
        let replaced = self.started
            && !self.head.is_empty()
            && !head.is_empty()
            && head[..head.len().min(self.head.len())]
                != self.head[..head.len().min(self.head.len())];
        if head.len() > self.head.len() || replaced {
            self.head = head;
        }
        if !self.started {
            self.started = true;
            self.offset = len.saturating_sub(FIRST_READ);
            if self.offset > 0 {
                // The first line may start before the window: drop it.
                self.partial = b"\0skip".to_vec();
            }
        } else if len < self.offset || replaced {
            // The log was rotated or cleared: read the new file from its start.
            self.offset = 0;
            self.partial.clear();
        }
        if len == self.offset {
            return false;
        }
        let want = (len - self.offset).min(MAX_CHUNK);
        let Ok(mut f) = std::fs::File::open(&self.path) else {
            return false;
        };
        if f.seek(SeekFrom::Start(self.offset)).is_err() {
            return false;
        }
        let mut buf = Vec::with_capacity(want as usize);
        if f.take(want).read_to_end(&mut buf).is_err() {
            return false;
        }
        self.offset += buf.len() as u64;
        self.feed(&buf)
    }

    fn feed(&mut self, bytes: &[u8]) -> bool {
        let before = self.added;
        let skipping = self.partial.starts_with(b"\0skip");
        if skipping {
            self.partial.clear();
        }
        let mut start = 0;
        let mut first = skipping;
        for (i, b) in bytes.iter().enumerate() {
            if *b != b'\n' {
                continue;
            }
            let piece = &bytes[start..i];
            start = i + 1;
            if first {
                first = false;
                self.partial.clear();
                continue;
            }
            let mut line = std::mem::take(&mut self.partial);
            line.extend_from_slice(piece);
            self.push(&line);
        }
        if !first {
            self.partial.extend_from_slice(&bytes[start..]);
        }
        if self.partial.len() > MAX_LINE * 4 {
            let line = std::mem::take(&mut self.partial);
            self.push(&line);
        }
        self.added != before
    }

    fn push(&mut self, raw: &[u8]) {
        let text = String::from_utf8_lossy(raw);
        let mut line = text.trim_end_matches('\r').to_string();
        if line.is_empty() {
            return;
        }
        line = (self.redact)(&line);
        if line.chars().count() > MAX_LINE {
            line = line.chars().take(MAX_LINE).collect::<String>() + "…";
        }
        if self.lines.len() == MAX_LINES {
            self.lines.pop_front();
        }
        self.lines.push_back(line);
        self.added += 1;
    }

    /// The lines to show, oldest first.
    pub fn visible(&self, filter: LogFilter) -> Vec<&str> {
        self.lines
            .iter()
            .map(String::as_str)
            .filter(|l| filter == LogFilter::All || is_warning_or_error(l))
            .collect()
    }

    /// The visible lines as text for the clipboard.
    pub fn copy_text(&self, filter: LogFilter) -> String {
        self.visible(filter).join("\n")
    }
}

/// `2026-11-23T16:45:43Z pid=1234 WARN message`: the level is the third word.
pub fn is_warning_or_error(line: &str) -> bool {
    matches!(line.split_whitespace().nth(2), Some("WARN" | "ERROR"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn lab(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wowsync-tail-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d.join("wow-sync.log")
    }

    fn append(p: &Path, s: &str) {
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(p)
            .unwrap();
        f.write_all(s.as_bytes()).unwrap();
    }

    #[test]
    fn legacy_lines_are_redacted_when_shown_and_copied() {
        let p = lab("legacy");
        append(
            &p,
            "2026-01-01T00:00:00Z pid=1 INFO inspect D:\\Games\\World of Warcraft\\_retail_ ok\n\
             2026-01-01T00:00:01Z pid=1 WARN provider E:\\Drop Box\\Sync Folder\\groups gone\n\
             2026-01-01T00:00:02Z pid=1 WARN could not read \"Z:\\Old Stuff\\My Files\\x.lua\" now\n\
             2026-01-01T00:00:03Z pid=1 ERROR failed: <wow>\\_retail_\\WTF\\Account\\Zed Quux\\Argent Dawn\\Thrall\\SavedVariables\\a.lua\n\
             2026-01-01T00:00:04Z pid=1 INFO plain line\n",
        );
        let roots = vec![
            ("D:\\Games\\World of Warcraft".to_string(), "<wow>"),
            ("E:\\Drop Box\\Sync Folder".to_string(), "<provider>"),
        ];
        let mut t = LogTail::with_redactor(
            p,
            Box::new(move |l| crate::diag_log::redact_line(l, &roots, None)),
        );
        assert!(t.poll());
        for text in [
            t.visible(LogFilter::All).join("\n"),
            t.copy_text(LogFilter::All),
            t.copy_text(LogFilter::WarningsAndErrors),
        ] {
            for leak in [
                "Games",
                "World of Warcraft",
                "Drop Box",
                "Sync Folder",
                "Old Stuff",
                "My Files",
                "Zed",
                "Quux",
                "Argent",
                "Dawn",
                "Thrall",
                "D:\\",
                "E:\\",
                "Z:\\",
            ] {
                assert!(!text.contains(leak), "{leak} in {text}");
            }
        }
        let all = t.copy_text(LogFilter::All);
        assert!(all.contains("<wow>\\_retail_ ok"), "{all}");
        assert!(all.contains("<provider>\\groups gone"), "{all}");
        assert!(all.contains("INFO plain line"));
        assert_eq!(t.visible(LogFilter::WarningsAndErrors).len(), 3);
    }

    #[test]
    fn only_new_bytes_are_read_and_a_half_line_waits_for_its_end() {
        let p = lab("new");
        append(&p, "t pid=1 INFO one\nt pid=1 WARN two\nt pid=1 IN");
        let mut t = LogTail::new(p.clone());
        assert!(t.poll());
        assert_eq!(t.visible(LogFilter::All).len(), 2);
        assert!(!t.poll(), "nothing new");
        append(&p, "FO three\n");
        assert!(t.poll());
        assert_eq!(t.visible(LogFilter::All)[2], "t pid=1 INFO three");
        assert_eq!(t.added, 3);
    }

    #[test]
    fn the_filter_keeps_warnings_and_errors_only() {
        let p = lab("filter");
        append(
            &p,
            "t pid=1 INFO a\nt pid=1 WARN b\nt pid=1 ERROR c\nt pid=1 INFO WARN d\n",
        );
        let mut t = LogTail::new(p);
        t.poll();
        let v = t.visible(LogFilter::WarningsAndErrors);
        assert_eq!(v, vec!["t pid=1 WARN b", "t pid=1 ERROR c"]);
        assert_eq!(t.copy_text(LogFilter::WarningsAndErrors).lines().count(), 2);
    }

    #[test]
    fn memory_is_bounded_to_the_newest_lines() {
        let p = lab("bound");
        let mut s = String::new();
        for i in 0..(MAX_LINES + 50) {
            s.push_str(&format!("t pid=1 INFO line {i}\n"));
        }
        append(&p, &s);
        let mut t = LogTail::new(p);
        t.poll();
        let v = t.visible(LogFilter::All);
        assert_eq!(v.len(), MAX_LINES);
        assert!(v
            .last()
            .unwrap()
            .ends_with(&format!("line {}", MAX_LINES + 49)));
        assert!(v[0].ends_with("line 50"));
    }

    #[test]
    fn a_big_file_is_read_from_its_end_without_a_torn_first_line() {
        let p = lab("big");
        let mut s = String::new();
        let mut i = 0;
        while (s.len() as u64) < FIRST_READ * 2 {
            s.push_str(&format!("t pid=1 INFO line {i}\n"));
            i += 1;
        }
        append(&p, &s);
        let mut t = LogTail::new(p);
        t.poll();
        let v = t.visible(LogFilter::All);
        assert!(!v.is_empty());
        assert!(
            v.iter().all(|l| l.starts_with("t pid=1 INFO line ")),
            "{:?}",
            v[0]
        );
        assert!(v.last().unwrap().ends_with(&format!("line {}", i - 1)));
    }

    #[test]
    fn a_rotated_log_is_followed_from_the_start_of_the_new_file() {
        let p = lab("rot");
        append(&p, "t pid=1 INFO old one\nt pid=1 INFO old two\n");
        let mut t = LogTail::new(p.clone());
        t.poll();
        std::fs::write(&p, "t pid=1 INFO new\n").unwrap();
        assert!(t.poll());
        assert_eq!(t.visible(LogFilter::All).last(), Some(&"t pid=1 INFO new"));
    }

    #[test]
    fn a_replacement_log_already_longer_than_the_old_one_is_still_read_from_its_start() {
        let p = lab("rot-long");
        append(&p, "t pid=1 INFO old one\n");
        let mut t = LogTail::new(p.clone());
        t.poll();
        let mut s = String::new();
        for i in 0..5 {
            s.push_str(&format!("t pid=2 INFO fresh {i}\n"));
        }
        std::fs::write(&p, &s).unwrap();
        assert!(t.poll());
        let v = t.visible(LogFilter::All);
        assert_eq!(v.last(), Some(&"t pid=2 INFO fresh 4"));
        assert!(v.contains(&"t pid=2 INFO fresh 0"), "{v:?}");
    }

    #[test]
    fn a_missing_file_is_an_empty_log() {
        let mut t = LogTail::new(lab("none"));
        assert!(!t.poll());
        assert_eq!(t.len(), 0);
    }
}
