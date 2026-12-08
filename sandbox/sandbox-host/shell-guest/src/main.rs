//! Guest entry (G0): reads the header line and the script from stdin, runs the script with
//! `/work` as the working directory, and exits with its status (SG-G0-1, SG-G0-2).

use std::io::Read;
use std::path::PathBuf;

fn main() {
    let mut raw = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut raw);
    let text = String::from_utf8_lossy(&raw).into_owned();
    let (first, script) = match text.split_once('\n') {
        Some((a, b)) => (a, b),
        None => (text.as_str(), ""),
    };
    let caps = match shsandbox_guest::parse_header(first) {
        Ok(c) => c,
        Err(_) => {
            eprintln!("shsandbox: missing or malformed header");
            std::process::exit(70);
        }
    };
    let mut sh = shsandbox_guest::exec::Shell::new(PathBuf::from("/work"), caps);
    let code = sh.run_script(script);
    std::process::exit(code);
}
