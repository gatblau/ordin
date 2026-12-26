#!/bin/sh
# What the team server's container runs: it sets the server up on its first start, then starts it.
#
#   ordin-team start                  set up what is missing, then run the server
#   ordin-team invite [ROLE] [TEAM]   print a pairing line; ROLE is owner (default), member or reader
#   ordin-team ANYTHING ELSE          passed to ordin-server as it is, such as `setup team list`
#
# Read by this script:
#   ORDIN_TEAM_NAME                   the first team, created when it is missing (default: Demo)
#   ORDIN_TEAM_LISTEN_ADDRESS         default: this container's own address; loopback or private only
#   ORDIN_TEAM_LISTEN_PORT            default: 8443
#   ORDIN_TEAM_PUBLIC_HOST, _PORT     where desktops reach the server, written into the pairing line
#   ORDIN_TEAM_CERTIFICATE_FILE, ORDIN_TEAM_CERTIFICATE_KEY_FILE, ORDIN_SECRETS_KEY_FILE
#   ORDIN_TEAM_KEYS_DIR               set: any of those three files that is unset is made and kept here
# Read by ordin-server: ORDIN_TEAM_DATABASE_URL or ORDIN_TEAM_DATABASE_URL_FILE, ORDIN_LOG_LEVEL.
set -eu
umask 077

port="${ORDIN_TEAM_LISTEN_PORT:-8443}"
team="${ORDIN_TEAM_NAME:-Demo}"

if [ -n "${ORDIN_TEAM_KEYS_DIR:-}" ]; then
  : "${ORDIN_SECRETS_KEY_FILE:=$ORDIN_TEAM_KEYS_DIR/secrets.key}"
  : "${ORDIN_TEAM_CERTIFICATE_FILE:=$ORDIN_TEAM_KEYS_DIR/tls.crt}"
  : "${ORDIN_TEAM_CERTIFICATE_KEY_FILE:=$ORDIN_TEAM_KEYS_DIR/tls.key}"
  export ORDIN_SECRETS_KEY_FILE
fi

fail() {
  echo "ordin-team: $*" >&2
  exit 1
}

make_keys() {
  [ -n "${ORDIN_TEAM_KEYS_DIR:-}" ] || return 0
  if [ ! -s "$ORDIN_SECRETS_KEY_FILE" ]; then
    openssl rand -out "$ORDIN_SECRETS_KEY_FILE" 32
  fi
  # Desktops recognise the certificate by its fingerprint, so a new one means pairing again.
  if [ ! -s "$ORDIN_TEAM_CERTIFICATE_FILE" ] || [ ! -s "$ORDIN_TEAM_CERTIFICATE_KEY_FILE" ]; then
    openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 3650 \
      -subj "/CN=ordin-team-server" -addext "subjectAltName=DNS:ordin-team-server" \
      -keyout "$ORDIN_TEAM_CERTIFICATE_KEY_FILE" -out "$ORDIN_TEAM_CERTIFICATE_FILE" 2>/dev/null ||
      fail "the certificate could not be made in $ORDIN_TEAM_KEYS_DIR"
  fi
}

# `setup profile team` answers SERVER_PROFILE_IMMUTABLE once it has been done. Anything else is tried
# again for a minute, as the database may still be starting.
choose_profile() {
  tries=0
  while :; do
    if said="$(ordin-server setup profile team 2>&1)"; then return 0; fi
    case "$said" in *SERVER_PROFILE_IMMUTABLE*) return 0 ;; esac
    tries=$((tries + 1))
    [ "$tries" -lt 30 ] || fail "the server could not be set up: $said"
    sleep 2
  done
}

create_team() {
  if said="$(ordin-server setup team create "$team" 2>&1)"; then return 0; fi
  case "$said" in *"There is already a team called"*) return 0 ;; esac
  fail "the team could not be created: $said"
}

start() {
  make_keys
  [ -n "${ORDIN_TEAM_CERTIFICATE_FILE:-}" ] && [ -n "${ORDIN_TEAM_CERTIFICATE_KEY_FILE:-}" ] ||
    fail "set ORDIN_TEAM_KEYS_DIR, or ORDIN_TEAM_CERTIFICATE_FILE and ORDIN_TEAM_CERTIFICATE_KEY_FILE"
  choose_profile
  # At every start: a container's address changes.
  address="${ORDIN_TEAM_LISTEN_ADDRESS:-$(hostname -i | cut -d' ' -f1)}"
  ordin-server setup listen --address "$address" --port "$port" \
    --certificate "$ORDIN_TEAM_CERTIFICATE_FILE" --key "$ORDIN_TEAM_CERTIFICATE_KEY_FILE"
  create_team
  exec ordin-server start
}

# The server writes the address it listens on into the pairing line: the container's own, which no
# desktop can reach. The desktop checks the certificate's fingerprint, never the host name, so the
# address can be replaced.
invite() {
  role="${1:-owner}"
  said="$(ordin-server setup team invite "${2:-$team}" --role "$role")" || exit 1
  host="${ORDIN_TEAM_PUBLIC_HOST:-}"
  if [ -z "$host" ]; then
    printf '%s\n' "$said"
    return 0
  fi
  case "$host" in
    *[!A-Za-z0-9.:-]*) fail "ORDIN_TEAM_PUBLIC_HOST is not a host name or an address" ;;
    *:*) host="[$host]" ;;
  esac
  printf '%s\n' "$said" |
    sed -E "s/^ordin-pair:1:.*:[0-9]+:([0-9a-f]{64}:[A-Z0-9]+)\$/ordin-pair:1:$host:${ORDIN_TEAM_PUBLIC_PORT:-$port}:\\1/"
}

case "${1:-start}" in
  start) start ;;
  invite) shift; invite "$@" ;;
  *) exec ordin-server "$@" ;;
esac
