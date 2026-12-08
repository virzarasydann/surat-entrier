#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
export PATH="$HOME/.cargo/bin:$PATH"

ARCH="$(uname -m)"
OUT_DIR="$ROOT/output"
STAGE_DIR="$(mktemp -d)"
trap 'rm -rf "$STAGE_DIR"' EXIT

cargo build --release --bin surat_entrier
cp "$ROOT/target/release/surat_entrier" "$STAGE_DIR/surat_entrier"
strip "$STAGE_DIR/surat_entrier"
cp "$ROOT/README.md" "$STAGE_DIR/README.md"

mkdir -p "$OUT_DIR"
ZIP_PATH="$OUT_DIR/SuratEntrier-linux-${ARCH}.zip"
rm -f "$ZIP_PATH"

python3 - "$STAGE_DIR" "$ZIP_PATH" <<'PY'
import os, sys, zipfile
stage, out_zip = sys.argv[1], sys.argv[2]
with zipfile.ZipFile(out_zip, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    for fname in ["surat_entrier", "README.md"]:
        full = os.path.join(stage, fname)
        info = zipfile.ZipInfo(fname)
        st = os.stat(full)
        info.external_attr = (st.st_mode & 0xFFFF) << 16
        with open(full, "rb") as f:
            z.writestr(info, f.read(), compress_type=zipfile.ZIP_DEFLATED)
PY

ls -lh "$STAGE_DIR/surat_entrier" "$ZIP_PATH"
