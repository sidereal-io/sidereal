#!/bin/sh
# Checks how `sh scripts/dev.sh` supervises its two workers, without the
# real server or web shell: a scratch copy of the script runs stub cargo
# and pnpm commands. Each case runs under dash and bash --posix, once
# with setsid on PATH and once with only the perl fallback.
#
# Then it checks the server worker's config file, .workspace/dev/sidereal.toml
# inside the scratch copy: first with the stub cargo, for the file it writes
# or keeps and the arguments and environment the server gets, then with the
# built server and the PostgreSQL fixture, for what the server does.
#
#   cargo build --manifest-path server/Cargo.toml -p sidereal-server
#   sh scripts/dev-supervisor-check.sh
#
# Needs perl: it starts the supervisor with SIGINT restored, because a
# background job of a non-interactive shell starts with SIGINT ignored.
# The real-server phase needs the built sidereal-server, a running
# fixture (`mise run db-up`) and nothing on ports 5000, 5905 or 5906.
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd -P)
command -v perl >/dev/null 2>&1 || { echo "dev-supervisor-check: perl is required" >&2; exit 1; }

fx=$(mktemp -d "${TMPDIR:-/tmp}/dev-supervisor-check.XXXXXX")
cleanup() {
  # A failing case can leave stub processes behind; stop them.
  if [ -f "$fx/pids" ]; then
    # shellcheck disable=SC2046
    kill -KILL $(cat "$fx/pids") 2>/dev/null || :
  fi
  rm -rf "$fx"
}
trap cleanup EXIT
trap 'exit 130' HUP INT TERM

mkdir -p "$fx/app/scripts" "$fx/app/web" "$fx/app/server/scripts" "$fx/bin" "$fx/nosetsid" "$fx/real"
cp "$root/scripts/dev.sh" "$fx/app/scripts/dev.sh"
# The fixture stub prints $STUB_FIXTURE_URL as the runtime database's URL.
STUB_FIXTURE_URL='postgresql://fixture_runtime:fixture_runtime@127.0.0.1:1/stub?sslmode=disable'
export STUB_FIXTURE_URL
cat >"$fx/app/server/scripts/db-fixture.sh" <<'EOF'
#!/bin/sh
[ "$1" = url ] || exit 1
printf '%s\n' "$STUB_FIXTURE_URL"
EOF
# Each stub records its PID, then runs the case's script for that worker.
# The cargo stub also records each call; a build call exits with
# $STUB_BUILD, 0 by default, and starts nothing.
cat >"$fx/bin/cargo" <<'EOF'
#!/bin/sh
echo "$*" >>"$FX/cargo-calls"
[ "$1" = build ] && exit "${STUB_BUILD:-0}"
echo $$ >>"$FX/pids"
eval "$STUB_SERVER"
EOF
cat >"$fx/bin/pnpm" <<'EOF'
#!/bin/sh
[ "$1" = install ] && exit 0
echo $$ >>"$FX/pids"
eval "$STUB_WEB"
EOF
chmod +x "$fx/bin/cargo" "$fx/bin/pnpm"
# The perl route: a PATH with only the commands the script and stubs need.
for tool in sh dirname mktemp rm sleep perl cat sed head mkdir; do
  ln -s "$(command -v "$tool")" "$fx/nosetsid/$tool"
done
ln -s "$fx/bin/cargo" "$fx/bin/pnpm" "$fx/nosetsid/"

failures=0
fail() {
  echo "FAIL [$label]: $*" >&2
  failures=$((failures + 1))
}

# start SHELL...: starts the supervisor in the background as $sup.
start() {
  : >"$fx/pids"
  : >"$fx/cargo-calls"
  rm -f "$fx/child"
  (cd "$fx/app" && PATH=$route_path exec perl -e '$SIG{INT} = "DEFAULT"; exec @ARGV or die' "$@" scripts/dev.sh) \
    >"$fx/log" 2>&1 &
  sup=$!
}

# finish: waits up to 15 seconds for the supervisor; sets $status.
finish() {
  tries=0
  while kill -0 "$sup" 2>/dev/null && [ "$tries" -lt 150 ]; do
    sleep 0.1
    tries=$((tries + 1))
  done
  if kill -0 "$sup" 2>/dev/null; then
    fail "the supervisor was still running after 15 seconds"
    kill -KILL "$sup" 2>/dev/null || :
  fi
  status=0
  wait "$sup" || status=$?
}

# gone PID: true once PID has stopped, allowing a second for reaping.
gone() {
  tries=0
  while kill -0 "$1" 2>/dev/null; do
    [ "$tries" -lt 10 ] || return 1
    sleep 0.1
    tries=$((tries + 1))
  done
}

# Both workers stop well inside one poll of the supervisor.
exit_status() { # NAME SERVER WEB EXPECTED
  label="$shell_name, $route: $1"
  STUB_SERVER=$2 STUB_WEB=$3 FX=$fx
  export STUB_SERVER STUB_WEB FX
  # shellcheck disable=SC2086
  start $shell
  finish
  [ "$status" -eq "$4" ] || fail "exit status $status, expected $4"
}

finished_worker_child() {
  label="$shell_name, $route: a finished worker's child stops"
  STUB_SERVER='exec sleep 30'
  STUB_WEB='sleep 30 & echo $! >"$FX/child"; echo $! >>"$FX/pids"; exit 23'
  FX=$fx
  export STUB_SERVER STUB_WEB FX
  # shellcheck disable=SC2086
  start $shell
  finish
  [ "$status" -eq 23 ] || fail "exit status $status, expected 23"
  [ -s "$fx/child" ] || { fail "the web stub started no child"; return; }
  gone "$(cat "$fx/child")" || fail "the web worker's child outlived the supervisor"
}

interrupt_detached_descendant() {
  label="$shell_name, $route: Ctrl-C stops a detached descendant"
  STUB_SERVER='exec sleep 30'
  # The subshell exits at once, so its sleep is reparented away from the worker.
  STUB_WEB='(sleep 30 & echo $! >"$FX/child"; echo $! >>"$FX/pids"); exec sleep 30'
  FX=$fx
  export STUB_SERVER STUB_WEB FX
  # shellcheck disable=SC2086
  start $shell
  tries=0
  until [ -s "$fx/child" ] || [ "$tries" -ge 50 ]; do sleep 0.1; tries=$((tries + 1)); done
  sleep 0.3
  kill -INT "$sup"
  finish
  [ "$status" -eq 130 ] || fail "exit status $status, expected 130"
  [ -s "$fx/child" ] || { fail "the web stub started no child"; return; }
  gone "$(cat "$fx/child")" || fail "the detached descendant outlived the supervisor"
}

server_builds_the_helper_first() {
  label="$shell_name, $route: the server worker builds both binaries, then runs"
  STUB_SERVER='exit 0' STUB_WEB='exec sleep 30' FX=$fx
  export STUB_SERVER STUB_WEB FX
  # shellcheck disable=SC2086
  start $shell
  finish
  [ "$status" -eq 0 ] || fail "exit status $status, expected 0"
  build=$(sed -n 1p "$fx/cargo-calls")
  run=$(sed -n 2p "$fx/cargo-calls")
  case "$build" in
    build*--bin\ sidereal-server*--bin\ sidereal-preview-worker*) ;;
    *) fail "the first cargo call was '$build', not a build of both binaries" ;;
  esac
  case "$run" in
    run\ -p\ sidereal-server*) ;;
    *) fail "the second cargo call was '$run', not the server's run" ;;
  esac
}

failed_build_runs_no_server() {
  label="$shell_name, $route: a failed build starts no server"
  STUB_SERVER='exit 0' STUB_WEB='exec sleep 30' STUB_BUILD=9 FX=$fx
  export STUB_SERVER STUB_WEB STUB_BUILD FX
  # shellcheck disable=SC2086
  start $shell
  finish
  unset STUB_BUILD
  [ "$status" -eq 9 ] || fail "exit status $status, expected 9"
  [ "$(wc -l <"$fx/cargo-calls" | tr -d ' ')" -eq 1 ] || fail "cargo ran after the failed build"
}

shells=
command -v dash >/dev/null 2>&1 && shells="dash"
command -v bash >/dev/null 2>&1 && shells="$shells bash"
[ -n "$shells" ] || { echo "dev-supervisor-check: needs dash or bash" >&2; exit 1; }
[ -z "${shells##*dash*}" ] || echo "dev-supervisor-check: no dash here; running bash --posix only" >&2

for shell_name in $shells; do
  case "$shell_name" in
    dash) shell=$(command -v dash) ;;
    bash) shell="$(command -v bash) --posix" ;;
  esac
  for route in setsid perl; do
    if [ "$route" = setsid ]; then
      command -v setsid >/dev/null 2>&1 || continue
      route_path="$fx/bin:$PATH"
    else
      route_path="$fx/nosetsid"
    fi
    exit_status "the web shell fails, then the server stops cleanly" \
      'sleep 0.4; exit 0' 'sleep 0.1; exit 23' 23
    exit_status "the server stops cleanly, then the web shell fails" \
      'sleep 0.1; exit 0' 'sleep 0.4; exit 23' 23
    exit_status "the web shell fails, then the server fails" \
      'sleep 0.4; exit 7' 'sleep 0.1; exit 23' 23
    exit_status "the server fails first" \
      'sleep 0.1; exit 7' 'exec sleep 30' 7
    finished_worker_child
    interrupt_detached_descendant
    server_builds_the_helper_first
    failed_build_runs_no_server
  done
done

# --- The server worker's config file, with the stub cargo.
dev_config="$fx/app/.workspace/dev/sidereal.toml"
# The eight override variables and the eight old names.
setting_names='SIDEREAL_HTTP_PORT SIDEREAL_HTTP_WEB_ROOT SIDEREAL_HTTP_ALLOWED_ORIGINS
SIDEREAL_HTTP_TRUSTED_PROXIES SIDEREAL_DATABASE_URL SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS
SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS SIDEREAL_STORAGE_ROOT DATABASE_URL WEB_ROOT
STORAGE_ROOT PORT DATABASE_STARTUP_TIMEOUT_SECONDS DATABASE_MIGRATION_TIMEOUT_SECONDS
SIDEREAL_TRUSTED_PROXIES SIDEREAL_ALLOWED_ORIGINS'
# serve_stub: run the server worker once with the stub cargo, which records
# its environment, and every setting name exported as a decoy.
serve_stub() {
  : >"$fx/cargo-calls"
  STUB_SERVER='env >"$FX/env"' FX=$fx
  export STUB_SERVER FX
  # shellcheck disable=SC2086
  (cd "$fx/app" && for name in $setting_names; do export "$name=decoy-$name"; done \
    && PATH="$fx/bin:$PATH" sh scripts/dev.sh server) >"$fx/log" 2>&1 || fail "the server worker exited non-zero: $(cat "$fx/log")"
}

label='a fresh scratch copy gets a config file for the fixture'
rm -rf "$fx/app/.workspace"
serve_stub
[ -f "$dev_config" ] || fail "no $dev_config"
grep -Fxq "url = \"$STUB_FIXTURE_URL\"" "$dev_config" || fail "database.url is not the fixture's URL: $(cat "$dev_config")"
grep -Fq '.workspace/dev/sidereal.toml' "$fx/log" || fail "the output does not name .workspace/dev/sidereal.toml"
grep -q 'another\|other than' "$fx/log" && fail "a fresh file got the note about another database"
run=$(sed -n 2p "$fx/cargo-calls")
[ "$run" = "run -p sidereal-server --manifest-path server/Cargo.toml -- --config $dev_config" ] \
  || fail "the server ran as '$run'"
for name in $setting_names; do
  ! grep -q "^$name=" "$fx/env" || fail "$name reached the server"
done

label='an edited config file is kept'
printf '\n[http]\nport = 5905\n' >>"$dev_config"
cp "$dev_config" "$fx/before.toml"
serve_stub
cmp -s "$dev_config" "$fx/before.toml" || fail 'the run changed the edited file'
grep -q 'another\|other than' "$fx/log" && fail "a file for the fixture got the note about another database"

label='a config file for another database gets a note, with neither URL'
sed 's|^url = .*|url = "postgresql://contributor:secret@127.0.0.1:2/old?sslmode=disable"|' "$fx/before.toml" >"$dev_config"
cp "$dev_config" "$fx/before.toml"
serve_stub
cmp -s "$dev_config" "$fx/before.toml" || fail 'the run changed the file'
grep -q 'other than the fixture' "$fx/log" && grep -q 'delete the file to write a new one' "$fx/log" \
  || fail "no note that deleting the file writes a new one: $(cat "$fx/log")"
! grep -Fq 'postgresql://' "$fx/log" || fail 'the note shows a URL'

# --- The server worker's config file, with the built server and the fixture.
server_bin="$root/server/target/debug/sidereal-server"
[ -x "$server_bin" ] || { echo "dev-supervisor-check: build the server first: cargo build --manifest-path server/Cargo.toml -p sidereal-server" >&2; exit 1; }
STUB_FIXTURE_URL=$(sh "$root/server/scripts/db-fixture.sh" url)
SERVER_BIN=$server_bin
export STUB_FIXTURE_URL SERVER_BIN
# The cargo shim runs the built server with the arguments after `--`.
cat >"$fx/real/cargo" <<'EOF'
#!/bin/sh
[ "$1" = build ] && exit 0
while [ "$#" -gt 0 ] && [ "$1" != -- ]; do shift; done
shift
exec "$SERVER_BIN" "$@"
EOF
chmod +x "$fx/real/cargo"
for busy in 5000 5905 5906; do
  if curl -s -o /dev/null --max-time 2 "http://127.0.0.1:$busy/"; then
    echo "dev-supervisor-check: something already listens on port $busy" >&2
    exit 1
  fi
done

# serve_real [NAME=VALUE...]: start the server worker with the cargo shim,
# with the given variables exported, as $real.
serve_real() {
  (cd "$fx/app" && for pair in "$@"; do export "$pair"; done && PATH="$fx/real:$PATH" exec sh scripts/dev.sh server) \
    >"$fx/real.log" 2>&1 &
  real=$!
  echo "$real" >>"$fx/pids"
}
# ready PORT: true once /readyz answers 200 on PORT, within 60 seconds.
ready() {
  tries=0
  until [ "$(curl -s -o /dev/null -w '%{http_code}' --max-time 2 "http://127.0.0.1:$1/readyz")" = 200 ]; do
    kill -0 "$real" 2>/dev/null || return 1
    [ "$tries" -lt 120 ] || return 1
    sleep 0.5
    tries=$((tries + 1))
  done
}
stop_real() {
  kill -TERM "$real" 2>/dev/null || :
  wait "$real" 2>/dev/null || :
}

label='the real server answers /readyz on port 5000 from a fresh file'
rm -rf "$fx/app/.workspace"
serve_real
ready 5000 || fail "no /readyz 200 on port 5000: $(tail -n 5 "$fx/real.log")"
stop_real
grep -Fxq "url = \"$STUB_FIXTURE_URL\"" "$dev_config" || fail "database.url is not the fixture's URL"

label='the real server listens on the edited port 5905'
printf '\n[http]\nport = 5905\n' >>"$dev_config"
cp "$dev_config" "$fx/before.toml"
serve_real
ready 5905 || fail "no /readyz 200 on port 5905: $(tail -n 5 "$fx/real.log")"
stop_real
cmp -s "$dev_config" "$fx/before.toml" || fail 'the run changed the edited file'

label='exported decoys do not reach the real server'
rm -rf "$fx/app/.workspace"
decoy='postgresql://nobody:wrong@127.0.0.1:1/none'
serve_real "DATABASE_URL=$decoy" "SIDEREAL_DATABASE_URL=$decoy" SIDEREAL_HTTP_PORT=5906
ready 5000 || fail "no /readyz 200 on port 5000: $(tail -n 5 "$fx/real.log")"
! curl -s -o /dev/null --max-time 2 "http://127.0.0.1:5906/" || fail 'something listens on port 5906'
stop_real

label='a dev file that references DATABASE_URL stops with a missing variable'
printf '[database]\nurl = "${DATABASE_URL}"\n' >"$dev_config"
serve_real "DATABASE_URL=$decoy"
tries=0
while kill -0 "$real" 2>/dev/null && [ "$tries" -lt 60 ]; do sleep 0.5; tries=$((tries + 1)); done
if kill -0 "$real" 2>/dev/null; then
  fail 'the server was still running after 30 seconds'
  stop_real
else
  status=0
  wait "$real" || status=$?
  [ "$status" -ne 0 ] || fail 'the server exited with status 0'
  grep -q 'DATABASE_URL' "$fx/real.log" || fail "the output does not name DATABASE_URL: $(cat "$fx/real.log")"
fi

if [ "$failures" -gt 0 ]; then
  echo "dev-supervisor-check: $failures failed" >&2
  exit 1
fi
echo "dev-supervisor-check: all cases passed"
