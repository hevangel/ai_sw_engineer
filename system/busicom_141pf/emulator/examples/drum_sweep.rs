//! Drum-phase sweep: replay one example with the first key delayed by every
//! machine-cycle offset in [from, to) and require the printed tape and lamps
//! to equal the committed oracle block for that example at every offset.
//!
//!   cargo run --release --example drum_sweep -- IMAGE SCHEDULE ORACLE_TRACE \
//!       --example ID [--ram N] [--from A] [--to B] [--stride S] [--jobs J]
//!
//! Default range is one drum revolution: 0..26*1481 = 0..38506 cycles.
//! Prints one summary line plus up to 10 failing offsets; exit 1 on failure.
use busicom_emulator::Emulator;
use std::{env, fs, process::ExitCode, thread};

fn block(text: &str, id: &str) -> Vec<String> {
    let start = format!("#EXAMPLE {id}");
    text.lines()
        .map(str::trim)
        .skip_while(|l| *l != start)
        .enumerate()
        .take_while(|(i, l)| *i == 0 || !l.starts_with("#EXAMPLE "))
        .map(|(_, l)| l.to_owned())
        .filter(|l| !l.is_empty() && !l.starts_with("# "))
        .collect()
}

fn run() -> Result<bool, String> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() < 3 {
        return Err("usage: drum_sweep IMAGE SCHEDULE ORACLE --example ID [--ram N] [--from A] [--to B] [--stride S] [--jobs J]".into());
    }
    let opt = |name: &str, default: usize| -> Result<usize, String> {
        match args.iter().position(|a| a == name) {
            Some(i) => args
                .get(i + 1)
                .and_then(|v| v.parse().ok())
                .ok_or(format!("{name} needs a number")),
            None => Ok(default),
        }
    };
    let id = args
        .iter()
        .position(|a| a == "--example")
        .and_then(|i| args.get(i + 1))
        .ok_or("--example ID is required")?
        .clone();
    let ram = opt("--ram", 2)? as u8;
    let (from, to, stride) = (
        opt("--from", 0)?,
        opt("--to", 26 * 1481)?,
        opt("--stride", 1)?.max(1),
    );
    let jobs = opt(
        "--jobs",
        thread::available_parallelism().map_or(1, |n| n.get()),
    )?
    .max(1);

    let image = fs::read(&args[0]).map_err(|e| format!("image: {e}"))?;
    let schedule = block(
        &fs::read_to_string(&args[1]).map_err(|e| format!("schedule: {e}"))?,
        &id,
    );
    let oracle = block(
        &fs::read_to_string(&args[2]).map_err(|e| format!("oracle: {e}"))?,
        &id,
    );
    if schedule.len() < 2 || oracle.is_empty() {
        return Err(format!("example {id} not found in schedule or oracle"));
    }
    // Head = marker + settle event; the delay goes between it and the first key.
    let head = format!("{}\n{}\n", schedule[0], schedule[1]);
    let tail = schedule[2..].join("\n") + "\n";
    let settle: Vec<u8> = schedule[1]
        .split_whitespace()
        .take(2)
        .filter_map(|f| f.parse().ok())
        .collect();
    let (precision, rounding) = (settle[0], settle[1]);

    let offsets: Vec<usize> = (from..to).step_by(stride).collect();
    let failures: Vec<(usize, String)> = thread::scope(|s| {
        let handles: Vec<_> = (0..jobs)
            .map(|j| {
                let (offsets, image, head, tail, oracle) =
                    (&offsets, &image, &head, &tail, &oracle);
                s.spawn(move || {
                    let mut bad = Vec::new();
                    let mut emu = Emulator::with_ram(image, ram).expect("image");
                    for &k in offsets.iter().skip(j).step_by(jobs) {
                        let mut out = emu.replay(head).expect("head");
                        for row in emu.idle(precision, rounding, k).expect("idle") {
                            out.push_str(&row);
                            out.push('\n');
                        }
                        out.push_str(&emu.replay(tail).expect("tail"));
                        let got: Vec<&str> = out.lines().collect();
                        if got != oracle.iter().map(String::as_str).collect::<Vec<_>>() {
                            let i = got
                                .iter()
                                .zip(oracle.iter())
                                .position(|(a, b)| a != b)
                                .unwrap_or(got.len().min(oracle.len()));
                            bad.push((
                                k,
                                format!("line {i}: got {:?} want {:?}", got.get(i), oracle.get(i)),
                            ));
                        }
                    }
                    bad
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("worker"))
            .collect()
    });
    let mut failures = failures;
    failures.sort();
    println!(
        "SWEEP {id} ram={ram} offsets={} from={from} to={to} stride={stride}: pass={} fail={}",
        offsets.len(),
        offsets.len() - failures.len(),
        failures.len()
    );
    for (k, why) in failures.iter().take(10) {
        println!("FAIL offset={k} {why}");
    }
    Ok(failures.is_empty())
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("drum_sweep: {e}");
            ExitCode::from(2)
        }
    }
}
