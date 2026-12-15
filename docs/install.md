# Install Sidereal with Docker Compose

This guide starts a private Sidereal instance. By default, Docker Compose runs the app and its PostgreSQL database.
To use a database you manage separately, follow [Use an existing PostgreSQL service](#use-an-existing-postgresql-service).

> [!WARNING]
> This installs the rebuild of Sidereal from the `main` branch. Today it shows only the server's health. To manage your images now, use the [`v0.x` branch](https://github.com/sidereal-io/sidereal/tree/v0.x).

## Before you start

You need:

- Docker Engine or Docker Desktop, with Compose 2.20 or newer. Run `docker compose version` to see your release.
- A clone of this repository. Docker builds the app image from it.
- `openssl`, to generate a password.

Run every command in this guide from the repository root.

## Claim your instance

A new instance has no administrator. The first person to open its web page can claim it, and becomes the administrator. The app listens on every network interface of your machine, so anyone on your network can reach that page.

Claim it yourself before anyone else can. Choose one:

- Open the web page right after the first start. It shows `healthy` and a form to claim the instance. Choose a username and a password.
- Create the administrator at the terminal while only this machine can reach the instance:

  1. When you [create your settings file](#create-your-settings-file), add `SIDEREAL_HOST_BIND_ADDRESS=127.0.0.1` to `.env`. The app then listens only on this machine.
  2. If a reverse proxy will serve the instance, keep its route to Sidereal off for now. Binding to `127.0.0.1` does not stop a proxy on this machine from passing visitors on.
  3. [Start the instance](#start-the-instance), then run `docker compose exec app siderealctl reset-admin-password`. See [Recover access](#recover-access).
  4. Open access. Remove `SIDEREAL_HOST_BIND_ADDRESS` from `.env`, or keep it if a proxy on this machine will serve the instance. Run `docker compose up -d --wait`, then turn the proxy route on.

Do not publish the port to the internet. To reach the instance from outside your network, [put it behind a reverse proxy](#put-sidereal-behind-a-reverse-proxy).

## Create your settings file

An instance has two settings files, both at the repository root:

- `.env` holds Compose's host settings, such as the port on your machine, and the database password.
- `sidereal.toml` holds the app's own settings, such as the database address and the reverse proxy's address. The app reads it as `/etc/sidereal/sidereal.toml` inside its container.

1. Copy both example files:

   ```sh
   cp .env.example .env
   cp sidereal.example.toml sidereal.toml
   ```

2. Make `.env` private before you put a password in it. A copy is readable by every user of your machine until you do:

   ```sh
   chmod 600 .env
   ```

3. Generate a database password:

   ```sh
   openssl rand -hex 32
   ```

4. Open `.env` and paste the password after `POSTGRES_PASSWORD=`.

The password must hold only letters and digits. Other characters can break the database address, and the app will not start.

A bundled installation needs no edits to `sidereal.toml`. Its `database.url` reads `${POSTGRES_PASSWORD}`, so the password stays in `.env`. Compose passes the app only that one variable.

Git ignores `.env` and `sidereal.toml`. Keep `.env` private: it holds your password. Keep `sidereal.toml` readable by user `10001`, the user the app runs as, so it holds no secret. See [Settings in sidereal.toml](#settings-in-siderealtoml).

These are the settings in `.env`:

| Setting | Default | Purpose |
|---|---|---|
| `POSTGRES_PASSWORD` | None | Required only by bundled mode; the database password |
| `DATABASE_PASSWORD` | Empty | Only for external mode; the external database's password |
| `SIDEREAL_HOST_PORT` | `5000` | The port on your machine that the app listens on |
| `SIDEREAL_HOST_BIND_ADDRESS` | `0.0.0.0` | The address on your machine that the app listens on. `127.0.0.1` keeps it off the network |
| `COMPOSE_FILE` | `compose.yml` | Installation entry and optional overrides |
| `COMPOSE_PROJECT_NAME` | The folder name | Instance name; also separates named volumes |
| `SIDEREAL_HOST_STORAGE_PATH` | Not set | The host directory for managed storage, with `compose.storage-bind.yml` |
| `SIDEREAL_HOST_DATABASE_PATH` | Not set | The host directory for PostgreSQL data, with `compose.database-bind.yml` |
| `SIDEREAL_HOST_DATABASE_TLS_PATH` | Not set | Dedicated certificate directory, with `compose.database-tls.yml` |

For the default bundled installation, leave optional settings unset to use Docker volumes.
To choose host directories, see [Choose where your data lives](#choose-where-your-data-lives).

Exported shell variables override `.env`, including `POSTGRES_PASSWORD`, `DATABASE_PASSWORD` and `COMPOSE_FILE`.
Unset any development settings that should no longer apply before running Compose.
See Docker's [variable precedence guidance](https://docs.docker.com/compose/how-tos/environment-variables/variable-interpolation/).

## Settings in sidereal.toml

`sidereal.toml` is a [TOML](https://toml.io/) file with three sections. The app reads it once, when it starts. After every edit, recreate the app container:

```sh
docker compose up -d --force-recreate --wait app
```

| Setting | Type | Default | Override variable |
|---|---|---|---|
| `http.port` | Whole number, 0 to 65535 | `5000` | `SIDEREAL_HTTP_PORT` |
| `http.web_root` | Absolute path | Not set: the app serves no web pages | `SIDEREAL_HTTP_WEB_ROOT` |
| `http.allowed_origins` | List of origins | Empty | `SIDEREAL_HTTP_ALLOWED_ORIGINS` |
| `http.trusted_proxies` | List of IP addresses and CIDR ranges | Empty | `SIDEREAL_HTTP_TRUSTED_PROXIES` |
| `database.url` | PostgreSQL URL | None; required | `SIDEREAL_DATABASE_URL` |
| `database.startup_timeout_seconds` | Whole number, at least 1 | `30` | `SIDEREAL_DATABASE_STARTUP_TIMEOUT_SECONDS` |
| `database.migration_timeout_seconds` | Whole number, at least 1 | `30` | `SIDEREAL_DATABASE_MIGRATION_TIMEOUT_SECONDS` |
| `storage.root` | Absolute path | Not set: the app keeps no files | `SIDEREAL_STORAGE_ROOT` |

A setting named `http.port` is the key `port` in the `[http]` section. A list is a TOML array, such as `trusted_proxies = ["172.18.0.1"]`.

The app stops at start, before it serves any page, when the file has an unknown section or key, a value of the wrong type, a value out of range or a line that is not valid TOML. The error names the file and the key, or the line and column. It never shows a value from the file.

In a Compose installation:

- Leave `http.port`, `http.web_root` and `storage.root` as the example file sets them. Do not set `http.port`: Compose publishes container port 5000. To use another port on your machine, change `SIDEREAL_HOST_PORT` in `.env`.
- Keep `sidereal.toml` readable by user `10001`, and write no password into it. Each mode's password stays in `.env`: `database.url` references it.

### Take a value from a variable or a file

Any string in the file, including an item of a list, can hold a reference. The app replaces it when it starts:

| You write | The app uses |
|---|---|
| `${NAME}` | The value of the environment variable `NAME`. A missing variable stops the start, with an error that names it |
| `${file:/run/secrets/db-password}` | The contents of that file, without one trailing line ending. The path must be absolute, and the file a regular, UTF-8 text file of at most 64 KiB |
| `$${` | A literal `${` |

For example, the bundled installation's address reads its password from `.env`, through Compose:

```toml
[database]
url = "postgres://sidereal:${POSTGRES_PASSWORD}@db:5432/sidereal?sslmode=disable"
```

The app never expands a replaced value again. In a Compose installation, the app's environment holds only `POSTGRES_PASSWORD`, or `DATABASE_PASSWORD` in external mode. A `${file:...}` path names a file inside the container, so you mount that file yourself. Give a secret file owner-only permissions, readable by user `10001`.

### Override a setting from the environment

Each setting has an override variable, listed in the table above. When an override variable is present, even empty, its value wins over the file, and the file's value, with any reference in it, is not read. An override value is used as written, with no references. A list is comma-separated, such as `SIDEREAL_HTTP_TRUSTED_PROXIES=172.18.0.1,10.0.0.5`. When the app uses an override, it prints one line that starts with `settings from the environment:` and names the variables, never their values.

In a Compose installation, Compose passes the app no override variable. Overrides are for a server run outside the image.

### Keep secret files out of the web folder

Anyone can read what `http.web_root` serves, without signing in. Never keep `sidereal.toml`, or a file that a `${file:...}` reference names, inside `http.web_root`. The app refuses to start when `sidereal.toml` lies inside it, after it follows symbolic links. It cannot check a referenced file, or a symbolic link or mount that exposes either kind of file inside `http.web_root`, so make sure no link or mount does.

Keep both kinds of file outside `storage.root` too. The app empties the storage folder's `tmp` folder each time it starts.

## Start the instance

```sh
docker compose up -d --build --wait
```

The first run builds the app image, which takes several minutes. The command returns when the app and the database are both healthy.

Open `http://localhost:5000/`. The page shows `healthy`.

Compose stops with an error that names `POSTGRES_PASSWORD` when `.env` is missing or the password is empty. It stops with `bind source path does not exist` and the path of `sidereal.toml` when that file is missing; run `cp sidereal.example.toml sidereal.toml`.

The first start also prepares storage. The app writes one small file, `.sidereal-storage.json`, into the empty storage location. It records the same identity in the database. This pairing lets later starts tell the right storage from an empty substitute. See [Startup checks your storage](#startup-checks-your-storage).

## Put Sidereal behind a reverse proxy

A reverse proxy gives the instance an HTTPS address, such as `https://photos.example.com`. It takes care of certificates and passes each request on to the app. The app then marks its sign-in cookie `Secure`, so browsers send it only over HTTPS.

These steps use [Caddy](https://caddyserver.com/), which gets certificates by itself. Any proxy that sends `X-Forwarded-Proto` and `X-Forwarded-For` works the same way.

A signed-in page also holds a WebSocket open to `/api/events`. Caddy passes WebSocket upgrades by itself. Another proxy, such as nginx, must be set to pass them for `/api/events`. Without them, the page stays signed in but asks the server again every 5 seconds.

1. Point Caddy at the app. For Caddy on the same machine, this Caddyfile is enough:

   ```caddyfile
   photos.example.com {
       reverse_proxy 127.0.0.1:5000
   }
   ```

   For Caddy on another machine, replace `127.0.0.1` with the address of the machine that runs Sidereal.

2. Find the address the app sees the proxy connect from.

   - **Caddy on the same machine:** the app sees the gateway of its Compose network. Print it, replacing `sidereal` with your project name, which is the folder name unless you set `COMPOSE_PROJECT_NAME`:

     ```sh
     docker network inspect sidereal_default --format '{{(index .IPAM.Config 0).Gateway}}'
     ```

   - **Caddy on another machine:** use that machine's address on your network, such as `192.168.1.10`.

   List that one address. Do not list a whole private range such as `172.16.0.0/12`: it would trust every container on the machine.

3. Add the address to `http.trusted_proxies` in `sidereal.toml`. This step is required. The example file has the line, commented out, in its `[http]` section:

   ```toml
   [http]
   trusted_proxies = ["172.18.0.1"]
   ```

   The setting takes a list of IPv4 and IPv6 addresses and CIDR ranges. The app refuses to start when an item is not one of those.

4. When Caddy runs on the same machine, keep plain HTTP off your network. Add this to `.env`:

   ```dotenv
   SIDEREAL_HOST_BIND_ADDRESS=127.0.0.1
   ```

   The app then listens only on the machine itself, and the proxy is the only way in from outside.

5. Apply the settings:

   ```sh
   docker compose up -d --force-recreate --wait app
   ```

The app believes forwarded headers only from an address in `http.trusted_proxies`. A request that carries `X-Forwarded-For` or `X-Forwarded-Proto` from any other address is refused with status 400 and this answer:

```json
{"error":"untrusted proxy: set http.trusted_proxies"}
```

If every page answers that, the address in step 3 is wrong or missing. The app writes nothing to its log for these requests. Check the address again with step 2. A device on your network that adds forwarded headers itself, such as a forwarding proxy, is refused the same way.

Caddy keeps the browser's `Host` header, so the app accepts sign-in from the proxy's address without more settings. `http.allowed_origins` is optional: only a proxy that rewrites `Host` needs it, set to the public origin in the `[http]` section of `sidereal.toml`:

```toml
allowed_origins = ["https://photos.example.com"]
```

Then run `docker compose up -d --force-recreate --wait app` again.

## Sign-in limits

Sidereal slows down password guessing. It counts failed sign-ins for each client address, and allows at most:

- 1 failed sign-in per second,
- 5 failed sign-ins per minute, and
- 20 failed sign-ins per hour.

An IPv4 address is counted on its own. IPv6 addresses are counted by their /64 prefix, so one home network shares one count.

When an address passes a limit, every sign-in from it is refused with status 429 and a `Retry-After` header that gives the wait in seconds. This happens even when the password is correct, so wait the time the sign-in screen shows, then try again. The app writes one line that starts with `security event:` and holds `outcome=limited` to its log, with the address as `client_address` and the wait in seconds as `retry_after`. For example:

```text
security event: kind=sign_in outcome=limited source=http client_address=192.168.1.20 retry_after=50
```

A successful sign-in clears the count for its address. Restarting the app clears every count:

```sh
docker compose restart app
```

Behind a reverse proxy, the app counts the address in `X-Forwarded-For`. A proxy that does not send that header makes every client look like the proxy, so they all share one limit. The Caddy example above sends it.

## Use an existing PostgreSQL service

This entry starts only the app. You prepare and operate PostgreSQL separately.
Copy the example files and make `.env` private, as in [Create your settings file](#create-your-settings-file), if you have not already done so. Then set, in `.env`:

```dotenv
COMPOSE_FILE=compose.external-db.yml
COMPOSE_PROJECT_NAME=sidereal-external
DATABASE_PASSWORD='encoded-password'
```

And replace the `url` line in the `[database]` section of `sidereal.toml`:

```toml
[database]
url = "postgres://sidereal:${DATABASE_PASSWORD}@postgres.example.net:5432/sidereal?sslmode=verify-full"
```

Replace the example address, user name and password. External mode does not need `POSTGRES_PASSWORD`.
The password stays in `.env` as `DATABASE_PASSWORD`, and `database.url` references it as `${DATABASE_PASSWORD}`. Never write a password into `sidereal.toml`: it stays readable by every local user, as user `10001` needs. For a database that authenticates by certificate, leave `DATABASE_PASSWORD` empty and leave the reference out of the URL.
Start with the usual command:

```sh
docker compose up -d --build --wait
```

Compose does not check `database.url`. When it is missing, the app stops at start, before it serves any page, with an error that names `database.url`. When you kept the example file's URL, the error also names `POSTGRES_PASSWORD`, which external mode does not set.

The address must be reachable from the app container and match the database certificate.
Inside that container, `localhost` and loopback addresses refer to the app itself.
Use your service's reachable DNS name; your database administrator must permit the connection.

Percent-encode reserved characters in the user name and the password, such as `@` as `%40`, `/` as `%2F`, and `#` as `%23`. Put the password in `.env` already encoded.
Single-quote the `.env` value so dollar signs stay literal.
In `sidereal.toml`, write the URL in double quotes. Write a `\` in it as `\\`, a `"` as `\"`, and a literal `${` as `$${`.
Keep `.env` private and out of Git. `docker compose config` prints `DATABASE_PASSWORD`; keep its output private too.

### Prepare the dedicated database

Sidereal supports PostgreSQL 18 only. Use its current minor update, as recommended by the [PostgreSQL version policy](https://www.postgresql.org/support/versioning/).
Your external service need not match the bundled image's digest.

Ask your administrator for a dedicated, empty database and a dedicated non-superuser login that owns it.
The login should also own every object Sidereal creates. Neither superuser nor `CREATEDB` is required by the app.
The administrator controls network access and PostgreSQL client access rules.

The login needs `CONNECT` on the database and `USAGE` and `CREATE` on its `public` schema.
Object ownership permits future migration changes; see PostgreSQL's [schema privileges](https://www.postgresql.org/docs/18/ddl-schemas.html).
For an established database, it also needs migration-table reads and pending-migration writes, plus metadata reads and updates for first storage pairing.
A read-only runtime login is insufficient. Dedicated ownership covers these operations without granting cluster administration.

Each startup validates the server version and database contents, then applies pending migrations automatically.
It rejects unrelated tables, extensions, custom schemas, and unsupported migration histories before changing application data.
Do not point Sidereal at a shared application database, even if its tables use another schema.

### Select overrides

Append overrides to the selected entry in `.env`, for example:

```dotenv
COMPOSE_FILE=compose.external-db.yml:compose.storage-bind.yml:compose.database-tls.yml
SIDEREAL_HOST_STORAGE_PATH=/mnt/photos/sidereal-external-storage
SIDEREAL_HOST_DATABASE_TLS_PATH=/srv/sidereal-database-tls
```

Prepare each directory before starting. Storage preparation follows [Give the app access](#give-the-app-access).
On Windows, separate file names with `;` instead of `:`.
Alternatively, name the same files in every command:

```sh
docker compose -f compose.external-db.yml -f compose.storage-bind.yml -f compose.database-tls.yml up -d --build --wait
```

Do not combine external mode with `compose.database-bind.yml`.
That override configures the bundled database and fails configuration validation with the external entry.

### Verify database transport

Named remote hosts default to `verify-full` when `sslmode` is absent.
The example makes that protection explicit. The accepted modes are:

| `sslmode` | Protection |
|---|---|
| `verify-full` | Verifies certificate trust and the hostname |
| `verify-ca` | Verifies certificate trust, without checking the hostname |
| `disable` | Plaintext; use only as an explicit choice on a trusted network |

The app rejects `allow`, `prefer`, and `require`. Certificate failure never triggers a plaintext retry.
Literal loopback, `localhost`, and Unix sockets keep their local plaintext default.

The app's database TLS library trusts public roots compiled into the binary.
They update only when the image is rebuilt with updated dependencies.
The host trust store and additions to the image's `/etc/ssl/certs` do not change database trust.
For another CA, select `compose.database-tls.yml` in `.env`:

```dotenv
COMPOSE_FILE=compose.external-db.yml:compose.database-tls.yml
SIDEREAL_HOST_DATABASE_TLS_PATH=/srv/sidereal-database-tls
```

Then name the CA's file in `database.url`, by its path inside the container:

```toml
[database]
url = "postgres://sidereal:${DATABASE_PASSWORD}@postgres.example.net:5432/sidereal?sslmode=verify-full&sslrootcert=/etc/sidereal/postgres/ca.crt"
```

The override mounts the existing dedicated directory read-only at `/etc/sidereal/postgres`.
It refuses a missing directory and never creates it. Keep only the needed database certificates and keys there.
For client certificate authentication, add `sslcert=/etc/sidereal/postgres/client.crt` and `sslkey=/etc/sidereal/postgres/client.key` to the URL.

Grant UID/GID `10001:10001` directory traversal and file-read access, including mapped IDs on rootless hosts.
Restrict private-key access to the app's mapped identity; do not make keys world-readable.
The app and override never change file permissions. Named certificate files must be regular, readable files no larger than 1 MiB.

### Keep each installation's storage separate

For a fresh external database, use a new Compose project name, as in the example, or a new empty managed-storage bind directory.
Never reuse another installation's storage volume or bind directory.
An unpaired database can adopt a directory holding only a valid marker. Reusing that directory could pair two databases with one store.

This is a fresh-install procedure. Changing `COMPOSE_FILE` does not transfer an existing database or stop an old bundled database container.
Moving an established instance requires consistent copies of its database and matching managed storage; that migration is outside this guide.
A paired database refuses empty substitute storage with `storage marker is missing` and retains its pairing.
Restore the matching storage instead of making a new marker or resetting the database.

External PostgreSQL backups, access, upgrades, availability, and deletion remain your responsibility.
App-project `stop` and `down` commands leave the external service running.
`down --volumes` still deletes the app project's named storage volume, so a later start against its paired external database will refuse.
It does not delete the external database or host bind directories.
Back up and restore the external database together with its matching storage and private settings.
When storage is lost permanently, restore both locations from consistent backups or deliberately prepare a fresh database and fresh storage.
Never delete data or edit pairing records to make startup pass.

### Database availability and credential rotation

If PostgreSQL starts late, startup reports `database unreachable` and exits without serving HTTP.
Docker's restart policy retries until the database becomes available.
An outage after startup leaves `/healthz` available while `/readyz` fails.
Readiness recovers without restarting the app once PostgreSQL is usable again.
Logs report readiness loss and recovery; see [Troubleshoot a failed start or an unhealthy app](#troubleshoot-a-failed-start-or-an-unhealthy-app).

To rotate external credentials, change the password in PostgreSQL, update `DATABASE_PASSWORD` in `.env`, then recreate the app:

```sh
docker compose up -d --force-recreate --wait app
```

Existing exported shell settings override `.env`. Check them before applying the new password.
Changing `.env` alone never changes PostgreSQL's password.

## Choose where your data lives

Sidereal keeps data in two locations:

- **Storage** holds managed files. Today it holds only the storage marker, `.sidereal-storage.json`.
- **The database** holds PostgreSQL data, including the storage pairing.

In bundled mode, both live in Docker volumes named `storage` and `database` by default. You need no settings for this.
External mode creates only the `storage` volume; its database remains outside this Compose project.

You can keep either location, or both, in a directory on your machine instead. Choose each one independently.

### Prepare a host directory

Do this before the first start that uses the directory.

1. Mount the disk you want to use.
2. Create a new, empty, dedicated subdirectory on that disk, below its mount point. For example, create `/mnt/photos/sidereal-storage`, not `/mnt/photos`.
3. Create the subdirectory only while the disk is mounted. Never create it again while the disk is unmounted.
4. Give the app access, as the next section describes.

The dedicated subdirectory protects you when the disk fails to mount. The subdirectory then does not exist, so Compose refuses to start the service. Compose never creates a missing directory, and it never falls back to a Docker volume.

A disk's mount point itself is a poor choice. It still exists while the disk is unmounted. A newly formatted disk can also hold `lost+found`, and startup refuses storage that holds other files.

### Give the app access

The app runs as user and group `10001:10001`. It needs to create, write, sync, and delete files in the storage directory. Grant that access to the directory itself, for example:

```sh
sudo chown 10001:10001 /mnt/photos/sidereal-storage
```

Or keep your own ownership and add an access control entry:

```sh
setfacl -m u:10001:rwx /mnt/photos/sidereal-storage
```

Change only the new directory. Never change ownership or permissions of a whole disk or tree, and never run the app with more privileges. The app never changes ownership or permissions itself.

In bundled mode, the database directory needs no preparation beyond being new and empty.
The PostgreSQL image sets up its own files and user.

Some hosts need more:

- **Docker Desktop** (macOS and Windows): share the directory's drive or folder with Docker in Docker Desktop's file sharing settings.
- **Rootless Docker or Podman**: user IDs in the container map to a range of IDs on your machine. Grant access to the host ID that container user `10001` maps to. Usually that is the first ID of your range in `/etc/subuid`, plus 10000.
- **SELinux**: label the new directory so containers may use it, for example `chcon -t container_file_t /mnt/photos/sidereal-storage`. Do not turn SELinux off.
- **Access control lists**: an entry that denies `10001` overrides the owner bits. Check with `getfacl`.

Storage must support creating files exclusively and syncing files and folders to disk. Some network shares do not. On such storage, the first start fails with an error that names a sync step.

Keep PostgreSQL data on a local disk that suits a database. Do not put it on a network share.

### Select the directories in `.env`

Add the settings to `.env`, so every later command uses them. This example keeps both locations in host directories:

```sh
COMPOSE_FILE=compose.yml:compose.storage-bind.yml:compose.database-bind.yml
SIDEREAL_HOST_STORAGE_PATH=/mnt/photos/sidereal-storage
SIDEREAL_HOST_DATABASE_PATH=/srv/sidereal-database
```

To move only one location, list only its file after `compose.yml`:

| Keep in a host directory | `COMPOSE_FILE` | Path setting |
|---|---|---|
| Storage only | `compose.yml:compose.storage-bind.yml` | `SIDEREAL_HOST_STORAGE_PATH` |
| Database only | `compose.yml:compose.database-bind.yml` | `SIDEREAL_HOST_DATABASE_PATH` |
| Both | `compose.yml:compose.storage-bind.yml:compose.database-bind.yml` | Both |

On Windows, separate the files with `;` instead of `:`, for example `compose.yml;compose.storage-bind.yml`.

Use absolute paths. Compose reads a relative path from the repository root.

Then start the instance with the same command as before:

```sh
docker compose up -d --build --wait
```

You can name the files on the command line instead of setting `COMPOSE_FILE`. Then name them in every command, in the same order:

```sh
docker compose -f compose.yml -f compose.storage-bind.yml -f compose.database-bind.yml up -d --build --wait
```

To check your selection, run `docker compose config` and read the `volumes` entries of `app` and `db`. That command also prints your password, so do not share its output.

Compose stops with an error that names the setting when a selected path is empty or unset. It stops with `bind source path does not exist` when the directory is missing.

### Host paths and container paths

The app sees storage at `/var/lib/sidereal/storage`, the `storage.root` that the example file sets, whichever location you chose. Its error messages name that container path. It maps to `SIDEREAL_HOST_STORAGE_PATH` when you use the storage override, and to the `storage` volume otherwise. Keep `storage.root` as the example sets it.

### Stop before you change a mount

Stop the instance with `docker compose stop` before you unmount, remount, or move a disk. Start it again once the disk is back. The app checks storage only when it starts.

## Startup checks your storage

Each start compares the storage marker with the pairing in the database before it serves any page:

| Database | Storage | What startup does |
|---|---|---|
| Not paired yet | Empty | Writes a new marker and records its identity. This is a first start |
| Not paired yet | Only a valid marker | Records that marker's identity. This finishes an interrupted first start |
| Not paired yet | Other files | Refuses. It does not adopt or change the files |
| Paired | The matching marker | Starts normally |
| Paired | No marker | Refuses with `storage marker is missing` |
| Paired | Another or a damaged marker | Refuses and changes neither identity |

Startup never replaces a marker or a pairing. It never deletes files it did not create.

### When startup reports a missing marker

The database remembers storage that is not there. Usually a disk is not mounted, or a path setting names the wrong directory.

1. Stop the instance: `docker compose stop`.
2. Mount the disk, or correct the path setting in `.env`.
3. Start the instance again.

Do not create a new marker, and do not empty the storage location to make startup pass. Either would pair the database with storage that does not hold its files.

### What the marker does not do

- It identifies storage. It does not prove that files are intact.
- A database that is not paired yet accepts any directory that holds only a valid marker.
- It does not stop two instances from using the same storage. Give each instance its own storage and database.
- It does not detect a mount that changes while the app runs.

## Stop, restart, and update

| You want to | Run | What happens to your data |
|---|---|---|
| Stop the instance | `docker compose stop` | Kept |
| Start it again | `docker compose up -d --wait` | Kept |
| Remove the containers | `docker compose down` | Kept |
| Create the containers again | `docker compose down`, then `docker compose up -d --wait` | Kept |
| Update to newer code | `git pull`, then `docker compose up -d --build --wait` | Kept |

Removing the containers keeps both data locations, whether they are Docker volumes or host directories.
In external mode these commands manage only the app; the database service remains separate.

## What Sidereal keeps

| Item | Where it lives | After `docker compose down --volumes` |
|---|---|---|
| `.env`, with your password and mount settings | The repository root | Kept |
| `sidereal.toml`, with the app's settings | The repository root | Kept |
| Storage, with the storage marker | The `storage` volume, or `SIDEREAL_HOST_STORAGE_PATH` | Deleted from the volume. Kept in a host directory |
| Bundled database, with the storage pairing | The `database` volume, or `SIDEREAL_HOST_DATABASE_PATH` | Deleted from the volume. Kept in a host directory |
| External database, with the storage pairing | Your separate PostgreSQL service | Kept; managed by its administrator |

Back up `.env`, `sidereal.toml` and both data locations together. The marker and the pairing must match when you restore them. An external installation restored without its `sidereal.toml` loses its database address, certificate settings, trusted proxies and allowed origins. Back up a secret file that a `${file:...}` reference names with them, and restore it with owner-only permissions.

## Delete the data

Only this command deletes data:

```sh
docker compose down --volumes
```

It removes the containers and the Docker volumes. It never deletes a host directory. No other command in this guide deletes data.

When you use only one host directory, this command deletes one location and keeps the other:

- **Database kept, storage deleted**: every later start refuses with `storage marker is missing`.
- **Database deleted, storage kept with only its marker**: the new database adopts that marker on the next start.
- **Database deleted, storage kept with other files**: every later start refuses.

To delete everything in bundled mode, run `docker compose down --volumes`, then delete the contents of each host directory you use.
External mode additionally requires your database administrator to remove its dedicated database deliberately.

### When storage is lost for good

If paired storage cannot come back, choose one:

- Restore both locations from copies taken at the same time.
- Start fresh: run `docker compose down --volumes`, then empty or replace both data locations.

Startup cannot tell a first start from losing both locations at once. When the database and storage are both empty, it starts fresh. Keep both locations safe together.

## Recover access

Use `siderealctl reset-admin-password` when you need administrator access from the machine that runs Sidereal:

- No administrator exists yet, and you want to create one without the web page.
- You forgot the administrator's password.
- You think someone else has signed in, and you want to sign out every browser.

The command reads the same `sidereal.toml` and password as the app, and it never changes the database's structure. It needs only the database settings, so a mistake elsewhere in the file does not stop it.

### Run it at the terminal

```sh
docker compose exec app siderealctl reset-admin-password
```

The command reads `sidereal.toml` afresh, but the running app keeps the settings it started with. If you changed `database.url` since the app started, apply the change first with `docker compose up -d`, so that the command resets the database the app uses.

When the app container cannot start, run the command in a one-off app container instead. It has the app's mounts, environment and network. In bundled mode the database must be running, so start it first with `docker compose up -d db`:

```sh
docker compose run --rm --no-deps app siderealctl reset-admin-password
```

The command first says what it will do:

| What it finds | It prints | It asks for |
|---|---|---|
| No administrator | `No administrator exists. Creating one.` | A username, then a password twice |
| An administrator | `Administrator <name> exists. Setting a new password and ending every session.` | A password twice |

The password must be 8 to 256 bytes. The command does not show it as you type.

If you press Enter without typing a password, the command makes one up. It prints it once, on a line that starts with `Generated password:`. Copy it to your password manager. If other people can see your terminal or its history, sign in and set a password of your own.

### Run it from a script

Add `-T` to `docker compose exec` or `docker compose run`, and pipe the password to the command's input with `--password-stdin`. The command reads the first line and removes its line ending:

```sh
printf '%s\n' "$NEW_PASSWORD" | docker compose exec -T app siderealctl reset-admin-password --username sam --password-stdin
```

- **No administrator yet:** `--username` is required.
- **An administrator exists:** `--username` is optional. When you give it, it must be the administrator's username, or the command stops without a change.
- **An empty line, or no input:** the command stops without a change. It never makes up a password in a script.

### What a reset changes

A reset sets the new password and signs out every browser and client at once. The command prints how many sessions it ended. Everyone signs in again with the new password.

A reset or a create prints one line that starts with `security event:` on the command's standard error. The same line appears in the app's log, so you can find it later with `docker compose logs app`. For example:

```text
security event: kind=access_recovery outcome=success source=siderealctl username="sam" sessions_ended=2
```

The app's log gets the line only while the app is running. The command always prints it.

The command changes nothing when it stops early: for a wrong username, a password that breaks the rules, passwords that do not match, or input that ends before an answer. It prints the reason on one line and exits with status 1.

### When it says the schema is not current

`database schema is not current: start the server first; it applies the migrations`

The database is empty, or an update has not finished. Start the instance with `docker compose up -d --wait`, wait until it is healthy, and run the command again.

## Things to know

### Changing the password later does not change the database's password

PostgreSQL reads `POSTGRES_PASSWORD` only on the first start, when it creates the database. If you change the value in `.env` afterwards, the app uses the new password, the database still expects the old one, and the app fails to start. Put the old value back to fix it.

### Compose can print your password

`docker compose config` prints the settings it resolved, including the password. The app's own logs never print it.

### Going back to an older release

After an update, the database holds a newer migration history. An older app refuses to start against it. To go back, restore copies of both data locations taken before the update. Do not edit the migration history, and do not delete data to force an older release to start.

### Give each instance its own project name

Compose names an instance after the folder that holds `compose.yml`. Two clones in folders with the same name share their containers, volumes, and image. To run a second instance, set a different `COMPOSE_PROJECT_NAME` and a different `SIDEREAL_HOST_PORT` for it.

### Running the server outside the image

`sidereal-server` and `siderealctl` read `/etc/sidereal/sidereal.toml`, or the file that `--config <path>` names. Neither reads `.env`, which only Compose loads. Give the password another way: a `${file:/path}` reference to a file only the server's user can read, or a variable that the process manager sets, such as a systemd `EnvironmentFile=` with mode 600, referenced as `${DATABASE_PASSWORD}`. `siderealctl` needs the same source.

The example file sets `http.web_root` to the image's folder of built web pages, which the app user cannot write. If you set `http.web_root` yourself, make sure only people you trust can write to that folder. The server serves whatever the folder holds, and it follows symbolic links.

Keep `storage.root` and `http.web_root` apart: they must not overlap. Anyone can read what the web folder serves, without signing in, so your originals must never be inside it. The server refuses to start when the two settings name the same folder, or when one folder holds the other, after it follows symbolic links. It cannot see a link or a mount that someone makes inside `http.web_root` later. So make sure that no mount and no symbolic link exposes `storage.root` inside `http.web_root`.

The server resolves `http.web_root` once, when it starts. If `http.web_root` is a symbolic link and you point it at a new build, the server keeps serving the old folder until you restart it.

## Troubleshoot a failed start or an unhealthy app

Run `docker compose ps` to see the containers' health. Read `docker compose logs app` for the cause.
Add `-t` to the logs command when you need timestamps.

A running but `unhealthy` app has failed its recent readiness checks. `/healthz` still answers while HTTP runs; `/readyz` checks the database and schema.
Docker checks readiness every 10 seconds and marks the app unhealthy after three failed checks. It can take up to 40 seconds to notice an outage.
Docker does not restart a container just because it is unhealthy. The app recovers on its own after the database becomes usable.
The logs report each change once, for example `readiness: not ready (database unreachable)`, then `readiness: ready`.
Repeated checks with the same result add no line. A stalled schema check reports `readiness: not ready (timed out)`.

A failed startup exits. Docker's restart policy starts the app again, so a database that starts late needs no action.
After correcting `.env` or `sidereal.toml`, run `docker compose up -d --force-recreate --wait app` to apply the settings and retry.

When `docker compose up` stops with `bind source path does not exist` and the path of `sidereal.toml`, the file is missing. Run `cp sidereal.example.toml sidereal.toml`, then start again.

| Message starts with | Likely cause | Recovery step |
|---|---|---|
| `/etc/sidereal/sidereal.toml:` | A wrong key, type, value, line or reference in `sidereal.toml` | Correct the key, line or variable that the message names |
| `missing database configuration` | `database.url` is absent | Set the dedicated PostgreSQL database URL as `database.url` in `sidereal.toml` |
| `invalid database configuration` | Invalid URL or TLS mode | Correct `database.url` |
| `database TLS certificate file unreadable` | A certificate path is missing, unreadable, not a regular file, or larger than 1 MiB | Check `sslrootcert`, `sslcert`, and `sslkey` paths and read access inside the container |
| `database unreachable` | DNS, a refused connection, a silent host, or PostgreSQL starting or shutting down | Start PostgreSQL or wait for it to become available |
| `database login rejected` | Wrong credentials or a PostgreSQL client access rule | Correct the configured credentials or access rule; changing `.env` does not change an existing database's password |
| `database TLS verification failed` | An untrusted certificate or the wrong hostname | Configure a trusted CA and the hostname on the database certificate |
| `database does not exist` | The configured database name is absent | Create the dedicated database named in the configuration |
| `database connection failed` | Another connection fault | Check the PostgreSQL service's logs |
| `database permission denied` | The configured role lacks required privileges | Grant that role the required database, schema, and table privileges |
| `unsupported database version` | PostgreSQL is outside the supported major version | Use PostgreSQL 18; never downgrade existing data |
| `database is not an empty or owned Sidereal database` | The URL names unrelated data or an unrecognized identity | Correct the URL to use this instance's dedicated database |
| `incompatible migration history` | A newer release or damaged migration records | Use that newer release or a later one; investigate damaged or unexplained records while keeping all data as it is |
| `incompatible database schema` | The schema differs from the expected Sidereal schema | Investigate the difference before restoring a known compatible copy of both data locations |
| `database startup deadline exceeded` | A startup lock or later startup query stalled | Check competing starts and database locks before increasing `database.startup_timeout_seconds` |
| `database migration failed` | Migration permissions, a lock, or the migration deadline | Correct the reported cause in PostgreSQL's logs and restart; adjust `database.migration_timeout_seconds` if needed |
| `storage` or `invalid storage configuration` | A missing mount, damaged or mismatched marker, or denied storage operation | Stop the instance and restore the matching mount and app-user access; follow [Startup checks your storage](#startup-checks-your-storage) |

Deleting volumes or data directories is never a recovery step: it destroys the library.
Do not run `docker compose down --volumes` to fix a failed start.
Editing migration records or the schema by hand to force a start is never a recovery step.
A migration history from a newer release needs that release or a later one, never an older binary.
