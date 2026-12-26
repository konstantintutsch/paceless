# Changelog

## [Unreleased]

## [0.19.0] - 2026-12-26

### Added

- Synced rows have the time each of their fields changed last, synced as `changed_at`. Rows without it, from older devices, changed all the fields they have at `updated_at`

### Changed

- Changes of the same task, goal, recurring task or time entry on several devices are merged field by field instead of keeping only the newest row, e.g. moving a task on one device no longer undoes completing it on another
- The apps pull everything from the sync server once after the update, to get the values that older versions left out
- `POST /sync` takes up to 64 MB and the Mac, Linux and Windows apps read answers up to 64 MB, instead of 2 MB and 10 MB

### Fixed

- The apps give up on a request to the sync server after 60 seconds, instead of no longer syncing until they are opened again when the server stops answering
- A device stays signed in when it does not get the answer to `POST /auth/refresh`: the replaced refresh token works until the new one is used
- Devices with an older version no longer erase fields they do not know, e.g. descriptions and due days, when they change a task, goal or recurring task
- Tasks completed on another device are no longer open again after signing in on a device that prepared its day while signed out. What a device does on its own, moving unfinished and due tasks to today and adding recurring tasks, no longer wins over changes of the user
- Only the time entry started last keeps running when devices started one without knowing of each other's, the ones before it end when the next one started

## [0.18.1] - 2026-12-04

### Fixed

- Check boxes of descriptions in the list of tasks line up with their items instead of drifting further down with every item

## [0.18.0] - 2026-12-04

### Added

- Descriptions of tasks are Markdown: headings, bold, italic, strikethrough, code, links to the web and to email, lists, quotes, tables and rules. Check boxes like `- [ ] step` tick with a click in the list of tasks and in the open description of the focus task, where 1 to 9 tick them with the keyboard

## [0.17.1] - 2026-11-28

### Fixed

- A day in the plan grows with its recurring tasks when they wrap onto several lines, instead of overlapping the next day

## [0.17.0] - 2026-11-28

### Added

- The sync server is chosen in the account settings while signed out, e.g. `sync.example.com` for a self-hosted one, `https://` if no scheme is given. There is no public sync server anymore: without one chosen, the apps use `PACELESS_SERVER` of the build, none by default, and ask for a server before signing in

### Changed

- The Mac, Linux and Windows apps update to the newest version on the website instead of the version of their sync server, so a self-hosted sync server no longer serves releases. They read the version from `https://paceless.one/releases/release.json`, or the website in `PACELESS_WEBSITE` at build time, and download the archive and its signature from `/releases/` next to it
- Feedback in the About tab of the settings opens a new issue on GitHub instead of a form that sends it to the sync server
- The About tab of the settings links the source code on GitHub
- CI runs on GitHub Actions and pushes the images of the sync server and the web app to `ghcr.io/konstantintutsch/paceless/backend` and `ghcr.io/konstantintutsch/paceless/web` instead of the Gitea container registry
- `backend/compose.yaml` is renamed to `backend/docker-compose.yaml` and runs the images `ghcr.io/konstantintutsch/paceless/backend:latest` and `ghcr.io/konstantintutsch/paceless/web:latest`, so a self-hosted sync server needs only it and its `.env`
- Paceless is open source under the GNU Affero General Public License 3.0, at https://github.com/konstantintutsch/paceless

### Fixed

- `just cross` cross-compiles the Linux app for the target platform instead of building it under emulation, which took over an hour on a Mac with Apple silicon

### Removed

- `just deploy` is gone: `just dmg` and `just cross` still build the apps, and CI pushes the images of the sync server and the web app
- The sync server no longer serves the apps: `GET /release`, `GET /release/{system}`, `GET /release/{system}/signature` and `GET /download/{system}` are gone, as are `RELEASE_DIRECTORY` and the mount of `backend/releases`. The website serves the releases instead
- The sync server no longer takes feedback: `POST /feedback`, `GET /admin/feedback`, `PUT /admin/feedback/{id}/done` and the feedback page of the admin dashboard are gone, and a migration drops the table `feedback` with the feedback received so far

## [0.16.0] - 2026-11-27

### Added

- Paceless runs on Linux and Windows. The window draws its own title bar with the tabs, the window buttons in the style of the system and, where the Mac has its traffic lights, the state of the sync, a menu button and the button for a new task. Instead of a menu bar, the button or F10 opens a menu with every action and its shortcut, whose entries are chosen with the arrow keys and Return. The data lives in `%APPDATA%\Paceless` on Windows and in `$XDG_DATA_HOME/paceless`, by default `~/.local/share/paceless`, on Linux
- `GET /download/linux` and `GET /download/windows` answer the archive of the Linux and the Windows app for x86_64 of the newest version in `RELEASE_DIRECTORY`, `Paceless-<version>-linux-x86_64.tar.gz` and `Paceless-<version>-windows-x86_64.zip`, an older one while the server's version is missing. The server removes outdated ones and their signatures like those of the Mac app
- Release builds of the Linux and Windows apps for x86_64 update themselves to the version of the sync server like the Mac app, replacing their executable, from `GET /release/linux` and `GET /release/windows` and their signatures at `GET /release/linux/signature` and `GET /release/windows/signature`
- `just deploy` also builds the Linux and Windows apps in Docker, signs their archives with minisign and copies them with their signatures to the server

### Changed

- The shortcut hints name the keys of the system, e.g. Ctrl+ and Alt+ instead of ⌘ and ⌥ outside of Apple devices, also in the browser. Outside of Apple devices, the Delete key removes the selection instead of Ctrl+Backspace

## [0.15.0] - 2026-11-24

### Added

- An open task of today can be completed with Done or D in today's list, which opens a dialog to enter from when to when it was worked on today, e.g. 9:00 to 10:30, at the latest until now. The time counts like time tracked with the timer and the task is done at its end

## [0.14.0] - 2026-11-23

### Added

- Tasks can have a due day, set in the task editor next to their day and shown next to their title. From that day, or optionally from the day before, an open task moves once to today, right below the recurring tasks on top and the tasks due before it, the most overdue first and those due on the same day in their order. Afterwards it stays where it is moved, until its due day changes
- Tasks have a due day, synced as `due` of a task, and whether they move up a day before it, synced as `due_early`, and whether they have moved up as due, synced as `due_moved`; tasks from devices without them have no due day and have not moved up
- Recurring tasks repeat daily, weekly, every two weeks, monthly or yearly, chosen in the editor. Weekly ones and those every two weeks repeat on one or several weekdays, those every two weeks starting this or next week, monthly ones on a day of the month, or the last day of shorter months, and yearly ones on a date. The plan lists daily ones on every weekday and the monthly and yearly ones in rows of their own below the week, set apart under a line and a heading, and recurring tasks show how often they repeat
- Recurring tasks have how often they repeat, synced as `repeat` of a routine, the weekdays they repeat on, synced as `weekdays`, and the day they repeat from, synced as `day`; recurring tasks from devices without them repeat weekly on their `weekday`
- Admins can mark feedback as done in the admin dashboard, which moves it from the new feedback to a separate list of done feedback, and mark it as new again, at `PUT /admin/feedback/{id}/done`
- On the Mac, a running timer shows in the menu bar with the time worked on its task and the task's title as tooltip. It is only there while a timer runs, and its menu pauses the timer, completes the task or brings Paceless to the front
- On macOS 14 and newer, a widget for the desktop and Notification Center lists the tasks left for today, the next one first with the color of its goal, and how many of today's tasks are done. The app updates it whenever the tasks change

### Changed

- Moving a recurring task to another weekday in the plan replaces only the weekday it is moved from; daily, monthly and yearly ones stay in their row
- The admin dashboard shows the feedback on its own page, next to the users, with the number of new feedback in its tab

## [0.13.0] - 2026-11-22

### Added

- The sync server serves an admin dashboard at `/admin` in the style of the apps. Only users with the admin role, set in the database, can sign in. It lists all accounts with their devices and last activity, and signs out their devices, disables their two-factor authentication, grants or takes away the admin role and deletes accounts
- The apps say so when the server refuses a request because of too many attempts
- Without `SMTP_URL`, the sync server logs emails, including their codes, instead of sending them
- Anyone can give feedback with a title and a message in the About tab of the settings, with their email address when signed out. Feedback sent while signed in belongs to the account. The admin dashboard shows it with the sender's email address, newest first, and the sync server accepts at most 3 at once and then 1 every 10 minutes per IP address at `POST /feedback`
- The About tab of the settings links to paceless.one and its privacy policy

## [0.12.2] - 2026-11-22

### Fixed

- The installed web app on iOS leaves only half as much space below the navigation bar for the home indicator, in the navigation bar's color
- The installed web app on iOS no longer blurs the top edge of the screen below the status bar

## [0.12.1] - 2026-11-22

### Fixed

- Holding a text field in the web app on iOS opens the menu with Paste
- The installed web app on iOS keeps clear of the status bar and the home indicator

## [0.12.0] - 2026-11-22

### Added

- The web app can be installed as an app, e.g. with "Add to Home Screen" on iOS or "Install" in Chrome, with the Paceless icon, and once opened it also starts without a connection

### Fixed

- The Mac app's menu bar shows its menus again instead of being empty

## [0.11.0] - 2026-11-22

### Added

- Option + Return in the bar for a new task goes to a line below the title for its description, where Option + Return starts a new line and Return adds the task. The bar grows with the description, which shows "Description" until something is entered. Backspace in an empty description goes back to the title

### Changed

- Task descriptions span several lines: Return starts a new line in the editor's description, which grows with its text
- Tasks with a description have a bit more space below it in the list
- In the task list, the number, the goal color and the labels Weekly and Next stay in line with the title

### Fixed

- Tasks with a description grow with it in the list instead of overflowing onto the next tasks
- The web app no longer stays in the mobile layout in a wide window: the narrower maximum width of the mobile layout no longer keeps the page narrow

## [0.10.0] - 2026-11-22

### Added

- The statistics of a year show a heatmap above the bars with a square for every day, in columns of weeks and darker for more time worked. Hovering a square shows its date and time worked
- Goals at the top of the statistics filter what they count: a click leaves a goal out of the heatmap, the bars, the total and the legend or brings it back. Every goal is shown at first, and the filter lasts until the app closes
- The today view shows other days: ‹ and › or ← and → go a day back or ahead, T goes back to today, and a click on the date with its calendar icon or C opens a calendar navigator to choose any day of any month, with dots on days that have tasks. Past days show their tasks and time worked and can't be changed; coming days can be reordered, edited and emptied like today
- The Mac app shows every shortcut in its menu bar: File with New Task N, New Goal ⇧N and Settings… ,; View with the tabs 1 to 5; Go with the arrows of the list shown, Today T and Calendar… C; Timer with Start, Pause or Resume Space and Done ⌘↩; Selection with Edit ↩, Move ⌥↑↓←→ and Delete, Archive or Restore ⌘⌫. They only apply while no field or popup is open
- Below today's tasks, the tasks of all coming days are listed greyed out by day, with the recurring tasks of the week ahead
- A double click on a task opens the editor, also on a greyed out task of a coming day
- New tasks get a day: the quick add bar shows it next to the goal, ↑ and ↓ change it, and a click on it opens the calendar navigator. It starts on the day shown, today for a past one
- The task editor sets the day of an open task in a calendar next to its fields, moving it to the end of that day's list
- The web app has a mobile layout on screens narrower than 640 px: the tabs are icons at the bottom edge, the today view shows only the tasks without the timeline, and the actions are buttons with their names instead of keyboard shortcuts, centered below the list, with the button for a new task next to the actions of today's list. Every view fits the width of a phone: the plan lists the recurring tasks of a day below each other, the statistics show the periods below the total, the settings fill the screen above the tabs, which close them, with wide controls below their labels, and the task editor scrolls with the calendar below its fields
- Tasks have a description, set in the task editor and shown in full below their title in the lists. In the focus view, a task with a description shows an info icon next to its title, and a click on either opens the description
- Tasks have a description, synced as `description` of a task; tasks from devices without it keep an empty one

### Changed

- The sync server encrypts the TOTP secrets in the database with AES-256-GCM and the key in `TOTP_KEY`, 32 random bytes in base64, e.g. from `openssl rand -base64 32`. The sync server does not start without it and encrypts secrets stored before at its start
- Tasks are edited in the same editor as recurring tasks instead of the quick add bar, which only adds tasks now. A preview of a recurring task opens its recurring task
- The tabs are Today, Focus, Statistics, Plan and Goals, switched with 1 to 5
- New goals are created in the goal editor with their name, description and color instead of a field below the list. A new goal starts with the next color of the palette and is selected once saved
- Shortcuts leave ⌘ to the browser: N adds a task instead of ⌘N, ⇧N a goal instead of ⇧⌘N and , opens the settings instead of ⌘,
- The shortcuts below today's list leave out selecting, which the Go menu shows, and show T to go back to today on other days

### Fixed

- Shortcuts like Space and ⌘↩ no longer stop responding after the app has been in the background
- The calendar in the task editor has rounded bottom corners instead of a dark band below it
- A device signed in to an account moves unfinished tasks of earlier days to today only after it has synced on that day, so tasks completed on another device since its last sync are no longer opened again and added to today

### Removed

- The calendar view, replaced by the days of the today view

## [0.9.0] - 2026-11-21

### Added

- Paceless runs in the browser, built from `web/` and served by its own container with Caddy. It keeps its data in the browser's IndexedDB, works offline and syncs like the Mac app; it can only be open in one tab at a time, except over plain HTTP on another host than `localhost`, where browsers have no locks
- `just web` builds the image of the web app and serves it on port 8080, e.g. `http://localhost:8080`, also to other devices on the network
- Docker Compose runs the web app as the service `web` on `127.0.0.1:WEB_PUBLISHED_PORT`, built for the sync server in `PACELESS_SERVER`
- `just deploy` also builds the image `paceless/web:latest` and loads it into Docker on the host
- CI checks the lints of the web app with `just check-web` and pushes the image `web` like the one of the sync server
- `WEB_ORIGINS` sets the origins of web apps, comma-separated, that the sync server answers with CORS headers, e.g. `https://app.paceless.one`. The sync server does not start without it, an empty value allows none
- The app brings its own fonts, Paceless Sans and Paceless Serif, built from Instrument Sans and Instrument Serif with digits of equal width by `app/fonts/build.py`, so it looks the same on the Mac and in every browser

### Changed

- The source of the Mac app moved from `mac/` to `app/`, which will also build the web app
- The focus clock uses Paceless Serif instead of Bodoni 72, which only exists on the Mac, and grows from 176 to 240 px, with less space to the task above and the actions below it
- Text in the app follows one type scale and most of it is smaller: task titles in lists and goal names shrink from 17 to 16 px; the tabs, the shortcuts, the numbers and durations of tasks, recurring tasks in the plan, the hours of goals and the fields, buttons and rows of the settings and dialogs from 16 to 15 px; tasks in the calendar and the keys of shortcuts from 15 to 14 px; the titles of the views and the numbers of the statistics from 28 to 26 px and the titles of the settings from 20 to 18 px. The titles of the focus view grow from 24 to 26 px
- The shortcuts below today's list wrap onto a second line in narrow windows instead of overlapping

### Fixed

- The focus clock moves on every second on the spot instead of sometimes skipping one or showing it late

## [0.8.0] - 2026-11-20

### Added

- `GET /download/mac` answers the Mac app's disk image of the newest version in `RELEASE_DIRECTORY`, an older one while the server's version is missing, so the website's download works during a release
- Goals have a description, synced as `description` of a goal; goals from devices without it keep an empty one
- The Mac app orders goals by dragging them or with ⌥↑ and ⌥↓, active and archived goals each among themselves
- The sync server removes the release files of versions older than its own from `RELEASE_DIRECTORY` at the start and every hour, keeping those of the newest version, so at least one release stays

### Changed

- Clicking a goal in the Mac app opens a dialog to edit its name, description and color or to archive it, instead of a page with its week; ⌘⌫ in the goals list archives or restores the selected goal
- Archiving or restoring a goal puts it at the end of its new list
- The Mac app's timeline shows 5:00 to 21:00 by default, instead of 7:00 to 20:00
- Docker Compose mounts `backend/releases` writable, so the sync server can remove old releases

### Removed

- The goal page of the Mac app with the goal's hours per day of the week and today's tasks

### Fixed

- The Mac app opens the focus view when it starts while a task's timer is running, instead of a view without the tabs and toolbar

## [0.7.4] - 2026-11-20

### Fixed

- The Mac app sends the password typed when signing in, creating an account, resetting the password or deleting the account, instead of an empty one that the sync server rejects

## [0.7.3] - 2026-11-20

### Fixed

- The Mac app gives up on an unreachable address of the sync server after 10 seconds and tries the next one, instead of showing "Connecting…" for over a minute when, e.g., its IPv6 address cannot be reached

## [0.7.2] - 2026-11-20

### Fixed

- The sync server accepts pasted email addresses with whitespace or invisible characters, e.g. zero-width spaces, instead of answering 400

## [0.7.1] - 2026-11-20

### Changed

- `GET /release` answers with `Access-Control-Allow-Origin: *`, so websites, e.g. paceless.one, can show the version from visitors' browsers

## [0.7.0] - 2026-11-20

### Added

- `POST /auth/register/confirm` creates the account with the code sent by `POST /auth/register` and signs it in
- The Mac app asks for the code sent by email before it creates an account
- `just deploy <host:directory> [platform]` also builds the image `paceless/backend:latest` of the sync server for `platform`, `linux/amd64` by default, and loads it into Docker on that host via `ssh` without starting it

### Changed

- `POST /auth/register` no longer creates the account, it emails a code valid for 15 minutes to confirm the email address and answers `204 No Content`, so Mac apps before this version can no longer create accounts
- The Mac app syncs with the server set by `PACELESS_SERVER` when it is built, `sync.paceless.one` by default, instead of asking for one when signing in
- The Mac app checks for updates without ever having signed in

## [0.6.0] - 2026-11-20

### Added

- `GET /release/mac/signature` answers the minisign signature of the Mac app's update archive, read from `Paceless-<version>.zip.minisig` in `RELEASE_DIRECTORY`
- `just dmg` signs the disk image and the update archive with minisign, `just deploy` also copies their signatures `Paceless-<version>.dmg.minisig` and `Paceless-<version>.zip.minisig`

### Changed

- The Mac app asks before installing an update and shows how far its download and install are, an update put off with Later is offered again at the next launch
- The Mac app only installs an update whose archive is signed with the release key and names the version it updates to, so the sync server needs `Paceless-<version>.zip.minisig` next to the archive

## [0.5.2] - 2026-11-19

### Fixed

- Long task lists scroll in today's list, the calendar and the plan instead of stretching the window past the bottom of the screen
- Dragging a task or recurring task to the top or bottom edge of a list scrolls it along
- Tasks in the calendar always fit their day's column, long titles break instead of making the column scroll sideways
- Unfinished tasks of earlier days move below the day's recurring tasks instead of above them, still above the other planned tasks

## [0.5.1] - 2026-11-18

### Fixed

- The Docker image of the sync server builds and is published again, its registry cache reference was not lowercase

## [0.5.0] - 2026-11-18

### Added

- A day of the calendar opens on its own with its tasks and timeline, like today's list, by clicking its name or with Space
- Statistics go back to earlier weeks, months or years with ‹ › or the arrow keys, and Tab switches the period

### Changed

- The calendar starts with today instead of tomorrow
- The calendar turns a day at a time instead of a week
- Past days of the calendar show a timeline of when was worked instead of the tasks done

### Fixed

- Tabs and buttons no longer flash dark before showing their hover background
- Recurring tasks of a day with many of them continue on a new line in the plan instead of overflowing to the right

## [0.4.0] - 2026-11-18

### Added

- The Mac app updates itself to the version of its sync server once the server is newer, checked at launch, after signing in and every hour, and opens again with the new version
- `just deploy <destination>` builds the Mac app and copies its update archive and disk image to a directory on a server via `scp`
- `GET /release` answers the version of the sync server and `GET /release/mac` the Mac app of that version, read from `RELEASE_DIRECTORY`

### Changed

- The sync server needs `RELEASE_DIRECTORY`, Docker Compose mounts `backend/releases` there
- `just dmg` also builds `Paceless-<version>.zip`, the archive the sync server hands out as the update

## [0.3.0] - 2026-11-18

### Added

- Recurring tasks are added and edited in a form with their title, day, goal and variants, instead of typed as `Title: Variant / Variant`
- Tasks of the calendar are added and edited in the same form, where a switch makes them recurring
- Recurring tasks can be reordered and moved to another day by dragging them or with ⌥ and the arrow keys

### Changed

- The app opens with today's list instead of the focus screen
- Completing a task goes back to today's list
- Fields for new tasks show the name of the chosen goal, not only its color
- Hovering, selecting and focusing fade instead of switching at once
- Tabs fade in, and popups fade and slide in when they open
- The timer of the focus screen is larger and set in the serif Bodoni 72
- The plan is now the calendar, which also goes back to past weeks with the tasks done and the time worked on them, and on to later weeks
- Weekly training sessions are now recurring tasks of any goal, planned on their own plan page instead of next to the goals

### Fixed

- Logo centered on the about tab of the settings
- Axis of the statistics at the bottom of the chart while there are no goals

## [0.2.0] - 2026-11-18

### Added

- About tab in the settings with the logo, version and copyright

## [0.1.0] - 2026-11-18

### Added

- Mac app built from the mock-up: today's ordered task list next to a timeline of the time worked, a plan of the coming week, a focus screen with only the next task and its timer, statistics of the time worked per goal and goals with their weekly training sessions
- App icon and a disk image of the Mac app, built with `just dmg`
- Local storage, Paceless works fully without an account
- Unfinished tasks move to the top of the next day
- Weekly training sessions become a task on top of their day, with variants used in turn, e.g. `Quality: LT2 / VO2max`
- Optional account on a sync server with sync between devices, two-factor authentication, password reset by email, signed-in devices and account deletion
- Sync server with an OpenAPI document and Swagger UI, both disabled with `OPENAPI=false`
