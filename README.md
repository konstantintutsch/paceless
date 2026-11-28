<p align="center">
  <img src="app/bundle/icon.svg" width="128" height="128" alt="">
</p>

<h1 align="center">Paceless</h1>

<p align="center">Large goals, small steps.</p>

<p align="center">
  <a href="https://paceless.one">Website</a> ·
  <a href="https://paceless.one/#download">Download</a> ·
  <a href="https://app.paceless.one">Web app</a>
</p>

Paceless is a calm productivity app for Mac, Windows, Linux and the browser. Order today's tasks from most to least important, then work on one at a time, with nothing on screen but that task and its timer.

- **One thing at a time.** Today's list, top to bottom, and a focus view with just the next task.
- **Goals, not just tasks.** Every task belongs to a goal, and the time you work is tracked per goal, with a timeline of your day and statistics.
- **Recurring tasks.** Daily, weekly, monthly or yearly, e.g. your training sessions, with variants that take turns, such as LT2 and VO2max.
- **Plan ahead.** Lay out the week, set due days, and unfinished tasks move to the top of tomorrow.
- **Keyboard first.** Everything works without a single click, and just as well with the mouse.
- **Yours.** Works fully offline and without an account. Sync between devices is optional, on sync.paceless.one or [your own server](docs/self-hosting.md).

## Development

Requires Rust and [just](https://just.systems), Docker for the sync server and the web app.

```sh
just mac            # or linux, windows: run the app on a test database
just test-backend   # run a throwaway sync server on http://localhost:60100
just check          # formatting, lints and tests
```

`AGENTS.md` describes the structure, conventions and release process. Contributions are welcome, see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

© 2026 Konstantin Tutsch. Paceless is free software under the [GNU Affero General Public License 3.0](LICENSE.txt). The fonts are under the [SIL Open Font License](app/fonts/OFL.txt).
