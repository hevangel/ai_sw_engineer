# llvm-z80 test plan

- Smoke: `scripts/run_tests.sh` builds rust/smoke to a CP/M `.COM` and
  runs it on external/iz-cpm; output diffed against expected values
  computed independently (338350 / 6765 / 142857 rem 1).
- Per title: oracle transcript replay on iz-cpm (documented ISA) plus
  size report vs SDCC equivalent where one exists.
- Backend bumps: smoke + all Z80 title suites green before pin moves;
  upstream lit suite is upstream's gate, not re-run here (recorded as
  not-run in report/qualification.md).
- Undocumented-opcode titles: second oracle required (iz80 z80test
  gaps recorded in spec/isa.md).
