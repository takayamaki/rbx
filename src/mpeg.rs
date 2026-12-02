//! Positions inside an mp3 file that rekordbox keeps with each cue
//! (djmdCue InMpegFrame / InMpegAbs, OutMpegFrame / OutMpegAbs).
//!
//! The rules were found by matching cue positions rekordbox wrote against the files' frames
//! (see tests/mpeg_test.rs).

/// rekordbox starts decoding this many frames before the cue.
const PREROLL_FRAMES: i64 = 8;
/// Samples added to the cue before finding its frame.
/// The reason is not known: every value from 24 to 35 matches all 136 positions
/// rekordbox wrote in the library, and nothing smaller or larger does. This is the middle.
const FRAME_BOUNDARY_SLACK: i64 = 30;
/// Samples in one MPEG-1 Layer III frame.
const SAMPLES_PER_FRAME: i64 = 1152;
const SAMPLE_RATE: i64 = 44100;
/// Header bits that stay the same through one stream:
/// sync, MPEG version, layer, sample rate and channel mode.
/// Bitrate, padding and mode extension change from frame to frame.
const SAME_STREAM: u32 = 0xFFFE_0CC0;
const BITRATES_KBPS: [i64; 15] = [
    0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
];

/// A cue's position inside an mp3 file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    /// The cue position in 1/75 s.
    pub mpeg_frame: i64,
    /// The byte offset of the frame rekordbox starts decoding from.
    pub abs: i64,
}

/// The frames of an mp3 file, read once to place any number of cues.
pub struct Index {
    /// Byte offset of each frame in the file.
    offsets: Vec<i64>,
    /// rekordbox keeps no positions for CBR files.
    vbr: bool,
}

/// Reads the frames of an mp3 file.
pub fn index(file: &[u8]) -> Result<Index, String> {
    let mut offsets = Vec::new();
    let mut headers = Vec::new();
    let mut bitrates = Vec::new();
    let mut at = id3_size(file);
    while at + 4 <= file.len() {
        let header = u32::from_be_bytes([file[at], file[at + 1], file[at + 2], file[at + 3]]);
        let bitrate_index = (header >> 12 & 0xF) as usize;
        if header >> 21 != 0x7FF || bitrate_index == 0 || bitrate_index == 15 {
            at += 1;
            continue;
        }
        let bitrate = BITRATES_KBPS[bitrate_index] * 1000;
        let padding = (header >> 9 & 1) as usize;
        let len = (144 * bitrate / SAMPLE_RATE) as usize + padding;
        offsets.push(at as i64);
        headers.push(header);
        bitrates.push(bitrate);
        at += len;
    }
    // rekordbox starts at the first frame whose header matches the next one.
    // This skips the Xing frame ffmpeg writes ("stereo" before "joint stereo" audio)
    // but keeps LAME's, which has the same header as the audio.
    let start = (0..headers.len().saturating_sub(1))
        .find(|&i| headers[i] & SAME_STREAM == headers[i + 1] & SAME_STREAM)
        .unwrap_or(0);
    // The frame before the audio may be a Xing / Info frame with its own bitrate
    let audio = &bitrates[(start + 1).min(bitrates.len())..];
    let vbr = audio.iter().any(|&b| b != audio[0]);
    Ok(Index {
        offsets: offsets.split_off(start),
        vbr,
    })
}

/// Bytes taken by an ID3v2 tag at the start of the file (0 without one).
fn id3_size(file: &[u8]) -> usize {
    if file.len() < 10 || &file[..3] != b"ID3" {
        return 0;
    }
    // The size is 4 bytes of 7 bits; a footer adds 10 more bytes
    let size = file[6..10]
        .iter()
        .fold(0usize, |n, &b| n << 7 | (b & 0x7F) as usize);
    let footer = if file[5] & 0x10 != 0 { 10 } else { 0 };
    10 + size + footer
}

impl Index {
    /// Where a cue at `msec` is inside the file.
    pub fn position(&self, msec: i64) -> Position {
        if !self.vbr {
            return Position {
                mpeg_frame: 0,
                abs: 0,
            };
        }
        let mpeg_frame = msec * 150 / 1000 / 2;
        let sample = mpeg_frame * SAMPLE_RATE / 75 + FRAME_BOUNDARY_SLACK;
        let frame = (sample / SAMPLES_PER_FRAME - PREROLL_FRAMES).max(0) as usize;
        Position {
            mpeg_frame,
            abs: self.offsets[frame] - self.offsets[0],
        }
    }
}
