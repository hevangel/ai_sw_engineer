//! PDP-1 paper tape: eight-channel frames, binary words and RIM format.
//!
//! A binary (`rpb`) word is three frames that have channel 8 (0o200)
//! punched, six bits each, most significant first; frames without channel
//! 8 are skipped (leader, labels). A RIM tape, read by the READ IN switch,
//! is a series of pairs `dio A` / word (stored at A) ended by `jmp S`
//! (start at S). DEC's assemblers also wrote `dac A` for `dio A`, and
//! read-in mode accepts it (SIMH `ptr_boot`).

pub const DIO: u32 = 0o320000;
pub const DAC: u32 = 0o240000;
pub const JMP: u32 = 0o600000;
const OP_MASK: u32 = 0o760000;

/// Reads binary words from frames, skipping frames without channel 8.
pub struct WordReader<'a> {
    frames: &'a [u8],
    pub pos: usize,
}

impl<'a> WordReader<'a> {
    pub fn new(frames: &'a [u8]) -> Self {
        Self { frames, pos: 0 }
    }

    /// The next 18-bit word, or `None` at the end of the tape.
    pub fn word(&mut self) -> Option<u32> {
        let mut w = 0;
        let mut n = 0;
        while n < 3 {
            let f = *self.frames.get(self.pos)?;
            self.pos += 1;
            if f & 0o200 != 0 {
                w = (w << 6) | (f & 0o77) as u32;
                n += 1;
            }
        }
        Some(w)
    }
}

/// Punches one word as three binary frames.
pub fn word_frames(w: u32) -> [u8; 3] {
    [
        0o200 | ((w >> 12) & 0o77) as u8,
        0o200 | ((w >> 6) & 0o77) as u8,
        0o200 | (w & 0o77) as u8,
    ]
}

/// What read-in mode loaded from a RIM tape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RimImage {
    /// (address, word) in tape order.
    pub words: Vec<(u16, u32)>,
    /// Address of the closing `jmp`.
    pub start: u16,
    /// Frames consumed, so the rest of the tape can go on to the reader.
    pub frames_used: usize,
}

/// Decodes the RIM section at the start of a tape.
pub fn read_rim(frames: &[u8]) -> Result<RimImage, String> {
    let mut r = WordReader::new(frames);
    let mut words = Vec::new();
    loop {
        let w = r.word().ok_or("RIM tape ends before its jmp")?;
        match w & OP_MASK {
            DIO | DAC => {
                let v = r.word().ok_or("RIM tape ends inside a word pair")?;
                words.push(((w & 0o7777) as u16, v));
            }
            JMP => {
                return Ok(RimImage {
                    words,
                    start: (w & 0o7777) as u16,
                    frames_used: r.pos,
                })
            }
            _ => return Err(format!("word {w:06o} at frame {} is not dio/jmp", r.pos)),
        }
    }
}

/// Punches a RIM tape: leader, `dio A`/word pairs, `jmp start`, trailer.
pub fn write_rim(words: &[(u16, u32)], start: u16, leader: usize) -> Vec<u8> {
    let mut t = vec![0u8; leader];
    for &(a, w) in words {
        t.extend(word_frames(DIO | (a as u32 & 0o7777)));
        t.extend(word_frames(w & 0o777777));
    }
    t.extend(word_frames(JMP | (start as u32 & 0o7777)));
    t.extend(std::iter::repeat_n(0, leader));
    t
}

/// Parses the ai_hw_engineer image format: one `address word` pair of
/// octal numbers per line; `;` or `#` starts a comment.
pub fn parse_hex(text: &str) -> Result<Vec<(u16, u32)>, String> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.split([';', '#']).next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut it = line.split_whitespace();
        let (Some(a), Some(w), None) = (it.next(), it.next(), it.next()) else {
            return Err(format!("line {}: expected `address word`", n + 1));
        };
        let a = u32::from_str_radix(a, 8).map_err(|_| format!("line {}: bad address", n + 1))?;
        let w = u32::from_str_radix(w, 8).map_err(|_| format!("line {}: bad word", n + 1))?;
        if a > 0o177777 || w > 0o777777 {
            return Err(format!("line {}: address or word out of range", n + 1));
        }
        out.push((a as u16, w));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rim_round_trip_and_tail() {
        let words = vec![(0o100, 0o123456), (0o7751, 0o730002)];
        let mut tape = write_rim(&words, 0o7751, 10);
        tape.extend([0o205, 0o1, 0o206, 0o207]); // a word after the RIM block
        let rim = read_rim(&tape).unwrap();
        assert_eq!(rim.words, words);
        assert_eq!(rim.start, 0o7751);
        // Trailer frames and the frame without channel 8 are skipped.
        let mut r = WordReader::new(&tape[rim.frames_used..]);
        assert_eq!(r.word(), Some(0o050607));
        assert_eq!(r.word(), None);
    }

    #[test]
    fn rim_errors() {
        assert!(read_rim(&word_frames(0o200000)).is_err());
        assert!(read_rim(&word_frames(DIO)).is_err());
        assert!(read_rim(&[]).is_err());
    }

    #[test]
    fn hex_format() {
        assert_eq!(
            parse_hex("0000 700000\n; c\n0001 400030 ; x\n").unwrap(),
            vec![(0, 0o700000), (1, 0o400030)]
        );
        assert!(parse_hex("0 8").is_err());
        assert!(parse_hex("0").is_err());
    }
}
