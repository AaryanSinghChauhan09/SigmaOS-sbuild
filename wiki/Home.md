# SigmaOS-sbuild

Clean-room package chroot builder for SigmaOS (`trixie-sigmaos`).

## Architecture
- `src/lib.rs`: suite pinning, `.dsc` validation, `SOURCE_DATE_EPOCH` / `DEB_BUILD_OPTIONS` planner, JSON serialization.
- `src/main.rs`: `sigmaos-sbuild` CLI (`--suite`, `--arch`, `--backend`, `--jobs`, `--epoch`, `--nocheck`, `--dry-run`, `--json`).
- `tests/sbuild_tests.rs`: 3 AAA integration tests.
