//! Replay `oracle/transcripts/*.txt` through the emulator and compare the
//! observed `<` lines with the committed expected output.
//!
//! Each transcript names its tape in a `# image:` line (relative to
//! `oracle/`). Expected output comes from the Am29xx RTL in ai_hw_engineer
//! (the primary oracle), never from this emulator. Tests that need a
//! historical tape are `#[ignore]`d and read its path from an environment
//! variable.

use std::path::{Path, PathBuf};
use system_emulator::{tape, Emulator, Machine, Stop};

fn oracle() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("oracle")
}

fn image(name: &str) -> Vec<u8> {
    std::fs::read(oracle().join("images").join(name)).unwrap()
}

#[test]
fn image_and_transcript_errors_are_reported() {
    assert!(Emulator::new(&[]).is_err());
    assert!(Emulator::new(&vec![0; system_emulator::MAX_IMAGE + 1]).is_err());
    // Not a RIM tape: the first word is neither dio nor jmp.
    assert!(Emulator::new(&tape::word_frames(0o200000)).is_err());
    let mut emu = Emulator::new(&image("echo.rim")).unwrap();
    for bad in ["> zz", "nonsense"] {
        assert!(emu.replay(bad).unwrap_err().starts_with("line 1:"));
    }
}

#[test]
fn reset_restores_power_on_state() {
    let mut emu = Emulator::new(&image("echo.rim")).unwrap();
    let first = emu.replay("> 41 62 0d").unwrap();
    assert_eq!(first, "< 41 62 0d 0a\n");
    assert_eq!(emu.stopped(), Some(Stop::Halt));
    emu.reset();
    assert_eq!(emu.replay("> 41 62 0d").unwrap(), first);
}

#[test]
fn oracle_transcripts_replay_exactly() {
    let dir = oracle().join("transcripts");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("oracle/transcripts missing")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "txt"))
        .collect();
    files.sort();
    assert!(files.len() >= 2, "too few transcripts in {}", dir.display());
    for file in &files {
        let text = std::fs::read_to_string(file).unwrap();
        let img = text
            .lines()
            .find_map(|l| l.strip_prefix("# image:"))
            .and_then(|r| r.split_whitespace().next())
            .unwrap_or_else(|| panic!("{}: no `# image:` line", file.display()));
        let expected: String = text
            .lines()
            .map(|l| l.split('#').next().unwrap_or("").trim())
            .filter(|l| l.starts_with('<'))
            .map(|l| format!("{l}\n"))
            .collect();
        let tape = std::fs::read(oracle().join(img)).unwrap();
        let mut emu = Emulator::new(&tape).unwrap();
        let observed = emu.replay(&text).unwrap();
        assert_eq!(observed, expected, "output differs in {}", file.display());
        assert_eq!(
            emu.stopped(),
            Some(Stop::Halt),
            "{} did not halt",
            file.display()
        );
    }
}

/// One's complement edges from the 1961 handbook: end-around carry, minus
/// zero, overflow, and the step instructions.
#[test]
fn handbook_arithmetic_edges() {
    let run = |prog: &[u32], ac: u32, io: u32| {
        let mut m = Machine::new(4096);
        m.mem[..prog.len()].copy_from_slice(prog);
        m.mem[0o100] = 0o777777; // -0
        m.mem[0o101] = 1;
        m.mem[0o102] = 0o377777;
        m.ac = ac;
        m.io = io;
        assert_eq!(m.run(100, None), Stop::Halt);
        m
    };
    // -0 + +1 = +1 (end-around carry); -0 + -0 = -0 is cleaned to +0.
    assert_eq!(run(&[0o400101, 0o760400], 0o777777, 0).ac, 1);
    assert_eq!(run(&[0o400100, 0o760400], 0o777777, 0).ac, 0);
    // Largest positive + 1 overflows to -0's neighbour and sets OV.
    let m = run(&[0o400101, 0o760400], 0o377777, 0);
    assert_eq!((m.ac, m.ov), (0o400000, true));
    // +0 - +0 = +0; -0 - +0 stays -0 (SIMH and the RTL: no -0 cleanup).
    // (M[103] is +0.)
    assert_eq!(run(&[0o420103, 0o760400], 0, 0).ac, 0);
    assert_eq!(run(&[0o420103, 0o760400], 0o777777, 0).ac, 0o777777);
    // +1 - +1 = +0, then +0 - +1 = -1.
    assert_eq!(run(&[0o420101, 0o760400], 1, 0).ac, 0);
    assert_eq!(run(&[0o420101, 0o420101, 0o760400], 1, 0).ac, 0o777776);
    // idx of 777776 gives +0 (777777 is skipped).
    let mut m = Machine::new(4096);
    m.mem[0] = 0o440100;
    m.mem[1] = 0o760400;
    m.mem[0o100] = 0o777776;
    m.run(10, None);
    assert_eq!((m.ac, m.mem[0o100]), (0, 0));
    // law i 6 is -6.
    assert_eq!(run(&[0o710006, 0o760400], 0, 0).ac, 0o777771);
    // An unused opcode halts with the illegal indication.
    let mut m = Machine::new(4096);
    m.mem[0] = 0o000205;
    assert_eq!(m.run(10, None), Stop::Illegal(0o205));
}

/// Spacewar! 3.1: READ IN the historical RIM tape, run with no player
/// input and compare the Type 30 point stream with the RTL's. Needs the
/// tape (`PDP1_SPACEWAR_RIM`, see `original/provenance.md`).
#[test]
#[ignore]
fn spacewar_points_match_rtl() {
    let path = std::env::var("PDP1_SPACEWAR_RIM").expect("set PDP1_SPACEWAR_RIM");
    let t = std::fs::read(path).unwrap();
    let mut m = Machine::new(4096);
    m.load_tape(&t);
    m.read_in(0).unwrap();
    assert_eq!(m.run(20_000_000, None), Stop::Budget);
    let expect = std::fs::read_to_string(oracle().join("spacewar_points.txt")).unwrap();
    let mut lines = expect.lines().filter(|l| !l.starts_with('#'));
    let n: usize = lines.next().unwrap().parse().unwrap();
    let want_hash = lines.next().unwrap().to_string();
    let mut text = String::new();
    for p in &m.points[..n] {
        text += &format!("{} {} {}\n", p.x, p.y, p.pulse & 7);
    }
    let got = format!("{:016x}", fnv1a(text.as_bytes()));
    assert_eq!(got, want_hash, "first {n} points differ from the RTL's");
    for (k, l) in lines.enumerate() {
        let p = m.points[k];
        assert_eq!(l, format!("{} {} {}", p.x, p.y, p.pulse & 7), "point {k}");
    }
}

fn fnv1a(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf29ce484222325, |h, &c| {
        (h ^ c as u64).wrapping_mul(0x100000001b3)
    })
}
