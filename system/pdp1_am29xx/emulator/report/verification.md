# pdp1_am29xx emulator verification

## 2026-12-24

Toolchain: cargo 1.97.0. Oracle: ai_hw_engineer branch
`claude/wonderful-davinci-fekxb4` at the commit "system/pdp1_am29xx: unused
opcodes halt again; trace compare checks length", Verilator model
`system/pdp1_am29xx/work/obj/Vpdp1_am29xx`. Spacewar! 3.1 tape SHA-256
`de2fe6680b40bb67b0c3408b734e5d2cdb13a41683fd851aa9d1bbd758261a14`.

| Command | Result |
|---|---|
| `cargo test --release` | 5 library tests and 4 replay tests pass |
| `PDP1_SPACEWAR_RIM=... cargo test --release -- --include-ignored` | the Spacewar! point test also passes |
| `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` | clean |
| `scripts/compare_rtl.sh` (seeds 1 2 3) | directed: 11/11 traces identical; random: 300/300 identical; Spacewar!: 427,328 instructions identical, all 72,818 RTL display points identical in order; typewriter 131 codes, keyboard core, 8,331 punched frames identical |
| `platform/scripts/run_image.sh emulator ...echo.rim ...001_echo.txt` | prints the transcript's expected line |

Finding: the first cross-check run disagreed on 79 of 300 random programs.
The emulator halted on `xct` of an unused opcode (00 with the indirect
bit), as SIMH does; the RTL ran on. The RTL sent unused opcodes to a
microaddress since taken by its DECtape handler. Fixed in ai_hw_engineer
with a new directed test and a length check in its SIMH trace compare
(its failure note 2026-12-24, illegal opcodes); the 300 programs now
agree.

Not run: SIMH directly against this emulator (its Spacewar! points are a
prefix of the RTL's stream, which this emulator matches); sequence-break,
light-pen and control-box directed tests; any compiled image.
