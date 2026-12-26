# Agent instructions

- Write commit messages according to [Conventional Commits](https://www.conventionalcommits.org).
- Commits should be granular and not too large. Each commit should focus on one component, not multiple (e.g., not front- and backend).
- Record every user-facing or API change under `## [Unreleased]` in `CHANGELOG.md`, in English, grouped as Added, Changed, Fixed or Removed.
- Every release has a version `MAJOR.MINOR.PATCH` following [Semantic Versioning](https://semver.org), and the site and the sync server always share it.
  1. Rename `## [Unreleased]` in `CHANGELOG.md` to `## [MAJOR.MINOR.PATCH] - YYYY-MM-DD` and start a new empty `## [Unreleased]` above it.
  2. Commit as `docs(release): vMAJOR.MINOR.PATCH`.
  3. Create an annotated tag `vMAJOR.MINOR.PATCH` on that commit whose message starts with the version `vMAJOR.MINOR.PATCH` as its top line, followed by a blank line and the version's section from `CHANGELOG.md`, e.g. `git tag -a v1.2.3 --cleanup=whitespace -F <file with the section>`. Without `--cleanup=whitespace`, git drops the `###` headings as comments.

## Components

| Directory  | Contents                                                                             |
| ---------- | ------------------------------------------------------------------------------------ |
| `app/`     | Mac, Linux, Windows and web app, written in Rust with Slint, stores its data locally |
| `web/`     | Page and container that serve the app in the browser, built with Trunk and Caddy     |
| `backend/` | Sync server, written in Rust with axum, stores data in PostgreSQL                    |
| `shared/`  | Types shared by the apps and the sync server                                         |

The repository is hosted on GitHub at `konstantintutsch/paceless`. CI in `.github/workflows/ci.yaml` runs `just check` and `just check-web` and pushes the images of the sync server and the web app to `ghcr.io/konstantintutsch/paceless/{backend,web}`: `main` for the main branch, `latest`, `MAJOR.MINOR.PATCH` and `MAJOR.MINOR` for release tags.

## Conventions

UI:

- Clean, no clutter, little text, the focus is on one thing.
- Modern and sharp, with calm colors, not colorful, e.g. beige in light mode.
- Usable with the keyboard alone, without a single click, and just as seamless with the mouse.

Code:

- Less, deduplicated code is preferred, e.g. one check of who may get an object instead of the same `if` everywhere.
- Format with the formatters, `just fmt`.
- If a dependency can do something, let it, instead of writing it again. Don't add dependencies just to avoid writing code, only for complicated things such as an ORM or email.
- No fallbacks: if something breaks, it breaks loudly and noticeably. No mock-up data.
- `just` keeps track of the development commands, see `justfile`.

### Sync Server

- Rust with axum, documented with utoipa. utoipa-axum defines each endpoint, its path and method only once, in `#[utoipa::path]`. The OpenAPI document and the Swagger UI are disabled in production through the environment.
- Crates: jsonwebtoken for access tokens, argon2 for password hashes, totp-rs for two-factor authentication, ua-parser to name the devices of sessions, tower_governor to rate-limit requests that check credentials (not tokens), lettre for emails.
- PostgreSQL through Diesel, diesel_migrations applies pending migrations on start. IDs are UUIDs, unless every row of a table is unrestricted data, then sequential IDs are allowed.
- Data that is a file is stored on disk in `<data volume>/<table>/[<what the file is, e.g. profile>/]<row id>`, always belonging to a row.
- Runs in Docker, configured in `backend/docker-compose.yaml` with its database, always behind a Caddy reverse proxy outside of Docker.
- Code structure:
  - `src/` holds `main.rs` and the root modules. A module that grows is split into `src/<module>/<...>.rs`, and `src/<module>.rs` then only declares them, without logic unless it merges them. `mod.rs` files are never used.
  - `endpoints`: one `<root path>.rs` per root path, e.g. `users` for `GET /users/me`, each with its own router, which may be split further for special layers. `endpoints.rs` merges them.
  - `database`: `schema.rs` and the `manager` module, which manages the connections and has a `<table>.rs` with the queries of each table.
  - `models`: the structs of requests, responses and queries, split like `database::manager`.
  - `config`: all "magic" values. The few settings that change between deployments come from environment variables.

### App

- Desktop-first, native and fast, no web technologies. A mobile app would be a companion app.
- UI with Slint, views in `.slint` files under `app/ui/`, logic in Rust. The `cupertino` style gives a macOS look. Charts and the timeline are drawn from plain Slint elements, no chart dependency.
- Everything is stored locally in SQLite, so the app works offline and without an account. An account on a sync server syncs the devices.
- Synced rows merge field by field: `changed_at` has the time each field changed last, the newest change wins, and `Record::merge` in `shared/src/sync.rs` does it for the apps and the sync server. What a device changes on its own, e.g. in `today::prepare`, is saved as `Change::Automatic`, so it never wins over a change of the user. Fields without a time are unknown to the sender and keep their stored value. A new synced field goes into `record!`, and the app's migration that adds its column deletes the preference `cursor`, so devices pull the values they missed.
- The sync server is the one chosen in the settings while signed out, or else `PACELESS_SERVER` at build time, none by default, e.g. `PACELESS_SERVER=http://localhost:60100 just mac`. The apps update from the website in `PACELESS_WEBSITE` at build time, `https://paceless.one` by default.
- Texts are translated with `@tr` in `app/lang/<language>/LC_MESSAGES/paceless.po`.
- The web app keeps its data in the browser's IndexedDB, per origin, so `http://localhost:8080` and `http://127.0.0.1:8080` have their own. It loads the database into memory and writes changes back, so only one tab at a time can open it; a second tab shows an alert instead. Browsers allow this lock only over HTTPS or on `localhost`, so over plain HTTP, e.g. from another device in the network, every tab opens the database.

## Development

Requirements: Rust, [just](https://just.systems), Docker for the sync server and the web app, `rsvg-convert` (librsvg) for the disk image and [minisign](https://jedisct1.github.io/minisign/) to sign releases. Checking the web app's lints also needs the target `wasm32-unknown-unknown` and clang, which builds SQLite for it. On Linux, building the app needs the development files of fontconfig and xkbcommon, e.g. `libfontconfig1-dev` and `libxkbcommon-dev`.

```sh
just mac | linux | windows  # run the app on a test database in target
just web            # build the web app's image and serve it on http://localhost:8080
just test-backend   # sync server on http://localhost:60100 with a throwaway database and the admin admin@example.com (password123), logging emails
just backend        # start the sync server and its database, configured in backend/.env
just down           # stop them
just fmt            # format the code
just check          # check formatting, lints and tests
just check-web      # check the lints of the web app
just dmg            # build and sign Paceless.app, Paceless-<version>.dmg and the update archive Paceless-<version>.zip in target/release
just cross          # build and sign the Linux (linux/amd64 or the given platform) and Windows (x86_64) archives in Docker
just linux-release | windows-release  # build the archive natively, on Linux or Windows
```

For a local sync server, copy `backend/.env.example` to `backend/.env`. With `OPENAPI=true`, the OpenAPI document is at `/openapi.json` and the Swagger UI at `/swaggerui`.

## Releases and Updates

- Releases are built with `just dmg` and `just cross` and published in the website's releases directory, which it serves at `/releases/` and `/download/<system>`.
- The apps check `<website>/releases/release.json` at launch and every hour. When it is newer, they download `/releases/<archive>.minisig` and `/releases/<archive>`, replace their `Paceless.app` or executable and open again. Only release builds update; on Linux and Windows only those for x86_64, which need write access to the directory of their executable. The Linux and Windows apps unpack with `tar`, on Windows the one of the system.
- The apps only install an archive signed with the key of `app/bundle/minisign.pub`, built into them, whose trusted comment is `Paceless <version>` of the announced version, so neither a forged archive nor an older signed one replaces the app.
- Releases are signed with the secret key in `~/.minisign/paceless.key`, or the file in `PACELESS_SIGNING_KEY`. `just dmg` fails if it does not match `app/bundle/minisign.pub`. Without the key, the apps cannot update anymore and need a new installation; a new key pair takes effect for apps of the release that contains its public key. Create it once with `minisign -G -s ~/.minisign/paceless.key -p app/bundle/minisign.pub`.
- The Mac app is signed ad hoc, without a Developer ID. On the first launch, right-click it and choose Open.
