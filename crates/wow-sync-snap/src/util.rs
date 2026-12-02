//! Small helpers: time, hex, atomic file writes, bounded reads, human sizes.

use crate::error::{io_at, Result, SnapError};
use std::io::Write;
use std::path::{Path, PathBuf};

pub fn now_ms() -> i64 {
    wow_sync_adapters::sysinfo::now_unix_ms()
}

pub fn hex(bytes: &[u8]) -> String {
    const D: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(D[(b >> 4) as usize] as char);
        s.push(D[(b & 15) as usize] as char);
    }
    s
}

pub fn random_hex(n_bytes: usize) -> String {
    let mut b = vec![0u8; n_bytes];
    getrandom::fill(&mut b).expect("operating system random source failed");
    hex(&b)
}

/// Days since 1970-01-01 to (year, month, day), proleptic Gregorian (Howard Hinnant).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `2 Dec 03:41:07` for a Unix time in milliseconds at a local offset in minutes.
pub fn local_stamp(ms: i64, offset_min: i32) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let secs = ms.div_euclid(1000) + i64::from(offset_min) * 60;
    let (_, m, d) = civil_from_days(secs.div_euclid(86_400));
    let t = secs.rem_euclid(86_400);
    format!(
        "{d} {} {:02}:{:02}:{:02}",
        MONTHS[(m - 1) as usize],
        t / 3600,
        (t / 60) % 60,
        t % 60
    )
}

/// How a snapshot is named everywhere a person sees it: `settings from LENOVOFISH, 2 Dec 03:41:07`.
pub fn snapshot_name(
    kind: crate::desc::Kind,
    computer: &str,
    created_ms: i64,
    offset_min: i32,
) -> String {
    let what = match kind {
        crate::desc::Kind::Addons => "add-ons",
        crate::desc::Kind::Settings => "settings",
    };
    format!(
        "{what} from {computer}, {}",
        local_stamp(created_ms, offset_min)
    )
}

/// `20261201T183005Z` for a Unix time in seconds.
pub fn compact_utc(secs: i64) -> String {
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    let t = secs.rem_euclid(86_400);
    format!(
        "{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z",
        t / 3600,
        (t / 60) % 60,
        t % 60
    )
}

/// Inverse of `compact_utc`.
pub fn parse_compact_utc(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 16 || b[8] != b'T' || b[15] != b'Z' {
        return None;
    }
    let num = |r: std::ops::Range<usize>| -> Option<i64> {
        let t = &s[r];
        t.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| t.parse().ok())?
    };
    let (y, mo, d) = (num(0..4)?, num(4..6)?, num(6..8)?);
    let (h, mi, se) = (num(9..11)?, num(11..13)?, num(13..15)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || se > 60 {
        return None;
    }
    Some(days_from_civil(y, mo as u32, d as u32) * 86_400 + h * 3600 + mi * 60 + se)
}

/// "1.2 GB", "340 KB".
pub fn human_bytes(n: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1000.0 && i < U.len() - 1 {
        v /= 1000.0;
        i += 1;
    }
    if i == 0 {
        format!("{n} B")
    } else {
        format!("{v:.1} {}", U[i])
    }
}

/// Writes `bytes` to a temporary sibling, flushes it to disk and renames it over `path`.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| SnapError::Io(format!("bad file name {}", path.display())))?;
    let tmp: PathBuf = path.with_file_name(format!("{name}.tmp-{}", random_hex(4)));
    let result = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(io_at(path, &e));
    }
    Ok(())
}

/// Reads a whole file if it is at most `limit` bytes. `None` = absent.
pub fn read_bounded(path: &Path, limit: u64) -> Result<Option<Vec<u8>>> {
    use std::io::Read;
    let f = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io_at(path, &e)),
    };
    let mut buf = Vec::new();
    f.take(limit + 1)
        .read_to_end(&mut buf)
        .map_err(|e| io_at(path, &e))?;
    if buf.len() as u64 > limit {
        return Err(SnapError::Corrupt(format!(
            "{} is larger than expected",
            path.display()
        )));
    }
    Ok(Some(buf))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_utc_round_trips() {
        assert_eq!(compact_utc(0), "19700101T000000Z");
        let t = 1_796_149_805;
        assert_eq!(parse_compact_utc(&compact_utc(t)), Some(t));
        assert_eq!(parse_compact_utc("20261301T000000Z"), None);
        assert_eq!(parse_compact_utc("2026"), None);
    }

    #[test]
    fn r13fix5_h4_local_stamp_includes_seconds() {
        assert_ne!(
            local_stamp(1_764_646_860_000, 0),
            local_stamp(1_764_646_861_000, 0)
        );
        assert_eq!(local_stamp(1_764_646_861_000, 120), "2 Dec 05:41:01");
    }

    #[test]
    fn human_sizes() {
        assert_eq!(human_bytes(999), "999 B");
        assert_eq!(human_bytes(1_200_000_000), "1.2 GB");
    }
}
