# calendar-rs

Cross-platform terminal calendar with month, week, and day views, local persistence, `.ics` import/export, and in-app reminders while the TUI is running.

## Requirements

- Rust 1.75+ (2021 edition)
- A terminal with ANSI colors; truecolor when `COLORTERM=truecolor` (falls back to ANSI otherwise)

## Install and run

```bash
cargo build --release
cargo run --release
```

Binary name: `calendar-rs`.

### Data location

| Platform | Path |
| --- | --- |
| macOS | `~/Library/Application Support/calendar-rs/store.json` |
| Linux | `~/.local/share/calendar-rs/store.json` |
| Windows | `%APPDATA%\calendar-rs\store.json` |

### Import / export

```bash
cargo run --release -- --import /path/to/calendar.ics
cargo run --release -- --export /path/to/calendar.ics
```

## Keyboard and mouse

| Input | Action |
| --- | --- |
| `Ctrl+Q` | Quit (saves if dirty) |
| `t` | Jump to today |
| `◀` / `▶` (header click) or arrows | Navigate dates |
| `Ctrl+←` / `Ctrl+→` | Move selected event by one day |
| `m` / `w` / `d` or header clicks | Month / week / day |
| `Ctrl+N` / `Ctrl+E` | New / edit event |
| `PgUp` / `PgDn` or `[` / `]` | Previous / next month, week, or day |
| `Shift+Backspace` | Delete selected event (asks first) |
| `Ctrl+F` | Search |
| `Ctrl+S` | Save now |
| `Ctrl+Y` | Check Google OAuth token (see providers) |
| `?` | Help overlay |
| Mouse | Every command has a toolbar button. Click a day to select it, double-click a day for its day view, click an event to select it, double-click an event to edit it. In the editor click a field to move to it |
| Scroll | Change the week (day in the day view) |

Event editor: `Tab` / `Shift+Tab` fields, `a` toggle all-day, type digits for date/times/reminder, `Enter` save, `Esc` cancel.

## Reminders (in-app)

Reminders fire **inside the terminal** while `calendar-rs` is running (no macOS Notification Center / Windows toast / Linux notify-send). A banner appears at the bottom; dismiss with `Enter`, `Esc`, or Space.

Timed events use UTC for scheduling; all-day events use a 09:00 UTC anchor minus the reminder offset.

## Calendar providers

### Google Calendar (OAuth 2.0)

1. Create OAuth credentials in [Google Cloud Console](https://console.cloud.google.com/).
2. Set:

```bash
export CALENDAR_GOOGLE_CLIENT_ID="..."
export CALENDAR_GOOGLE_CLIENT_SECRET="..."
export CALENDAR_GOOGLE_REDIRECT_URI="http://127.0.0.1:14563/callback"
```

3. Complete OAuth and store the access token in the system keychain (`calendar-rs` / `google-oauth`).
`Ctrl+Y` starts Google and/or CalDAV sync on a background thread. When it finishes, remote events are merged into the open calendar (matched by `external_id`) without replacing local-only events. The interface keeps redrawing during the request.

CalDAV uses PROPFIND (principal, calendar home, calendar list) and a `calendar-query` REPORT, then imports each `calendar-data` iCalendar payload.

Mouse capture is optional. If the terminal rejects it, the app still runs; use arrows, Page Up/Down, `[` / `]`, and the letter view keys. Header buttons and the month grid use the same rectangles that were drawn, so clicks track the current width instead of a fixed column map. Color falls back when truecolor is unavailable.

### CalDAV (Google CalDAV, iCloud, Apple, etc.)

```bash
export CALENDAR_CALDAV_URL="https://caldav.example.com/"
export CALENDAR_CALDAV_USERNAME="you@example.com"
export CALENDAR_CALDAV_PASSWORD="app-specific-password"
```

`CalDavProvider` connects with PROPFIND and imports events with REPORT. Full two-way write-back is not implemented.

macOS EventKit is not integrated; use CalDAV where available. Mouse, resize, and color were checked against crossterm’s terminal-agnostic backend (capability detection plus keyboard fallbacks). They were not executed inside every emulator.

## Platform testing

| Check | macOS (verified) | Linux / Windows |
| --- | --- | --- |
| Build, unit tests, clippy | Yes | Not run in CI here |
| TUI startup/shutdown | Manual smoke | Not verified |
| Mouse / resize | Supported via crossterm | Expected; not verified |
| OS-level notifications | Not used | Not used |

## Development

```bash
cargo fmt --check
cargo check
cargo test
cargo clippy -- -D warnings
```

## License

MIT — see [LICENSE](LICENSE).
