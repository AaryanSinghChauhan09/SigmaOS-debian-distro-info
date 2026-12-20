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

- Provides:  debian-distro-info  sigmaos-debian-distro-info
- Depends on:  
- Interconnect hook: `tools-sigmaos.sh`

## Connection status

- Part of the SigmaOS multi-repository component ecosystem; single `main` branch per repository.
- Cross-component wiring is declared in `COMPONENT.toml` ([contract] provides/depends_on) and exercised through `tools-sigmaos.sh`.
- Gaps and next milestones are tracked in `COMPONENT.toml` ([maturity]) and the project wiki.

## AI agent rules for future development

See `AGENTS.md` — it is the authoritative rule set (build/test gates, no-unsafe, AAA tests,
GPL-3.0-or-later, SigmaOS identity, no upstream references, fail-fast, secure defaults).

## Debian-Edition Readiness

- [ ] The Debian edition identifies as trixie; this database must know the
      `trixie-sigmaos` overlay suite so tools reporting release/channel
      (distro-info, MOTD, update managers) stay truthful.
- [ ] Add a fixture test covering trixie + SigmaOS snapshot metadata.
