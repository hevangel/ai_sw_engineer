//! pdp1_am29xx whole-machine emulator: host library.
//!
//! A DEC PDP-1 (1961 handbook profile: 4K core, one-channel sequence
//! break, paper-tape reader and punch, typewriter, Type 30 display,
//! Spacewar! control boxes), the machine that ai_hw_engineer builds from
//! Am2901/Am2910 bit slices. `machine` is the processor and devices,
//! `tape` the paper-tape formats, `fiodec` the typewriter code.
//!
//! [`Emulator`] is the template's replay interface: the image is a
//! paper tape, which READ IN loads; transcript inputs are typed on the
//! keyboard and outputs are what the typewriter prints.

pub mod fiodec;
pub mod machine;
pub mod tape;

pub use machine::{Machine, Point, Stop, TraceRow};

/// Largest tape accepted (frames).
pub const MAX_IMAGE: usize = 1 << 20;
/// Instructions one transcript line may run before its output is taken.
pub const LINE_BUDGET: u64 = 20_000_000;
/// Instructions run after the last key is taken before output is collected.
pub const SLICE: u64 = 200_000;

pub struct Emulator {
    tape: Vec<u8>,
    m: Machine,
    kbd: fiodec::Keyboard,
    prn: fiodec::Printer,
    printed: usize,
    stopped: Option<Stop>,
}

impl Emulator {
    /// Load a paper tape whose first section is in RIM format and press
    /// READ IN.
    pub fn new(image: &[u8]) -> Result<Self, String> {
        if image.is_empty() || image.len() > MAX_IMAGE {
            return Err(format!("tape must contain 1..={MAX_IMAGE} frames"));
        }
        tape::read_rim(image)?;
        let mut e = Self {
            tape: image.to_vec(),
            m: Machine::new(4096),
            kbd: Default::default(),
            prn: Default::default(),
            printed: 0,
            stopped: None,
        };
        e.reset();
        Ok(e)
    }

    /// Power on: clear core and the devices, put the tape back in the
    /// reader and READ IN.
    pub fn reset(&mut self) {
        self.m = Machine::new(4096);
        self.m.load_tape(&self.tape);
        self.m.read_in(0).expect("checked in new");
        self.kbd = Default::default();
        self.prn = Default::default();
        self.printed = 0;
        self.stopped = None;
    }

    pub fn image_len(&self) -> usize {
        self.tape.len()
    }

    pub fn machine(&mut self) -> &mut Machine {
        &mut self.m
    }

    /// Why the machine last stopped (`None` while it can still run).
    pub fn stopped(&self) -> Option<Stop> {
        self.stopped
    }

    /// Type the ASCII bytes and run until the machine halts, waits for a
    /// key that is not there, or uses up `LINE_BUDGET`; return the text
    /// the typewriter printed meanwhile.
    pub fn input(&mut self, keys: &[u8]) -> Vec<u8> {
        let codes = self.kbd.text(keys);
        self.m.type_codes(&codes);
        if self.stopped.is_none() || self.stopped == Some(Stop::KeyboardEmpty) {
            // Run in slices; once every key has been taken, one more slice
            // lets the program finish printing.
            let mut used = 0;
            let mut idle = false;
            self.stopped = None;
            while used < LINE_BUDGET {
                let s = self.m.run(SLICE, None);
                used += SLICE;
                if s != Stop::Budget {
                    self.stopped = Some(s);
                    break;
                }
                if idle {
                    break;
                }
                idle = self.m.keys_left() == 0 && !self.m.key_waiting();
            }
        }
        let new = self.m.typed[self.printed..].to_vec();
        self.printed = self.m.typed.len();
        self.prn.codes(&new)
    }

    /// Replay an oracle transcript (`> hex` typed ASCII, `< hex` printed
    /// ASCII, `#` comments; a `>` line with no bytes just runs) and return
    /// the observed output in the same format. Invalid input fails with
    /// its line number.
    pub fn replay(&mut self, transcript: &str) -> Result<String, String> {
        let mut out = String::new();
        for (n, raw) in transcript.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if let Some(rest) = line.strip_prefix('>') {
                let mut keys = Vec::new();
                for tok in rest.split_whitespace() {
                    keys.push(
                        u8::from_str_radix(tok, 16)
                            .map_err(|_| format!("line {}: bad hex byte {tok:?}", n + 1))?,
                    );
                }
                let seen = self.input(&keys);
                if !seen.is_empty() {
                    let hex: Vec<_> = seen.iter().map(|b| format!("{b:02x}")).collect();
                    out.push_str(&format!("< {}\n", hex.join(" ")));
                }
            } else if !line.is_empty() && !line.starts_with('<') {
                return Err(format!("line {}: unrecognized line {raw:?}", n + 1));
            }
        }
        Ok(out)
    }
}
