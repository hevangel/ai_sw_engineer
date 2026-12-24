# pdp1_am29xx emulator test plan

| Level | What | Oracle | Command |
|---|---|---|---|
| Unit | tape formats (RIM, binary words, hex images), FIO-DEC both ways, error paths | handbook formats, SIMH's tables | `cargo test --lib` |
| Unit | one's complement edges: end-around carry, −0, overflow, `idx` wrap, `law i`, unused opcode | handbook; SIMH and the RTL agree | `cargo test --test replay handbook` |
| Replay | `oracle/transcripts/*.txt` through the library: keyboard echo, all typewriter codes with case and ribbon shifts | the RTL's typewriter codes, printed by ai_hw_engineer `host/fiodec.py` | `cargo test --test replay` |
| Original image | Spacewar! 3.1 RIM tape: the Type 30 point stream with no player input | the RTL's 72,818 points (`oracle/spacewar_points.txt`: count, hash, first 64) | `PDP1_SPACEWAR_RIM=... cargo test --test replay -- --ignored` |
| Cross-check | instruction traces of 11 directed programs, 300 random programs (gen_fuzz.py seeds 1–3), 427,328 Spacewar! instructions; Spacewar! points; typewriter codes; keyboard-driven core; reader-to-punch tape copy | the Am29xx RTL (primary oracle); disagreement is a finding | `AI_HW_ENGINEER=... scripts/compare_rtl.sh` |
| Generated image | compiled Rust title images | — | not possible yet: no PDP-1 code generator (ai_engineer#185) |

Hygiene: `cargo fmt -- --check` and `cargo clippy --all-targets -- -D warnings`.

Coverage gaps: the sequence break, light pen, control boxes and extend
mode have no directed test here, and the random programs do not use them.
Spacewar! reads the control word (with no input) and is the only program
that touches them. ai_hw_engineer's break test (`tests/sbs.pdp1`) has its
bench request breaks from the host, which this emulator has no hook for
yet; adding one and comparing is the next step.
