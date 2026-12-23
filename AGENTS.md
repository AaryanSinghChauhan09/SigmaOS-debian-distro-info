# AGENTS.md — SigmaOS-debian-distro-info

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Rules

- No unsafe code (`#![forbid(unsafe_code)]` applies via crate policy).
- No hardcoded secrets — env vars or secret manager only.
- GPL-3.0-or-later. SigmaOS identity only.
- Single `main` branch; feature branches only for work needing tests.
- Tests follow AAA pattern.
- Component manifest: `COMPONENT.toml`. Interconnect: `tools-sigmaos.sh`.
- NO DEMO & NO STUB — real working code only.

## Component notes

- Faithful port of reference `debian-distro-info` (distro-info 1.20 C
  implementation, DEBIAN variant): getopt_long CLI (abbreviations,
  bundled shorts `hadescrfloty::`, `-S`/`-U`/`-A`/`-D`/`-R` long-only),
  per-selector filter/select callbacks (`created`/`released`/`eol`
  predicates with `date_ge`), `select_oldstable` newest/second algorithm,
  `--alias` four-way resolution, faithful CSV `strsep` parsing (missing
  trailing fields = unset milestones; empty-but-present date cells are
  errors), sscanf `%u-%u-%u` date parsing, SOURCE_DATE_EPOCH via strtoull.
- "Distribution data outdated." fires per-selector when the selected set
  is empty — NOT a global date-bound check.
- Differential-verified: 492 CLI cases + 228 CSV-fixture cases vs the
  real binary byte-identical (stdout/stderr/rc). Known divergence: real
  segfaults (rc 139) on CSV rows with fewer than 3 fields (NULL series);
  this port reports cleanly instead.

## Repository Skill

- Read `.agents/skills/sigmaos-debian-distro-info-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `~/.agents/skills/sigmaos-universal-component-maintenance/SKILL.md` (universal rules for all SigmaOS repos).
- Also load `~/.agents/skills/sigmaos-engineering-principles-extended/SKILL.md` (domain-specific rules).
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
