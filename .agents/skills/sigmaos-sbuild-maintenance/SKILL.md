---
name: sigmaos-sbuild-maintenance
description: Maintenance rules, current status, competitor gap analysis, and verification gates for SigmaOS-sbuild.
---

# SigmaOS-sbuild — Component Maintenance Skill

Use this skill whenever modifying `SigmaOS-sbuild` code, tests, manifests, or documentation.

## 1. Component Identity

| Field | Value |
|-------|-------|
| **Name** | `SigmaOS-sbuild` |
| **Kebab** | `sbuild` |
| **Description** | Clean-room Debian package chroot builder |
| **Version** | 0.1.0 |
| **Kind** | component |
| **Category** | Package Management |
| **Language** | rust |
| **License** | GPL-3.0-or-later |
| **Tier** | Tier 2 |
| **Provides** | sbuild, chroot-builder |
| **Depends on** | None declared |

## 2. Current Status

- **Working State:** Implemented — see `src/lib.rs` + `src/main.rs`; domain logic is real, not scaffold.
- **Maturity:** Beta
- **Test Evidence:** 4 AAA tests (suite/arch/dsc validation, plan determinism, shell-script rendering); fmt/clippy clean.
- **Next Milestone:** Real chroot backend execution and .dsc/.changes ingestion
- **CI Workflows:** see `.github/workflows/`
- **Git State:** `main`, pushed to origin.

## 3. Rules & Guidelines

### 3.1 Non-Negotiable Directives (all SigmaOS repos)

- **SigmaOS Identity Only:** No upstream distro names, trademarks, or project references in shipped code, CLI output, comments, or UI strings. Internal skills and gap matrices may name competitors for benchmarking only.
- **No Demo, No Stub:** Every scaffold, `todo!()`, `unimplemented!()`, or dummy output must be real, tested, production-ready code before the work is considered done.
- **No Unsafe Code:** Rust crates enforce `#![forbid(unsafe_code)]` at the crate root. Exceptions only for kernel/driver/FFI crates with explicit, justified, reviewed `unsafe` blocks.
- **GPL-3.0-or-later:** All SigmaOS components carry `GPL-3.0-or-later`. Never introduce an incompatible license or strip license headers.
- **Zero Hardcoded Secrets:** No API keys, tokens, passwords, or private keys in source, configuration files, or logs.

### 3.2 Component-Specific Rules

- **Clean-room guarantee:** builds run in a chroot with only declared build-deps; the plan must be deterministic for a given input set.
- **Input validation:** suite/arch/dsc fields are validated before any plan is emitted; reject unknown arches and empty suites.
- **Script rendering:** generated build scripts are shell-quoted; paths with spaces/metachars must round-trip safely.

### 3.3 Build & Test Commands

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo build
cargo test
```

Gates are offline-safe. AAA pattern mandatory for new tests; failure/malformed-input paths must be covered.

### 3.4 Competitor Gap Analysis

| Capability | Reference (Debian sbuild, pbuilder, cowbuilder, OBS build service) | SigmaOS-sbuild |
|---|---|---|
| Plan generation | sbuild | implemented | deterministic plan + script render |
| Input validation | dpkg-architecture | implemented | suite/arch/dsc checks |
| Chroot execution | schroot/pbuilder | missing | next milestone |
| .changes ingestion | dput/dpkg-genchanges | missing | next milestone |

### 3.5 Security & Documentation Notes

- Fail-fast errors; no silent fallback to insecure defaults.
- Destructive operations default to dry-run where applicable.
- Docs live in `README.md` + GitHub Wiki; keep `docs/` minimal.

## 4. Verification Checklist Before Commit

- [ ] `cargo fmt --all -- --check` clean
- [ ] `cargo clippy --all-targets --all-features -- -D warnings` clean
- [ ] `cargo test` green (AAA tests for every new path)
- [ ] `COMPONENT.toml` maturity/test_evidence updated
- [ ] `STATUS.md` / `AI-AGENT-STATUS.md` regenerated
- [ ] Commit on `main`, push `origin main`
