# G.R.A.P. - Goal Routine And Progress

## About
**G.R.A.P.** is an app to build habits, follow routines and reach goals. It runs in the browser and on Windows, macOS and Linux from one Rust codebase, built with [egui](https://github.com/emilk/egui).

**[Try it in your browser](https://notneedles.github.io/grap/)**, nothing to install.

Your data stays with you: there is no account and no server. Everything is kept in a SQLite database, in a file on your computer or in the browser's own storage for the page.

## Features
- Habits and routines with flexible schedules, grouped in lists
- A daily view to check off what you did today
- Goals with measurable progress
- Streaks, history and charts to see how you're doing
- Light and dark themes, and backups you can export and import

## Roadmap

### **Phase 0: New foundation**
- [x] Replace the old web stack (Axum, Askama, SurrealDB, HTMX, Tailwind) with an eframe/egui desktop app
- [x] Split into a Cargo workspace: `grap-core` (logic and storage) and `grap-app` (UI)
- [x] Continuous integration on Windows, macOS and Linux (format, lint, tests)

### **Phase 1: Core tracking**
- [x] Local SQLite storage with migrations
- [x] Habits: create, edit, archive and delete
- [x] Schedules: every day, chosen weekdays, every N days, N times a week
- [x] Today view: check off the habits due today
- [x] Goals with a target, a unit and an optional deadline

### **Phase 2: Progress**
- [x] Streaks and completion rates
- [x] History calendar
- [x] Progress charts

### **Phase 3: Quality of life**
- [x] Search habits and goals from the sidebar
- [x] Lists to group habits in the sidebar
- [x] Settings: light/dark theme, first day of the week
- [x] Backup: export and import a copy of the database

### **Phase 4: Release**
- [ ] App icon
- [x] Release builds for Windows, macOS and Linux on GitHub Releases
- [x] Browser version on GitHub Pages, with a layout for phones

### **Later**
- [ ] Optional sync between devices
- [ ] Gamification (badges, rewards, milestones)

## Download
Get the latest version for Windows, macOS (Apple silicon or Intel) or Linux from the [Releases page](https://github.com/notneedles/grap/releases/latest), unpack it and run `grap`.

The builds are not code-signed yet:
- **Windows:** SmartScreen may warn about an unknown app. Choose **More info → Run anyway**.
- **macOS:** Gatekeeper blocks apps downloaded from the internet. Right-click `grap` and choose **Open**, or run `xattr -d com.apple.quarantine grap` in the unpacked folder.
- **Linux:** you need the usual GTK, Wayland and X11 libraries, which most desktops already have.

## Building
You need a recent stable [Rust toolchain](https://rustup.rs/).

```sh
cargo run --release -p grap-app
```

On Linux, eframe needs the usual windowing and graphics libraries (for example `libxkbcommon-dev`, `libgl1-mesa-dev` and `libwayland-dev` on Debian and Ubuntu).

## Your data
In the browser, everything is kept in the page's local storage, so it stays in that browser on that device, and clearing the site's data erases it. Export a backup to keep a copy or to move your data to another device.

On the desktop, everything is kept in one SQLite file, `grap.sqlite3`, in your data folder:

| System | Folder |
|---|---|
| Windows | `%APPDATA%\grap\data` |
| macOS | `~/Library/Application Support/grap` |
| Linux | `~/.local/share/grap` |

To back it up, use **Settings → Backup → Export…**, which saves a copy of that file (settings included) that you can import later. To use another file, for example to try things out, set the `GRAP_DB` environment variable to its path.

## Contributing
Contributions are welcome! If you find a bug or have an idea, please open an issue or a pull request.
