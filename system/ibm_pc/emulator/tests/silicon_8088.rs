//! Run the CPU core on the SingleStepTests/8088 V2 vectors, captured from a
//! physical NMOS 8088 (AMD D8088, 1982) by Daniel Balsom with Arduino8088
//! and MartyPC. The 5150 has an 8088, so this is the corpus of the chip the
//! machine actually carries; `silicon_vectors.rs` runs the 80C86 corpus.
//!
//! The vectors are not part of this repository (about 900 MB, MIT licence).
//! `scripts/fetch_8088_vectors.py DIR` downloads them at the pinned commit and
//! checks every SHA-256 against `oracle/silicon_8088_v2.sha256`; then
//! `export I8088_VECTORS=DIR`. See `plans/testplan.md`.
//!
//! Two results per vector:
//!
//! - **State** (asserted): registers, written memory and the bus-ordered
//!   memory/I/O writes after one instruction must equal the chip's. Undefined
//!   flags are masked with the corpus's own `flags-mask`. The selection is the
//!   one `silicon_vectors.rs` uses: encodings the corpus marks other than
//!   `normal` are run as "extended" and reported separately.
//! - **Clocks** (reported, not asserted): the chip's clock count for the
//!   instruction (the length of its cycle trace, from the queue's First Byte
//!   to the next instruction's First Byte) against the clocks the board
//!   charges, `4 * bus bytes + 2` (ASSUMPTION spec E-A2). This measures the
//!   timing approximation; it is not a pass/fail gate.
//!
//! Run: `cargo test --release --test silicon_8088 -- --ignored --nocapture`
//! Filters: `I8088_OPS=00,01,F6` (hex opcode files), `I8088_SHOW=n` (failures shown).

use flate2::read::GzDecoder;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io::Read;
use std::path::PathBuf;
use system_emulator::cpu::{Bus, Cpu, Step};

#[derive(Deserialize)]
struct State {
    regs: HashMap<String, u16>,
    ram: Vec<(u32, u8)>,
    #[serde(default)]
    queue: Vec<u8>,
}

/// One clock of the trace: pins (bit 0 = ALE), multiplexed bus, segment,
/// memory status, I/O status, BHE, data bus, bus status, T-state, queue
/// operation, queue byte.
type Cycle = (
    u8,
    u32,
    String,
    String,
    String,
    u8,
    u32,
    String,
    String,
    String,
    u8,
);

#[derive(Deserialize)]
struct Case {
    name: String,
    bytes: Vec<u8>,
    initial: State,
    #[serde(rename = "final")]
    fin: State,
    cycles: Vec<Cycle>,
    idx: u32,
}

struct TestBus {
    ram: HashMap<u32, u8>,
    writes: Vec<(u32, u8)>,
    io_reads: VecDeque<u8>,
    unlisted_reads: u32,
    /// Bytes moved on the bus, counted the way `Board` counts them.
    bus_bytes: u64,
}

impl Bus for TestBus {
    fn read(&mut self, addr: u32) -> u8 {
        self.bus_bytes += 1;
        match self.ram.get(&addr) {
            Some(v) => *v,
            None => {
                self.unlisted_reads += 1;
                0
            }
        }
    }
    fn write(&mut self, addr: u32, value: u8) {
        self.bus_bytes += 1;
        self.ram.insert(addr, value);
        self.writes.push((addr, value));
    }
    fn port_in(&mut self, _port: u16) -> u8 {
        self.bus_bytes += 1;
        self.io_reads.pop_front().unwrap_or(0)
    }
    fn port_out(&mut self, port: u16, value: u8) {
        self.bus_bytes += 1;
        self.writes.push(((1 << 20) | u32::from(port), value));
    }
}

fn vector_dir() -> Option<PathBuf> {
    std::env::var_os("I8088_VECTORS")
        .map(PathBuf::from)
        .filter(|p| p.join("metadata.json").exists())
}

/// Memory and I/O writes in bus order, and the bytes the chip read from I/O.
/// The 8088 moves one byte per bus cycle: the address is latched on ALE and
/// the data is on the bus in T3.
fn expected_bus(cycles: &[Cycle]) -> (Vec<(u32, u8)>, VecDeque<u8>) {
    let (mut writes, mut reads) = (Vec::new(), VecDeque::new());
    let mut address = None;
    for c in cycles {
        if c.0 & 1 != 0 {
            address = Some(c.1);
        }
        if c.8 != "T3" {
            continue;
        }
        let mem_write = c.3.as_bytes()[1] == b'A';
        let io_write = c.4.as_bytes()[1] == b'A';
        let io_read = c.4.as_bytes()[0] == b'R';
        if !(mem_write || io_write || io_read) {
            continue;
        }
        let a = address.expect("bus data without address");
        let v = (c.6 & 255) as u8;
        if io_read {
            reads.push_back(v);
        } else if io_write {
            writes.push(((1 << 20) | (a & 0xFFFF), v));
        } else {
            writes.push((a, v));
        }
    }
    (writes, reads)
}

enum Class {
    Accepted(u16),
    Extended(u16),
    Excluded(&'static str),
}

const PREFIXES: [u8; 7] = [0x26, 0x2e, 0x36, 0x3e, 0xf0, 0xf2, 0xf3];

fn classify(case: &Case, meta: &Value) -> (Class, usize) {
    let code = &case.bytes;
    let mut pos = 0;
    while pos < code.len() && PREFIXES.contains(&code[pos]) {
        pos += 1;
    }
    if pos == code.len() {
        return (Class::Excluded("prefix without opcode"), pos);
    }
    let op = code[pos];
    let mut info = meta["opcodes"][format!("{op:02X}")].clone();
    if let Some(reg) = info.get("reg").cloned() {
        let field = ((code.get(pos + 1).copied().unwrap_or(0) >> 3) & 7).to_string();
        if let (Some(base), Some(extra)) = (info.as_object_mut(), reg[&field].as_object()) {
            for (k, v) in extra {
                base.insert(k.clone(), v.clone());
            }
        }
    }
    let status = info["status"].as_str().unwrap_or("").to_string();
    let modrm = code.get(pos + 1).copied().unwrap_or(0);
    let mut mask = info["flags-mask"].as_u64().unwrap_or(65535) as u16;
    let initial = &case.initial.regs;
    if matches!(op, 0xd2 | 0xd3) {
        let cl = initial["cx"] & 255;
        mask = if cl == 0 {
            65535
        } else if cl == 1 {
            mask | 0x800
        } else {
            mask
        };
    }
    let normal = status == "normal" || status == "fpu";
    let reason = if !normal {
        Some("upstream non-normal encoding")
    } else if matches!(op, 0x8c | 0x8e)
        && (((modrm >> 3) & 7) > 3 || op == 0x8e && (modrm >> 3) & 7 == 1)
    {
        Some("undocumented segment-register field")
    } else if matches!(op, 0x8d | 0xc4 | 0xc5) && modrm >> 6 == 3 {
        Some("invalid far-pointer/LEA register form")
    } else if matches!(op, 0xc6 | 0xc7) && (modrm >> 3) & 7 != 0 {
        Some("undocumented immediate MOV extension")
    } else {
        None
    };
    let ram: HashMap<u32, u8> = case.initial.ram.iter().copied().collect();
    let fetchable = code.iter().enumerate().all(|(i, v)| {
        let a = ((u32::from(initial["cs"]) << 4)
            + ((u32::from(initial["ip"]) + i as u32) & 0xFFFF))
            & 0xF_FFFF;
        ram.get(&a) == Some(v)
    });
    match reason {
        _ if !fetchable => (
            Class::Excluded("instruction bytes not in fetchable RAM"),
            pos,
        ),
        None => (Class::Accepted(mask), pos),
        Some("upstream non-normal encoding") => (Class::Extended(mask), pos),
        Some(r) => (Class::Excluded(r), pos),
    }
}

/// Run one case. Returns the clocks the board would charge, or a description
/// of the first state mismatch.
fn run_case(case: &Case, mask: u16, op: u8, modrm: u8) -> Result<u64, String> {
    let mut cpu = Cpu::new();
    let init = &case.initial.regs;
    cpu.r = [
        init["ax"], init["cx"], init["dx"], init["bx"], init["sp"], init["bp"], init["si"],
        init["di"],
    ];
    cpu.s = [init["es"], init["cs"], init["ss"], init["ds"]];
    cpu.ip = init["ip"];
    cpu.set_flags(init["flags"]);
    let (exp_writes, io_reads) = expected_bus(&case.cycles);
    let mut bus = TestBus {
        ram: case.initial.ram.iter().copied().collect(),
        writes: Vec::new(),
        io_reads,
        unlisted_reads: 0,
        bus_bytes: 0,
    };
    let step = cpu.step(&mut bus);
    if let Step::Undefined(o) = step {
        return Err(format!("undefined opcode {o:02X}"));
    }

    // Flag bytes pushed by a divide error or AAM trap carry undefined flags.
    let mut byte_masks: HashMap<u32, u8> = HashMap::new();
    let fin_sp = case.fin.regs.get("sp").copied().unwrap_or(init["sp"]);
    if (op == 0xd4 || matches!(op, 0xf6 | 0xf7) && (modrm >> 3) & 7 >= 6)
        && fin_sp == init["sp"].wrapping_sub(6)
    {
        for i in 0..2u32 {
            let a = ((u32::from(init["ss"]) << 4)
                + ((u32::from(init["sp"]).wrapping_sub(2) + i) & 0xFFFF))
                & 0xF_FFFF;
            byte_masks.insert(a, ((mask >> (8 * i)) & 255) as u8);
        }
    }

    let expect = |name: &str| case.fin.regs.get(name).copied().unwrap_or(init[name]);
    let got: [(&str, u16); 14] = [
        ("ax", cpu.r[0]),
        ("cx", cpu.r[1]),
        ("dx", cpu.r[2]),
        ("bx", cpu.r[3]),
        ("sp", cpu.r[4]),
        ("bp", cpu.r[5]),
        ("si", cpu.r[6]),
        ("di", cpu.r[7]),
        ("es", cpu.s[0]),
        ("cs", cpu.s[1]),
        ("ss", cpu.s[2]),
        ("ds", cpu.s[3]),
        ("ip", cpu.ip),
        ("flags", cpu.flags()),
    ];
    for (name, value) in got {
        let want = expect(name);
        let m = if name == "flags" { mask } else { 0xFFFF };
        if (value ^ want) & m != 0 {
            return Err(format!(
                "{name}: got {value:04X} want {want:04X} (mask {m:04X})"
            ));
        }
    }
    for &(addr, want) in &case.fin.ram {
        let got = bus.ram.get(&addr).copied().unwrap_or(0);
        let m = byte_masks.get(&addr).copied().unwrap_or(0xFF);
        if (got ^ want) & m != 0 {
            return Err(format!("ram[{addr:05X}]: got {got:02X} want {want:02X}"));
        }
    }
    if bus.writes.len() != exp_writes.len() {
        return Err(format!(
            "{} writes, expected {}: got {:?} want {:?}",
            bus.writes.len(),
            exp_writes.len(),
            bus.writes,
            exp_writes
        ));
    }
    for (i, (g, w)) in bus.writes.iter().zip(&exp_writes).enumerate() {
        let m = byte_masks.get(&g.0).copied().unwrap_or(0xFF);
        if g.0 != w.0 || (g.1 ^ w.1) & m != 0 {
            return Err(format!(
                "write #{i}: got {:05X}={:02X} want {:05X}={:02X}",
                g.0, g.1, w.0, w.1
            ));
        }
    }
    if bus.unlisted_reads != 0 {
        return Err(format!(
            "{} reads outside the listed RAM",
            bus.unlisted_reads
        ));
    }
    Ok(4 * bus.bus_bytes + 2)
}

/// Clock statistics for one group of vectors.
#[derive(Default)]
struct Clocks {
    n: u64,
    chip: u64,
    model: u64,
    abs_err: u64,
    exact: u64,
    within2: u64,
}

impl Clocks {
    fn add(&mut self, chip: u64, model: u64) {
        let e = chip.abs_diff(model);
        self.n += 1;
        self.chip += chip;
        self.model += model;
        self.abs_err += e;
        self.exact += u64::from(e == 0);
        self.within2 += u64::from(e <= 2);
    }
    fn line(&self) -> String {
        let n = self.n.max(1) as f64;
        format!(
            "n={} chip mean {:.1} model mean {:.1} mean |err| {:.1} exact {:.1}% within 2 {:.1}%",
            self.n,
            self.chip as f64 / n,
            self.model as f64 / n,
            self.abs_err as f64 / n,
            100.0 * self.exact as f64 / n,
            100.0 * self.within2 as f64 / n
        )
    }
}

#[test]
#[ignore = "needs the SingleStepTests/8088 V2 corpus (see module docs)"]
fn physical_8088_vectors() {
    let Some(dir) = vector_dir() else {
        panic!("8088 vector corpus not found: set I8088_VECTORS (scripts/fetch_8088_vectors.py)");
    };
    let meta: Value =
        serde_json::from_slice(&std::fs::read(dir.join("metadata.json")).unwrap()).unwrap();
    let only: Option<Vec<String>> = std::env::var("I8088_OPS")
        .ok()
        .map(|s| s.split(',').map(|x| x.trim().to_uppercase()).collect());
    let show: usize = std::env::var("I8088_SHOW")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3);

    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.to_string_lossy().ends_with(".json.gz"))
        .collect();
    files.sort();

    let (mut acc_pass, mut acc_fail, mut ext_pass, mut ext_fail) = (0u64, 0u64, 0u64, 0u64);
    let mut excluded: BTreeMap<&str, u64> = BTreeMap::new();
    let mut per_file: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    let mut shown: HashMap<String, usize> = HashMap::new();
    let (mut cold, mut warm) = (Clocks::default(), Clocks::default());
    let mut clocks_per_file: BTreeMap<String, Clocks> = BTreeMap::new();

    for path in files {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let stem = name.trim_end_matches(".json.gz").to_uppercase();
        if let Some(only) = &only {
            if !only.contains(&stem) && !only.contains(&stem[..2].to_string()) {
                continue;
            }
        }
        let mut text = Vec::new();
        GzDecoder::new(std::fs::File::open(&path).unwrap())
            .read_to_end(&mut text)
            .unwrap();
        let cases: Vec<Case> = serde_json::from_slice(&text).unwrap();
        for case in &cases {
            let (class, pos) = classify(case, &meta);
            let (mask, accepted) = match class {
                Class::Accepted(m) => (m, true),
                Class::Extended(m) => (m, false),
                Class::Excluded(r) => {
                    *excluded.entry(r).or_default() += 1;
                    continue;
                }
            };
            let op = case.bytes[pos];
            let modrm = case.bytes.get(pos + 1).copied().unwrap_or(0);
            let result = run_case(case, mask, op, modrm);
            let key = format!("{}{}", stem, if accepted { "" } else { "*" });
            let entry = per_file.entry(key.clone()).or_default();
            match (&result, accepted) {
                (Ok(_), true) => acc_pass += 1,
                (Ok(_), false) => ext_pass += 1,
                (Err(_), true) => acc_fail += 1,
                (Err(_), false) => ext_fail += 1,
            }
            match &result {
                Ok(model) => {
                    entry.0 += 1;
                    if accepted {
                        let chip = case.cycles.len() as u64;
                        let prefetched = !case.initial.queue.is_empty();
                        if prefetched { &mut warm } else { &mut cold }.add(chip, *model);
                        clocks_per_file
                            .entry(stem.clone())
                            .or_default()
                            .add(chip, *model);
                    }
                }
                Err(e) => {
                    entry.1 += 1;
                    let n = shown.entry(key).or_default();
                    if *n < show {
                        *n += 1;
                        println!(
                            "FAIL {}:{} {} bytes={:02X?}: {e}",
                            stem, case.idx, case.name, case.bytes
                        );
                    }
                }
            }
        }
    }

    println!("\nper-file failures ('*' = extended, encodings the corpus marks other than normal):");
    for (k, (p, f)) in &per_file {
        if *f != 0 {
            println!("  {k}: {f} fail / {} total", p + f);
        }
    }
    println!("\nclocks per file, accepted vectors that pass (chip vs 4*bus bytes+2):");
    for (k, c) in &clocks_per_file {
        println!("  {k:>5}: {}", c.line());
    }
    let mut all = Clocks::default();
    for c in [&cold, &warm] {
        all.n += c.n;
        all.chip += c.chip;
        all.model += c.model;
        all.abs_err += c.abs_err;
        all.exact += c.exact;
        all.within2 += c.within2;
    }
    println!("clocks, empty queue at start: {}", cold.line());
    println!("clocks, full queue at start:  {}", warm.line());
    println!("clocks, all:                  {}", all.line());
    println!("excluded: {excluded:?}");
    println!("accepted: {acc_pass} pass, {acc_fail} fail");
    println!("extended (undocumented/alias/undefined encodings): {ext_pass} pass, {ext_fail} fail");
    assert_eq!(acc_fail, 0, "{acc_fail} accepted vectors failed");
}
