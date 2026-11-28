# Self-Hosting

The sync server, its PostgreSQL database and, optionally, the web app run with Docker Compose on one host. Caddy runs on the host outside of Docker, terminates TLS and proxies to the containers, which only listen on `127.0.0.1`.

```
App ─────HTTPS──▶ Caddy (host) ──▶ 127.0.0.1:API_PUBLISHED_PORT ──▶ backend (container) ──▶ db (container)
Browser ─HTTPS──▶ Caddy (host) ──▶ 127.0.0.1:WEB_PUBLISHED_PORT ──▶ web (container)
```

In the app, open the settings, enter your server, e.g. `sync.example.com`, while signed out and create an account. Without a scheme, the app uses `https://`. The apps keep updating from paceless.one, so keep the sync server on the version of the apps. The web app at app.paceless.one can use your server too once `WEB_ORIGINS` includes `https://app.paceless.one`.

## Requirements

- A Linux host with Docker and the Docker Compose plugin
- [Caddy](https://caddyserver.com) on the host
- A domain for the sync server, e.g. `sync.example.com`, and optionally one for the web app, e.g. `app.example.com`
- Optionally an SMTP account for the codes that confirm email addresses and reset passwords. Without one, the server logs the emails instead

## 1. Get the Repository

Check out the tag of a release:

```sh
git clone https://github.com/konstantintutsch/paceless.git
cd paceless
git checkout v0.17.0
```

## 2. Configure

```sh
cp backend/.env.example backend/.env
chmod 600 backend/.env
```

Edit `backend/.env`:

| Variable             | Value                                                                                                                       |
| -------------------- | --------------------------------------------------------------------------------------------------------------------------- |
| `POSTGRES_DB`        | Name of the database, e.g. `paceless`                                                                                       |
| `POSTGRES_USER`      | Database user, e.g. `paceless`                                                                                              |
| `POSTGRES_PASSWORD`  | A random password. It is part of `DATABASE_URL`, so it must not contain characters that need URL escaping                   |
| `DATABASE_HOST`      | Keep `db`                                                                                                                   |
| `DATABASE_URL`       | Keep it, it is built from the variables above                                                                               |
| `API_HOST`           | Keep `0.0.0.0`                                                                                                              |
| `API_PORT`           | Keep `8000`                                                                                                                 |
| `API_PUBLISHED_PORT` | Port on `127.0.0.1` of the host that Caddy proxies to, e.g. `60100`                                                         |
| `JWT_SECRET`         | A long random secret that signs access tokens. Changing it invalidates all access tokens                                    |
| `SMTP_URL`           | e.g. `smtps://user:password@smtp.example.com`, `@` in the user escaped as `%40`. Empty to log the emails instead            |
| `MAIL_FROM`          | Sender of the emails, e.g. `Paceless <paceless@example.com>`                                                                |
| `TOTP_ISSUER`        | Name shown in authenticator apps, e.g. `Paceless`                                                                           |
| `TOTP_KEY`           | 32 random bytes in base64 that encrypt the two-factor secrets. Changing it locks out users with two-factor authentication   |
| `OPENAPI`            | `false`, disables the OpenAPI document and the Swagger UI                                                                   |
| `WEB_ORIGINS`        | Origins of the web apps that may use the server, comma-separated, e.g. `https://app.example.com`                            |
| `WEB_PUBLISHED_PORT` | Port on `127.0.0.1` of the host that Caddy proxies the web app to, e.g. `60101`                                             |
| `PACELESS_SERVER`    | Sync server built into the web app, e.g. `sync.example.com`, `sync.paceless.one` if missing. Only read when building the image |

Generate the secrets, e.g.:

```sh
openssl rand -hex 32     # POSTGRES_PASSWORD
openssl rand -hex 64     # JWT_SECRET
openssl rand -base64 32  # TOTP_KEY
```

The sync server does not start if a variable is missing or invalid.

## 3. Start

```sh
docker compose --file backend/compose.yaml up --build --detach
```

This builds the images `paceless/backend` and `paceless/web`, starts the database, the web app and, once the database is healthy, the sync server, which applies pending migrations. The containers restart automatically, the database keeps its data in `backend/postgres/`.

Instead of building, you can use the images of CI, `latest`, a version such as `0.17.0` or `main`, in `backend/compose.override.yaml`. The web image of CI uses `sync.paceless.one`; for another server, build the web app yourself.

```yaml
services:
  backend:
    image: ghcr.io/konstantintutsch/paceless/backend:0.17.0
  web:
    image: ghcr.io/konstantintutsch/paceless/web:0.17.0
```

```sh
docker compose --file backend/compose.yaml --file backend/compose.override.yaml pull
docker compose --file backend/compose.yaml --file backend/compose.override.yaml up --detach
```

## 4. Set Up Caddy

```caddy
sync.example.com {
    reverse_proxy 127.0.0.1:60100
}

app.example.com {
    reverse_proxy 127.0.0.1:60101
}
```

```sh
sudo systemctl reload caddy
```

Caddy gets the TLS certificates and sets `X-Forwarded-For`, by which the sync server rate-limits requests that check credentials. The server is only reachable through Caddy, so clients cannot forge it.

## 5. Check

```sh
curl --fail https://sync.example.com/health
docker compose --file backend/compose.yaml ps
docker compose --file backend/compose.yaml logs --follow backend
```

## Admin Dashboard

At `/admin`, e.g. `https://sync.example.com/admin`, admins see the accounts with their devices, sign out devices, disable two-factor authentication, grant or take away the admin role and delete accounts. Give the role to the first admin in the database:

```sh
docker compose --file backend/compose.yaml exec db sh -c 'psql --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" --command "UPDATE users SET admin = TRUE WHERE email = '"'"'admin@example.com'"'"'"'
```

Admins cannot take the role from themselves or delete their own account, so one admin always stays.

## Update

Read the release's section in `CHANGELOG.md`, back up the database, then:

```sh
git fetch --tags
git checkout v0.18.0
docker compose --file backend/compose.yaml up --build --detach
```

## Backup and Restore

```sh
docker exec paceless-db sh -c 'pg_dump --username "$POSTGRES_USER" --format custom "$POSTGRES_DB"' > paceless-$(date +%F).dump
docker exec --interactive paceless-db sh -c 'pg_restore --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" --clean --if-exists' < paceless-2026-11-18.dump
```

Also keep a copy of `backend/.env`.

## Stop

```sh
docker compose --file backend/compose.yaml down
```

This keeps the data in `backend/postgres/`.
