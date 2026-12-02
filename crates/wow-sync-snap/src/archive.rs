//! Snapshot archives: tar + zstd level 3, streamed (run-013 OD-1).
//!
//! Creating is deterministic (sorted entries, fixed owner and mode) and hashes the compressed bytes
//! while writing. Extracting never trusts the archive: the caller hashes it first, and every entry
//! passes `guard_path` and a type check before anything is written, into a staging folder only.

use crate::error::{io_at, Result, SnapError};
use crate::manifest::{Filter, Manifest};
use crate::util::hex;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

const LEVEL: i32 = 3;
const CHUNK: usize = 256 * 1024;
const MAX_NAME: usize = 240;
const MAX_DIRS: u64 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveInfo {
    pub size: u64,
    pub sha256: String,
    pub files: u64,
    pub bytes: u64,
}

/// How far a long step is: files and bytes done and (when known) in total.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    pub files_done: u64,
    pub files_total: u64,
    pub bytes_done: u64,
    pub bytes_total: u64,
}

/// What an archive may contain, from its description.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub files: u64,
    pub bytes: u64,
}

fn cancelled(c: &AtomicBool) -> Result<()> {
    if c.load(Ordering::Relaxed) {
        Err(SnapError::Cancelled)
    } else {
        Ok(())
    }
}

/// Whether a name (up to its first dot) is a Windows device name, including the superscript
/// digits and the console devices Windows also reserves.
pub fn is_reserved_stem(stem: &str) -> bool {
    let s = stem.to_lowercase();
    if matches!(
        s.as_str(),
        "con" | "prn" | "aux" | "nul" | "conin$" | "conout$"
    ) {
        return true;
    }
    let mut cs = s.chars();
    let head: String = cs.by_ref().take(3).collect();
    matches!(head.as_str(), "com" | "lpt")
        && matches!(cs.next(), Some('1'..='9' | '\u{b9}' | '\u{b2}' | '\u{b3}'))
        && cs.next().is_none()
}

/// Entry guard: relative, `/`-separated, plain names only, safe on every supported platform.
pub fn guard_path(p: &str) -> std::result::Result<(), String> {
    let bad = |why: &str| Err(format!("unsafe path in archive ({why}): {p:?}"));
    if p.is_empty() || p.len() > 4096 {
        return bad("empty or too long");
    }
    if p.starts_with('/') || p.contains('\\') {
        return bad("absolute or backslash");
    }
    let trimmed = p.strip_suffix('/').unwrap_or(p);
    for comp in trimmed.split('/') {
        if comp.is_empty() || comp == "." || comp == ".." {
            return bad("empty, '.' or '..' component");
        }
        if comp.len() > MAX_NAME {
            return bad("name too long");
        }
        if comp.ends_with('.') || comp.ends_with(' ') {
            return bad("trailing dot or space");
        }
        if comp
            .chars()
            .any(|c| c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*'))
        {
            return bad("reserved character");
        }
        let stem = comp.split('.').next().unwrap_or("");
        if is_reserved_stem(stem) {
            return bad("reserved device name");
        }
    }
    Ok(())
}

struct HashWriter<W: Write> {
    inner: W,
    hasher: Sha256,
    count: u64,
}

impl<W: Write> Write for HashWriter<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.hasher.update(&buf[..n]);
        self.count += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

struct FileReader<'a> {
    f: std::fs::File,
    read: u64,
    cancel: &'a AtomicBool,
    done: &'a mut u64,
    tick: &'a mut dyn FnMut(u64),
}

impl Read for FileReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "cancelled",
            ));
        }
        let n = self.f.read(buf)?;
        self.read += n as u64;
        *self.done += n as u64;
        (self.tick)(*self.done);
        Ok(n)
    }
}

/// Archives the entries of `manifest` found under `src` into `dest` (written, flushed to disk).
/// Fails with a plain message when a file changes while it is being read or a name is unsafe.
pub fn create(
    src: &Path,
    manifest: &Manifest,
    dest: &Path,
    cancel: &AtomicBool,
    tick: &mut dyn FnMut(Counts),
) -> Result<ArchiveInfo> {
    let total = manifest.bytes();
    let r = create_inner(src, manifest, dest, cancel, tick, total);
    if r.is_err() {
        let _ = std::fs::remove_file(dest);
    }
    r
}

fn create_inner(
    src: &Path,
    manifest: &Manifest,
    dest: &Path,
    cancel: &AtomicBool,
    tick: &mut dyn FnMut(Counts),
    total: u64,
) -> Result<ArchiveInfo> {
    let mut seen = HashSet::new();
    for e in &manifest.entries {
        guard_path(&e.path).map_err(SnapError::Refused)?;
        if !seen.insert(e.path.to_ascii_lowercase()) {
            return Err(SnapError::Refused(format!(
                "two names differ only by letter case: {}",
                e.path
            )));
        }
    }
    let out = std::fs::File::create(dest).map_err(|e| io_at(dest, &e))?;
    let hw = HashWriter {
        inner: std::io::BufWriter::with_capacity(CHUNK, out),
        hasher: Sha256::new(),
        count: 0,
    };
    let enc = zstd::stream::write::Encoder::new(hw, LEVEL).map_err(SnapError::from)?;
    let mut tar = tar::Builder::new(enc);
    let mut done = 0u64;
    let files_total = manifest.files();
    let mut files_done = 0u64;
    for e in &manifest.entries {
        cancelled(cancel)?;
        let mut h = tar::Header::new_gnu();
        h.set_uid(0);
        h.set_gid(0);
        if e.dir {
            h.set_entry_type(tar::EntryType::Directory);
            h.set_mode(0o755);
            h.set_size(0);
            h.set_mtime(0);
            tar.append_data(&mut h, format!("{}/", e.path), std::io::empty())
                .map_err(SnapError::from)?;
            continue;
        }
        let full = src.join(e.path.replace('/', std::path::MAIN_SEPARATOR_STR));
        let f = std::fs::File::open(&full).map_err(|er| io_at(&full, &er))?;
        let md = f.metadata().map_err(|er| io_at(&full, &er))?;
        if md.len() != e.size {
            return Err(changed(&e.path));
        }
        h.set_entry_type(tar::EntryType::Regular);
        h.set_mode(0o644);
        h.set_size(e.size);
        h.set_mtime((e.mtime_ns.max(0) / 1_000_000_000) as u64);
        let mut t = |d: u64| {
            tick(Counts {
                files_done,
                files_total,
                bytes_done: d,
                bytes_total: total,
            })
        };
        let mut rd = FileReader {
            f,
            read: 0,
            cancel,
            done: &mut done,
            tick: &mut t,
        };
        let r = tar.append_data(&mut h, &e.path, (&mut rd).take(e.size));
        let read = rd.read;
        match r {
            Err(er)
                if er.kind() == std::io::ErrorKind::Interrupted
                    && cancel.load(Ordering::Relaxed) =>
            {
                return Err(SnapError::Cancelled)
            }
            Err(er) => return Err(SnapError::from(er)),
            Ok(()) => {}
        }
        if read != e.size {
            return Err(changed(&e.path));
        }
        files_done += 1;
    }
    tick(Counts {
        files_done,
        files_total,
        bytes_done: done,
        bytes_total: total,
    });
    let enc = tar.into_inner().map_err(SnapError::from)?;
    let mut hw = enc.finish().map_err(SnapError::from)?;
    hw.flush().map_err(SnapError::from)?;
    let HashWriter {
        inner,
        hasher,
        count,
    } = hw;
    let file = inner
        .into_inner()
        .map_err(|e| SnapError::Io(e.to_string()))?;
    file.sync_all().map_err(SnapError::from)?;
    Ok(ArchiveInfo {
        size: count,
        sha256: hex(&hasher.finalize()),
        files: manifest.files(),
        bytes: total,
    })
}

fn changed(path: &str) -> SnapError {
    SnapError::Refused(format!(
        "Files changed while saving ({path}). Close the game and try again."
    ))
}

/// SHA-256 of a whole file, streamed.
pub fn hash_file(path: &Path, cancel: &AtomicBool, tick: &mut dyn FnMut(Counts)) -> Result<String> {
    let mut f = std::fs::File::open(path).map_err(|e| io_at(path, &e))?;
    let total = f.metadata().map(|m| m.len()).unwrap_or(0);
    let mut h = Sha256::new();
    let mut buf = vec![0u8; CHUNK];
    let mut done = 0u64;
    loop {
        cancelled(cancel)?;
        let n = f.read(&mut buf).map_err(|e| io_at(path, &e))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        done += n as u64;
        tick(Counts {
            bytes_done: done,
            bytes_total: total,
            ..Counts::default()
        });
    }
    Ok(hex(&h.finalize()))
}

/// Extracts `archive` into the empty-or-missing `dest`. Only regular files and directories pass;
/// anything else, or any unsafe or surplus entry, fails the whole extraction (the caller discards
/// `dest`). With `Filter::Settings`, excluded names in the archive are skipped.
pub fn extract(
    archive: &Path,
    dest: &Path,
    limits: Limits,
    filter: Filter,
    cancel: &AtomicBool,
    tick: &mut dyn FnMut(Counts),
) -> Result<ArchiveInfo> {
    extract_verified(archive, dest, limits, filter, None, cancel, tick)
}

/// A file read once, hashed as it is read, so the bytes extracted are the bytes hashed.
struct SharedHashed(std::rc::Rc<std::cell::RefCell<(std::fs::File, Sha256)>>);

impl Read for SharedHashed {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let mut g = self.0.borrow_mut();
        let n = g.0.read(buf)?;
        g.1.update(&buf[..n]);
        Ok(n)
    }
}

/// Like `extract`, and when `expected_sha256` is given the whole file is hashed while it is
/// read; the call fails if the digest differs (the caller then discards `dest`).
pub fn extract_verified(
    archive: &Path,
    dest: &Path,
    limits: Limits,
    filter: Filter,
    expected_sha256: Option<&str>,
    cancel: &AtomicBool,
    tick: &mut dyn FnMut(Counts),
) -> Result<ArchiveInfo> {
    let f = std::fs::File::open(archive).map_err(|e| io_at(archive, &e))?;
    let shared = std::rc::Rc::new(std::cell::RefCell::new((f, Sha256::new())));
    let dec = zstd::stream::read::Decoder::new(SharedHashed(shared.clone())).map_err(corrupt)?;
    let mut ar = tar::Archive::new(dec);
    std::fs::create_dir_all(dest).map_err(|e| io_at(dest, &e))?;
    let mut seen: HashSet<String> = HashSet::new();
    let (mut files, mut dirs, mut bytes) = (0u64, 0u64, 0u64);
    let mut buf = vec![0u8; CHUNK];
    for entry in ar.entries().map_err(corrupt)? {
        cancelled(cancel)?;
        let mut entry = entry.map_err(corrupt)?;
        let kind = entry.header().entry_type();
        let raw = entry.path_bytes().into_owned();
        let name = std::str::from_utf8(&raw)
            .map_err(|_| SnapError::Corrupt("archive entry name is not valid text".into()))?
            .to_string();
        guard_path(&name).map_err(SnapError::Corrupt)?;
        let rel = name.strip_suffix('/').unwrap_or(&name).to_string();
        if !seen.insert(rel.to_ascii_lowercase()) {
            return Err(SnapError::Corrupt(format!(
                "archive repeats a name (ignoring case): {rel}"
            )));
        }
        let target = dest.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        match kind {
            tar::EntryType::Directory => {
                dirs += 1;
                if dirs > MAX_DIRS {
                    return Err(SnapError::Corrupt("archive has too many folders".into()));
                }
                std::fs::create_dir_all(&target).map_err(|e| io_at(&target, &e))?;
            }
            tar::EntryType::Regular => {
                let leaf = rel.rsplit('/').next().unwrap_or(&rel);
                if filter.excludes(leaf) {
                    continue;
                }
                files += 1;
                if files > limits.files {
                    return Err(SnapError::Corrupt(
                        "archive has more files than declared".into(),
                    ));
                }
                let size = entry.header().size().map_err(corrupt)?;
                if bytes + size > limits.bytes {
                    return Err(SnapError::Corrupt("archive is larger than declared".into()));
                }
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| io_at(parent, &e))?;
                }
                let mtime = entry.header().mtime().unwrap_or(0);
                let mut out = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&target)
                    .map_err(|e| io_at(&target, &e))?;
                let mut left = size;
                while left > 0 {
                    cancelled(cancel)?;
                    let want = left.min(buf.len() as u64) as usize;
                    let n = entry.read(&mut buf[..want]).map_err(corrupt)?;
                    if n == 0 {
                        return Err(SnapError::Corrupt("archive ends early".into()));
                    }
                    out.write_all(&buf[..n]).map_err(|e| io_at(&target, &e))?;
                    left -= n as u64;
                    bytes += n as u64;
                    tick(Counts {
                        files_done: files - 1,
                        files_total: limits.files,
                        bytes_done: bytes,
                        bytes_total: limits.bytes,
                    });
                }
                tick(Counts {
                    files_done: files,
                    files_total: limits.files,
                    bytes_done: bytes,
                    bytes_total: limits.bytes,
                });
                if mtime > 0 {
                    let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(mtime);
                    let _ = out.set_modified(t);
                }
            }
            other => {
                return Err(SnapError::Corrupt(format!(
                    "archive entry {rel:?} is not a plain file or folder ({other:?})"
                )))
            }
        }
    }
    drop(ar);
    if let Some(want) = expected_sha256 {
        // Read what the decoder left (the end of the last frame, any trailing bytes).
        let mut rest = SharedHashed(shared.clone());
        loop {
            cancelled(cancel)?;
            let n = rest.read(&mut buf).map_err(corrupt)?;
            if n == 0 {
                break;
            }
        }
        let got = hex(&shared.borrow().1.clone().finalize());
        if got != want {
            return Err(SnapError::Corrupt(
                "The archive changed while it was being unpacked; nothing was applied.".into(),
            ));
        }
    }
    Ok(ArchiveInfo {
        size: 0,
        sha256: String::new(),
        files,
        bytes,
    })
}

fn corrupt(e: std::io::Error) -> SnapError {
    SnapError::Corrupt(format!("archive cannot be read: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::walk;
    use wow_sync_adapters::testkit::TempDir;

    fn no_tick(_: Counts) {}

    fn sample(t: &TempDir) -> std::path::PathBuf {
        let root = t.join("src");
        std::fs::create_dir_all(root.join("Addon").join("lib")).unwrap();
        std::fs::write(root.join("Addon").join("a.lua"), b"print('hi')").unwrap();
        std::fs::write(
            root.join("Addon").join("lib").join("b.lua"),
            vec![7u8; 300_000],
        )
        .unwrap();
        root
    }

    #[test]
    fn snap_archive_round_trips_and_is_deterministic() {
        let t = TempDir::new();
        let root = sample(&t);
        let m = walk(&root, Filter::All).unwrap();
        let c = AtomicBool::new(false);
        let a = create(&root, &m, &t.join("a.tar.zst"), &c, &mut no_tick).unwrap();
        let b = create(&root, &m, &t.join("b.tar.zst"), &c, &mut no_tick).unwrap();
        assert_eq!(a.sha256, b.sha256);
        assert_eq!(
            a.sha256,
            hash_file(&t.join("a.tar.zst"), &c, &mut no_tick).unwrap()
        );
        let lim = Limits {
            files: a.files,
            bytes: a.bytes,
        };
        let out = t.join("out");
        let x = extract(
            &t.join("a.tar.zst"),
            &out,
            lim,
            Filter::All,
            &c,
            &mut no_tick,
        )
        .unwrap();
        assert_eq!(x.files, 2);
        assert_eq!(
            std::fs::read(out.join("Addon").join("a.lua")).unwrap(),
            b"print('hi')"
        );
        assert!(walk(&out, Filter::All).unwrap().entries.len() == m.entries.len());
    }

    #[test]
    fn snap_guard_rejects_unsafe_names() {
        for bad in [
            "../x",
            "a/../x",
            "/abs",
            "C:/x",
            "a\\b",
            "a//b",
            "./a",
            "con",
            "dir/NUL.txt",
            "a.",
            "a ",
            "x<y",
            "",
            "COM1.lua",
        ] {
            assert!(guard_path(bad).is_err(), "{bad:?} must be rejected");
        }
        for good in [
            "Addon/a.lua",
            "Addon/",
            "WTF/Account/X/SavedVariables/a b.lua",
            "console.lua",
        ] {
            assert!(guard_path(good).is_ok(), "{good:?} must pass");
        }
    }

    fn raw_archive(path: &Path, build: impl FnOnce(&mut tar::Builder<&mut Vec<u8>>)) {
        let mut tarbytes = Vec::new();
        {
            let mut b = tar::Builder::new(&mut tarbytes);
            build(&mut b);
            b.finish().unwrap();
        }
        let z = zstd::encode_all(&tarbytes[..], 3).unwrap();
        std::fs::write(path, z).unwrap();
    }

    fn header(kind: tar::EntryType, size: u64) -> tar::Header {
        let mut h = tar::Header::new_gnu();
        h.set_entry_type(kind);
        h.set_size(size);
        h.set_mode(0o644);
        h
    }

    #[test]
    fn snap_extract_rejects_links_traversal_and_surplus() {
        let t = TempDir::new();
        let c = AtomicBool::new(false);
        let lim = Limits {
            files: 10,
            bytes: 1000,
        };
        let try_it = |name: &str, f: &dyn Fn(&mut tar::Builder<&mut Vec<u8>>)| {
            let a = t.join(&format!("{name}.tar.zst"));
            raw_archive(&a, |b| f(b));
            let out = t.join(&format!("out-{name}"));
            let r = extract(&a, &out, lim, Filter::All, &c, &mut no_tick);
            (r, out)
        };
        let (r, out) = try_it("sym", &|b| {
            let mut h = header(tar::EntryType::Symlink, 0);
            h.set_link_name("/etc/passwd").unwrap();
            b.append_data(&mut h, "link", std::io::empty()).unwrap();
        });
        assert!(matches!(r, Err(SnapError::Corrupt(_))));
        assert!(!out.join("link").exists());
        let (r, _) = try_it("hard", &|b| {
            let mut h = header(tar::EntryType::Link, 0);
            h.set_link_name("x").unwrap();
            b.append_data(&mut h, "hl", std::io::empty()).unwrap();
        });
        assert!(matches!(r, Err(SnapError::Corrupt(_))));
        let (r, _) = try_it("dots", &|b| {
            let mut h = header(tar::EntryType::Regular, 1);
            // The builder refuses `..`, so write the name into the header bytes directly.
            h.as_old_mut().name[..8].copy_from_slice(b"../evil\0");
            h.set_cksum();
            b.append(&h, &b"x"[..]).unwrap();
        });
        assert!(matches!(r, Err(SnapError::Corrupt(_))));
        assert!(!t.join("evil").exists());
        let (r, _) = try_it("case", &|b| {
            for n in ["A/x.lua", "a/X.lua", "A/y.lua"] {
                let mut h = header(tar::EntryType::Regular, 1);
                b.append_data(&mut h, n, &b"x"[..]).unwrap();
            }
            let mut h = header(tar::EntryType::Directory, 0);
            b.append_data(&mut h, "a/", std::io::empty()).unwrap();
        });
        assert!(matches!(r, Err(SnapError::Corrupt(_))));
        let (r, _) = try_it("big", &|b| {
            let mut h = header(tar::EntryType::Regular, 2000);
            b.append_data(&mut h, "big.bin", &vec![0u8; 2000][..])
                .unwrap();
        });
        assert!(matches!(r, Err(SnapError::Corrupt(_))));
        let (r, _) = try_it("reserved", &|b| {
            let mut h = header(tar::EntryType::Regular, 1);
            b.append_data(&mut h, "aux.txt", &b"x"[..]).unwrap();
        });
        assert!(matches!(r, Err(SnapError::Corrupt(_))));
    }

    #[test]
    fn snap_extract_of_truncated_archive_fails() {
        let t = TempDir::new();
        let root = sample(&t);
        let m = walk(&root, Filter::All).unwrap();
        let c = AtomicBool::new(false);
        let a = create(&root, &m, &t.join("a.tar.zst"), &c, &mut no_tick).unwrap();
        let bytes = std::fs::read(t.join("a.tar.zst")).unwrap();
        std::fs::write(t.join("cut.tar.zst"), &bytes[..bytes.len() / 2]).unwrap();
        let lim = Limits {
            files: a.files,
            bytes: a.bytes,
        };
        assert!(extract(
            &t.join("cut.tar.zst"),
            &t.join("o"),
            lim,
            Filter::All,
            &c,
            &mut no_tick
        )
        .is_err());
    }

    #[test]
    fn snap_create_fails_when_a_file_changes_while_saving() {
        let t = TempDir::new();
        let root = sample(&t);
        let m = walk(&root, Filter::All).unwrap();
        std::fs::write(root.join("Addon").join("a.lua"), b"print('changed!')").unwrap();
        let c = AtomicBool::new(false);
        let r = create(&root, &m, &t.join("a.tar.zst"), &c, &mut no_tick);
        assert!(matches!(r, Err(SnapError::Refused(_))));
        assert!(!t.join("a.tar.zst").exists());
    }

    #[test]
    fn r13fix2_f13_extract_fails_when_the_bytes_read_are_not_the_bytes_hashed() {
        let t = TempDir::new();
        let root = sample(&t);
        let m = walk(&root, Filter::All).unwrap();
        let c = AtomicBool::new(false);
        let a = create(&root, &m, &t.join("a.tar.zst"), &c, &mut no_tick).unwrap();
        let lim = Limits {
            files: a.files,
            bytes: a.bytes,
        };
        let ok = extract_verified(
            &t.join("a.tar.zst"),
            &t.join("ok"),
            lim,
            Filter::All,
            Some(&a.sha256),
            &c,
            &mut no_tick,
        );
        assert!(ok.is_ok());
        // Same archive, but the caller hashed other bytes (the file was swapped after hashing).
        let wrong = hex(&Sha256::digest(b"another file"));
        let r = extract_verified(
            &t.join("a.tar.zst"),
            &t.join("bad"),
            lim,
            Filter::All,
            Some(&wrong),
            &c,
            &mut no_tick,
        );
        assert!(matches!(r, Err(SnapError::Corrupt(_))));
    }

    #[test]
    fn r13fix2_f14_reserved_device_names_include_dollar_and_superscript_forms() {
        for bad in [
            "conin$",
            "CONOUT$",
            "com¹",
            "COM²",
            "lpt³",
            "Lpt9",
            "com1",
            "nul",
            "Aux",
            "prn",
            "conin$.txt",
            "com¹.lua",
        ] {
            let stem = bad.split('.').next().unwrap();
            assert!(is_reserved_stem(stem), "{bad} is reserved");
            assert!(
                guard_path(&format!("dir/{bad}")).is_err(),
                "{bad} is refused"
            );
        }
        for good in ["com0", "com10", "console", "lpt", "coin"] {
            assert!(!is_reserved_stem(good), "{good} is fine");
        }
    }

    #[test]
    fn snap_settings_extract_skips_excluded_names() {
        let t = TempDir::new();
        let root = t.join("src");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("keep.lua"), b"1").unwrap();
        std::fs::write(root.join("cache.bak"), b"1").unwrap();
        let m = walk(&root, Filter::All).unwrap();
        let c = AtomicBool::new(false);
        let a = create(&root, &m, &t.join("a.tar.zst"), &c, &mut no_tick).unwrap();
        let lim = Limits {
            files: a.files,
            bytes: a.bytes,
        };
        let out = t.join("o");
        extract(
            &t.join("a.tar.zst"),
            &out,
            lim,
            Filter::Settings,
            &c,
            &mut no_tick,
        )
        .unwrap();
        assert!(out.join("keep.lua").exists() && !out.join("cache.bak").exists());
    }
}
