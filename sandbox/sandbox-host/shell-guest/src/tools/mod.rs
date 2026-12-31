//! The toolbox (G2, G3, G4): every command the guest offers besides its builtins. Each is a
//! function in this crate; no program can be started (SG-AS-5, SG-X-2).

pub mod archive;
pub mod awk;
pub mod curl;
pub mod deflate;
pub mod diff;
pub mod files;
pub mod git;
pub mod sed;
pub mod sha1;
pub mod text;

use crate::exec::{io_reason, Io, Shell};

pub type Tool = fn(&mut Shell, &[String], &Io) -> i32;

/// SG-G2-1: the exact command list.
pub fn lookup(name: &str) -> Option<Tool> {
    Some(match name {
        "cat" => text::cat,
        "head" => text::head,
        "tail" => text::tail,
        "grep" => text::grep,
        "egrep" => text::egrep,
        "fgrep" => text::fgrep,
        "sed" => sed::sed,
        "sort" => text::sort,
        "uniq" => text::uniq,
        "cut" => text::cut,
        "tr" => text::tr,
        "wc" => text::wc,
        "awk" => awk::awk,
        "tar" => archive::tar,
        "gzip" => archive::gzip,
        "gunzip" => archive::gunzip,
        "zcat" => archive::zcat,
        "zip" => archive::zip,
        "unzip" => archive::unzip,
        "ls" => files::ls,
        "mkdir" => files::mkdir,
        "rm" => files::rm,
        "rmdir" => files::rmdir,
        "cp" => files::cp,
        "mv" => files::mv,
        "touch" => files::touch,
        "find" => files::find,
        "stat" => files::stat,
        "basename" => text::basename,
        "dirname" => text::dirname,
        "realpath" => text::realpath,
        "seq" => text::seq,
        "tee" => text::tee,
        "xargs" => text::xargs,
        "rev" => text::rev,
        "nl" => text::nl,
        "paste" => text::paste,
        "base64" => text::base64,
        "sleep" => text::sleep,
        "env" => text::env,
        "printenv" => text::printenv,
        "yes" => text::yes,
        "diff" => diff::diff,
        "git" => git::git,
        "curl" => curl::curl,
        _ => return None,
    })
}

/// Parsed command-line options.
pub struct Parsed {
    pub flags: Vec<(char, Option<String>)>,
    pub args: Vec<String>,
}

impl Parsed {
    pub fn has(&self, c: char) -> bool {
        self.flags.iter().any(|(f, _)| *f == c)
    }
    pub fn val(&self, c: char) -> Option<&str> {
        self.flags
            .iter()
            .rev()
            .find(|(f, _)| *f == c)
            .and_then(|(_, v)| v.as_deref())
    }
    pub fn vals(&self, c: char) -> Vec<String> {
        self.flags
            .iter()
            .filter(|(f, _)| *f == c)
            .filter_map(|(_, v)| v.clone())
            .collect()
    }
}

/// A small getopt: `spec` lists flag letters, a letter followed by `:` takes a value.
/// `longs` maps `--name` (or `--name=value`) to a letter. A lone `-NUM` becomes `('#', NUM)`
/// when `numeric` is set (head, tail). Unknown options are SG-ERR-8.
pub fn getopt(
    args: &[String],
    spec: &str,
    longs: &[(&str, char)],
    numeric: bool,
) -> Result<Parsed, String> {
    let takes = |c: char| {
        spec.find(c)
            .map(|i| spec[i + c.len_utf8()..].starts_with(':'))
    };
    let mut flags = Vec::new();
    let mut rest = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--" {
            rest.extend(args[i + 1..].iter().cloned());
            break;
        }
        if let Some(long) = a.strip_prefix("--") {
            let (name, val) = match long.split_once('=') {
                Some((n, v)) => (n, Some(v.to_string())),
                None => (long, None),
            };
            let c = match longs.iter().find(|(n, _)| *n == name) {
                Some((_, c)) => *c,
                None => return Err(format!("--{name}")),
            };
            let val = if takes(c) == Some(true) && val.is_none() {
                i += 1;
                Some(args.get(i).cloned().ok_or(format!("--{name}"))?)
            } else {
                val
            };
            flags.push((c, val));
            i += 1;
            continue;
        }
        if a.len() > 1 && a.starts_with('-') {
            let body = &a[1..];
            if numeric && body.chars().all(|c| c.is_ascii_digit()) {
                flags.push(('#', Some(body.to_string())));
                i += 1;
                continue;
            }
            let chars: Vec<char> = body.chars().collect();
            let mut j = 0;
            while j < chars.len() {
                let c = chars[j];
                match takes(c) {
                    None => return Err(format!("-{c}")),
                    Some(false) => flags.push((c, None)),
                    Some(true) => {
                        let rest_s: String = chars[j + 1..].iter().collect();
                        let v = if !rest_s.is_empty() {
                            rest_s
                        } else {
                            i += 1;
                            args.get(i).cloned().ok_or(format!("-{c}"))?
                        };
                        flags.push((c, Some(v)));
                        break;
                    }
                }
                j += 1;
            }
            i += 1;
            continue;
        }
        rest.push(a.clone());
        i += 1;
    }
    Ok(Parsed { flags, args: rest })
}

/// Parses options or reports SG-ERR-8; `None` means the caller returns 2.
pub fn opts(
    io: &Io,
    cmd: &str,
    args: &[String],
    spec: &str,
    longs: &[(&str, char)],
    numeric: bool,
) -> Option<Parsed> {
    match getopt(args, spec, longs, numeric) {
        Ok(p) => Some(p),
        Err(o) => {
            io.eprint(&format!("{cmd}: unsupported option {o}\n"));
            None
        }
    }
}

/// The contents of each named input (`-` or none = standard input).
pub fn inputs(sh: &Shell, io: &Io, cmd: &str, files: &[String]) -> (Vec<(String, Vec<u8>)>, bool) {
    let mut out = Vec::new();
    let mut failed = false;
    if files.is_empty() {
        out.push(("-".to_string(), io.read_all()));
        return (out, false);
    }
    for f in files {
        if f == "-" {
            out.push((f.clone(), io.read_all()));
            continue;
        }
        match read_file(sh, f) {
            Ok(d) => out.push((f.clone(), d)),
            Err(e) => {
                io.eprint(&format!("{cmd}: {f}: {e}\n"));
                failed = true;
            }
        }
    }
    (out, failed)
}

pub fn read_file(sh: &Shell, f: &str) -> Result<Vec<u8>, String> {
    let p = sh.path(f);
    if p.is_dir() {
        return Err("Is a directory".into());
    }
    std::fs::read(p).map_err(|e| io_reason(&e))
}

pub fn write_file(sh: &Shell, f: &str, data: &[u8]) -> Result<(), String> {
    std::fs::write(sh.path(f), data).map_err(|e| io_reason(&e))
}

/// Splits into lines without their `\n`; a final line without `\n` is kept.
pub fn lines(data: &[u8]) -> Vec<&[u8]> {
    if data.is_empty() {
        return Vec::new();
    }
    let mut v: Vec<&[u8]> = data.split(|&b| b == b'\n').collect();
    if data.ends_with(b"\n") {
        v.pop();
    }
    v
}

pub fn s(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// Days-from-civil inverse: (year, month, day, hour, minute, second) of a Unix time.
pub fn civil(secs: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (
        if m <= 2 { y + 1 } else { y },
        m,
        d,
        (rem / 3600) as u32,
        (rem % 3600 / 60) as u32,
        (rem % 60) as u32,
    )
}

pub const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Seconds since the Unix epoch from the WASI real-time clock, or 0 (SG-G3-4).
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
