# Release Packaging: SuratEntrier (Single Binary per OS)

SuratEntrier compiles to a single standalone desktop executable per OS with zero installer, zero Node/WebView, and zero sidecar PDF helper libraries (PDF rendering uses pure-Rust `hayro` compiled directly into the binary).

## Baseline (Step 2)

Before Task 9 execution: `target/release/surat_entrier` did not exist.

## Build Hosts

| Target | Artifact Name | Executable Name | Build Host |
|---|---|---|---|
| Linux x86_64 | `SuratEntrier-linux-x86_64.zip` | `surat_entrier` | Local ThinkPad (Linux x86_64, `rustc 1.99.1`) |
| Windows x86_64 | `SuratEntrier-windows-x86_64.zip` | `SuratEntrier.exe` | Native Windows host or GitHub Actions `windows-latest` (cross-compiling GUI from Linux is out of scope for v1) |
| macOS arm64 / x86_64 | `SuratEntrier-macos-<arch>.zip` | `SuratEntrier` | Native macOS host or GitHub Actions `macos-latest` |

## Build & Package Commands

### Linux (ThinkPad)
```bash
./scripts/package-linux.sh
```
Produces `output/SuratEntrier-linux-x86_64.zip` containing stripped `surat_entrier` + `README.md`.

### Windows (PowerShell on Windows host)
```powershell
cargo build --release --bin surat_entrier
Copy-Item target\release\surat_entrier.exe SuratEntrier.exe
Compress-Archive -Path SuratEntrier.exe, README.md -DestinationPath output\SuratEntrier-windows-x86_64.zip -Force
```

### macOS (on macOS host)
```bash
cargo build --release --bin surat_entrier
strip target/release/surat_entrier
cp target/release/surat_entrier SuratEntrier
zip -j output/SuratEntrier-macos-$(uname -m).zip SuratEntrier README.md
```

## Release Verification Checklist

- [x] Linux x86_64 (verified 2026-12-08 on ThinkPad): stripped binary `27 MB`, zip `output/SuratEntrier-linux-x86_64.zip` (`11 MB`), `ldd` links only `libc.so.6`, `libm.so.6`, `libgcc_s.so.1` (zero WebView/GTK/Pdfium/Poppler runtime deps). Unzipped to a fresh `/tmp` directory, launched `./surat_entrier` directly -> opened cleanly, loaded real Excel + PDF, rendered PDF page 1 cleanly with zero install step.
- [ ] Windows x86_64: pending native Windows build host (cross-compiling GUI from Linux is out of scope for v1).
- [ ] macOS: pending native macOS build host.
