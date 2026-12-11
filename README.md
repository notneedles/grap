# G.R.A.P. - Goal Routine And Progress

## About
**G.R.A.P.** is a desktop app to build habits, follow routines and reach goals. It runs on Windows, macOS and Linux from one Rust codebase, built with [egui](https://github.com/emilk/egui).

Your data stays on your computer: there is no account and no server. Everything is kept in a local SQLite database.

## Features
- Habits and routines with flexible schedules
- A daily view to check off what you did today
- Goals with measurable progress
- Streaks, history and charts to see how you're doing

## Roadmap

### **Phase 0: New foundation**
- [ ] Replace the old web stack (Axum, Askama, SurrealDB, HTMX, Tailwind) with an eframe/egui desktop app
- [ ] Split into a Cargo workspace: `grap-core` (logic and storage) and `grap-app` (UI)
- [ ] Continuous integration on Windows, macOS and Linux (format, lint, tests)

### **Phase 1: Core tracking**
- [ ] Local SQLite storage with migrations
- [ ] Habits: create, edit, archive and delete
- [ ] Schedules: every day, chosen weekdays, every N days, N times a week
- [ ] Today view: check off the habits due today
- [ ] Goals with a target, a unit and an optional deadline

### **Phase 2: Progress**
- [ ] Streaks and completion rates
- [ ] History calendar
- [ ] Progress charts

### **Phase 3: Quality of life**
- [ ] Reminders with desktop notifications
- [ ] Search and lists in the sidebar
- [ ] Settings: light/dark theme, first day of the week
- [ ] Backup: export and import as JSON

### **Phase 4: Release**
- [ ] App icon
- [ ] Release builds for Windows, macOS and Linux on GitHub Releases

### **Later**
- [ ] Web version (eframe + WebAssembly)
- [ ] Optional sync between devices
- [ ] Gamification (badges, rewards, milestones)

## Building
You need a recent stable [Rust toolchain](https://rustup.rs/).

```sh
cargo run --release -p grap-app
```

On Linux, eframe needs the usual windowing and graphics libraries (for example `libxkbcommon-dev`, `libgl1-mesa-dev` and `libwayland-dev` on Debian and Ubuntu).

## Contributing
Contributions are welcome! If you find a bug or have an idea, please open an issue or a pull request.
