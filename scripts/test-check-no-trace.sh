#!/usr/bin/env bash
# Test scripts/check-no-trace.sh against scratch repositories in a temporary folder:
# a planted term fails, its removal passes, an unset term file skips, and a term file inside the
# repository is refused. A planted term in a non-English catalogue is ignored.
#
# Usage: scripts/test-check-no-trace.sh. Exit 0 when every case passes.

set -u

check="$(cd "$(dirname "$0")" && pwd -P)/check-no-trace.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failed=0

expect() {
  local name="$1" want="$2" got="$3"
  if [ "$want" = "$got" ]; then
    echo "ok   $name"
  else
    echo "FAIL $name: want exit $want, got $got"
    failed=1
  fi
}

mkrepo() {
  mkdir -p "$1"
  git -C "$1" init -q
  git -C "$1" config user.email test@example.invalid
  git -C "$1" config user.name test
}

repo="$work/ordin"
agents="$work/ordin-agents"
mkrepo "$repo"
mkrepo "$agents"
mkdir -p "$repo/crates/ordin-localisation/catalogues/fr-FR" "$repo/crates/ordin-localisation/catalogues/en-GB"
echo "ordinary text" > "$repo/notes.txt"
echo "zzplantedterm en français" > "$repo/crates/ordin-localisation/catalogues/fr-FR/x.ftl"
echo "plain" > "$repo/crates/ordin-localisation/catalogues/en-GB/x.ftl"
echo "readme" > "$agents/README.md"
git -C "$repo" add -A && git -C "$repo" commit -qm init
git -C "$agents" add -A && git -C "$agents" commit -qm init

terms="$work/private/terms.txt"
mkdir -p "$work/private"
printf '# private list\n\nzzotherterm\nZZPlantedTerm\n' > "$terms"

run() { ORDIN_AGENTS_DIR="$agents" "$@" >"$work/out" 2>&1; echo $?; }

expect "unset skips" 0 "$(env -u ORDIN_TRACE_TERMS_FILE ORDIN_AGENTS_DIR="$agents" "$check" "$repo" >"$work/out" 2>&1; echo $?)"
grep -q skipped "$work/out" || { echo "FAIL unset skips: no notice"; failed=1; }

expect "clean passes (non-English catalogue ignored)" 0 "$(ORDIN_TRACE_TERMS_FILE="$terms" run "$check" "$repo")"

echo "a line with zzplantedterm inside" >> "$repo/notes.txt"
git -C "$repo" add notes.txt
expect "planted term fails" 1 "$(ORDIN_TRACE_TERMS_FILE="$terms" run "$check" "$repo")"
grep -q 'notes.txt:2: term #2' "$work/out" || { echo "FAIL planted term: no file:line report"; failed=1; }
if grep -qi zzplantedterm "$work/out"; then echo "FAIL planted term: output names the term"; failed=1; fi

git -C "$repo" checkout -q -- notes.txt 2>/dev/null; git -C "$repo" reset -q; git -C "$repo" checkout -q -- notes.txt
expect "removed term passes" 0 "$(ORDIN_TRACE_TERMS_FILE="$terms" run "$check" "$repo")"

echo "zzplantedterm" > "$agents/skill.md"
git -C "$agents" add skill.md
expect "planted term in ordin-agents fails" 1 "$(ORDIN_TRACE_TERMS_FILE="$terms" run "$check" "$repo")"
grep -q 'ordin-agents/skill.md:1: term #2' "$work/out" || { echo "FAIL agents hit: no report"; failed=1; }
git -C "$agents" rm -qf skill.md

expect "missing file fails" 2 "$(ORDIN_TRACE_TERMS_FILE="$work/none.txt" run "$check" "$repo")"

cp "$terms" "$repo/terms.txt"
expect "in-repo path refused" 2 "$(ORDIN_TRACE_TERMS_FILE="$repo/terms.txt" run "$check" "$repo")"
ln -s "$repo/terms.txt" "$work/private/link.txt"
expect "symlink into repo refused" 2 "$(ORDIN_TRACE_TERMS_FILE="$work/private/link.txt" run "$check" "$repo")"
cp "$terms" "$agents/terms.txt"
expect "in-agents path refused" 2 "$(ORDIN_TRACE_TERMS_FILE="$agents/terms.txt" run "$check" "$repo")"

exit $failed
