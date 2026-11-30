#!/usr/bin/env bash
# Run every emulator check and print one line per check:
#   PASS <name> <detail> | FAIL <name> see <log> | SKIP <name> <reason>
# Full output goes to build/gate/<name>.log (repo root). Exit 1 if any FAIL.
#
#   system/busicom_141pf/emulator/scripts/gate.sh
#
# Env: BUSICOM_ROM       original 1280-byte ROM (default: extracted by
#                        firmware/original/fetch.sh into build/gate/rom.bin)
#      BUSICOM_FIRMWARE  compiled xl-board image; enables the `compiled` checks
#      JOBS              worker processes (default: nproc)
set -uo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
emu="$(cd "$here/.." && pwd)"
sys="$(cd "$emu/.." && pwd)"
root="$(cd "$sys/../.." && pwd)"
out="$root/build/gate"
mkdir -p "$out"
cd "$root"
export TMPDIR="$out"
jobs="${JOBS:-$(nproc)}"
manifest="$emu/Cargo.toml"
exe="$emu/target/release/busicom-emulator"
sweep="$emu/target/release/examples/drum_sweep"
scripts="$sys/platform/scripts"
oracle="$sys/firmware/oracle"
failed=0

# check NAME DETAIL-REGEX COMMAND...: run COMMAND with its output in the log;
# on success print PASS with the last log line matching DETAIL-REGEX.
check() {
    local name=$1 detail=$2; shift 2
    local log="$out/$name.log"
    if "$@" > "$log" 2>&1; then
        echo "PASS $name $(grep -E "$detail" "$log" | tail -1 | sed 's/^ *//')"
    else
        echo "FAIL $name see $log"
        failed=1
    fi
}

rom="${BUSICOM_ROM:-$out/rom.bin}"
if [[ ! -f $rom ]]; then
    bash "$sys/firmware/original/fetch.sh" "$rom" > "$out/rom.log" 2>&1 \
        || { echo "FAIL rom see $out/rom.log"; exit 1; }
fi

check build 'Finished' cargo build --release --manifest-path "$manifest" --bins --examples
check test 'test result: ok\. [1-9]' cargo test --release --manifest-path "$manifest"
check fmt '.' bash -c "cargo fmt --manifest-path '$manifest' -- --check && echo formatted"
check clippy 'Finished' cargo clippy --release --manifest-path "$manifest" --all-targets -- -D warnings

python3 "$scripts/build_schedule.py" "$oracle/manual_examples.json" -o "$out/manual.sched" > /dev/null
python3 "$scripts/build_schedule.py" "$oracle/random_calculator_tests.json" -o "$out/random.sched" > /dev/null

manual() {  # image trace [--ram N]
    "$scripts/run_sharded.sh" "$exe" "$1" "$out/manual.sched" "$2" -j "$jobs" "${@:3}" \
        && bash "$scripts/compare.sh" "$2"
}
random() {  # image trace [--ram N]
    "$scripts/run_sharded.sh" "$exe" "$1" "$out/random.sched" "$2" -j "$jobs" "${@:3}" \
        && python3 "$scripts/compare_oracle.py" "$2" "$oracle/random_calculator_tests.json"
}
sweep42() {  # image [--ram N]
    "$sweep" "$1" "$out/manual.sched" "$oracle/rom_port_trace.txt" \
        --example 4-2 --stride 37 --jobs "$jobs" "${@:2}"
}

check manual 'PASS' manual "$rom" "$out/manual.trace"
check random 'PASS' random "$rom" "$out/random.trace"
check sweep 'SWEEP' sweep42 "$rom"

if [[ -n ${BUSICOM_FIRMWARE:-} ]]; then
    check compiled-manual 'PASS' manual "$BUSICOM_FIRMWARE" "$out/compiled_manual.trace" --ram 16
    check compiled-random 'PASS' random "$BUSICOM_FIRMWARE" "$out/compiled_random.trace" --ram 16
    check compiled-sweep 'SWEEP' sweep42 "$BUSICOM_FIRMWARE" --ram 16
else
    echo "SKIP compiled BUSICOM_FIRMWARE not set"
fi
exit "$failed"
