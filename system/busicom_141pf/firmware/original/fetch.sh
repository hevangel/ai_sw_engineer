#!/usr/bin/env bash
# Extract the original 1280-byte ROM from the pinned external/busicom source
# into this folder (gitignored) and check its SHA-256 against provenance.md.
#
#   fetch.sh [out.bin]     (default: ./rom_141pf_combined.bin next to this script)
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../../../.." && pwd)"
out="${1:-$here/rom_141pf_combined.bin}"
src="$root/external/busicom/src/lib.rs"
[[ -f $src ]] || { echo "ERROR: $src missing (git submodule update --init external/busicom)" >&2; exit 1; }
python3 - "$src" "$out" <<'EOF'
import re, sys, pathlib
s = pathlib.Path(sys.argv[1]).read_text()
body = s[s.index("const ROM"):]
body = re.sub(r"//.*", "", body[body.index("= [") + 3:body.index("];")])
pathlib.Path(sys.argv[2]).write_bytes(
    bytes(int(t, 0) for t in re.findall(r"0x[0-9A-Fa-f]+|\b\d+\b", body)))
EOF
echo "c6af325d64b0895a8c6f7298e5443bbf5814783fabd6a1bcd2df08a9bec2ceb7  $out" | sha256sum -c -
