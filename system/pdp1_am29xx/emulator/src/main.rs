use std::{
    env, fs,
    io::{self, Write},
    process::ExitCode,
};
use system_emulator::{fiodec, tape, Emulator, Machine, Stop};

const USAGE: &str = "\
Usage: pdp1_am29xx-emulator <tape.rim> <input_transcript.txt>
         READ IN the tape, replay the transcript (typed / printed ASCII) and
         print the observed output in oracle transcript format.
       pdp1_am29xx-emulator run [options]
         --rim FILE     READ IN this tape (its RIM section; the rest stays in
                        the reader)
         --hex FILE     deposit an image of `address word` octal lines
         --tape FILE    put this tape in the reader (after --rim's tail)
         --start ADDR   start address, octal (default: the RIM jmp, else 0)
         --stop-pc ADDR stop before fetching at ADDR, octal
         --max N        instruction budget (default 10000000)
         --mem K        core size in K words, 4..64 (default 4)
         --tw OCT --ss OCT    test word and sense switches
         --kbd TEXT     type ASCII text (one code every --kbd-gap N instructions)
         --trace FILE   pc ir ac io ov pf (octal) at each instruction start
         --dpy FILE     Type 30 points: x y pulse (decimal) per plot
         --tty FILE     typewriter FIO-DEC codes, one byte each
         --ptp FILE     punched frames
         --memout FILE  core, one octal word per line
       Exit status is 0 on halt or stop-pc, 1 otherwise.";

fn octal(s: &str) -> Result<u32, String> {
    u32::from_str_radix(s, 8).map_err(|_| format!("{s:?} is not octal"))
}

fn run_cmd(args: &[String]) -> Result<bool, String> {
    let mut opt = std::collections::HashMap::new();
    let mut it = args.iter();
    while let Some(k) = it.next() {
        let v = it.next().ok_or(format!("{k} needs a value"))?;
        opt.insert(k.as_str(), v.clone());
    }
    let words = opt
        .get("--mem")
        .map_or(Ok(4), |v| v.parse::<usize>().map_err(|e| e.to_string()))?;
    if !(1..=16).contains(&(words / 4)) || !words.is_multiple_of(4) {
        return Err("--mem must be 4, 8, ... 64".into());
    }
    let mut machine = Machine::new(words * 1024);
    let mm = &mut machine;
    let mut reader = Vec::new();
    let mut start = 0;
    if let Some(f) = opt.get("--rim") {
        let t = fs::read(f).map_err(|e| format!("{f}: {e}"))?;
        mm.load_tape(&t);
        mm.read_in(0)?;
        start = mm.pc;
        reader = t[t.len() - mm.tape_left()..].to_vec();
    }
    if let Some(f) = opt.get("--hex") {
        let text = fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?;
        for (a, w) in tape::parse_hex(&text)? {
            if let Some(x) = mm.mem.get_mut(a as usize) {
                *x = w;
            }
        }
    }
    if let Some(f) = opt.get("--tape") {
        reader.extend(fs::read(f).map_err(|e| format!("{f}: {e}"))?);
    }
    mm.load_tape(&reader);
    mm.pc = opt.get("--start").map_or(Ok(start), |v| octal(v))?;
    mm.tw = opt.get("--tw").map_or(Ok(0), |v| octal(v))?;
    mm.ss = opt.get("--ss").map_or(Ok(0), |v| octal(v))? as u8;
    if let Some(g) = opt.get("--kbd-gap") {
        mm.key_gap = g.parse().map_err(|_| "--kbd-gap must be a number")?;
    }
    if let Some(t) = opt.get("--kbd") {
        let codes = fiodec::Keyboard::new().text(t.as_bytes());
        mm.type_codes(&codes);
    }
    if opt.contains_key("--trace") {
        mm.trace = Some(Vec::new());
    }
    let max = opt.get("--max").map_or(Ok(10_000_000), |v| {
        v.parse::<u64>().map_err(|e| e.to_string())
    })?;
    let stop_pc = opt.get("--stop-pc").map(|v| octal(v)).transpose()?;
    let stop = mm.run(max, stop_pc);
    let w = |f: &String, data: &[u8]| fs::write(f, data).map_err(|e| format!("{f}: {e}"));
    if let Some(f) = opt.get("--trace") {
        let mut s = String::new();
        for r in mm.trace.as_ref().unwrap() {
            s += &format!(
                "{:04o} {:06o} {:06o} {:06o} {} {:02o}\n",
                r.pc, r.ir, r.ac, r.io, r.ov as u8, r.pf
            );
        }
        w(f, s.as_bytes())?;
    }
    if let Some(f) = opt.get("--dpy") {
        let s: String = mm
            .points
            .iter()
            .map(|p| format!("{} {} {}\n", p.x, p.y, p.pulse))
            .collect();
        w(f, s.as_bytes())?;
    }
    if let Some(f) = opt.get("--tty") {
        w(f, &mm.typed)?;
    }
    if let Some(f) = opt.get("--ptp") {
        w(f, &mm.punched)?;
    }
    if let Some(f) = opt.get("--memout") {
        let s: String = mm.mem.iter().map(|v| format!("{v:06o}\n")).collect();
        w(f, s.as_bytes())?;
    }
    println!(
        "stop {:?} pc {:o} ac {:06o} io {:06o} ov {} instructions {} points {}",
        stop,
        mm.pc,
        mm.ac,
        mm.io,
        mm.ov as u8,
        mm.icount,
        mm.points.len()
    );
    Ok(matches!(stop, Stop::Halt | Stop::StopPc))
}

fn run() -> Result<bool, String> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() == 1 && (args[0] == "--help" || args[0] == "-h") {
        println!("{USAGE}");
        return Ok(true);
    }
    if args.first().is_some_and(|a| a == "run") {
        return run_cmd(&args[1..]);
    }
    if args.len() != 2 {
        return Err(USAGE.into());
    }
    let image = fs::read(&args[0]).map_err(|e| format!("image: {e}"))?;
    let transcript = fs::read_to_string(&args[1]).map_err(|e| format!("transcript: {e}"))?;
    let observed = Emulator::new(&image)?.replay(&transcript)?;
    io::stdout()
        .lock()
        .write_all(observed.as_bytes())
        .map_err(|e| e.to_string())?;
    Ok(true)
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("pdp1_am29xx-emulator: {e}");
            ExitCode::FAILURE
        }
    }
}
