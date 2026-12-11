# ibm_pc Rust system emulator

Host Rust library and command-line tool for the whole IBM PC 5150: an 8088 core,
the planar's memory and I/O decode, and the interrupt controller, timer, PPI and
keyboard, DMA controller, diskette controller and CGA. Separate from the title
reimplementations and the `llvm-i8086` backend.

**Status:** boots the unchanged IBM BIOS, loads PC DOS 1.00 from a 160 KiB diskette image (the diskette controller also takes 180, 320 and 360 KiB images),
and runs typed DOS and BASIC sessions. The screens, and the written drive B image, match
the hardware project's RTL for a 20-step session (boot, date, `DIR`, `CHKDSK`, ROM and
disk BASIC, `FORMAT B:`, `COPY`, and BASIC drawing in both CGA graphics modes, compared by
video-memory hash). The CPU core passes all 566,721 physical-chip vectors
the RTL passes, and all 2,629,461 normal-encoding vectors of a physical NMOS 8088 (the
5150's own CPU type; plus 367,500 alias and undocumented ones). Clocks come from a
cycle model of the 8088's prefetch queue and bus (spec E-A2): measured against that 8088,
the charged clocks and the whole clock-by-clock bus trace match for 99.9% of instructions. The speaker, text frames drawn with the original CGA character ROM, and a
debugger (breakpoints, step, trace, registers, memory; `--monitor`) are in; the interactive
graphical front end is the browser build in [`../web`](../web/README.md); compiled
`llvm-i8086` titles run under DOS ([chkdsk](../chkdsk/README.md)). Contract and limits:
[spec/spec.md](spec/spec.md); evidence: [report/verification.md](report/verification.md).

| Path | Contents |
|---|---|
| `src/cpu.rs` | `Cpu`: instruction-level 8088 core; `Bus` trait (byte-wide memory, I/O, NMI/INTR, timing hooks) |
| `src/biu.rs`, `timing.rs`, `timing_8088.tsv` | the cycle model: prefetch queue and bus cycles; per-instruction execution-unit delays measured on the physical 8088 |
| `src/machine.rs` | `Machine`/`Board`: memory map, I/O decode, clock, interrupt wiring, DMA service |
| `src/pic.rs`, `pit.rs`, `ppi.rs`, `dma.rs`, `fdc.rs`, `cga.rs` | the peripherals; `ppi.rs` also holds the keyboard; `cga.rs` also draws text and graphics frames and PPM |
| `src/speaker.rs` | the speaker gate (timer 2 AND port B bit 1), PCM resampling, WAV |
| `src/debug.rs` | breakpoints, step, trace, registers, memory dump, the `--monitor` command loop |
| `src/session.rs`, `keys.rs`, `sha256.rs` | session scripts and transcripts, text to scan codes, image fingerprints |
| `src/main.rs` | the `ibm_pc-emulator` command line |
| `tests/` | `cpu_programs`, `devices`, `cli`, `replay` (RTL transcripts), `silicon_vectors` (80C86 corpus), `silicon_8088` (NMOS 8088 corpus, with clock counts), `frontend_support` (beep, character ROM, debugger against the originals) |
| `oracle/transcripts/` | screens and drive hashes recorded from the RTL (`scripts/rtl_oracle.sh`) |
| `examples/rtl_fuzz.rs`, `rtl/tb_diff.cpp`, `scripts/rtl_diff.sh` | CPU differential fuzz against the RTL |
| `scripts/timing/` | regenerates `timing_8088.tsv` from the 8088 corpus (Node.js) |
| `examples/bringup.rs` | boot the ROMs and print the screen, for bring-up |
| `original/provenance.md` | the copyrighted firmware and disk the tests read, with SHA-256s |

## Run

The original BIOS, Cassette BASIC and PC DOS 1.00 disk are not in this repository.
`$IBM_PC_ROMS` (or `$AI_HW_ENGINEER/system/ibm_pc/work/reference`) points at a directory
with `bios.bin`, `basic.bin`, `pcdos100.img`, `workdisk.img` and, for text frames, `cga.bin`
([provenance](original/provenance.md)). Without the hardware project,
`python3 -I system/ibm_pc/emulator/scripts/fetch_reference.py DIR` fetches them from the
pinned PCjs revisions and checks the hashes (keep `DIR` outside the repository). From the repository root, with
`R=../ai_hw_engineer/system/ibm_pc/work/reference` (add `+1.99.1` after `cargo` where no
default toolchain is set):

```bash
cargo build --release --manifest-path system/ibm_pc/emulator/Cargo.toml
system/ibm_pc/emulator/target/release/ibm_pc-emulator \
  --bios $R/bios.bin --basic $R/basic.bin --disk-a $R/pcdos100.img --disk-b $R/workdisk.img \
  system/ibm_pc/emulator/oracle/transcripts/dos100_session.txt > /tmp/session.out
diff <(grep -v '^#' /tmp/session.out) <(grep -v '^#' system/ibm_pc/emulator/oracle/transcripts/dos100_session.txt)
```

Add `--ppm screen.ppm` to save the final screen as an image (in text modes also
`--font $R/cga.bin`, the IBM CGA character ROM), `--wav beep.wav` to record the speaker.
Debug instead of replaying a session:

```bash
printf 'b F000:E05B\ng\nr\nt 3\nd 0:400 20\nq\n' | \
  system/ibm_pc/emulator/target/release/ibm_pc-emulator --bios $R/bios.bin --monitor
```

`?` lists the monitor's commands (`r`, `s`, `t`, `g`, `b`, `bc`, `bl`, `d`, `k`, `screen`, `reset`, `q`).

The session file is the input (its `screen` and `disk` lines are ignored) and the output
is a transcript in the same format; an empty diff means the Rust machine showed what the
RTL showed. Write your own session with `boot`, `type <text>\r` and `until contains|endswith|row <text>` lines.

## Verify

```bash
cargo test --manifest-path system/ibm_pc/emulator/Cargo.toml
cargo fmt --manifest-path system/ibm_pc/emulator/Cargo.toml -- --check
cargo clippy --manifest-path system/ibm_pc/emulator/Cargo.toml --all-targets -- -D warnings

# against the RTL's recorded session (needs the firmware, about a second)
cargo test --release --manifest-path system/ibm_pc/emulator/Cargo.toml --test replay -- --ignored

# speaker, character ROM and debugger against the originals (needs the firmware)
cargo test --release --manifest-path system/ibm_pc/emulator/Cargo.toml --test frontend_support -- --ignored

# 566,721 physical-chip vectors (needs the hardware project's cached corpus)
cargo test --release --manifest-path system/ibm_pc/emulator/Cargo.toml \
  --test silicon_vectors -- --ignored --nocapture

# physical NMOS 8088 vectors: state asserted, clocks reported (727 MB, about 2 minutes)
python3 -I system/ibm_pc/emulator/scripts/fetch_8088_vectors.py ~/vectors8088
I8088_VECTORS=~/vectors8088 cargo test --release --manifest-path system/ibm_pc/emulator/Cargo.toml \
  --test silicon_8088 -- --ignored --nocapture

# CPU differential fuzz against the RTL (needs Docker and ai-hw-engineer:latest)
RUST_TOOLCHAIN=1.99.1 system/ibm_pc/emulator/scripts/rtl_diff.sh 1500 7

# re-record the RTL's session (about 10 minutes; needs the RTL system build)
system/ibm_pc/emulator/scripts/rtl_oracle.sh
```

The corpus, the RTL and the firmware cache come from a sibling checkout of `ai_hw_engineer`
(`$AI_HW_ENGINEER`, default `../ai_hw_engineer`); nothing from it is copied here.

- [spec/spec.md](spec/spec.md): contract, dependencies, unsupported hardware, assumption ledger
- [spec/inventory.md](spec/inventory.md): other IBM PC emulators, licences and their role here
- [plans/testplan.md](plans/testplan.md): verification levels and commands
- [report/verification.md](report/verification.md): dated verification records and findings
