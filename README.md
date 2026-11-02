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

Binary name: `calendar`.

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
| `Shift+Backspace` | Delete selected event |
| `Ctrl+F` | Search |
| `Ctrl+S` | Save now |
| `Ctrl+Y` | Check Google OAuth token (see providers) |
| `?` | Help overlay |
| Mouse | Header toolbar; month grid day selection |
| Scroll | Change date |

Event editor: `Tab` / `Shift+Tab` fields, `a` toggle all-day, type digits for date/times/reminder, `Enter` save, `Esc` cancel.

## Reminders (in-app)

Reminders fire **inside the terminal** while `calendar` is running (no macOS Notification Center / Windows toast / Linux notify-send). A banner appears at the bottom; dismiss with `Enter`, `Esc`, or Space.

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
4. `Ctrl+Y` verifies the stored token. Full import uses `GoogleProvider` + `providers::sync::spawn_sync` (background thread; does not block the TUI loop).

Events from Google use `external_id` to avoid duplicates on re-sync.

### CalDAV (Google CalDAV, iCloud, Apple, etc.)

```bash
export CALENDAR_CALDAV_URL="https://caldav.example.com/"
export CALENDAR_CALDAV_USERNAME="you@example.com"
export CALENDAR_CALDAV_PASSWORD="app-specific-password"
```

`CalDavProvider` validates PROPFIND; full calendar-query sync is not complete in this release.

macOS EventKit is not integrated; use CalDAV where available.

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
