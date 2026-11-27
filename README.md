# Paceless

Paceless is a productivity app that gets you to large goals with small steps. You order today's tasks from most to least important, work on one at a time and see only that task and its timer. Every task belongs to a goal, the time worked is tracked per goal, and recurring tasks, e.g. weekly training sessions, show up as a task on their day.

Paceless works fully offline and without an account. An optional account on a sync server keeps several devices in sync.

## Components

| Directory  | Contents                                                                             |
| ---------- | ------------------------------------------------------------------------------------ |
| `app/`     | Mac, Linux, Windows and web app, written in Rust with Slint, stores its data locally |
| `web/`     | Page and container that serve the app in the browser, built with Trunk and Caddy     |
| `backend/` | Sync server, written in Rust with axum, stores data in PostgreSQL                    |
| `shared/`  | Types shared by the apps and the sync server                                         |

The apps and the sync server always share the same version, see `CHANGELOG.md`.

## Development

Requirements: Rust, [just](https://just.systems), Docker for the sync server and the web app, `rsvg-convert` (librsvg) for the disk image and [minisign](https://jedisct1.github.io/minisign/) to sign it and the update archive. Checking the lints of the web app also needs the Rust target `wasm32-unknown-unknown` (`rustup target add wasm32-unknown-unknown`) and clang, which builds SQLite for it.

```sh
just mac      # run the Mac app
just linux    # run the Linux app, on Linux
just windows  # run the Windows app, on Windows
just web      # build the web app's image and serve it on http://localhost:8080, also to other devices on the network
just backend  # start the sync server and its database, configured in backend/.env
just down     # stop the sync server and its database
just test-backend  # run the sync server on http://localhost:60100 with a throwaway database and the admin admin@example.com (password123), logging emails instead of sending them
just fmt      # format the code
just check    # check formatting, lints and tests
just check-web  # check the lints of the web app
just dmg      # build Paceless.app, Paceless-<version>.dmg and Paceless-<version>.zip in target/release and sign them
just linux-release    # build Paceless-<version>-linux-<architecture>.tar.gz in target/release, on Linux
just windows-release  # build Paceless-<version>-windows-<architecture>.zip in target/release, on Windows
just cross    # build the Linux app for linux/amd64 and the Windows app for x86_64 in Docker, as those archives in target/release, and sign them
just deploy host:directory  # build the Mac, Linux and Windows apps and copy the Mac app's .zip, .dmg and their signatures and the archives of the Linux and Windows apps to a directory on a server, and load the images of the sync server and the web app into Docker on that host
```

The apps sync with the server in `PACELESS_SERVER` at build time, `sync.paceless.one` by default, e.g. `PACELESS_SERVER=http://localhost:60100 just mac` or `PACELESS_SERVER=http://localhost:60100 just web`.

The web app keeps its data in the browser's IndexedDB, per origin, so `http://localhost:8080` and `http://127.0.0.1:8080` have their own. It loads the database into memory and writes changes back, so only one tab at a time can open it; a second tab shows an alert instead. Browsers allow this lock only over HTTPS or on `localhost`, so over plain HTTP, e.g. `http://<IP of the Mac>:8080` on another device, every tab opens the database.

For a local sync server, copy `backend/.env.example` to `backend/.env`. With `OPENAPI=true`, the OpenAPI document is served at `/openapi.json` and the Swagger UI at `/swaggerui`.

## Production Deployment

In production, the sync server, its PostgreSQL database and the web app run with Docker Compose on one host. Caddy runs on that host outside of Docker, terminates TLS and proxies to the sync server and the web app, which only listen on `127.0.0.1`.

```
Mac app ──HTTPS──▶ Caddy (host) ──▶ 127.0.0.1:API_PUBLISHED_PORT ──▶ backend (container) ──▶ db (container)
Browser ──HTTPS──▶ Caddy (host) ──▶ 127.0.0.1:WEB_PUBLISHED_PORT ──▶ web (container, Caddy with the files)
   └─────────── web app ──HTTPS──▶ sync server, as above
```

### Requirements

- A Linux host with Docker and the Docker Compose plugin
- [Caddy](https://caddyserver.com) on the host
- A domain, e.g. `sync.example.com`, whose DNS records point to the host, and one for the web app, e.g. `app.example.com`
- An SMTP account for password reset emails

### 1. Get the Repository

Check out the tag of the release to deploy:

```sh
git clone git@github.com:konstantintutsch/paceless.git
cd paceless
git checkout v0.1.0
```

### 2. Configure

```sh
cp backend/.env.example backend/.env
```

Edit `backend/.env`:

| Variable             | Production value                                                                                                   |
| ---------- | ------------------------------------------------------------------------------------ |
| `POSTGRES_DB`        | Name of the database, e.g. `paceless`                                                                              |
| `POSTGRES_USER`      | Database user, e.g. `paceless`                                                                                     |
| `POSTGRES_PASSWORD`  | A random password, see below. It is part of `DATABASE_URL`, so it must not contain characters that need URL escaping |
| `DATABASE_HOST`      | Host name of the database container, keep `db`                                                                     |
| `DATABASE_URL`       | Built from the variables above, keep it                                                                            |
| `API_HOST`           | Keep `0.0.0.0`, the server listens on all interfaces inside its container                                          |
| `API_PORT`           | Port inside the container, keep `8000`                                                                             |
| `API_PUBLISHED_PORT` | Port on `127.0.0.1` of the host that Caddy proxies to, e.g. `60100`                                                |
| `JWT_SECRET`         | A long random secret that signs access tokens. Changing it invalidates all access tokens                           |
| `SMTP_URL`           | SMTP server for password reset emails, e.g. `smtps://user:password@smtp.example.com`. URL-escape `@` in the user as `%40` |
| `MAIL_FROM`          | Sender of the emails, e.g. `Paceless <paceless@example.com>`                                                       |
| `TOTP_ISSUER`        | Name shown in authenticator apps, e.g. `Paceless`                                                                  |
| `TOTP_KEY`           | 32 random bytes in base64 that encrypt the TOTP secrets in the database, see below. Changing it locks out users with two-factor authentication |
| `OPENAPI`            | `false`, disables the OpenAPI document and the Swagger UI                                                          |
| `RELEASE_DIRECTORY`  | Keep `/releases`, Docker Compose mounts `backend/releases` there                                                   |
| `WEB_ORIGINS`        | Origins of the web apps that may call the sync server from the browser, comma-separated, e.g. `https://app.example.com` |
| `WEB_PUBLISHED_PORT` | Port on `127.0.0.1` of the host that Caddy proxies the web app to, e.g. `60101`                                    |
| `PACELESS_SERVER`    | Sync server built into the web app, e.g. `sync.example.com`, `sync.paceless.one` if missing. Only read when building the image |

Generate the secrets, for example with:

```sh
openssl rand -hex 32  # POSTGRES_PASSWORD
openssl rand -hex 64  # JWT_SECRET
openssl rand -base64 32  # TOTP_KEY
```

The sync server does not start if a variable is missing or invalid.

Keep `backend/.env` readable only by its owner:

```sh
chmod 600 backend/.env
```

### 3. Start

```sh
docker compose --file backend/compose.yaml up --build --detach
```

This builds the images `paceless/backend:latest` and `paceless/web:latest` from the repository, starts the database, the web app and, once the database is healthy, the sync server. On start, the sync server applies all pending database migrations.

All containers restart automatically. The database stores its data in `backend/postgres/`.

Instead of building on the host, you can use the images that CI pushes to the Gitea container registry: `latest` and the version tags such as `0.1.0` and `0.1` for releases, `main` for the main branch. Override the image in `backend/compose.override.yaml`, then pull and start without `--build`:

```yaml
services:
  backend:
    image: <registry>/konstantin/paceless/backend:0.1.0
  web:
    image: <registry>/konstantin/paceless/web:0.1.0
```

The web images of CI use `sync.paceless.one`. For another sync server, build the web app on the host.

```sh
docker compose --file backend/compose.yaml --file backend/compose.override.yaml pull
docker compose --file backend/compose.yaml --file backend/compose.override.yaml up --detach
```

### 4. Set Up Caddy

Add the domain to the `Caddyfile` with the port from `API_PUBLISHED_PORT`:

```caddy
sync.example.com {
    reverse_proxy 127.0.0.1:60100
}
```

Add the domain of the web app with the port from `WEB_PUBLISHED_PORT`, and its origin, e.g. `https://app.example.com`, to `WEB_ORIGINS`:

```caddy
app.example.com {
    reverse_proxy 127.0.0.1:60101
}
```

Reload Caddy:

```sh
sudo systemctl reload caddy
```

Caddy gets a TLS certificate for the domain and sets `X-Forwarded-For` to the address of the client. The sync server rate-limits sign-in and other requests that check credentials per client address from this header. The sync server is only reachable through Caddy, so clients cannot forge it.

### 5. Check

```sh
curl --fail https://sync.example.com/health
docker compose --file backend/compose.yaml ps
docker compose --file backend/compose.yaml logs --follow backend
```

`/health` answers `200 OK`, and the containers are up, the database and the sync server `healthy`. `https://app.example.com` shows the web app.

In the Mac app, open the settings, enter `sync.example.com` as the server and create an account. Without a scheme, the app uses `https://`.

### Admin Dashboard

The sync server serves a dashboard to manage the users at `/admin`, e.g. `https://sync.example.com/admin`. It lists the accounts with their signed-in devices, and signs out devices, disables two-factor authentication, grants or takes away the admin role and deletes accounts. It also shows the feedback sent from the About tab of the apps' settings, newest first, with the email address of the account or, when signed out, the one the sender entered. Only users with the admin role can sign in to it. Give it to the first admin in the database:

```sh
docker compose --file backend/compose.yaml exec db sh -c 'psql --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" --command "UPDATE users SET admin = TRUE WHERE email = '"'"'admin@example.com'"'"'"'
```

Admins cannot take the role from themselves or delete their own account in the dashboard, so one admin always stays.

### Update

Read the release's section in `CHANGELOG.md` first. Back up the database, then check out the new tag and rebuild:

```sh
git fetch --tags
git checkout v0.2.0
docker compose --file backend/compose.yaml up --build --detach
```

The sync server applies new migrations on start.

### App Updates

The Mac, Linux and Windows apps that use the sync server update themselves to its version. On a Mac, check out the tag of the release, then build the Mac app and copy it to `backend/releases/` on the host, before or right after starting the new version:

```sh
just deploy host:paceless/backend/releases
```

The destination is any `scp` destination, e.g. `user@host:/path`. Besides the update archive `Paceless-<version>.zip` and its signature `Paceless-<version>.zip.minisig`, it copies the disk image `Paceless-<version>.dmg`, the archives of the Linux and Windows apps for x86_64 `Paceless-<version>-linux-x86_64.tar.gz` and `Paceless-<version>-windows-x86_64.zip`, and the signatures of all three, named like them with `.minisig` added.

The server removes the files of versions older than its own from `RELEASE_DIRECTORY` at the start and every hour, but keeps those of the newest version there, so at least one release stays.

Apps check `GET /release` at launch, after signing in and every hour. When the server is newer, they download the signature from `GET /release/<system>/signature` and the archive from `GET /release/<system>`, where the system is `mac`, `linux` or `windows`, replace their `Paceless.app` or their executable and open again. The Linux and Windows apps unpack the archive with `tar`, on Windows the one of the system, which comes with Windows 10 and newer. Until both are there, the server answers `404 Not Found` and the apps try again later.

The website links `GET /download/mac` instead, the disk image of the newest version in the release directory, and `GET /download/linux` and `GET /download/windows`, the archives of the Linux and Windows apps. While a file of the server's version is missing, they answer the one of an older version.

The apps only install an archive signed with the key of `app/bundle/minisign.pub`, which is built into them, and whose trusted comment is `Paceless <version>` of the version the server announces. A server that hands out a forged archive or an older signed one cannot replace the app. The app needs write access to the directory it is installed in, e.g. `/Applications`.

### Backup and Restore

Back up the database with `pg_dump`:

```sh
docker exec paceless-db sh -c 'pg_dump --username "$POSTGRES_USER" --format custom "$POSTGRES_DB"' > paceless-$(date +%F).dump
```

Restore a backup into the running database:

```sh
docker exec --interactive paceless-db sh -c 'pg_restore --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" --clean --if-exists' < paceless-2026-11-18.dump
```

Also keep a copy of `backend/.env`.

### Stop

```sh
docker compose --file backend/compose.yaml down
```

This keeps the data in `backend/postgres/`.

## Mac App

`just dmg` builds `target/release/Paceless-<version>.dmg` and the update archive `target/release/Paceless-<version>.zip` and signs both with minisign. The app is signed ad hoc, without a Developer ID. On the first launch, right-click the app and choose Open.

### Signing Key

Releases are signed with the secret key in `~/.minisign/paceless.key`, or the file in `PACELESS_SIGNING_KEY`. Its public key is `app/bundle/minisign.pub`. `just dmg` fails if the key does not match it. Create the key pair once, protected by a password:

```sh
minisign -G -s ~/.minisign/paceless.key -p app/bundle/minisign.pub
```

Keep a backup of the secret key and its password. Without it, the apps cannot be updated anymore and need a new installation from a disk image signed with the new key. A new key pair takes effect for apps of the release that contains its public key.

### Verify the Disk Image

Before installing, check that the disk image was signed with the key of the release:

```sh
minisign -V -p app/bundle/minisign.pub -m Paceless-<version>.dmg
```

The signature `Paceless-<version>.dmg.minisig` is expected next to the disk image. The output ends with `Trusted comment: Paceless <version>`.

## Linux and Windows App

On Linux, `just linux-release` builds the app as `target/release/Paceless-<version>-linux-<architecture>.tar.gz` with the executable `paceless`. On Windows, `just windows-release` builds `target\release\Paceless-<version>-windows-<architecture>.zip` with `paceless.exe`, its recipes run in PowerShell. On any system with Docker, `just cross` builds both archives in Docker, the Linux app for `linux/amd64` or the platform it is given, e.g. `just cross linux/arm64`, and the Windows app for x86_64 with MinGW, and signs them with the key of the Mac app, see Signing Key; `just deploy` builds them too. Check an archive like the disk image, e.g. `minisign -V -p app/bundle/minisign.pub -m Paceless-<version>-linux-x86_64.tar.gz`. On Linux, building needs the development files of fontconfig and xkbcommon, e.g. `libfontconfig1-dev` and `libxkbcommon-dev` on Debian and Ubuntu. Release builds for x86_64 update themselves like the Mac app, see App Updates, if they may write to the directory of their executable.

## License

See `LICENSE.txt`.
