---
description: Project overview — what rbx is, how to build and use it
paths:
  - "**"
---

# rbx

A CLI tool for querying and manipulating rekordbox's master.db.
Designed primarily for coding agents (Claude Code, etc.) — agent-first, not human-first.

[日本語版は README.ja.md](README.ja.md)

## ⚠️ Back up your library first

rbx writes directly to your rekordbox master.db.
Before you run any `--execute` command, **make a backup of your rekordbox library**.
rekordbox can do this from Preferences → Advanced → Database → Library backup,
and `rbx backup create` (see [backup](#backup)) writes the same backup without opening rekordbox.

This software comes with **no warranty of any kind** (see [License](#license)).
If you run it without a backup and your library breaks, that is on you.

## Install

Download a build for your platform from the [Releases page](../../releases):

| Platform | Asset |
|---|---|
| Linux / WSL (x86-64) | `rbx-<version>-x86_64-unknown-linux-gnu.tar.gz` |
| macOS (Intel) | `rbx-<version>-x86_64-apple-darwin.tar.gz` |
| macOS (Apple Silicon) | `rbx-<version>-aarch64-apple-darwin.tar.gz` |

```sh
tar xzf rbx-<version>-<target>.tar.gz
# the binary is inside; move it onto your PATH
```

Verify the download against `SHA256SUMS.txt` on the same release.
There is no Windows-native build: run it under WSL.

Or build it yourself (see [Building](#building)).

## Design principles

- **Noun-Verb subcommand grammar**: `rbx tracks list`, `rbx tracks mytags add`, etc.
- **Structured JSON output**: every response wrapped in a `schema_version` / `kind` / `items|item|error` envelope
- **Self-describing via `describe`**: drill down from resources → actions → flags and output schemas
- **Semantic exit codes**: 0=success, 1=general error, 2=usage error, 3=not found, 4=config error, 5=conflict
- **Actionable errors**: `category` + `message` + `next_step` guide recovery
- **Mutations default to dry-run**: pass `--execute` to apply; dry-run output includes the `next_step` hint

Reference: [AI エージェントに自作CLIを効果的に使わせるための8原則](https://zenn.dev/assign/articles/b3d1d07d385b87)

## Building

```sh
cargo build --release
```

The first build takes a while because SQLCipher is statically linked.

## Command reference

```sh
# Set DB path via --db or environment variable
export RBX_DB_PATH=/path/to/master.db
```

### Schema discovery (no DB needed)

```sh
rbx describe                           # list resources
rbx describe tracks                    # list actions on tracks
rbx describe tracks filter             # flags, output schema, examples
```

### tracks

```sh
rbx tracks list                        # all tracks (excludes streaming-only)
rbx tracks get <id>                    # single track by ID
rbx tracks search 'query'             # search by title or artist
rbx tracks filter --bpm-min 125 --bpm-max 135 --key 8A --tag TAG_ID
                                       # filter by BPM range, key, and/or tag
rbx tracks update <id> --title '...' --artist '...' --bpm 128.0 \
    --key 8A --rating 4 --comment '...'
                                       # update track fields (dry-run)
rbx tracks update <id> --genre '...' --album '...' \
    --track-no 3 --disc-no 1 --year 2018
                                       # artist / genre / album are resolved by name
                                       # (rows created when missing; "" clears the column)
rbx tracks update <id> --path 'F:/Music/new name.m4a'
                                       # file moved on disk: rewrite FolderPath (FileNameL follows)
rbx tracks update <id> --bpm 130.0 --execute
                                       # update track fields (apply)
```

### tracks bulk-update

Update many tracks from one JSON plan. The whole plan is validated first,
then written in a single transaction (all rows or none).
Much faster than calling `tracks update` once per track: one process, one
SQLCipher key derivation, one commit (5,151 rows: about 4 s instead of 10 min).

```sh
rbx tracks bulk-update updates.json    # validate every row and show the plan (dry-run)
rbx tracks bulk-update updates.json --execute
                                       # apply all rows in one transaction
rbx tracks bulk-update - < updates.json
                                       # read the plan from stdin
```

The plan is an array of `{"id", "fields"}`. Field names are the `tracks update`
flags in snake_case:

```json
[
  { "id": "123", "fields": { "title": "New Title", "artist": "Artist", "track_no": 1 } },
  { "id": "456", "fields": { "path": "F:/Music/new name.m4a", "year": 2018 } }
]
```

- The dry-run plan lists the artist / genre / album names that would be
  created under `plan.creates`, so a typo shows up before anything is written.
- A bad row (unknown track, unknown key, unknown field name, duplicate ID)
  rejects the whole plan. Every bad row is listed under `error.errors`
  with its index in the plan.

### tracks cues

```sh
rbx tracks cues list <track_id>        # list MEMORY/HOT cues on a track
rbx tracks cues add <track_id> 12345   # add MEMORY cue at 12345ms (dry-run)
rbx tracks cues add <track_id> 12345 --color green
                                       # add a green MEMORY cue (dry-run)
rbx tracks cues add <track_id> 92000 --kind hot --slot 1 --color red --comment 'Drop'
                                       # add a red HOT cue in slot 1 = A (slots 1-8 are A-H) (dry-run)
rbx tracks cues update <cue_id> --msec 15000 --comment 'Verse'
                                       # update cue position/comment (dry-run)
rbx tracks cues update <cue_id> --color none
                                       # clear a MEMORY cue's color (dry-run)
rbx tracks cues add <track_id> 104987 --out-msec 109160 --beats 8 --active
                                       # add an active 8-beat MEMORY loop (dry-run)
rbx tracks cues add <track_id> 92000 --kind hot --slot 2 --out-msec 97750 --beats 16
                                       # add a 16-beat HOT cue loop in slot 2 = B (dry-run)
rbx tracks cues update <cue_id> --out-msec 100000
                                       # move the end of a loop (dry-run)
rbx tracks cues delete <cue_id>        # delete a cue (dry-run)
```

Loops: `--beats` is the loop length in beats (`8`, `1/2`); leave it out for a loop that is not on beats.
A track can have one active memory loop and one active hot cue loop.
Active hot cue loops do not work on CDJs after export; use an active memory loop for that.


Hot cue colors are the 16 colors of rekordbox's hot cue color menu (left to right, top to bottom).
Pass a name or the position:

| # | Name | Seen in the menu | ColorTableIndex |
|---|---|---|---|
| 1 | violet | #DE44CF | 49 |
| 2 | purple | #B432FF | 56 |
| 3 | lavender | #AA72FF | 60 |
| 4 | slateblue | #6473FF | 62 |
| 5 | blue | #305AFF | 1 |
| 6 | sky | #50B4FF | 5 |
| 7 | aqua | #00E0FF | 9 |
| 8 | teal | #1FA392 | 14 |
| 9 | emerald | #10B176 | 18 |
| 10 | green | #28E214 | 22 |
| 11 | lime | #A5E116 | 26 |
| 12 | olive | #B4BE04 | 30 |
| 13 | yellow | #C3AF04 | 32 |
| 14 | orange | #E0641B | 38 |
| 15 | red | #E62828 | 42 |
| 16 | deeppink | #FF127B | 45 |

Memory cue colors are pink, red, orange, yellow, green, aqua, blue and purple (Color 0-7),
the names in rekordbox's English menu.
Hot cue colors close to a memory cue color share its name.
The memory cue pink is a light magenta (closer to hot cue violet), so hot cue 16 is deeppink.

Cues are written the way rekordbox writes them:
the djmdCue row, the track's `contentCue` row (all its cues as JSON), and `djmdContent.CueUpdated`.
On an mp3 track, rekordbox also keeps a position inside the file with each cue
(`InMpegFrame` / `InMpegAbs`: the frame it starts decoding from, 8 frames before the cue).
rbx reads the file (`FolderPath`, found through the drive mounts as `backup create` does) to compute it.
CBR files get 0 there, as rekordbox writes.
The rules were found by matching all 136 positions rekordbox wrote in one library (VBR, 44.1 kHz).
VBR files at other sample rates are refused, because there was nothing to check them against.
Not supported yet:
placing cues on FLAC files (rekordbox also stores seek info for those).

### tracks grid

```sh
rbx tracks grid copy <from_id> <to_id> # copy a beat grid (with BPM changes) to a track with the same audio (dry-run)
rbx tracks grid copy <from_id> <to_id> --offset-ms 7 --execute
                                       # shift by 7 ms (from minus to) instead of measuring it
```

Beat grids are not in master.db.
They are in the track's analysis files (`<master.db dir>/share` + `djmdContent.AnalysisDataPath`).
`grid copy` writes the grid to the target's PQTZ (`ANLZ0000.DAT`)
and removes the target's PQT2 (`ANLZ0000.EXT`), a second form of the grid that is not decoded yet.
Without PQT2, rekordbox shows the PQTZ grid (checked in rekordbox 7).
The list BPM (`djmdContent.BPM`) is copied too, because rekordbox does not update it from the grid.
The offset is the median distance between beats where both grids share a tempo.
Beats that the offset moves before the start of the target are left out.
The target's original files are kept next to them as `*.rbx-backup` (the first backup is never replaced).
Close rekordbox before running it.

### tracks mytags

```sh
rbx tracks mytags list <track_id>      # list tags assigned to a track
rbx tracks mytags add <track_id> <tag_id>
                                       # tag a track (dry-run)
rbx tracks mytags remove <track_id> <tag_id>
                                       # untag a track (dry-run)
```

rekordbox sometimes writes the same tag on the same track more than once.
`list` and `add` show how many rows a tag has (`rows`) and point to `mytags dedupe` when there is more than one.
`remove` removes every row of the tag.

### playlists

```sh
rbx playlists list                     # all playlists and folders
rbx playlists tracks list <playlist_id>
                                       # tracks in a playlist
rbx playlists tracks add <playlist_id> <track_id>
                                       # add track to the end of the playlist (dry-run)
rbx playlists tracks add <playlist_id> <track_id> --position 3
                                       # insert as the 3rd track; later tracks move down (dry-run)
rbx playlists tracks remove <playlist_id> <track_id>
                                       # remove track from playlist (dry-run)
rbx playlists tracks remove <playlist_id> --position 3
                                       # remove only the 3rd track (dry-run)
                                       # use this when the same track is in the playlist twice
rbx playlists search <track_id>        # find playlists containing a track
rbx playlists create 'name' --parent FOLDER_ID
                                       # create playlist (dry-run)
rbx playlists create 'name' --folder   # create folder (dry-run)
rbx playlists create 'name' --folder --parent FOLDER_ID
                                       # create folder inside a folder (dry-run)
rbx playlists delete <id>              # delete playlist or empty folder (dry-run)
```

`--parent` must be a folder.
`delete` refuses a folder that still has playlists or folders in it.

### mytags

```sh
rbx mytags list                        # all categories and tags
rbx mytags tracks <tag_id>             # tracks with a specific tag
rbx mytags create 'name'              # create top-level category (dry-run)
rbx mytags create 'name' --parent CATEGORY_ID
                                       # create tag under category (dry-run)
rbx mytags delete <id>                 # delete a tag (dry-run)
rbx mytags dedupe                      # merge duplicate rows of a tag on a track into one (dry-run)
```

`dedupe` keeps the oldest row of each track and tag and removes the others in one transaction.
It is safe to run again whenever rekordbox has made new duplicates.

### history

```sh
rbx history list                       # recent play sessions (default: 20)
rbx history list --limit 5             # limit results
rbx history tracks <session_id>        # tracks in a session (play order)
```

### backup

```sh
rbx backup create rekordbox_bak_20261015.zip --like rekordbox_bak_20261014.zip
                                       # show what would be zipped (dry-run)
rbx backup create rekordbox_bak_20261015.zip --like rekordbox_bak_20261014.zip --execute
                                       # write the zip
```

Writes a library backup in the same shape as rekordbox's own
(Preferences → Advanced → Database → Library backup), so rekordbox can restore it,
without opening rekordbox.
Checked against a backup made by rekordbox 7.2.18:
the same 44,614 entries in the same order, with the same contents for every file that did not change in between.

The zip has:

- `master.db` and the library files next to it (`masterPlaylists6.xml`, `networkAnalyze6.db`, …)
- 13 settings files from rekordbox's settings dir (`agentRegistry` SyncSettingsRootPath),
  the `rekordbox_*.mappings` key mappings, and `playlists3.sync` from the older `Pioneer/rekordbox` dir
- the analysis and artwork folders under `share/` that tracks refer to
  (`djmdContent.AnalysisDataPath` / `ImagePath`). Folders no track refers to are left out, as rekordbox does
- `contents.xml`, a small manifest

Most of `contents.xml` describes the computer (rekordbox version, Windows user folders),
which rbx cannot see from WSL.
So `--like` takes an earlier backup made by rekordbox on the same computer,
and rbx keeps its `contents.xml`, replacing only the library values
(`DB_ID`, `CONTENT_NUM`, `DIRECTORY_ARRAY`).

Under WSL, the settings dir in `agentRegistry` is a Windows path.
rbx finds it through the drive mounts:
when master.db is `F:\PIONEER\Master` to rekordbox and `/mnt/f/PIONEER/Master` to rbx,
`C:\Users\…` is `/mnt/c/Users/…`.
Pass `--settings-dir` when that guess is wrong.

Files and folders missing on disk are skipped and listed under `missing`.
It refuses to overwrite a file, and refuses while `master.db-wal` has pages
(rekordbox is open, or did not close cleanly).
Close rekordbox before running it.

### raw SQL

```sh
rbx query 'SELECT ID, Title FROM djmdContent LIMIT 5'
rbx query 'PRAGMA table_info(djmdContent)'
```

`query` is read-only: a single SELECT / WITH / PRAGMA / EXPLAIN statement.
Writes require `--unsafe-write`,
which bypasses the rekordbox invariants the dedicated commands maintain
(USN allocation, timestamp format, numeric IDs, masterPlaylists6.xml sync).
Prefer the dedicated commands.

All mutations above show `(dry-run)`.
They preview the change and print `"next_step": "Add --execute to apply"`.
Append `--execute` to actually write.

## For agents

Start with `rbx describe` to discover available resources, actions, flags, and output schemas.
All output is JSON, so pipe through `jq` for further processing.

## About rekordbox master.db

rekordbox 6+ encrypts master.db with SQLCipher.
rbx decrypts it automatically using the known fixed password — no user action needed.

## License

MIT. See [LICENSE](LICENSE).

The software is provided "as is", without warranty of any kind.
The authors are not liable for any damage to your rekordbox library or data.
Keep backups.
