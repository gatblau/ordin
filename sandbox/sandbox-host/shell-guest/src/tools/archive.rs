//! Archive commands (SG-G2-2, SG-G2-4): `tar` (ustar, optional gzip), `gzip`/`gunzip`/
//! `zcat`, `zip`/`unzip` (stored and deflate entries). Extraction refuses absolute names,
//! `..` segments and link entries (SG-ERR-9).

use super::deflate::{crc32, deflate, gzip_compress, gzip_decompress, inflate};
use super::{civil, opts, read_file, s};
use crate::exec::{io_reason, Io, Shell};

const NO_LIMIT: usize = usize::MAX;

/// True when an archive entry name would leave the destination folder.
fn unsafe_name(name: &str) -> bool {
    name.starts_with('/') || name.split(['/', '\\']).any(|seg| seg == "..") || name.contains('\0')
}

fn join(base: &str, name: &str) -> String {
    if base.is_empty() || base == "." {
        name.to_string()
    } else {
        format!("{}/{name}", base.trim_end_matches('/'))
    }
}

fn mtime_of(sh: &Shell, p: &str) -> i64 {
    std::fs::metadata(sh.path(p))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Collects `(archive name, is_dir)` for a path and, recursively, its contents.
fn collect(
    sh: &Shell,
    base: &str,
    name: &str,
    out: &mut Vec<(String, bool)>,
) -> Result<(), String> {
    let full = join(base, name);
    let host = sh.path(&full);
    let m = std::fs::symlink_metadata(&host).map_err(|e| format!("{name}: {}", io_reason(&e)))?;
    if m.is_symlink() {
        return Ok(());
    }
    if m.is_dir() {
        out.push((format!("{}/", name.trim_end_matches('/')), true));
        let mut names: Vec<String> = std::fs::read_dir(&host)
            .map_err(|e| format!("{name}: {}", io_reason(&e)))?
            .filter_map(|e| e.ok())
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        names.sort();
        for n in names {
            collect(
                sh,
                base,
                &format!("{}/{n}", name.trim_end_matches('/')),
                out,
            )?;
        }
    } else {
        out.push((name.to_string(), false));
    }
    Ok(())
}

// ---- tar -------------------------------------------------------------------------------

fn octal(v: u64, width: usize) -> Vec<u8> {
    let s = format!("{:0w$o}\0", v, w = width - 1);
    s.into_bytes()
}

pub(crate) fn tar_header(
    name: &str,
    size: u64,
    mtime: i64,
    dir: bool,
) -> Result<[u8; 512], String> {
    let mut h = [0u8; 512];
    let (prefix, base) = if name.len() <= 100 {
        ("", name)
    } else {
        // Split at a `/` so the prefix is at most 155 and the name at most 100 bytes.
        let cut = name[..name.len().min(156)]
            .rfind('/')
            .filter(|&i| name.len() - i - 1 <= 100)
            .ok_or_else(|| format!("{name}: file name is too long"))?;
        (&name[..cut], &name[cut + 1..])
    };
    h[..base.len()].copy_from_slice(base.as_bytes());
    h[100..108].copy_from_slice(&octal(if dir { 0o755 } else { 0o644 }, 8));
    h[108..116].copy_from_slice(&octal(0, 8));
    h[116..124].copy_from_slice(&octal(0, 8));
    h[124..136].copy_from_slice(&octal(size, 12));
    h[136..148].copy_from_slice(&octal(mtime.max(0) as u64, 12));
    h[156] = if dir { b'5' } else { b'0' };
    h[257..263].copy_from_slice(b"ustar\0");
    h[263..265].copy_from_slice(b"00");
    h[265..272].copy_from_slice(b"sandbox");
    h[297..304].copy_from_slice(b"sandbox");
    h[345..345 + prefix.len()].copy_from_slice(prefix.as_bytes());
    h[148..156].copy_from_slice(b"        ");
    let sum: u32 = h.iter().map(|&b| b as u32).sum();
    h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    Ok(h)
}

fn field_str(b: &[u8]) -> String {
    let end = b.iter().position(|&x| x == 0).unwrap_or(b.len());
    s(&b[..end])
}

fn parse_octal(b: &[u8]) -> u64 {
    let t = field_str(b);
    u64::from_str_radix(t.trim().trim_end_matches('\0'), 8).unwrap_or(0)
}

struct TarEntry {
    name: String,
    kind: u8,
    data: Vec<u8>,
    mtime: i64,
}

fn tar_read(d: &[u8]) -> Result<Vec<TarEntry>, String> {
    let mut out = Vec::new();
    let mut p = 0;
    let mut long_name: Option<String> = None;
    while p + 512 <= d.len() {
        let h = &d[p..p + 512];
        if h.iter().all(|&b| b == 0) {
            break;
        }
        let stored: u32 = parse_octal(&h[148..156]) as u32;
        let mut sum: u32 = h.iter().map(|&b| b as u32).sum();
        sum = sum - h[148..156].iter().map(|&b| b as u32).sum::<u32>() + 8 * 32;
        if sum != stored {
            return Err("this does not look like a tar archive".into());
        }
        let size = parse_octal(&h[124..136]) as usize;
        let kind = h[156];
        let data_start = p + 512;
        let data = d
            .get(data_start..data_start + size)
            .ok_or("unexpected end of archive")?
            .to_vec();
        p = data_start + size.div_ceil(512) * 512;
        let mut name = field_str(&h[0..100]);
        let prefix = field_str(&h[345..500]);
        if &h[257..262] == b"ustar" && !prefix.is_empty() {
            name = format!("{prefix}/{name}");
        }
        match kind {
            b'L' => {
                long_name = Some(field_str(&data));
                continue;
            }
            b'x' => {
                // pax: take `path=`.
                let t = s(&data);
                for rec in t.lines() {
                    if let Some(i) = rec.find(" path=") {
                        long_name = Some(rec[i + 6..].to_string());
                    }
                }
                continue;
            }
            b'g' => continue,
            _ => {}
        }
        if let Some(l) = long_name.take() {
            name = l;
        }
        out.push(TarEntry {
            name,
            kind,
            data,
            mtime: parse_octal(&h[136..148]) as i64,
        });
    }
    Ok(out)
}

pub fn tar(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    // Old style `tar czf x.tgz d`: the first argument is a bundle of letters.
    let mut args: Vec<String> = a[1..].to_vec();
    if let Some(first) = args.first().cloned() {
        if !first.starts_with('-') && first.chars().all(|c| "cxtzvfCpo".contains(c)) {
            args[0] = format!("-{first}");
        }
    }
    let p = match opts(
        io,
        "tar",
        &args,
        "cxtzvf:C:po",
        &[
            ("create", 'c'),
            ("extract", 'x'),
            ("list", 't'),
            ("gzip", 'z'),
            ("file", 'f'),
            ("directory", 'C'),
        ],
        false,
    ) {
        Some(p) => p,
        None => return 2,
    };
    let base = p.val('C').unwrap_or(".").to_string();
    let file = p.val('f').map(str::to_string);
    let verbose = p.has('v');
    if p.has('c') {
        let mut entries = Vec::new();
        for n in &p.args {
            if unsafe_name(n) && !n.starts_with('/') {
                io.eprint(&format!("tar: refusing entry {n}\n"));
                return 2;
            }
            if let Err(e) = collect(sh, &base, n.trim_start_matches("./"), &mut entries) {
                io.eprint(&format!("tar: {e}\n"));
                return 2;
            }
        }
        let mut out = Vec::new();
        for (name, dir) in entries {
            let full = join(&base, name.trim_end_matches('/'));
            let data = if dir {
                Vec::new()
            } else {
                match read_file(sh, &full) {
                    Ok(d) => d,
                    Err(e) => {
                        io.eprint(&format!("tar: {name}: {e}\n"));
                        return 2;
                    }
                }
            };
            let h = match tar_header(&name, data.len() as u64, mtime_of(sh, &full), dir) {
                Ok(h) => h,
                Err(e) => {
                    io.eprint(&format!("tar: {e}\n"));
                    return 2;
                }
            };
            if verbose {
                io.eprint(&format!("{name}\n"));
            }
            out.extend_from_slice(&h);
            out.extend_from_slice(&data);
            out.resize(out.len().div_ceil(512) * 512, 0);
        }
        out.resize(out.len() + 1024, 0);
        out.resize(out.len().div_ceil(10240) * 10240, 0);
        let out = if p.has('z') {
            gzip_compress(&out, 6)
        } else {
            out
        };
        match file.as_deref() {
            None | Some("-") => io.write(&out),
            Some(f) => {
                if let Err(e) = super::write_file(sh, f, &out) {
                    io.eprint(&format!("tar: {f}: {e}\n"));
                    return 2;
                }
            }
        }
        return 0;
    }
    if !(p.has('x') || p.has('t')) {
        io.eprint("tar: you must specify one of -c, -x, -t\n");
        return 2;
    }
    let raw = match file.as_deref() {
        None | Some("-") => io.read_all(),
        Some(f) => match read_file(sh, f) {
            Ok(d) => d,
            Err(e) => {
                io.eprint(&format!("tar: {f}: Cannot open: {e}\n"));
                return 2;
            }
        },
    };
    let raw = if raw.starts_with(&[0x1f, 0x8b]) {
        match gzip_decompress(&raw, NO_LIMIT) {
            Ok(d) => d,
            Err(e) => {
                io.eprint(&format!("tar: {e}\n"));
                return 2;
            }
        }
    } else {
        raw
    };
    let entries = match tar_read(&raw) {
        Ok(e) => e,
        Err(e) => {
            io.eprint(&format!("tar: {e}\n"));
            return 2;
        }
    };
    let only: Vec<String> = p
        .args
        .iter()
        .map(|x| x.trim_end_matches('/').to_string())
        .collect();
    let wanted = |n: &str| {
        only.is_empty()
            || only
                .iter()
                .any(|o| n == o || n.starts_with(&format!("{o}/")))
    };
    for e in entries {
        let name = e.name.trim_end_matches('/').to_string();
        if !wanted(&name) {
            continue;
        }
        if p.has('t') {
            if verbose {
                let (y, mo, d, h, mi, _) = civil(e.mtime);
                let kind = if e.kind == b'5' { 'd' } else { '-' };
                io.print(&format!("{kind}rw-r--r-- sandbox/sandbox {:>8} {y:04}-{mo:02}-{d:02} {h:02}:{mi:02} {}\n", e.data.len(), e.name));
            } else {
                io.print(&format!("{}\n", e.name));
            }
            continue;
        }
        if unsafe_name(&e.name) || !matches!(e.kind, b'0' | 0 | b'5' | b'7') {
            io.eprint(&format!("tar: refusing entry {}\n", e.name));
            return 2;
        }
        let dest = join(&base, &name);
        let host = sh.path(&dest);
        if verbose {
            io.print(&format!("{}\n", e.name));
        }
        let r = if e.kind == b'5' {
            std::fs::create_dir_all(&host)
        } else {
            if let Some(par) = host.parent() {
                let _ = std::fs::create_dir_all(par);
            }
            std::fs::write(&host, &e.data)
        };
        if let Err(err) = r {
            io.eprint(&format!("tar: {name}: Cannot open: {}\n", io_reason(&err)));
            return 2;
        }
    }
    0
}

// ---- gzip ------------------------------------------------------------------------------

fn gzip_main(
    sh: &mut Shell,
    args: &[String],
    io: &Io,
    cmd: &str,
    force_d: bool,
    force_c: bool,
) -> i32 {
    let p = match opts(
        io,
        cmd,
        args,
        "cdkfq123456789n",
        &[
            ("stdout", 'c'),
            ("decompress", 'd'),
            ("keep", 'k'),
            ("force", 'f'),
        ],
        false,
    ) {
        Some(p) => p,
        None => return 2,
    };
    let level = (1..=9u32)
        .rev()
        .find(|l| p.has(char::from_digit(*l, 10).unwrap()))
        .unwrap_or(6);
    let dec = force_d || p.has('d');
    let to_out = force_c || p.has('c');
    let work = |data: &[u8]| -> Result<Vec<u8>, String> {
        if dec {
            gzip_decompress(data, NO_LIMIT)
        } else {
            Ok(gzip_compress(data, level))
        }
    };
    if p.args.is_empty() {
        match work(&io.read_all()) {
            Ok(o) => io.write(&o),
            Err(e) => {
                io.eprint(&format!("{cmd}: stdin: {e}\n"));
                return 1;
            }
        }
        return 0;
    }
    let mut st = 0;
    for f in &p.args {
        let data = match read_file(sh, f) {
            Ok(d) => d,
            Err(e) => {
                io.eprint(&format!("{cmd}: {f}: {e}\n"));
                st = 1;
                continue;
            }
        };
        let out = match work(&data) {
            Ok(o) => o,
            Err(e) => {
                io.eprint(&format!("{cmd}: {f}: {e}\n"));
                st = 1;
                continue;
            }
        };
        if to_out {
            io.write(&out);
            continue;
        }
        let target = if dec {
            match f
                .strip_suffix(".gz")
                .or_else(|| f.strip_suffix(".tgz").map(|_| ""))
                .filter(|t| !t.is_empty())
            {
                Some(t) => t.to_string(),
                None if f.ends_with(".tgz") => format!("{}.tar", &f[..f.len() - 4]),
                None => {
                    io.eprint(&format!("{cmd}: {f}: unknown suffix -- ignored\n"));
                    st = 1;
                    continue;
                }
            }
        } else {
            format!("{f}.gz")
        };
        if sh.path(&target).exists() && !p.has('f') {
            io.eprint(&format!("{cmd}: {target} already exists\n"));
            st = 1;
            continue;
        }
        if let Err(e) = super::write_file(sh, &target, &out) {
            io.eprint(&format!("{cmd}: {target}: {e}\n"));
            st = 1;
            continue;
        }
        if !p.has('k') {
            let _ = std::fs::remove_file(sh.path(f));
        }
    }
    st
}

pub fn gzip(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    gzip_main(sh, &a[1..], io, "gzip", false, false)
}

pub fn gunzip(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    gzip_main(sh, &a[1..], io, "gunzip", true, false)
}

pub fn zcat(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    gzip_main(sh, &a[1..], io, "zcat", true, true)
}

// ---- zip -------------------------------------------------------------------------------

struct ZipEntry {
    name: String,
    method: u16,
    crc: u32,
    comp: Vec<u8>,
    size: u32,
    time: u16,
    date: u16,
}

fn dos_time(secs: i64) -> (u16, u16) {
    let (y, mo, d, h, mi, sec) = civil(secs);
    let y = (y.clamp(1980, 2107) - 1980) as u16;
    (
        (h as u16) << 11 | (mi as u16) << 5 | (sec as u16 / 2),
        y << 9 | (mo as u16) << 5 | d as u16,
    )
}

fn u16le(d: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*d.get(i)?, *d.get(i + 1)?]))
}
fn u32le(d: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes([
        *d.get(i)?,
        *d.get(i + 1)?,
        *d.get(i + 2)?,
        *d.get(i + 3)?,
    ]))
}

/// Reads a zip archive's entries from its central directory.
fn zip_read(d: &[u8]) -> Result<Vec<ZipEntry>, String> {
    let bad = || "not a zip archive".to_string();
    let eocd = (0..d.len().saturating_sub(21))
        .rev()
        .find(|&i| d[i..].starts_with(b"PK\x05\x06"))
        .ok_or_else(bad)?;
    let count = u16le(d, eocd + 10).ok_or_else(bad)? as usize;
    let mut cd = u32le(d, eocd + 16).ok_or_else(bad)? as usize;
    let mut out = Vec::new();
    for _ in 0..count {
        if !d.get(cd..).is_some_and(|x| x.starts_with(b"PK\x01\x02")) {
            return Err(bad());
        }
        let method = u16le(d, cd + 10).ok_or_else(bad)?;
        let time = u16le(d, cd + 12).ok_or_else(bad)?;
        let date = u16le(d, cd + 14).ok_or_else(bad)?;
        let crc = u32le(d, cd + 16).ok_or_else(bad)?;
        let csize = u32le(d, cd + 20).ok_or_else(bad)? as usize;
        let size = u32le(d, cd + 24).ok_or_else(bad)?;
        let nlen = u16le(d, cd + 28).ok_or_else(bad)? as usize;
        let xlen = u16le(d, cd + 30).ok_or_else(bad)? as usize;
        let clen = u16le(d, cd + 32).ok_or_else(bad)? as usize;
        let local = u32le(d, cd + 42).ok_or_else(bad)? as usize;
        let name = s(d.get(cd + 46..cd + 46 + nlen).ok_or_else(bad)?);
        cd += 46 + nlen + xlen + clen;
        if !d.get(local..).is_some_and(|x| x.starts_with(b"PK\x03\x04")) {
            return Err(bad());
        }
        let lnlen = u16le(d, local + 26).ok_or_else(bad)? as usize;
        let lxlen = u16le(d, local + 28).ok_or_else(bad)? as usize;
        let start = local + 30 + lnlen + lxlen;
        let comp = d.get(start..start + csize).ok_or_else(bad)?.to_vec();
        out.push(ZipEntry {
            name,
            method,
            crc,
            comp,
            size,
            time,
            date,
        });
    }
    Ok(out)
}

fn zip_write(entries: &[ZipEntry]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for e in entries {
        let off = out.len() as u32;
        let mut h = Vec::new();
        h.extend_from_slice(b"PK\x03\x04");
        h.extend_from_slice(&20u16.to_le_bytes());
        h.extend_from_slice(&0u16.to_le_bytes());
        h.extend_from_slice(&e.method.to_le_bytes());
        h.extend_from_slice(&e.time.to_le_bytes());
        h.extend_from_slice(&e.date.to_le_bytes());
        h.extend_from_slice(&e.crc.to_le_bytes());
        h.extend_from_slice(&(e.comp.len() as u32).to_le_bytes());
        h.extend_from_slice(&e.size.to_le_bytes());
        h.extend_from_slice(&(e.name.len() as u16).to_le_bytes());
        h.extend_from_slice(&0u16.to_le_bytes());
        h.extend_from_slice(e.name.as_bytes());
        out.extend_from_slice(&h);
        out.extend_from_slice(&e.comp);
        let mut c = Vec::new();
        c.extend_from_slice(b"PK\x01\x02");
        c.extend_from_slice(&0x031eu16.to_le_bytes());
        c.extend_from_slice(&20u16.to_le_bytes());
        c.extend_from_slice(&0u16.to_le_bytes());
        c.extend_from_slice(&e.method.to_le_bytes());
        c.extend_from_slice(&e.time.to_le_bytes());
        c.extend_from_slice(&e.date.to_le_bytes());
        c.extend_from_slice(&e.crc.to_le_bytes());
        c.extend_from_slice(&(e.comp.len() as u32).to_le_bytes());
        c.extend_from_slice(&e.size.to_le_bytes());
        c.extend_from_slice(&(e.name.len() as u16).to_le_bytes());
        c.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0]);
        let attr: u32 = if e.name.ends_with('/') {
            (0o40755 << 16) | 0x10
        } else {
            0o100644 << 16
        };
        c.extend_from_slice(&attr.to_le_bytes());
        c.extend_from_slice(&off.to_le_bytes());
        c.extend_from_slice(e.name.as_bytes());
        central.extend_from_slice(&c);
    }
    let cd_off = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(b"PK\x05\x06");
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd_off.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

pub fn zip(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(
        io,
        "zip",
        &a[1..],
        "rqj0123456789",
        &[("recurse-paths", 'r'), ("quiet", 'q'), ("junk-paths", 'j')],
        false,
    ) {
        Some(p) => p,
        None => return 2,
    };
    if p.args.len() < 2 {
        io.eprint("zip: nothing to do\n");
        return 12;
    }
    let archive = if p.args[0].contains('.') {
        p.args[0].clone()
    } else {
        format!("{}.zip", p.args[0])
    };
    let mut entries = match read_file(sh, &archive) {
        Ok(d) => match zip_read(&d) {
            Ok(e) => e,
            Err(e) => {
                io.eprint(&format!("zip: {archive}: {e}\n"));
                return 3;
            }
        },
        Err(_) => Vec::new(),
    };
    let stored = p.has('0');
    let mut names = Vec::new();
    for n in &p.args[1..] {
        if p.has('r') {
            if let Err(e) = collect(sh, ".", n.trim_start_matches("./"), &mut names) {
                io.eprint(&format!("zip: {e}\n"));
                return 18;
            }
        } else {
            let is_dir = sh.path(n).is_dir();
            names.push((
                if is_dir {
                    format!("{}/", n.trim_end_matches('/'))
                } else {
                    n.clone()
                },
                is_dir,
            ));
        }
    }
    for (name, dir) in names {
        if dir && p.has('j') {
            continue;
        }
        let stored_name = if p.has('j') {
            name.rsplit('/').next().unwrap_or(&name).to_string()
        } else {
            name.trim_start_matches("./").to_string()
        };
        let data = if dir {
            Vec::new()
        } else {
            match read_file(sh, &name) {
                Ok(d) => d,
                Err(e) => {
                    io.eprint(&format!("zip: {name}: {e}\n"));
                    return 18;
                }
            }
        };
        let def = if stored || dir {
            Vec::new()
        } else {
            deflate(&data, 6)
        };
        let (method, comp) = if !stored && !dir && def.len() < data.len() {
            (8u16, def)
        } else {
            (0u16, data.clone())
        };
        let (time, date) = dos_time(mtime_of(sh, &name));
        if !p.has('q') {
            let how = if method == 8 {
                format!("deflated {}%", 100 - comp.len() * 100 / data.len().max(1))
            } else {
                "stored 0%".to_string()
            };
            io.print(&format!("  adding: {stored_name} ({how})\n"));
        }
        let e = ZipEntry {
            name: stored_name.clone(),
            method,
            crc: crc32(&data),
            comp,
            size: data.len() as u32,
            time,
            date,
        };
        match entries.iter_mut().find(|x| x.name == stored_name) {
            Some(x) => *x = e,
            None => entries.push(e),
        }
    }
    if let Err(e) = super::write_file(sh, &archive, &zip_write(&entries)) {
        io.eprint(&format!("zip: {archive}: {e}\n"));
        return 15;
    }
    0
}

pub fn unzip(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(io, "unzip", &a[1..], "oqld:n", &[], false) {
        Some(p) => p,
        None => return 2,
    };
    let archive = match p.args.first() {
        Some(x) => x.clone(),
        None => {
            io.eprint("unzip: missing archive\n");
            return 10;
        }
    };
    let data = match read_file(sh, &archive) {
        Ok(d) => d,
        Err(e) => {
            io.eprint(&format!("unzip: cannot find or open {archive}: {e}\n"));
            return 9;
        }
    };
    let entries = match zip_read(&data) {
        Ok(e) => e,
        Err(e) => {
            io.eprint(&format!("unzip: {archive}: {e}\n"));
            return 9;
        }
    };
    let only: Vec<&String> = p.args[1..].iter().collect();
    let base = p.val('d').unwrap_or(".").to_string();
    if p.has('l') {
        io.print(&format!("Archive:  {archive}\n  Length      Date    Time    Name\n---------  ---------- -----   ----\n"));
        let mut tot = 0u64;
        for e in &entries {
            let (d, t) = (e.date, e.time);
            io.print(&format!(
                "{:>9}  {:02}-{:02}-{:04} {:02}:{:02}   {}\n",
                e.size,
                (d >> 5) & 15,
                d & 31,
                (d >> 9) + 1980,
                t >> 11,
                (t >> 5) & 63,
                e.name
            ));
            tot += e.size as u64;
        }
        io.print(&format!(
            "---------                     -------\n{:>9}                     {} file{}\n",
            tot,
            entries.len(),
            if entries.len() == 1 { "" } else { "s" }
        ));
        return 0;
    }
    if !p.has('q') {
        io.print(&format!("Archive:  {archive}\n"));
    }
    let mut st = 0;
    for e in &entries {
        if !only.is_empty() && !only.iter().any(|o| **o == e.name) {
            continue;
        }
        if unsafe_name(&e.name) {
            io.eprint(&format!("unzip: refusing entry {}\n", e.name));
            return 2;
        }
        let dest = join(&base, e.name.trim_end_matches('/'));
        let host = sh.path(&dest);
        if e.name.ends_with('/') {
            if !p.has('q') {
                io.print(&format!("   creating: {}\n", e.name));
            }
            let _ = std::fs::create_dir_all(&host);
            continue;
        }
        let content = match e.method {
            0 => e.comp.clone(),
            8 => match inflate(&e.comp, NO_LIMIT) {
                Ok((d, _)) => d,
                Err(err) => {
                    io.eprint(&format!("unzip: {}: {err}\n", e.name));
                    st = 2;
                    continue;
                }
            },
            m => {
                io.eprint(&format!(
                    "unzip: {}: unsupported compression method {m}\n",
                    e.name
                ));
                st = 2;
                continue;
            }
        };
        if crc32(&content) != e.crc {
            io.eprint(&format!("unzip: {}: bad CRC\n", e.name));
            st = 2;
            continue;
        }
        if host.exists() && !p.has('o') {
            io.eprint(&format!(
                "unzip: {} exists; not replaced (use -o)\n",
                e.name
            ));
            st = 1;
            continue;
        }
        if let Some(par) = host.parent() {
            let _ = std::fs::create_dir_all(par);
        }
        if !p.has('q') {
            io.print(&format!("  inflating: {}\n", e.name));
        }
        if let Err(err) = std::fs::write(&host, &content) {
            io.eprint(&format!("unzip: {}: {}\n", e.name, io_reason(&err)));
            st = 2;
        }
    }
    st
}
