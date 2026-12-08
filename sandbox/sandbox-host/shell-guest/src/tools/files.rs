//! File commands of the toolbox (SG-G2-1, SG-G2-2, SG-G2-3). Every path goes through the
//! shell's resolution, so only the run's `/work` folder can be reached.

use super::{civil, opts, MONTHS};
use crate::exec::{io_reason, Io, Shell};
use std::path::Path;

fn mode_string(m: &std::fs::Metadata) -> String {
    if m.is_dir() {
        "drwxr-xr-x".into()
    } else {
        "-rw-r--r--".into()
    }
}

fn mtime(m: &std::fs::Metadata) -> i64 {
    m.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn long_line(m: &std::fs::Metadata, name: &str) -> String {
    let (_, mo, d, h, mi, _) = civil(mtime(m));
    format!(
        "{} 1 sandbox sandbox {:>8} {} {:>2} {:02}:{:02} {}",
        mode_string(m),
        m.len(),
        MONTHS[(mo as usize).saturating_sub(1).min(11)],
        d,
        h,
        mi,
        name
    )
}

fn list_dir(sh: &Shell, logical: &str, all: bool) -> Result<Vec<String>, String> {
    let rd = std::fs::read_dir(sh.host(logical)).map_err(|e| io_reason(&e))?;
    let mut v: Vec<String> = rd
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| all || !n.starts_with('.'))
        .collect();
    v.sort();
    Ok(v)
}

pub fn ls(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(
        io,
        "ls",
        &a[1..],
        "la1RAdh",
        &[("all", 'a'), ("recursive", 'R')],
        false,
    ) {
        Some(p) => p,
        None => return 2,
    };
    let all = p.has('a') || p.has('A');
    let long = p.has('l');
    let mut targets = p.args.clone();
    if targets.is_empty() {
        targets.push(".".into());
    }
    let mut st = 0;
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    for t in &targets {
        let logical = sh.resolve(t);
        match std::fs::metadata(sh.host(&logical)) {
            Ok(m) if m.is_dir() && !p.has('d') => dirs.push((t.clone(), logical)),
            Ok(m) => files.push((t.clone(), m)),
            Err(e) => {
                io.eprint(&format!("ls: cannot access '{t}': {}\n", io_reason(&e)));
                st = 2;
            }
        }
    }
    for (t, m) in &files {
        if long {
            io.print(&format!("{}\n", long_line(m, t)));
        } else {
            io.print(&format!("{t}\n"));
        }
    }
    let header = targets.len() > 1 || p.has('R');
    let mut queue = dirs;
    let mut first = files.is_empty();
    while !queue.is_empty() {
        let (shown, logical) = queue.remove(0);
        if header {
            if !first {
                io.print("\n");
            }
            io.print(&format!("{shown}:\n"));
        }
        first = false;
        let names = match list_dir(sh, &logical, all) {
            Ok(n) => n,
            Err(e) => {
                io.eprint(&format!("ls: cannot open directory '{shown}': {e}\n"));
                st = 2;
                continue;
            }
        };
        let mut sub = Vec::new();
        for n in names {
            let l = format!("{}/{n}", logical.trim_end_matches('/'));
            let m = std::fs::metadata(sh.host(&l));
            if long {
                if let Ok(m) = &m {
                    io.print(&format!("{}\n", long_line(m, &n)));
                }
            } else {
                io.print(&format!("{n}\n"));
            }
            if p.has('R') && m.map(|m| m.is_dir()).unwrap_or(false) {
                let s = if shown == "." {
                    format!("./{n}")
                } else {
                    format!("{}/{n}", shown.trim_end_matches('/'))
                };
                sub.push((s, l));
            }
        }
        for (i, x) in sub.into_iter().enumerate() {
            queue.insert(i, x);
        }
    }
    st
}

pub fn mkdir(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(io, "mkdir", &a[1..], "pvm:", &[("parents", 'p')], false) {
        Some(p) => p,
        None => return 2,
    };
    let mut st = 0;
    for d in &p.args {
        let host = sh.path(d);
        let r = if p.has('p') {
            std::fs::create_dir_all(&host)
        } else {
            std::fs::create_dir(&host)
        };
        if let Err(e) = r {
            io.eprint(&format!(
                "mkdir: cannot create directory '{d}': {}\n",
                io_reason(&e)
            ));
            st = 1;
        }
    }
    st
}

pub fn rm(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(
        io,
        "rm",
        &a[1..],
        "rRfvdi",
        &[("recursive", 'r'), ("force", 'f')],
        false,
    ) {
        Some(p) => p,
        None => return 2,
    };
    let mut st = 0;
    for f in &p.args {
        let logical = sh.resolve(f);
        if logical == "/work" || logical == "/" {
            io.eprint(&format!("rm: refusing to remove '{f}'\n"));
            st = 1;
            continue;
        }
        let host = sh.path(f);
        let m = std::fs::symlink_metadata(&host);
        let r = match m {
            Err(e) => {
                if !p.has('f') {
                    io.eprint(&format!("rm: cannot remove '{f}': {}\n", io_reason(&e)));
                    st = 1;
                }
                continue;
            }
            Ok(m) if m.is_dir() => {
                if p.has('r') || p.has('R') {
                    std::fs::remove_dir_all(&host)
                } else if p.has('d') {
                    std::fs::remove_dir(&host)
                } else {
                    io.eprint(&format!("rm: cannot remove '{f}': Is a directory\n"));
                    st = 1;
                    continue;
                }
            }
            Ok(_) => std::fs::remove_file(&host),
        };
        if let Err(e) = r {
            io.eprint(&format!("rm: cannot remove '{f}': {}\n", io_reason(&e)));
            st = 1;
        }
    }
    st
}

pub fn rmdir(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let mut st = 0;
    for d in a[1..].iter().filter(|x| !x.starts_with('-')) {
        if let Err(e) = std::fs::remove_dir(sh.path(d)) {
            io.eprint(&format!(
                "rmdir: failed to remove '{d}': {}\n",
                io_reason(&e)
            ));
            st = 1;
        }
    }
    st
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    let mut entries: Vec<_> = std::fs::read_dir(from)?.filter_map(|e| e.ok()).collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let ft = e.file_type()?;
        let dst = to.join(e.file_name());
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            copy_tree(&e.path(), &dst)?;
        } else {
            std::fs::copy(e.path(), dst)?;
        }
    }
    Ok(())
}

fn base_name(p: &str) -> String {
    p.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(p)
        .to_string()
}

pub fn cp(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(io, "cp", &a[1..], "rRfapv", &[("recursive", 'r')], false) {
        Some(p) => p,
        None => return 2,
    };
    if p.args.len() < 2 {
        io.eprint("cp: missing destination file operand\n");
        return 1;
    }
    let (srcs, dst) = p.args.split_at(p.args.len() - 1);
    let dst = &dst[0];
    let dst_host = sh.path(dst);
    let dst_is_dir = dst_host.is_dir();
    if srcs.len() > 1 && !dst_is_dir {
        io.eprint(&format!("cp: target '{dst}' is not a directory\n"));
        return 1;
    }
    let mut st = 0;
    for s in srcs {
        let src = sh.path(s);
        let target = if dst_is_dir {
            dst_host.join(base_name(s))
        } else {
            dst_host.clone()
        };
        let r = if src.is_dir() {
            if !(p.has('r') || p.has('R') || p.has('a')) {
                io.eprint(&format!("cp: -r not specified; omitting directory '{s}'\n"));
                st = 1;
                continue;
            }
            copy_tree(&src, &target)
        } else {
            std::fs::copy(&src, &target).map(|_| ())
        };
        if let Err(e) = r {
            io.eprint(&format!("cp: cannot copy '{s}': {}\n", io_reason(&e)));
            st = 1;
        }
    }
    st
}

pub fn mv(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(io, "mv", &a[1..], "fvn", &[("force", 'f')], false) {
        Some(p) => p,
        None => return 2,
    };
    if p.args.len() < 2 {
        io.eprint("mv: missing destination file operand\n");
        return 1;
    }
    let (srcs, dst) = p.args.split_at(p.args.len() - 1);
    let dst_host = sh.path(&dst[0]);
    let dst_is_dir = dst_host.is_dir();
    if srcs.len() > 1 && !dst_is_dir {
        io.eprint(&format!("mv: target '{}' is not a directory\n", dst[0]));
        return 1;
    }
    let mut st = 0;
    for s in srcs {
        let target = if dst_is_dir {
            dst_host.join(base_name(s))
        } else {
            dst_host.clone()
        };
        if let Err(e) = std::fs::rename(sh.path(s), &target) {
            io.eprint(&format!("mv: cannot move '{s}': {}\n", io_reason(&e)));
            st = 1;
        }
    }
    st
}

pub fn touch(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let mut st = 0;
    for f in a[1..].iter().filter(|x| !x.starts_with('-')) {
        let host = sh.path(f);
        let r = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&host)
            .and_then(|h| h.set_modified(std::time::SystemTime::now()).or(Ok(())));
        if let Err(e) = r {
            io.eprint(&format!("touch: cannot touch '{f}': {}\n", io_reason(&e)));
            st = 1;
        }
    }
    st
}

struct FindOpts {
    name: Option<(String, bool)>,
    path: Option<String>,
    kind: Option<char>,
    maxdepth: Option<usize>,
    mindepth: usize,
}

fn find_walk(sh: &Shell, shown: &str, logical: &str, depth: usize, o: &FindOpts, io: &Io) {
    let host = sh.host(logical);
    let m = match std::fs::symlink_metadata(&host) {
        Ok(m) => m,
        Err(_) => return,
    };
    let is_dir = m.is_dir();
    let base = if depth == 0 {
        shown
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or(shown)
            .to_string()
    } else {
        base_name(shown)
    };
    let mut ok = depth >= o.mindepth;
    if let Some((pat, ci)) = &o.name {
        ok &= if *ci {
            crate::pattern::matches_ci(pat, &base)
        } else {
            crate::pattern::matches(pat, &base)
        };
    }
    if let Some(pp) = &o.path {
        ok &= crate::pattern::matches(pp, shown);
    }
    if let Some(k) = o.kind {
        ok &= (k == 'd') == is_dir;
    }
    if ok {
        io.print(&format!("{shown}\n"));
    }
    if is_dir && o.maxdepth.is_none_or(|m| depth < m) {
        let mut names: Vec<String> = match std::fs::read_dir(&host) {
            Ok(rd) => rd
                .filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().into_string().ok())
                .collect(),
            Err(_) => return,
        };
        names.sort();
        for n in names {
            let s = if shown.ends_with('/') {
                format!("{shown}{n}")
            } else {
                format!("{shown}/{n}")
            };
            let l = format!("{}/{n}", logical.trim_end_matches('/'));
            find_walk(sh, &s, &l, depth + 1, o, io);
        }
    }
}

pub fn find(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let mut roots = Vec::new();
    let mut i = 1;
    while i < a.len() && !a[i].starts_with('-') && a[i] != "(" && a[i] != "!" {
        roots.push(a[i].clone());
        i += 1;
    }
    if roots.is_empty() {
        roots.push(".".into());
    }
    let mut o = FindOpts {
        name: None,
        path: None,
        kind: None,
        maxdepth: None,
        mindepth: 0,
    };
    while i < a.len() {
        let next = a.get(i + 1).cloned();
        match a[i].as_str() {
            "-name" | "-iname" => {
                o.name = Some((next.unwrap_or_default(), a[i] == "-iname"));
                i += 1;
            }
            "-path" | "-wholename" => {
                o.path = next;
                i += 1;
            }
            "-type" => {
                match next.as_deref() {
                    Some("f") => o.kind = Some('f'),
                    Some("d") => o.kind = Some('d'),
                    other => {
                        io.eprint(&format!("find: unsupported type {}\n", other.unwrap_or("")));
                        return 2;
                    }
                }
                i += 1;
            }
            "-maxdepth" => {
                o.maxdepth = next.and_then(|v| v.parse().ok());
                i += 1;
            }
            "-mindepth" => {
                o.mindepth = next.and_then(|v| v.parse().ok()).unwrap_or(0);
                i += 1;
            }
            "-print" => {}
            other => {
                io.eprint(&format!("find: unsupported option {other}\n"));
                return 2;
            }
        }
        i += 1;
    }
    let mut st = 0;
    for r in roots {
        let l = sh.resolve(&r);
        if std::fs::symlink_metadata(sh.host(&l)).is_err() {
            io.eprint(&format!("find: '{r}': No such file or directory\n"));
            st = 1;
            continue;
        }
        find_walk(sh, &r, &l, 0, &o, io);
    }
    st
}

pub fn stat(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(io, "stat", &a[1..], "c:", &[("format", 'c')], false) {
        Some(p) => p,
        None => return 2,
    };
    let fmt = p.val('c').unwrap_or("%n %s %F").to_string();
    let mut st = 0;
    for f in &p.args {
        match std::fs::metadata(sh.path(f)) {
            Ok(m) => {
                let kind = if m.is_dir() {
                    "directory"
                } else if m.len() == 0 {
                    "regular empty file"
                } else {
                    "regular file"
                };
                let out = fmt
                    .replace("%n", f)
                    .replace("%s", &m.len().to_string())
                    .replace("%F", kind)
                    .replace("%Y", &mtime(&m).to_string());
                io.print(&format!("{out}\n"));
            }
            Err(e) => {
                io.eprint(&format!("stat: cannot stat '{f}': {}\n", io_reason(&e)));
                st = 1;
            }
        }
    }
    st
}
