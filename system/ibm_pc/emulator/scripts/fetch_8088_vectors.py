#!/usr/bin/env python3
"""Fetch the SingleStepTests/8088 V2 vectors (physical NMOS 8088, MIT licence)
at the pinned commit into a local directory, and check every file against the
git blob SHA-1 the pinned commit's tree lists for it
(oracle/silicon_8088_v2.blobs). Nothing fetched here may be committed.

    system/ibm_pc/emulator/scripts/fetch_8088_vectors.py DIR
    export I8088_VECTORS=DIR
    cargo test --release --test silicon_8088 -- --ignored --nocapture

Files already present with the right blob id are not downloaded again.
About 900 MB. Run with python3 -I. Standard library only.
"""

import hashlib
import sys
import urllib.request
from pathlib import Path

COMMIT = "8c57917bdb99550f4e3a1f90cef0d0f499f6aaf9"
BASE = f"https://raw.githubusercontent.com/SingleStepTests/8088/{COMMIT}/v2/"
MANIFEST = Path(__file__).resolve().parent.parent / "oracle" / "silicon_8088_v2.blobs"


def blob_id(data: bytes) -> str:
    """The git object id of a file's contents."""
    return hashlib.sha1(b"blob %d\0" % len(data) + data).hexdigest()


def manifest() -> list[tuple[str, str]]:
    rows = []
    for line in MANIFEST.read_text().splitlines():
        if line and not line.startswith("#"):
            blob, name = line.split()
            rows.append((blob, name))
    return rows


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    bad = 0
    rows = manifest()
    for i, (blob, name) in enumerate(rows, 1):
        path = out / name
        if path.exists() and blob_id(path.read_bytes()) == blob:
            continue
        with urllib.request.urlopen(BASE + name, timeout=120) as r:
            data = r.read()
        got = blob_id(data)
        if got != blob:
            bad += 1
            print(f"{name}: MISMATCH (got blob {got}, want {blob})", file=sys.stderr)
            continue
        path.write_bytes(data)
        print(f"[{i}/{len(rows)}] {name} {len(data)} bytes ok")
    print(f"{len(rows) - bad} of {len(rows)} files ok in {out}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
