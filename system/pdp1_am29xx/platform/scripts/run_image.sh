#!/usr/bin/env bash
# Run a target image on a pdp1_am29xx simulator, feeding one oracle transcript's inputs.
# Usage: run_image.sh <primary|secondary|emulator> <image.bin> <input_transcript.txt>
# Writes the observed outputs to stdout in transcript format ("< hex bytes").
#
# primary   -> RTL/ISS in $AI_HW_ENGINEER (see ../README.md for the build used)
# secondary -> third-party emulator under external/
# emulator  -> this system's ../../emulator CLI (host Rust system emulator)
set -euo pipefail

sim="${1:?sim}"; image="${2:?image}"; transcript="${3:?transcript}"
# The image is a paper tape whose first section is in RIM format.
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
case "$sim" in
    emulator)
        manifest="$here/../../emulator/Cargo.toml"
        exec cargo run --quiet --release --manifest-path "$manifest" --bin pdp1_am29xx-emulator -- "$image" "$transcript"
        ;;
    *)
        # The RTL takes the same tapes (ai_hw_engineer tests/*.py); a
        # transcript driver for it is not written yet. See
        # ../../emulator/scripts/compare_rtl.sh for the RTL cross-check.
        echo "ERROR: run_image.sh $sim is not implemented for pdp1_am29xx (use emulator)" >&2
        exit 2
        ;;
esac
