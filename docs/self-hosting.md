# Self-Hosting

The sync server, its PostgreSQL database and, optionally, the web app run with Docker Compose on one host, from the images on GitHub. They only listen on `127.0.0.1`, behind a reverse proxy on the host that terminates TLS.

In the app, open the settings, enter your server, e.g. `sync.example.com`, while signed out and create an account. Without a scheme, the app uses `https://`. The apps keep updating from paceless.one, so keep the sync server on the version of the apps.

## Requirements

- A Linux host with Docker and the Docker Compose plugin
- A reverse proxy on the host, e.g. [Caddy](https://caddyserver.com), and a domain for the sync server, e.g. `sync.example.com`, and optionally one for the web app, e.g. `app.example.com`
- Optionally an SMTP account for the codes that confirm email addresses and reset passwords. Without one, the server logs the emails instead

## 1. Get the Configuration

Download the Compose file and the example configuration of a release into a directory of their own:

```sh
mkdir paceless && cd paceless
curl --fail --location --output compose.yaml https://raw.githubusercontent.com/konstantintutsch/paceless/v0.17.0/backend/compose.yaml
curl --fail --location --output .env https://raw.githubusercontent.com/konstantintutsch/paceless/v0.17.0/backend/.env.example
chmod 600 .env
```

## 2. Configure

Edit `.env`:

| Variable             | Value                                                                                                                     |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| `POSTGRES_DB`        | Name of the database, e.g. `paceless`                                                                                     |
| `POSTGRES_USER`      | Database user, e.g. `paceless`                                                                                            |
| `POSTGRES_PASSWORD`  | A random password. It is part of `DATABASE_URL`, so it must not contain characters that need URL escaping                 |
| `DATABASE_HOST`      | Keep `db`                                                                                                                 |
| `DATABASE_URL`       | Keep it, it is built from the variables above                                                                             |
| `API_HOST`           | Keep `0.0.0.0`                                                                                                            |
| `API_PORT`           | Keep `8000`                                                                                                               |
| `API_PUBLISHED_PORT` | Port on `127.0.0.1` of the host that the reverse proxy forwards the sync server to, e.g. `60100`                          |
| `JWT_SECRET`         | A long random secret that signs access tokens. Changing it invalidates all access tokens                                  |
| `SMTP_URL`           | e.g. `smtps://user:password@smtp.example.com`, `@` in the user escaped as `%40`. Empty to log the emails instead          |
| `MAIL_FROM`          | Sender of the emails, e.g. `Paceless <paceless@example.com>`                                                              |
| `TOTP_ISSUER`        | Name shown in authenticator apps, e.g. `Paceless`                                                                         |
| `TOTP_KEY`           | 32 random bytes in base64 that encrypt the two-factor secrets. Changing it locks out users with two-factor authentication |
| `OPENAPI`            | `false`, disables the OpenAPI document and the Swagger UI                                                                 |
| `WEB_ORIGINS`        | Origins of the web apps that may use the server, comma-separated, e.g. `https://app.example.com`                          |
| `WEB_PUBLISHED_PORT` | Port on `127.0.0.1` of the host that the reverse proxy forwards the web app to, e.g. `60101`                              |

Generate the secrets, e.g.:

```sh
openssl rand -hex 32     # POSTGRES_PASSWORD
openssl rand -hex 64     # JWT_SECRET
openssl rand -base64 32  # TOTP_KEY
```

The sync server does not start if a variable is missing or invalid.

## 3. Start

Set the images of the release in `compose.override.yaml` next to `compose.yaml`, which Docker Compose reads with it. Besides versions such as `0.17.0`, there are `latest` and `main`:

```yaml
services:
  backend:
    image: ghcr.io/konstantintutsch/paceless/backend:0.17.0
  web:
    image: ghcr.io/konstantintutsch/paceless/web:0.17.0
```

```sh
docker compose pull
docker compose up --detach
```

This starts the database, the web app and, once the database is healthy, the sync server, which applies pending migrations. The containers restart automatically, the database keeps its data in `postgres/`. The web app has no sync server set, so its users enter yours in its settings.

## 4. Reverse Proxy

Forward the domains to `API_PUBLISHED_PORT` and `WEB_PUBLISHED_PORT` on `127.0.0.1`. The proxy must set `X-Forwarded-For` to the address of the client: the sync server rate-limits requests that check credentials by it. Caddy's `reverse_proxy` does so by default.

## Admin Dashboard

At `/admin`, e.g. `https://sync.example.com/admin`, admins see the accounts with their devices, sign out devices, disable two-factor authentication, grant or take away the admin role and delete accounts. Give the role to the first admin in the database:

```sh
docker compose exec db sh -c 'psql --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" --command "UPDATE users SET admin = TRUE WHERE email = '"'"'admin@example.com'"'"'"'
```

Admins cannot take the role from themselves or delete their own account, so one admin always stays.

## Update

Read the release's section in `CHANGELOG.md` and back up the database. Then download the `compose.yaml` of the new tag as in step 1, set its version in `compose.override.yaml` and pull and start again as in step 3.

## Backup and Restore

Dump the database:

```sh
docker exec paceless-db sh -c 'pg_dump --username "$POSTGRES_USER" --format custom "$POSTGRES_DB"' > paceless-$(date +%F).dump
```

Restore a dump into the running database:

```sh
docker exec --interactive paceless-db sh -c 'pg_restore --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" --clean --if-exists' < paceless-2026-11-18.dump
```
