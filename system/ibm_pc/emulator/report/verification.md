# ibm_pc emulator verification

## 2026-10-26 (eighth record): llvm-i8086 floppy images against the RTL

The two images `llvm-i8086` builds, an assembly boot program and the Rust `hello_rs`, were booted on the hardware project's RTL (`scripts/rtl_boot_images.sh`, about five minutes) and on the Rust emulator.

| Command | Result |
|---|---|
| `scripts/rtl_boot_images.sh` | the RTL (unchanged BIOS, the image as drive A) boots both: the boot sector reads the rest with INT 13h and the program runs; the screen and the CPU state when it halted are in `oracle/boot/*.txt` (85 and 93 million clocks) |
| `cargo test --release --test boot_oracle` | the images linked now are byte for byte the ones the RTL booted (SHA-256) |
| `cargo test --release --test boot_oracle -- --ignored` | the Rust emulator shows **the same 25 screen rows as the RTL for both images and ends in the same state: AX CX DX BX SP BP SI DI, ES CS SS DS and the halt, identical** (for `hello_rs` the registers hold leftovers of `core::fmt` and the runtime's 64-bit division, so this is a strong check of the 8088 core under compiled code) |
| negative controls | a changed final register and a changed screen row each fail |
| `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings` | clean |

What this does not show: the program does not read the timer or the keyboard, so it says nothing about those devices under compiled code; the clock counts differ (E-A2).

## 2026-10-26 (seventh record): Rust programs

`tests/i8086_rust.rs` runs Rust programs built by rustc (as msp430, `core` included), retargeted and compiled by `llvm-i8086`'s `llc`, linked with `i8086-ld`.

| Command | Result |
|---|---|
| `cargo test --release --test i8086_rust` | `hello_rs` prints the host's text on the bare core; `stress_rs`, one source file also run natively on the host, prints identical text; the platform image (crt0, HAL, program, runtime library) fits the boot sector and the image region |
| `cargo test --release --test i8086_rust -- --ignored` (with the original BIOS) | the BIOS boots the floppy, `crt0` loads the program with INT 13h, and the screen shows the lines `hello_rs` prints |
| `I8086_STRESS_OBJECTS=... cargo test --release --test i8086_rust -- --ignored the_stress` | `stress_rs` at opt-level 1, 2, 3, s, z with `llc -O2` and s, z with `-O0`: all agree with the host; three `-O0` builds do not fit 64 KiB and are skipped, and said so |
| negative control | a wrong expected value fails the bare-core and the BIOS runs |
| `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings` | clean |

Compared with the RTL in the eighth record (`boot_oracle.rs`).

## 2026-10-25 (sixth record): a linked boot image

The emulator now uses the `llvm-i8086` linker (`llvm-i8086/asm`, a dev-dependency) to
link the execution tests, and boots a floppy image the linker packed.

| Command | Result |
|---|---|
| `cargo test --test i8086_codegen` | 13 of 13, now linked by `i8086-ld` with section garbage collection (the test also asserts that the runtime routines an object does not use are dropped) |
| `cargo test --test i8086_boot` | 3 of 3 always: the layout of the packed disk (160 KiB, `55 AA`, `_start` at 7C00, stage 2 at 7E00, `.bss` at 0500, the unused section dropped), stage 2 run straight from the linked binary (the counter in `.bss` is 3 and the CGA screen shows the string), the ELF header |
| `cargo test --release --test i8086_boot -- --ignored` | the original BIOS (SHA-256 checked) boots the packed floppy: it reads the boot sector, the boot sector reads sector 2 with INT 13h, stage 2 runs; the counter is 3 and row 0 of the screen is `llvm-i8086: stage 2 ok` |
| negative control | a deliberately wrong expected string fails all three screen checks |
| `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings` | clean |

This boots a program, built by our own toolchain, through the unmodified BIOS on the
Rust machine. It is not compared with the RTL (that run, and a Rust-compiled boot
program, belong to llvm-i8086 milestone 7).

## 2026-10-25 (fifth record): the `llvm-i8086` runtime library

`tests/i8086_codegen.rs` now links several objects (the test linker resolves symbols
across them) and runs the runtime library of `llvm-i8086/rt/` on the core.

| Command | Result |
|---|---|
| `cargo test --test i8086_codegen` | 13 of 13: the earlier 10 programs plus 32-bit divide/remainder/shifts/product (3,721 operand pairs each for the divides, every shift count 0..31), the 64-bit multiply/divide/remainder/shifts (256 pairs each, 14 shift counts), and `memcpy`/`memmove`/`memset`/`memcmp`/`bcmp` (every overlap of a 20-byte move, every byte position for `memcmp`) |
| negative controls | a deliberately wrong expectation fails for the 32-bit and the 64-bit divide |
| `cargo fmt -- --check`, `cargo clippy --all-targets` | clean |

Again a use of the core, not a change to it. It exercises `div`, `mul`, `rcl`/`rcr`,
`loop`, `jcxz`, `cwd`, `std` with `rep movsb` backward, and `repe cmpsb`; the results
are the host's. No timing is checked.


## 2026-10-25 (fourth record): compiled `llvm-i8086` code

The emulator now serves as the execution oracle for the `llvm-i8086` backend:
`tests/i8086_codegen.rs` links ELF objects built by `llc -mtriple=i8086`
(`llvm-i8086/tests/run/*.o`) with a small test linker, calls each function with the
ABI of `llvm-i8086/spec/abi.md` on the 8088 core, and compares the result with the same
computation on the host.

| Command | Result |
|---|---|
| `cargo test --test i8086_codegen` | 10 of 10 programs, 150 functions (arithmetic, comparisons, loops, shifts, extensions, globals and pointers, stack objects, calls with stack arguments, recursion, 32- and 64-bit arithmetic with carries, multiply and divide, block copies and fills); BX, SI, DI, BP and SP checked after every call |
| `cargo fmt -- --check`, `cargo clippy --all-targets` | clean |
| all other tests | unchanged and passing |

This is a use of the core, not a change to it. What it shows about the core: the
compiler's output executes with the results
the host computes, including `cbw`, `lea` into SP, shifts by CL and `[bp+si+disp]`
addressing. It does not verify timing or any device, and the linker is test code: the
backend's own linker (llvm-i8086 milestone 6) is not written.


## 2026-10-25 (third record): CGA graphics

Added: decoding of the CGA 320x200 four-colour and 640x200 two-colour modes to RGBI
pixels and PPM (`Cga::pixels`, `Cga::ppm`, `ibm_pc-emulator --ppm`), the `until idle` wait
and the `vram sha256 ... mode ... palette ...` transcript line. The RTL session now
continues from `DIR B:` into ROM BASIC graphics: `SCREEN 1,0`, a filled box
(`LINE ... ,2,BF`), a circle, `SCREEN 2` and a diagonal line (6 more steps, 20 in all).

| Command | Result |
|---|---|
| `scripts/rtl_oracle.sh` | re-recorded the 20-step session on the RTL (about 12 minutes, 448 million clocks); five graphics checkpoints with distinct video-memory hashes in modes 2Ah (320x200) and 1Eh (640x200) |
| `cargo test --release --test replay -- --ignored` | **20 of 20 steps identical to the RTL**: every screen, drive B's hash, and the SHA-256 of the 16 KiB video memory plus the mode and colour-select registers at each graphics checkpoint (1.4 s of host time) |
| CLI run diffed against the transcript | identical |
| unit tests for the decoder | banks interleave (even rows at 0, odd at 2000h), palette 0 and 1, the black-and-white bit, intensity, background colour, and 640-pixel mode |
| silicon vectors, `fmt`, `clippy -D warnings`, all other tests | unchanged and passing |

What this does and does not show: the video memory contents, written by the original
BIOS and ROM BASIC through the real INT 10h graphics routines, are byte-identical to the
RTL's; the colours the decoder assigns follow the Technical Reference's palette rules
but were checked by hand-worked unit tests and by looking at the rendered image, not
against an RTL image (the RTL has no pixel dump to compare).

## 2026-10-25 (second record): the whole 5150 on the Rust machine

Added since the first record: the board (PIC, PIT, PPI and keyboard, DMA, diskette
controller, CGA registers and text screen), the timed `Machine`, session replay, and
the `ibm_pc-emulator` command line. Same toolchain as below (Rust 1.99.1; Docker
image `ai-hw-engineer:latest` for the RTL runs). Firmware and disk: the originals
listed in `../original/provenance.md`, read from the hardware project's cache.

| Command | Result |
|---|---|
| `cargo test --release` | 1 unit + 13 CPU program + 9 device + 2 CLI + 2 replay-support tests pass; the silicon and the system replay tests are ignored without the firmware |
| `cargo test --release --test replay -- --ignored` | **14 of 14 steps identical to the RTL**: unchanged IBM BIOS POST and PC DOS 1.00 boot to the date prompt, date entry, `DIR`, `CHKDSK`, `DATE`, `BASIC.COM` and the Cassette BASIC ROM (`print 6*7`), `SYSTEM`, `FORMAT B:` (all 40 tracks through the diskette controller and DMA), `COPY TIME.COM B:CLOCK.COM`, `DIR B:`. After every step the 25-row screen matches, and the SHA-256 of drive B's image matches after FORMAT and after COPY (two different values, so the writes are real). About 1 s of host time for 335 million clocks. |
| `ibm_pc-emulator --bios ... oracle/transcripts/dos100_session.txt` diffed against the transcript | identical (the command line path, not only the test) |
| `cargo test --release --test silicon_vectors -- --ignored` | unchanged: 566,721 of 566,721 accepted and 77,256 of 77,256 extended vectors pass |
| `scripts/rtl_diff.sh 1500 7` | unchanged: 433,282 of 433,500 fuzz states agree; the 218 differences are REP-prefixed MUL/IMUL (E-A5) |
| `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings` | pass |

How the RTL transcript was made: `scripts/rtl_oracle.sh` runs the hardware project's
`Vibm_pc` (the whole 5150 in RTL, same firmware and disk) through the session and
records the screen and drive-B hash after each step. The expected values come from
that run, not from this emulator.

### Findings from the bring-up

1. **Keyboard spacing.** The first full COPY replay hung: the 26-character command was
   typed instantly, the 15-key BIOS buffer overflowed, the BIOS dropped keys (including
   Enter) and beeped. The RTL host paces scan codes 25,000 clocks apart; a real keyboard
   also sends one code at a time. The Rust keyboard now does the same (E-A8). The model
   was wrong, not the firmware, and the RTL transcript exposed it.
2. **Port decode.** An early draft matched I/O ports on the wrong expression, so the
   diskette ports were silently unreachable; the BIOS then fell through to ROM BASIC.
   Caught by the DOS session (no disk activity in the FDC trace), fixed by decoding on
   the port number.
3. The unmodified BIOS passes its own POST (memory, timer, DMA, PIC, keyboard, CGA and
   diskette tests) with no firmware patches, hooks or injected state.

### Not run / not verified

- No timing is verified beyond what the BIOS and DOS observe (E-A2): instruction and
  clock counts differ from the RTL's (for example 85 million clocks to the DOS date
  prompt here, 99 million on the RTL).
- CGA graphics mode (the DONKEY.BAS regression in the hardware project), the speaker,
  and 40-column text are not exercised; the diskette controller's error paths other
  than "no disk" and "write protected" are covered by unit tests only.
- IRET's interrupt shadow is an assumption (E-A3); DRAM refresh is not simulated (E-A9).
- No whole compiled `llvm-i8086` image (a linked program with startup code) has run on the machine; individual compiled functions run in `tests/i8086_codegen.rs` (see the fourth record).

## 2026-10-25 (first record): 8088 CPU core and memory decode

Verified on Windows with Rust 1.99.1 (GNU toolchain); the RTL runs used Verilator
5.052 inside `ai-hw-engineer:latest` (Docker). Vector corpus: SingleStepTests/8086
at commit `e71c68d215a6bb8c356bd4cb3842de3bef345ca9`, read from the hardware
project's cache. RTL: `$AI_HW_ENGINEER/design/intel_8086`, unmodified.

| Command | Result |
|---|---|
| `cargo test --release` | 13 program tests and 3 template tests pass; silicon test ignored (needs corpus) |
| `cargo test --release --test silicon_vectors -- --ignored --nocapture` | **accepted: 566,721 pass, 0 fail** (the RTL's own selection is 566,721); **extended (undocumented/alias encodings): 77,256 pass, 0 fail**; 2,023 excluded (`8C`/`8E` with an undocumented segment field), same as the RTL; about 20 s |
| `docker run ... Vintel_8086 /hw/design/intel_8086/work/vectors.bin` (our all-failures runner, `rtl/tb_diff.cpp`) | the RTL on the same 566,721 vectors: **566,721 pass, 0 fail** |
| `scripts/rtl_diff.sh 1500 7` | 433,500 boundary-biased fuzz cases over 225 encodings: **433,282 agree, 218 differ**; every difference is a REP/REPNE prefix on `MUL` or `IMUL` (below) |
| `scripts/rtl_diff.sh 200 1` (after excluding out-of-contract encodings) | 57,800 cases: 57,775 agree, 25 differ, all the same class |
| `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings` | pass |

### What the vectors found in the first draft of the core

The first run passed 566,599 of 566,721 accepted vectors. The 122 failures were
three defects, all fixed, all caught by the silicon test (so not escaped defects):

- `PUSH SP` through `FF /6` pushed the old SP instead of the decremented value.
- `AAM 0` left the flags alone; the chip sets them for a zero result before trapping.
- DAA/DAS followed the manual's pseudo-code; the chip tests the original AL against
  9Fh, adjusts original AL 9Ah..9Fh only when AF was clear, and its low-digit step
  does not set CF (ledger E-V1).

### Findings

1. **RTL vs this core and MartyPC: REP before MUL/IMUL.** This core and MartyPC
   (`external/martypc`, `cpu_808x/execute_fn.rs`: "Negate product if a REP prefix is
   present") negate the product; the RTL, which implements the negation for `IDIV`
   only, does not. The silicon corpus has no REP-prefixed `MUL`/`IMUL`, so neither
   side is proven against the chip; the behavior is undocumented. Recorded as
   assumption E-A5 and in `failure_notes/2026-10-25-rtl-8086-rep-mul-not-negated.md`.
2. **`0F` (POP CS).** The core implements it as the chip does (the corpus's 2,000
   vectors pass); the RTL rejects it by design (`fault_o`), documented in its spec.
   Not a defect; the fuzz skips it.
3. The manual's DAA/DAS pseudo-code differs from the chip (E-V1).

The core's interrupt handling (NMI/INTR priority, the STI shadow, REP interruption,
single-step) is tested by hand-worked programs, not by silicon vectors.

## Ninth record: a Rust .COM program under PC DOS 1.00 (2026-10-26)

| Command | Result |
|---|---|
| `cargo test --release --test i8086_dos` | `hello_com.com` links at 0100h with the `crt0_com` entry and fits a segment |
| `cargo test --release --test i8086_dos -- --ignored` | the DOS disk with `HELLO.COM` (added by `pcdisk`) is byte for byte the one the RTL ran (SHA-256), and the Rust emulator shows **the same 25 screen rows as the RTL**: `Rust under DOS`, `drive A of 2`, `12! = 479001600` |
| negative control | changing one digit in the recorded RTL screen makes the test fail |

The program exercises `dos_call` (a register block loaded and stored around INT 21h), `core::fmt` with a 32-bit product, and the exit through INT 20h under the unchanged DOS. The first attempt of the test hung because its script held a real carriage return instead of the two characters `\r` the session format expects (a test bug, not an emulator difference).

## Tenth record: the first title, CHKDSK, under PC DOS 1.00 (2026-10-26)

| Command (in `system/ibm_pc/chkdsk`) | Result |
|---|---|
| `cargo test` | the portable core against a model of DOS: **24 of 24** recordings of the original `CHKDSK.COM` (screen rows and the SHA-256 of disk B afterwards) |
| `cargo test --release --test target_dos -- --ignored` | the Rust `CHKDSK.COM` (built by `llvm-i8086`) under the real PC DOS 1.00 **on this emulator**: the same rows and the same disk as the original on the RTL, **24 of 24**, repairs included |
| `cargo test --test rtl_target` | the Rust `CHKDSK.COM` under the real PC DOS 1.00 **on the RTL**: identical to the original on the RTL in 8 of 8 recorded cases (every kind of repair), recorded with the current `bin/chkdsk.com` |
| seven wrong variants of the core | all fail the replay (three survived the first 18 recordings; the boundary disks 019-024 were added) |

Findings: the Rust program, checking the write-protected drive A:, ended in DOS's `Write protect error` prompt on this emulator; the original avoids it with a critical-error handler around its disk reset, which the Rust runtime now has (`dos_flush_guarded`). No difference between this emulator and the RTL appeared in any of the 24 cases.

## Eleventh record: interrupt handlers written in Rust (2026-10-27)

| Command | Result |
|---|---|
| `cargo test --release --test i8086_codegen interrupt_handlers` | a compiled handler (`"interrupt"` attribute and `msp430_intrcc`) taken six times on the 8088 core: every register, DS and ES (set to other values than the handler's) and SP identical afterwards, the handler worked with DS = CS, IF restored by IRET |
| `cargo test --release --test boot_oracle -- --ignored` | `irq_rs` (Rust handlers for the timer and keyboard interrupts, installed with `set_vector`; five ticks, then six scan codes typed `abc`): **the Rust emulator shows the same two screens as the RTL** after booting through the original BIOS. The final registers are not compared for this program: the tick falls on a different instruction in each |
| `cargo test --release --test i8086_codegen variadic_functions_and_byval_arguments` | variadic callees and callers (16, 32 and 64-bit and byte arguments, `va_copy`), `byval` objects of 5, 8 and 200 bytes, against the host's arithmetic |

## Twelfth record: software floating point, 128-bit integers, branchless booleans, loops (2026-10-27)

| Command | Result |
|---|---|
| `cargo test --release --test i8086_rust soft_float` | `float_rs` (IEEE single and double add, subtract, multiply, divide and compares, conversions to and from 16, 32 and 64-bit integers, 128-bit multiply, divide, shifts, checked arithmetic) runs on the bare 8088 core with Rust's `compiler_builtins` compiled by `llvm-i8086`; its 81 lines (7.6 KB) are **identical to what the host's hardware floating point and 128-bit integers print**, bit for bit |
| `I8086_STRESS_OBJECTS=... cargo test --release --test i8086_rust -- --ignored` | `stress_rs` at opt-level 0, 1, 2, 3, s, z with `llc -O2` and `-O0`: all twelve compile; the seven that fit the 64 KiB model run and print the host's text |
| `cargo test --release --test i8086_codegen comparisons_as_values` | the ten comparison predicates as values on bytes, words and constants over every pair of a set of boundary values (0, 1, 0x7FFF, 0x8000, 0xFFFF, 999, 1000, 1001 and more), against the host (the `sbb`-based branchless sequences) |
| `cargo test --release --test i8086_codegen loops_and_zero_flag_branches` | `loop` in counted loops (with and without a call inside, and past the 17-instruction limit) and branches that rely on the zero flag of the instruction before |
| `cargo test --release --test i8086_dos` (always) | the tiny-model `.EXE` is an MZ header around the `.COM` image with CS = SS = the PSP segment |
| the codegen changes above change every compiled image, so the RTL recordings were redone | `scripts/rtl_boot_images.sh` (boot_hello unchanged; hello_rs and irq_rs re-recorded: same screens on the emulator, hello_rs also the same registers), `chkdsk/scripts/rtl_target.sh` (the Rust CHKDSK, rebuilt, against the original on the RTL: 8 of 8 identical), `scripts/rtl_dos_programs.sh` (the Rust hello as `HELLO.COM` and as `HELLOX.EXE` under PC DOS 1.00 on the RTL: the emulator shows the same 25 rows for both) |
| `llvm-i8086/asm` `--exe`: three things found by running tiny-model `.EXE`s under PC DOS 1.00 | the header must be a whole sector (a 32-byte one made DOS run off into the reset vector), the maximum allocation must be FFFFh (a smaller one never started the program), and the header's SP must lie inside the memory the program asked for (DOS builds the first `IRET` frame there). The real `LINK.EXE` on the DOS disk was used to confirm that EXE loading works at all |

## Thirteenth record: far data and code, several segments (2026-10-27)

| Command | Result |
|---|---|
| `cargo test --release --test i8086_codegen far_` | `far_data_pointers` (loads and stores of 8 to 128 bits, structs, arrays, vectors, constant expressions, `memcpy`/`memset`/`memmove` with overlap in both directions, the CGA page at B800:0000) and `far_code` (`retf` functions, direct and indirect far calls, stack arguments, 32-bit values, calls in a loop) on the 8088 core, against host values |
| `cargo test --release --test i8086_codegen several_segments` | a program linked into two segments (`tests/run/segments.ll`): `call seg:off` into the second, its data read and written through far pointers made from `sym@seg`, the pointer to the far function with a relocated segment half |
| `cd llvm-i8086/asm && cargo test` | `tests/segments.rs`: segment placement, `SEG16` values and list, the MZ relocation table and the stored words (relative to PSP + 10h), a branch across segments refused |
| `scripts/rtl_dos_programs.sh` with `ONLY=seg_exe`, then `cargo test --release --test i8086_dos -- --include-ignored` | `SEGX.EXE`, a two-segment `.EXE` (`tests/smoke_ir/seg_exe.ll`, 3 segment relocations), run by the original PC DOS 1.00 on the RTL (it prints the far segment's message, a `*` computed by the far function, and the near message) and on the Rust emulator: the same 25 rows; the disk built here is the one the RTL ran (SHA-256 in `oracle/dos/seg_exe.txt`) |
| `I8086_STRESS_OBJECTS=... cargo test --release --test i8086_rust -- --ignored` | the stress matrix again: the stress program's stack pointer was at the top of the linked region, so a build that nearly filled the region (opt-level 2 with `llc -O0`) overflowed its own `.bss`; the test now starts SP above the region, and **eight** of the twelve builds fit and print the host's text (the other four do not fit 64 KiB) |
| `scripts/rtl_boot_images.sh`, `build_smoke.sh --check`, `gen_run_objects.sh --check`, `build_rt.sh --check` | the Rust objects and the boot images are unchanged by these changes (no far pointer in them), so their RTL recordings stand: re-recording gave identical transcripts |

## Fourteenth record: a rustc with an i8086 target (2026-10-27)

| Command | Result |
|---|---|
| `llvm-i8086/scripts/build_llvm_for_rust.sh`, `llvm-i8086/scripts/rust_build.sh` | LLVM 23.1.3 (the version the pinned nightly links) with X86 and I8086, and rust-lang/rust 7df81381d plus `rust/patches/apply_i8086_target.py`: a stage 1 rustc whose sysroot has `core`, `alloc` and `compiler_builtins` for `i8086-unknown-none` |
| `scripts/build_smoke.sh`, `build_rt.sh`, `build_compiler_builtins.sh`, `stress_matrix.sh` with that rustc | all Rust smoke programs, the runtime library and the twelve stress builds compile (the first attempt failed in `llc` on the libm calls, now named in the backend); `core` is rebuilt with `-Z build-std` at the crate's opt-level |
| `system/ibm_pc/chkdsk/scripts/build_com.sh` | **`chkdsk.com` is byte for byte the one the msp430 route built** (SHA-256 de17827a...): the recorded RTL comparisons (24 disks, `rtl_target` 8 of 8) stand |
| `I8086_STRESS_OBJECTS=... cargo test --release -- --include-ignored` (the whole emulator suite) | passes with the new objects: `boot_oracle` and `i8086_dos` (the images are the ones the RTL ran, by SHA-256), `float_rs` and the stress matrix equal the host's text, `i8086_codegen` 20 of 20 |

## Fifteenth record: MartyPC as a third model (2026-10-27)

| Command | Result |
|---|---|
| `scripts/martypc_boot_images.sh` (docker; builds `tools/martypc_oracle`, a harness that uses `external/martypc/crates/lib/marty_core` unmodified: IBM 5150 with 64 KiB, CGA, two 160 KiB floppy drives, the original BIOS and BASIC ROMs, the keyboard typing the scripted keys) | `boot_hello`, `hello_rs`, `irq_rs` (timer and keyboard interrupts handled by Rust), and under the original PC DOS 1.00: `HELLO.COM`, `HELLOX.EXE` and `SEGX.EXE` (the two-segment `.EXE`) all show **exactly the 25 screen rows the RTL recorded**. MartyPC's CPU and bus timing were validated by its author against real 8088 hardware, so this is the nearest thing to the physical machine available here; it is independent of both the RTL and the Rust emulator |

## Sixteenth record: speaker, character-ROM text, debugger (2026-11-05)

Issue hevangel/ai_sw_engineer#28: the pieces the browser front end (`../web`, issue #249) needs. Firmware from `scripts/fetch_reference.py` (pinned PCjs revisions; every SHA-256 matched `original/provenance.md`); toolchain `cargo 1.99.1`.

| Command | Result |
|---|---|
| `cargo test --release -- --include-ignored` | all levels pass except two whose inputs are not in this container: the stress matrix (`I8086_STRESS_OBJECTS` not set: the pinned i8086 rustc is not built here) and the silicon vectors (the 175 MB corpus is not cached here). The CPU core is unchanged by this record, so the fourteenth record's results for those two stand |
| `cargo test --release --test replay -- --ignored` | the RTL's 20-step DOS and BASIC session replays exactly with the speaker model and the bounded I/O log in place |
| `cargo test --release --test frontend_support -- --ignored --nocapture` | **power-on beep: 895.8 Hz measured against 896.5 Hz** from the divisor 533h read out of the original BIOS's BEEP routine (0.137 s long; the chip's is longer, E-A2/E-A13); **every pixel of the DOS boot screen**, drawn with the original character ROM, is the glyph of the character the RTL recorded in that cell; the debugger stops at the target of the BIOS reset vector's far jump after one instruction |
| `cargo test` (units, `cli`) | text frames (glyph, attributes, blink, cursor, 40 columns, display disable), speaker resampling of a 1 kHz square wave and the WAV header, breakpoints and the monitor's commands; `--monitor` over standard input with a stand-in ROM |
| `ibm_pc-emulator ... --font cga.bin --ppm dos_text.ppm --wav boot.wav` (first step of the session) | the DOS date prompt as a 640x200 image drawn with the character ROM; the boot's speaker output as a 16-bit WAV |
| `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings` | clean |

What this does not show: the beep's length and any timing-dependent sound match the instruction-level timing, not the chip; text frames are checked against the RTL's characters, not against a captured image of a real CGA monitor.

## Seventeenth record: the physical 8088's vectors and clock counts (2026-12-10)

Issue hevangel/ai_sw_engineer#28. Corpus from `scripts/fetch_8088_vectors.py` (SingleStepTests/8088 V2 at `8c57917`, 323 files and `metadata.json`, every file equal to the git blob id in `oracle/silicon_8088_v2.blobs`); firmware from `scripts/fetch_reference.py` (every SHA-256 matched `original/provenance.md`); toolchain `cargo 1.97.0`.

| Command | Result |
|---|---|
| `I8088_VECTORS=... cargo test --release --test silicon_8088 -- --ignored --nocapture` | **2,629,461 of 2,629,461 accepted vectors pass** (registers, written memory, bus-ordered memory and I/O writes; undefined flags masked by the corpus's `flags-mask`), and all 367,500 extended ones (alias, undocumented, undefined encodings); 10,039 excluded for the undocumented segment-register field, as in the 8086 harness. 102 s |
| the same run, clocks (reported, not asserted) | against the chip's clocks per instruction, the board's `4 * bus bytes + 2` (E-A2) is exact for **4.5%** of instructions and within 2 clocks for **44.4%**; mean error 12.6 clocks on a chip mean of 28.7 (empty queue at start: 7.4% exact, 60.9% within 2; full queue: 1.5%, 28.0%). Worst: `REP` string instructions (A4-AF, chip mean 227-804, charged about half), word `MUL`/`IMUL`/`DIV`/`IDIV` (F7.4-F7.7: chip mean 131-166 clocks, charged 21-52) and shifts or rotates by CL (D2, D3: chip mean 148-158, charged 21-27). Best: `PUSH` of a register or segment register (mean error 0.5) |
| `I8088_VECTORS=... IBM_PC_ROMS=... cargo test --release --no-fail-fast -- --include-ignored` | 93 pass; 2 fail only for inputs not in this container: the stress matrix (`I8086_STRESS_OBJECTS`) and the 80C86 corpus (`silicon_vectors`; the CPU core is unchanged since it last passed) |
| `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings` | clean |

What this does not show: cycle-level agreement. The core is still instruction-level, so the bus traces in the corpus are used only for the order and values of writes; the clock figures measure how far E-A2 is from the chip, and are the baseline for a cycle-level bus and prefetch-queue model. Code that times itself in loops (sound, delays without the timer) runs at the charged speed, not the chip's.

## Eighteenth record: the cycle model against the physical 8088 (2026-12-11)

Issue hevangel/ai_sw_engineer#28. The `4 * bus bytes + 2` clock rule is replaced by a cycle model of the 8088 (spec E-A2): `src/biu.rs` (prefetch queue, bus cycles, suspension and flush), `src/timing.rs` (the execution unit's program per instruction, with fitted formulas for shifts by CL, `CWD`, `AAA`/`AAS`, `AAD`, `AAM`, `MUL`, `IMUL`, `DIV`, `IDIV` and the divide error, and a periodic extension for long `REP` runs) and `src/timing_8088.tsv` (delays measured on the corpus, regenerated by `node scripts/timing/build_table.js`, which reproduced the committed file byte for byte). The same corpus as the seventeenth record; firmware from `scripts/fetch_reference.py`; toolchain `cargo 1.97.0`, Node.js 22.

| Command | Result |
|---|---|
| `I8088_VECTORS=... cargo test --release --test silicon_8088 -- --ignored --nocapture` | **2,629,461 of 2,629,461 accepted vectors pass** and all 367,500 extended ones (state unchanged: the core change is the `80`-`83` group reading its memory operand before the immediate, as the chip's bus order shows). 92 s |
| the same run, clocks (reported, not asserted) | the cycle model's clock count equals the chip's for **99.9%** of instructions, and its clock-by-clock trace (T-state, bus status, queue operation) for **99.9%**; mean error **0.01** clocks on a chip mean of 28.7 (seventeenth record: 4.5% exact, mean error 12.6). Empty queue at start 99.9% exact, full queue 99.8%. Below 99% exact: `MOVS`, `CMPS`, `LODS` and `SCAS` (A4-A7, AC-AF; 69.2-88.7%, mean error at most 1.3 clocks, the misses being their `REP` forms; `STOS` is exact), `CALL FAR` through memory FF.5 (91.5%), `MOV r/m, imm` C6/C7 (93.0%, 93.6%); `IDIV` F6.7/F7.7 99.1%/98.8%; everything else at least 99.8% |
| `IBM_PC_ROMS=... cargo test --release --no-fail-fast -- --include-ignored --skip physical_ --skip the_stress_program` | 91 pass, 0 fail, including the boot and DOS oracle transcripts under the new clocks. Skipped: the two corpus tests (the 8088 one is the run above; the 80C86 corpus is not in this container) and the stress matrix (`I8086_STRESS_OBJECTS` not in this container) |
| `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings` | clean |

What this does not show: agreement inside programs. The corpus starts every instruction from a full or an empty queue; in a running program the queue state carries over from the previous instruction through the same model, but no multi-instruction trace from the chip has been compared. Instruction bytes are still read from memory as executed, so code that modifies the next few bytes ahead of `IP` sees the new bytes (E-A2). Where the warm and cold starts of one instruction shape need different delays (some string instructions), the table holds the more common one.
