//! From what the core did in one instruction to the clocks it took
//! (ASSUMPTION (spec E-A2)).
//!
//! [`EuLog`] records the instruction as the core performs it: its queue reads,
//! its memory and I/O transfers (byte or word) and whether it transferred
//! control. [`Timing`] turns that record into an execution-unit program for
//! the bus interface model in [`crate::biu`], placing between the events the
//! internal delays measured on a physical 8088 (`timing_8088.tsv`), and runs it.
//!
//! The delay table is keyed by the instruction's corpus file stem (opcode, and
//! the ModRM reg field for the group opcodes), its addressing mode and its
//! event signature, for example `8B  bx+si  F S MEMRw N`. It was derived from
//! the per-clock bus traces of the SingleStepTests 8088 corpus by fitting the
//! delay before each event, holding the bus model fixed. Signatures the corpus
//! never showed (most string-instruction repeat counts, long shifts, some
//! multiplies and divides) fall back to the nearest measured row; their clocks
//! are approximate.

use crate::biu::{Biu, BusKind, Op};
use std::collections::HashMap;
use std::sync::OnceLock;

/// One thing the core did, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// An instruction-stream byte.
    Fetch(u8),
    /// A memory or I/O transfer; `word` covers two byte cycles.
    Bus { kind: BusKind, word: bool },
}

/// The record of one instruction, filled through the bus.
#[derive(Clone, Debug, Default)]
pub struct EuLog {
    events: Vec<Event>,
    word_next: bool,
    word_open: bool,
    jumped: bool,
    operands: Vec<u32>,
}

impl EuLog {
    pub fn clear(&mut self) {
        self.events.clear();
        self.word_next = false;
        self.word_open = false;
        self.jumped = false;
        self.operands.clear();
    }

    /// An operand the execution unit's work depends on (see [`Bus::eu_operand`]).
    ///
    /// [`Bus::eu_operand`]: crate::cpu::Bus::eu_operand
    pub fn operand(&mut self, value: u32) {
        self.operands.push(value);
    }

    pub fn fetch(&mut self, byte: u8) {
        self.events.push(Event::Fetch(byte));
    }

    /// The next two transfers are one word transfer.
    pub fn word(&mut self) {
        self.word_next = true;
    }

    pub fn transfer(&mut self, kind: BusKind) {
        if self.word_open {
            self.word_open = false;
            return; // the second byte of the word transfer recorded below
        }
        let word = std::mem::take(&mut self.word_next);
        self.word_open = word;
        self.events.push(Event::Bus { kind, word });
    }

    /// The instruction transferred control: the queue is flushed.
    pub fn jump(&mut self) {
        self.jumped = true;
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn jumped(&self) -> bool {
        self.jumped
    }
}

const PREFIXES: [u8; 8] = [0x26, 0x2E, 0x36, 0x3E, 0xF0, 0xF1, 0xF2, 0xF3];

fn has_modrm(op: u8) -> bool {
    (op < 0x40 && op & 4 == 0)
        || (0x80..=0x8F).contains(&op)
        || matches!(op, 0xC4..=0xC7 | 0xD0..=0xD3 | 0xD8..=0xDF | 0xF6 | 0xF7 | 0xFE | 0xFF)
}

fn group(op: u8) -> bool {
    matches!(op, 0x80..=0x83 | 0xD0..=0xD3 | 0xF6 | 0xF7 | 0xFE | 0xFF)
}

fn ea_key(modrm: u8) -> &'static str {
    let (md, rm) = (modrm >> 6, modrm & 7);
    const BASE: [&str; 8] = ["bx+si", "bx+di", "bp+si", "bp+di", "si", "di", "bp", "bx"];
    const D8: [&str; 8] = [
        "bx+si+d8", "bx+di+d8", "bp+si+d8", "bp+di+d8", "si+d8", "di+d8", "bp+d8", "bx+d8",
    ];
    const D16: [&str; 8] = [
        "bx+si+d16",
        "bx+di+d16",
        "bp+si+d16",
        "bp+di+d16",
        "si+d16",
        "di+d16",
        "bp+d16",
        "bx+d16",
    ];
    match md {
        3 => "reg",
        0 if rm == 6 => "d16",
        0 => BASE[usize::from(rm)],
        1 => D8[usize::from(rm)],
        _ => D16[usize::from(rm)],
    }
}

/// Where the instruction stops prefetching before its flush.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SuspendAt {
    /// After the last queue read before the flush, after `d` more clocks.
    LastFetch,
    /// After the k-th transfer.
    After(usize),
    /// Before the k-th transfer.
    Before(usize),
    /// At the flush itself.
    Flush,
}

#[derive(Clone, Copy, Debug)]
struct FlushRule {
    at: SuspendAt,
    hold: bool,
    delay: u32,
    n: u32,
}

#[derive(Default)]
struct Table {
    rows: HashMap<(String, String, String), Vec<u32>>,
    by_stem: HashMap<String, Vec<(String, String, Vec<u32>)>>,
    flush: HashMap<String, FlushRule>,
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut t = Table::default();
        for line in include_str!("timing_8088.tsv").lines() {
            let f: Vec<&str> = line.split('\t').collect();
            match f.first() {
                Some(&"flush") if f.len() == 6 => {
                    let at = match f[2] {
                        "q" => SuspendAt::LastFetch,
                        "f" => SuspendAt::Flush,
                        s if s.starts_with('a') => SuspendAt::After(s[1..].parse().unwrap_or(0)),
                        s => SuspendAt::Before(s[1..].parse().unwrap_or(0)),
                    };
                    t.flush.insert(
                        f[1].to_string(),
                        FlushRule {
                            at,
                            hold: f[3] == "h",
                            delay: f[4].parse().unwrap_or(0),
                            n: f[5].parse().unwrap_or(0),
                        },
                    );
                }
                Some(s) if !s.starts_with('#') && f.len() >= 4 => {
                    let delays: Vec<u32> = f[3].split(',').filter_map(|x| x.parse().ok()).collect();
                    t.by_stem.entry(f[0].to_string()).or_default().push((
                        f[1].to_string(),
                        f[2].to_string(),
                        delays.clone(),
                    ));
                    t.rows.insert(
                        (f[0].to_string(), f[1].to_string(), f[2].to_string()),
                        delays,
                    );
                }
                _ => {}
            }
        }
        t
    })
}

/// One slot of the instruction's event sequence, as the delay table sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Fetch { first: bool },
    Bus { kind: BusKind, word: bool },
    Flush,
    End,
}

fn slot_name(s: Slot) -> &'static str {
    match s {
        Slot::Fetch { first: true } => "F",
        Slot::Fetch { first: false } => "S",
        Slot::Flush => "E",
        Slot::End => "N",
        Slot::Bus { kind, word } => match (kind, word) {
            (BusKind::MemRead, false) => "MEMR",
            (BusKind::MemRead, true) => "MEMRw",
            (BusKind::MemWrite, false) => "MEMW",
            (BusKind::MemWrite, true) => "MEMWw",
            (BusKind::IoRead, false) => "IOR",
            (BusKind::IoRead, true) => "IORw",
            (BusKind::IoWrite, false) => "IOW",
            (BusKind::IoWrite, true) => "IOWw",
            (BusKind::Inta, _) => "INTA",
            (BusKind::Code, _) => "CODE",
        },
    }
}

/// How an instruction was classified for the delay table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shape {
    pub stem: String,
    pub ea: String,
    pub signature: String,
    /// The table had this exact row.
    pub measured: bool,
}

/// Restoring division as the microcode loop runs it, `bits` iterations:
/// returns the quotient and the number of iterations that subtracted
/// without a carry out of the partial remainder (those take one clock more).
fn divide_steps(num: u64, div: u64, bits: u32) -> (u64, u32) {
    let m = 1u64 << bits;
    let (mut hi, mut lo) = (num >> bits, num & (m - 1));
    let (mut q, mut ns) = (0u64, 0u32);
    for _ in 0..bits {
        let top = lo >> (bits - 1);
        lo = (lo << 1) & (m - 1);
        let carry = hi >> (bits - 1);
        hi = ((hi << 1) | top) & (m - 1);
        let sub = if carry != 0 {
            hi = hi.wrapping_sub(div) & (m - 1);
            true
        } else if hi >= div {
            hi -= div;
            ns += 1;
            true
        } else {
            false
        };
        q = (q << 1) | u64::from(sub);
    }
    (q, ns)
}

/// The data-dependent execution-unit delay, fitted to the 8088 traces (spec
/// E-A2), as (slot counted back from the end, clocks). `ops` is what the core
/// reported through [`Bus::eu_operand`]: CWD AX; AAA/AAS whether AL adjusts;
/// AAD the base; AAM AL and the base; group 3 multiply/divide AX, DX and the
/// source. `trapped`: the instruction entered the divide-error interrupt
/// (only IDIV's time then depends on the data; DIV and AAM trap at a fixed
/// point the table holds).
///
/// [`Bus::eu_operand`]: crate::cpu::Bus::eu_operand
fn eu_work(stem: &str, ops: &[u32], trapped: bool) -> Option<(usize, u32)> {
    let pc = |v: u64| v.count_ones();
    let op = |i: usize| ops.get(i).copied().map(u64::from);
    if trapped && !matches!(stem, "F6.7" | "F7.7") {
        return None;
    }
    let d = match stem {
        "99" => 5 + (op(0)? >> 15) as u32,
        "37" | "3F" => 9 - op(0)?.min(1) as u32,
        "D5" => 57 + pc(op(0)?),
        "D4" => {
            let (al, base) = (op(0)?, op(1)?);
            let q = al.checked_div(base)?;
            75 + pc(q) + 2 * (q & 1) as u32
        }
        _ => {
            let word = stem.starts_with("F7");
            let reg = stem.strip_prefix(if word { "F7." } else { "F6." })?;
            let bits = if word { 16 } else { 8 };
            let m = 1u64 << bits;
            let (ax, dx, src) = (op(0)?, op(1)?, op(2)? & (m - 1));
            let acc = if word { ax } else { ax & 0xFF };
            let sx = |v: u64, b: u32| -> i64 {
                let v = v as i64;
                if v >= 1 << (b - 1) {
                    v - (1 << b)
                } else {
                    v
                }
            };
            match reg {
                "4" => {
                    let base = if word { 116 } else { 68 };
                    base + pc(acc) + u32::from((acc * src) >> bits == 0)
                }
                "5" => {
                    let (a, s) = (sx(acc, bits), sx(src, bits));
                    let p = a * s;
                    let half = 1i64 << (bits - 1);
                    let fits = (-half..half).contains(&p);
                    let signs = match (a < 0, s < 0) {
                        (false, false) => 0,
                        (true, true) => 1,
                        (false, true) => 11,
                        (true, false) => 14,
                    };
                    let base: u32 = if word { 126 } else { 78 };
                    base + pc(a.unsigned_abs() & (m - 1)) + u32::from(fits) + signs
                        - u32::from(s == -half)
                }
                "6" | "7" => {
                    let num = if word { (dx << 16) | ax } else { ax };
                    let (num, div, adjust) = if reg == "7" {
                        let (n, d) = (sx(num, 2 * bits), sx(src, bits));
                        // Negating a negative dividend costs 4, a negative divisor saves 1.
                        let adjust = 4 * i64::from(n < 0) - i64::from(d < 0);
                        (n.unsigned_abs(), d.unsigned_abs(), adjust)
                    } else {
                        (num, src, 0)
                    };
                    if trapped {
                        // IDIV traps before the loop when the high half of the
                        // magnitude already reaches the divisor; otherwise it
                        // runs the loop and rejects the quotient after it.
                        let early = div == 0 || num >> bits >= div;
                        let d = if early {
                            24 + adjust
                        } else {
                            let (q, ns) = divide_steps(num, div, bits);
                            let base = if word { 159 } else { 95 };
                            base + adjust + i64::from(ns) + 2 * (q & 1) as i64
                        };
                        return Some((7, d as u32));
                    }
                    let (q, ns) = divide_steps(num, div, bits);
                    let base: i64 = match (word, reg == "7") {
                        (false, false) => 79,
                        (true, false) => 143,
                        (false, true) => 100,
                        (true, true) => 164,
                    };
                    (base + adjust + i64::from(ns) + 2 * (q & 1) as i64) as u32
                }
                _ => return None,
            }
        }
    };
    Some((1, d))
}

/// Build the execution-unit program for one recorded instruction. The first
/// queue read is left out: the previous instruction's end already made it.
pub fn program(log: &EuLog) -> (Vec<Op>, Shape) {
    let events = log.events();
    // Instruction bytes: prefixes, the opcode, then the rest.
    let fetched: Vec<u8> = events
        .iter()
        .filter_map(|e| match e {
            Event::Fetch(b) => Some(*b),
            _ => None,
        })
        .collect();
    let npre = fetched.iter().take_while(|b| PREFIXES.contains(b)).count();
    // No instruction bytes: an interrupt entry (NMI, INTR, single step). It is
    // timed like INT 3, the measured entry closest to it.
    let hardware = fetched.is_empty();
    let op = fetched.get(npre).copied().unwrap_or(0xCC);
    let modrm = has_modrm(op)
        .then(|| fetched.get(npre + 1).copied())
        .flatten();
    let stem = match modrm {
        Some(m) if group(op) => format!("{op:02X}.{}", (m >> 3) & 7),
        _ => format!("{op:02X}"),
    };
    let ea = modrm.map_or("-", ea_key).to_string();

    let mut slots: Vec<Slot> = Vec::with_capacity(events.len() + 2);
    let mut nfetch = 0;
    for e in events {
        slots.push(match *e {
            Event::Fetch(_) => {
                nfetch += 1;
                Slot::Fetch {
                    first: nfetch <= npre + 1,
                }
            }
            Event::Bus { kind, word } => Slot::Bus { kind, word },
        });
    }
    if log.jumped() {
        // Calls and interrupts flush before pushing the return offset;
        // IRET before popping the flags; everything else after its transfers.
        let last_bus = slots.iter().rposition(|s| matches!(s, Slot::Bus { .. }));
        // (A divide error or AAM by zero enters an interrupt the same way.)
        let before_last = hardware
            || matches!(
                op,
                0xCF | 0xE8 | 0x9A | 0xCC | 0xCD | 0xCE | 0xD4 | 0xF6 | 0xF7
            )
            || stem == "FF.2"
            || stem == "FF.3";
        match last_bus {
            Some(i) if before_last => slots.insert(i, Slot::Flush),
            _ => slots.push(Slot::Flush),
        }
    }
    slots.push(Slot::End);
    let signature: Vec<&str> = slots.iter().map(|s| slot_name(*s)).collect();
    let signature = signature.join(" ");

    let tab = table();
    let key = (stem.clone(), ea.clone(), signature.clone());
    let (delays, measured) = match tab.rows.get(&key) {
        Some(d) => (d.clone(), true),
        None => match periodic(tab, &stem, &ea, op, &slots) {
            Some(d) => (d, true),
            None => (nearest(tab, &stem, &ea, &slots), false),
        },
    };
    let mut delays = delays;
    let mut measured = measured;
    if let (Some(&count), true) = (log.operands.first(), matches!(op, 0xD2 | 0xD3)) {
        // Shift by CL: the EU loops four clocks per count, all eight bits of
        // CL (fitted: register form 7 + 4n before the next instruction, memory
        // form 8 + 4n before the write-back).
        let slot = if modrm.is_some_and(|m| m >> 6 == 3) {
            slots.len() - 1
        } else {
            slots
                .iter()
                .position(|s| {
                    matches!(
                        s,
                        Slot::Bus {
                            kind: BusKind::MemWrite,
                            ..
                        }
                    )
                })
                .unwrap_or(slots.len() - 1)
        };
        let base = if slot == slots.len() - 1 { 7 } else { 8 };
        delays.resize(slots.len(), 0);
        delays[slot] = base + 4 * count;
        measured = true;
    } else if let Some((back, d)) = eu_work(&stem, &log.operands, log.jumped()) {
        // The work comes after any operand read: it sets the delay before the
        // next instruction's first byte, or, for a divide error, before the
        // interrupt's vector read (seven slots from the end).
        delays.resize(slots.len(), 0);
        if let Some(i) = slots.len().checked_sub(back) {
            delays[i] = d;
            measured = true;
        }
    }
    let rule = tab.flush.get(&stem).copied().unwrap_or(FlushRule {
        at: SuspendAt::Flush,
        hold: false,
        delay: 0,
        n: 1,
    });

    // Where the suspension goes.
    let flush_at = slots.iter().position(|s| *s == Slot::Flush);
    let mut post_sus = None;
    let mut pre_sus = None;
    if let Some(fi) = flush_at {
        let nth_bus = |k: usize| {
            slots
                .iter()
                .enumerate()
                .filter(|(_, s)| matches!(s, Slot::Bus { .. }))
                .nth(k)
                .map(|(i, _)| i)
                .filter(|&i| i < fi)
        };
        match rule.at {
            SuspendAt::LastFetch => {
                post_sus = slots[..fi]
                    .iter()
                    .rposition(|s| matches!(s, Slot::Fetch { .. }));
            }
            SuspendAt::After(k) => post_sus = nth_bus(k),
            SuspendAt::Before(k) => pre_sus = nth_bus(k),
            SuspendAt::Flush => {}
        }
    }

    let mut ops = Vec::with_capacity(slots.len() * 2);
    for (i, s) in slots.iter().enumerate() {
        let d = delays.get(i).copied().unwrap_or(0);
        if i > 0 && d > 0 {
            ops.push(Op::Delay(d));
        }
        if pre_sus == Some(i) {
            ops.push(Op::Suspend { hold: rule.hold });
        }
        match *s {
            Slot::Fetch { first } if i > 0 => ops.push(Op::Fetch { first }),
            Slot::Fetch { .. } => {}
            Slot::Bus { kind, word } => ops.push(Op::Bus { kind, word }),
            Slot::Flush => ops.push(Op::Flush(rule.n)),
            Slot::End => {}
        }
        if post_sus == Some(i) {
            if rule.delay > 0 {
                ops.push(Op::Delay(rule.delay));
            }
            ops.push(Op::Suspend { hold: rule.hold });
        }
    }
    (
        ops,
        Shape {
            stem,
            ea,
            signature,
            measured,
        },
    )
}

/// Delays for a signature the corpus never showed: take the measured row of
/// the same instruction whose slots agree on the most leading positions, then
/// repeat its delays for the extra slots of the same kind.
/// A repeated string instruction with more iterations than any measured
/// row: the traces show a fixed delay pattern per iteration, so take the
/// measured row with the most iterations up to `n` and repeat its last
/// iteration's delays (the first iteration and the exit differ, and stay).
fn periodic(tab: &Table, stem: &str, ea: &str, op: u8, slots: &[Slot]) -> Option<Vec<u32>> {
    // Transfers per iteration: MOVS and CMPS two, STOS, LODS and SCAS one.
    let unit = match op {
        0xA4..=0xA7 => 2,
        0xAA..=0xAF => 1,
        _ => return None,
    };
    let names: Vec<&str> = slots.iter().map(|s| slot_name(*s)).collect();
    let head = names
        .iter()
        .take_while(|n| matches!(**n, "F" | "S"))
        .count();
    let body = names.len().checked_sub(head + 1)?;
    if body % unit != 0 || names.last() != Some(&"N") || body / unit < 3 {
        return None;
    }
    let n = body / unit;
    if names[head..head + body]
        .iter()
        .any(|s| matches!(*s, "F" | "S" | "E"))
    {
        return None;
    }
    for k in (2..n).rev() {
        let mut sig: Vec<&str> = names[..head + unit * k].to_vec();
        sig.push("N");
        let key = (stem.to_string(), ea.to_string(), sig.join(" "));
        if let Some(row) = tab.rows.get(&key) {
            let last = head + unit * (k - 1);
            let mut out = row[..last].to_vec();
            for _ in 0..n - k + 1 {
                out.extend_from_slice(&row[last..last + unit]);
            }
            out.push(row[last + unit]);
            return Some(out);
        }
    }
    None
}

fn nearest(tab: &Table, stem: &str, ea: &str, slots: &[Slot]) -> Vec<u32> {
    let names: Vec<&str> = slots.iter().map(|s| slot_name(*s)).collect();
    let Some(rows) = tab.by_stem.get(stem) else {
        return vec![0; slots.len()];
    };
    let score = |(row_ea, sig, _): &(String, String, Vec<u32>)| {
        let r: Vec<&str> = sig.split(' ').collect();
        let common = r.iter().zip(&names).take_while(|(a, b)| a == b).count();
        (
            usize::from(row_ea == ea),
            common,
            usize::MAX - r.len().abs_diff(names.len()),
        )
    };
    let best = rows.iter().max_by_key(|r| score(r)).expect("non-empty");
    let row: Vec<&str> = best.1.split(' ').collect();
    let mut out = Vec::with_capacity(names.len());
    for (i, n) in names.iter().enumerate() {
        // The last delay measured for a slot of the same name, up to here.
        let pick = if row.get(i) == Some(n) {
            best.2.get(i).copied()
        } else {
            row.iter()
                .zip(&best.2)
                .filter(|(r, _)| *r == n)
                .map(|(_, d)| *d)
                .next_back()
        };
        out.push(pick.unwrap_or(0));
    }
    out
}

/// Clock-accurate timing for a stream of instructions.
#[derive(Clone, Debug, Default)]
pub struct Timing {
    pub biu: Biu,
    started: bool,
    /// Programs already built, by instruction shape (see [`shape_key`]).
    cache: HashMap<Vec<u8>, (Vec<Op>, bool)>,
    key: Vec<u8>,
}

/// Everything [`program`] looks at, packed: the prefix count, opcode, ModRM,
/// whether control was transferred, and the kind of every event.
fn shape_key(log: &EuLog, key: &mut Vec<u8>) {
    key.clear();
    key.push(u8::from(log.jumped()));
    key.push(log.operands.len() as u8);
    for v in &log.operands {
        key.extend(v.to_le_bytes());
    }
    let mut fetches = 0usize;
    let mut npre = 0usize;
    for e in log.events() {
        match *e {
            Event::Fetch(b) => {
                // Prefixes, the opcode and the ModRM byte decide the shape.
                if fetches == npre && PREFIXES.contains(&b) {
                    npre += 1;
                    key.push(0xFF); // prefix marker
                    key.push(b);
                } else if fetches <= npre + 1 {
                    key.push(0xFE);
                    key.push(b);
                } else {
                    key.push(0xFD);
                }
                fetches += 1;
            }
            Event::Bus { kind, word } => key.push(kind as u8 * 2 + u8::from(word)),
        }
    }
}

impl Timing {
    pub fn new(biu: Biu) -> Self {
        Self {
            biu,
            ..Self::default()
        }
    }

    /// Clocks the recorded instruction took, from its first byte's read to the
    /// next instruction's, and its shape.
    pub fn run(&mut self, log: &EuLog) -> (u64, Shape) {
        if !self.started {
            self.biu.begin();
            self.started = true;
        }
        let (ops, shape) = program(log);
        (self.biu.execute(&ops), shape)
    }

    /// Clocks the recorded instruction took (the machine's fast path: built
    /// programs are reused). Returns whether the delays were measured.
    pub fn clocks(&mut self, log: &EuLog) -> (u64, bool) {
        if !self.started {
            self.biu.begin();
            self.started = true;
        }
        shape_key(log, &mut self.key);
        if !self.cache.contains_key(&self.key) {
            // Repeated string instructions make a new shape per count: bound the cache.
            if self.cache.len() >= 1 << 16 {
                self.cache.clear();
            }
            let (ops, shape) = program(log);
            self.cache.insert(self.key.clone(), (ops, shape.measured));
        }
        let (ops, measured) = &self.cache[&self.key];
        (self.biu.execute(ops), *measured)
    }
}
