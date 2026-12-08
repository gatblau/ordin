//! Local-only `git` (G3, SG-AS-6): loose objects read and written, version-2 pack files read
//! with deltas, index version 2, loose and packed refs. Remote operations are refused
//! (SG-G3-5, ADR-044): there is no network path.

use super::deflate::{zlib_compress, zlib_decompress};
use super::diff::{diff_lines, to_lines, unified, Op};
use super::sha1::{hex, sha1};
use super::{civil, now, s, MONTHS};
use crate::exec::{io_reason, Io, Shell};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

type Id = [u8; 20];

const REMOTE: &[&str] = &[
    "clone",
    "fetch",
    "pull",
    "push",
    "remote",
    "submodule",
    "ls-remote",
    "request-pull",
    "send-email",
    "svn",
    "p4",
    "archive",
    "daemon",
    "http-backend",
    "fetch-pack",
    "send-pack",
    "upload-pack",
    "receive-pack",
];

struct Repo {
    git: PathBuf,
    /// The logical path of the work tree (under `/work`).
    root: String,
    packs: Vec<Pack>,
    config_overrides: Vec<(String, String)>,
}

struct Pack {
    ids: Vec<Id>,
    offsets: Vec<u64>,
    data: Vec<u8>,
}

#[derive(Clone)]
struct Entry {
    mode: u32,
    id: Id,
    size: u32,
    mtime: u32,
}

fn parse_hex(h: &str) -> Option<Id> {
    if h.len() != 40 {
        return None;
    }
    let mut id = [0u8; 20];
    for i in 0..20 {
        id[i] = u8::from_str_radix(&h[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(id)
}

fn varint_size(d: &[u8], p: &mut usize) -> Option<usize> {
    let mut v = 0usize;
    let mut shift = 0;
    loop {
        let b = *d.get(*p)?;
        *p += 1;
        v |= ((b & 0x7f) as usize) << shift;
        shift += 7;
        if b & 0x80 == 0 {
            return Some(v);
        }
    }
}

fn apply_delta(base: &[u8], delta: &[u8]) -> Option<Vec<u8>> {
    let mut p = 0;
    let src_len = varint_size(delta, &mut p)?;
    let dst_len = varint_size(delta, &mut p)?;
    if src_len != base.len() {
        return None;
    }
    let mut out = Vec::with_capacity(dst_len);
    while p < delta.len() {
        let op = delta[p];
        p += 1;
        if op & 0x80 != 0 {
            let mut off = 0usize;
            let mut size = 0usize;
            for i in 0..4 {
                if op & (1 << i) != 0 {
                    off |= (*delta.get(p)? as usize) << (8 * i);
                    p += 1;
                }
            }
            for i in 0..3 {
                if op & (0x10 << i) != 0 {
                    size |= (*delta.get(p)? as usize) << (8 * i);
                    p += 1;
                }
            }
            if size == 0 {
                size = 0x10000;
            }
            out.extend_from_slice(base.get(off..off + size)?);
        } else if op != 0 {
            out.extend_from_slice(delta.get(p..p + op as usize)?);
            p += op as usize;
        } else {
            return None;
        }
    }
    (out.len() == dst_len).then_some(out)
}

const KINDS: [&str; 5] = ["", "commit", "tree", "blob", "tag"];

impl Pack {
    fn load(idx: &Path, pack: &Path) -> Option<Pack> {
        let i = std::fs::read(idx).ok()?;
        let data = std::fs::read(pack).ok()?;
        if i.get(0..8)? != [0xff, b't', b'O', b'c', 0, 0, 0, 2] || data.get(0..4)? != b"PACK" {
            return None;
        }
        let n = u32::from_be_bytes(i.get(8 + 255 * 4..8 + 256 * 4)?.try_into().ok()?) as usize;
        let ids_at = 8 + 256 * 4;
        let mut ids = Vec::with_capacity(n);
        for k in 0..n {
            ids.push(
                i.get(ids_at + 20 * k..ids_at + 20 * k + 20)?
                    .try_into()
                    .ok()?,
            );
        }
        let off_at = ids_at + 20 * n + 4 * n;
        let big_at = off_at + 4 * n;
        let mut offsets = Vec::with_capacity(n);
        for k in 0..n {
            let o = u32::from_be_bytes(i.get(off_at + 4 * k..off_at + 4 * k + 4)?.try_into().ok()?);
            if o & 0x8000_0000 != 0 {
                let j = (o & 0x7fff_ffff) as usize;
                offsets.push(u64::from_be_bytes(
                    i.get(big_at + 8 * j..big_at + 8 * j + 8)?.try_into().ok()?,
                ));
            } else {
                offsets.push(o as u64);
            }
        }
        Some(Pack { ids, offsets, data })
    }

    fn find(&self, id: &Id) -> Option<u64> {
        self.ids.binary_search(id).ok().map(|k| self.offsets[k])
    }

    /// Reads the object at `off`, resolving deltas. `repo` resolves REF_DELTA bases.
    fn read_at(&self, off: u64, repo: &Repo, depth: u32) -> Option<(String, Vec<u8>)> {
        if depth > 64 {
            return None;
        }
        let d = &self.data;
        let mut p = off as usize;
        let mut b = *d.get(p)?;
        p += 1;
        let kind = (b >> 4) & 7;
        while b & 0x80 != 0 {
            b = *d.get(p)?;
            p += 1;
        }
        match kind {
            1..=4 => {
                let (data, _) = zlib_decompress(d.get(p..)?, usize::MAX).ok()?;
                Some((KINDS[kind as usize].to_string(), data))
            }
            6 => {
                let mut c = *d.get(p)?;
                p += 1;
                let mut back = (c & 0x7f) as u64;
                while c & 0x80 != 0 {
                    c = *d.get(p)?;
                    p += 1;
                    back = ((back + 1) << 7) | (c & 0x7f) as u64;
                }
                let (delta, _) = zlib_decompress(d.get(p..)?, usize::MAX).ok()?;
                let (k, base) = self.read_at(off.checked_sub(back)?, repo, depth + 1)?;
                Some((k, apply_delta(&base, &delta)?))
            }
            7 => {
                let base_id: Id = d.get(p..p + 20)?.try_into().ok()?;
                p += 20;
                let (delta, _) = zlib_decompress(d.get(p..)?, usize::MAX).ok()?;
                let (k, base) = repo.read_depth(&base_id, depth + 1)?;
                Some((k, apply_delta(&base, &delta)?))
            }
            _ => None,
        }
    }
}

impl Repo {
    fn find(sh: &Shell) -> Option<Repo> {
        let mut dir = sh.cwd.clone();
        loop {
            let g = sh.host(&format!("{}/.git", dir.trim_end_matches('/')));
            if g.is_dir() {
                return Some(Repo::open(sh, g, dir));
            }
            if dir == "/work" || dir == "/" || !dir.starts_with("/work") {
                return None;
            }
            dir = match dir.rfind('/') {
                Some(0) => "/".to_string(),
                Some(i) => dir[..i].to_string(),
                None => return None,
            };
        }
    }

    fn open(_sh: &Shell, git: PathBuf, root: String) -> Repo {
        let mut packs = Vec::new();
        if let Ok(rd) = std::fs::read_dir(git.join("objects/pack")) {
            let mut idxs: Vec<PathBuf> = rd
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "idx"))
                .collect();
            idxs.sort();
            for idx in idxs {
                if let Some(p) = Pack::load(&idx, &idx.with_extension("pack")) {
                    packs.push(p);
                }
            }
        }
        Repo {
            git,
            root,
            packs,
            config_overrides: Vec::new(),
        }
    }

    fn loose_path(&self, id: &Id) -> PathBuf {
        let h = hex(id);
        self.git.join("objects").join(&h[..2]).join(&h[2..])
    }

    fn read(&self, id: &Id) -> Option<(String, Vec<u8>)> {
        self.read_depth(id, 0)
    }

    fn read_depth(&self, id: &Id, depth: u32) -> Option<(String, Vec<u8>)> {
        if let Ok(z) = std::fs::read(self.loose_path(id)) {
            let (raw, _) = zlib_decompress(&z, usize::MAX).ok()?;
            let nul = raw.iter().position(|&b| b == 0)?;
            let header = s(&raw[..nul]);
            let kind = header.split(' ').next()?.to_string();
            return Some((kind, raw[nul + 1..].to_vec()));
        }
        for p in &self.packs {
            if let Some(off) = p.find(id) {
                return p.read_at(off, self, depth);
            }
        }
        None
    }

    fn exists(&self, id: &Id) -> bool {
        self.loose_path(id).exists() || self.packs.iter().any(|p| p.find(id).is_some())
    }

    fn write(&self, kind: &str, data: &[u8]) -> Result<Id, String> {
        let mut raw = format!("{kind} {}\0", data.len()).into_bytes();
        raw.extend_from_slice(data);
        let id = sha1(&raw);
        if !self.exists(&id) {
            let p = self.loose_path(&id);
            std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| io_reason(&e))?;
            std::fs::write(&p, zlib_compress(&raw)).map_err(|e| io_reason(&e))?;
        }
        Ok(id)
    }

    // -- refs --

    fn read_ref_file(&self, name: &str) -> Option<String> {
        if let Ok(t) = std::fs::read_to_string(self.git.join(name)) {
            return Some(t.trim().to_string());
        }
        let packed = std::fs::read_to_string(self.git.join("packed-refs")).ok()?;
        for l in packed.lines() {
            if l.starts_with('#') || l.starts_with('^') {
                continue;
            }
            if let Some((id, r)) = l.split_once(' ') {
                if r == name {
                    return Some(id.to_string());
                }
            }
        }
        None
    }

    fn resolve_ref(&self, name: &str, depth: u32) -> Option<Id> {
        if depth > 8 {
            return None;
        }
        let v = self.read_ref_file(name)?;
        if let Some(r) = v.strip_prefix("ref: ") {
            return self.resolve_ref(r, depth + 1);
        }
        parse_hex(&v)
    }

    /// The branch HEAD names (`refs/heads/x`), or `None` when detached.
    fn head_ref(&self) -> Option<String> {
        let v = std::fs::read_to_string(self.git.join("HEAD")).ok()?;
        v.trim().strip_prefix("ref: ").map(str::to_string)
    }

    fn head(&self) -> Option<Id> {
        self.resolve_ref("HEAD", 0)
    }

    fn branches(&self) -> Vec<String> {
        let mut out = BTreeSet::new();
        fn walk(dir: &Path, prefix: &str, out: &mut BTreeSet<String>) {
            if let Ok(rd) = std::fs::read_dir(dir) {
                for e in rd.filter_map(|e| e.ok()) {
                    let n = e.file_name().to_string_lossy().into_owned();
                    let p = if prefix.is_empty() {
                        n.clone()
                    } else {
                        format!("{prefix}/{n}")
                    };
                    if e.path().is_dir() {
                        walk(&e.path(), &p, out);
                    } else {
                        out.insert(p);
                    }
                }
            }
        }
        walk(&self.git.join("refs/heads"), "", &mut out);
        if let Ok(packed) = std::fs::read_to_string(self.git.join("packed-refs")) {
            for l in packed.lines() {
                if let Some((_, r)) = l.split_once(' ') {
                    if let Some(b) = r.strip_prefix("refs/heads/") {
                        out.insert(b.to_string());
                    }
                }
            }
        }
        out.into_iter().collect()
    }

    fn all_ids_with_prefix(&self, pre: &str) -> Vec<Id> {
        let mut v = BTreeSet::new();
        if pre.len() >= 2 {
            if let Ok(rd) = std::fs::read_dir(self.git.join("objects").join(&pre[..2])) {
                for e in rd.filter_map(|e| e.ok()) {
                    let n = format!("{}{}", &pre[..2], e.file_name().to_string_lossy());
                    if n.starts_with(pre) {
                        if let Some(id) = parse_hex(&n) {
                            v.insert(id);
                        }
                    }
                }
            }
        }
        for p in &self.packs {
            for id in &p.ids {
                if hex(id).starts_with(pre) {
                    v.insert(*id);
                }
            }
        }
        v.into_iter().collect()
    }

    fn rev(&self, spec: &str) -> Result<Id, String> {
        let bad = || {
            format!("fatal: ambiguous argument '{spec}': unknown revision or path not in the working tree.")
        };
        // Suffixes: ~N and ^.
        if let Some(i) = spec.rfind(['~', '^']) {
            if i > 0 {
                let (base, suf) = spec.split_at(i);
                let mut id = self.rev(base)?;
                let n: usize = if suf.len() > 1 {
                    suf[1..].parse().map_err(|_| bad())?
                } else {
                    1
                };
                if suf.starts_with('^') {
                    let c = self.commit(&id).ok_or_else(bad)?;
                    if n == 0 {
                        return Ok(id);
                    }
                    return c.parents.get(n - 1).copied().ok_or_else(bad);
                }
                for _ in 0..n {
                    let c = self.commit(&id).ok_or_else(bad)?;
                    id = *c.parents.first().ok_or_else(bad)?;
                }
                return Ok(id);
            }
        }
        if spec == "HEAD" || spec == "@" {
            return self.head().ok_or_else(|| "fatal: ambiguous argument 'HEAD': unknown revision or path not in the working tree.".to_string());
        }
        for r in [
            spec.to_string(),
            format!("refs/{spec}"),
            format!("refs/heads/{spec}"),
            format!("refs/tags/{spec}"),
        ] {
            if let Some(id) = self.resolve_ref(&r, 0) {
                return Ok(id);
            }
        }
        if spec.len() >= 4 && spec.chars().all(|c| c.is_ascii_hexdigit()) {
            let lower = spec.to_ascii_lowercase();
            let m = self.all_ids_with_prefix(&lower);
            if m.len() == 1 {
                return Ok(m[0]);
            }
            if m.len() > 1 {
                return Err(format!("error: short object ID {spec} is ambiguous"));
            }
        }
        Err(bad())
    }

    fn config_get(&self, key: &str) -> Option<String> {
        if let Some((_, v)) = self.config_overrides.iter().rev().find(|(k, _)| k == key) {
            return Some(v.clone());
        }
        let (sec, name) = key.split_once('.')?;
        let text = std::fs::read_to_string(self.git.join("config")).ok()?;
        let mut cur = String::new();
        let mut found = None;
        for l in text.lines() {
            let t = l.trim();
            if t.starts_with('[') && t.ends_with(']') {
                cur = t[1..t.len() - 1].trim().to_lowercase();
            } else if let Some((k, v)) = t.split_once('=') {
                if cur == sec.to_lowercase() && k.trim().eq_ignore_ascii_case(name) {
                    found = Some(v.trim().trim_matches('"').to_string());
                }
            }
        }
        found
    }

    fn config_set(&self, key: &str, value: &str) -> Result<(), String> {
        let (sec, name) = key
            .split_once('.')
            .ok_or("error: key does not contain a section")?;
        let path = self.git.join("config");
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
        let mut cur = String::new();
        let mut sec_end = None;
        let mut replaced = false;
        for (i, l) in lines.clone().iter().enumerate() {
            let t = l.trim();
            if t.starts_with('[') && t.ends_with(']') {
                cur = t[1..t.len() - 1].trim().to_lowercase();
                continue;
            }
            if cur == sec.to_lowercase() {
                sec_end = Some(i);
                if let Some((k, _)) = t.split_once('=') {
                    if k.trim().eq_ignore_ascii_case(name) {
                        lines[i] = format!("\t{name} = {value}");
                        replaced = true;
                    }
                }
            }
        }
        if !replaced {
            match sec_end.or_else(|| {
                lines
                    .iter()
                    .position(|l| l.trim().eq_ignore_ascii_case(&format!("[{sec}]")))
            }) {
                Some(i) => lines.insert(i + 1, format!("\t{name} = {value}")),
                None => {
                    lines.push(format!("[{sec}]"));
                    lines.push(format!("\t{name} = {value}"));
                }
            }
        }
        std::fs::write(&path, lines.join("\n") + "\n").map_err(|e| io_reason(&e))
    }

    // -- objects --

    fn commit(&self, id: &Id) -> Option<Commit> {
        let (k, d) = self.read(id)?;
        if k != "commit" {
            return None;
        }
        Commit::parse(&d)
    }

    /// Flattens a tree into `path → entry`.
    fn tree_map(&self, id: &Id, prefix: &str, out: &mut BTreeMap<String, Entry>) -> Option<()> {
        let (k, d) = self.read(id)?;
        if k != "tree" {
            return None;
        }
        let mut p = 0;
        while p < d.len() {
            let sp = d[p..].iter().position(|&b| b == b' ')? + p;
            let nul = d[sp..].iter().position(|&b| b == 0)? + sp;
            let mode = u32::from_str_radix(&s(&d[p..sp]), 8).ok()?;
            let name = s(&d[sp + 1..nul]);
            let eid: Id = d.get(nul + 1..nul + 21)?.try_into().ok()?;
            p = nul + 21;
            let path = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            if mode == 0o40000 {
                self.tree_map(&eid, &path, out)?;
            } else {
                out.insert(
                    path,
                    Entry {
                        mode,
                        id: eid,
                        size: 0,
                        mtime: 0,
                    },
                );
            }
        }
        Some(())
    }

    fn commit_tree(&self, id: Option<Id>) -> BTreeMap<String, Entry> {
        let mut m = BTreeMap::new();
        if let Some(c) = id.and_then(|i| self.commit(&i)) {
            self.tree_map(&c.tree, "", &mut m);
        }
        m
    }

    /// Writes trees for the flat map; returns the root tree id.
    fn write_tree(&self, entries: &BTreeMap<String, Entry>) -> Result<Id, String> {
        fn build(repo: &Repo, items: &[(&str, &Entry)]) -> Result<Id, String> {
            let mut groups: BTreeMap<String, Vec<(&str, &Entry)>> = BTreeMap::new();
            let mut files: Vec<(String, &Entry)> = Vec::new();
            for (p, e) in items {
                match p.split_once('/') {
                    Some((d, rest)) => groups.entry(d.to_string()).or_default().push((rest, *e)),
                    None => files.push((p.to_string(), *e)),
                }
            }
            // Git sorts tree entries by name, with directories compared as `name/`.
            let mut rows: Vec<(String, u32, Id)> = Vec::new();
            for (n, e) in files {
                rows.push((n, e.mode, e.id));
            }
            for (d, sub) in groups {
                let id = build(repo, &sub)?;
                rows.push((d, 0o40000, id));
            }
            rows.sort_by(|a, b| {
                let ka = if a.1 == 0o40000 {
                    format!("{}/", a.0)
                } else {
                    a.0.clone()
                };
                let kb = if b.1 == 0o40000 {
                    format!("{}/", b.0)
                } else {
                    b.0.clone()
                };
                ka.cmp(&kb)
            });
            let mut data = Vec::new();
            for (n, mode, id) in rows {
                data.extend_from_slice(format!("{mode:o} {n}\0").as_bytes());
                data.extend_from_slice(&id);
            }
            repo.write("tree", &data)
        }
        let items: Vec<(&str, &Entry)> = entries.iter().map(|(p, e)| (p.as_str(), e)).collect();
        build(self, &items)
    }

    // -- index --

    fn read_index(&self) -> Result<BTreeMap<String, Entry>, String> {
        let mut m = BTreeMap::new();
        let d = match std::fs::read(self.git.join("index")) {
            Ok(d) => d,
            Err(_) => return Ok(m),
        };
        let bad = || "fatal: index file corrupt".to_string();
        if d.len() < 12 || &d[0..4] != b"DIRC" {
            return Err(bad());
        }
        let ver = u32::from_be_bytes(d[4..8].try_into().unwrap());
        if ver != 2 && ver != 3 {
            return Err(format!(
                "fatal: index file version {ver} is not supported in the sandbox"
            ));
        }
        let n = u32::from_be_bytes(d[8..12].try_into().unwrap()) as usize;
        let mut p = 12;
        for _ in 0..n {
            let e = d.get(p..p + 62).ok_or_else(bad)?;
            let mtime = u32::from_be_bytes(e[8..12].try_into().unwrap());
            let mode = u32::from_be_bytes(e[24..28].try_into().unwrap());
            let size = u32::from_be_bytes(e[36..40].try_into().unwrap());
            let id: Id = e[40..60].try_into().unwrap();
            let flags = u16::from_be_bytes(e[60..62].try_into().unwrap());
            let mut q = p + 62;
            if ver == 3 && flags & 0x4000 != 0 {
                q += 2;
            }
            let nul = d[q..].iter().position(|&b| b == 0).ok_or_else(bad)? + q;
            let name = s(&d[q..nul]);
            let len = nul - p;
            p += (len + 8) / 8 * 8;
            m.insert(
                name,
                Entry {
                    mode,
                    id,
                    size,
                    mtime,
                },
            );
        }
        Ok(m)
    }

    fn write_index(&self, m: &BTreeMap<String, Entry>) -> Result<(), String> {
        let mut d = Vec::new();
        d.extend_from_slice(b"DIRC");
        d.extend_from_slice(&2u32.to_be_bytes());
        d.extend_from_slice(&(m.len() as u32).to_be_bytes());
        for (name, e) in m {
            let start = d.len();
            d.extend_from_slice(&[0u8; 8]);
            d.extend_from_slice(&e.mtime.to_be_bytes());
            d.extend_from_slice(&[0u8; 4]);
            // dev, ino
            d.extend_from_slice(&[0u8; 8]);
            d.extend_from_slice(&e.mode.to_be_bytes());
            d.extend_from_slice(&[0u8; 8]);
            d.extend_from_slice(&e.size.to_be_bytes());
            d.extend_from_slice(&e.id);
            d.extend_from_slice(&(name.len().min(0xfff) as u16).to_be_bytes());
            d.extend_from_slice(name.as_bytes());
            let len = d.len() - start;
            let pad = 8 - len % 8;
            d.extend(std::iter::repeat_n(0u8, pad));
        }
        let sum = sha1(&d);
        d.extend_from_slice(&sum);
        std::fs::write(self.git.join("index"), d).map_err(|e| io_reason(&e))
    }

    // -- work tree --

    fn host(&self, sh: &Shell, rel: &str) -> PathBuf {
        sh.host(&format!("{}/{rel}", self.root.trim_end_matches('/')))
    }

    fn ignores(&self, sh: &Shell) -> Vec<String> {
        std::fs::read_to_string(self.host(sh, ".gitignore"))
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('!'))
            .map(str::to_string)
            .collect()
    }

    fn ignored(pats: &[String], rel: &str, is_dir: bool) -> bool {
        let base = rel.rsplit('/').next().unwrap_or(rel);
        pats.iter().any(|p| {
            let dir_only = p.ends_with('/');
            let p = p.trim_end_matches('/');
            if dir_only && !is_dir {
                return false;
            }
            let p = p.trim_start_matches('/');
            if p.contains('/') {
                crate::pattern::matches(p, rel)
            } else {
                crate::pattern::matches(p, base)
            }
        })
    }

    /// Every file of the work tree (relative paths), skipping `.git` and ignored paths.
    fn work_files(&self, sh: &Shell, under: &str) -> Vec<String> {
        let pats = self.ignores(sh);
        let mut out = Vec::new();
        fn walk(repo: &Repo, sh: &Shell, rel: &str, pats: &[String], out: &mut Vec<String>) {
            let host = if rel.is_empty() {
                sh.host(&repo.root)
            } else {
                repo.host(sh, rel)
            };
            let mut names: Vec<(String, bool)> = match std::fs::read_dir(&host) {
                Ok(rd) => rd
                    .filter_map(|e| e.ok())
                    .filter_map(|e| {
                        let ft = e.file_type().ok()?;
                        if ft.is_symlink() {
                            return None;
                        }
                        Some((e.file_name().into_string().ok()?, ft.is_dir()))
                    })
                    .collect(),
                Err(_) => return,
            };
            names.sort();
            for (n, dir) in names {
                if n == ".git" {
                    continue;
                }
                let r = if rel.is_empty() {
                    n.clone()
                } else {
                    format!("{rel}/{n}")
                };
                if Repo::ignored(pats, &r, dir) {
                    continue;
                }
                if dir {
                    walk(repo, sh, &r, pats, out);
                } else {
                    out.push(r);
                }
            }
        }
        walk(self, sh, under, &pats, &mut out);
        out
    }

    fn blob_id(&self, sh: &Shell, rel: &str) -> Option<(Id, Vec<u8>)> {
        let d = std::fs::read(self.host(sh, rel)).ok()?;
        let mut raw = format!("blob {}\0", d.len()).into_bytes();
        raw.extend_from_slice(&d);
        Some((sha1(&raw), d))
    }

    /// The path of `arg` relative to the work tree root, or an error when outside it.
    fn rel(&self, sh: &Shell, arg: &str) -> Result<String, String> {
        let l = sh.resolve(arg);
        if l == self.root {
            return Ok(String::new());
        }
        l.strip_prefix(&format!("{}/", self.root.trim_end_matches('/')))
            .map(str::to_string)
            .ok_or_else(|| format!("fatal: {arg}: '{arg}' is outside repository"))
    }

    fn author(&self) -> String {
        let name = self
            .config_get("user.name")
            .unwrap_or_else(|| "sandbox".into());
        let email = self
            .config_get("user.email")
            .unwrap_or_else(|| "sandbox@localhost".into());
        format!("{name} <{email}> {} +0000", now())
    }
}

struct Commit {
    tree: Id,
    parents: Vec<Id>,
    author: String,
    committer: String,
    message: String,
}

impl Commit {
    fn parse(d: &[u8]) -> Option<Commit> {
        let t = s(d);
        let (head, msg) = t.split_once("\n\n").unwrap_or((&t, ""));
        let mut c = Commit {
            tree: [0; 20],
            parents: Vec::new(),
            author: String::new(),
            committer: String::new(),
            message: msg.to_string(),
        };
        for l in head.lines() {
            if let Some(v) = l.strip_prefix("tree ") {
                c.tree = parse_hex(v)?;
            } else if let Some(v) = l.strip_prefix("parent ") {
                c.parents.push(parse_hex(v)?);
            } else if let Some(v) = l.strip_prefix("author ") {
                c.author = v.to_string();
            } else if let Some(v) = l.strip_prefix("committer ") {
                c.committer = v.to_string();
            }
        }
        Some(c)
    }
    fn subject(&self) -> String {
        self.message.lines().next().unwrap_or("").to_string()
    }
}

/// `Name <email> secs zone` → (name, email, secs, zone).
fn who(s: &str) -> (String, String, i64, String) {
    let lt = s.find('<').unwrap_or(s.len());
    let gt = s.find('>').unwrap_or(s.len());
    let name = s[..lt].trim().to_string();
    let email = s.get(lt + 1..gt).unwrap_or("").to_string();
    let rest: Vec<&str> = s.get(gt + 1..).unwrap_or("").split_whitespace().collect();
    let secs = rest.first().and_then(|x| x.parse().ok()).unwrap_or(0);
    let zone = rest.get(1).unwrap_or(&"+0000").to_string();
    (name, email, secs, zone)
}

fn git_date(secs: i64, zone: &str) -> String {
    let sign = if zone.starts_with('-') { -1 } else { 1 };
    let z: i64 = zone.trim_start_matches(['+', '-']).parse().unwrap_or(0);
    let off = sign * ((z / 100) * 3600 + (z % 100) * 60);
    let t = secs + off;
    let (y, mo, d, h, mi, se) = civil(t);
    let wd = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"]
        [t.div_euclid(86400).rem_euclid(7) as usize];
    format!(
        "{wd} {} {d} {h:02}:{mi:02}:{se:02} {y} {zone}",
        MONTHS[(mo - 1) as usize]
    )
}

fn short(id: &Id) -> String {
    hex(id)[..7].to_string()
}

fn is_binary(d: &[u8]) -> bool {
    d.iter().take(8000).any(|&b| b == 0)
}

pub fn git(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let mut i = 1;
    let mut overrides = Vec::new();
    let saved_cwd = sh.cwd.clone();
    while i < a.len() && a[i].starts_with('-') {
        match a[i].as_str() {
            "-C" => {
                i += 1;
                let d = a.get(i).cloned().unwrap_or_default();
                let l = sh.resolve(&d);
                if !sh.host(&l).is_dir() {
                    io.eprint(&format!(
                        "fatal: cannot change to '{d}': No such file or directory\n"
                    ));
                    return 128;
                }
                sh.cwd = l;
            }
            "-c" => {
                i += 1;
                if let Some((k, v)) = a.get(i).and_then(|x| x.split_once('=')) {
                    overrides.push((k.to_string(), v.to_string()));
                }
            }
            "--version" => {
                io.print("git version 2.0.0 (sandbox)\n");
                return 0;
            }
            "--no-pager" | "--no-optional-locks" => {}
            o => {
                io.eprint(&format!("git: unsupported option {o}\n"));
                sh.cwd = saved_cwd;
                return 129;
            }
        }
        i += 1;
    }
    let r = run(sh, &a[i..], io, overrides);
    sh.cwd = saved_cwd;
    r
}

fn run(sh: &mut Shell, a: &[String], io: &Io, overrides: Vec<(String, String)>) -> i32 {
    let sub = match a.first() {
        Some(x) => x.as_str(),
        None => {
            io.print("usage: git <command> [<args>]\n");
            return 1;
        }
    };
    let args = &a[1..];
    if REMOTE.contains(&sub) {
        io.eprint("fatal: remote operations are not available in the sandbox\n");
        return 128;
    }
    if sub == "init" {
        return init(sh, args, io);
    }
    let known = [
        "add",
        "rm",
        "commit",
        "status",
        "log",
        "diff",
        "show",
        "rev-parse",
        "branch",
        "checkout",
        "cat-file",
        "config",
        "hash-object",
    ];
    if !known.contains(&sub) {
        io.eprint(&format!(
            "git: '{sub}' is not a git command available in the sandbox\n"
        ));
        return 1;
    }
    let mut repo = match Repo::find(sh) {
        Some(r) => r,
        None => {
            io.eprint("fatal: not a git repository (or any of the parent directories): .git\n");
            return 128;
        }
    };
    repo.config_overrides = overrides;
    let r = match sub {
        "add" => add(sh, &repo, args, io),
        "rm" => rm(sh, &repo, args, io),
        "commit" => commit(sh, &repo, args, io),
        "status" => status(sh, &repo, args, io),
        "log" => log(&repo, args, io),
        "diff" => diff(sh, &repo, args, io),
        "show" => show(sh, &repo, args, io),
        "rev-parse" => rev_parse(sh, &repo, args, io),
        "branch" => branch(&repo, args, io),
        "checkout" => checkout(sh, &repo, args, io),
        "cat-file" => cat_file(&repo, args, io),
        "config" => config(&repo, args, io),
        _ => hash_object(sh, &repo, args, io),
    };
    match r {
        Ok(c) => c,
        Err(e) => {
            io.eprint(&format!("{e}\n"));
            128
        }
    }
}

fn init(sh: &mut Shell, args: &[String], io: &Io) -> i32 {
    let mut branch = "main".to_string();
    let mut quiet = false;
    let mut dir = ".".to_string();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-q" | "--quiet" => quiet = true,
            "-b" | "--initial-branch" => {
                i += 1;
                branch = args.get(i).cloned().unwrap_or(branch);
            }
            x if x.starts_with("--initial-branch=") => branch = x[17..].to_string(),
            x if x.starts_with('-') => {
                io.eprint(&format!("git init: unsupported option {x}\n"));
                return 129;
            }
            x => dir = x.to_string(),
        }
        i += 1;
    }
    let root = sh.resolve(&dir);
    let git = sh.host(&format!("{}/.git", root.trim_end_matches('/')));
    let existed = git.join("HEAD").exists();
    for d in ["objects/pack", "objects/info", "refs/heads", "refs/tags"] {
        if let Err(e) = std::fs::create_dir_all(git.join(d)) {
            io.eprint(&format!(
                "fatal: cannot create directory: {}\n",
                io_reason(&e)
            ));
            return 128;
        }
    }
    if !existed {
        let _ = std::fs::write(git.join("HEAD"), format!("ref: refs/heads/{branch}\n"));
        let _ = std::fs::write(
            git.join("config"),
            "[core]\n\trepositoryformatversion = 0\n\tfilemode = false\n\tbare = false\n",
        );
    }
    if !quiet {
        let what = if existed {
            "Reinitialized existing"
        } else {
            "Initialized empty"
        };
        io.print(&format!(
            "{what} Git repository in {}/.git/\n",
            root.trim_end_matches('/')
        ));
    }
    0
}

fn add(sh: &Shell, repo: &Repo, args: &[String], io: &Io) -> Result<i32, String> {
    let mut index = repo.read_index()?;
    let mut all = false;
    let mut paths = Vec::new();
    for x in args {
        match x.as_str() {
            "-A" | "--all" => all = true,
            "-q" | "-v" | "--" => {}
            "-f" | "--force" => {}
            o if o.starts_with('-') => {
                io.eprint(&format!("error: unsupported option '{o}'\n"));
                return Ok(129);
            }
            p => paths.push(p.to_string()),
        }
    }
    if all && paths.is_empty() {
        paths.push(repo.root.clone());
    }
    if paths.is_empty() {
        io.eprint("Nothing specified, nothing added.\n");
        return Ok(0);
    }
    for p in &paths {
        let rel = repo.rel(sh, p)?;
        let host = if rel.is_empty() {
            sh.host(&repo.root)
        } else {
            repo.host(sh, &rel)
        };
        let files: Vec<String> = if host.is_dir() {
            repo.work_files(sh, &rel)
        } else if host.is_file() {
            vec![rel.clone()]
        } else {
            Vec::new()
        };
        let prefix = if rel.is_empty() {
            String::new()
        } else {
            format!("{rel}/")
        };
        let tracked_under: Vec<String> = index
            .keys()
            .filter(|k| rel.is_empty() || **k == rel || k.starts_with(&prefix))
            .cloned()
            .collect();
        if files.is_empty() && tracked_under.is_empty() {
            return Err(format!("fatal: pathspec '{p}' did not match any files"));
        }
        let present: HashSet<&String> = files.iter().collect();
        for t in &tracked_under {
            if !present.contains(t) {
                index.remove(t);
            }
        }
        for f in &files {
            let data = std::fs::read(repo.host(sh, f))
                .map_err(|e| format!("error: {f}: {}", io_reason(&e)))?;
            let id = repo.write("blob", &data)?;
            index.insert(
                f.clone(),
                Entry {
                    mode: 0o100644,
                    id,
                    size: data.len() as u32,
                    mtime: 0,
                },
            );
        }
    }
    repo.write_index(&index)?;
    Ok(0)
}

fn rm(sh: &Shell, repo: &Repo, args: &[String], io: &Io) -> Result<i32, String> {
    let mut index = repo.read_index()?;
    let mut cached = false;
    let mut recursive = false;
    let mut quiet = false;
    let mut paths = Vec::new();
    for x in args {
        match x.as_str() {
            "--cached" => cached = true,
            "-r" => recursive = true,
            "-q" | "--quiet" => quiet = true,
            "-f" | "--force" | "--" => {}
            o if o.starts_with('-') => {
                io.eprint(&format!("error: unsupported option '{o}'\n"));
                return Ok(129);
            }
            p => paths.push(p.to_string()),
        }
    }
    for p in &paths {
        let rel = repo.rel(sh, p)?;
        let prefix = format!("{rel}/");
        let hits: Vec<String> = index
            .keys()
            .filter(|k| **k == rel || (recursive && (rel.is_empty() || k.starts_with(&prefix))))
            .cloned()
            .collect();
        if hits.is_empty() {
            if index.keys().any(|k| k.starts_with(&prefix)) {
                return Err(format!("fatal: not removing '{p}' recursively without -r"));
            }
            return Err(format!("fatal: pathspec '{p}' did not match any files"));
        }
        for h in hits {
            index.remove(&h);
            if !cached {
                let _ = std::fs::remove_file(repo.host(sh, &h));
            }
            if !quiet {
                io.print(&format!("rm '{h}'\n"));
            }
        }
    }
    repo.write_index(&index)?;
    Ok(0)
}

fn update_tracked(
    sh: &Shell,
    repo: &Repo,
    index: &mut BTreeMap<String, Entry>,
) -> Result<(), String> {
    let keys: Vec<String> = index.keys().cloned().collect();
    for k in keys {
        match std::fs::read(repo.host(sh, &k)) {
            Ok(d) => {
                let id = repo.write("blob", &d)?;
                if let Some(e) = index.get_mut(&k) {
                    e.id = id;
                    e.size = d.len() as u32;
                }
            }
            Err(_) => {
                index.remove(&k);
            }
        }
    }
    Ok(())
}

fn commit(sh: &Shell, repo: &Repo, args: &[String], io: &Io) -> Result<i32, String> {
    let mut msgs = Vec::new();
    let mut all = false;
    let mut allow_empty = false;
    let mut quiet = false;
    let mut i = 0;
    while i < args.len() {
        let x = args[i].as_str();
        match x {
            "-m" | "--message" => {
                i += 1;
                msgs.push(
                    args.get(i)
                        .cloned()
                        .ok_or("error: switch `m' requires a value")?,
                );
            }
            "-a" | "--all" => all = true,
            "--allow-empty" => allow_empty = true,
            "-q" | "--quiet" => quiet = true,
            x if x.starts_with("--message=") => msgs.push(x[10..].to_string()),
            // Bundled short flags: `-qm msg`, `-am msg`, `-mmsg`.
            x if x.starts_with('-') && !x.starts_with("--") && x.len() > 1 => {
                let cs: Vec<char> = x[1..].chars().collect();
                let mut k = 0;
                while k < cs.len() {
                    match cs[k] {
                        'a' => all = true,
                        'q' => quiet = true,
                        'm' => {
                            let rest: String = cs[k + 1..].iter().collect();
                            if rest.is_empty() {
                                i += 1;
                                msgs.push(
                                    args.get(i)
                                        .cloned()
                                        .ok_or("error: switch `m' requires a value")?,
                                );
                            } else {
                                msgs.push(rest);
                            }
                            break;
                        }
                        o => {
                            io.eprint(&format!("error: unsupported option '-{o}'\n"));
                            return Ok(129);
                        }
                    }
                    k += 1;
                }
            }
            o => {
                io.eprint(&format!("error: unsupported option '{o}'\n"));
                return Ok(129);
            }
        }
        i += 1;
    }
    if msgs.is_empty() {
        io.eprint("error: a commit message is required in the sandbox (use -m)\n");
        return Ok(1);
    }
    let mut index = repo.read_index()?;
    if all {
        update_tracked(sh, repo, &mut index)?;
        repo.write_index(&index)?;
    }
    let tree = repo.write_tree(&index)?;
    let head = repo.head();
    let head_tree = head.and_then(|h| repo.commit(&h)).map(|c| c.tree);
    if head_tree == Some(tree) && !allow_empty
        || (head.is_none() && index.is_empty() && !allow_empty)
    {
        io.print("nothing to commit, working tree clean\n");
        return Ok(1);
    }
    let mut body = format!("tree {}\n", hex(&tree));
    if let Some(h) = head {
        body.push_str(&format!("parent {}\n", hex(&h)));
    }
    let who = repo.author();
    body.push_str(&format!("author {who}\ncommitter {who}\n\n"));
    let message = msgs.join("\n\n");
    body.push_str(message.trim_end());
    body.push('\n');
    let id = repo.write("commit", body.as_bytes())?;
    match repo.head_ref() {
        Some(r) => {
            let p = repo.git.join(&r);
            if let Some(par) = p.parent() {
                std::fs::create_dir_all(par).map_err(|e| io_reason(&e))?;
            }
            std::fs::write(p, format!("{}\n", hex(&id))).map_err(|e| io_reason(&e))?;
        }
        None => std::fs::write(repo.git.join("HEAD"), format!("{}\n", hex(&id)))
            .map_err(|e| io_reason(&e))?,
    }
    if !quiet {
        let branch = repo
            .head_ref()
            .map(|r| r.trim_start_matches("refs/heads/").to_string())
            .unwrap_or_else(|| "detached HEAD".into());
        let root = if head.is_none() { " (root-commit)" } else { "" };
        io.print(&format!(
            "[{branch}{root} {}] {}\n",
            short(&id),
            message.lines().next().unwrap_or("")
        ));
        let before = repo.commit_tree(head);
        let changed = before
            .iter()
            .filter(|(k, e)| index.get(*k).is_none_or(|n| n.id != e.id))
            .count()
            + index.keys().filter(|k| !before.contains_key(*k)).count();
        io.print(&format!(
            " {changed} file{} changed\n",
            if changed == 1 { "" } else { "s" }
        ));
    }
    Ok(0)
}

struct State {
    staged: Vec<(char, String)>,
    unstaged: Vec<(char, String)>,
    untracked: Vec<String>,
}

fn state(sh: &Shell, repo: &Repo) -> Result<State, String> {
    let head = repo.commit_tree(repo.head());
    let index = repo.read_index()?;
    let mut staged = Vec::new();
    for (k, e) in &index {
        match head.get(k) {
            None => staged.push(('A', k.clone())),
            Some(h) if h.id != e.id || h.mode != e.mode => staged.push(('M', k.clone())),
            _ => {}
        }
    }
    for k in head.keys() {
        if !index.contains_key(k) {
            staged.push(('D', k.clone()));
        }
    }
    staged.sort_by(|a, b| a.1.cmp(&b.1));
    let mut unstaged = Vec::new();
    for (k, e) in &index {
        match repo.blob_id(sh, k) {
            None => unstaged.push(('D', k.clone())),
            Some((id, _)) if id != e.id => unstaged.push(('M', k.clone())),
            _ => {}
        }
    }
    let files = repo.work_files(sh, "");
    let mut untracked = BTreeSet::new();
    let tracked_dirs: HashSet<String> = index
        .keys()
        .flat_map(|k| {
            let mut v = Vec::new();
            let mut p = k.as_str();
            while let Some(i) = p.rfind('/') {
                p = &p[..i];
                v.push(p.to_string());
            }
            v
        })
        .collect();
    for f in files {
        if index.contains_key(&f) {
            continue;
        }
        // Collapse to the highest directory holding no tracked file.
        let mut shown = f.clone();
        let mut p = f.as_str();
        while let Some(i) = p.rfind('/') {
            p = &p[..i];
            if !tracked_dirs.contains(p) {
                shown = format!("{p}/");
            } else {
                break;
            }
        }
        untracked.insert(shown);
    }
    Ok(State {
        staged,
        unstaged,
        untracked: untracked.into_iter().collect(),
    })
}

fn status(sh: &Shell, repo: &Repo, args: &[String], io: &Io) -> Result<i32, String> {
    let short_fmt = args.iter().any(|x| {
        matches!(
            x.as_str(),
            "-s" | "--short" | "--porcelain" | "--porcelain=v1"
        )
    });
    if let Some(o) = args.iter().find(|x| {
        !matches!(
            x.as_str(),
            "-s" | "--short"
                | "--porcelain"
                | "--porcelain=v1"
                | "-b"
                | "--branch"
                | "-u"
                | "-uall"
                | "--untracked-files=all"
        )
    }) {
        io.eprint(&format!("error: unsupported option '{o}'\n"));
        return Ok(129);
    }
    let st = state(sh, repo)?;
    if short_fmt {
        let mut rows: BTreeMap<String, (char, char)> = BTreeMap::new();
        for (c, p) in &st.staged {
            rows.entry(p.clone()).or_insert((' ', ' ')).0 = *c;
        }
        for (c, p) in &st.unstaged {
            rows.entry(p.clone()).or_insert((' ', ' ')).1 = *c;
        }
        for (p, (x, y)) in rows {
            io.print(&format!("{x}{y} {p}\n"));
        }
        for u in &st.untracked {
            io.print(&format!("?? {u}\n"));
        }
        return Ok(0);
    }
    match repo.head_ref() {
        Some(r) => io.print(&format!(
            "On branch {}\n",
            r.trim_start_matches("refs/heads/")
        )),
        None => io.print(&format!(
            "HEAD detached at {}\n",
            repo.head().map(|h| short(&h)).unwrap_or_default()
        )),
    }
    if repo.head().is_none() {
        io.print("\nNo commits yet\n");
    }
    let word = |c: char| match c {
        'A' => "new file:   ",
        'D' => "deleted:    ",
        _ => "modified:   ",
    };
    if !st.staged.is_empty() {
        io.print("\nChanges to be committed:\n");
        for (c, p) in &st.staged {
            io.print(&format!("\t{}{p}\n", word(*c)));
        }
    }
    if !st.unstaged.is_empty() {
        io.print("\nChanges not staged for commit:\n");
        for (c, p) in &st.unstaged {
            io.print(&format!("\t{}{p}\n", word(*c)));
        }
    }
    if !st.untracked.is_empty() {
        io.print("\nUntracked files:\n");
        for u in &st.untracked {
            io.print(&format!("\t{u}\n"));
        }
    }
    if st.staged.is_empty() && st.unstaged.is_empty() {
        if st.untracked.is_empty() {
            io.print("\nnothing to commit, working tree clean\n");
        } else {
            io.print("\nnothing added to commit but untracked files present\n");
        }
    } else {
        io.print("\n");
    }
    Ok(0)
}

fn format_commit(id: &Id, c: &Commit, fmt: &str) -> String {
    let (an, ae, at, az) = who(&c.author);
    let (cn, ce, _, _) = who(&c.committer);
    let mut out = String::new();
    let f: Vec<char> = fmt.chars().collect();
    let mut i = 0;
    while i < f.len() {
        if f[i] == '%' && i + 1 < f.len() {
            let two: String = f[i + 1..(i + 3).min(f.len())].iter().collect();
            let (val, used) = match two.as_str() {
                "an" => (an.clone(), 2),
                "ae" => (ae.clone(), 2),
                "ad" => (git_date(at, &az), 2),
                "at" => (at.to_string(), 2),
                "cn" => (cn.clone(), 2),
                "ce" => (ce.clone(), 2),
                _ => match f[i + 1] {
                    'H' => (hex(id), 1),
                    'h' => (short(id), 1),
                    's' => (c.subject(), 1),
                    'b' => (
                        c.message
                            .split_once('\n')
                            .map(|x| x.1.trim_start_matches('\n').to_string())
                            .unwrap_or_default(),
                        1,
                    ),
                    'B' => (c.message.clone(), 1),
                    'T' => (hex(&c.tree), 1),
                    'P' => (
                        c.parents
                            .iter()
                            .map(|p| hex(p))
                            .collect::<Vec<_>>()
                            .join(" "),
                        1,
                    ),
                    'p' => (c.parents.iter().map(short).collect::<Vec<_>>().join(" "), 1),
                    'n' => ("\n".to_string(), 1),
                    '%' => ("%".to_string(), 1),
                    other => (format!("%{other}"), 1),
                },
            };
            out.push_str(&val);
            i += 1 + used;
        } else {
            out.push(f[i]);
            i += 1;
        }
    }
    out
}

fn medium(id: &Id, c: &Commit) -> String {
    let (an, ae, at, az) = who(&c.author);
    let mut s = format!("commit {}\n", hex(id));
    if c.parents.len() > 1 {
        s.push_str(&format!(
            "Merge: {}\n",
            c.parents.iter().map(short).collect::<Vec<_>>().join(" ")
        ));
    }
    s.push_str(&format!(
        "Author: {an} <{ae}>\nDate:   {}\n\n",
        git_date(at, &az)
    ));
    for l in c.message.trim_end().lines() {
        s.push_str(&format!("    {l}\n"));
    }
    s
}

fn log(repo: &Repo, args: &[String], io: &Io) -> Result<i32, String> {
    let mut oneline = false;
    let mut limit = usize::MAX;
    let mut fmt: Option<String> = None;
    let mut start = None;
    let mut i = 0;
    while i < args.len() {
        let x = args[i].as_str();
        match x {
            "--oneline" => oneline = true,
            "-n" | "--max-count" => {
                i += 1;
                limit = args.get(i).and_then(|v| v.parse().ok()).unwrap_or(limit);
            }
            x if x.starts_with("--max-count=") => limit = x[12..].parse().unwrap_or(limit),
            x if x.starts_with("--format=")
                || x.starts_with("--pretty=format:")
                || x.starts_with("--pretty=tformat:") =>
            {
                fmt = Some(
                    x.split_once(['='])
                        .map(|v| v.1)
                        .unwrap_or("")
                        .trim_start_matches("format:")
                        .trim_start_matches("tformat:")
                        .to_string(),
                );
            }
            "--pretty=oneline" => oneline = true,
            "--no-decorate" | "--decorate" | "--first-parent" => {}
            x if x.starts_with('-')
                && x[1..].chars().all(|c| c.is_ascii_digit())
                && x.len() > 1 =>
            {
                limit = x[1..].parse().unwrap_or(limit)
            }
            x if x.starts_with('-') => {
                io.eprint(&format!("error: unsupported option '{x}'\n"));
                return Ok(129);
            }
            x => start = Some(x.to_string()),
        }
        i += 1;
    }
    let head = match &start {
        Some(r) => repo.rev(r)?,
        None => match repo.head() {
            Some(h) => h,
            None => {
                let b = repo.head_ref().unwrap_or_default();
                return Err(format!(
                    "fatal: your current branch '{}' does not have any commits yet",
                    b.trim_start_matches("refs/heads/")
                ));
            }
        },
    };
    // Newest first by committer time, every ancestor once.
    let mut seen = HashSet::new();
    let mut queue: Vec<(i64, Id)> = Vec::new();
    let time_of = |c: &Commit| who(&c.committer).2;
    let first = repo.commit(&head).ok_or("fatal: bad object")?;
    queue.push((time_of(&first), head));
    seen.insert(head);
    let mut shown = 0;
    while let Some(pos) = (0..queue.len()).max_by_key(|&k| (queue[k].0, std::cmp::Reverse(k))) {
        if shown >= limit {
            break;
        }
        let (_, id) = queue.remove(pos);
        let c = match repo.commit(&id) {
            Some(c) => c,
            None => break,
        };
        if let Some(f) = &fmt {
            io.print(&format!("{}\n", format_commit(&id, &c, f)));
        } else if oneline {
            io.print(&format!("{} {}\n", short(&id), c.subject()));
        } else {
            if shown > 0 {
                io.print("\n");
            }
            io.print(&medium(&id, &c));
        }
        shown += 1;
        for p in &c.parents {
            if seen.insert(*p) {
                if let Some(pc) = repo.commit(p) {
                    queue.push((time_of(&pc), *p));
                }
            }
        }
    }
    Ok(0)
}

/// One side of a comparison: path → (mode, id, content).
type Side = BTreeMap<String, (u32, Id, Vec<u8>)>;

fn side_from_map(repo: &Repo, m: &BTreeMap<String, Entry>) -> Side {
    m.iter()
        .map(|(k, e)| {
            (
                k.clone(),
                (
                    e.mode,
                    e.id,
                    repo.read(&e.id).map(|x| x.1).unwrap_or_default(),
                ),
            )
        })
        .collect()
}

fn side_from_work(sh: &Shell, repo: &Repo, keys: &BTreeSet<String>) -> Side {
    let mut m = Side::new();
    for k in keys {
        if let Some((id, d)) = repo.blob_id(sh, k) {
            m.insert(k.clone(), (0o100644, id, d));
        }
    }
    m
}

fn render_diff(a: &Side, b: &Side, paths: &[String], mode: &str, io: &Io) {
    let keys: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    let want = |k: &str| {
        paths.is_empty()
            || paths
                .iter()
                .any(|p| k == p || k.starts_with(&format!("{}/", p.trim_end_matches('/'))))
    };
    let (mut files, mut ins, mut del) = (0, 0, 0);
    let mut stat_rows = Vec::new();
    for k in keys {
        if !want(k) {
            continue;
        }
        let x = a.get(k);
        let y = b.get(k);
        if x.map(|v| v.1) == y.map(|v| v.1) {
            continue;
        }
        files += 1;
        if mode == "name-only" {
            io.print(&format!("{k}\n"));
            continue;
        }
        let empty = Vec::new();
        let dx = x.map(|v| &v.2).unwrap_or(&empty);
        let dy = y.map(|v| &v.2).unwrap_or(&empty);
        let binary = is_binary(dx) || is_binary(dy);
        let (la, na) = to_lines(dx);
        let (lb, nb) = to_lines(dy);
        let ops = if binary {
            Vec::new()
        } else {
            diff_lines(&la, &lb)
        };
        let (pi, pd) = (
            ops.iter().filter(|o| matches!(o, Op::Ins(_))).count(),
            ops.iter().filter(|o| matches!(o, Op::Del(_))).count(),
        );
        ins += pi;
        del += pd;
        if mode == "stat" {
            stat_rows.push((k.clone(), pi, pd, binary));
            continue;
        }
        io.print(&format!("diff --git a/{k} b/{k}\n"));
        let ia = x.map(|v| short(&v.1)).unwrap_or_else(|| "0000000".into());
        let ib = y.map(|v| short(&v.1)).unwrap_or_else(|| "0000000".into());
        match (x, y) {
            (None, Some(v)) => io.print(&format!("new file mode {:o}\nindex {ia}..{ib}\n", v.0)),
            (Some(v), None) => {
                io.print(&format!("deleted file mode {:o}\nindex {ia}..{ib}\n", v.0))
            }
            (Some(v), Some(_)) => io.print(&format!("index {ia}..{ib} {:o}\n", v.0)),
            _ => {}
        }
        if binary {
            io.print(&format!(
                "Binary files {} and {} differ\n",
                if x.is_some() {
                    format!("a/{k}")
                } else {
                    "/dev/null".into()
                },
                if y.is_some() {
                    format!("b/{k}")
                } else {
                    "/dev/null".into()
                }
            ));
            continue;
        }
        io.print(&format!(
            "--- {}\n+++ {}\n",
            if x.is_some() {
                format!("a/{k}")
            } else {
                "/dev/null".into()
            },
            if y.is_some() {
                format!("b/{k}")
            } else {
                "/dev/null".into()
            }
        ));
        io.print(&unified(&la, &lb, 3, na, nb));
    }
    if mode == "stat" && files > 0 {
        let w = stat_rows.iter().map(|r| r.0.len()).max().unwrap_or(0);
        for (k, pi, pd, bin) in &stat_rows {
            if *bin {
                io.print(&format!(" {k:w$} | Bin\n"));
            } else {
                io.print(&format!(
                    " {k:w$} | {} {}{}\n",
                    pi + pd,
                    "+".repeat((*pi).min(40)),
                    "-".repeat((*pd).min(40))
                ));
            }
        }
        let mut line = format!(" {files} file{} changed", if files == 1 { "" } else { "s" });
        if ins > 0 {
            line.push_str(&format!(
                ", {ins} insertion{}(+)",
                if ins == 1 { "" } else { "s" }
            ));
        }
        if del > 0 {
            line.push_str(&format!(
                ", {del} deletion{}(-)",
                if del == 1 { "" } else { "s" }
            ));
        }
        io.print(&format!("{line}\n"));
    }
}

fn diff(sh: &Shell, repo: &Repo, args: &[String], io: &Io) -> Result<i32, String> {
    let mut cached = false;
    let mut mode = "patch";
    let mut revs = Vec::new();
    let mut paths = Vec::new();
    let mut after_dd = false;
    let mut quiet = false;
    for x in args {
        if after_dd {
            paths.push(repo.rel(sh, x)?);
            continue;
        }
        match x.as_str() {
            "--cached" | "--staged" => cached = true,
            "--stat" => mode = "stat",
            "--name-only" => mode = "name-only",
            "--quiet" | "--exit-code" => quiet = true,
            "--no-color" | "--no-ext-diff" => {}
            "--" => after_dd = true,
            o if o.starts_with('-') => {
                io.eprint(&format!("error: unsupported option '{o}'\n"));
                return Ok(129);
            }
            r => {
                if repo.rev(r).is_ok() {
                    revs.push(repo.rev(r)?);
                } else {
                    paths.push(repo.rel(sh, r)?);
                }
            }
        }
    }
    let index = repo.read_index()?;
    let (a, b) = if revs.len() >= 2 {
        (
            side_from_map(repo, &repo.commit_tree(Some(revs[0]))),
            side_from_map(repo, &repo.commit_tree(Some(revs[1]))),
        )
    } else if cached {
        let base = revs.first().copied().or(repo.head());
        (
            side_from_map(repo, &repo.commit_tree(base)),
            side_from_map(repo, &index),
        )
    } else if let Some(r) = revs.first() {
        let t = repo.commit_tree(Some(*r));
        let keys: BTreeSet<String> = t.keys().chain(index.keys()).cloned().collect();
        (side_from_map(repo, &t), side_from_work(sh, repo, &keys))
    } else {
        let keys: BTreeSet<String> = index.keys().cloned().collect();
        (side_from_map(repo, &index), side_from_work(sh, repo, &keys))
    };
    let differs = a.iter().any(|(k, v)| b.get(k).map(|w| w.1) != Some(v.1))
        || b.keys().any(|k| !a.contains_key(k));
    if quiet {
        return Ok(differs as i32);
    }
    render_diff(&a, &b, &paths, mode, io);
    Ok(0)
}

fn show(sh: &Shell, repo: &Repo, args: &[String], io: &Io) -> Result<i32, String> {
    let mut mode = "patch";
    let mut rev = "HEAD".to_string();
    for x in args {
        match x.as_str() {
            "--stat" => mode = "stat",
            "--name-only" => mode = "name-only",
            "--no-color" => {}
            o if o.starts_with('-') => {
                io.eprint(&format!("error: unsupported option '{o}'\n"));
                return Ok(129);
            }
            r => rev = r.to_string(),
        }
    }
    // `git show REV:path` prints a file.
    if let Some((r, p)) = rev.split_once(':') {
        let id = repo.rev(if r.is_empty() { "HEAD" } else { r })?;
        let t = repo.commit_tree(Some(id));
        let p = p.trim_start_matches("./");
        let _ = sh;
        return match t.get(p) {
            Some(e) => {
                io.write(&repo.read(&e.id).map(|x| x.1).unwrap_or_default());
                Ok(0)
            }
            None => Err(format!("fatal: path '{p}' does not exist in '{r}'")),
        };
    }
    let id = repo.rev(&rev)?;
    let c = repo.commit(&id).ok_or("fatal: not a commit")?;
    io.print(&medium(&id, &c));
    let parent = c.parents.first().copied();
    let a = side_from_map(repo, &repo.commit_tree(parent));
    let b = side_from_map(repo, &repo.commit_tree(Some(id)));
    io.print("\n");
    render_diff(&a, &b, &[], mode, io);
    Ok(0)
}

fn rev_parse(sh: &Shell, repo: &Repo, args: &[String], io: &Io) -> Result<i32, String> {
    let mut short_n: Option<usize> = None;
    let mut abbrev_ref = false;
    for x in args {
        match x.as_str() {
            "--short" => short_n = Some(7),
            x if x.starts_with("--short=") => short_n = x[8..].parse().ok(),
            "--abbrev-ref" => abbrev_ref = true,
            "--show-toplevel" => io.print(&format!("{}\n", repo.root)),
            "--is-inside-work-tree" => io.print("true\n"),
            "--git-dir" => io.print(&format!("{}/.git\n", repo.root.trim_end_matches('/'))),
            "--verify" | "-q" | "--quiet" => {}
            o if o.starts_with('-') => {
                io.eprint(&format!("error: unsupported option '{o}'\n"));
                return Ok(129);
            }
            r => {
                if abbrev_ref && r == "HEAD" {
                    match repo.head_ref() {
                        Some(b) => io.print(&format!("{}\n", b.trim_start_matches("refs/heads/"))),
                        None => io.print("HEAD\n"),
                    }
                    continue;
                }
                let id = repo.rev(r)?;
                let h = hex(&id);
                io.print(&format!("{}\n", &h[..short_n.unwrap_or(40).clamp(4, 40)]));
            }
        }
    }
    let _ = sh;
    Ok(0)
}

fn branch(repo: &Repo, args: &[String], io: &Io) -> Result<i32, String> {
    let names: Vec<&String> = args
        .iter()
        .filter(|x| !matches!(x.as_str(), "--list" | "-l"))
        .collect();
    if let Some(o) = names.iter().find(|x| x.starts_with('-')) {
        io.eprint(&format!("error: unsupported option '{o}'\n"));
        return Ok(129);
    }
    let current = repo
        .head_ref()
        .map(|r| r.trim_start_matches("refs/heads/").to_string());
    if names.is_empty() {
        for b in repo.branches() {
            let mark = if Some(&b) == current.as_ref() {
                "* "
            } else {
                "  "
            };
            io.print(&format!("{mark}{b}\n"));
        }
        return Ok(0);
    }
    let name = names[0];
    if repo.resolve_ref(&format!("refs/heads/{name}"), 0).is_some() {
        return Err(format!("fatal: a branch named '{name}' already exists"));
    }
    let at = match names.get(1) {
        Some(r) => repo.rev(r)?,
        None => repo.head().ok_or_else(|| {
            format!(
                "fatal: not a valid object name: '{}'",
                current.clone().unwrap_or_default()
            )
        })?,
    };
    let p = repo.git.join("refs/heads").join(name);
    if let Some(par) = p.parent() {
        std::fs::create_dir_all(par).map_err(|e| io_reason(&e))?;
    }
    std::fs::write(p, format!("{}\n", hex(&at))).map_err(|e| io_reason(&e))?;
    Ok(0)
}

fn checkout(sh: &Shell, repo: &Repo, args: &[String], io: &Io) -> Result<i32, String> {
    let mut create: Option<String> = None;
    let mut target: Option<String> = None;
    let mut paths = Vec::new();
    let mut after_dd = false;
    let mut quiet = false;
    let mut i = 0;
    while i < args.len() {
        let x = args[i].as_str();
        if after_dd {
            paths.push(repo.rel(sh, x)?);
        } else {
            match x {
                "-b" => {
                    i += 1;
                    create = args.get(i).cloned();
                }
                "-q" | "--quiet" => quiet = true,
                "--" => after_dd = true,
                o if o.starts_with('-') => {
                    io.eprint(&format!("error: unsupported option '{o}'\n"));
                    return Ok(129);
                }
                t => target = Some(t.to_string()),
            }
        }
        i += 1;
    }
    let mut index = repo.read_index()?;
    if !paths.is_empty() {
        let source: BTreeMap<String, Entry> = match &target {
            Some(t) => repo.commit_tree(Some(repo.rev(t)?)),
            None => index.clone(),
        };
        for p in paths {
            let prefix = format!("{p}/");
            let hits: Vec<(&String, &Entry)> = source
                .iter()
                .filter(|(k, _)| **k == p || k.starts_with(&prefix) || p.is_empty())
                .collect();
            if hits.is_empty() {
                return Err(format!(
                    "error: pathspec '{p}' did not match any file(s) known to git"
                ));
            }
            for (k, e) in hits {
                let data = repo.read(&e.id).map(|x| x.1).unwrap_or_default();
                let h = repo.host(sh, k);
                if let Some(par) = h.parent() {
                    let _ = std::fs::create_dir_all(par);
                }
                std::fs::write(&h, &data).map_err(|e| io_reason(&e))?;
                if target.is_some() {
                    index.insert(k.clone(), e.clone());
                }
            }
        }
        repo.write_index(&index)?;
        return Ok(0);
    }
    if let Some(name) = create {
        let at = match &target {
            Some(t) => Some(repo.rev(t)?),
            None => repo.head(),
        };
        if repo.resolve_ref(&format!("refs/heads/{name}"), 0).is_some() {
            return Err(format!("fatal: a branch named '{name}' already exists"));
        }
        if let Some(at) = at {
            if Some(at) != repo.head() {
                switch_tree(sh, repo, at, &mut index)?;
            }
            let p = repo.git.join("refs/heads").join(&name);
            if let Some(par) = p.parent() {
                std::fs::create_dir_all(par).map_err(|e| io_reason(&e))?;
            }
            std::fs::write(p, format!("{}\n", hex(&at))).map_err(|e| io_reason(&e))?;
        }
        std::fs::write(repo.git.join("HEAD"), format!("ref: refs/heads/{name}\n"))
            .map_err(|e| io_reason(&e))?;
        if !quiet {
            io.eprint(&format!("Switched to a new branch '{name}'\n"));
        }
        return Ok(0);
    }
    let t = target.ok_or("error: nothing to check out")?;
    let is_branch = repo.resolve_ref(&format!("refs/heads/{t}"), 0).is_some();
    let id = repo.rev(&t)?;
    let st = state(sh, repo)?;
    if (!st.staged.is_empty() || !st.unstaged.is_empty()) && Some(id) != repo.head() {
        {
            return Err("error: Your local changes would be overwritten by checkout.\nPlease commit your changes before you switch branches.".into());
        }
    }
    if Some(id) != repo.head() {
        switch_tree(sh, repo, id, &mut index)?;
    }
    let head = if is_branch {
        format!("ref: refs/heads/{t}\n")
    } else {
        format!("{}\n", hex(&id))
    };
    std::fs::write(repo.git.join("HEAD"), head).map_err(|e| io_reason(&e))?;
    if !quiet {
        if is_branch {
            io.eprint(&format!("Switched to branch '{t}'\n"));
        } else {
            io.eprint(&format!(
                "HEAD is now at {} {}\n",
                short(&id),
                repo.commit(&id).map(|c| c.subject()).unwrap_or_default()
            ));
        }
    }
    Ok(0)
}

/// Replaces the work tree's tracked files and the index with commit `to`'s tree.
fn switch_tree(
    sh: &Shell,
    repo: &Repo,
    to: Id,
    index: &mut BTreeMap<String, Entry>,
) -> Result<(), String> {
    let new = repo.commit_tree(Some(to));
    for k in index.keys() {
        if !new.contains_key(k) {
            let _ = std::fs::remove_file(repo.host(sh, k));
        }
    }
    for (k, e) in &new {
        let data = repo
            .read(&e.id)
            .map(|x| x.1)
            .ok_or("fatal: missing object")?;
        let h = repo.host(sh, k);
        if let Some(par) = h.parent() {
            let _ = std::fs::create_dir_all(par);
        }
        std::fs::write(&h, &data).map_err(|e| io_reason(&e))?;
    }
    *index = new;
    repo.write_index(index)
}

fn cat_file(repo: &Repo, args: &[String], io: &Io) -> Result<i32, String> {
    let (flag, obj) = match args {
        [f, o] => (f.as_str(), o.as_str()),
        _ => {
            io.eprint("usage: git cat-file (-t | -s | -p) <object>\n");
            return Ok(129);
        }
    };
    let id = repo.rev(obj).or_else(|_| {
        // A tree path `rev:path`.
        if let Some((r, p)) = obj.split_once(':') {
            let t = repo.commit_tree(Some(repo.rev(if r.is_empty() { "HEAD" } else { r })?));
            t.get(p)
                .map(|e| e.id)
                .ok_or_else(|| format!("fatal: path '{p}' does not exist"))
        } else {
            Err(format!("fatal: Not a valid object name {obj}"))
        }
    })?;
    let (kind, data) = repo
        .read(&id)
        .ok_or_else(|| format!("fatal: Not a valid object name {obj}"))?;
    match flag {
        "-t" => io.print(&format!("{kind}\n")),
        "-s" => io.print(&format!("{}\n", data.len())),
        "-e" => {}
        "-p" => {
            if kind == "tree" {
                let mut p = 0;
                while p < data.len() {
                    let sp = data[p..]
                        .iter()
                        .position(|&b| b == b' ')
                        .map(|x| x + p)
                        .ok_or("fatal: bad tree")?;
                    let nul = data[sp..]
                        .iter()
                        .position(|&b| b == 0)
                        .map(|x| x + sp)
                        .ok_or("fatal: bad tree")?;
                    let mode = s(&data[p..sp]);
                    let eid: Id = data
                        .get(nul + 1..nul + 21)
                        .ok_or("fatal: bad tree")?
                        .try_into()
                        .unwrap();
                    let t = if mode == "40000" { "tree" } else { "blob" };
                    io.print(&format!(
                        "{:0>6} {t} {}\t{}\n",
                        mode,
                        hex(&eid),
                        s(&data[sp + 1..nul])
                    ));
                    p = nul + 21;
                }
            } else {
                io.write(&data);
            }
        }
        o => {
            io.eprint(&format!("error: unsupported option '{o}'\n"));
            return Ok(129);
        }
    }
    Ok(0)
}

fn config(repo: &Repo, args: &[String], io: &Io) -> Result<i32, String> {
    let args: Vec<&String> = args
        .iter()
        .filter(|x| !matches!(x.as_str(), "--local"))
        .collect();
    if let Some(o) = args.iter().find(|x| x.starts_with('-')) {
        io.eprint(&format!(
            "error: unsupported option '{o}' (only repository-local user.name and user.email)\n"
        ));
        return Ok(129);
    }
    let key = match args.first() {
        Some(k) => k.as_str(),
        None => {
            io.eprint("usage: git config <key> [<value>]\n");
            return Ok(129);
        }
    };
    if !matches!(key, "user.name" | "user.email") {
        io.eprint(&format!(
            "error: only user.name and user.email can be set in the sandbox, not '{key}'\n"
        ));
        return Ok(1);
    }
    match args.get(1) {
        Some(v) => repo.config_set(key, v)?,
        None => match repo.config_get(key) {
            Some(v) => io.print(&format!("{v}\n")),
            None => return Ok(1),
        },
    }
    Ok(0)
}

fn hash_object(sh: &Shell, repo: &Repo, args: &[String], io: &Io) -> Result<i32, String> {
    let write = args.iter().any(|x| x == "-w");
    for f in args.iter().filter(|x| !x.starts_with('-')) {
        let d = super::read_file(sh, f).map_err(|e| format!("fatal: could not open '{f}': {e}"))?;
        let id = if write {
            repo.write("blob", &d)?
        } else {
            let mut raw = format!("blob {}\0", d.len()).into_bytes();
            raw.extend_from_slice(&d);
            sha1(&raw)
        };
        io.print(&format!("{}\n", hex(&id)));
    }
    Ok(0)
}
