# pdp1_am29xx Rust system emulator

Host library and `pdp1_am29xx-emulator` executable that run PDP-1 paper
tapes through the processor, core memory and standard devices of the
machine ai_hw_engineer builds from Am29xx bit slices. Separate from title
reimplementations and the planned `llvm-pdp1` backend. The `pdp1-tape`
executable holds the paper-tape and FIO-DEC host tools.

## Sources

- DEC F-15B *PDP-1 Handbook* (1961) and F-16 *Instruction List*
  (September 1961): instruction semantics, one's complement arithmetic,
  read-in mode, device codes.
- ai_hw_engineer `system/pdp1_am29xx/spec/spec.md`: the selected machine
  profile and its assumption ledger.
- SIMH `PDP1/pdp1_cpu.c`, `pdp1_stddev.c`, `pdp1_dpy.c` (commit 698dc8a1,
  X11-style licence): the FIO-DEC tables (`src/fiodec.rs`, attributed) and
  the details the handbook leaves open (listed below).
- [platform/memory_map.md](../../platform/memory_map.md),
  [platform/io_map.md](../../platform/io_map.md).

## Chip cores and dependencies

| Component | Source | Shared with another adapter? |
|---|---|---|
| CPU, memory, devices | `src/machine.rs`, written here from the handbook; no dependency | No. It shares no code with the RTL (SystemVerilog microcode) or SIMH (C); it follows SIMH's documented choices where the handbook is silent, so agreement with SIMH on those points is by design, not independent evidence |

## Machine contract

- Core: 4096 words of 18 bits (`Machine::new(words)` takes 4K–64K in 4K
  steps for the Type 15 extension; addresses beyond the fitted core read 0
  and ignore writes).
- Images: a paper tape (bytes = frames). `Emulator::new` and the CLI's
  first form READ IN its RIM section (`dio A`/word pairs, also `dac A`,
  ended by `jmp S`) into bank 0 and start at S; the rest of the tape stays
  in the reader. `run --hex` deposits an `address word` octal image (the
  ai_hw_engineer format) instead.
- Instructions: all of F-16 for the standard machine: `and ior xor xct
  cal/jda lac lio dac dap dip dio dzm add sub idx isp sad sas mus dis jmp
  jsp skp sft law iot opr`. `mus`/`dis` are the multiply and divide steps.
  Indirect addressing is multi-level within the bank, one level in extend
  mode. Unused opcodes 00, 05, 06, 17, 36 and undefined shift subcodes stop
  with `Stop::Illegal`.
- Sequence break: the standard one-channel system (`esm`, `lsm`, `cbs`):
  AC → 0, OV'EXT'PC → 1, IO → 2, continue at 3; `jmp i 1` dismisses.
- Devices: see [platform/io_map.md](../../platform/io_map.md): reader
  (`rpa`, `rpb`, `rrb`), punch (`ppa`, `ppb`), typewriter (`tyo`, `tyi`
  with SIMH's keyboard buffer, flag and program flag 1), Type 30 display
  (`dpy`, points recorded), light pen, Spacewar! control word (IOT 11),
  check status (`cks`), extend mode (IOT 74).
- Reset (`Emulator::reset`): core cleared, devices idle, tape back at its
  start, READ IN again.
- Timing: per instruction, no cycle timing. Every device completes inside
  the IOT that starts it (A2). Keyboard codes are offered one every
  `key_gap` instructions (default 2000).

## Input and output contract

- Transcripts: `> hex` lines are ASCII typed on the keyboard (SIMH's
  ASCII→FIO-DEC table with case shifts; `;` and other keys without a code
  are dropped); each `>` line runs the machine until it halts, waits for a
  key that is not there, or has gone 200,000 instructions past the last key
  taken (at most 20,000,000). `< hex` lines are the ASCII the typewriter
  printed meanwhile (carriage return prints CR LF). `#` starts a comment;
  `# image: <path>` names the tape for the replay test.
- CLI `run`: writes the instruction trace (`pc ir ac io ov pf`, the RTL's
  column order, flag n in bit n−1), display points (`x y pulse`), typewriter
  codes, punched frames and core on request; see `--help`.
- Exit status: nonzero for an invalid tape, transcript or option, and for
  `run` when the machine stops for any reason other than `hlt` or the
  requested stop address.

## Unsupported hardware and variants

- PDP-1D instructions and modes (`lch`, `dch`, `tad`, ring and restrict
  mode, renaming); hardware multiply/divide (Type 10).
- The 16-channel sequence break; drums (Types 23, 24), DECtape (Type 550),
  line printer (Type 64), clock, data communication; their IOTs stop the
  emulator as illegal. ai_hw_engineer's RTL has them.
- Device timing: reader, punch, typewriter and display take no time, so
  `ioh` waits never wait and the break request of a device without a
  completion pulse is raised at once. Programs that time themselves by a
  device (or by the 32 ms clock) run differently from the real machine.
- The display keeps no persistence, no aging and no screen; points are
  only recorded.
- No console panel beyond the test word and sense switches set before a
  run; no single-step, address stop or memory protection.
- The paper-tape reader has no ASCII mode (SIMH `attach -a`).

## Assumption ledger

| ID | Assumption | Why the docs don't settle it | How it is validated |
|---|---|---|---|
| A1 | `add` cleans a −0 result to +0; `sub` does not (so −0 − +0 = −0). `idx`/`isp` skip 777777 (+1 from 777776 gives +0). | The handbook describes the adder, not these corner results. | SIMH and the RTL agree; `handbook_arithmetic_edges` and 300 random programs against the RTL. |
| A2 | Devices complete within their IOT: a requested completion pulse arrives at once, and a reader word read without one sets the flag and requests a break at once. | The real devices are electromechanical; exact timing would need their speeds and the program's instruction times. | The program-visible results (tape copy, typewriter, keyboard, Spacewar!) equal the RTL's, whose own timing differs; programs that depend on device timing are out of scope (see above). |
| A3 | `isp` skips when the result's sign bit is 0 (+0 counts as positive). | The handbook says "positive". | SIMH and the RTL do the same; random programs. |
| A4 | The ASCII ↔ FIO-DEC tables are SIMH's, with its stand-ins for characters ASCII lacks. | The Flexowriter's type sphere is not ASCII. | Transcripts expected from the RTL's codes printed by ai_hw_engineer's `host/fiodec.py`, itself checked against SIMH's typewriter. |
| A5 | Unused opcodes stop the machine (SIMH stops on 00; on 05/06/17/36 only with STOP_INST). | The 1961 list just marks them unused. | ai_hw_engineer A9 and `test_illegal.py`; this emulator found the RTL running them as no-ops (failure note 2026-12-24 there). |
| A6 | The display's x and y are AC and IO bits 0–9 in one's complement around the centre, mapped to 0–1022 as SIMH does; a light-pen hit is a plot within 16 units of the pen. | The Type 30's analog deflection has no digital screen coordinates. | Spacewar!'s 72,818 points equal the RTL's (and SIMH's prefix). |
