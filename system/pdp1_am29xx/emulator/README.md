# pdp1_am29xx Rust system emulator

Host Rust library and headless executables for the DEC PDP-1 that
ai_hw_engineer builds from Am29xx bit slices: processor, 4K–64K core,
paper-tape reader and punch, typewriter, Type 30 display, Spacewar! control
boxes and the one-channel sequence break. Status: runs Spacewar! 3.1 from
its RIM tape and agrees with the RTL instruction by instruction (see
[report/verification.md](report/verification.md)).

From the repository root:

```bash
cargo build --release --manifest-path system/pdp1_am29xx/emulator/Cargo.toml
```

Replay a transcript (the tape is READ IN, typed input goes to the keyboard):

```bash
cargo run --release --manifest-path system/pdp1_am29xx/emulator/Cargo.toml --bin pdp1_am29xx-emulator -- \
  system/pdp1_am29xx/emulator/oracle/images/echo.rim system/pdp1_am29xx/emulator/oracle/transcripts/001_echo.txt
```

Run a tape and record what the machine does (`--help` lists the options):

```bash
cargo run --release --manifest-path system/pdp1_am29xx/emulator/Cargo.toml --bin pdp1_am29xx-emulator -- \
  run --rim /path/to/spacewar.rim --max 20000000 --dpy /tmp/points.txt
```

Paper-tape and FIO-DEC tools (`pdp1-tape`): `rim2hex`, `hex2rim`, `words`,
`split`, `totext`, `fromtext`.

```bash
cargo run --release --manifest-path system/pdp1_am29xx/emulator/Cargo.toml --bin pdp1-tape -- \
  rim2hex system/pdp1_am29xx/emulator/oracle/images/tty.rim
```

Historical tapes are not distributed; see the catalog in
[../README.md](../README.md).

```bash
cargo test --manifest-path system/pdp1_am29xx/emulator/Cargo.toml
PDP1_SPACEWAR_RIM=/path/to/spacewar.rim cargo test --manifest-path system/pdp1_am29xx/emulator/Cargo.toml -- --include-ignored
cargo fmt --manifest-path system/pdp1_am29xx/emulator/Cargo.toml -- --check
cargo clippy --manifest-path system/pdp1_am29xx/emulator/Cargo.toml --all-targets -- -D warnings
AI_HW_ENGINEER=/path/to/ai_hw_engineer system/pdp1_am29xx/emulator/scripts/compare_rtl.sh
```

- [spec/spec.md](spec/spec.md): machine contract, dependencies, unsupported hardware, assumption ledger
- [plans/testplan.md](plans/testplan.md): verification levels and commands
- [report/verification.md](report/verification.md): dated verification record
