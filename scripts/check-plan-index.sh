#!/usr/bin/env bash
# Check docs/wip/plan/00-index.md against the shape the /plan-index command owns.
#
# The index is a derived roll-up of every plan in docs/wip/plan/. It is maintained only through
# /plan-index (build, update <NN>, add <NN>); this script catches a row edited by hand. It checks:
#   - the Status legend lists the eight glyphs, ↗ among them;
#   - each roll-up row has seven cells: plan link, title, scope, done, phase strip, open FUs, committed;
#   - the title is the plan file's H1, without its number prefix;
#   - the phase strip holds one legend glyph per distinct phase of the plan (a "Phase N result"
#     heading, or a phase listed again in the trail, is not another phase) (↗ always names a plan:
#     ↗41, or ↗? when the destination is unverified);
#   - Done is <count of ✅>/<phase count>;
#   - Committed is ✅ <hash>, partial (<hash>), ⬜ working tree, or —;
#   - Open FUs starts with a count (or —);
#   - every row has a Plan state entry "- **NN** — …".
#
# Usage: scripts/check-plan-index.sh [index path] [plan numbers, comma-separated]. With plan numbers,
# only those rows are checked (the hook passes the rows an edit changed). Exit 0 when clean, 1 on any
# finding, 2 when the index is missing. Findings print one per line as "PLAN-INDEX <plan> <rule>: <detail>".
set -u
index="${1:-docs/wip/plan/00-index.md}"
if [ ! -f "$index" ]; then
  echo "PLAN-INDEX index missing: $index" >&2
  exit 2
fi
exec python3 -I - "$index" "${2:-}" <<'PY'
import os, re, sys

index = sys.argv[1]
only = {n for n in sys.argv[2].split(",") if n} if len(sys.argv) > 2 else set()
plan_dir = os.path.dirname(index)
text = open(index, encoding="utf-8").read()
lines = text.split("\n")
findings = []

def finding(plan, rule, detail):
    findings.append(f"PLAN-INDEX {plan} {rule}: {detail}")

GLYPHS = ["✅", "🟡", "⏳", "⏸", "↗", "🔒", "⬜", "❔"]
legend = text.split("## Status legend", 1)
if len(legend) < 2:
    finding("--", "legend", "no '## Status legend' section")
else:
    head = legend[1].split("\n## ", 1)[0]
    for g in GLYPHS:
        if f"| {g} |" not in head:
            finding("--", "legend", f"glyph {g} missing from the legend")

TOKEN = re.compile(r"↗(\d+|\?)|✅|🟡|⏳|⏸|🔒|⬜|❔")
COMMITTED = re.compile(r"^(—|⬜ working tree|✅ [0-9a-f]{7,40}|partial \([0-9a-f]{7,40}\))$")
FUS = re.compile(r"^(—|\d+)\b")
ROW = re.compile(r"^\| \[(\d+)\]\(([^)]+)\) \|")

def strip_tokens(strip):
    out, at = [], 0
    s = strip.replace(" ", "")
    while at < len(s):
        m = TOKEN.match(s, at)
        if not m:
            return None, s[at:]
        out.append(m.group(0))
        at = m.end()
    return out, ""

state = set(re.findall(r"^- \*\*(\d+)\*\* — ", text, re.M))
for line in lines:
    m = ROW.match(line)
    if not m:
        continue
    num, file = m.group(1), m.group(2)
    if only and num not in only:
        continue
    cells = [c.strip() for c in line.strip().strip("|").split("|")]
    if len(cells) != 7:
        finding(num, "cells", f"{len(cells)} cells, expected 7")
        continue
    _, title, _, done, strip, fus, committed = cells
    path = os.path.join(plan_dir, file)
    if not os.path.isfile(path):
        finding(num, "file", f"{file} does not exist")
        continue
    body = open(path, encoding="utf-8").read()
    h1 = next((l[2:].strip() for l in body.split("\n") if l.startswith("# ")), "")
    h1 = re.sub(r"^(Plan )?\d+\s*[—-]\s*", "", h1)
    if title != h1:
        finding(num, "title", f"'{title}' is not the plan's H1 '{h1}'")
    # One phase per distinct id: a "Phase N result" heading and a phase listed again in the trail
    # are the same phase, not another one.
    ids = re.findall(r"^#{3,4} Phase ([0-9]+[A-Za-z]?)\b(?! result)", body, re.M)
    phases = len(dict.fromkeys(i.upper() for i in ids))
    tokens, rest = strip_tokens(strip)
    if tokens is None:
        finding(num, "glyph", f"'{rest[:12]}' is not a legend glyph (↗ needs a plan number)")
    else:
        if len(tokens) != phases:
            finding(num, "strip", f"{len(tokens)} glyphs for {phases} phases")
        want = f"{tokens.count('✅')}/{phases}"
        if done != want:
            finding(num, "done", f"'{done}', expected '{want}'")
    if not FUS.match(fus):
        finding(num, "fus", f"'{fus}' does not start with a count")
    if not COMMITTED.match(committed):
        finding(num, "committed", f"'{committed}' is free text")
    if num not in state:
        finding(num, "state", "no Plan state entry")

for f in findings:
    print(f)
sys.exit(1 if findings else 0)
PY
