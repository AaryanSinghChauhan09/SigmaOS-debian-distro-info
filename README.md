# SigmaOS-debian-distro-info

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
