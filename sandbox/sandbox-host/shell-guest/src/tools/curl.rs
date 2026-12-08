//! `curl` over the broker (G4, ADR-044): a shim over the single broker import, tag `2`. It
//! opens no socket. The URL's host must be the host of a REST capability granted to this
//! run (from the header line, SG-AS-8); the broker then re-checks host, path, method, sizes
//! and budgets itself (SG-G4-3) — the mapping here is a convenience, not a control.

use super::text::{b64_decode, b64_encode};
use super::{read_file, write_file};
use crate::exec::{Io, Shell};
use crate::json::{self, Json};

/// Broker tag for a REST call with a request envelope (SG-C12-2).
const TAG_ENVELOPE: i32 = 2;
/// Headers the guest may send (SG-G4-3); every other header is dropped here and again in
/// the broker.
const ALLOWED_HEADERS: [&str; 3] = ["accept", "if-match", "prefer"];

struct Req {
    url: String,
    verb: Option<String>,
    headers: Vec<(String, String)>,
    data: Vec<Vec<u8>>,
    get: bool,
    output: Option<String>,
    silent: bool,
    show_error: bool,
    fail: bool,
    include: bool,
    write_out: Option<String>,
}

fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                match std::str::from_utf8(&b[i + 1..i + 3])
                    .ok()
                    .and_then(|h| u8::from_str_radix(h, 16).ok())
                    .ok_or(())
                {
                    Ok(v) => {
                        out.push(v);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            x => out.push(x),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query_pairs(q: &str) -> Vec<(String, String)> {
    q.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| match p.split_once('=') {
            Some((k, v)) => (pct_decode(k), pct_decode(v)),
            None => (pct_decode(p), String::new()),
        })
        .collect()
}

/// Splits `scheme://host[:port]/path?query#frag`.
fn parse_url(url: &str) -> Option<(String, String, String, String)> {
    let (scheme, rest) = url.split_once("://")?;
    let rest = rest.split('#').next().unwrap_or("");
    let (authority, path_q) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => match rest.find('?') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        },
    };
    if authority.contains('@') {
        return None; // user-info is never sent
    }
    let (path, query) = match path_q.split_once('?') {
        Some((p, q)) => (if p.is_empty() { "/" } else { p }, q),
        None => (path_q, ""),
    };
    Some((
        scheme.to_ascii_lowercase(),
        authority.to_ascii_lowercase(),
        path.to_string(),
        query.to_string(),
    ))
}

fn fail(io: &Io, r: &Req, code: i32, msg: &str) -> i32 {
    if !r.silent || r.show_error {
        io.eprint(&format!("curl: ({code}) {msg}\n"));
    }
    code
}

pub fn curl(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let mut r = Req {
        url: String::new(),
        verb: None,
        headers: Vec::new(),
        data: Vec::new(),
        get: false,
        output: None,
        silent: false,
        show_error: false,
        fail: false,
        include: false,
        write_out: None,
    };
    let mut i = 1;
    let next = |i: &mut usize| -> Option<String> {
        *i += 1;
        a.get(*i).cloned()
    };
    while i < a.len() {
        let x = a[i].as_str();
        let need = |v: Option<String>| -> Result<String, i32> {
            v.ok_or_else(|| {
                io.eprint(&format!("curl: option {x}: requires parameter\n"));
                2
            })
        };
        match x {
            "-X" | "--request" => match need(next(&mut i)) {
                Ok(v) => r.verb = Some(v.to_ascii_uppercase()),
                Err(c) => return c,
            },
            "-H" | "--header" => match need(next(&mut i)) {
                Ok(v) => {
                    if let Some((k, val)) = v.split_once(':') {
                        r.headers
                            .push((k.trim().to_string(), val.trim().to_string()));
                    }
                }
                Err(c) => return c,
            },
            "-d" | "--data" | "--data-raw" | "--data-binary" | "--data-ascii" => {
                match need(next(&mut i)) {
                    Ok(v) => {
                        if let (Some(f), false) = (v.strip_prefix('@'), x == "--data-raw") {
                            match read_file(sh, f) {
                                Ok(mut d) => {
                                    if x != "--data-binary" {
                                        d.retain(|&b| b != b'\n' && b != b'\r');
                                    }
                                    r.data.push(d);
                                }
                                Err(e) => {
                                    io.eprint(&format!("curl: Failed to open {f}: {e}\n"));
                                    return 26;
                                }
                            }
                        } else {
                            r.data.push(v.into_bytes());
                        }
                    }
                    Err(c) => return c,
                }
            }
            "--json" => match need(next(&mut i)) {
                Ok(v) => {
                    r.headers.push(("Accept".into(), "application/json".into()));
                    r.headers
                        .push(("Content-Type".into(), "application/json".into()));
                    r.data.push(v.into_bytes());
                }
                Err(c) => return c,
            },
            "-o" | "--output" => match need(next(&mut i)) {
                Ok(v) => r.output = Some(v),
                Err(c) => return c,
            },
            "-w" | "--write-out" => match need(next(&mut i)) {
                Ok(v) => r.write_out = Some(v),
                Err(c) => return c,
            },
            "-s" | "--silent" => r.silent = true,
            "-S" | "--show-error" => r.show_error = true,
            "-f" | "--fail" => r.fail = true,
            "-i" | "--include" => r.include = true,
            "-G" | "--get" => r.get = true,
            "-L" | "--location" => {} // accepted; redirects are never followed (ADR-007)
            "-sS" | "-Ss" => {
                r.silent = true;
                r.show_error = true;
            }
            "-fsSL" | "-fsS" | "-sSf" | "-sfS" | "-sf" | "-fs" | "-sL" | "-fL" | "-sSL" => {
                for c in x[1..].chars() {
                    match c {
                        'f' => r.fail = true,
                        's' => r.silent = true,
                        'S' => r.show_error = true,
                        _ => {}
                    }
                }
            }
            "-k" | "--insecure" => {
                io.eprint("sh: unsupported feature: curl -k (TLS is the broker's)\n");
                return 2;
            }
            "-F" | "--form" => {
                io.eprint("sh: unsupported feature: curl -F (multipart upload)\n");
                return 2;
            }
            u if u.starts_with('-') && u.len() > 1 => {
                io.eprint(&format!("curl: unsupported option {u}\n"));
                return 2;
            }
            u => r.url = u.to_string(),
        }
        i += 1;
    }
    if r.url.is_empty() {
        io.eprint("curl: no URL specified\n");
        return 2;
    }
    let (scheme, authority, path, mut query) = match parse_url(&r.url) {
        Some(p) => p,
        None => return fail(io, &r, 3, "URL rejected: Malformed input to a URL function"),
    };
    let hostport = if scheme == "https" {
        authority
            .strip_suffix(":443")
            .unwrap_or(&authority)
            .to_string()
    } else {
        authority.clone()
    };
    // spec: shell-guest/phase-3-components#SG-G4-2
    let cap = sh
        .caps
        .iter()
        .find(|c| c.kind == "rest" && c.host.to_ascii_lowercase() == hostport)
        .cloned();
    let cap = match cap {
        Some(c) => c,
        None => {
            let host = hostport.split(':').next().unwrap_or("");
            return fail(
                io,
                &r,
                6,
                &format!("host {host} is not a capability granted to this run"),
            );
        }
    };
    let plain_ok = scheme == "http" && cap.host.starts_with("127.0.0.1");
    if scheme != "https" && !plain_ok {
        return fail(io, &r, 1, &format!("Protocol \"{scheme}\" not supported"));
    }
    let mut body = Vec::new();
    for (k, d) in r.data.iter().enumerate() {
        if k > 0 {
            body.push(b'&');
        }
        body.extend_from_slice(d);
    }
    if r.get && !body.is_empty() {
        let extra = String::from_utf8_lossy(&body).into_owned();
        query = if query.is_empty() {
            extra
        } else {
            format!("{query}&{extra}")
        };
        body.clear();
    }
    let verb = r.verb.clone().unwrap_or_else(|| {
        if body.is_empty() {
            "GET".into()
        } else {
            "POST".into()
        }
    });
    // spec: shell-guest/phase-3-components#SG-G4-3
    let headers: Vec<String> = r
        .headers
        .iter()
        .filter(|(k, _)| ALLOWED_HEADERS.contains(&k.to_ascii_lowercase().as_str()))
        .map(|(k, v)| format!("[{},{}]", json::quote(k), json::quote(v)))
        .collect();
    let q: Vec<String> = query_pairs(&query)
        .iter()
        .map(|(k, v)| format!("[{},{}]", json::quote(k), json::quote(v)))
        .collect();
    let envelope = format!(
        "{{\"path\":{},\"query\":[{}],\"headers\":[{}],\"bodyBase64\":{}}}",
        json::quote(&path),
        q.join(","),
        headers.join(","),
        json::quote(&b64_encode(&body))
    );
    let raw =
        match crate::broker::call_with_cap(TAG_ENVELOPE, &cap.name, &verb, &envelope, ENVELOPE_CAP)
        {
            Some(b) => b,
            None => {
                return fail(
                    io,
                    &r,
                    7,
                    "the broker refused the call (see stderr from the host)",
                )
            }
        };
    // spec: shell-guest/phase-3-components#SG-G4-4
    let resp = match json::parse(&String::from_utf8_lossy(&raw)) {
        Ok(j) => j,
        Err(_) => return fail(io, &r, 7, "malformed response from the broker"),
    };
    let status = resp.get("status").and_then(Json::as_f64).unwrap_or(0.0) as u32;
    let ctype = resp
        .get("contentType")
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    let data = resp
        .get("bodyBase64")
        .and_then(Json::as_str)
        .and_then(b64_decode)
        .unwrap_or_default();
    let _ = sh.set(
        "CURL_UNTRUSTED",
        if resp.get("untrusted").and_then(Json::as_bool) == Some(false) {
            "0"
        } else {
            "1"
        },
    );
    let _ = sh.set("CURL_CONTENT_TYPE", &ctype);
    if r.fail && status >= 400 {
        return fail(
            io,
            &r,
            22,
            &format!("The requested URL returned error: {status}"),
        );
    }
    let mut out = Vec::new();
    if r.include {
        out.extend_from_slice(format!("HTTP {status}\r\nContent-Type: {ctype}\r\n\r\n").as_bytes());
    }
    out.extend_from_slice(&data);
    match &r.output {
        Some(f) if f != "-" => {
            if let Err(e) = write_file(sh, f, &out) {
                return fail(
                    io,
                    &r,
                    23,
                    &format!("Failure writing output to destination: {f}: {e}"),
                );
            }
        }
        _ => io.write(&out),
    }
    if let Some(w) = &r.write_out {
        let (t, _) = crate::builtins::echo_escapes(w);
        io.print(
            &t.replace("%{http_code}", &format!("{status:03}"))
                .replace("%{content_type}", &ctype),
        );
    }
    0
}

/// The response buffer for one enveloped call: the 1 MiB body cap, base64-encoded, plus room
/// for the envelope.
const ENVELOPE_CAP: usize = 2 << 20;
