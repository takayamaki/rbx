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
/// The only sample rate checked against positions rekordbox wrote.
const CHECKED_SAMPLE_RATE: i64 = 44100;
/// MPEG-1 sample rates by the header's sample rate index.
const SAMPLE_RATES: [i64; 3] = [44100, 48000, 32000];
/// MPEG-1 Layer III bitrates (kbps) by the header's bitrate index.
const BITRATES_KBPS: [i64; 15] = [
    0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
];
/// Header bits that stay the same through one stream:
/// sync, MPEG version, layer, sample rate and channel mode.
/// Bitrate, padding and mode extension change from frame to frame.
const SAME_STREAM: u32 = 0xFFFE_0CC0;
/// Frames at the start of the stream that must follow each other with no gap,
/// so that a few bytes that look like a header by chance are not taken for mp3.
const FRAMES_TO_TRUST: usize = 3;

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
    /// Byte offset of each frame in the file, from the frame rekordbox counts as the first.
    offsets: Vec<i64>,
    /// rekordbox keeps no positions for CBR files.
    vbr: bool,
}

/// One MPEG-1 Layer III frame found in the file.
struct Frame {
    offset: usize,
    len: usize,
    header: u32,
    bitrate: i64,
    sample_rate: i64,
}

/// Reads the MPEG-1 Layer III frame header at `at`, if there is one.
fn frame_at(file: &[u8], at: usize) -> Option<Frame> {
    let bytes = file.get(at..at + 4)?;
    let header = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    // sync (11 bits), MPEG-1 (11), Layer III (01)
    if header >> 17 != 0x7FFD {
        return None;
    }
    let bitrate = *BITRATES_KBPS.get((header >> 12 & 0xF) as usize)? * 1000;
    let sample_rate = *SAMPLE_RATES.get((header >> 10 & 0x3) as usize)?;
    if bitrate == 0 {
        return None;
    }
    let padding = (header >> 9 & 1) as usize;
    Some(Frame {
        offset: at,
        len: (144 * bitrate / sample_rate) as usize + padding,
        header,
        bitrate,
        sample_rate,
    })
}

/// Reads the frames of an mp3 file.
pub fn index(file: &[u8]) -> Result<Index, String> {
    let mut frames = Vec::new();
    let mut at = id3_size(file);
    while at + 4 <= file.len() {
        match frame_at(file, at) {
            Some(frame) => {
                at += frame.len;
                frames.push(frame);
            }
            None => at += 1,
        }
    }
    // rekordbox starts at the first frame whose header matches the next one.
    // This skips the Xing frame ffmpeg writes ("stereo" before "joint stereo" audio)
    // but keeps LAME's, which has the same header as the audio.
    let start = (0..frames.len().saturating_sub(1))
        .find(|&i| frames[i].header & SAME_STREAM == frames[i + 1].header & SAME_STREAM)
        .ok_or("no MPEG-1 Layer III frames in the file")?;
    let trusted = frames[start..]
        .windows(2)
        .take(FRAMES_TO_TRUST - 1)
        .filter(|w| w[0].offset + w[0].len == w[1].offset)
        .count();
    if trusted < FRAMES_TO_TRUST - 1 {
        return Err("no MPEG-1 Layer III stream in the file".into());
    }
    // The frame before the audio may be a Xing / Info frame with its own bitrate
    let audio = &frames[start + 1..];
    let vbr = audio.iter().any(|f| f.bitrate != audio[0].bitrate);
    let sample_rate = frames[start].sample_rate;
    if vbr && sample_rate != CHECKED_SAMPLE_RATE {
        return Err(format!(
            "VBR mp3 at {} Hz: rbx only knows where rekordbox puts cues in {} Hz files",
            sample_rate, CHECKED_SAMPLE_RATE
        ));
    }
    Ok(Index {
        offsets: frames[start..].iter().map(|f| f.offset as i64).collect(),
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
        let sample = mpeg_frame * CHECKED_SAMPLE_RATE / 75 + FRAME_BOUNDARY_SLACK;
        let frame = (sample / SAMPLES_PER_FRAME - PREROLL_FRAMES).max(0) as usize;
        // A cue past the last frame seeks from the last frame
        let frame = frame.min(self.offsets.len() - 1);
        Position {
            mpeg_frame,
            abs: self.offsets[frame] - self.offsets[0],
        }
    }
}
