# CP/M emulator test plan

1. Placeholder: template replay tests pass (`cargo test`).
2. Real core: smoke .COM (llvm-z80/rust/smoke) output matches iz-cpm
   byte for byte; BDOS console/file functions vs Interface Guide cases.
3. Sign-off: title transcripts agree across this emulator, iz-cpm and
   a second CP/M emulator (RunCPM/z80pack) — shared iz80 core means
   this emulator + iz-cpm alone are one oracle, not two.
