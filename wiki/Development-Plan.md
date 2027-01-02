# SigmaOS-debian-distro-info — Development Plan

> **Last Updated:** 2027-01-02 · **Domain:** CLI Utilities, Coreutils, Developer Tools & Libraries · **Maturity:** `Implemented`

## 1. Current State & Contract

- **Description:** debian-distro-info-compatible Debian release database query tool
- **Language / Scope:** `Rust` (2 source files, 996 non-empty LOC, 2 test files)
- **Provides:** `debian-distro-info`, `sigmaos-debian-distro-info`
- **Depends On:** None declared
- **Test Evidence:** cargo test; 135/135 differential scenarios vs real debian-distro-info; tests/build-deb.sh PASS

## 2. Open-Source OS Parity Benchmarks

External distributions are referenced strictly as engineering benchmarks; shipped `SigmaOS-debian-distro-info` code and docs remain 100% SigmaOS-branded (`GPL-3.0-or-later`).

- **Fleet Domain Benchmarks:** GNU/BSD coreutils, ripgrep/fd (zero-alloc streaming), git/Jujutsu, cargo-nextest, POSIX/SUSv4.
- **Debian / Stable Baseline:** Debian `coreutils` / `util-linux` / `debianutils` and GNU (`gitGNU`) `binutils`/`gcc`/`gdb`/`make`/`autotools` POSIX/SUSv4 flag, exit-code, and manpage discipline
- **Cross-Distro Inspiration:** Linux Mint clear human-readable diagnostics, `--help`/`--json` consistency, and safe defaults
- **Domain Engineering Rule:** Stream large inputs with bounded memory, decouple `lib.rs` from `main.rs`, and test invalid flags/pipes.

## 3. Phased Development Roadmap

### Phase 1 — Active Milestone
- ubuntu/devuan/elxr distro-info CSV variants

### Phase 2 — Open-Source OS Parity & Hardening
- Ensure `tests/` CLI integration tests cover `--help`, invalid flags, and edge cases.
- Keep `README.md`, `STATUS.md`, and `wiki/` aligned with implemented flags only.

### Phase 3 — Fleet Integration & Release Readiness
- Keep `COMPONENT.toml` (`provides`/`depends_on`) and `tools-sigmaos.sh` synced with `SigmaOS/COMPONENTS.toml`.
- Maintain AAA + FIRST unit and `tests/` CLI integration tests (including deterministic failure-path tests).
- Sync `STATUS.md`, `CHANGELOG.md`, and `wiki/` to `origin/main` and `<repo>.wiki.git`.

## 4. Verification Gate

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo build
cargo test
```

## 5. See Also

- [Home](Home.md)
- [README](../README.md) · [STATUS](../STATUS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [Future Plan: Linux & BSD Parity](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki/Future-Plan-Linux-and-BSD-Parity)
- [Competitor Parity & Gap Matrix](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki/Competitor-Parity-And-Gap-Matrix)
