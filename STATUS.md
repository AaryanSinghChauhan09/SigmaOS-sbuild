# SigmaOS-sbuild — Status, Connections & AI Agent Rules

> **Last Inspected:** 2026-12-23 · **License:** `GPL-3.0-or-later` · **Maturity:** `Scaffold`

## 1. Current Working Status

- **Description:** Clean-room Debian package chroot builder for SigmaOS
- **Category / Domain:** `system` (Package Management & Distro Parity)
- **Primary Language:** `Rust` · **Source Files:** 2 (304 non-empty LOC) · **Dedicated Test Files:** 1
- **Rust Safety Guard (`#![forbid(unsafe_code)]`):** Yes

## 2. Connections

- **Provides:** `sbuild`, `chroot-builder`
- **Depends On:** None declared

## 3. AI Agent Rules & Competitor Parity

- Read `.agents/skills/sigmaos-sbuild-maintenance/SKILL.md` before making changes.
- **Comparable Open-Source OS Benchmarks:** Arch pacman/libalpm + AUR, Debian trixie dpkg/apt/deb822/sbuild/lintian/piuparts/autopkgtest, LMDE/Mint apt-mint, NixOS declarative manifests, Fedora dnf, openSUSE zypper, FreeBSD pkg.
- Follow SigmaOS engineering standards: no stubs, SigmaOS identity only, single `main` branch, zero hardcoded secrets, AAA + FIRST tests.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Beta`
- **Next milestone:** Hardware and runtime integration
- **Test evidence:** cargo test: 4 AAA tests (suite/arch/dsc validation, plan determinism, shell-script rendering); cargo clippy -D warnings clean; cargo fmt --check clean
- Declared next milestone: Hardware and runtime integration
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
