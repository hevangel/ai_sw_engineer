//! Host tools for PDP-1 paper tape and FIO-DEC text.

use std::{env, fs, process::ExitCode};
use system_emulator::{fiodec, tape};

const USAGE: &str = "\
Usage: pdp1-tape rim2hex TAPE [HEX]     list the RIM section as `address word` octal
                                        lines, then `start ADDR` and the frames used
       pdp1-tape hex2rim HEX START TAPE  punch a RIM tape (START octal)
       pdp1-tape words TAPE              list every binary word (channel-8 frames)
       pdp1-tape split TAPE RIM TAIL     cut a tape after its RIM section
       pdp1-tape totext CODES            print FIO-DEC codes (one per byte) as ASCII
       pdp1-tape fromtext TEXT OUT       type ASCII text as FIO-DEC codes";

fn rd(f: &str) -> Result<Vec<u8>, String> {
    fs::read(f).map_err(|e| format!("{f}: {e}"))
}

fn wr(f: &str, d: &[u8]) -> Result<(), String> {
    fs::write(f, d).map_err(|e| format!("{f}: {e}"))
}

fn run(a: &[String]) -> Result<(), String> {
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["rim2hex", t, rest @ ..] if rest.len() <= 1 => {
            let rim = tape::read_rim(&rd(t)?)?;
            let mut s: String = rim
                .words
                .iter()
                .map(|(a, w)| format!("{a:04o} {w:06o}\n"))
                .collect();
            s += &format!("; start {:04o}, {} frames\n", rim.start, rim.frames_used);
            match rest.first() {
                Some(f) => wr(f, s.as_bytes()),
                None => {
                    print!("{s}");
                    Ok(())
                }
            }
        }
        ["hex2rim", h, start, out] => {
            let text = fs::read_to_string(h).map_err(|e| format!("{h}: {e}"))?;
            let words = tape::parse_hex(&text)?;
            let start = u16::from_str_radix(start, 8).map_err(|_| "START must be octal")?;
            wr(out, &tape::write_rim(&words, start, 20))
        }
        ["words", t] => {
            let data = rd(t)?;
            let mut r = tape::WordReader::new(&data);
            while let Some(w) = r.word() {
                println!("{w:06o}");
            }
            Ok(())
        }
        ["split", t, rim, tail] => {
            let data = rd(t)?;
            let n = tape::read_rim(&data)?.frames_used;
            wr(rim, &data[..n])?;
            wr(tail, &data[n..])
        }
        ["totext", f] => {
            let out = fiodec::Printer::new().codes(&rd(f)?);
            print!("{}", String::from_utf8_lossy(&out));
            Ok(())
        }
        ["fromtext", text, out] => wr(out, &fiodec::Keyboard::new().text(text.as_bytes())),
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    match run(&env::args().skip(1).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("pdp1-tape: {e}");
            ExitCode::FAILURE
        }
    }
}
