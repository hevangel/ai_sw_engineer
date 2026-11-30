# Busicom 141-PF emulator: completion plan (issue #23)

Written 2026-11-29 after PR #302 (merged `ce69d2d`) for a smaller model
(Sonnet or Haiku) to finish the issue. Every task has exact files, the code to
write where it is new, one command that checks it, and a stop rule. Read this
file and the files a task names; do not explore the repository.

## Where things stand

Measured in a Linux sandbox (8 cores, cargo 1.92) on `ce69d2d`:

| Check | Result |
| --- | --- |
| `cargo test --release` (emulator) | pass: 5 debug tests, 3 replay tests, 3 ignored (ROM-gated) |
| 42 manual examples, original ROM, release CLI, `compare.sh` | PASS 42/42, 846 lines, 14 s |
| 1000-program random corpus, original ROM, 8 shards in parallel, `compare_oracle.py` | PASS 1000/1000, 82 s wall (754-817 s single process in the record) |
| Drum-phase sweep prototype (below), example 4-2, original ROM, stride 997 | 39/39 offsets pass, 1.7 s |
| `run_image.sh primary` (RTL) | **broken**: ai_hw_engineer moved the chips to `design/intel_mcs4/`; the script checks `design/intel_4004` and exits. A one-line fix is in task T3. Verilation after the fix was started but not finished here, so the RTL run is unverified |

Acceptance items of #23 and what is left:

| # | Item | State | Remaining work |
| --- | --- | --- | --- |
| 1 | Inventory | done (`spec/inventory.md`) | tick the box |
| 2 | Machine contract | done, one stale sentence | T5 (doc fix) |
| 3 | Rust models + whole machine | done for stock and xl RAM | none; ROM banking stays unsupported (frozen design, `platform/memory_map.md`) |
| 4 | Host executable, debugger, headless, display/input | done except a display | T6: name the browser frontend (`web/`, #83) as the display/input; optional disassembler T8 |
| 5 | Original firmware + Rust-generated programs | done (42/42, 1000/1000 compiled) | T2 makes the corpus a gate |
| 6 | Independent verification | done (inside4004 42/42, RTL oracle) | T1 drum sweep, T3 RTL run of the compiled image |
| 7 | Tests, results, profiles, limitations published | partly | T6 results page, T7 issue update |

Out of scope here: the five firmware-core divergences from PR #117
(`failure_notes/2026-10-25-...`) belong to the firmware title and need a
stronger model; ROM bank switching; a native GUI.

## How this plan saves tokens (techniques)

1. **Code is in the plan.** New code is given in full (T1 was compiled and run
   before writing it here). The model copies and formats instead of designing.
2. **One gate script, one summary line per check.** `emulator/scripts/gate.sh`
   (T4) runs every check, writes full logs to `build/gate/*.log` and prints only
   `PASS`/`FAIL` lines. Read a log only when its line says FAIL, and then only
   `tail -20`.
3. **Spend cores, not turns.** Long runs are split per example across all cores
   (corpus: 10x faster), and the sweep tests every drum phase by brute force
   instead of reasoning about races. Runs over 2 minutes go in the background
   (`run_in_background=true`) and write a `.done` file; check it with one
   `cat`, do not poll in a loop.
4. **Failures are pre-minimised.** Tools print the first failing offset or line
   and the expected vs actual value, not whole traces.
5. **Inputs are built once.** ROM, schedules and release binaries go under
   `build/gate/` and are reused by every task.
6. **Stop rules.** If a check fails twice after a fix attempt, stop, write the
   finding into the task's failure note or the issue comment, and move on.
   Do not open new investigations.
7. **Model routing.** T1-T7 are mechanical (Haiku). T3's RTL triage and T8 are
   for Sonnet if something fails.

## Setup (once, about 1 minute)

```bash
cd ai_sw_engineer                     # repo root; all paths below are relative to it
git checkout -b system/busicom-141pf-emulator-completion origin/main
git submodule update --init --depth 1 external/chips external/busicom
export CARGO_HOME=/tmp/cargo-home     # only if ~/.cargo is read-only (it was in Kiro Web)
mkdir -p build/gate
```

The original ROM is the array in `external/busicom/src/lib.rs` (this is the
source recorded in `firmware/original/provenance.md`). Create
`system/busicom_141pf/firmware/original/fetch.sh` (the `.gitignore` already
allows `original/fetch.sh`):

```bash
#!/usr/bin/env bash
# Extract the original 1280-byte ROM from the pinned external/busicom source
# into this folder (gitignored) and check its SHA-256 against provenance.md.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../../../.." && pwd)"
out="${1:-$here/rom_141pf_combined.bin}"
python3 - "$root/external/busicom/src/lib.rs" "$out" <<'EOF'
import re, sys, pathlib
s = pathlib.Path(sys.argv[1]).read_text()
body = s[s.index("const ROM"):]
body = re.sub(r"//.*", "", body[body.index("= [") + 3:body.index("];")])
pathlib.Path(sys.argv[2]).write_bytes(
    bytes(int(t, 0) for t in re.findall(r"0x[0-9A-Fa-f]+|\b\d+\b", body)))
EOF
echo "c6af325d64b0895a8c6f7298e5443bbf5814783fabd6a1bcd2df08a9bec2ceb7  $out" | sha256sum -c -
```

Check: `bash system/busicom_141pf/firmware/original/fetch.sh build/gate/rom.bin`
prints `OK`. Add one line to `provenance.md` naming the script.

## T1. Drum-phase sweep (the deterministic test for the R0534 race)

Why: the failure note `failure_notes/2026-11-20-...` says a test that starts a
print at every machine cycle of a drum revolution is the right gate.

1. `emulator/src/lib.rs`: add this method to `impl Emulator`, just above
   `step_cycle`:

   ```rust
   /// Run `cycles` machine cycles with no key held. Shifts the drum phase the
   /// firmware sees by single cycles (drum-phase sweep).
   pub fn idle(&mut self, precision: u8, rounding: u8, cycles: usize) -> Result<Vec<String>, String> {
       validate_inputs(precision, rounding, 0)?;
       let mut rows = Vec::new();
       for _ in 0..cycles {
           self.step_cycle(precision, rounding, 0, &mut rows);
       }
       Ok(rows)
   }
   ```

2. Create `emulator/examples/drum_sweep.rs` with exactly the code in the
   appendix. It replays one example with the first key delayed by every offset
   in `[from, to)` cycles (default one revolution, 26 x 1481 = 38506) and needs
   the tape and lamps to equal the committed oracle at every offset. Rows and
   lamps of the oracle came from the original ROM, so the sweep is not
   self-referential.
3. `emulator/tests/debug.rs`: add a test that `idle(3, 8, 1481)` on the
   existing lamp program returns `Ok` and `idle(7, 0, 1)` returns `Err`.
4. `cargo fmt`, then run:

   ```bash
   E=system/busicom_141pf/emulator
   cargo build --release --manifest-path $E/Cargo.toml --example drum_sweep
   python3 system/busicom_141pf/platform/scripts/build_schedule.py \
     system/busicom_141pf/firmware/oracle/manual_examples.json -o build/gate/manual.sched
   $E/target/release/examples/drum_sweep build/gate/rom.bin build/gate/manual.sched \
     system/busicom_141pf/firmware/oracle/rom_port_trace.txt --example 4-2 --stride 37
   ```

   Expected: `SWEEP 4-2 ... offsets=1041 ... fail=0` in about 45 s. Then the
   full sweep (`--stride 1`, about 25 min on 8 cores) in the background for
   examples 4-2 and 1-1 (1-1 prints six rows).
5. If the original ROM fails at some offset: that is a finding about the
   original firmware or the board pacing, not a bug to fix. Record the offsets
   in the verification record and the failure note. Do not change pacing.
6. Compiled firmware (`--ram 16`): only if `firmware.bin` can be built (see T3
   step 3). Expected: no failures since the drivers.s fix. To confirm the
   sweep catches the race, also run it on the pre-fix image built from
   `git show 4b40580^:system/busicom_141pf/firmware/asm/drivers.s`; at least
   one offset must fail. Without a built image, write "not run" and why.

Stop rule: if `drum_sweep` does not compile after one fix attempt, paste the
first error into the PR and stop T1.

## T2. Parallel corpus replay as a gate

1. Create `system/busicom_141pf/platform/scripts/run_sharded.sh`:

   ```bash
   #!/usr/bin/env bash
   # Run a schedule on busicom-emulator split per example over N processes and
   # concatenate the traces in schedule order.
   #   run_sharded.sh <emulator> <image> <schedule> <out_trace> [--ram N] [-j N]
   set -euo pipefail
   exe=$1 image=$2 sched=$3 out=$4; shift 4
   ram=(); jobs=$(nproc)
   while (($#)); do case $1 in --ram) ram=(--ram "$2"); shift 2;; -j) jobs=$2; shift 2;; *) echo "bad arg $1" >&2; exit 2;; esac; done
   tmp=$(mktemp -d "${TMPDIR:-/tmp}/shard.XXXXXX"); trap 'rm -rf "$tmp"' EXIT
   awk -v n="$jobs" -v d="$tmp" 'BEGIN{e=-1} /^#EXAMPLE/{e++} e>=0{print > (d "/s" (e%n))}' "$sched"
   pids=()
   for ((i=0;i<jobs;i++)); do [[ -f $tmp/s$i ]] || continue
     "$exe" "${ram[@]}" "$image" "$tmp/s$i" > "$tmp/t$i" & pids+=($!); done
   for p in "${pids[@]}"; do wait "$p"; done
   # restore schedule order: shard i holds examples i, i+n, i+2n, ...
   python3 - "$tmp" "$jobs" "$out" <<'EOF'
   import sys, pathlib
   d, n, out = pathlib.Path(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
   blocks = {}
   for i in range(n):
       p = d / f"t{i}"
       if not p.exists(): continue
       cur = None
       for line in p.read_text().splitlines():
           if line.startswith("#EXAMPLE"): cur = []; blocks.setdefault(i, []).append(cur)
           if cur is not None: cur.append(line)
   lines = []
   for k in range(max(len(v) for v in blocks.values())):
       for i in range(n):
           if i in blocks and k < len(blocks[i]): lines += blocks[i][k]
   pathlib.Path(out).write_text("\n".join(lines) + "\n")
   EOF
   ```

2. Check that the order is restored: run it on `build/gate/manual.sched`, then
   `bash system/busicom_141pf/platform/scripts/compare.sh <trace>` must print
   PASS 42/42 (`compare.sh` is an exact diff, so order matters).
3. Random corpus: build `build/gate/random.sched` with `build_schedule.py` from
   `firmware/oracle/random_calculator_tests.json`, run it sharded, score with
   `compare_oracle.py`. Expected `PASS: 1000/1000` in about 80 s.
4. `system/busicom_141pf/toolchain/verify.sh`: add step 6/6 that runs the
   random corpus on the compiled image with `run_sharded.sh ... --ram 16` and
   `compare_oracle.py`; change the step labels from `/5` to `/6`. This is the
   prevention item of the 2026-11-20 failure note.

## T3. RTL primary executor on the compiled image

1. `system/busicom_141pf/platform/scripts/run_image.sh`, in the `primary)`
   branch, replace the two lines

   ```bash
   [[ -d $AI_HW_ENGINEER/design/intel_4004 ]] || fail "ai_hw_engineer RTL not found at $AI_HW_ENGINEER"
   des="$AI_HW_ENGINEER/design"
   ```

   with

   ```bash
   # ai_hw_engineer moved the MCS-4 chips under design/intel_mcs4/; accept both.
   des="$AI_HW_ENGINEER/design"
   [[ -d $des/intel_mcs4/intel_4004 ]] && des="$des/intel_mcs4"
   [[ -d $des/intel_4004 ]] || fail "ai_hw_engineer RTL not found at $AI_HW_ENGINEER"
   ```

2. Verilator. Use the `ai-hw-engineer:latest` image if Docker works. Otherwise
   (this worked in Kiro Web, no root needed):

   ```bash
   python3 -m venv build/venv && build/venv/bin/pip install -q verilator
   mkdir -p build/perl5 build/bin
   curl -fsSL -o build/perl5/FindBin.pm \
     https://raw.githubusercontent.com/Perl/perl5/blead/dist/FindBin/lib/FindBin.pm
   printf '#!/bin/sh\nPERL5LIB=%s/build/perl5 exec %s/build/venv/bin/verilator-cli "$@"\n' "$PWD" "$PWD" > build/bin/verilator
   chmod +x build/bin/verilator && export PATH=$PWD/build/bin:$PATH
   git clone -q --depth 1 https://github.com/hevangel/ai_hw_engineer.git build/ai_hw_engineer
   ```

   Smoke test, one example, background: cut `#EXAMPLE 4-2` out of
   `manual.sched` into `build/gate/one.sched`, run `run_image.sh primary` with
   `AI_HW_ENGINEER=$PWD/build/ai_hw_engineer KIROCREW_SCRATCH=$PWD/build/gate`
   on the original ROM and diff against the 4-2 block of `rom_port_trace.txt`.
   If verilation fails, `tail -30` its log once, record it, and skip the rest
   of T3.
3. Compiled image: needs the LLVM i4004 tools (`llvm-i4004/scripts/build_llvm.sh`,
   a long CPU-only build; run it in the background with `JOBS=$(nproc)`) and the
   pinned nightly in `firmware/scripts/build_target_ir.sh`. If either cannot be
   installed, write "not run: <reason>" and skip. If built, check its SHA-256
   is `47772d01...a2fd` (from the verification record); a different hash is
   fine but must be recorded.
4. Run all 42 examples on the RTL with `--board xl` on the compiled image, in
   the background (about 34 min per the platform README; use `BUSICOM_SPIN=760`
   to halve it, the README shows rows are identical down to 740). Pass = payload
   identical to the oracle (`compare.sh`).

## T4. Gate script

Create `system/busicom_141pf/emulator/scripts/gate.sh`. It builds once, runs
these checks, writes each log to `build/gate/<name>.log` and prints one line
per check, `PASS <name> <detail>` or `FAIL <name> see build/gate/<name>.log`,
then exits 1 if any failed:

| name | command |
| --- | --- |
| `test` | `cargo test --release` |
| `fmt` | `cargo fmt -- --check` |
| `clippy` | `cargo clippy --all-targets -- -D warnings` |
| `manual` | release CLI on `manual.sched` + `compare.sh` |
| `random` | `run_sharded.sh` + `compare_oracle.py` |
| `sweep` | `drum_sweep --example 4-2 --stride 37` |
| `compiled` | the three above with `--ram 16`, only if `BUSICOM_FIRMWARE` is set, else `SKIP` |

The ROM comes from `BUSICOM_ROM` or `firmware/original/fetch.sh`. Use the
`set -o pipefail` pattern and `>"build/gate/$name.log" 2>&1`. Document it in
the emulator README in two lines. Check: the script prints only PASS lines and
takes under 4 minutes on 8 cores.

## T5. Documentation fixes

Each item is a direct edit; make them all in one pass.

- `spec/machine_contract.md`, "Unsupported options": drop "XL board (16 x
  4002 with bank switching), more than two RAM chips"; say "ROM bank
  switching (images over 4096 bytes)". The Data RAM row: add "2 to 16 x 4002
  with `--ram`".
- `README.md` (emulator): replace the Windows-only commands (`py`, `.exe`)
  with `python3` and the plain binary path; add the sweep, `run_sharded.sh`
  and `gate.sh`.
- `plans/testplan.md`: add item 9 (drum sweep: what it varies, the stride
  used in the gate, the full sweep result) and item 10 (sharded corpus).
- `spec/spec.md`, input contract: mention `idle(precision, rounding, cycles)`.
- `report/verification.md`: append a dated section with the table of every
  command run in T1-T4 and its result, the host (OS, cores, cargo version),
  and what was not run and why. Results that were not rerun are not repeated
  as fresh evidence.
- `failure_notes/2026-11-20-...`, Prevention: mark the sweep and the corpus
  gate as done, with the commands.

## T6. Results page

Create `system/busicom_141pf/emulator/report/results.md` (under one screen):
supported profiles (stock: 1280 B ROM, 2 x 4002; xl: up to 4096 B, up to 16 x
4002), the latest result of each gate with date and commit, the oracles and
how independent each is (committed original-ROM trace and RTL; inside4004;
firmware host core; shared `chips` core is not independent), the display and
input path (browser frontend `../../web/`, issue #83; the CLI is headless),
and known limitations (no ROM banking, no motor or transistor timing, paper
colour and lamps not compared against inside4004, breakpoint-after semantics,
no watchpoints). Link it from the emulator README and from
`system/busicom_141pf/README.md`.

## T7. Commit, PR and issue

- Commits: `system/busicom_141pf/emulator: ...`, `system/busicom_141pf/platform: ...`.
- PR to `main` with What / Why / Verification / Agent (CONTRIBUTING.md). The
  Verification section is the gate output pasted as-is.
- Comment on #23 (text in a file, `gh issue comment 23 --body-file`): which
  acceptance items now have evidence and the links. Do not tick boxes or set
  `AI verified`; humans do that. Follow `spec/github-issues.md` for the
  project fields: set Agent when starting, clear it when the PR is open.

## T8. Optional: disassembler in the debugger (Sonnet)

Add a 4004 mnemonic column to the `debug` trace (`debug.rs`), from the MCS-4
data sheet opcode table. Test with the hand-assembled programs already in
`tests/debug.rs`. Do only if T1-T7 are done.

## Appendix: `emulator/examples/drum_sweep.rs`

Compiled and run on `ce69d2d` with `idle()` from T1 (39/39 offsets pass on the
original ROM, example 4-2, stride 997). Run `cargo fmt` after pasting.

```rust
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
            Some(i) => args.get(i + 1).and_then(|v| v.parse().ok()).ok_or(format!("{name} needs a number")),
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
    let (from, to, stride) = (opt("--from", 0)?, opt("--to", 26 * 1481)?, opt("--stride", 1)?.max(1));
    let jobs = opt("--jobs", thread::available_parallelism().map_or(1, |n| n.get()))?.max(1);

    let image = fs::read(&args[0]).map_err(|e| format!("image: {e}"))?;
    let schedule = block(&fs::read_to_string(&args[1]).map_err(|e| format!("schedule: {e}"))?, &id);
    let oracle = block(&fs::read_to_string(&args[2]).map_err(|e| format!("oracle: {e}"))?, &id);
    if schedule.len() < 2 || oracle.is_empty() {
        return Err(format!("example {id} not found in schedule or oracle"));
    }
    // Head = marker + settle event; the delay goes between it and the first key.
    let head = format!("{}\n{}\n", schedule[0], schedule[1]);
    let tail = schedule[2..].join("\n") + "\n";
    let settle: Vec<u8> = schedule[1].split_whitespace().take(2).filter_map(|f| f.parse().ok()).collect();
    let (precision, rounding) = (settle[0], settle[1]);

    let offsets: Vec<usize> = (from..to).step_by(stride).collect();
    let failures: Vec<(usize, String)> = thread::scope(|s| {
        let handles: Vec<_> = (0..jobs)
            .map(|j| {
                let (offsets, image, head, tail, oracle) = (&offsets, &image, &head, &tail, &oracle);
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
                            let i = got.iter().zip(oracle.iter()).position(|(a, b)| a != b).unwrap_or(got.len().min(oracle.len()));
                            bad.push((k, format!("line {i}: got {:?} want {:?}", got.get(i), oracle.get(i))));
                        }
                    }
                    bad
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().expect("worker")).collect()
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
```
