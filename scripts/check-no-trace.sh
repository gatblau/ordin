#!/usr/bin/env bash
# Check that no term from a private list appears in the tracked files of this repository or of the
# `ordin-agents` checkout beside it.
#
# The list lives in the file named by ORDIN_TRACE_TERMS_FILE: one term per line, `#` comments and
# blank lines ignored, each matched case-insensitively as a fixed string. The list is private, so it
# must never be committed: a path inside either repository is refused, and a hit is reported as
# `file:line: term #N` without the term itself.
#
# Skipped, with a notice, when ORDIN_TRACE_TERMS_FILE is unset. Non-English localisation catalogues
# (every locale under crates/ordin-localisation/catalogues/ other than en-GB) and binary files are not
# scanned: the terms are English words, and another language may use the same spelling innocently.
#
# Usage: scripts/check-no-trace.sh [repository root]. ORDIN_AGENTS_DIR overrides the `ordin-agents`
# location (default: ../ordin-agents beside the root). Exit 0 when clean or skipped, 1 on any hit,
# 2 on a missing, unreadable or refused term file.
# bash 3.2 compatible: macOS ships it.

set -u

root="${1:-$(cd "$(dirname "$0")/.." && pwd)}"
root="$(cd "$root" && pwd -P)" || exit 2
agents="${ORDIN_AGENTS_DIR:-$root/../ordin-agents}"

if [ -z "${ORDIN_TRACE_TERMS_FILE:-}" ]; then
  echo "no-trace check skipped: ORDIN_TRACE_TERMS_FILE is not set"
  exit 0
fi

terms_file="$ORDIN_TRACE_TERMS_FILE"
if [ ! -f "$terms_file" ] || [ ! -r "$terms_file" ]; then
  echo "no-trace check: the term file named by ORDIN_TRACE_TERMS_FILE is missing or unreadable" >&2
  exit 2
fi

# The real path of the term file, with symbolic links in its folder and its name resolved.
real_path() {
  local p="$1" dir base target n=0
  while [ -L "$p" ] && [ $n -lt 40 ]; do
    dir="$(cd "$(dirname "$p")" && pwd -P)" || return 1
    target="$(readlink "$p")"
    case "$target" in
      /*) p="$target" ;;
      *) p="$dir/$target" ;;
    esac
    n=$((n + 1))
  done
  dir="$(cd "$(dirname "$p")" && pwd -P)" || return 1
  base="$(basename "$p")"
  echo "$dir/$base"
}

real_terms="$(real_path "$terms_file")" || {
  echo "no-trace check: cannot resolve the term file's path" >&2
  exit 2
}

inside() {
  case "$1/" in
    "$2"/*) return 0 ;;
  esac
  return 1
}

if inside "$real_terms" "$root"; then
  echo "no-trace check: refused, the term file lies inside this repository and must never be committed" >&2
  exit 2
fi
real_agents=""
if [ -d "$agents" ]; then
  real_agents="$(cd "$agents" && pwd -P)"
  if inside "$real_terms" "$real_agents"; then
    echo "no-trace check: refused, the term file lies inside ordin-agents and must never be committed" >&2
    exit 2
  fi
fi

# Load the terms: trim surrounding space, drop comments and blank lines.
terms=()
while IFS= read -r line || [ -n "$line" ]; do
  line="$(printf '%s' "$line" | sed -E 's/^[[:space:]]+//; s/[[:space:]]+$//')"
  case "$line" in
    '' | '#'*) continue ;;
  esac
  terms+=("$line")
done < "$terms_file"

if [ "${#terms[@]}" -eq 0 ]; then
  echo "no-trace check: the term file holds no terms; nothing to check"
  exit 0
fi

hits=0

# Scan the tracked files of one repository. $1 is its root, $2 the label printed before each path.
scan() {
  local repo="$1" label="$2" i n
  (
    cd "$repo" || exit 2
    git ls-files -z \
      | tr '\0' '\n' \
      | grep -Ev '^crates/ordin-localisation/catalogues/' \
      > "$tmp/files"
    git ls-files -z -- 'crates/ordin-localisation/catalogues/en-GB/' \
      | tr '\0' '\n' >> "$tmp/files"
    : > "$tmp/hits"
    [ -s "$tmp/files" ] || exit 0
    i=0
    while [ $i -lt "${#terms[@]}" ]; do
      n=$((i + 1))
      # -I skips binary files; -F fixed strings; -i case-insensitive; -n line numbers.
      tr '\n' '\0' < "$tmp/files" \
        | xargs -0 grep -IFin -e "${terms[$i]}" -- 2>/dev/null \
        | cut -d: -f1,2 \
        | sed "s|^|$label|; s|\$|: term #$n|" >> "$tmp/hits"
      i=$n
    done
  )
  if [ -s "$tmp/hits" ]; then
    cat "$tmp/hits"
    hits=$((hits + $(wc -l < "$tmp/hits")))
  fi
}

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

scan "$root" ""
if [ -n "$real_agents" ]; then
  scan "$real_agents" "ordin-agents/"
else
  echo "no-trace check: ordin-agents not found at $agents; scanned this repository only"
fi

if [ "$hits" -gt 0 ]; then
  echo "no-trace check: $hits hit(s)" >&2
  exit 1
fi
echo "no-trace check: clean (${#terms[@]} term(s))"
exit 0
