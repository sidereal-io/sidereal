#!/bin/sh
# Check installation wiring without a Docker daemon or operator configuration.
set -eu
umask 077
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd -P)
fail() { echo "compose-config-check: FAILED: $*" >&2; exit 1; }
for tool in docker jq git; do command -v "$tool" >/dev/null 2>&1 || fail "$tool is required"; done
for name in $(env | sed -n 's/^\([A-Za-z_][A-Za-z0-9_]*\)=.*/\1/p'); do
    case "$name" in
    COMPOSE_* | POSTGRES_* | PG* | SIDEREAL_* | DATABASE_* | STORAGE_ROOT | WEB_ROOT | PORT) unset "$name" ;;
    esac
done
[ ! -L "$root/.workspace" ] || fail 'scratch root is a symbolic link'
mkdir -p "$root/.workspace"
work=$(mktemp -d "$root/.workspace/compose-config-check.XXXXXX")
trap 'rm -rf "$work"' EXIT
trap 'exit 130' HUP INT TERM
cd "$root"

# The example config file: tracked, Sam's copy ignored, and the bundled
# settings set while the other five appear only in comments. The image's own
# start proves that it parses (mise run instance-verify).
example=sidereal.example.toml
git check-ignore -q sidereal.toml || fail 'git does not ignore sidereal.toml'
[ "$(git ls-files "$example")" = "$example" ] || fail "git does not track $example"
grep -qx 'web_root = "/usr/share/sidereal/web"' "$example" || fail 'example web_root changed'
grep -qx 'root = "/var/lib/sidereal/storage"' "$example" || fail 'example storage root changed'
# shellcheck disable=SC2016 # the reference is literal text in the file
grep -qx 'url = "postgres://sidereal:${POSTGRES_PASSWORD}@db:5432/sidereal?sslmode=disable"' "$example" ||
    fail 'example database url changed'
! grep -Eq '^ *(port|trusted_proxies|allowed_origins|startup_timeout_seconds|migration_timeout_seconds) *=' "$example" ||
    fail 'example sets a setting that belongs in a comment'
for key in port trusted_proxies allowed_origins startup_timeout_seconds migration_timeout_seconds; do
    grep -Eq "^# *$key *=" "$example" || fail "example does not show $key in a comment"
done
[ "$(grep -Ec '^# *(trusted_proxies|allowed_origins) *= *\[' "$example")" = 2 ] ||
    fail 'example does not show both access lists as arrays'
# .env.example: the host settings under their new names, and no old name.
git check-ignore -q .env || fail 'git does not ignore .env'
for name in PORT BIND_ADDRESS STORAGE_PATH DATABASE_PATH DATABASE_TLS_PATH; do
    grep -Eq "^#?SIDEREAL_HOST_$name=" .env.example || fail ".env.example does not list SIDEREAL_HOST_$name"
done
grep -Eq '^POSTGRES_PASSWORD=$' .env.example || fail '.env.example does not list POSTGRES_PASSWORD empty'
grep -Eq '^DATABASE_PASSWORD=$' .env.example || fail '.env.example does not list DATABASE_PASSWORD empty'
! grep -Eq '^#?(DATABASE_URL|WEB_ROOT|STORAGE_ROOT|PORT|SIDEREAL_TRUSTED_PROXIES|SIDEREAL_ALLOWED_ORIGINS|SIDEREAL_PORT|SIDEREAL_BIND_ADDRESS|SIDEREAL_STORAGE_PATH|SIDEREAL_DATABASE_PATH|SIDEREAL_DATABASE_TLS_PATH)=' .env.example ||
    fail '.env.example assigns an old name'
# The image: the example file is its default, and it sets no setting.
grep -qx 'COPY --chmod=644 sidereal.example.toml /etc/sidereal/sidereal.toml' Dockerfile ||
    fail 'the image does not copy the example file to the default path'
grep -qx '!sidereal.example.toml' .dockerignore || fail '.dockerignore keeps the example file out'
! grep -Eq '^ENV|^ +(PORT|WEB_ROOT|STORAGE_ROOT|DATABASE_URL|SIDEREAL_[A-Z_]*)=' Dockerfile ||
    fail 'the image sets a setting in its environment'
grep -q 'CMD curl -fsS http://localhost:5000/readyz' Dockerfile || fail 'the health check does not ask port 5000'

envfile="$work/settings.env"
password=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
settings() {
    printf '%s\n' 'POSTGRES_PASSWORD=fixture' "DATABASE_PASSWORD=$password" \
        "SIDEREAL_HOST_DATABASE_TLS_PATH=$work/certificates" \
        "SIDEREAL_HOST_STORAGE_PATH=$work/storage" "SIDEREAL_HOST_DATABASE_PATH=$work/database" >"$envfile"
}
without() { sed "/^$1=/d" "$envfile" >"$work/edited.env" && mv "$work/edited.env" "$envfile"; }
compose() {
    docker compose --project-name sidereal-config-check --project-directory "$root" \
        --env-file "$envfile" "$@" config --format json
}
refuse() {
    diagnostic=$1
    shift
    if compose "$@" >"$work/refusal.log" 2>&1; then fail "accepted invalid configuration ($diagnostic)"; fi
    grep -Fq "$diagnostic" "$work/refusal.log" || fail "unexpected refusal ($diagnostic)"
}
settings
compose -f compose.yml >"$work/bundled.json"
compose -f compose.external-db.yml >"$work/external.json"
# Each entry passes only its password variable; nothing else reaches the app.
jq -e '(.services.app.environment | keys) == ["POSTGRES_PASSWORD"] and
    .services.app.environment.POSTGRES_PASSWORD == "fixture"' "$work/bundled.json" >/dev/null ||
    fail 'bundled mode passes more than POSTGRES_PASSWORD'
jq -e --arg password "$password" '(.services.app.environment | keys) == ["DATABASE_PASSWORD"] and
    .services.app.environment.DATABASE_PASSWORD == $password' "$work/external.json" >/dev/null ||
    fail 'external mode passes more than DATABASE_PASSWORD'
for entry in bundled external; do
    jq -S '.services.app | del(.depends_on, .environment)' "$work/$entry.json" >"$work/$entry-app.json"
    # Both entries mount Sam's sidereal.toml read-only, and never create it.
    jq -e --arg path "$root/sidereal.toml" '
        [.services.app.volumes[] | select(.target == "/etc/sidereal/sidereal.toml")] |
        length == 1 and .[0].type == "bind" and .[0].source == $path and
        .[0].read_only == true and .[0].bind.create_host_path == false
    ' "$work/$entry.json" >/dev/null || fail "$entry config file mount contract changed"
done
cmp "$work/bundled-app.json" "$work/external-app.json" || fail 'app settings differ between entries'
jq -e '
    (.services | keys) == ["app"] and (.volumes | keys) == ["storage"] and
    (.services.app | has("depends_on") | not)
' "$work/external.json" >/dev/null || fail 'external services or volumes changed'
# External mode resolves with no URL and no password at all.
without POSTGRES_PASSWORD
without DATABASE_PASSWORD
compose -f compose.external-db.yml >"$work/bare-external.json"
jq -e '.services.app.environment == {"DATABASE_PASSWORD": ""}' "$work/bare-external.json" >/dev/null ||
    fail 'external mode without a password changed'
! grep -q 'postgres://' "$work/bare-external.json" || fail 'external mode holds a connection URL'
# Old server settings and override variables exported in the shell never
# reach the app, in either entry.
settings
for entry in compose.yml compose.external-db.yml; do
    DATABASE_URL=distinctive-database-url STORAGE_ROOT=distinctive-storage-root \
        WEB_ROOT=distinctive-web-root PORT=distinctive-port \
        SIDEREAL_TRUSTED_PROXIES=distinctive-trusted-proxies \
        SIDEREAL_ALLOWED_ORIGINS=distinctive-allowed-origins \
        SIDEREAL_DATABASE_URL=distinctive-override-url \
        SIDEREAL_HTTP_TRUSTED_PROXIES=distinctive-override-proxies \
        compose -f "$entry" >"$work/exported.json"
    ! grep -q distinctive "$work/exported.json" || fail "an exported setting reaches the app ($entry)"
    jq -e '(.services.app.environment | keys | length) == 1' "$work/exported.json" >/dev/null ||
        fail "an exported setting is named in the app environment ($entry)"
done
# The app port binds every interface on 5000 unless the host settings change it.
jq -e '
    [.services.app.ports[] | {host_ip, published, target}] ==
        [{"host_ip": "0.0.0.0", "published": "5000", "target": 5000}]
' "$work/bundled.json" >/dev/null || fail 'default port binding changed'
settings
printf '%s\n' 'SIDEREAL_HOST_BIND_ADDRESS=127.0.0.1' 'SIDEREAL_HOST_PORT=5080' >>"$envfile"
compose -f compose.yml >"$work/host.json"
jq -e '
    [.services.app.ports[] | {host_ip, published, target}] ==
        [{"host_ip": "127.0.0.1", "published": "5080", "target": 5000}] and
    ([.services.app.environment | keys[] | select(startswith("SIDEREAL_HOST_"))] | length) == 0
' "$work/host.json" >/dev/null || fail 'host settings do not change the port, or reach the app'
# The old host setting names are not read.
settings
printf '%s\n' 'SIDEREAL_BIND_ADDRESS=127.0.0.1' 'SIDEREAL_PORT=5081' >>"$envfile"
compose -f compose.yml >"$work/old-host.json"
jq -e '[.services.app.ports[] | {host_ip, published}] == [{"host_ip": "0.0.0.0", "published": "5000"}]' \
    "$work/old-host.json" >/dev/null || fail 'an old host setting name is read'
settings
without SIDEREAL_HOST_STORAGE_PATH
printf '%s\n' "SIDEREAL_STORAGE_PATH=$work/storage" >>"$envfile"
refuse SIDEREAL_HOST_STORAGE_PATH -f compose.yml -f compose.storage-bind.yml
# Each bind override works alone and together, and leaves the other named.
settings
compose -f compose.yml -f compose.storage-bind.yml >"$work/storage-only.json"
compose -f compose.yml -f compose.database-bind.yml >"$work/database-only.json"
compose -f compose.yml -f compose.storage-bind.yml -f compose.database-bind.yml >"$work/both.json"
storage_mount='[.services.app.volumes[] | select(.target == "/var/lib/sidereal/storage")] | .[0]'
database_mount='[.services.db.volumes[] | select(.target == "/var/lib/postgresql")] | .[0]'
jq -e --arg storage "$work/storage" "($storage_mount | .type == \"bind\" and .source == \$storage) and
    ($database_mount | .type == \"volume\")" "$work/storage-only.json" >/dev/null ||
    fail 'storage override changed the database mount'
jq -e --arg database "$work/database" "($database_mount | .type == \"bind\" and .source == \$database) and
    ($storage_mount | .type == \"volume\")" "$work/database-only.json" >/dev/null ||
    fail 'database override changed the storage mount'
jq -e --arg storage "$work/storage" --arg database "$work/database" "
    ($storage_mount | .source == \$storage) and ($database_mount | .source == \$database)
" "$work/both.json" >/dev/null || fail 'the two bind overrides do not combine'
# A relative storage path resolves against the project directory, and the
# app keeps its capability restrictions and gets no host path.
settings
without SIDEREAL_HOST_STORAGE_PATH
printf '%s\n' 'SIDEREAL_HOST_STORAGE_PATH=relative-storage' >>"$envfile"
compose -f compose.yml -f compose.storage-bind.yml >"$work/relative.json"
jq -e --arg path "$root/relative-storage" "($storage_mount | .source == \$path) and
    .services.app.cap_drop == [\"ALL\"] and
    (.services.app.environment | keys) == [\"POSTGRES_PASSWORD\"]" "$work/relative.json" >/dev/null ||
    fail 'relative storage path or app restrictions changed'
settings
refuse 'neither an image nor a build' -f compose.external-db.yml -f compose.database-bind.yml
compose -f compose.external-db.yml -f compose.database-tls.yml >"$work/tls.json"
jq -e --arg path "$work/certificates" '
    [.services.app.volumes[] | select(.target == "/etc/sidereal/postgres")] |
    length == 1 and .[0].type == "bind" and .[0].source == $path and
    .[0].read_only == true and .[0].bind.create_host_path == false
' "$work/tls.json" >/dev/null || fail 'certificate mount contract changed'
for value in missing empty; do
    settings
    without SIDEREAL_HOST_DATABASE_TLS_PATH
    [ "$value" != empty ] || printf 'SIDEREAL_HOST_DATABASE_TLS_PATH=\n' >>"$envfile"
    refuse SIDEREAL_HOST_DATABASE_TLS_PATH -f compose.external-db.yml -f compose.database-tls.yml
done
settings
compose -f compose.external-db.yml -f compose.storage-bind.yml -f compose.database-tls.yml >"$work/storage.json"
jq -e --arg path "$work/storage" '
    (.services | keys) == ["app"] and
    ([.services.app.volumes[] | select(.target == "/var/lib/sidereal/storage")] |
        length == 1 and .[0].type == "bind" and .[0].source == $path and .[0].bind.create_host_path == false)
' "$work/storage.json" >/dev/null || fail 'external storage override changed'
echo 'compose-config-check: passed (no daemon required)'
