//! `diff` (unified output) and the line differ `git diff` shares (SG-G2-2, SG-G3-1).

use super::{lines, opts, read_file, s};
use crate::exec::{Io, Shell};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Eq(usize, usize),
    Del(usize),
    Ins(usize),
}

/// Myers' O(ND) shortest edit script between two line lists.
pub fn diff_lines(a: &[String], b: &[String]) -> Vec<Op> {
    let (n, m) = (a.len() as isize, b.len() as isize);
    let max = (n + m).max(1) as usize;
    let off = max as isize + 1;
    let at = |k: isize| (k + off) as usize;
    let mut v = vec![0isize; 2 * max + 3];
    // trace[d] is the frontier before step d.
    let mut trace: Vec<Vec<isize>> = Vec::new();
    'outer: for d in 0..=max as isize {
        trace.push(v.clone());
        let mut k = -d;
        while k <= d {
            let mut x = if k == -d || (k != d && v[at(k - 1)] < v[at(k + 1)]) {
                v[at(k + 1)]
            } else {
                v[at(k - 1)] + 1
            };
            let mut y = x - k;
            while x < n && y < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[at(k)] = x;
            if x >= n && y >= m {
                break 'outer;
            }
            k += 2;
        }
    }
    let mut ops = Vec::new();
    let (mut x, mut y) = (n, m);
    for d in (0..trace.len() as isize).rev() {
        let v = &trace[d as usize];
        let k = x - y;
        let prev_k = if k == -d || (k != d && v[at(k - 1)] < v[at(k + 1)]) {
            k + 1
        } else {
            k - 1
        };
        let prev_x = v[at(prev_k)];
        let prev_y = prev_x - prev_k;
        while x > prev_x && y > prev_y {
            x -= 1;
            y -= 1;
            ops.push(Op::Eq(x as usize, y as usize));
        }
        if d > 0 {
            if x == prev_x {
                ops.push(Op::Ins((y - 1) as usize));
            } else {
                ops.push(Op::Del((x - 1) as usize));
            }
            x = prev_x;
            y = prev_y;
        }
    }
    ops.reverse();
    ops
}

/// Unified hunks (without file headers) with `ctx` lines of context.
pub fn unified(a: &[String], b: &[String], ctx: usize, a_nl: bool, b_nl: bool) -> String {
    let ops = diff_lines(a, b);
    let mut out = String::new();
    let changes: Vec<usize> = ops
        .iter()
        .enumerate()
        .filter(|(_, o)| !matches!(o, Op::Eq(..)))
        .map(|(i, _)| i)
        .collect();
    if changes.is_empty() {
        return out;
    }
    let mut i = 0;
    while i < changes.len() {
        let start = changes[i].saturating_sub(ctx);
        let mut end = changes[i] + ctx + 1;
        let mut j = i;
        while j + 1 < changes.len() && changes[j + 1] <= end + ctx {
            j += 1;
            end = changes[j] + ctx + 1;
        }
        let end = end.min(ops.len());
        let (mut a0, mut b0) = (None, None);
        let (mut ac, mut bc) = (0, 0);
        let mut body = String::new();
        let first_a = |o: &Op| match o {
            Op::Eq(x, _) | Op::Del(x) => Some(*x),
            _ => None,
        };
        let first_b = |o: &Op| match o {
            Op::Eq(_, y) | Op::Ins(y) => Some(*y),
            _ => None,
        };
        for o in &ops[start..end] {
            if a0.is_none() {
                a0 = first_a(o);
            }
            if b0.is_none() {
                b0 = first_b(o);
            }
            match o {
                Op::Eq(x, _) => {
                    body.push_str(&format!(" {}\n", a[*x]));
                    if *x + 1 == a.len() && !a_nl {
                        body.push_str("\\ No newline at end of file\n");
                    }
                    ac += 1;
                    bc += 1;
                }
                Op::Del(x) => {
                    body.push_str(&format!("-{}\n", a[*x]));
                    if *x + 1 == a.len() && !a_nl {
                        body.push_str("\\ No newline at end of file\n");
                    }
                    ac += 1;
                }
                Op::Ins(y) => {
                    body.push_str(&format!("+{}\n", b[*y]));
                    if *y + 1 == b.len() && !b_nl {
                        body.push_str("\\ No newline at end of file\n");
                    }
                    bc += 1;
                }
            }
        }
        // Line numbers: 1-based start; a zero-length side names the line before it.
        let pos = |first: Option<usize>, count: usize, ops_before: &[Op], side_a: bool| -> usize {
            match first {
                Some(f) if count > 0 => f + 1,
                _ => ops_before
                    .iter()
                    .filter(|o| {
                        if side_a {
                            matches!(o, Op::Eq(..) | Op::Del(_))
                        } else {
                            matches!(o, Op::Eq(..) | Op::Ins(_))
                        }
                    })
                    .count(),
            }
        };
        let sa = pos(a0, ac, &ops[..start], true);
        let sb = pos(b0, bc, &ops[..start], false);
        let range = |s0: usize, c: usize| {
            if c == 1 {
                format!("{s0}")
            } else {
                format!("{s0},{c}")
            }
        };
        out.push_str(&format!("@@ -{} +{} @@\n", range(sa, ac), range(sb, bc)));
        out.push_str(&body);
        i = j + 1;
    }
    out
}

pub fn to_lines(d: &[u8]) -> (Vec<String>, bool) {
    (
        lines(d).iter().map(|l| s(l)).collect(),
        d.is_empty() || d.ends_with(b"\n"),
    )
}

pub fn diff(sh: &mut Shell, a: &[String], io: &Io) -> i32 {
    let p = match opts(
        io,
        "diff",
        &a[1..],
        "uqU:N",
        &[("unified", 'u'), ("brief", 'q')],
        false,
    ) {
        Some(p) => p,
        None => return 2,
    };
    if p.args.len() != 2 {
        io.eprint("diff: two files are needed\n");
        return 2;
    }
    let read = |f: &str| -> Result<Vec<u8>, String> {
        if f == "-" {
            Ok(io.read_all())
        } else {
            read_file(sh, f)
        }
    };
    let (da, db) = match (read(&p.args[0]), read(&p.args[1])) {
        (Ok(x), Ok(y)) => (x, y),
        (Err(e), _) => {
            io.eprint(&format!("diff: {}: {e}\n", p.args[0]));
            return 2;
        }
        (_, Err(e)) => {
            io.eprint(&format!("diff: {}: {e}\n", p.args[1]));
            return 2;
        }
    };
    if da == db {
        return 0;
    }
    if p.has('q') {
        io.print(&format!("Files {} and {} differ\n", p.args[0], p.args[1]));
        return 1;
    }
    let ctx: usize = p.val('U').and_then(|v| v.parse().ok()).unwrap_or(3);
    let (la, na) = to_lines(&da);
    let (lb, nb) = to_lines(&db);
    io.print(&format!("--- {}\n+++ {}\n", p.args[0], p.args[1]));
    io.print(&unified(&la, &lb, ctx, na, nb));
    1
}
