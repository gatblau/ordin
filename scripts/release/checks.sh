#!/usr/bin/env bash
# make release-checks: every check a release needs, in one command from the Mac, on the commit checked out.
# It runs the gate (make gate-record) on the test server and the Windows journeys at the same time, then
# shares both records (refs/notes/ordin-gate, refs/notes/ordin-journeys) with origin and the test server,
# so `make release-full` reads them with nothing more to do.
#
#   CHECKS_SERVER        the test server; default andres@192.168.0.21. Its ~/ordin is the git remote
#                        CHECKS_REMOTE (default testbox) of this repository.
#   CHECKS_GATE_DIR      the gate's checkout there; default ordin-gate (in its home).
#   CHECKS_ONLY=gate|journeys  run one of the two.
#
# The gate keeps its compiled code between runs in ~/.cache/ordin-gate on the server, so a run after a
# small change rebuilds only what changed. The screens' packages are installed afresh from their lock file,
# so the gate never runs with older ones. Logs land in target/release-checks/<commit>/.
set -euo pipefail
. "$(dirname "$0")/lib.sh"
load_conf

SERVER="${CHECKS_SERVER:-andres@192.168.0.21}"
REMOTE="${CHECKS_REMOTE:-testbox}"
GATE_DIR="${CHECKS_GATE_DIR:-ordin-gate}"
ONLY="${CHECKS_ONLY:-}"
[ -z "$(git -C "$ROOT" status --porcelain)" ] || die "this checkout has changes; the checks run on a clean commit. Nothing was run."
COMMIT="$(git -C "$ROOT" rev-parse HEAD)"
LOGS="$ROOT/target/release-checks/$COMMIT"
mkdir -p "$LOGS"

# The bundled agents at the release's commit travel with the code: journeys-windows reads them from here.
SOURCE="${RELEASE_BUNDLED_AGENTS_SOURCE:-}"
case "$SOURCE" in ""|/*) ;; *) SOURCE="$ROOT/$SOURCE" ;; esac
git -C "$ROOT" fetch -q "$SOURCE" '+HEAD:refs/journeys/agents/HEAD' '+refs/heads/*:refs/journeys/agents/heads/*' \
  || die "could not read the bundled agents from $SOURCE"
note "sending $COMMIT and the bundled agents to the test server"
git -C "$ROOT" push -q -f "$REMOTE" "$COMMIT:refs/heads/release-checks" '+refs/journeys/*:refs/journeys/*' \
  || die "could not push to $REMOTE"

run_gate() {
  # shellcheck disable=SC2087
  ssh -o BatchMode=yes "$SERVER" bash -s <<EOF
set -euo pipefail
git -C ~/ordin-agents fetch -q ~/ordin '+refs/journeys/agents/*:refs/remotes/journeys/*'
cd ~/$GATE_DIR
git fetch -q ~/ordin release-checks
git checkout -q -f $COMMIT
git clean -fdq
mkdir -p ~/.cache/ordin-gate/target ~/.cache/ordin-gate/cargo-home
docker run --rm --ulimit nofile=65536:65536 --user \$(id -u):\$(id -g) --group-add \$(stat -c %g /var/run/docker.sock) \
  -v "\$PWD":/work -w /work -v ~/ordin-agents:/ordin-agents \
  -v ~/.cache/ordin-gate/target:/tmp/target -v ~/.cache/ordin-gate/cargo-home:/tmp/cargo-home \
  -e CARGO_HOME=/tmp/cargo-home -e CARGO_TARGET_DIR=/tmp/target -e HOME=/tmp \
  -e DOCKER_HOST=unix:///var/run/docker.sock -v /var/run/docker.sock:/var/run/docker.sock \
  --network host ordin-ci:1.101 sh -c 'npm --prefix apps/desktop/ui ci --no-audit --no-fund && make gate-record'
EOF
}

run_journeys() {
  JOURNEYS_WINDOWS_SSH="${JOURNEYS_WINDOWS_SSH:-ssh -J $SERVER -p 2222 ordin@127.0.0.1}" COMMIT="$COMMIT" \
    "$ROOT/scripts/journeys-windows.sh"
}

GATE=0; JOURNEYS=0; START=$(date +%s)
if [ "$ONLY" != journeys ]; then
  note "gate: running on $SERVER (log: $LOGS/gate.log)"
  run_gate > "$LOGS/gate.log" 2>&1 & GATE_PID=$!
fi
if [ "$ONLY" != gate ]; then
  note "journeys: running on the Windows machine (log: $LOGS/journeys.log)"
  run_journeys > "$LOGS/journeys.log" 2>&1 & JOURNEYS_PID=$!
fi
[ -z "${GATE_PID:-}" ] || wait "$GATE_PID" || GATE=$?
[ -z "${JOURNEYS_PID:-}" ] || wait "$JOURNEYS_PID" || JOURNEYS=$?

# Bring the gate's record here, then share both records where the release and the Windows machine read them.
if [ "$ONLY" != journeys ] && [ "$GATE" -eq 0 ]; then
  git -C "$ROOT" fetch -q "$SERVER:$GATE_DIR" "+$GATE_NOTES_REF:$GATE_NOTES_REF" \
    || die "the gate passed but its record could not be fetched from $SERVER:$GATE_DIR"
fi
for ref in "$GATE_NOTES_REF" "$JOURNEYS_NOTES_REF"; do
  git -C "$ROOT" rev-parse -q --verify "$ref" >/dev/null || continue
  for r in origin "$REMOTE"; do
    git -C "$ROOT" push -q -f "$r" "$ref:$ref" || note "could not push $ref to $r"
  done
done

MINS=$(( ($(date +%s) - START) / 60 ))
[ "$ONLY" = journeys ] || { [ "$GATE" -eq 0 ] && note "gate: passed" || { note "gate: FAILED — last lines:"; tail -25 "$LOGS/gate.log" >&2; }; }
[ "$ONLY" = gate ] || { [ "$JOURNEYS" -eq 0 ] && note "journeys: passed" || { note "journeys: FAILED — last lines:"; tail -25 "$LOGS/journeys.log" >&2; }; }
[ "$GATE" -eq 0 ] && [ "$JOURNEYS" -eq 0 ] || die "release-checks failed on $COMMIT after ${MINS} min"
note "release-checks passed on $COMMIT in ${MINS} min; next: make release-full VERSION=<version> RELEASE_CHANNEL=test"
