# SigmaOS-sbuild

Clean-room package chroot builder for SigmaOS (`trixie`, `trixie-sigmaos`).

- Validates pinned suites (rejects floating `stable`/`testing`/`unstable`), target architectures (`amd64`, `arm64`, `riscv64`, `i386`, `all`), `.dsc` path-traversal safety, and `SOURCE_DATE_EPOCH`.
- Generates deterministic `unshare`/`schroot` build plans with `--dry-run` and `--json` output.
- `#![forbid(unsafe_code)]`, `GPL-3.0-or-later`.
