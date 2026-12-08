//! Native unit tests of the interpreter (G1) and toolbox (G2, G3, G4). `/work` maps to a
//! fresh temporary folder per test; any other path does not exist, as in the guest.

use crate::exec::{Cap, Shell};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static N: AtomicUsize = AtomicUsize::new(0);

pub struct Run {
    pub out: String,
    pub err: String,
    pub code: i32,
    pub dir: PathBuf,
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[allow(dead_code)]
impl Run {
    pub fn file(&self, p: &str) -> String {
        String::from_utf8_lossy(&std::fs::read(self.dir.join(p)).unwrap_or_default()).into_owned()
    }
    pub fn bytes(&self, p: &str) -> Vec<u8> {
        std::fs::read(self.dir.join(p)).unwrap_or_default()
    }
    pub fn exists(&self, p: &str) -> bool {
        self.dir.join(p).exists()
    }
}

pub fn temp_dir() -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "shsg-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

pub fn run_bytes(script: &str, files: &[(&str, &[u8])], caps: Vec<Cap>) -> Run {
    let dir = temp_dir();
    for (p, c) in files {
        let path = dir.join(p);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, c).unwrap();
    }
    // Debug builds use far larger frames than the guest; give deep recursion room.
    let script = script.to_string();
    let d = dir.clone();
    let (out, err, code) = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let mut sh = Shell::new(d, caps);
            sh.to_process = false;
            let code = sh.run_script(&script);
            let out = String::from_utf8_lossy(&sh.io.out.borrow().data).into_owned();
            let err = String::from_utf8_lossy(&sh.io.err.borrow().data).into_owned();
            (out, err, code)
        })
        .unwrap()
        .join()
        .unwrap();
    Run {
        out,
        err,
        code,
        dir,
    }
}

pub fn run_in(script: &str, files: &[(&str, &str)]) -> Run {
    let f: Vec<(&str, &[u8])> = files.iter().map(|(p, c)| (*p, c.as_bytes())).collect();
    run_bytes(script, &f, Vec::new())
}

pub fn run(script: &str) -> Run {
    run_in(script, &[])
}

fn out(script: &str) -> String {
    let r = run(script);
    assert_eq!(r.code, 0, "script failed: {script}\nstderr: {}", r.err);
    r.out.clone()
}

// ---- G1 interpreter -------------------------------------------------------------------

#[test]
fn echo_and_variables() {
    assert_eq!(out("echo hello world"), "hello world\n");
    assert_eq!(out("a=1; b=\"x y\"; echo \"$a-$b\""), "1-x y\n");
    assert_eq!(out("echo -n a; echo b"), "ab\n");
    assert_eq!(out("echo -e 'a\\tb'"), "a\tb\n");
    assert_eq!(
        out("x=abc; echo ${#x} ${x:1} ${x:0:2} ${x^^}"),
        "3 bc ab ABC\n"
    );
    assert_eq!(
        out("f=a.tar.gz; echo ${f%.*} ${f%%.*} ${f#*.} ${f##*.}"),
        "a.tar a tar.gz gz\n"
    );
    assert_eq!(out("s=aXbXc; echo ${s/X/-} ${s//X/-}"), "a-bXc a-b-c\n");
    assert_eq!(
        out("unset u; echo ${u:-def} ${u-d2} ${u:+alt}x"),
        "def d2 x\n"
    );
    assert_eq!(out("echo ${v:=set}; echo $v"), "set\nset\n");
    assert_eq!(out("echo $'a\\nb'"), "a\nb\n");
    assert_eq!(out("x=5; x+=1; echo $x"), "51\n");
}

#[test]
fn quoting_and_splitting() {
    assert_eq!(
        out("v='a  b'; for w in $v; do echo \"[$w]\"; done"),
        "[a]\n[b]\n"
    );
    assert_eq!(
        out("v='a  b'; for w in \"$v\"; do echo \"[$w]\"; done"),
        "[a  b]\n"
    );
    assert_eq!(
        out("set -- 'x y' z; for a in \"$@\"; do echo \"<$a>\"; done"),
        "<x y>\n<z>\n"
    );
    assert_eq!(
        out("set --; for a in \"$@\"; do echo no; done; echo $#"),
        "0\n"
    );
    assert_eq!(out("set -- a b; echo \"$*\" $#"), "a b 2\n");
    assert_eq!(
        out("IFS=,; v=a,b,,c; for x in $v; do echo \"[$x]\"; done"),
        "[a]\n[b]\n[]\n[c]\n"
    );
    assert_eq!(out("echo '$HOME' \"$HOME\" \"\"x"), "$HOME /work x\n");
}

#[test]
fn command_substitution_and_arithmetic() {
    assert_eq!(out("x=$(echo hi); echo \"$x!\""), "hi!\n");
    assert_eq!(out("echo `echo a` $(echo $(echo b))"), "a b\n");
    assert_eq!(
        out("echo $((1 + 2 * 3)) $(( (1+2)*3 )) $((10 % 3))"),
        "7 9 1\n"
    );
    assert_eq!(
        out("i=0; while [ $i -lt 3 ]; do i=$((i+1)); done; echo $i"),
        "3\n"
    );
    assert_eq!(
        out("n=4; ((n++)); echo $n; ((n > 3)) && echo big"),
        "5\nbig\n"
    );
    assert_eq!(out("let 'a = 2 ** 8'; echo $a"), "256\n");
}

#[test]
fn control_flow() {
    assert_eq!(
        out("if false; then echo a; elif true; then echo b; else echo c; fi"),
        "b\n"
    );
    assert_eq!(
        out("for i in 1 2 3 4; do [ $i = 2 ] && continue; [ $i = 4 ] && break; echo $i; done"),
        "1\n3\n"
    );
    assert_eq!(
        out("n=0; until [ $n -ge 2 ]; do n=$((n+1)); echo $n; done"),
        "1\n2\n"
    );
    assert_eq!(
        out("for f in a.txt b.csv c; do case $f in *.txt) echo t;; *.csv|*.tsv) echo c;; *) echo o;; esac; done"),
        "t\nc\no\n"
    );
    assert_eq!(
        out("for i in 1 2; do for j in a b; do [ $j = b ] && continue 2; echo $i$j; done; done"),
        "1a\n2a\n"
    );
    assert_eq!(
        out("true && echo y || echo n; false && echo y || echo n"),
        "y\nn\n"
    );
    assert_eq!(out("! false && echo neg"), "neg\n");
    assert_eq!(out("{ echo a; echo b; }"), "a\nb\n");
    assert_eq!(out("x=1; (x=2; echo $x); echo $x"), "2\n1\n");
}

#[test]
fn functions_locals_and_return() {
    assert_eq!(
        out("greet() { echo \"hello $1\"; }; greet you"),
        "hello you\n"
    );
    assert_eq!(
        out("function f { local x=in; echo $x; }; x=out; f; echo $x"),
        "in\nout\n"
    );
    assert_eq!(out("f() { return 3; }; f; echo $?"), "3\n");
    assert_eq!(out("fact() { if [ $1 -le 1 ]; then echo 1; else echo $(( $1 * $(fact $(( $1 - 1 ))) )); fi; }; fact 5"), "120\n");
    assert_eq!(
        out("f() { echo $# $2; shift; echo $1; }; f a b c"),
        "3 b\nb\n"
    );
    let r = run("f() { f; }; f");
    assert_eq!(r.code, 2);
    assert!(
        r.err.contains("maximum nesting depth exceeded"),
        "{}",
        r.err
    );
}

#[test]
fn test_and_double_bracket() {
    assert_eq!(
        out("[ -z '' ] && [ -n x ] && [ 3 -gt 2 ] && [ a != b ] && echo ok"),
        "ok\n"
    );
    assert_eq!(
        out("[[ abc == a* ]] && echo m; [[ abc == 'a*' ]] || echo n"),
        "m\nn\n"
    );
    assert_eq!(
        out("[[ 2024-01-05 =~ ^[0-9]{4}-([0-9]+) ]] && echo re"),
        "re\n"
    );
    assert_eq!(
        out("x=; [[ -z $x && ( 1 -lt 2 || 1 -gt 2 ) ]] && echo c"),
        "c\n"
    );
    assert_eq!(out("[ ! -e nope ] && test -d /work && echo d"), "d\n");
    assert_eq!(out("[[ b > a ]] && echo gt"), "gt\n");
}

#[test]
fn redirections_and_heredocs() {
    let r = run(
        "echo one > f.txt; echo two >> f.txt; cat < f.txt 2>/dev/null; read l < f.txt; echo \"$l\"",
    );
    assert_eq!(r.file("f.txt"), "one\ntwo\n");
    assert_eq!(r.out, "one\ntwo\none\n");
    let r = run("x=v; cat <<EOF > h.txt 2>/dev/null\na $x\n  b\nEOF\ncat <<'Q' >> h.txt 2>/dev/null\n$x\nQ\nread a <<< 'here string'; echo $a");
    assert_eq!(r.out, "here string\n");
    let r = run("echo err >&2; echo out 2>&1; { echo e2 >&2; } 2> e.txt");
    assert_eq!(r.out, "out\n");
    assert_eq!(r.err, "err\n");
    assert_eq!(r.file("e.txt"), "e2\n");
    let r = run("echo x &> both.txt; echo y &>> both.txt");
    assert_eq!(r.file("both.txt"), "x\ny\n");
    let r = run("while read -r a b; do echo \"$b-$a\"; done <<EOF\n1 x\n2 y\nEOF");
    assert_eq!(r.out, "x-1\ny-2\n");
    let r = run("cat <<-E\n\tindented\n\tE\n");
    assert_eq!(r.out, "indented\n");
    let r = run("x=v; cat <<EOF > h.txt\na $x\n  b\nEOF\ncat <<'Q' >> h.txt\n$x\nQ\n");
    assert_eq!(r.file("h.txt"), "a v\n  b\n$x\n");
}

#[test]
fn set_options() {
    let r = run("set -e; echo a; false; echo b");
    assert_eq!(r.out, "a\n");
    assert_eq!(r.code, 1);
    assert_eq!(
        out("set -e; if false; then :; fi; false || true; echo ok"),
        "ok\n"
    );
    let r = run("set -u; echo $nope");
    assert_eq!(r.code, 1);
    assert!(r.err.contains("nope: unbound variable"));
    let r = run("set -x; echo t");
    assert_eq!(r.err, "+ echo t\n");
    assert_eq!(out("set -o pipefail; false | true; echo $?"), "1\n");
    assert_eq!(out("false | true; echo $?"), "0\n");
}

#[test]
fn printf_formats() {
    assert_eq!(out("printf '%s=%d\\n' a 1 b 2"), "a=1\nb=2\n");
    assert_eq!(
        out("printf '%5.2f|%-4s|%04d|%x|%c\\n' 3.14159 ab 7 255 hello"),
        " 3.14|ab  |0007|ff|h\n"
    );
    assert_eq!(
        out("printf '%e %g %g\\n' 12345.678 0.0001 1234567"),
        "1.234568e+04 0.0001 1.23457e+06\n"
    );
    assert_eq!(out("printf '%%\\n'"), "%\n");
}

#[test]
fn eval_source_and_misc_builtins() {
    let r = run_in(
        "x=1; source lib.sh; echo $y; . lib.sh; eval 'echo $x$y'",
        &[("lib.sh", "y=from-lib\n")],
    );
    assert_eq!(r.out, "from-lib\n1from-lib\n");
    assert_eq!(
        out("type echo cd; command -v echo"),
        "echo is a shell builtin\ncd is a shell builtin\necho\n"
    );
    assert_eq!(
        out("export A=1; export -p | grep -q A 2>/dev/null; echo $A"),
        "1\n"
    );
    let r = run("readonly R=1; R=2");
    assert!(r.err.contains("readonly variable"));
    assert_eq!(out("mkdir_ok() { :; }; cd /work && pwd"), "/work\n");
    assert_eq!(out("echo ~ ~/x"), "/work /work/x\n");
}

#[test]
fn glob_expansion() {
    let r = run_in(
        "for f in *.txt; do echo $f; done; echo *.none; echo \"*.txt\"",
        &[("b.txt", ""), ("a.txt", ""), ("c.csv", ""), (".h.txt", "")],
    );
    assert_eq!(r.out, "a.txt\nb.txt\n*.none\n*.txt\n");
    let r = run_in("echo d/*", &[("d/x", ""), ("d/y", "")]);
    assert_eq!(r.out, "d/x d/y\n");
}

#[test]
fn unsupported_features_name_themselves() {
    for (script, feature) in [
        ("sleep 1 &", "background jobs (&)"),
        ("a=(1 2)", "arrays"),
        ("echo ${a[0]}", "arrays"),
        ("diff <(echo a) <(echo b)", "process substitution"),
        ("echo {a,b}", "brace expansion"),
        ("for ((i=0;i<3;i++)); do :; done", "arithmetic for loop"),
        ("coproc x", "coproc"),
        ("trap 'echo x' EXIT", "trap"),
        ("exec ls", "exec"),
        ("echo hi >&3", "redirection to file descriptor N"),
        ("shopt -s extglob; ls !(x)", "extended globbing"),
        ("select x in a; do :; done", "select"),
        ("wait", "job control"),
        ("echo ${!x}", "indirect expansion"),
        ("cat <<EOF\nno end", "here-document without terminator"),
    ] {
        let r = run(script);
        assert_eq!(r.code, 2, "{script}: {}", r.err);
        assert!(
            r.err.contains(&format!("unsupported feature: {feature}")),
            "{script}: {}",
            r.err
        );
    }
}

#[test]
fn syntax_errors_and_unknown_commands() {
    let r = run("if true; then echo x");
    assert_eq!(r.code, 2);
    assert!(r.err.starts_with("sh: syntax error:"), "{}", r.err);
    let r = run("echo before\npython3 -c 1");
    assert_eq!(r.code, 127);
    assert_eq!(r.out, "before\n");
    assert_eq!(r.err, "sh: python3: command not found\n");
    let r = run("/bin/ls");
    assert_eq!(r.code, 127);
}

#[test]
fn paths_outside_work_do_not_exist() {
    let r = run("cd /; echo $?; cd ..; pwd; echo x > /etc/x; echo $?");
    assert_eq!(r.out, "1\n/work\n1\n");
    // `cd ..` from /work goes to `/`, which is not available.
    assert!(r.err.contains("No such file or directory"), "{}", r.err);
}

#[test]
fn header_is_parsed() {
    let caps = crate::parse_header("#!shsandbox-header {\"v\":1,\"caps\":[{\"name\":\"tickets\",\"host\":\"api.example.com\",\"kind\":\"rest\"}]}").unwrap();
    assert_eq!(caps.len(), 1);
    assert_eq!(caps[0].host, "api.example.com");
    assert!(crate::parse_header("echo hi").is_err());
    assert!(crate::parse_header("#!shsandbox-header {\"v\":2,\"caps\":[]}").is_err());
}

// ---- G2 toolbox -------------------------------------------------------------------------

#[test]
fn g2_text_chores_over_work() {
    // Scenario: text chores over /work (phase-3 G2).
    let r = run_in(
        "tail -n +2 a.csv | cut -d, -f1 | sort | uniq -c | awk '{print $2\"=\"$1}' > out.txt",
        &[("a.csv", "n,v\nx,3\ny,1\nx,2\n")],
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(r.file("out.txt"), "x=2\ny=1\n");
}

#[test]
fn g2_archives_round_trip() {
    let r = run_in(
        "tar -czf d.tgz d && rm -r d && tar -xzf d.tgz && cat d/one.txt && zip -qr d.zip d && rm -r d && unzip -q d.zip && unzip -l d.zip | tail -n 1 && cat d/two.txt && gzip -k d/one.txt && zcat d/one.txt.gz && tar -tf d.tgz",
        &[("d/one.txt", "one\n"), ("d/two.txt", "two\n")],
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(
        r.out,
        "one\n        8                     3 files\ntwo\none\nd/\nd/one.txt\nd/two.txt\n"
    );
    assert!(r.exists("d.tgz") && r.exists("d.zip") && r.exists("d/one.txt.gz"));
}

#[test]
fn g2_archive_entries_cannot_escape() {
    // Scenario: an archive cannot write outside the folder (SG-ERR-9).
    let mut tarball = Vec::new();
    let body = b"escaped\n";
    tarball.extend_from_slice(
        &crate::tools::archive::tar_header("../escape.txt", body.len() as u64, 0, false).unwrap(),
    );
    tarball.extend_from_slice(body);
    tarball.resize(512 * 2 + 1024, 0);
    let r = run_bytes("tar -xf evil.tar", &[("evil.tar", &tarball)], Vec::new());
    assert_eq!(r.code, 2);
    assert!(r.err.contains("refusing entry ../escape.txt"), "{}", r.err);
    assert!(!r.dir.parent().unwrap().join("escape.txt").exists());
}

#[test]
fn g2_grep() {
    let f = [
        ("t.txt", "alpha\nBeta\ngamma\nalphabet\n"),
        ("d/u.txt", "alpha in d\n"),
    ];
    assert_eq!(run_in("grep alpha t.txt", &f).out, "alpha\nalphabet\n");
    assert_eq!(run_in("grep -i beta t.txt", &f).out, "Beta\n");
    assert_eq!(run_in("grep -c a t.txt", &f).out, "4\n");
    assert_eq!(run_in("grep -n -w alpha t.txt", &f).out, "1:alpha\n");
    assert_eq!(run_in("grep -v a t.txt; echo $?", &f).out, "1\n");
    assert_eq!(
        run_in("grep -o 'a[lm]*' t.txt | head -n 3", &f).out,
        "al\na\na\n"
    );
    assert_eq!(
        run_in("grep -E '^(Beta|gamma)$' t.txt", &f).out,
        "Beta\ngamma\n"
    );
    assert_eq!(run_in("grep -rl alpha .", &f).out, "d/u.txt\nt.txt\n");
    assert_eq!(run_in("grep -F 'a.p' t.txt; echo $?", &f).out, "1\n");
    assert_eq!(run_in("grep -A1 Beta t.txt", &f).out, "Beta\ngamma\n");
    assert_eq!(run_in("grep -x alpha t.txt", &f).out, "alpha\n");
    assert_eq!(run_in("grep -q gamma t.txt && echo yes", &f).out, "yes\n");
    let r = run_in("grep x missing.txt", &f);
    assert_eq!(r.code, 2);
    assert_eq!(r.err, "grep: missing.txt: No such file or directory\n");
    let r = run_in("grep '\\(' t.txt", &f);
    assert_eq!(r.code, 2);
    assert!(r.err.contains("invalid regular expression"), "{}", r.err);
    let r = run_in("grep -E '(a*)*b' t.txt", &[("t.txt", &"a".repeat(40))]);
    assert_eq!(r.code, 2);
    assert!(
        r.err.contains("regular expression too complex"),
        "{}",
        r.err
    );
    let r = run_in("grep --bogus x t.txt", &f);
    assert_eq!(r.code, 2);
    assert_eq!(r.err, "grep: unsupported option --bogus\n");
}

#[test]
fn g2_sed() {
    let f = [("t.txt", "one\ntwo\nthree\nfour\n")];
    assert_eq!(
        run_in("sed 's/o/0/g' t.txt", &f).out,
        "0ne\ntw0\nthree\nf0ur\n"
    );
    assert_eq!(run_in("sed -n '2,3p' t.txt", &f).out, "two\nthree\n");
    assert_eq!(run_in("sed '/t/d' t.txt", &f).out, "one\nfour\n");
    assert_eq!(
        run_in("sed -E 's/(o)(n|u)/[\\2\\1]/' t.txt", &f).out,
        "[no]e\ntwo\nthree\nf[uo]r\n"
    );
    assert_eq!(run_in("sed '2q' t.txt", &f).out, "one\ntwo\n");
    assert_eq!(
        run_in("sed '1i\\\nhead' t.txt | head -n 2", &f).out,
        "head\none\n"
    );
    assert_eq!(run_in("sed '$a tail' t.txt | tail -n 1", &f).out, "tail\n");
    assert_eq!(run_in("sed -n '/two/,+1p' t.txt", &f).out, "two\nthree\n");
    assert_eq!(run_in("sed 'y/abc/xyz/' <<< cab", &f).out, "zxy\n");
    assert_eq!(run_in("sed = t.txt | head -n 2", &f).out, "1\none\n");
    assert_eq!(run_in("sed -n '$=' t.txt", &f).out, "4\n");
    assert_eq!(run_in("sed 's/x*/-/g' <<< abc", &f).out, "-a-b-c-\n");
    assert_eq!(run_in("sed '2!d' t.txt", &f).out, "two\n");
    assert_eq!(
        run_in("sed -n 'h;n;G;p' t.txt", &f).out,
        "two\none\nfour\nthree\n"
    );
    let r = run_in("sed -i 's/one/ONE/' t.txt && cat t.txt | head -n 1", &f);
    assert_eq!(r.out, "ONE\n");
    assert_eq!(r.file("t.txt"), "ONE\ntwo\nthree\nfour\n");
    assert_eq!(run_in("sed 's/&/x/' <<< 'a&b'", &f).out, "axb\n");
    assert_eq!(run_in("echo hello | sed 's/l/[&]/2'", &f).out, "hel[l]o\n");
}

#[test]
fn g2_awk() {
    let f = [("t.txt", "a 1\nb 2\nc 3\n"), ("c.csv", "x,10\ny,20\n")];
    assert_eq!(run_in("awk '{s += $2} END {print s}' t.txt", &f).out, "6\n");
    assert_eq!(
        run_in("awk -F, '{print $2, $1}' c.csv", &f).out,
        "10 x\n20 y\n"
    );
    assert_eq!(run_in("awk 'NR==2' t.txt", &f).out, "b 2\n");
    assert_eq!(run_in("awk '/b/,/c/ {print NR}' t.txt", &f).out, "2\n3\n");
    assert_eq!(
        run_in(
            "awk '{n[$1]=$2} END {for (k in n) print k, n[k]}' t.txt",
            &f
        )
        .out,
        "a 1\nb 2\nc 3\n"
    );
    assert_eq!(
        run_in(
            "awk 'function sq(x) { return x*x } BEGIN { print sq(7) }'",
            &f
        )
        .out,
        "49\n"
    );
    assert_eq!(
        run_in(
            "awk 'BEGIN { printf \"%5.2f|%-3s|%d\\n\", 3.14159, \"ab\", 7.9 }'",
            &f
        )
        .out,
        " 3.14|ab |7\n"
    );
    assert_eq!(run_in("awk 'BEGIN { s = \"hello world\"; gsub(/o/, \"0\", s); print s, length(s), substr(s, 1, 4), index(s, \"w\"), toupper(s) }'", &f).out, "hell0 w0rld 11 hell 7 HELL0 W0RLD\n");
    assert_eq!(
        run_in(
            "awk 'BEGIN { n = split(\"a:b:c\", p, \":\"); print n, p[3] }'",
            &f
        )
        .out,
        "3 c\n"
    );
    assert_eq!(
        run_in("awk '{ $2 = $2 * 10 } 1' OFS=- t.txt", &f).out,
        "a-10\nb-20\nc-30\n"
    );
    assert_eq!(
        run_in(
            "awk -v x=5 'BEGIN { if (x > 3) print \"big\"; else print \"small\" }'",
            &f
        )
        .out,
        "big\n"
    );
    assert_eq!(run_in("awk 'END { print NR }' t.txt c.csv", &f).out, "5\n");
    assert_eq!(
        run_in("awk '{ print > \"out.txt\" }' t.txt; cat out.txt", &f).out,
        "a 1\nb 2\nc 3\n"
    );
    assert_eq!(
        run_in(
            "awk 'BEGIN { while ((getline l < \"c.csv\") > 0) n++; print n }'",
            &f
        )
        .out,
        "2\n"
    );
    assert_eq!(
        run_in(
            "awk 'BEGIN { print 1/3; print 10 % 3; print 2^10; print \"10\" < \"9\", 10 < 9 }'",
            &f
        )
        .out,
        "0.333333\n1\n1024\n1 0\n"
    );
    assert_eq!(
        run_in(
            "awk 'match($0, /[0-9]+/) { print RSTART, RLENGTH }' <<< 'ab123c'",
            &f
        )
        .out,
        "3 3\n"
    );
    let r = run_in("awk 'BEGIN { system(\"ls\") }'", &f);
    assert_eq!(r.code, 2);
    assert!(r.err.contains("unsupported feature: system"), "{}", r.err);
}

#[test]
fn g2_sort_uniq_cut_tr_wc() {
    let f = [("n.txt", "10\n9\n100\n9\n"), ("w.txt", "b 2\na 3\nc 1\n")];
    assert_eq!(run_in("sort n.txt", &f).out, "10\n100\n9\n9\n");
    assert_eq!(run_in("sort -n n.txt", &f).out, "9\n9\n10\n100\n");
    assert_eq!(run_in("sort -nru n.txt", &f).out, "100\n10\n9\n");
    assert_eq!(run_in("sort -k2 -n w.txt", &f).out, "c 1\nb 2\na 3\n");
    assert_eq!(run_in("sort n.txt | uniq -d", &f).out, "9\n");
    assert_eq!(run_in("sort -n n.txt | uniq -u", &f).out, "10\n100\n");
    assert_eq!(run_in("cut -c1-2 w.txt", &f).out, "b \na \nc \n");
    assert_eq!(
        run_in("cut -d' ' -f2 --complement w.txt", &f).out,
        "b\na\nc\n"
    );
    assert_eq!(run_in("echo Hello | tr a-z A-Z", &f).out, "HELLO\n");
    assert_eq!(run_in("echo 'a  b   c' | tr -s ' '", &f).out, "a b c\n");
    assert_eq!(run_in("echo hello | tr -d l", &f).out, "heo\n");
    assert_eq!(run_in("echo 'a1b2' | tr -cd '[:digit:]'", &f).out, "12");
    assert_eq!(run_in("wc -l < n.txt", &f).out, "4\n");
    assert_eq!(run_in("wc -l n.txt", &f).out, "4 n.txt\n");
    assert_eq!(
        run_in("printf 'a b\\nc\\n' | wc", &f).out,
        "      2       3       6\n"
    );
}

#[test]
fn g2_head_tail_and_more() {
    let f = [("s.txt", "1\n2\n3\n4\n5\n")];
    assert_eq!(
        run_in(
            "head -n 2 s.txt; head -2 s.txt | tail -1; tail -n 2 s.txt; tail -c 2 s.txt",
            &f
        )
        .out,
        "1\n2\n2\n4\n5\n5\n"
    );
    assert_eq!(run_in("head -n -3 s.txt", &f).out, "1\n2\n");
    assert_eq!(run_in("cat -n s.txt | head -n 1", &f).out, "     1\t1\n");
    assert_eq!(
        run_in("seq 3; seq 2 2 6; seq -s, 3; seq -w 8 10", &f).out,
        "1\n2\n3\n2\n4\n6\n1,2,3\n08\n09\n10\n"
    );
    assert_eq!(
        run_in("echo -n hi | base64; echo aGk= | base64 -d; echo", &f).out,
        "aGk=\nhi\n"
    );
    assert_eq!(
        run_in("echo abc | rev; printf 'a\\nb\\n' | paste -sd,", &f).out,
        "cba\na,b\n"
    );
    assert_eq!(
        run_in("printf 'x\\n\\ny\\n' | nl", &f).out,
        "     1\tx\n       \n     2\ty\n"
    );
    assert_eq!(
        run_in(
            "basename /work/d/a.txt .txt; dirname /work/d/a.txt; dirname a; realpath d/../s.txt",
            &f
        )
        .out,
        "a\n/work/d\n.\n/work/s.txt\n"
    );
    assert_eq!(
        run_in("echo a b c | xargs -n 1 echo x", &f).out,
        "x a\nx b\nx c\n"
    );
    assert_eq!(
        run_in("printf 'f1\\nf2\\n' | xargs -I{} echo got-{}", &f).out,
        "got-f1\ngot-f2\n"
    );
    assert_eq!(run_in("echo s.txt | xargs wc -l", &f).out, "5 s.txt\n");
    assert_eq!(
        run_in(
            "echo hi | tee t1.txt t2.txt > /dev/null; cat t1.txt t2.txt",
            &f
        )
        .out,
        "hi\nhi\n"
    );
    assert_eq!(
        run_in(
            "export Z=1; env | grep '^Z='; printenv Z; env Y=2 printenv Y",
            &f
        )
        .out,
        "Z=1\n1\n2\n"
    );
    assert_eq!(run_in("sleep 0.01 && echo slept", &f).out, "slept\n");
}

#[test]
fn g2_file_commands() {
    let f = [("a.txt", "A\n"), ("d/b.txt", "B\n")];
    assert_eq!(run_in("ls", &f).out, "a.txt\nd\n");
    assert_eq!(run_in("mkdir -p x/y && cp a.txt x/y/ && mv x/y/a.txt x/y/c.txt && ls x/y && cp -r d e && cat e/b.txt", &f).out, "c.txt\nB\n");
    assert_eq!(
        run_in(
            "rm a.txt; ls; rm d 2>/dev/null || echo isdir; rm -r d; ls",
            &f
        )
        .out,
        "d\nisdir\n"
    );
    assert_eq!(
        run_in("find . -name '*.txt' | sort", &f).out,
        "./a.txt\n./d/b.txt\n"
    );
    assert_eq!(
        run_in("find d -type f; find . -maxdepth 1 -type d", &f).out,
        "d/b.txt\n.\n./d\n"
    );
    assert_eq!(
        run_in("touch n.txt && stat -c '%n %s' n.txt a.txt", &f).out,
        "n.txt 0\na.txt 2\n"
    );
    assert_eq!(
        run_in("[ -f a.txt ] && [ -d d ] && [ -s a.txt ] && echo ok", &f).out,
        "ok\n"
    );
    let r = run_in("rmdir d", &f);
    assert_eq!(r.code, 1);
    let r = run_in("cat nope.txt", &f);
    assert_eq!(r.code, 1);
    assert_eq!(r.err, "cat: nope.txt: No such file or directory\n");
    let r = run_in("ls -Z", &f);
    assert_eq!(r.code, 2);
    assert_eq!(r.err, "ls: unsupported option -Z\n");
}

#[test]
fn g2_diff() {
    let f = [("a.txt", "1\n2\n3\n4\n"), ("b.txt", "1\n2\nthree\n4\n5\n")];
    let r = run_in("diff -u a.txt b.txt", &f);
    assert_eq!(r.code, 1);
    assert_eq!(
        r.out,
        "--- a.txt\n+++ b.txt\n@@ -1,4 +1,5 @@\n 1\n 2\n-3\n+three\n 4\n+5\n"
    );
    assert_eq!(run_in("diff a.txt a.txt; echo $?", &f).out, "0\n");
    assert_eq!(
        run_in("diff -q a.txt b.txt", &f).out,
        "Files a.txt and b.txt differ\n"
    );
}

// ---- G3 git -------------------------------------------------------------------------------

#[test]
fn g3_local_commit_and_log() {
    // Scenario: a local commit and its log.
    let r = run_in(
        "git init -q && git add a.txt && git commit -qm first && git log --oneline | wc -l && git status --porcelain",
        &[("a.txt", "hello\n")],
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(r.out, "1\n");
}

#[test]
fn g3_workflow() {
    let r = run_in(
        "set -e
git init -q -b main
git config user.name 'Ada Lovelace'
git config user.email ada@example.com
git add .
git commit -q -m 'first'
echo changed >> a.txt
echo new > b.txt
git status --short
git diff
git add -A
git diff --cached --stat
git commit -q -m 'second'
git log --format='%s by %an <%ae>'
git rev-parse --abbrev-ref HEAD
git branch feature
git checkout -q feature
echo f > f.txt
git add f.txt
git commit -q -m feat
git checkout -q main
ls
git branch
git show --name-only feature | tail -n 1
git cat-file -t HEAD
git cat-file -p HEAD:a.txt
git rm -q b.txt
git status -s
git checkout -- a.txt
",
        &[("a.txt", "hello\n")],
    );
    assert_eq!(r.code, 0, "{}\n{}", r.err, r.out);
    let id_free: String = r
        .out
        .lines()
        .filter(|l| !l.starts_with("index "))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(
        id_free,
        " M a.txt\n?? b.txt\ndiff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/a.txt\n@@ -1 +1,2 @@\n hello\n+changed\n a.txt | 1 +\n b.txt | 1 +\n 2 files changed, 2 insertions(+)\nsecond by Ada Lovelace <ada@example.com>\nfirst by Ada Lovelace <ada@example.com>\nmain\na.txt\nb.txt\n  feature\n* main\nf.txt\ncommit\nhello\nchanged\nD  b.txt"
    );
}

#[test]
fn g3_remote_operations_are_refused() {
    // Scenario: git cannot reach a remote.
    for cmd in [
        "git clone https://example.com/x.git",
        "git init -q && git push origin main",
        "git init -q && git fetch",
    ] {
        let r = run(cmd);
        assert_eq!(r.code, 128, "{cmd}");
        assert!(
            r.err
                .contains("remote operations are not available in the sandbox"),
            "{cmd}: {}",
            r.err
        );
    }
    let r = run("git init -q && git bisect start");
    assert_eq!(r.code, 1);
    assert!(r
        .err
        .contains("is not a git command available in the sandbox"));
    let r = run("git status");
    assert_eq!(r.code, 128);
    assert!(r.err.contains("not a git repository"));
}

#[test]
fn g3_reads_packed_repository() {
    // Scenario: an existing repository with pack files (and a delta) is readable.
    let fixture = include_bytes!("../tests/fixtures/packed-repo.tar");
    let r = run_bytes(
        "tar -xf repo.tar && rm repo.tar && git log --oneline && git show HEAD~1:a.txt | tail -n 1 && git status --porcelain && git diff HEAD~1 --stat",
        &[("repo.tar", fixture)],
        Vec::new(),
    );
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(
        r.out,
        "cf5db0b packed newest\ne604838 add numbers\n90646e5 first commit\n200\n a.txt | 1 +\n 1 file changed, 1 insertion(+)\n"
    );
}

#[test]
fn g3_real_git_accepts_what_the_guest_writes() {
    // Interoperability: when the build machine has git, it must read the guest's repository.
    if std::process::Command::new("git")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let r = run_in(
        "git init -q && git add . && git commit -qm one && echo 2 >> d/b.txt && git commit -qam two",
        &[("a.txt", "a\n"), ("d/b.txt", "b\n")],
    );
    assert_eq!(r.code, 0, "{}", r.err);
    let git = |args: &[&str]| {
        let o = std::process::Command::new("git")
            .args(args)
            .current_dir(&r.dir)
            .output()
            .unwrap();
        assert!(
            o.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    git(&["fsck", "--strict"]);
    assert_eq!(git(&["status", "--porcelain"]), "");
    assert_eq!(git(&["log", "--format=%s"]), "two\none\n");
    assert_eq!(git(&["show", "HEAD:d/b.txt"]), "b\n2\n");
}

// ---- G4 curl --------------------------------------------------------------------------------

static SENT: std::sync::Mutex<Vec<(i32, String, String, String)>> =
    std::sync::Mutex::new(Vec::new());

fn fake_broker(kind: i32, api: &str, a: &str, b: &str) -> Option<Vec<u8>> {
    SENT.lock()
        .unwrap()
        .push((kind, api.to_string(), a.to_string(), b.to_string()));
    let req = crate::json::parse(b).ok()?;
    let path = req.get("path")?.as_str()?.to_string();
    let status = if path == "/v1/missing" { 404 } else { 200 };
    let body = format!("{a} {path}");
    Some(
        format!(
            "{{\"untrusted\":true,\"status\":{status},\"contentType\":\"text/plain\",\"truncated\":false,\"bodyBase64\":\"{}\"}}",
            crate::tools::text::b64_encode(body.as_bytes())
        )
        .into_bytes(),
    )
}

fn run_curl(script: &str) -> (Run, Vec<(i32, String, String, String)>) {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    SENT.lock().unwrap().clear();
    let caps = vec![
        Cap {
            name: "tickets".into(),
            host: "api.example.com".into(),
            kind: "rest".into(),
        },
        Cap {
            name: "tools".into(),
            host: "mcp.example.com".into(),
            kind: "mcp".into(),
        },
    ];
    let script = script.to_string();
    let dir = temp_dir();
    let d = dir.clone();
    let (out, err, code) = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(move || {
            crate::broker::FAKE.with(|f| *f.borrow_mut() = Some(Box::new(fake_broker)));
            let mut sh = Shell::new(d, caps);
            sh.to_process = false;
            let code = sh.run_script(&script);
            let out = String::from_utf8_lossy(&sh.io.out.borrow().data).into_owned();
            let err = String::from_utf8_lossy(&sh.io.err.borrow().data).into_owned();
            (out, err, code)
        })
        .unwrap()
        .join()
        .unwrap();
    let sent = SENT.lock().unwrap().clone();
    (
        Run {
            out,
            err,
            code,
            dir,
        },
        sent,
    )
}

#[test]
fn g4_curl_reaches_a_granted_capability_through_the_broker() {
    let (r, sent) = run_curl("curl -s 'https://api.example.com/v1/items?q=a%20b&n=1'; echo; echo $CURL_UNTRUSTED $CURL_CONTENT_TYPE");
    assert_eq!(r.code, 0, "{}", r.err);
    assert_eq!(r.out, "GET /v1/items\n1 text/plain\n");
    assert_eq!(sent.len(), 1);
    let (kind, api, verb, env) = &sent[0];
    assert_eq!((*kind, api.as_str(), verb.as_str()), (2, "tickets", "GET"));
    let j = crate::json::parse(env).unwrap();
    assert_eq!(j.get("path").unwrap().as_str(), Some("/v1/items"));
    assert_eq!(
        crate::json::parse(env)
            .unwrap()
            .get("query")
            .unwrap()
            .as_arr()
            .unwrap()
            .len(),
        2
    );
    assert!(env.contains(r#"["q","a b"]"#), "{env}");
}

#[test]
fn g4_curl_refuses_a_host_that_is_not_granted() {
    for url in [
        "https://evil.example.net/",
        "https://mcp.example.com/x",
        "http://api.example.com/v1",
        "https://user@api.example.com/",
    ] {
        let (r, sent) = run_curl(&format!("curl -sS {url}"));
        assert_ne!(r.code, 0, "{url}");
        assert!(sent.is_empty(), "no broker call for {url}");
    }
    let (r, _) = run_curl("curl -s https://evil.example.net/");
    assert_eq!(r.code, 6);
    assert_eq!(r.err, "");
    let (r, _) = run_curl("curl https://evil.example.net/");
    assert_eq!(
        r.err,
        "curl: (6) host evil.example.net is not a capability granted to this run\n"
    );
}

#[test]
fn g4_authorization_never_leaves_the_guest() {
    let (r, sent) = run_curl("curl -s -H 'Authorization: Bearer x' -H 'Accept: text/plain' -H 'X-Api-Key: k' https://api.example.com/v1");
    assert_eq!(r.code, 0, "{}", r.err);
    let env = &sent[0].3;
    let j = crate::json::parse(env).unwrap();
    let hs = j.get("headers").unwrap().as_arr().unwrap();
    assert_eq!(hs.len(), 1);
    assert!(
        env.contains(r#""headers":[["Accept","text/plain"]]"#),
        "{env}"
    );
    assert!(!env.contains("Bearer") && !env.contains("X-Api-Key"));
}

#[test]
fn g4_curl_options() {
    let (r, sent) = run_curl("curl -s -d a=1 -d b=2 https://api.example.com/v1/post");
    assert_eq!(r.out, "POST /v1/post");
    assert!(sent[0].3.contains(&format!(
        "\"bodyBase64\":\"{}\"",
        crate::tools::text::b64_encode(b"a=1&b=2")
    )));
    let (r, sent) = run_curl("curl -s -G -d x=1 https://api.example.com/v1/get");
    assert_eq!(r.out, "GET /v1/get");
    assert!(sent[0].3.contains(r#""query":[["x","1"]]"#));
    let (r, _) = run_curl("curl -sf https://api.example.com/v1/missing; echo \" rc=$?\"");
    assert_eq!(r.out, " rc=22\n");
    let (r, _) = run_curl(
        "curl -s -o got.txt -w '%{http_code}\\n' https://api.example.com/v1/x && cat got.txt",
    );
    assert_eq!(r.out, "200\nGET /v1/x");
    let (r, _) = run_curl("curl -s -i https://api.example.com/v1/x");
    assert_eq!(
        r.out,
        "HTTP 200\r\nContent-Type: text/plain\r\n\r\nGET /v1/x"
    );
    let (r, _) = run_curl("curl -sX DELETE https://api.example.com/v1/x 2>/dev/null; echo rc=$?");
    assert_eq!(
        r.out, "rc=2\n",
        "bundled -sX is not an accepted option form"
    );
    let (r, _) = run_curl("curl -s -X DELETE https://api.example.com/v1/x");
    assert_eq!(r.out, "DELETE /v1/x");
    let (r, _) = run_curl("curl -k https://api.example.com/");
    assert_eq!(r.code, 2);
    assert!(r.err.contains("unsupported feature: curl -k"));
}
