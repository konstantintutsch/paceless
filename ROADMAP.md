# Roadmap

## Initial Plan

Paceless is a productivity app focused on getting you to accomplish large goals with small steps.

### Idea

Paceless ...

- is the daily hub for working, tracking whats to be done. its the first app you launch in the morning
- follows the Kaizen philosophy. Focus on one small, archievable task, complete it, repeat. This avoids task paralysis.
- is also supposed to combine standard work, whether personal or professional, with endurance training. Paceless has recurring session recommendations that can be set to either have e.g. a weekly Easy Run on Tuesday, a weekly strength session afterwards, a weekly quality session on Thursday alternating between LT2 and VO2Max and a Long Run on Saturday.
    * These recommendations are supposed to only supplement any other long term training planning app. They act as a reminder of todays training and also keep track of strength sessions or alternating quality sessions that are not directly tracked in the other training app.
- tracks tasks as a daily list that is ordered by the user from top (most important) to bottom (least important)
- tasks are completed from top to bottom
- tasks are assigned a specific goal
- the time actually spent working on tasks is tracked, including from when to when (time of day) was worked on that task
- when working on a task, you only see the current elapsed working time and the task, nothing else
- when opening the app or finishing a task, you see the same screen with only the next task
- there are statistics
    * a calendar-like today timeline next to todays task list: time blocks of tasks are colored according to their assigned goal
    * main statistics page: a vertical bar chart of time spent working: by goal
- tasks not finished today are moved to the top of tomorrow
- creating tasks is fast and easy
- using paceless is intuitive in general

### Technical

There are components in this repository. The live in `<component>/`.

- `just` is used for development commands and keeping track of them
- CI and repository are hosted on a Gitea instance, CI has `ubuntu-latest` available as a container

All UI:

- clean, no clutter, not much text, focus is on one thing
- modern, sharp
- calm colors, not colorful, e.g. beige design for light mode

All code:

- less, deduplicated code is preferred: e.g. writing an if statement 1000 times on where someone is allowed to get an object is unnecessary, ...
- use code formatters
- if a dependency can do something, let the dependency do it. do not write functions yourself that were written in already added dependencies, but do not add dependencies just for the sake of not doing anything by yourself: only for complicated stuff like CRM, email, ...
- no fallbacks, if something breaks, it should so loudly and noticeably. no mock up data, nothing

These are the components:

- **backend**
    * written in Rust
    * runs in a Docker container with configuration defined in a compose file in production including database
    * always accessed via an external Caddy reverse proxy (not running in Docker)
    * is a sync server and cloud storage
        + axum as webserver
        + utoipa for documentation
        + utoipa-axum: endpoints, their path and methods only defined once via `path()`
        + with swagger ui
        + openapi and swagger are disbled in production via an environment file
        + jsonwebtoken crate for jwt access tokens
        + ua-parser crate for session device detection
        + argon2 crate for password hashes
        + totp-rs crate for totp 2fa
        + tower_governor crate for rate limiting on critical endpoints, e.g. auth with user credentials, not tokens (login, etc) ...
        + lettre crate for emails
    * keeps data in a PostgreSQL database
        + diesel.rs is used as the CRM
        + diesel_migrations crate for auto running migrations
        + IDs are UUIDs, unless every row of a table are unrestricted data, then sequential ids are allowed
    * data that is a file is stored on disk in `<data volume>/<table>/[<what is this file, e.g. profile>/]<object id>`
        + object id is the id of a row in table
        + files are always related to a row in the database
    * code structure:
        + `src/`: contains main and root modules
        + `src/<module>/<...>.rs`: if a module gets a bit longer, split it. the `src/<module>.rs` file then only contains `mod` references to other files, no logic, unless other merging logic is necessary. `src/<module>/mod.rs` files are never used
        + `endpoints` module: contains `<root path>.rs` files for every root path, for e.g. `GET /users/me` the root path is `users`. every root path has their own router, which may be split even furhter for special layers for certain endpoints. the routers are merged in the main endpoints module file.
        + `database` module: contains a `manager` module which contains `<table>.rs` files, in which the functions for database queries are writting. the manager module manages database connections. the database module contains the schema.rs file
        + `models` module: contains the data type (`struct`) for API requests and responses and database queries, split like database::manager module
        + `config` module: contains all "magic" values
        + less static configuration is done via environment variables
- **mac**
    * Mac App
    * preferably written in Rust
    * future cross-platform possible, including web and mobile
    * desktop-first, if there will be a mobile app, it will be a companion app, focus on creating a desktop app first
    * fast, native UI: no web technologies
    * UI written in Rust with Slint
        + views defined in `.slint` files, logic in Rust
        + `cupertino` style for a macOS look
        + charts and timeline drawn from plain Slint elements, no chart dependency
    * keyboard shortcuts: app should be usable without a single mouseclick
    * but mouse should not be deprioritized: using the app without special shortcuts also has to be seamless
    * cloud and sync: everything is always fully synced locally: offline use possible, no account use possible
