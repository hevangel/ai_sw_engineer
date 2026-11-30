#!/usr/bin/env bash
# Run a schedule on busicom-emulator split per example over N processes and
# concatenate the traces in schedule order.
#   run_sharded.sh <emulator> <image> <schedule> <out_trace> [--ram N] [-j N]
set -euo pipefail
exe=$1 image=$2 sched=$3 out=$4; shift 4
ram=(); jobs=$(nproc)
while (($#)); do case $1 in --ram) ram=(--ram "$2"); shift 2;; -j) jobs=$2; shift 2;; *) echo "bad arg $1" >&2; exit 2;; esac; done
tmp=$(mktemp -d "${TMPDIR:-/tmp}/shard.XXXXXX"); trap 'rm -rf "$tmp"' EXIT
awk -v n="$jobs" -v d="$tmp" 'BEGIN{e=-1} /^#EXAMPLE/{e++} e>=0{print > (d "/s" (e%n))}' "$sched"
pids=()
for ((i=0;i<jobs;i++)); do [[ -f $tmp/s$i ]] || continue
  "$exe" "${ram[@]}" "$image" "$tmp/s$i" > "$tmp/t$i" & pids+=($!); done
for p in "${pids[@]}"; do wait "$p"; done
# restore schedule order: shard i holds examples i, i+n, i+2n, ...
python3 - "$tmp" "$jobs" "$out" <<'EOF'
import sys, pathlib
d, n, out = pathlib.Path(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
blocks = {}
for i in range(n):
    p = d / f"t{i}"
    if not p.exists(): continue
    cur = None
    for line in p.read_text().splitlines():
        if line.startswith("#EXAMPLE"): cur = []; blocks.setdefault(i, []).append(cur)
        if cur is not None: cur.append(line)
lines = []
for k in range(max(len(v) for v in blocks.values())):
    for i in range(n):
        if i in blocks and k < len(blocks[i]): lines += blocks[i][k]
pathlib.Path(out).write_text("\n".join(lines) + "\n")
EOF
