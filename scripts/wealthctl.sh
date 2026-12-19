#!/usr/bin/env bash
# wealthctl.sh — start/stop the wealth app and back up / restore its SQLite DB.
# Subcommands: start | stop | status | app-update | backup | list | restore <name>
# Env overrides: WEALTH_DB, WEALTH_ADDR, WEALTH_BACKUP_DIR.
set -euo pipefail

export PATH="$HOME/.cargo/bin:$HOME/Library/pnpm/bin:/opt/homebrew/bin:$PATH"

SCRIPT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/$(basename "${BASH_SOURCE[0]}")"
ROOT="$(dirname "$SCRIPT")/.."
cd "$ROOT"

DB="${WEALTH_DB:-data/wealth.db}"
# Deliberate home-Mac default: LAN-reachable (user asked for 0.0.0.0 so the app
# is reachable on the home network). WEALTH_ADDR still overrides. The backend
# binary itself stays loopback-only by default — do not "fix" this back.
ADDR="${WEALTH_ADDR:-0.0.0.0:8787}"
PORT="${ADDR##*:}"
BDIR="${WEALTH_BACKUP_DIR:-$HOME/Documents/backup/wealth-db}"
BACKEND_LOG="/tmp/wealth-backend-${PORT}.log"
OPLOG="/tmp/wealthctl-last-${PORT}.log"
LOCK="/tmp/.wealthctl-${PORT}.lock"
KEEP=7

log() { printf '%s %s\n' "$(date +%H:%M:%S)" "$*" >>"$OPLOG"; }

# Final line of a detached job; the foreground waiter greps for it.
finish() { # finish OK|FAIL <message...>
  local code=0 status="$1"
  shift
  [ "$status" = "FAIL" ] && code=1
  echo "$status $*"
  exit "$code"
}

healthy() { curl -sf -m 5 "http://127.0.0.1:$PORT/api/overview" >/dev/null 2>&1; }

listener_pids() { lsof -tiTCP:"$PORT" -sTCP:LISTEN 2>/dev/null || true; }

# Kill the cargo-run parent of a listener pid, but only if the parent is
# actually cargo — never a pkill -f pattern, which would hit every
# wealth-backend on the machine (live :8787 included).
kill_cargo_parent() {
  local pid="$1" ppid comm
  ppid="$(ps -o ppid= -p "$pid" 2>/dev/null | tr -d ' ')"
  [ -n "$ppid" ] || return 0
  comm="$(basename "$(ps -o comm= -p "$ppid" 2>/dev/null || true)" 2>/dev/null || true)"
  [ "$comm" = "cargo" ] && kill -TERM "$ppid" 2>/dev/null || true
}

do_stop() {
  local pids pid
  pids="$(listener_pids)"
  if [ -z "$pids" ]; then
    log "stop: not running on :$PORT"
    return 0
  fi
  # Graceful shutdown is SIGINT only (backend ctrl_c handler).
  for pid in $pids; do kill -INT "$pid" 2>/dev/null || true; done
  for _ in $(seq 1 10); do
    [ -z "$(listener_pids)" ] && break
    sleep 1
  done
  pids="$(listener_pids)"
  if [ -n "$pids" ]; then
    log "stop: SIGINT timed out, sending SIGTERM"
    for pid in $pids; do
      kill -TERM "$pid" 2>/dev/null || true
      kill_cargo_parent "$pid"
    done
    for _ in $(seq 1 5); do
      [ -z "$(listener_pids)" ] && break
      sleep 1
    done
  fi
  if [ -n "$(listener_pids)" ]; then
    log "stop: port $PORT still bound"
    return 1
  fi
  # Give the cargo parent a moment to exit after its child.
  sleep 1
  log "stop: port $PORT free"
  return 0
}

do_start() {
  if healthy; then
    log "start: already answering on 127.0.0.1:$PORT ($(lsof -nP -iTCP:"$PORT" -sTCP:LISTEN | awk 'NR==2{print $9}'))"
    return 0
  fi
  if [ -n "$(listener_pids)" ]; then
    log "start: port $PORT held by pid(s) $(listener_pids | tr '\n' ' ') but health check failed"
    return 1
  fi
  log "start: building frontend"
  (cd frontend && pnpm install --frozen-lockfile && pnpm build) >>"$OPLOG" 2>&1 || {
    log "start: frontend build failed"
    return 1
  }
  log "start: launching backend on $ADDR (log $BACKEND_LOG)"
  WEALTH_ADDR="$ADDR" nohup cargo run -p wealth-backend --bin wealth-backend >>"$BACKEND_LOG" 2>&1 </dev/null &
  local cargo_pid=$!
  disown
  for _ in $(seq 1 120); do
    healthy && break
    kill -0 "$cargo_pid" 2>/dev/null || { log "start: backend process exited early"; return 1; }
    sleep 1
  done
  healthy
}

lan_url() {
  local ip
  ip="$(ipconfig getifaddr en0 2>/dev/null || true)"
  [ -n "$ip" ] && echo "http://$ip:$PORT/" || echo "http://127.0.0.1:$PORT/"
}

integrity_ok() { [ "$(sqlite3 "$1" 'PRAGMA integrity_check;' 2>/dev/null)" = "ok" ]; }

# Escape a path for use inside a sqlite3 dot-command single-quoted string.
sqlite_quote() { printf %s "$1" | sed "s/'/''/g"; }

sqlite_backup() { # sqlite_backup <dest-file>
  sqlite3 "$DB" ".backup '$(sqlite_quote "$1")'"
}

fresh_name() { # fresh_name <prefix> — unique timestamped name
  local ts name
  while :; do
    ts="$(date +%Y%m%d-%H%M%S)"
    name="$1-$ts.db"
    [ -e "$BDIR/$name" ] || break
    sleep 1
  done
  echo "$name"
}

pool_files() { # pool_files <glob> — basenames, newest first
  local glob="$1" f
  shopt -s nullglob
  for f in "$BDIR"/$glob; do printf '%s\n' "${f##*/}"; done | sort -r
  shopt -u nullglob
  return 0
}

prune_pool() { # prune_pool <glob> — keep newest $KEEP (names sort chronologically)
  local f n=0
  while IFS= read -r f; do
    n=$((n + 1))
    [ "$n" -gt "$KEEP" ] && rm -f "$BDIR/$f" && log "pruned $f"
  done < <(pool_files "$1")
  return 0
}

# --- detached job bodies (WEALTHCTL_JOB=1) ---

job_start() {
  if healthy; then
    finish OK "already running on $(lsof -nP -iTCP:"$PORT" -sTCP:LISTEN | awk 'NR==2{print $9}') — $(lan_url)"
  fi
  do_start && finish OK "up at $(lan_url)" || finish FAIL "start failed — $(tail -n 5 "$OPLOG" 2>/dev/null | tr '\n' '|')"
}

take_normal_backup() { # echoes the backup file name; rc non-zero on failure
  local name
  name="$(fresh_name wealth)"
  sqlite_backup "$BDIR/$name" || return 1
  if ! integrity_ok "$BDIR/$name"; then
    rm -f "$BDIR/$name"
    return 1
  fi
  log "backup written: $name"
  prune_pool 'wealth-[0-9]*.db'
  echo "$name"
}

job_backup() {
  mkdir -p "$BDIR"
  do_stop || finish FAIL "could not stop app on :$PORT"
  local name
  name="$(take_normal_backup)" || finish FAIL "sqlite3 .backup failed or integrity_check failed"
  if do_start; then
    finish OK "backup $name; app up at $(lan_url)"
  else
    finish FAIL "backup $name written but restart failed — $(tail -n 5 "$OPLOG" 2>/dev/null | tr '\n' '|')"
  fi
}

job_restore() {
  local name="$1" src safety
  case "$name" in
    */*) finish FAIL "restore name must be a file in the backup dir, got: $name" ;;
  esac
  case "$name" in
    wealth-pre-restore-[0-9]*.db | wealth-[0-9]*.db) ;;
    *) finish FAIL "restore name must match wealth-YYYYMMDD-HHMMSS.db or wealth-pre-restore-*.db, got: $name" ;;
  esac
  src="$BDIR/$name"
  [ -f "$src" ] || finish FAIL "no such backup: $name"
  integrity_ok "$src" || finish FAIL "$name fails integrity_check; DB untouched"
  do_stop || finish FAIL "could not stop app on :$PORT"
  safety="$(fresh_name wealth-pre-restore)"
  sqlite_backup "$BDIR/$safety" || finish FAIL "safety backup failed; DB untouched"
  log "safety backup: $safety"
  cp "$src" "$DB.tmp" && mv "$DB.tmp" "$DB" && rm -f "$DB-journal" || finish FAIL "copy failed; safety backup $safety"
  if do_start && healthy; then
    prune_pool 'wealth-pre-restore-*.db'
    finish OK "restored $name; safety backup $safety; app up at $(lan_url)"
  fi
  log "post-restore start failed; rolling back to $safety"
  do_stop || true
  cp "$BDIR/$safety" "$DB.tmp" && mv "$DB.tmp" "$DB" && rm -f "$DB-journal"
  do_start || true
  finish FAIL "restored-back $safety — restore of $name failed, previous DB put back"
}

job_app_update() {
  mkdir -p "$BDIR"
  # Preflight: everything that can fail without touching the app or checkout.
  [ "$(git symbolic-ref --short HEAD 2>/dev/null)" = "main" ] || finish FAIL "not on branch main; app and checkout untouched"
  [ -z "$(git status --porcelain)" ] || finish FAIL "checkout has uncommitted or untracked files; app and checkout untouched"
  GIT_SSH_COMMAND="ssh -o BatchMode=yes" git fetch origin >>"$OPLOG" 2>&1 || finish FAIL "git fetch failed; app and checkout untouched"
  local head_sha remote_sha ncommits name
  head_sha="$(git rev-parse HEAD)"
  remote_sha="$(git rev-parse origin/main)"
  if [ "$head_sha" = "$remote_sha" ]; then
    finish OK "already up to date at ${head_sha:0:7}"
  fi
  git merge-base --is-ancestor HEAD origin/main || finish FAIL "diverged from origin/main; app and checkout untouched"
  ncommits="$(git rev-list --count HEAD..origin/main)"
  do_stop || finish FAIL "could not stop app on :$PORT; checkout untouched"
  name="$(take_normal_backup)" || finish FAIL "pre-update backup failed; app left stopped"
  if ! git pull --ff-only origin main >>"$OPLOG" 2>&1; then
    finish FAIL "pull failed ${head_sha:0:7}..${remote_sha:0:7}; backup $name; app left stopped — see $OPLOG"
  fi
  if do_start && healthy; then
    finish OK "updated ${head_sha:0:7}..${remote_sha:0:7} ($ncommits commit$([ "$ncommits" -eq 1 ] || echo s)); backup $name; app up at $(lan_url)"
  else
    finish FAIL "start failed ${head_sha:0:7}..${remote_sha:0:7}; backup $name; app left stopped — $(tail -n 5 "$OPLOG" 2>/dev/null | tr '\n' '|')"
  fi
}

# --- entry ---

cmd="${1:-}"
if [ "${WEALTHCTL_JOB:-}" = "1" ]; then
  mkdir -p "$BDIR"
  if ! mkdir "$LOCK" 2>/dev/null; then
    echo "FAIL another wealthctl operation is in progress (lock $LOCK)"
    exit 1
  fi
  trap 'rmdir "$LOCK" 2>/dev/null || true' EXIT
  "job_${cmd//-/_}" "${2:-}"
fi

case "$cmd" in
  start | backup | restore | app-update)
    [ "$cmd" = "restore" ] && [ -z "${2:-}" ] && { echo "FAIL restore needs a backup name — run: $0 list" >&2; exit 1; }
    mkdir -p "$BDIR"
    : >"$OPLOG"
    WEALTHCTL_JOB=1 nohup "$SCRIPT" "$cmd" "${2:-}" >>"$OPLOG" 2>&1 </dev/null &
    disown
    for _ in $(seq 1 150); do
      line="$(grep -E '^(OK|FAIL) ' "$OPLOG" 2>/dev/null | tail -n 1 || true)"
      if [ -n "$line" ]; then
        echo "$line"
        case "$line" in OK*) exit 0 ;; *) exit 1 ;; esac
      fi
      sleep 1
    done
    echo "still running — run wealthctl.sh status"
    exit 0
    ;;
  stop)
    if do_stop; then echo "OK stopped (:$PORT free)"; else echo "FAIL port $PORT still bound" >&2; exit 1; fi
    ;;
  status)
    if healthy; then
      echo "OK answering on 127.0.0.1:$PORT"
      lsof -nP -iTCP:"$PORT" -sTCP:LISTEN | awk 'NR>1{print "  pid", $2, $1, "bound", $9}'
      echo "  LAN $(lan_url)"
    else
      p="$(listener_pids)"
      echo "down on :$PORT${p:+ (listener pid $p but health check failed)}"
    fi
    echo "  last op log ($OPLOG):"
    tail -n 8 "$OPLOG" 2>/dev/null | sed 's/^/  /' || true
    ;;
  list)
    echo "normal backups (keep $KEEP):"
    while IFS= read -r f; do
      stat -f '  %N  %z bytes  %Sm' "$BDIR/$f"
    done < <(pool_files 'wealth-[0-9]*.db')
    echo "pre-restore safety backups (keep $KEEP):"
    while IFS= read -r f; do
      stat -f '  %N  %z bytes  %Sm' "$BDIR/$f"
    done < <(pool_files 'wealth-pre-restore-*.db')
    ;;
  *)
    echo "usage: $0 start|stop|status|backup|list|restore <name>|app-update" >&2
    exit 2
    ;;
esac
