# SigmaOS-debian-distro-info

debian-distro-info-compatible Debian release database query tool

**Status:** Implemented · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `debian-distro-info`, `sigmaos-debian-distro-info`
- **Depends on:** none declared
- **Test evidence:** `cargo test; 135/135 differential scenarios vs real debian-distro-info; tests/build-deb.sh PASS`
- **Next milestone:** ubuntu/devuan/elxr distro-info CSV variants

## Overview

`debian-distro-info`-compatible query tool for the Debian release
database (`/usr/share/distro-info/debian.csv`): reports stable,
oldstable, testing, devel, supported/LTS/ELTS/unsupported sets, aliases
relative to a codename, and days-until milestones for a given date.

## Usage

```
debian-distro-info [options]
  --date=DATE        date for calculating the version (default: today)
  --series=SERIES    series to calculate the version for
  -y[MILESTONE]      additionally, display days until milestone
      --days=[MILESTONE] (created, release, eol, eol-lts, eol-elts)
      --alias=DIST   print the alias relative to the given codename
  -a/--all  -d/--devel  -t/--testing  -s/--stable  -o/--oldstable
      --supported  -l/--lts  -e/--elts  --unsupported
  -c/--codename  -f/--fullname  -r/--release
```

## Fidelity

Differential-verified against the reference `debian-distro-info`
(distro-info 1.22.x): **135/135 scenarios byte-identical** — selector
semantics across historical dates, alias resolution, LTS/ELTS tier
boundaries, date-validity range (`>=` earliest release, `<` latest eol),
getopt-long prefix matching, optional-argument `--days`/`-y` handling,
parse-time series/codename charset validation, and every diagnostic
string and exit code.

## Packaging

`scripts/build-deb.sh` builds the binary with cargo and packs it as
`sigmaos-debian-distro-info_<ver>_<arch>.deb` via `dpkg-deb` for the SigmaOS Debian overlay
(`SigmaOS-pkgs-deb`, suite `trixie-sigmaos`). The binary
installs as `/usr/bin/sigmaos-debian-distro-info` — never the upstream archive name — so
it cannot collide with the corresponding Debian package.
`tests/build-deb.sh` verifies the package. Flags: `--debug`,
`--output=DIR`, `--version=VER` (default `0.1.0-1` from `Cargo.toml`).

## What's next

- Declared next milestone: ubuntu/devuan/elxr distro-info CSV variants
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-debian-distro-info)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
