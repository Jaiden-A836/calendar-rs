# calendar-rs

Cross-platform terminal calendar with month, week, and day views, local persistence, and `.ics` import/export.

## Requirements

- Rust 1.75+ (2021 edition)
- A terminal that supports ANSI colors; truecolor when `COLORTERM=truecolor`

## Build and run

```bash
cargo build --release
cargo run --release
```

Binary name: `calendar`.

### Data files

Events are stored in:

- macOS: `~/Library/Application Support/calendar-rs/store.json`
- Linux: `~/.local/share/calendar-rs/store.json`
- Windows: `%APPDATA%\calendar-rs\store.json`

### Import / export

```bash
cargo run --release -- --export /path/to/calendar.ics
cargo run --release -- --import /path/to/calendar.ics
```

## Keyboard shortcuts

| Key | Action |
| --- | --- |
| `Ctrl+Q` | Quit |
| `m` / `w` / `d` | Month / week / day view |
| Arrow keys | Move selection |
| `Ctrl+N` | New event |
| `Ctrl+E` | Edit selected event |
| `Shift+Backspace` | Delete selected event |
| `Ctrl+F` | Search |
| `Ctrl+S` | Save now |
| `?` | Help overlay |
| Mouse click | Select day (month view) |
| Scroll | Change date |

## Providers

### Google Calendar (OAuth 2.0)

1. Create OAuth credentials in [Google Cloud Console](https://console.cloud.google.com/) (Desktop or Web application).
2. Set environment variables:

```bash
export CALENDAR_GOOGLE_CLIENT_ID="..."
export CALENDAR_GOOGLE_CLIENT_SECRET="..."
export CALENDAR_GOOGLE_REDIRECT_URI="http://127.0.0.1:14563/callback"
```

3. Complete the OAuth flow (authorization URL via `GoogleProvider::authorization_url()` in code) and store the access token in the system keychain (`calendar-rs` / `google-oauth`).

Sync runs on a background thread so the TUI stays responsive (`providers::sync::spawn_sync`).

### CalDAV (Google CalDAV, iCloud, others)

```bash
export CALENDAR_CALDAV_URL="https://caldav.example.com/"
export CALENDAR_CALDAV_USERNAME="you@example.com"
export CALENDAR_CALDAV_PASSWORD="app-specific-password"
```

Google CalDAV: use an [app password](https://support.google.com/accounts/answer/185833) with `CalDavProvider::google_caldav`.

macOS EventKit integration is not included in this release; use CalDAV for Apple/iCloud where supported.

## Development

```bash
cargo fmt --check
cargo check
cargo test
cargo clippy -- -D warnings
```

## License

MIT — see [LICENSE](LICENSE).
