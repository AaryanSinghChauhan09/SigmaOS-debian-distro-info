//! debian-distro-info — query the Debian release database.
//!
//! Faithful port of the reference C `debian-distro-info` tool
//! (distro-info 1.20, DEBIAN variant): reads the distro-info CSV
//! database (`/usr/share/distro-info/debian.csv`) and answers
//! stable/oldstable/testing/LTS/ELTS/supported queries for a given date.

#![forbid(unsafe_code)]

use std::io::Write;

pub const PROG: &str = "debian-distro-info";
pub const DEFAULT_CSV: &str = "/usr/share/distro-info/debian.csv";
const CSV_HEADER: &str = "version,codename,series,created,release,eol,eol-lts,eol-elts";
const DISTRO_NAME: &str = "Debian";

const MILESTONES: [&str; 5] = ["created", "release", "eol", "eol-lts", "eol-elts"];

const OUTDATED_ERROR: &str = "Distribution data outdated.\n\
Please check for an update for distro-info-data. \
See /usr/share/doc/distro-info-data/README.Debian for details.";

const USAGE: &str = r#"Usage: debian-distro-info [options]

Options:
  -h  --help             show this help message and exit
      --date=DATE        date for calculating the version (default: today)
      --series=SERIES    series to calculate the version for
  -y[MILESTONE]          additionally, display days until milestone
      --days=[MILESTONE] (created, release, eol, eol-lts, eol-elts)
      --alias=DIST       print the alias (oldstable, stable, testing, unstable)
                         relative to the given distribution codename
  -a  --all              list all known versions
  -d  --devel            latest development version
  -t  --testing          current testing version
  -s  --stable           latest stable version
  -o  --oldstable        latest oldstable version
      --supported        list of all supported versions (including development)
  -l  --lts              list of all LTS supported versions
  -e  --elts             list of all Extended LTS supported versions
      --unsupported      list of all unsupported stable versions
  -c  --codename         print the codename (default)
  -f  --fullname         print the full name
  -r  --release          print the release version

See debian-distro-info(1) for more info.
"#;

/// A calendar date, mirroring the C `date_t` (year unchecked, month/day
/// range-checked by `is_valid_date`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: i64,
    pub month: i64,
    pub day: i64,
}

/// Days since 1970-01-01 for a civil date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Inverse of `days_from_civil`: days since epoch -> (year, month, day).
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

const DAYS_IN_MONTH: [i64; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

fn is_valid_date(y: i64, m: i64, d: i64) -> bool {
    (1..=12).contains(&m)
        && d >= 1
        && d <= if is_leap(y) && m == 2 {
            29
        } else {
            DAYS_IN_MONTH[(m - 1) as usize]
        }
}

/// Parse one `%u` field the way sscanf does: skip leading whitespace,
/// accept an optional sign, require at least one digit, saturate like
/// strtoul and truncate to 32 bits.
fn scan_uint(s: &str, pos: &mut usize) -> Option<u32> {
    let b = s.as_bytes();
    while *pos < b.len() && b[*pos].is_ascii_whitespace() {
        *pos += 1;
    }
    let mut neg = false;
    if *pos < b.len() && (b[*pos] == b'+' || b[*pos] == b'-') {
        neg = b[*pos] == b'-';
        *pos += 1;
    }
    let start = *pos;
    let mut v: u64 = 0;
    while *pos < b.len() && b[*pos].is_ascii_digit() {
        v = v.saturating_mul(10).saturating_add((b[*pos] - b'0') as u64);
        *pos += 1;
    }
    if *pos == start {
        return None;
    }
    // strtoul saturates at ULONG_MAX; %u then truncates to unsigned int.
    let v = if neg { v.wrapping_neg() } else { v };
    Some(v as u32)
}

/// sscanf(s, "%u-%u-%u") + is_valid_date. Trailing characters are ignored,
/// matching sscanf semantics.
fn parse_date_arg(s: &str) -> Option<Date> {
    let mut pos = 0usize;
    let year = scan_uint(s, &mut pos)? as i64;
    if pos >= s.len() || s.as_bytes()[pos] != b'-' {
        return None;
    }
    pos += 1;
    let month = scan_uint(s, &mut pos)? as i64;
    if pos >= s.len() || s.as_bytes()[pos] != b'-' {
        return None;
    }
    pos += 1;
    let day = scan_uint(s, &mut pos)? as i64;
    if !is_valid_date(year, month, day) {
        return None;
    }
    Some(Date { year, month, day })
}

/// One row of the distro-info CSV database. Milestones are `None` when the
/// field is absent (strsep ran out of fields); invalid dates fail the whole
/// file at parse time.
#[derive(Debug, Clone, Default)]
pub struct Dist {
    pub version: String,
    pub codename: String,
    pub series: String,
    pub created: Option<Date>,
    pub release: Option<Date>,
    pub eol: Option<Date>,
    pub eol_lts: Option<Date>,
    pub eol_elts: Option<Date>,
}

/// Parse the distro-info CSV exactly like `read_data`: the first line must
/// start with CSV_HEADER; empty lines and `#` comments are skipped; fields
/// are extracted with strsep(","); missing fields yield unset milestones,
/// empty-but-present date fields are errors. Any failure invalidates the
/// whole file.
pub fn parse_csv(text: &str) -> Result<Vec<Dist>, Vec<String>> {
    let mut errors = Vec::new();
    let mut lines = text.split('\n');
    let header = lines.next().unwrap_or("");
    if !header.starts_with(CSV_HEADER) {
        errors.push(format!(
            "Header `{header}' in file `{DEFAULT_CSV}' does not start with `{CSV_HEADER}'."
        ));
    }
    let mut out = Vec::new();
    for (idx, line) in lines.enumerate() {
        let lineno = idx + 2; // header is line 1
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // strsep(&line, ",") semantics: field i is parts[i]; once the parts
        // run out strsep returns NULL.
        let parts: Vec<&str> = line.split(',').collect();
        let field = |i: usize| parts.get(i).copied();
        let mut milestone = |i: usize, name: &str| -> Option<Date> {
            match field(3 + i) {
                None => None,
                Some(s) => match parse_date_arg(s) {
                    Some(d) => Some(d),
                    None => {
                        errors.push(format!(
                            "Invalid date `{s}' in file `{DEFAULT_CSV}' at line {lineno} in column `{name}'."
                        ));
                        None
                    }
                },
            }
        };
        out.push(Dist {
            version: field(0).unwrap_or("").to_string(),
            codename: field(1).unwrap_or("").to_string(),
            series: field(2).unwrap_or("").to_string(),
            created: milestone(0, "created"),
            release: milestone(1, "release"),
            eol: milestone(2, "eol"),
            eol_lts: milestone(3, "eol-lts"),
            eol_elts: milestone(4, "eol-elts"),
        });
    }
    if out.is_empty() {
        errors.push(format!("No data found in file `{DEFAULT_CSV}'."));
    }
    if errors.is_empty() {
        Ok(out)
    } else {
        Err(errors)
    }
}

// ---- date predicates (date_ge is >= on y/m/d) ----

fn created(d: &Dist, date: Date) -> bool {
    d.created.is_some_and(|c| date >= c)
}

fn released(d: &Dist, date: Date) -> bool {
    !d.version.is_empty() && d.release.is_some_and(|r| date >= r)
}

fn eol(d: &Dist, date: Date) -> bool {
    d.eol.is_some_and(|e| date >= e)
}

/// `!eol_lts || date >= eol_lts` — true when unset or reached.
fn eol_lts_reached(d: &Dist, date: Date) -> bool {
    d.eol_lts.is_none_or(|l| date >= l)
}

/// `!eol_elts || date >= eol_elts`.
fn eol_elts_reached(d: &Dist, date: Date) -> bool {
    d.eol_elts.is_none_or(|l| date >= l)
}

// ---- filters ----

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Devel,
    Oldstable,
    Testing,
    Stable,
    Supported,
    Lts,
    Elts,
    Unsupported,
}

fn filter_all(_: Date, _: &Dist) -> bool {
    true
}

fn filter_devel(date: Date, d: &Dist) -> bool {
    created(d, date) && !released(d, date) && d.version.is_empty()
}

fn filter_oldstable(date: Date, d: &Dist) -> bool {
    created(d, date) && released(d, date)
}

fn filter_testing(date: Date, d: &Dist) -> bool {
    created(d, date) && !released(d, date)
}

fn filter_stable(date: Date, d: &Dist) -> bool {
    released(d, date) && !eol(d, date)
}

fn filter_supported(date: Date, d: &Dist) -> bool {
    created(d, date) && !eol(d, date)
}

fn filter_lts_supported(date: Date, d: &Dist) -> bool {
    created(d, date) && eol(d, date) && !eol_lts_reached(d, date)
}

fn filter_elts_supported(date: Date, d: &Dist) -> bool {
    created(d, date) && eol_lts_reached(d, date) && !eol_elts_reached(d, date)
}

fn filter_unsupported(date: Date, d: &Dist) -> bool {
    created(d, date) && eol(d, date)
}

fn apply_filter(f: Filter, date: Date, d: &Dist) -> bool {
    match f {
        Filter::All => filter_all(date, d),
        Filter::Devel => filter_devel(date, d),
        Filter::Oldstable => filter_oldstable(date, d),
        Filter::Testing => filter_testing(date, d),
        Filter::Stable => filter_stable(date, d),
        Filter::Supported => filter_supported(date, d),
        Filter::Lts => filter_lts_supported(date, d),
        Filter::Elts => filter_elts_supported(date, d),
        Filter::Unsupported => filter_unsupported(date, d),
    }
}

// ---- selectors ----

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Select {
    First,
    LatestCreated,
    LatestRelease,
    Oldstable,
}

fn select_first<'a>(list: &[&'a Dist]) -> Option<&'a Dist> {
    list.first().copied()
}

/// Last element with the maximum milestone wins (>= replaces).
fn select_latest<'a>(list: &[&'a Dist], milestone: fn(&Dist) -> Option<Date>) -> Option<&'a Dist> {
    let mut selected = *list.first()?;
    for d in &list[1..] {
        if milestone(d)
            .zip(milestone(selected))
            .is_some_and(|(a, b)| a >= b)
        {
            selected = d;
        }
    }
    Some(selected)
}

fn select_oldstable<'a>(list: &[&'a Dist]) -> Option<&'a Dist> {
    let mut newest = *list.first()?;
    let mut second: Option<&Dist> = None;
    for d in &list[1..] {
        let dr = d.release.unwrap_or(Date {
            year: 0,
            month: 0,
            day: 0,
        });
        let nr = newest.release.unwrap_or(Date {
            year: 0,
            month: 0,
            day: 0,
        });
        if dr >= nr {
            second = Some(newest);
            newest = d;
        } else if let Some(s) = second {
            let sr = s.release.unwrap_or(Date {
                year: 0,
                month: 0,
                day: 0,
            });
            if dr >= sr {
                second = Some(d);
            }
        }
    }
    second
}

fn get_distro(dists: &[Dist], date: Date, filter: Filter, select: Select) -> Option<&Dist> {
    let filtered: Vec<&Dist> = dists
        .iter()
        .filter(|d| apply_filter(filter, date, d))
        .collect();
    if filtered.is_empty() {
        return None;
    }
    match select {
        Select::First => select_first(&filtered),
        Select::LatestCreated => select_latest(&filtered, |d| d.created),
        Select::LatestRelease => select_latest(&filtered, |d| d.release),
        Select::Oldstable => select_oldstable(&filtered),
    }
}

fn select_series<'a>(dists: &'a [Dist], series: &str) -> Option<&'a Dist> {
    dists.iter().find(|d| d.series == series)
}

// ---- printing ----

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Codename,
    Fullname,
    Release,
}

/// days = milestone - date (negative once the milestone has passed);
/// None when the milestone date is unset.
fn calculate_days(d: &Dist, date: Date, idx: usize) -> Option<i64> {
    let ms = match idx {
        0 => d.created,
        1 => d.release,
        2 => d.eol,
        3 => d.eol_lts,
        _ => d.eol_elts,
    }?;
    let dd = days_from_civil(date.year, date.month, date.day);
    let md = days_from_civil(ms.year, ms.month, ms.day);
    Some(md - dd)
}

fn print_distro(
    d: &Dist,
    out: &mut dyn Write,
    fmt: Format,
    just_days: bool,
    date_index: Option<usize>,
    date: Date,
) -> std::io::Result<()> {
    let days = date_index.and_then(|i| calculate_days(d, date, i));
    let unknown = date_index.is_some() && days.is_none();
    match fmt {
        Format::Codename => {
            if date_index.is_none() {
                writeln!(out, "{}", d.series)
            } else if unknown {
                if just_days {
                    writeln!(out, "(unknown)")
                } else {
                    writeln!(out, "{} (unknown)", d.series)
                }
            } else {
                let n = days.unwrap_or(0);
                if just_days {
                    writeln!(out, "{n}")
                } else {
                    writeln!(out, "{} {n}", d.series)
                }
            }
        }
        Format::Fullname => {
            let head = format!("{DISTRO_NAME} {} \"{}\"", d.version, d.codename);
            if date_index.is_none() {
                writeln!(out, "{head}")
            } else if unknown {
                if just_days {
                    writeln!(out, "(unknown)")
                } else {
                    writeln!(out, "{head} (unknown)")
                }
            } else {
                let n = days.unwrap_or(0);
                if just_days {
                    writeln!(out, "{n}")
                } else {
                    writeln!(out, "{head} {n}")
                }
            }
        }
        Format::Release => {
            let s = if d.version.is_empty() {
                d.series.as_str()
            } else {
                d.version.as_str()
            };
            if date_index.is_none() {
                writeln!(out, "{s}")
            } else if unknown {
                if just_days {
                    writeln!(out, "(unknown)")
                } else {
                    writeln!(out, "{s} (unknown)")
                }
            } else {
                let n = days.unwrap_or(0);
                if just_days {
                    writeln!(out, "{n}")
                } else {
                    writeln!(out, "{s} {n}")
                }
            }
        }
    }
}

// ---- option parsing (getopt_long port) ----

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArgKind {
    None,
    Required,
    Optional,
}

struct LongOpt {
    name: &'static str,
    kind: ArgKind,
    /// getopt return code for this option.
    code: char,
}

const LONG_OPTS: &[LongOpt] = &[
    LongOpt {
        name: "help",
        kind: ArgKind::None,
        code: 'h',
    },
    LongOpt {
        name: "date",
        kind: ArgKind::Required,
        code: 'D',
    },
    LongOpt {
        name: "series",
        kind: ArgKind::Required,
        code: 'R',
    },
    LongOpt {
        name: "all",
        kind: ArgKind::None,
        code: 'a',
    },
    LongOpt {
        name: "days",
        kind: ArgKind::Optional,
        code: 'y',
    },
    LongOpt {
        name: "devel",
        kind: ArgKind::None,
        code: 'd',
    },
    LongOpt {
        name: "stable",
        kind: ArgKind::None,
        code: 's',
    },
    LongOpt {
        name: "supported",
        kind: ArgKind::None,
        code: 'S',
    },
    LongOpt {
        name: "unsupported",
        kind: ArgKind::None,
        code: 'U',
    },
    LongOpt {
        name: "codename",
        kind: ArgKind::None,
        code: 'c',
    },
    LongOpt {
        name: "fullname",
        kind: ArgKind::None,
        code: 'f',
    },
    LongOpt {
        name: "release",
        kind: ArgKind::None,
        code: 'r',
    },
    LongOpt {
        name: "alias",
        kind: ArgKind::Required,
        code: 'A',
    },
    LongOpt {
        name: "elts",
        kind: ArgKind::None,
        code: 'e',
    },
    LongOpt {
        name: "lts",
        kind: ArgKind::None,
        code: 'l',
    },
    LongOpt {
        name: "oldstable",
        kind: ArgKind::None,
        code: 'o',
    },
    LongOpt {
        name: "testing",
        kind: ArgKind::None,
        code: 't',
    },
];

/// getopt_long abbreviation: exact match wins, otherwise a unique prefix.
/// Returns Err(raw_arg) for unknown/ambiguous options.
fn match_long(name: &str) -> Result<&'static LongOpt, ()> {
    if let Some(o) = LONG_OPTS.iter().find(|o| o.name == name) {
        return Ok(o);
    }
    let mut found: Option<&LongOpt> = None;
    for o in LONG_OPTS {
        if o.name.starts_with(name) {
            if found.is_some() {
                return Err(());
            }
            found = Some(o);
        }
    }
    found.ok_or(())
}

struct Opts {
    date: Option<Date>,
    series: Option<String>,
    alias: Option<String>,
    selected_filters: u32,
    filter: Filter,
    select: Option<Select>,
    show_days: bool,
    date_index: Option<usize>,
    fmt: Format,
    just_days: bool,
    trailing: Vec<String>,
}

impl Default for Opts {
    fn default() -> Self {
        Opts {
            date: None,
            series: None,
            alias: None,
            selected_filters: 0,
            filter: Filter::All,
            select: None,
            show_days: false,
            date_index: None,
            fmt: Format::Codename,
            just_days: true,
            trailing: Vec::new(),
        }
    }
}

const HELP: &str = "\u{1}HELP";

fn is_valid_codename(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase())
}

fn milestone_index(s: &str) -> Option<usize> {
    MILESTONES.iter().position(|m| *m == s)
}

/// Port of the getopt_long loop in main(). Err carries a ready-to-print
/// diagnostic (already excluding the `prog: ` prefix), or HELP.
fn parse_args(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts::default();
    let mut i = 0;
    let mut no_more_opts = false;
    while i < args.len() {
        let a = &args[i];
        if no_more_opts || !a.starts_with('-') || a == "-" {
            o.trailing.push(a.clone());
            i += 1;
            continue;
        }
        if a == "--" {
            no_more_opts = true;
            i += 1;
            continue;
        }
        if let Some(long) = a.strip_prefix("--") {
            let (name, inline) = match long.split_once('=') {
                Some((n, v)) => (n, Some(v)),
                None => (long, None),
            };
            let opt = match match_long(name) {
                Ok(o) => o,
                Err(()) => return Err(format!("unrecognized option `{a}'")),
            };
            // A no-argument option given `=value` makes getopt_long return
            // '?' with optopt set to the option code -> "unrecognized
            // option `-x'" (the short code, not the long name).
            if opt.kind == ArgKind::None && inline.is_some() {
                return Err(format!("unrecognized option `-{}'", opt.code));
            }
            // Resolve the argument value.
            let val: Option<&str> = match opt.kind {
                ArgKind::None => None,
                ArgKind::Optional => inline,
                ArgKind::Required => match inline {
                    Some(v) => Some(v),
                    None => {
                        i += 1;
                        if i >= args.len() {
                            let meta = match opt.code {
                                'D' => "DATE",
                                'R' => "SERIES",
                                'A' => "DIST",
                                _ => "ARG",
                            };
                            return Err(format!(
                                "option `--{}' requires an argument {meta}",
                                opt.name
                            ));
                        }
                        Some(args[i].as_str())
                    }
                },
            };
            apply_option(&mut o, opt, val)?;
            i += 1;
            continue;
        }
        // short options "hadescrfloty::" — 'S'/'U'/'A'/'D'/'R' are
        // long-only in the reference tool.
        let chars: Vec<char> = a[1..].chars().collect();
        let mut j = 0;
        while j < chars.len() {
            let c = chars[j];
            match c {
                'h' => return Err(HELP.to_string()),
                'a' | 'd' | 't' | 's' | 'o' | 'l' | 'e' => {
                    apply_option(&mut o, short_opt(c).unwrap(), None)?;
                }
                'c' | 'f' | 'r' => apply_option(&mut o, short_opt(c).unwrap(), None)?,
                'y' => {
                    let rest: String = chars[j + 1..].iter().collect();
                    let v = if rest.is_empty() {
                        None
                    } else {
                        Some(rest.as_str())
                    };
                    apply_option(&mut o, &DAYS_OPT, v)?;
                    j = chars.len();
                    continue;
                }
                _ => return Err(format!("unrecognized option `-{c}'")),
            }
            j += 1;
        }
        i += 1;
    }
    Ok(o)
}

static DAYS_OPT: LongOpt = LongOpt {
    name: "days",
    kind: ArgKind::Optional,
    code: 'y',
};

fn short_opt(code: char) -> Option<&'static LongOpt> {
    // Synthetic descriptor for the short-only 'y' code; it shares the
    // same apply_option dispatch as the --days long option.
    LONG_OPTS
        .iter()
        .find(|o| o.code == code)
        .or(if code == 'y' { Some(&DAYS_OPT) } else { None })
}

fn apply_option(o: &mut Opts, opt: &LongOpt, val: Option<&str>) -> Result<(), String> {
    match opt.code {
        'h' => Err(HELP.to_string()),
        'A' => {
            if o.alias.is_some() {
                return Err("--alias requested multiple times.".to_string());
            }
            let v = val.unwrap_or("");
            if !is_valid_codename(v) {
                return Err(format!("invalid distribution codename `{v}'"));
            }
            o.alias = Some(v.to_string());
            o.selected_filters += 1;
            Ok(())
        }
        'D' => {
            if o.date.is_some() {
                return Err("Date specified multiple times.".to_string());
            }
            let v = val.unwrap_or("");
            match parse_date_arg(v) {
                Some(d) => {
                    o.date = Some(d);
                    Ok(())
                }
                None => Err(format!("invalid date `{v}'")),
            }
        }
        'R' => {
            if o.series.is_some() {
                return Err("series requested multiple times.".to_string());
            }
            let v = val.unwrap_or("");
            if !is_valid_codename(v) {
                return Err(format!("invalid distribution series `{v}'"));
            }
            o.series = Some(v.to_string());
            o.selected_filters += 1;
            Ok(())
        }
        'y' => {
            o.show_days = true;
            if let Some(v) = val {
                match milestone_index(v) {
                    Some(idx) => o.date_index = Some(idx),
                    None => return Err(format!("invalid milestone: {v}")),
                }
            }
            Ok(())
        }
        'a' => selector(o, Filter::All, None),
        'd' => selector(o, Filter::Devel, Some(Select::First)),
        't' => selector(o, Filter::Testing, Some(Select::LatestCreated)),
        's' => selector(o, Filter::Stable, Some(Select::LatestRelease)),
        'o' => selector(o, Filter::Oldstable, Some(Select::Oldstable)),
        'e' => selector(o, Filter::Elts, None),
        'l' => selector(o, Filter::Lts, None),
        'S' => selector(o, Filter::Supported, None),
        'U' => selector(o, Filter::Unsupported, None),
        'c' => {
            o.just_days = false;
            o.fmt = Format::Codename;
            Ok(())
        }
        'f' => {
            o.just_days = false;
            o.fmt = Format::Fullname;
            Ok(())
        }
        'r' => {
            o.just_days = false;
            o.fmt = Format::Release;
            Ok(())
        }
        _ => unreachable!(),
    }
}

fn selector(o: &mut Opts, f: Filter, s: Option<Select>) -> Result<(), String> {
    o.selected_filters += 1;
    o.filter = f;
    o.select = s;
    Ok(())
}

// ---- top level ----

// The reference tool hardcodes NAME ("debian-distro-info") in every
// diagnostic regardless of argv[0]; `prog` is accepted for API
// compatibility but PROG is always used.
fn fail(err: &mut dyn Write, _prog: &str, msg: &str) -> i32 {
    let _ = writeln!(err, "{PROG}: {msg}");
    1
}

fn fail_lines(err: &mut dyn Write, _prog: &str, lines: &[String]) -> i32 {
    for l in lines {
        let _ = writeln!(err, "{PROG}: {l}");
    }
    1
}

/// strtoull() semantics for SOURCE_DATE_EPOCH: skip whitespace, optional
/// sign, digits; saturate at U64::MAX; the whole remainder must be digits
/// (endptr must land on '\0').
fn strtoull(s: &str) -> Option<u64> {
    let b = s.as_bytes();
    let mut pos = 0;
    while pos < b.len() && b[pos].is_ascii_whitespace() {
        pos += 1;
    }
    let mut neg = false;
    if pos < b.len() && (b[pos] == b'+' || b[pos] == b'-') {
        neg = b[pos] == b'-';
        pos += 1;
    }
    let start = pos;
    let mut v: u64 = 0;
    let mut overflow = false;
    while pos < b.len() && b[pos].is_ascii_digit() {
        let d = (b[pos] - b'0') as u64;
        v = match v.checked_mul(10).and_then(|x| x.checked_add(d)) {
            Some(x) => x,
            None => {
                overflow = true;
                u64::MAX
            }
        };
        pos += 1;
    }
    if pos == start || pos != b.len() {
        return None;
    }
    // On overflow strtoull returns ULLONG_MAX and the sign is not applied.
    if overflow {
        return Some(u64::MAX);
    }
    Some(if neg { v.wrapping_neg() } else { v })
}

/// get_current_date(): SOURCE_DATE_EPOCH when valid, else `fallback`
/// (days since epoch). Invalid epoch values warn on stderr.
fn current_date(fallback_days: i64, err: &mut dyn Write) -> Date {
    let mut secs: Option<i64> = None;
    if let Ok(sde) = std::env::var("SOURCE_DATE_EPOCH") {
        match strtoull(&sde) {
            // epoch > 0 && epoch < ULONG_MAX (u64::MAX on this platform)
            Some(epoch) if epoch > 0 && epoch < u64::MAX => secs = Some(epoch as i64),
            _ => {
                let _ = writeln!(
                    err,
                    "{PROG}: Environment variable SOURCE_DATE_EPOCH='{sde}' not a valid epoch. Ignoring."
                );
            }
        }
    }
    let days = secs.map(|s| s.div_euclid(86400)).unwrap_or(fallback_days);
    let (y, m, d) = civil_from_days(days);
    Date {
        year: y,
        month: m,
        day: d,
    }
}

/// Run the tool against CSV text. `today_days` is days since epoch, used
/// when neither --date nor SOURCE_DATE_EPOCH applies.
pub fn execute(
    args: &[String],
    csv: &str,
    today_days: i64,
    prog: &str,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let o = match parse_args(args) {
        Ok(o) => o,
        Err(m) if m == HELP => {
            let _ = write!(out, "{USAGE}");
            return 0;
        }
        Err(m) => return fail(err, prog, &m),
    };
    if !o.trailing.is_empty() {
        return fail(
            err,
            prog,
            &format!("unrecognized arguments: {}", o.trailing.join(" ")),
        );
    }
    if o.selected_filters != 1 {
        return fail(
            err,
            prog,
            "You have to select exactly one of --alias, --all, --devel, \
--elts, --lts, --oldstable, --stable, --supported, --series, --testing, \
--unsupported.",
        );
    }
    let date = match o.date {
        Some(d) => d,
        None => current_date(today_days, err),
    };
    let dists = match parse_csv(csv) {
        Ok(d) => d,
        Err(lines) => return fail_lines(err, prog, &lines),
    };
    let date_index = if o.show_days {
        Some(o.date_index.unwrap_or(1)) // default milestone: release
    } else {
        None
    };

    if let Some(alias) = &o.alias {
        // DEBIAN --alias path: resolve all four aliases; any empty
        // selection means the data is outdated.
        let oldstable = get_distro(&dists, date, Filter::Oldstable, Select::Oldstable);
        let stable = get_distro(&dists, date, Filter::Stable, Select::LatestRelease);
        let testing = get_distro(&dists, date, Filter::Testing, Select::LatestCreated);
        let unstable = get_distro(&dists, date, Filter::Devel, Select::First);
        let (Some(oldstable), Some(stable), Some(testing), Some(unstable)) =
            (oldstable, stable, testing, unstable)
        else {
            return fail(err, prog, OUTDATED_ERROR);
        };
        let _ = if oldstable.series == *alias {
            writeln!(out, "oldstable")
        } else if stable.series == *alias {
            writeln!(out, "stable")
        } else if testing.series == *alias {
            writeln!(out, "testing")
        } else if unstable.series == *alias {
            writeln!(out, "unstable")
        } else {
            writeln!(out, "{alias}")
        };
        return 0;
    }

    if let Some(series) = &o.series {
        match select_series(&dists, series) {
            Some(d) => {
                let _ = print_distro(d, out, o.fmt, o.just_days, date_index, date);
                0
            }
            None => fail(
                err,
                prog,
                &format!("unknown distribution series `{series}'"),
            ),
        }
    } else if let Some(sel) = o.select {
        match get_distro(&dists, date, o.filter, sel) {
            Some(d) => {
                let _ = print_distro(d, out, o.fmt, o.just_days, date_index, date);
                0
            }
            None => fail(err, prog, OUTDATED_ERROR),
        }
    } else {
        // list mode: filter_data prints every matching row in CSV order
        for d in &dists {
            if apply_filter(o.filter, date, d) {
                let _ = print_distro(d, out, o.fmt, o.just_days, date_index, date);
            }
        }
        0
    }
}

/// Convenience: run against the default CSV path.
pub fn run_default(args: &[String], prog: &str) -> i32 {
    let csv = match std::fs::read_to_string(DEFAULT_CSV) {
        Ok(t) => t,
        Err(e) => {
            // strerror() text: io::Error's Display appends " (os error N)".
            let m = e.to_string();
            let msg = match m.rfind(" (os error ") {
                Some(p) if m.ends_with(')') => &m[..p],
                _ => &m,
            };
            eprintln!("{PROG}: Failed to open {DEFAULT_CSV}: {msg}");
            return 1;
        }
    };
    let mut out = std::io::stdout().lock();
    let mut err = std::io::stderr().lock();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        .div_euclid(86400);
    execute(args, &csv, now, prog, &mut out, &mut err)
}
