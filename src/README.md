---
description: Rust source code — CLI entry point, DB connection, structured output helpers
paths:
  - src/**
---

# src/

Rust source code.

## File layout

| File | Role |
|---|---|
| `main.rs` | Entry point: parse args, open the DB, dispatch to `commands::*` |
| `cli.rs` | CLI definition (clap): `Cli`, `Commands`, per-resource action enums, `needs_write` |
| `rows.rs` | DB row structs (`TrackRow`, `PlaylistRow`, …) and their `to_json()` |
| `commands/mod.rs` | Helpers shared by handlers: `db_error`, `resolve_track_summary`, `resolve_tag_name` |
| `commands/tracks/mod.rs` | `tracks list / get / search / filter`, track SQL constants |
| `commands/tracks/update.rs` | `tracks update`: `TrackFields`, artist / genre / album resolve-or-create |
| `commands/tracks/cues.rs` | `tracks cues list / add / update / delete` |
| `commands/tracks/content_cue.rs` | contentCue sync: rebuilds a track's cue JSON from djmdCue after a cue change |
| `commands/tracks/grid.rs` | `tracks grid copy`: beat grid copy between analysis files |
| `commands/tracks/mytags.rs` | `tracks mytags list / add / remove` |
| `commands/playlists.rs` | `playlists *` (incl. `masterPlaylists6.xml` sync) |
| `commands/mytags.rs` | `mytags *` (tag category / tag CRUD) |
| `commands/history.rs` | `history *` |
| `commands/backup.rs` | `backup create`: collects the files rekordbox's library backup has and writes the zip |
| `commands/query.rs` | `query` (read-only SQL allowlist, `--unsafe-write`) |
| `describe.rs` | `describe` router and shared builders (`describe_resource`, `describe_command`, `flag`, `mutation_result_schema`). Each command module has its own `describe()` with its flags and output schemas |
| `db.rs` | master.db connection. `open` auto-decrypts SQLCipher and falls back to unencrypted DB (for testing); `close` waits until the connection is closed (`main` calls it before it prints and exits) |
| `helpers.rs` | Native-format helpers: timestamps, USN allocation, numeric IDs |
| `output.rs` | Structured JSON output helpers. Envelope builders (success/error/mutation) and exit code constants |
| `playlist_xml.rs` | `masterPlaylists6.xml` node add / remove |
| `backup.rs` | Library backup helpers: `contents.xml` values (`manifest`, `directory_array`, `db_id`) and Windows path mapping under WSL (`local_path`) |
| `mpeg.rs` | mp3 frames: the position inside the file rekordbox keeps with each cue (`InMpegFrame` / `InMpegAbs`) |
| `anlz.rs` | ANLZ analysis files: read / replace the PQTZ beat grid, remove sections |

The layout follows the command tree: to change `rbx tracks cues add`, open `commands/tracks/cues.rs`. Its handler, its `describe` entry and its output schema live there together, so a new flag is added in one file.

## Conventions

- Separate DB row structs (`TrackRow`, etc.) from JSON output. Use `FromRow` for DB types, `to_json()` for output conversion (e.g. BPM /100)
- Extract SQL query strings into constants (`TRACK_QUERY_BASE`, etc.) and reuse across handlers
- All handlers return `(serde_json::Value, i32)`. `main` does the single print
- Errors go through `output::error()` for structured output. No `eprintln!` or `panic!`
