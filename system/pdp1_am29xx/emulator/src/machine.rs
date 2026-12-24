//! The PDP-1 processor, core memory and standard I/O devices.
//!
//! Instruction semantics follow the 1961 handbook (F-15B) and instruction
//! list (F-16) for the standard machine: no PDP-1D instructions, no
//! hardware multiply/divide (opcodes 26/27 are the multiply and divide
//! *steps*), the one-channel sequence break. Where the handbook leaves a
//! detail open the choice matches SIMH's `pdp1_cpu.c` and the Am29xx RTL in
//! ai_hw_engineer, and is listed in `spec/spec.md` (assumption ledger).
//!
//! Devices complete at once: an IOT that asks for a completion pulse gets
//! it inside the same instruction, so `rpb i`, `tyo i`, `ppa i` and
//! `dpy i` never wait.
//! ASSUMPTION (emulator A2): devices take no time; see spec/spec.md.

use crate::tape::{read_rim, WordReader};

pub const DMASK: u32 = 0o777777;
const SIGN: u32 = 0o400000;
const IA: u32 = 0o010000; // indirect bit, and the IOT wait bit
const IO_CPLS: u32 = 0o004000;

// Check-status (cks) bits, SIMH's positions.
pub const IOS_PEN: u32 = 1 << 17;
pub const IOS_PTR: u32 = 1 << 16;
pub const IOS_TTO: u32 = 1 << 15;
pub const IOS_TTI: u32 = 1 << 14;
pub const IOS_PTP: u32 = 1 << 13;
pub const IOS_SQB: u32 = 1 << 11;

/// Why the machine stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// `hlt`.
    Halt,
    /// Opcode or IOT device not in this profile (the IR is given).
    Illegal(u32),
    /// An IOT waits for a completion that nothing will give.
    IoHang,
    /// The reader ran off the end of the tape while the program waited.
    TapeEnd,
    /// `tyi` with wait and no key left to type.
    KeyboardEmpty,
    /// The instruction budget given to `run` is used up.
    Budget,
    /// The PC reached the requested stop address.
    StopPc,
    /// Indirect or `xct` chain longer than 64 (SIMH's default limits).
    Loop,
}

/// One plotted Type 30 point: screen x and y (0..1023, origin lower
/// left) and the IOT's intensity pulse bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    pub x: u16,
    pub y: u16,
    pub pulse: u8,
}

/// Architectural state at the start of an instruction, as the RTL and
/// SIMH trace it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TraceRow {
    pub pc: u32,
    pub ir: u32,
    pub ac: u32,
    pub io: u32,
    pub ov: bool,
    /// Program flags, flag n in bit n-1 (the RTL trace's order).
    pub pf: u8,
}

pub struct Machine {
    pub mem: Vec<u32>,
    pub ac: u32,
    pub io: u32,
    pub pc: u32,
    pub ov: bool,
    /// Program flags as SIMH holds them: flag 1 is 040, flag 6 is 01.
    pub pf: u8,
    pub extm: bool,
    /// Test word and sense switches on the console.
    pub tw: u32,
    pub ss: u8,
    /// Spacewar! control boxes (IOT 011), SIMH's bit layout.
    pub control: u32,
    // One-channel sequence break: enabled, requested, in progress.
    pub sb_on: bool,
    sb_rq: bool,
    sb_ip: bool,
    iosta: u32,
    /// I/O synchronizer: set by a completion pulse, cleared by an IOT
    /// that asks for one; `iot i` (device 0) waits for it.
    ios: bool,
    // Paper-tape reader.
    tape: Vec<u8>,
    tape_pos: usize,
    ptr_buf: u32,
    // Typewriter keyboard: codes still to type, gap in instructions.
    keys: std::collections::VecDeque<u8>,
    pub key_gap: u64,
    next_key: u64,
    tti_buf: u32,
    /// Typewriter codes printed, punched frames, plotted points.
    pub typed: Vec<u8>,
    pub punched: Vec<u8>,
    pub points: Vec<Point>,
    /// Light pen position and radius; a plot within it sets flag 3.
    pub pen: Option<(u16, u16)>,
    /// Instructions executed (each `xct` target counts with its `xct`).
    pub icount: u64,
    pub trace: Option<Vec<TraceRow>>,
}

fn one_bits(x: u32) -> u32 {
    x.count_ones()
}

impl Machine {
    /// A machine with `words` of core (4096 for the 1961 machine; up to
    /// 65536 with the Type 15 memory extension).
    pub fn new(words: usize) -> Self {
        assert!(
            words.is_multiple_of(4096) && (4096..=65536).contains(&words),
            "core is 4K to 64K words"
        );
        Self {
            mem: vec![0; words],
            ac: 0,
            io: 0,
            pc: 0,
            ov: false,
            pf: 0,
            extm: false,
            tw: 0,
            ss: 0,
            control: 0,
            sb_on: false,
            sb_rq: false,
            sb_ip: false,
            iosta: IOS_TTO,
            ios: false,
            tape: Vec::new(),
            tape_pos: 0,
            ptr_buf: 0,
            keys: Default::default(),
            key_gap: 2000,
            next_key: 2000,
            tti_buf: 0,
            typed: Vec::new(),
            punched: Vec::new(),
            points: Vec::new(),
            pen: None,
            icount: 0,
            trace: None,
        }
    }

    fn read(&self, a: u32) -> u32 {
        self.mem.get(a as usize).copied().unwrap_or(0)
    }

    fn write(&mut self, a: u32, v: u32) {
        if let Some(m) = self.mem.get_mut(a as usize) {
            *m = v & DMASK;
        }
    }

    fn bank(&self) -> u32 {
        self.pc & 0o170000
    }

    fn incr(&self, a: u32) -> u32 {
        (a & 0o170000) | ((a + 1) & 0o7777)
    }

    fn epc_word(&self) -> u32 {
        ((self.ov as u32) << 17) | ((self.extm as u32) << 16) | self.pc
    }

    /// Puts a tape in the reader (from its start).
    pub fn load_tape(&mut self, frames: &[u8]) {
        self.tape = frames.to_vec();
        self.tape_pos = 0;
    }

    /// Frames of the reader's tape not yet read.
    pub fn tape_left(&self) -> usize {
        self.tape.len() - self.tape_pos
    }

    /// READ IN: reads the RIM section of the tape in the reader into the
    /// bank selected by `bank` and sets the PC to its `jmp` address. The
    /// rest of the tape stays in the reader for the loaded program.
    pub fn read_in(&mut self, bank: u32) -> Result<(), String> {
        let rim = read_rim(&self.tape[self.tape_pos..])?;
        for (a, w) in &rim.words {
            self.write((bank & 0o170000) | *a as u32, *w);
        }
        self.tape_pos += rim.frames_used;
        self.pc = (bank & 0o170000) | rim.start as u32;
        Ok(())
    }

    /// Queues typed ASCII text on the keyboard, one FIO-DEC code every
    /// `key_gap` instructions.
    pub fn type_codes(&mut self, codes: &[u8]) {
        if self.keys.is_empty() {
            self.next_key = self.icount + self.key_gap;
        }
        self.keys.extend(codes);
    }

    pub fn keys_left(&self) -> usize {
        self.keys.len()
    }

    /// A key is in the keyboard buffer, not yet taken by `tyi`.
    pub fn key_waiting(&self) -> bool {
        self.iosta & IOS_TTI != 0
    }

    fn req_break(&mut self) {
        self.sb_rq = true;
    }

    fn offer_key(&mut self) {
        if self.icount >= self.next_key && self.iosta & IOS_TTI == 0 {
            if let Some(c) = self.keys.pop_front() {
                self.tti_buf = c as u32;
                self.iosta |= IOS_TTI;
                self.pf |= 0o40; // program flag 1
                self.req_break();
                self.next_key = self.icount + self.key_gap;
            }
        }
    }

    /// Effective address of a memory-reference instruction.
    fn ea(&self, ir: u32) -> Result<u32, Stop> {
        let mut ma = self.bank() | (ir & 0o7777);
        if ir & IA != 0 {
            if self.extm {
                ma = self.read(ma) & 0o177777;
            } else {
                let mut n = 0;
                loop {
                    let mb = self.read(ma);
                    ma = self.bank() | (mb & 0o7777);
                    if mb & IA == 0 {
                        break;
                    }
                    n += 1;
                    if n >= 64 {
                        return Err(Stop::Loop);
                    }
                }
            }
        }
        Ok(ma)
    }

    /// Runs until a stop, at most `budget` instructions; stops before
    /// fetching at `stop_pc` if given.
    pub fn run(&mut self, budget: u64, stop_pc: Option<u32>) -> Stop {
        let end = self.icount.saturating_add(budget);
        while self.icount < end {
            if stop_pc == Some(self.pc) {
                return Stop::StopPc;
            }
            if let Err(s) = self.step() {
                return s;
            }
        }
        Stop::Budget
    }

    /// Takes a pending break, then executes one instruction.
    pub fn step(&mut self) -> Result<(), Stop> {
        self.offer_key();
        if self.sb_on && self.sb_rq && !self.sb_ip {
            self.sb_rq = false;
            self.sb_ip = true;
            self.write(0, self.ac);
            let w = self.epc_word();
            self.write(1, w);
            self.write(2, self.io);
            self.pc = 3;
            self.extm = false;
            self.ov = false;
        }
        let pc = self.pc;
        let mut ir = self.read(pc);
        if let Some(t) = self.trace.as_mut() {
            t.push(TraceRow {
                pc,
                ir,
                ac: self.ac,
                io: self.io,
                ov: self.ov,
                pf: (self.pf & 0o77).reverse_bits() >> 2,
            });
        }
        self.pc = self.incr(pc);
        self.icount += 1;
        let mut xct = 0;
        loop {
            let op = (ir >> 13) & 0o37;
            if op == 0o04 {
                xct += 1;
                if xct > 64 {
                    return Err(Stop::Loop);
                }
                let ma = self.ea(ir)?;
                ir = self.read(ma);
                continue;
            }
            return self.execute(ir, pc);
        }
    }

    fn execute(&mut self, ir: u32, pc: u32) -> Result<(), Stop> {
        let op = (ir >> 13) & 0o37;
        match op {
            0o01 | 0o02 | 0o03 | 0o10 | 0o11 => {
                let mb = self.read(self.ea(ir)?);
                match op {
                    0o01 => self.ac &= mb,
                    0o02 => self.ac |= mb,
                    0o03 => self.ac ^= mb,
                    0o10 => self.ac = mb,
                    _ => self.io = mb,
                }
            }
            0o07 => {
                // cal (i = 0) / jda (i = 1)
                let ma = self.bank() | if ir & IA != 0 { ir & 0o7777 } else { 0o100 };
                self.write(ma, self.ac);
                self.ac = self.epc_word();
                self.pc = self.incr(ma);
            }
            0o12 => {
                let ma = self.ea(ir)?;
                self.write(ma, self.ac);
            }
            0o13 | 0o14 => {
                let ma = self.ea(ir)?;
                let mb = self.read(ma);
                let v = if op == 0o13 {
                    (self.ac & 0o7777) | (mb & !0o7777)
                } else {
                    (self.ac & !0o7777) | (mb & 0o7777)
                };
                self.write(ma, v);
            }
            0o15 => {
                let ma = self.ea(ir)?;
                self.write(ma, self.io);
            }
            0o16 => {
                let ma = self.ea(ir)?;
                self.write(ma, 0);
            }
            0o20 => {
                let mb = self.read(self.ea(ir)?);
                let t = self.ac;
                let mut ac = t + mb;
                if ac > DMASK {
                    ac = (ac + 1) & DMASK;
                }
                if (!t ^ mb) & (t ^ ac) & SIGN != 0 {
                    self.ov = true;
                }
                // ASSUMPTION (emulator A1): add cleans -0 to +0; sub does not.
                self.ac = if ac == DMASK { 0 } else { ac };
            }
            0o21 => {
                let mb = self.read(self.ea(ir)?);
                let t = self.ac ^ DMASK;
                let mut ac = t + mb;
                if ac > DMASK {
                    ac = (ac + 1) & DMASK;
                }
                if (!t ^ mb) & (t ^ ac) & SIGN != 0 {
                    self.ov = true;
                }
                self.ac = ac ^ DMASK;
            }
            0o22 | 0o23 => {
                let ma = self.ea(ir)?;
                let mut ac = self.read(ma) + 1;
                if ac >= DMASK {
                    ac = (ac + 1) & DMASK;
                }
                self.ac = ac;
                // ASSUMPTION (emulator A3): isp skips on sign 0, +0 included.
                if op == 0o23 && ac & SIGN == 0 {
                    self.pc = self.incr(self.pc);
                }
                self.write(ma, ac);
            }
            0o24 | 0o25 => {
                let mb = self.read(self.ea(ir)?);
                if (self.ac != mb) == (op == 0o24) {
                    self.pc = self.incr(self.pc);
                }
            }
            0o26 => {
                // Multiply step.
                let mb = self.read(self.ea(ir)?);
                let mut ac = self.ac;
                if self.io & 1 != 0 {
                    ac += mb;
                }
                if ac > DMASK {
                    ac = (ac + 1) & DMASK;
                }
                self.io = (self.io >> 1) | ((ac & 1) << 17);
                self.ac = ac >> 1;
            }
            0o27 => {
                // Divide step.
                let mb = self.read(self.ea(ir)?);
                let t = self.ac >> 17;
                let mut ac = ((self.ac << 1) | (self.io >> 17)) & DMASK;
                self.io = ((self.io << 1) | (t ^ 1)) & DMASK;
                ac += if self.io & 1 != 0 { mb ^ DMASK } else { mb + 1 };
                if ac > DMASK {
                    ac = (ac + 1) & DMASK;
                }
                self.ac = if ac == DMASK { 0 } else { ac };
            }
            0o30 => {
                // jmp; `jmp i 1` in bank 0 with the break on dismisses it.
                if self.sb_on && self.bank() == 0 && ir & (IA | 0o7777) == (IA | 1) {
                    self.sb_ip = false;
                    let mb = self.read(1);
                    self.ov = (mb >> 17) & 1 != 0;
                    self.extm = (mb >> 16) & 1 != 0;
                    self.pc = mb & 0o177777;
                } else {
                    self.pc = self.ea(ir)?;
                }
            }
            0o31 => {
                let ma = self.ea(ir)?;
                self.ac = self.epc_word();
                self.pc = ma;
            }
            0o32 => self.skip(ir),
            0o33 => self.shift(ir)?,
            0o34 => self.ac = (ir & 0o7777) ^ if ir & IA != 0 { DMASK } else { 0 },
            0o35 => self.iot(ir, pc)?,
            0o37 => self.operate(ir)?,
            // ASSUMPTION (emulator A5): unused opcodes 00, 05, 06, 17, 36 stop.
            _ => return Err(Stop::Illegal(ir)),
        }
        Ok(())
    }

    fn flag_mask(n: u32) -> u8 {
        match n {
            0 => 0,
            7 => 0o77,
            n => 0o100 >> n,
        }
    }

    fn skip(&mut self, ir: u32) {
        let v = (ir >> 3) & 7;
        let t = ir & 7;
        let mut skip = (ir & 0o2000 != 0 && self.io & SIGN == 0)
            || (ir & 0o1000 != 0 && !self.ov)
            || (ir & 0o400 != 0 && self.ac & SIGN != 0)
            || (ir & 0o200 != 0 && self.ac & SIGN == 0)
            || (ir & 0o100 != 0 && self.ac == 0)
            || (v != 0 && self.ss & Self::flag_mask(v) == 0)
            || (t != 0 && self.pf & Self::flag_mask(t) == 0);
        if ir & IA != 0 {
            skip = !skip;
        }
        if skip {
            self.pc = self.incr(self.pc);
        }
        if ir & 0o1000 != 0 {
            self.ov = false;
        }
    }

    fn shift(&mut self, ir: u32) -> Result<(), Stop> {
        let sc = one_bits(ir & 0o777);
        let (ac, io) = (self.ac, self.io);
        let fill = |x: u32| if x & SIGN != 0 { DMASK } else { 0 };
        let rl = |x: u32| ((x << sc) | (x >> (18 - sc))) & DMASK;
        let rr = |x: u32| ((x >> sc) | (x << (18 - sc))) & DMASK;
        match (ir >> 9) & 0o17 {
            0o01 => self.ac = rl(ac),
            0o02 => self.io = rl(io),
            0o03 => {
                self.ac = ((ac << sc) | (io >> (18 - sc))) & DMASK;
                self.io = ((io << sc) | (ac >> (18 - sc))) & DMASK;
            }
            0o05 => self.ac = (ac & SIGN) | ((ac << sc) & 0o377777) | (fill(ac) >> (18 - sc)),
            0o06 => self.io = (io & SIGN) | ((io << sc) & 0o377777) | (fill(io) >> (18 - sc)),
            0o07 => {
                self.ac = (ac & SIGN) | ((ac << sc) & 0o377777) | (io >> (18 - sc));
                self.io = ((io << sc) | (fill(ac) >> (18 - sc))) & DMASK;
            }
            0o11 => self.ac = rr(ac),
            0o12 => self.io = rr(io),
            0o13 => {
                self.io = ((io >> sc) | (ac << (18 - sc))) & DMASK;
                self.ac = ((ac >> sc) | (io << (18 - sc))) & DMASK;
            }
            0o15 => self.ac = ((ac >> sc) | (fill(ac) << (18 - sc))) & DMASK,
            0o16 => self.io = ((io >> sc) | (fill(io) << (18 - sc))) & DMASK,
            0o17 => {
                self.io = ((io >> sc) | (ac << (18 - sc))) & DMASK;
                self.ac = ((ac >> sc) | (fill(ac) << (18 - sc))) & DMASK;
            }
            _ => return Err(Stop::Illegal(ir)),
        }
        Ok(())
    }

    fn operate(&mut self, ir: u32) -> Result<(), Stop> {
        if ir & 0o4000 != 0 {
            self.io = 0;
        }
        if ir & 0o200 != 0 {
            self.ac = 0;
        }
        if ir & 0o2000 != 0 {
            self.ac |= self.tw;
        }
        if ir & 0o100 != 0 {
            self.ac |= self.epc_word();
        }
        if ir & 0o1000 != 0 {
            self.ac ^= DMASK;
        }
        let m = Self::flag_mask(ir & 7);
        if ir & 0o10 != 0 {
            self.pf |= m;
        } else {
            self.pf &= !m;
        }
        if ir & 0o400 != 0 {
            return Err(Stop::Halt);
        }
        Ok(())
    }

    /// Reads one reader step: a frame (`rpa`) or a binary word (`rpb`).
    /// `None` at the end of the tape.
    fn reader_read(&mut self, binary: bool) -> Option<u32> {
        if binary {
            let mut r = WordReader::new(&self.tape[self.tape_pos..]);
            let w = r.word();
            self.tape_pos += r.pos;
            w
        } else {
            let f = *self.tape.get(self.tape_pos)?;
            self.tape_pos += 1;
            Some(f as u32)
        }
    }

    fn iot(&mut self, ir: u32, _pc: u32) -> Result<(), Stop> {
        let wait = ir & IA != 0;
        // A completion pulse is asked for when exactly one of the wait and
        // completion bits is set (SIMH GEN_CPLS).
        let cpls = wait != (ir & IO_CPLS != 0);
        let dev = ir & 0o77;
        let pulse = (ir >> 6) & 0o77;
        let mut done = false; // a completion pulse arrived
        match dev {
            0o00 => done = self.ios,
            0o01 | 0o02 if ir & 0o3700 == 0 || dev == 0o02 => {
                // rpa / rpb
                let w = self.reader_read(dev == 0o02);
                match w {
                    Some(w) => {
                        self.ptr_buf = w;
                        if cpls {
                            self.iosta &= !IOS_PTR;
                            self.io = w;
                            done = true;
                        } else {
                            self.iosta |= IOS_PTR;
                            self.req_break();
                        }
                    }
                    None if cpls => return Err(Stop::TapeEnd),
                    None => {}
                }
            }
            0o30 => {
                // rrb
                self.iosta &= !IOS_PTR;
                self.io = self.ptr_buf;
            }
            0o03 => {
                self.typed.push((self.io & 0o77) as u8);
                done = cpls;
                self.req_break();
            }
            0o04 => {
                // tyi: with wait, wait for a key.
                if wait && self.iosta & IOS_TTI == 0 {
                    self.next_key = self.icount;
                    self.offer_key();
                    if self.iosta & IOS_TTI == 0 {
                        return Err(Stop::KeyboardEmpty);
                    }
                }
                self.iosta &= !IOS_TTI;
                self.io = self.tti_buf & 0o77;
                done = wait;
            }
            0o05 | 0o06 => {
                let f = if dev == 0o06 {
                    (self.io >> 12) | 0o200
                } else {
                    self.io & 0o377
                };
                self.punched.push(f as u8);
                self.iosta |= IOS_PTP;
                done = cpls;
                self.req_break();
            }
            0o07 => {
                // ASSUMPTION (emulator A6): SIMH's screen mapping and a
                // 16-unit light-pen window.
                let conv = |v: u32| {
                    let v = (v >> 8) & 0o1777;
                    (if v & 0o1000 != 0 { v ^ 0o1000 } else { v + 511 }) as u16
                };
                let p = Point {
                    x: conv(self.ac),
                    y: conv(self.io),
                    pulse: pulse as u8,
                };
                self.points.push(p);
                let hit = self.pen.is_some_and(|(px, py)| {
                    (p.x as i32 - px as i32).abs() <= 16 && (p.y as i32 - py as i32).abs() <= 16
                });
                if hit {
                    self.pf |= 0o10;
                    self.iosta |= IOS_PEN;
                } else {
                    self.iosta &= !IOS_PEN;
                }
                done = cpls;
            }
            0o11 => self.io = self.control & DMASK,
            0o33 => self.io = self.iosta | if self.sb_on { IOS_SQB } else { 0 },
            0o54 => self.sb_on = false,
            0o55 => self.sb_on = true,
            0o56 => {
                self.sb_on = false;
                self.sb_rq = false;
                self.sb_ip = false;
            }
            0o74 => self.extm = (ir >> 11) & 1 != 0,
            _ => return Err(Stop::Illegal(ir)),
        }
        if cpls {
            self.ios = done;
        }
        if wait && !done {
            return Err(Stop::IoHang);
        }
        Ok(())
    }
}
