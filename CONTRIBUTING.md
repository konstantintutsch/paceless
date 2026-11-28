# Contributing

Thanks for helping with Paceless! Found a bug or have an idea? [Open an issue](https://github.com/konstantintutsch/paceless/issues/new). For larger changes, please open one before you start on a pull request, so we can talk it through first.

## Getting Started

You need [Rust](https://rustup.rs) and [just](https://just.systems). Docker runs the sync server and the web app.

```sh
just mac            # run the app, or `just linux` / `just windows`
just test-backend   # run a sync server on http://localhost:60100
just web            # run the web app on http://localhost:8080
just check          # formatting, lints and tests
```

The app runs on a test database in `target/`, so your real data stays untouched. To sync with your local server, start the app with `PACELESS_SERVER=http://localhost:60100 just mac`. The test server has an admin account `admin@example.com` with the password `password123`, its dashboard is at http://localhost:60100/admin, and it prints its emails, such as confirmation codes, instead of sending them.

On Linux, the app also needs `libfontconfig1-dev` and `libxkbcommon-dev`, or your distribution's equivalent.

## The Code

| Directory  | What's in it                                       |
| ---------- | -------------------------------------------------- |
| `app/`     | The app for Mac, Windows, Linux and the browser    |
| `backend/` | The sync server                                    |
| `shared/`  | Types the app and the sync server share            |
| `web/`     | The container that serves the web app              |

The app and the sync server are written in Rust, the app with [Slint](https://slint.dev), the sync server with axum and PostgreSQL. Translations are in `app/lang/`.

## Pull Requests

- Run `just fmt` and make sure `just check` passes.
- Write commit messages as [Conventional Commits](https://www.conventionalcommits.org), e.g. `fix(app): keep the timer running after sleep`.
- Note changes people will notice under `## [Unreleased]` in `CHANGELOG.md`.

## License

Paceless is licensed under the [GNU AGPL 3.0](LICENSE.txt). To keep the option of offering it under other licenses as well, contributions need the [Contributor License Agreement](CLA.md). You accept it with the checkbox in your pull request and keep the copyright of your work.
