#![allow(dead_code)]

use std::path::{Path, PathBuf};

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions};
use tempfile::TempDir;

const RB_COLUMNS: &str = "\
    UUID TEXT, \
    rb_data_status INTEGER DEFAULT 0, \
    rb_local_data_status INTEGER DEFAULT 0, \
    rb_local_deleted INTEGER DEFAULT 0, \
    rb_local_synced INTEGER DEFAULT 0, \
    usn TEXT, \
    rb_local_usn INTEGER, \
    created_at TEXT, \
    updated_at TEXT";

/// Native-format timestamp used for seed rows.
pub const SEED_TS: &str = "2026-01-01 00:00:00.000 +00:00";

/// Creates an unencrypted rekordbox-shaped fixture DB and returns its path.
/// rbx's db::open falls back to keyless mode for unencrypted files.
pub async fn setup_db() -> (PathBuf, TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("master.db");
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            SqliteConnectOptions::new()
                .filename(&db_path)
                .create_if_missing(true),
        )
        .await
        .unwrap();

    create_schema(&pool).await;
    seed(&pool).await;
    pool.close().await;

    (db_path, dir)
}

/// Switches the fixture DB to WAL mode, as rekordbox's master.db is.
pub async fn use_wal(path: &Path) {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            SqliteConnectOptions::new()
                .filename(path)
                .journal_mode(SqliteJournalMode::Wal),
        )
        .await
        .unwrap();
    // A connection left open here would keep rbx's close from removing master.db-wal.
    rbx::db::close(&pool).await;
}

/// Opens the fixture DB through rbx's own opener (same code path as the CLI).
pub async fn open_pool(path: &Path) -> SqlitePool {
    rbx::db::open(path, false).await.unwrap()
}

async fn create_schema(pool: &SqlitePool) {
    let tables = [
        format!(
            "CREATE TABLE djmdContent (\
             ID TEXT PRIMARY KEY, Title TEXT, ArtistID TEXT, KeyID TEXT, \
             Length INTEGER, BPM INTEGER, FolderPath TEXT, FileNameL TEXT, FileNameS TEXT, \
             Rating INTEGER, ColorID TEXT, Commnt TEXT, \
             GenreID TEXT, AlbumID TEXT, TrackNo INTEGER, DiscNo INTEGER, ReleaseYear INTEGER, \
             FileType INTEGER, CueUpdated TEXT, AnalysisDataPath TEXT, ImagePath TEXT, {})",
            RB_COLUMNS
        ),
        format!(
            "CREATE TABLE djmdArtist (\
             ID TEXT PRIMARY KEY, Name TEXT, SearchStr TEXT, {})",
            RB_COLUMNS
        ),
        format!(
            "CREATE TABLE djmdGenre (ID TEXT PRIMARY KEY, Name TEXT, {})",
            RB_COLUMNS
        ),
        format!(
            "CREATE TABLE djmdAlbum (\
             ID TEXT PRIMARY KEY, Name TEXT, AlbumArtistID TEXT, ImagePath TEXT, \
             Compilation INTEGER, SearchStr TEXT, {})",
            RB_COLUMNS
        ),
        "CREATE TABLE djmdKey (ID TEXT PRIMARY KEY, ScaleName TEXT, Seq INTEGER)".to_string(),
        format!(
            "CREATE TABLE djmdPlaylist (\
             ID TEXT PRIMARY KEY, Seq INTEGER, Name TEXT, ImagePath TEXT, \
             Attribute INTEGER, ParentID TEXT, SmartList TEXT, {})",
            RB_COLUMNS
        ),
        format!(
            "CREATE TABLE djmdSongPlaylist (\
             ID TEXT PRIMARY KEY, PlaylistID TEXT, ContentID TEXT, TrackNo INTEGER, {})",
            RB_COLUMNS
        ),
        format!(
            "CREATE TABLE djmdMyTag (\
             ID TEXT PRIMARY KEY, Seq INTEGER, Name TEXT, Attribute INTEGER, \
             ParentID TEXT, {})",
            RB_COLUMNS
        ),
        format!(
            "CREATE TABLE djmdSongMyTag (\
             ID TEXT PRIMARY KEY, MyTagID TEXT, ContentID TEXT, TrackNo INTEGER, {})",
            RB_COLUMNS
        ),
        format!(
            "CREATE TABLE djmdCue (\
             ID TEXT PRIMARY KEY, ContentID TEXT, InMsec INTEGER, InFrame INTEGER, \
             InMpegFrame INTEGER, InMpegAbs INTEGER, OutMsec INTEGER, OutFrame INTEGER, \
             OutMpegFrame INTEGER, OutMpegAbs INTEGER, Kind INTEGER, Color INTEGER, \
             ColorTableIndex INTEGER, ActiveLoop INTEGER, Comment TEXT, \
             BeatLoopSize INTEGER, CueMicrosec INTEGER, InPointSeekInfo TEXT, \
             OutPointSeekInfo TEXT, ContentUUID TEXT, {})",
            RB_COLUMNS
        ),
        format!(
            "CREATE TABLE contentCue (\
             ID TEXT PRIMARY KEY, ContentID TEXT, Cues TEXT, rb_cue_count INTEGER, {})",
            RB_COLUMNS
        ),
        format!(
            "CREATE TABLE djmdHistory (\
             ID TEXT PRIMARY KEY, Seq INTEGER, Name TEXT, Attribute INTEGER, \
             ParentID TEXT, DateCreated TEXT, {})",
            RB_COLUMNS
        ),
        format!(
            "CREATE TABLE djmdSongHistory (\
             ID TEXT PRIMARY KEY, HistoryID TEXT, ContentID TEXT, TrackNo INTEGER, {})",
            RB_COLUMNS
        ),
        "CREATE TABLE djmdProperty (\
         DBID TEXT PRIMARY KEY, DBVersion TEXT, BaseDBDrive TEXT, CurrentDBDrive TEXT, \
         DeviceID TEXT, created_at TEXT, updated_at TEXT)"
            .to_string(),
        "CREATE TABLE agentRegistry (\
         registry_id TEXT PRIMARY KEY, id_1 TEXT, id_2 TEXT, \
         int_1 INTEGER, int_2 INTEGER, str_1 TEXT, str_2 TEXT, \
         date_1 TEXT, date_2 TEXT, text_1 TEXT, text_2 TEXT, \
         created_at TEXT, updated_at TEXT)"
            .to_string(),
    ];
    for sql in &tables {
        sqlx::query(sql).execute(pool).await.unwrap();
    }
}

async fn seed(pool: &SqlitePool) {
    sqlx::query(
        "INSERT INTO djmdProperty (DBID, DBVersion, BaseDBDrive, CurrentDBDrive, created_at, updated_at) \
         VALUES ('3199303365', '6000', 'C:/', 'C:/', ?, ?)",
    )
    .bind(SEED_TS)
    .bind(SEED_TS)
    .execute(pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO agentRegistry (registry_id, int_1, created_at, updated_at) \
         VALUES ('localUpdateCount', 1000, ?, ?)",
    )
    .bind(SEED_TS)
    .bind(SEED_TS)
    .execute(pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO djmdArtist (ID, Name, SearchStr, UUID, rb_local_usn, created_at, updated_at) \
         VALUES ('201', 'Artist A', 'Artist A', 'a0000000-0000-0000-0000-000000000201', 10, ?, ?)",
    )
    .bind(SEED_TS)
    .bind(SEED_TS)
    .execute(pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO djmdGenre (ID, Name, UUID, rb_local_usn, created_at, updated_at) \
         VALUES ('501', 'Anime', 'g0000000-0000-0000-0000-000000000501', 10, ?, ?)",
    )
    .bind(SEED_TS)
    .bind(SEED_TS)
    .execute(pool)
    .await
    .unwrap();

    sqlx::query("INSERT INTO djmdKey (ID, ScaleName, Seq) VALUES ('301', '8A', 1)")
        .execute(pool)
        .await
        .unwrap();

    for (id, title, path) in [
        ("101", "Track One", "C:/Music/one.mp3"),
        ("102", "Track Two", "C:/Music/two.mp3"),
    ] {
        sqlx::query(
            "INSERT INTO djmdContent \
             (ID, Title, ArtistID, KeyID, Length, BPM, FolderPath, UUID, rb_local_usn, created_at, updated_at) \
             VALUES (?, ?, '201', '301', 240, 12800, ?, ?, 10, ?, ?)",
        )
        .bind(id)
        .bind(title)
        .bind(path)
        .bind(format!("c0000000-0000-0000-0000-000000000{}", id))
        .bind(SEED_TS)
        .bind(SEED_TS)
        .execute(pool)
        .await
        .unwrap();
    }

    // My Tag category with two tags under it
    sqlx::query(
        "INSERT INTO djmdMyTag (ID, Seq, Name, Attribute, ParentID, UUID, rb_local_usn, created_at, updated_at) \
         VALUES ('401', 1, 'Genre', 1, 'root', 't0000000-0000-0000-0000-000000000401', 10, ?, ?)",
    )
    .bind(SEED_TS)
    .bind(SEED_TS)
    .execute(pool)
    .await
    .unwrap();
    for (id, name, seq) in [("402", "Bright", 1), ("403", "Dark", 2)] {
        sqlx::query(
            "INSERT INTO djmdMyTag (ID, Seq, Name, Attribute, ParentID, UUID, rb_local_usn, created_at, updated_at) \
             VALUES (?, ?, ?, 0, '401', ?, 10, ?, ?)",
        )
        .bind(id)
        .bind(seq)
        .bind(name)
        .bind(format!("t0000000-0000-0000-0000-000000000{}", id))
        .bind(SEED_TS)
        .bind(SEED_TS)
        .execute(pool)
        .await
        .unwrap();
    }

    sqlx::query(
        "INSERT INTO djmdPlaylist \
         (ID, Seq, Name, Attribute, ParentID, UUID, rb_local_usn, created_at, updated_at) \
         VALUES ('501', 1, 'Existing', 0, 'root', 'p0000000-0000-0000-0000-000000000501', 10, ?, ?)",
    )
    .bind(SEED_TS)
    .bind(SEED_TS)
    .execute(pool)
    .await
    .unwrap();
}

/// Builds one ANLZ section: fourcc, header length, total length, the rest of the header, the body.
pub fn anlz_tag(fourcc: &str, header_rest: &[u8], body: &[u8]) -> Vec<u8> {
    let len_header = 12 + header_rest.len() as u32;
    let mut tag = fourcc.as_bytes().to_vec();
    tag.extend(len_header.to_be_bytes());
    tag.extend((len_header + body.len() as u32).to_be_bytes());
    tag.extend(header_rest);
    tag.extend(body);
    tag
}

/// A PQTZ beat grid section from (beat, tempo BPM * 100, time ms).
pub fn pqtz_tag(beats: &[(u16, u16, u32)]) -> Vec<u8> {
    let mut header = 0u32.to_be_bytes().to_vec();
    header.extend(0x80000u32.to_be_bytes());
    header.extend((beats.len() as u32).to_be_bytes());
    let mut body = Vec::new();
    for (beat, tempo, ms) in beats {
        body.extend(beat.to_be_bytes());
        body.extend(tempo.to_be_bytes());
        body.extend(ms.to_be_bytes());
    }
    anlz_tag("PQTZ", &header, &body)
}

/// A whole ANLZ file: the 28-byte PMAI header and the sections.
pub fn anlz_file(tags: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = tags.concat();
    let mut file = b"PMAI".to_vec();
    file.extend(28u32.to_be_bytes());
    file.extend((28 + body.len() as u32).to_be_bytes());
    file.extend([0u8; 16]);
    file.extend(body);
    file
}

/// Channel modes in an MPEG audio frame header.
pub const STEREO: u8 = 0;
pub const JOINT_STEREO: u8 = 1;

/// One MPEG-1 Layer III frame with a zero body.
/// Length is 144 * bitrate / sample rate bytes (no padding).
/// With `xing`, the frame carries a Xing / Info tag where LAME and ffmpeg put it (byte 36).
pub fn mp3_frame(kbps: u32, sample_rate: u32, mode: u8, xing: Option<&str>) -> Vec<u8> {
    let bitrate_index = [
        0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ]
    .iter()
    .position(|&b| b == kbps)
    .expect("MPEG-1 Layer III bitrate") as u8;
    let rate_index = match sample_rate {
        44100 => 0u8,
        48000 => 1,
        32000 => 2,
        _ => panic!("MPEG-1 sample rate"),
    };
    let len = (144 * kbps * 1000 / sample_rate) as usize;
    let mut frame = vec![0u8; len];
    // sync, MPEG-1, Layer III, no CRC
    frame[0] = 0xFF;
    frame[1] = 0xFB;
    frame[2] = bitrate_index << 4 | rate_index << 2;
    frame[3] = mode << 6;
    if let Some(tag) = xing {
        frame[36..40].copy_from_slice(tag.as_bytes());
    }
    frame
}

/// The byte offset of each frame from the first one, and the frames joined.
pub fn mp3_file(frames: &[Vec<u8>]) -> (Vec<i64>, Vec<u8>) {
    let mut offsets = Vec::new();
    let mut at = 0i64;
    for f in frames {
        offsets.push(at);
        at += f.len() as i64;
    }
    (offsets, frames.concat())
}

/// A VBR stream of `count` audio frames at 44.1 kHz: bitrates take turns so frame lengths differ.
pub fn vbr_frames(count: usize, mode: u8) -> Vec<Vec<u8>> {
    let rates = [128, 160, 192, 256, 320, 224];
    (0..count)
        .map(|i| mp3_frame(rates[i % rates.len()], 44100, mode, None))
        .collect()
}

/// One MPEG-2 Layer III frame (22.05 / 24 / 16 kHz, 576 samples) with a zero body.
pub fn mp3_frame_mpeg2(kbps: u32, sample_rate: u32, mode: u8) -> Vec<u8> {
    let bitrate_index = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160]
        .iter()
        .position(|&b| b == kbps)
        .expect("MPEG-2 Layer III bitrate") as u8;
    let rate_index = match sample_rate {
        22050 => 0u8,
        24000 => 1,
        16000 => 2,
        _ => panic!("MPEG-2 sample rate"),
    };
    let len = (72 * kbps * 1000 / sample_rate) as usize;
    let mut frame = vec![0u8; len];
    // sync, MPEG-2, Layer III, no CRC
    frame[0] = 0xFF;
    frame[1] = 0xF3;
    frame[2] = bitrate_index << 4 | rate_index << 2;
    frame[3] = mode << 6;
    frame
}
