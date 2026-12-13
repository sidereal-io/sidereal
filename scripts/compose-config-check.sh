#!/bin/sh
# Check installation wiring without a Docker daemon or operator configuration.
set -eu
umask 077
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd -P)
fail() { echo "compose-config-check: FAILED: $*" >&2; exit 1; }
for tool in docker jq; do command -v "$tool" >/dev/null 2>&1 || fail "$tool is required"; done
for name in $(env | sed -n 's/^\([A-Za-z_][A-Za-z0-9_]*\)=.*/\1/p'); do
    case "$name" in
        COMPOSE_* | POSTGRES_* | PG* | SIDEREAL_* | DATABASE_URL | DATABASE_*_TIMEOUT_SECONDS | STORAGE_ROOT | PORT | WEB_ROOT)
            unset "$name" ;;
    esac
done
[ ! -L "$root/.workspace" ] || fail 'scratch root is a symbolic link'
mkdir -p "$root/.workspace"
work=$(mktemp -d "$root/.workspace/compose-config-check.XXXXXX")
trap 'rm -rf "$work"' EXIT
trap 'exit 130' HUP INT TERM
cd "$root"
envfile="$work/settings.env"
url='postgres://fixture:p%40ss@external-db:5432/named?sslmode=verify-full&sslrootcert=/etc/sidereal/postgres/ca.crt'
settings() {
    printf '%s\n' "SIDEREAL_DATABASE_URL=$url" 'POSTGRES_PASSWORD=fixture' \
        "SIDEREAL_HOST_DATABASE_TLS_PATH=$work/certificates" \
        "SIDEREAL_HOST_STORAGE_PATH=$work/storage" "SIDEREAL_HOST_DATABASE_PATH=$work/database" >"$envfile"
}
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
# An external installation needs no bundled database password.
sed '/^POSTGRES_PASSWORD=/d' "$envfile" >"$work/external.env"
mv "$work/external.env" "$envfile"
compose -f compose.external-db.yml >"$work/external.json"
for entry in bundled external; do
    jq -S '.services.app | del(.depends_on, .environment.SIDEREAL_DATABASE_URL)' "$work/$entry.json" >"$work/$entry-app.json"
done
cmp "$work/bundled-app.json" "$work/external-app.json" || fail 'app settings differ between entries'
jq -e --arg url "$url" '
    (.services | keys) == ["app"] and (.volumes | keys) == ["storage"] and
    .services.app.environment.SIDEREAL_DATABASE_URL == $url and
    (.services.app | has("depends_on") | not)
' "$work/external.json" >/dev/null || fail 'external service, volumes, or URL changed'
for value in missing empty; do
    settings
    sed '/^SIDEREAL_DATABASE_URL=/d' "$envfile" >"$work/refusal.env"
    mv "$work/refusal.env" "$envfile"
    [ "$value" != empty ] || printf 'SIDEREAL_DATABASE_URL=\n' >>"$envfile"
    refuse SIDEREAL_DATABASE_URL -f compose.external-db.yml
done
# The app port binds every interface unless SIDEREAL_HOST_BIND_ADDRESS narrows it,
# and the access settings pass through only when set.
jq -e '
    [.services.app.ports[] | {host_ip, published, target}] ==
        [{"host_ip": "0.0.0.0", "published": "5000", "target": 5000}] and
    ([.services.app.environment | (.SIDEREAL_HTTP_TRUSTED_PROXIES, .SIDEREAL_HTTP_ALLOWED_ORIGINS)] |
        all(. == null))
' "$work/bundled.json" >/dev/null || fail 'default port binding or unset access settings changed'
settings
printf '%s\n' 'SIDEREAL_HOST_BIND_ADDRESS=127.0.0.1' 'SIDEREAL_HTTP_TRUSTED_PROXIES=172.18.0.1' \
    'SIDEREAL_HTTP_ALLOWED_ORIGINS=https://photos.example' >>"$envfile"
compose -f compose.yml >"$work/access.json"
jq -e '
    [.services.app.ports[] | {host_ip, published}] == [{"host_ip": "127.0.0.1", "published": "5000"}] and
    .services.app.environment.SIDEREAL_HTTP_TRUSTED_PROXIES == "172.18.0.1" and
    .services.app.environment.SIDEREAL_HTTP_ALLOWED_ORIGINS == "https://photos.example"
' "$work/access.json" >/dev/null || fail 'bind address or access settings do not pass through'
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
    sed '/^SIDEREAL_HOST_DATABASE_TLS_PATH=/d' "$envfile" >"$work/refusal.env"
    mv "$work/refusal.env" "$envfile"
    [ "$value" != empty ] || printf 'SIDEREAL_HOST_DATABASE_TLS_PATH=\n' >>"$envfile"
    refuse SIDEREAL_HOST_DATABASE_TLS_PATH -f compose.external-db.yml -f compose.database-tls.yml
done
settings
compose -f compose.external-db.yml -f compose.storage-bind.yml -f compose.database-tls.yml >"$work/storage.json"
jq -e --arg path "$work/storage" '
    [.services.app.volumes[] | select(.target == "/var/lib/sidereal/storage")] |
    length == 1 and .[0].type == "bind" and .[0].source == $path and .[0].bind.create_host_path == false
' "$work/storage.json" >/dev/null || fail 'external storage override changed'

# The settings scheme (spec: settings).
old_names='SIDEREAL_PORT SIDEREAL_BIND_ADDRESS SIDEREAL_STORAGE_PATH SIDEREAL_DATABASE_PATH
    SIDEREAL_DATABASE_TLS_PATH SIDEREAL_ALLOWED_ORIGINS SIDEREAL_TRUSTED_PROXIES DATABASE_URL'
# No host setting, host path or URL value reaches the app.
settings
printf '%s\n' 'SIDEREAL_HOST_PORT=5080' 'SIDEREAL_HOST_BIND_ADDRESS=127.0.0.1' >>"$envfile"
compose -f compose.yml -f compose.storage-bind.yml -f compose.database-bind.yml \
    -f compose.database-tls.yml >"$work/host.json"
jq -e --arg work "$work" '
    .services.app.environment as $env |
    ($env | keys | map(select(startswith("SIDEREAL_HOST_"))) | length == 0) and
    ($env | to_entries | map(select(.key != "SIDEREAL_DATABASE_URL") | .value // "") |
        all(contains($work) | not))
' "$work/host.json" >/dev/null || fail 'a host setting or host path reaches the app'
# The host port moves the published port.
printf '%s\n' 'POSTGRES_PASSWORD=fixture' 'SIDEREAL_HOST_PORT=5080' >"$envfile"
compose -f compose.yml >"$work/port.json"
jq -e '[.services.app.ports[] | {published, target}] == [{"published": "5080", "target": 5000}]' \
    "$work/port.json" >/dev/null || fail 'SIDEREAL_HOST_PORT does not move the published port'
# Each old name reaches the app only as a marker, never its value.
printf '%s\n' 'POSTGRES_PASSWORD=fixture' 'SIDEREAL_PORT=5080' 'SIDEREAL_BIND_ADDRESS=10.9.8.7' \
    'SIDEREAL_STORAGE_PATH=/srv/photos' 'SIDEREAL_DATABASE_PATH=/srv/pgdata' \
    'SIDEREAL_DATABASE_TLS_PATH=/srv/pgtls' 'SIDEREAL_ALLOWED_ORIGINS=https://old-origin.example' \
    'SIDEREAL_TRUSTED_PROXIES=10.66.0.0/16' 'DATABASE_URL=postgres://old:oldsecret@old-db.example/old' \
    >"$envfile"
compose -f compose.yml >"$work/markers.json"
for name in $old_names; do
    jq -e --arg name "$name" '.services.app.environment[$name] == "set"' "$work/markers.json" \
        >/dev/null || fail "old name $name does not reach the app as a marker"
done
jq -e '
    .services.app.environment | to_entries | map(.value // "") |
    all(test("5080|10\\.9\\.8\\.7|/srv/|old-origin|10\\.66\\.|oldsecret|old-db") | not)
' "$work/markers.json" >/dev/null || fail 'an old name passes its value to the app'
# No old name set: each marker is absent or empty. The bundled password keeps its name.
printf '%s\n' 'POSTGRES_PASSWORD=fixture' >"$envfile"
compose -f compose.yml >"$work/clean.json"
for name in $old_names; do
    jq -e --arg name "$name" '(.services.app.environment[$name] // "") == ""' "$work/clean.json" \
        >/dev/null || fail "old name $name reaches the app without being set"
done
jq -e '
    .services.db.environment.POSTGRES_PASSWORD == "fixture" and
    (.services.app.environment.SIDEREAL_DATABASE_URL | contains("fixture"))
' "$work/clean.json" >/dev/null || fail 'POSTGRES_PASSWORD changed its name'
# A required setting's error names its old name.
printf '%s\n' 'POSTGRES_PASSWORD=fixture' "SIDEREAL_STORAGE_PATH=$work" >"$envfile"
refuse SIDEREAL_HOST_STORAGE_PATH -f compose.yml -f compose.storage-bind.yml
grep -Fq '(formerly SIDEREAL_STORAGE_PATH)' "$work/refusal.log" || fail 'storage error does not name its old name'
printf '%s\n' 'POSTGRES_PASSWORD=fixture' "SIDEREAL_DATABASE_PATH=$work" >"$envfile"
refuse '(formerly SIDEREAL_DATABASE_PATH)' -f compose.yml -f compose.database-bind.yml
printf '%s\n' "SIDEREAL_DATABASE_TLS_PATH=$work" "SIDEREAL_DATABASE_URL=$url" >"$envfile"
refuse '(formerly SIDEREAL_DATABASE_TLS_PATH)' -f compose.external-db.yml -f compose.database-tls.yml
printf '%s\n' "DATABASE_URL=$url" >"$envfile"
refuse SIDEREAL_DATABASE_URL -f compose.external-db.yml
grep -Fq '(formerly DATABASE_URL)' "$work/refusal.log" || fail 'URL error does not name its old name'
# A relative storage path resolves against the project, and stays out of the app.
printf '%s\n' 'POSTGRES_PASSWORD=fixture' 'SIDEREAL_HOST_STORAGE_PATH=relative/storage' >"$envfile"
compose -f compose.yml -f compose.storage-bind.yml >"$work/relative.json"
jq -e --arg path "$root/relative/storage" '
    ([.services.app.volumes[] | select(.target == "/var/lib/sidereal/storage") | .source] == [$path]) and
    (.services.app.environment | to_entries | map(.value // "") | all(contains("relative/storage") | not))
' "$work/relative.json" >/dev/null || fail 'relative storage path changed'
# The example file names no old name.
if grep -En '(^|[^A-Z0-9_])(PORT|WEB_ROOT|STORAGE_ROOT|DATABASE_URL|DATABASE_STARTUP_TIMEOUT_SECONDS|DATABASE_MIGRATION_TIMEOUT_SECONDS|SIDEREAL_(PORT|BIND_ADDRESS|STORAGE_PATH|DATABASE_PATH|DATABASE_TLS_PATH|ALLOWED_ORIGINS|TRUSTED_PROXIES))=' \
    .env.example; then
    fail '.env.example names an old setting name'
fi
echo 'compose-config-check: passed (no daemon required)'
