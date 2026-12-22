# SigmaOS-debian-distro-info — Current Working & Connection Status

## Component

- **Name:** SigmaOS-debian-distro-info
- **Description:** debian-distro-info-compatible Debian release database query tool
- **Manifest:** `COMPONENT.toml`
- **Agent rules:** `AGENTS.md`

## Working status

- Implementation: Rust crate (`src/lib.rs` + `src/main.rs`), real working code — no stubs.
- Verification gates: `cargo build`, `cargo test`, `cargo clippy -- -D warnings`, `cargo fmt --check`.
- Tests: AAA-pattern integration tests under `tests/`; where the component mirrors a standard Unix tool, output is verified byte-identical against the reference implementation.

## Contract

- Provides:  `debian-distro-info`, `sigmaos-debian-distro-info`
- Depends on:  
- Interconnect hook: `tools-sigmaos.sh`

## Connection status

- Part of the SigmaOS multi-repository component ecosystem; single `main` branch per repository.
- Cross-component wiring is declared in `COMPONENT.toml` ([contract] provides/depends_on) and exercised through `tools-sigmaos.sh`.
- Gaps and next milestones are tracked in `COMPONENT.toml` ([maturity]) and the project wiki.

## Debian-track readiness (agent guide)

This component ships as a `sigmaos-*` `.deb` in the `trixie-sigmaos` apt
overlay: `scripts/build-deb.sh` builds it, `tests/build-deb.sh` verifies
control fields/payload, and the `deb-lintian` CI job gates on lintian
errors. Open release gates before it is "ready to use" on installed
systems:

1. **Signed publish** — the `.deb` must be ingested into the
   `trixie-sigmaos` reprepro suite by `SigmaOS-pkgs-deb`
   (`publish-deb.sh`) with a maintainer-held GPG signing key
   (`SIGMAOS_DEB_SIGN_KEY` from CI secrets, never committed).
2. **Repo hosting** — the suite must be served over HTTPS and referenced
   via `SIGMAOS_DEB_REPO_URL` when building the Debian live image.
3. **Installed-system verification** — `apt install sigmaos-*` on a
   clean trixie system; `piuparts` install/upgrade and `autopkgtest`
   smoke (`--help`, exit codes) are still TODO in CI.
4. **Parity upkeep** — keep differential tests vs the reference tool
   current as Debian point releases land; bump `COMPONENT.toml`
   `next_milestone` when a gate flips.

## AI agent rules for future development

See `AGENTS.md` — it is the authoritative rule set (build/test gates, no-unsafe, AAA tests,
GPL-3.0-or-later, SigmaOS identity, no upstream references, fail-fast, secure defaults).

## Debian-Edition Readiness

- [ ] The Debian edition identifies as trixie; this database must know the
      `trixie-sigmaos` overlay suite so tools reporting release/channel
      (distro-info, MOTD, update managers) stay truthful.
- [ ] Add a fixture test covering trixie + SigmaOS snapshot metadata.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Implemented`
- **Next milestone:** ubuntu/devuan/elxr distro-info CSV variants
- **Test evidence:** cargo test; 135/135 differential scenarios vs real debian-distro-info; tests/build-deb.sh PASS
- Declared next milestone: ubuntu/devuan/elxr distro-info CSV variants
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
