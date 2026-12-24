#!/usr/bin/env bash
# Cross-check the PDP-1 Rust emulator against the Am29xx RTL in ai_hw_engineer
# (the primary oracle), instruction by instruction and device by device.
#
# Usage: AI_HW_ENGINEER=/path/to/ai_hw_engineer ./scripts/compare_rtl.sh [FUZZ_SEEDS]
# Needs that repository's PDP-1 model built (system/pdp1_am29xx/scripts/build_sim.sh)
# and python3 for its assembler. FUZZ_SEEDS defaults to "1 2 3" (100 programs each).
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
HW="${AI_HW_ENGINEER:-$HERE/../../../../ai_hw_engineer}"
H="$HW/system/pdp1_am29xx"
RTL="$H/work/obj/Vpdp1_am29xx"
SEEDS="${1:-1 2 3}"
[[ -x $RTL ]] || { echo "ERROR: $RTL not built (run $H/scripts/build_sim.sh)" >&2; exit 1; }
W="$HERE/target/compare_rtl"
rm -rf "$W"; mkdir -p "$W"
cargo build --release --quiet --manifest-path "$HERE/Cargo.toml"
EMU="$HERE/target/release/pdp1_am29xx-emulator"
fail=0

# Trace of one image on both; the RTL trace has a seventh column (microcycles).
same_trace() { # name hex [extra RTL args...]
    local n=$1 hex=$2; shift 2
    "$RTL" --batch --image "$hex" --trace "$W/$n.rtl" --max-micro 400000 "$@" > /dev/null
    "$EMU" run --hex "$hex" --start 0 --trace "$W/$n.emu" --max 100000 > /dev/null || true
    cut -d' ' -f1-6 "$W/$n.rtl" | cmp -s - "$W/$n.emu"
}

echo "== directed programs"
for t in smoke arith logic shift jumps skip index operate flags eac demo; do
    python3 "$H/scripts/pdp1asm.py" "$H/tests/$t.pdp1" --hex "$W/$t.hex" --listing /dev/null > /dev/null
    if same_trace "$t" "$W/$t.hex"; then echo "$t: $(wc -l < "$W/$t.emu") instructions identical"
    else echo "$t: FAIL"; fail=1; fi
done

echo "== random programs (gen_fuzz.py)"
for seed in $SEEDS; do
    D="$W/fuzz_$seed"; mkdir -p "$D"
    python3 "$H/scripts/gen_fuzz.py" "$D" 100 "$seed" > /dev/null
    ok=0; bad=0
    for f in "$D"/*.pdp1; do
        n=$(basename "${f%.pdp1}")
        python3 "$H/scripts/pdp1asm.py" "$f" --hex "$D/$n.hex" --listing /dev/null > /dev/null
        if same_trace "fuzz_${seed}_$n" "$D/$n.hex"; then ok=$((ok + 1)); else bad=$((bad + 1)); echo "  $n differs"; fi
    done
    echo "seed $seed: $ok of 100 programs identical"
    [[ $bad -eq 0 ]] || fail=1
done

echo "== Spacewar! 3.1 (RIM loader deposited, rest of the tape through rpb)"
python3 - "$H/tests/data/spacewar.rim" "$W" <<'PY'
import sys, pathlib
tape, w = pathlib.Path(sys.argv[1]).read_bytes(), pathlib.Path(sys.argv[2])
words, cur, n, off = [], 0, 0, 0
for i, b in enumerate(tape):
    if b & 0o200:
        cur = (cur << 6) | (b & 0o77); n += 1
        if n == 3:
            words.append(cur); cur = 0; n = 0
            if len(words) == 43:
                off = i + 1; break
(w / "sw_tail.rim").write_bytes(tape[off:])
lines = ["0 %o" % 0o607751] + ["%o %o" % (words[k] & 0o7777, words[k + 1]) for k in range(0, 42, 2)]
(w / "sw.hex").write_text("\n".join(lines) + "\n")
PY
"$RTL" --batch --image "$W/sw.hex" --tape "$W/sw_tail.rim" --max-micro 8000000 --trace "$W/sw.rtl" > /dev/null
n=$(wc -l < "$W/sw.rtl")
"$EMU" run --hex "$W/sw.hex" --tape "$W/sw_tail.rim" --start 0 --max "$n" --trace "$W/sw.emu" > /dev/null || true
if cut -d' ' -f1-6 "$W/sw.rtl" | cmp -s - "$W/sw.emu"; then echo "spacewar trace: $n instructions identical"
else echo "spacewar trace: FAIL"; fail=1; fi
"$RTL" --batch --image "$W/sw.hex" --tape "$W/sw_tail.rim" --max-micro 40000000 --dpy "$W/sw.rtl.dpy" > /dev/null
"$EMU" run --rim "$H/tests/data/spacewar.rim" --max 20000000 --dpy "$W/sw.emu.dpy" > /dev/null || true
np=$(wc -l < "$W/sw.rtl.dpy")
# The RTL exports intensity bits 0-2 of the pulse; compare the same bits.
awk -v n="$np" 'NR <= n {print $1, $2, $3 % 8}' "$W/sw.emu.dpy" > "$W/sw.emu.dpy3"
if cmp -s "$W/sw.emu.dpy3" "$W/sw.rtl.dpy" && [[ $np -gt 10000 ]]; then
    echo "spacewar display: all $np RTL points identical in order"
else echo "spacewar display: FAIL"; fail=1; fi

echo "== typewriter, keyboard, reader and punch"
for t in tty kbd; do
    python3 "$H/scripts/pdp1asm.py" "$H/tests/$t.pdp1" --hex "$W/$t.hex" --listing /dev/null > /dev/null
done
"$RTL" --batch --image "$W/tty.hex" --tty "$W/tty.rtl" --max-micro 2000000 > /dev/null
"$EMU" run --hex "$W/tty.hex" --start 0 --tty "$W/tty.emu" > /dev/null
if cmp -s "$W/tty.rtl" "$W/tty.emu"; then echo "tty: $(wc -c < "$W/tty.emu") codes identical"; else echo "tty: FAIL"; fail=1; fi
TEXT=$'Hello, World 123 (a+b)=c; x|y\r'
"$RTL" --batch --image "$W/kbd.hex" --kbd "$TEXT" --max-micro 40000000 --memout "$W/kbd.rtl" > /dev/null
"$EMU" run --hex "$W/kbd.hex" --start 0 --kbd "$TEXT" --memout "$W/kbd.emu" > /dev/null
same_words() { python3 -c 'import sys; a, b = (open(f).read().split() for f in sys.argv[1:]); sys.exit(0 if a == b and any(int(x, 8) for x in a) else 1)' "$1" "$2"; }
if same_words "$W/kbd.rtl" "$W/kbd.emu"; then echo "kbd: core identical after typing"; else echo "kbd: FAIL"; fail=1; fi
# tests/ptr.pdp1 copies the Spacewar! tape: 300 frames by rpa, 1000 words by
# rpb i, the rest but one by rpb/rrb (the counts test_ptr.py patches in).
python3 - "$H" "$W" <<'PY'
import sys, pathlib
h, w = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
tape = (h / "tests/data/spacewar.rim").read_bytes()
na, nb = 300, 1000
nc = sum(1 for b in tape[na:] if b & 0o200) // 3 - nb - 1
src = (h / "tests/ptr.pdp1").read_text()
for k, v in (("na", na), ("nb", nb), ("nc", nc)):
    src = src.replace(f"{k}:     .word 0", f"{k}:     .word 0o{v:o}")
(w / "ptr.pdp1").write_text(src)
(w / "ptr.tape").write_bytes(tape)
PY
python3 "$H/scripts/pdp1asm.py" "$W/ptr.pdp1" --hex "$W/ptr.hex" --listing /dev/null > /dev/null
"$RTL" --batch --image "$W/ptr.hex" --tape "$W/ptr.tape" --ptp "$W/ptr.rtl" --max-micro 50000000 > /dev/null
"$EMU" run --hex "$W/ptr.hex" --start 0 --tape "$W/ptr.tape" --ptp "$W/ptr.emu" --max 50000000 > /dev/null
if cmp -s "$W/ptr.rtl" "$W/ptr.emu"; then echo "ptr/ptp: $(wc -c < "$W/ptr.emu") punched frames identical"; else echo "ptr/ptp: FAIL"; fail=1; fi

if [[ $fail -eq 0 ]]; then echo "PASS: emulator agrees with the RTL"; else echo "FAIL: emulator and RTL differ"; fi
exit $fail
