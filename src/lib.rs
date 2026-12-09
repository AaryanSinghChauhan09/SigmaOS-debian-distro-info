//! debian-distro-info — query the Debian release database.
//!
//! Drop-in compatible with the reference `debian-distro-info` tool:
//! reads the distro-info CSV database (`/usr/share/distro-info/debian.csv`)
//! and answers stable/oldstable/testing/LTS/ELTS/supported queries for a
//! given date.

use std::io::Write;

pub const PROG: &str = "debian-distro-info";
pub const DEFAULT_CSV: &str = "/usr/share/distro-info/debian.csv";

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

const EXACTLY_ONE: &str = "You have to select exactly one of --alias, --all, \
--devel, --elts, --lts, --oldstable, --stable, --supported, --series, \
--testing, --unsupported.";

const OUTDATED: &str = "Distribution data outdated.\n\
Please check for an update for distro-info-data. \
See /usr/share/doc/distro-info-data/README.Debian for details.";

const MILESTONES: [&str; 5] = ["created", "release", "eol", "eol-lts", "eol-elts"];

/// One row of the distro-info CSV database.
#[derive(Debug, Clone, Default)]
pub struct Dist {
    pub version: String,
    pub codename: String,
    pub series: String,
    pub created: String,
    pub release: String,
    pub eol: String,
    pub eol_lts: String,
    pub eol_elts: String,
}

impl Dist {
    fn date(&self, milestone: &str) -> &str {
        match milestone {
            "created" => &self.created,
            "release" => &self.release,
            "eol" => &self.eol,
            "eol-lts" => &self.eol_lts,
            "eol-elts" => &self.eol_elts,
            _ => "",
        }
    }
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

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn dim(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(y) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Parse a `YYYY-M-D` date; components may be unpadded but must be digits.
fn parse_date(s: &str) -> Option<i64> {
    let parts: Vec<&str> = s.split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let mut nums = [0i64; 3];
    for (i, p) in parts.iter().enumerate() {
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        nums[i] = p.parse().ok()?;
    }
    let (y, m, d) = (nums[0], nums[1], nums[2]);
    if !(1..=12).contains(&m) || d < 1 || d > dim(y, m) {
        return None;
    }
    Some(days_from_civil(y, m, d))
}

/// Today's date as days since epoch (UTC).
pub fn today_days() -> i64 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    secs.div_euclid(86400)
}

/// Parse the distro-info CSV (header + rows).
pub fn parse_csv(text: &str) -> Result<Vec<Dist>, String> {
    let mut lines = text.lines();
    let header = lines.next().unwrap_or("");
    if !header.starts_with("version,codename,series,created,release") {
        return Err(format!("malformed distro-info data file `{DEFAULT_CSV}'"));
    }
    let mut out = Vec::new();
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split(',').collect();
        let get = |i: usize| f.get(i).copied().unwrap_or("").to_string();
        out.push(Dist {
            version: get(0),
            codename: get(1),
            series: get(2),
            created: get(3),
            release: get(4),
            eol: get(5),
            eol_lts: get(6),
            eol_elts: get(7),
        });
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Selector {
    Alias,
    All,
    Devel,
    Elts,
    Lts,
    Oldstable,
    Stable,
    Supported,
    Series,
    Testing,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Codename,
    Fullname,
    Release,
}

struct Opts {
    selector_count: usize,
    selector: Option<Selector>,
    alias: Option<String>,
    series: Option<String>,
    date: Option<String>,
    /// -y or --days seen (enables days-until mode).
    days_mode: bool,
    /// Explicit milestone from --days=V or -yV; last one wins.
    milestone: Option<String>,
    format: Format,
    trailing: Vec<String>,
}

fn fail(err: &mut dyn Write, prog: &str, msg: &str) -> i32 {
    let _ = writeln!(err, "{prog}: {msg}");
    1
}

struct LongOpt {
    name: &'static str,
    takes_arg: bool,
    sel: Option<Selector>,
    fmt: Option<Format>,
}

const LONG_OPTS: &[LongOpt] = &[
    LongOpt {
        name: "help",
        takes_arg: false,
        sel: None,
        fmt: None,
    },
    LongOpt {
        name: "date",
        takes_arg: true,
        sel: None,
        fmt: None,
    },
    LongOpt {
        name: "series",
        takes_arg: true,
        sel: Some(Selector::Series),
        fmt: None,
    },
    LongOpt {
        name: "days",
        takes_arg: false,
        sel: None,
        fmt: None,
    }, // optional arg handled specially
    LongOpt {
        name: "alias",
        takes_arg: true,
        sel: Some(Selector::Alias),
        fmt: None,
    },
    LongOpt {
        name: "all",
        takes_arg: false,
        sel: Some(Selector::All),
        fmt: None,
    },
    LongOpt {
        name: "devel",
        takes_arg: false,
        sel: Some(Selector::Devel),
        fmt: None,
    },
    LongOpt {
        name: "testing",
        takes_arg: false,
        sel: Some(Selector::Testing),
        fmt: None,
    },
    LongOpt {
        name: "stable",
        takes_arg: false,
        sel: Some(Selector::Stable),
        fmt: None,
    },
    LongOpt {
        name: "oldstable",
        takes_arg: false,
        sel: Some(Selector::Oldstable),
        fmt: None,
    },
    LongOpt {
        name: "supported",
        takes_arg: false,
        sel: Some(Selector::Supported),
        fmt: None,
    },
    LongOpt {
        name: "lts",
        takes_arg: false,
        sel: Some(Selector::Lts),
        fmt: None,
    },
    LongOpt {
        name: "elts",
        takes_arg: false,
        sel: Some(Selector::Elts),
        fmt: None,
    },
    LongOpt {
        name: "unsupported",
        takes_arg: false,
        sel: Some(Selector::Unsupported),
        fmt: None,
    },
    LongOpt {
        name: "codename",
        takes_arg: false,
        sel: None,
        fmt: Some(Format::Codename),
    },
    LongOpt {
        name: "fullname",
        takes_arg: false,
        sel: None,
        fmt: Some(Format::Fullname),
    },
    LongOpt {
        name: "release",
        takes_arg: false,
        sel: None,
        fmt: Some(Format::Release),
    },
];

/// Match a long option name allowing unambiguous prefixes (getopt_long).
fn match_long(name: &str) -> Option<&'static LongOpt> {
    let mut found: Option<&LongOpt> = None;
    for o in LONG_OPTS {
        if o.name == name {
            return Some(o);
        }
        if o.name.starts_with(name) {
            if found.is_some() {
                return None;
            }
            found = Some(o);
        }
    }
    found
}

const HELP: &str = "\u{1}HELP";

/// Parse argv (without argv[0]). Err(HELP) requests usage output;
/// other Err strings are diagnostics printed after `prog: `.
fn parse_args(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        selector_count: 0,
        selector: None,
        alias: None,
        series: None,
        date: None,
        days_mode: false,
        milestone: None,
        format: Format::Codename,
        trailing: Vec::new(),
    };
    let mut i = 0;
    let mut end_opts = false;
    while i < args.len() {
        let a = &args[i];
        if end_opts || !a.starts_with('-') || a == "-" {
            o.trailing.push(a.clone());
            i += 1;
            continue;
        }
        if a == "--" {
            end_opts = true;
            i += 1;
            continue;
        }
        if let Some(long) = a.strip_prefix("--") {
            let (name, inline_val) = match long.split_once('=') {
                Some((n, v)) => (n, Some(v.to_string())),
                None => (long, None),
            };
            let opt = match_long(name).ok_or_else(|| format!("unrecognized option `--{long}'"))?;
            if opt.name == "days" {
                // optional_argument: only the = form supplies a value;
                // a bare --days enables days mode without touching milestone
                o.days_mode = true;
                if let Some(v) = inline_val {
                    o.milestone = Some(v);
                }
                i += 1;
                continue;
            }
            if opt.name == "help" {
                if inline_val.is_some() {
                    return Err("unrecognized option `-h'".to_string());
                }
                return Err(HELP.to_string());
            }
            let val: Option<String> = if opt.takes_arg {
                match inline_val {
                    Some(v) => Some(v),
                    None => {
                        i += 1;
                        if i >= args.len() {
                            let meta = match opt.name {
                                "date" => "DATE",
                                "series" => "SERIES",
                                "alias" => "DIST",
                                _ => "ARG",
                            };
                            return Err(format!("option `--{name}' requires an argument {meta}"));
                        }
                        Some(args[i].clone())
                    }
                }
            } else {
                if inline_val.is_some() {
                    return Err(format!("unrecognized option `--{long}'"));
                }
                None
            };
            apply_long(&mut o, opt, val)?;
            i += 1;
            continue;
        }
        // short options, possibly bundled
        let chars: Vec<char> = a[1..].chars().collect();
        let mut j = 0;
        while j < chars.len() {
            let c = chars[j];
            match c {
                'h' => return Err(HELP.to_string()),
                'a' => bump(&mut o, Selector::All),
                'd' => bump(&mut o, Selector::Devel),
                't' => bump(&mut o, Selector::Testing),
                's' => bump(&mut o, Selector::Stable),
                'o' => bump(&mut o, Selector::Oldstable),
                'l' => bump(&mut o, Selector::Lts),
                'e' => bump(&mut o, Selector::Elts),
                'c' => o.format = Format::Codename,
                'f' => o.format = Format::Fullname,
                'r' => o.format = Format::Release,
                'y' => {
                    o.days_mode = true;
                    let rest: String = chars[j + 1..].iter().collect();
                    if !rest.is_empty() {
                        o.milestone = Some(rest);
                    }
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

fn bump(o: &mut Opts, sel: Selector) {
    o.selector_count += 1;
    o.selector = Some(sel);
}

fn apply_long(o: &mut Opts, opt: &LongOpt, val: Option<String>) -> Result<(), String> {
    match opt.name {
        "date" => {
            if o.date.is_some() {
                return Err("Date specified multiple times.".to_string());
            }
            o.date = val;
        }
        "series" => {
            if o.series.is_some() {
                return Err("series requested multiple times.".to_string());
            }
            let v = val.unwrap_or_default();
            if v.is_empty() || !v.bytes().all(|b| b.is_ascii_lowercase()) {
                return Err(format!("invalid distribution series `{v}'"));
            }
            o.series = Some(v);
            bump(o, Selector::Series);
        }
        "alias" => {
            if o.alias.is_some() {
                return Err("--alias requested multiple times.".to_string());
            }
            let v = val.unwrap_or_default();
            if v.is_empty() || !v.bytes().all(|b| b.is_ascii_lowercase()) {
                return Err(format!("invalid distribution codename `{v}'"));
            }
            o.alias = Some(v);
            bump(o, Selector::Alias);
        }
        _ => {
            if let Some(sel) = opt.sel {
                bump(o, sel);
            } else if let Some(f) = opt.fmt {
                o.format = f;
            }
        }
    }
    Ok(())
}

fn date_le(s: &str, today: i64) -> bool {
    parse_date(s).map(|d| d <= today).unwrap_or(false)
}

fn date_lt(s: &str, today: i64) -> bool {
    parse_date(s).map(|d| d < today).unwrap_or(false)
}

fn date_ge(s: &str, today: i64) -> bool {
    parse_date(s).map(|d| d >= today).unwrap_or(false)
}

fn unsupported(d: &Dist, today: i64) -> bool {
    !d.release.is_empty() && !d.eol.is_empty() && date_lt(&d.eol, today)
}

/// Index of the stable release: newest release <= today whose support
/// has not ended (or has no recorded eol).
fn stable_index(rel: &[&Dist], today: i64) -> Option<usize> {
    rel.iter()
        .position(|d| d.eol.is_empty() || !date_le(&d.eol, today))
}

/// Rows selected by a selector at `today` (csv order for lists).
fn select<'a>(
    dists: &'a [Dist],
    sel: Selector,
    series_arg: Option<&str>,
    today: i64,
) -> Vec<&'a Dist> {
    match sel {
        Selector::All => dists.iter().collect(),
        Selector::Series => {
            let s = series_arg.unwrap_or("");
            dists.iter().filter(|d| d.series == s).collect()
        }
        Selector::Devel => dists.iter().filter(|d| d.series == "sid").collect(),
        Selector::Stable | Selector::Oldstable => {
            let mut rel: Vec<&Dist> = dists
                .iter()
                .filter(|d| !d.release.is_empty() && date_le(&d.release, today))
                .collect();
            rel.sort_by(|a, b| {
                parse_date(&b.release)
                    .unwrap_or(0)
                    .cmp(&parse_date(&a.release).unwrap_or(0))
            });
            match stable_index(&rel, today) {
                Some(i) if sel == Selector::Stable => vec![rel[i]],
                Some(i) if i + 1 < rel.len() => vec![rel[i + 1]],
                _ => Vec::new(),
            }
        }
        Selector::Testing => {
            let mut best: Option<&Dist> = None;
            for d in dists {
                if d.created.is_empty()
                    || !date_le(&d.created, today)
                    || (!d.release.is_empty() && date_le(&d.release, today))
                {
                    continue;
                }
                let better = match best {
                    None => true,
                    Some(b) => {
                        parse_date(&d.created).unwrap_or(0) > parse_date(&b.created).unwrap_or(0)
                    }
                };
                if better {
                    best = Some(d);
                }
            }
            best.into_iter().collect()
        }
        Selector::Supported => dists
            .iter()
            .filter(|d| {
                !d.created.is_empty() && date_le(&d.created, today) && !unsupported(d, today)
            })
            .collect(),
        Selector::Unsupported => dists.iter().filter(|d| unsupported(d, today)).collect(),
        Selector::Lts => dists
            .iter()
            .filter(|d| {
                !d.eol.is_empty()
                    && date_lt(&d.eol, today)
                    && !d.eol_lts.is_empty()
                    && date_ge(&d.eol_lts, today)
            })
            .collect(),
        Selector::Elts => dists
            .iter()
            .filter(|d| {
                !d.eol.is_empty()
                    && date_lt(&d.eol, today)
                    && (d.eol_lts.is_empty() || date_lt(&d.eol_lts, today))
                    && !d.eol_elts.is_empty()
                    && date_ge(&d.eol_elts, today)
            })
            .collect(),
        Selector::Alias => Vec::new(),
    }
}

fn format_row(d: &Dist, fmt: Format, milestone: Option<&str>, today: i64) -> String {
    if let Some(m) = milestone {
        let field = d.date(m);
        return match parse_date(field) {
            Some(dd) if !field.is_empty() => (dd - today).to_string(),
            _ => "(unknown)".to_string(),
        };
    }
    match fmt {
        Format::Codename => d.series.clone(),
        Format::Fullname => format!("Debian {} \"{}\"", d.version, d.codename),
        Format::Release => {
            if d.version.is_empty() {
                d.series.clone()
            } else {
                d.version.clone()
            }
        }
    }
}

/// Alias of a codename at `today`: stable/oldstable/testing/unstable,
/// or the codename itself when it carries no alias.
fn alias_of(dists: &[Dist], codename_lower: &str, today: i64) -> String {
    if matches!(
        codename_lower,
        "stable" | "oldstable" | "testing" | "unstable"
    ) {
        return codename_lower.to_string();
    }
    let stable = select(dists, Selector::Stable, None, today);
    let oldstable = select(dists, Selector::Oldstable, None, today);
    let testing = select(dists, Selector::Testing, None, today);
    for d in dists {
        if d.series.eq_ignore_ascii_case(codename_lower)
            || d.codename.eq_ignore_ascii_case(codename_lower)
        {
            if stable.first().map(|s| s.series.as_str()) == Some(d.series.as_str()) {
                return "stable".to_string();
            }
            if oldstable.first().map(|s| s.series.as_str()) == Some(d.series.as_str()) {
                return "oldstable".to_string();
            }
            if testing.first().map(|s| s.series.as_str()) == Some(d.series.as_str()) {
                return "testing".to_string();
            }
            if d.series == "sid" {
                return "unstable".to_string();
            }
            return codename_lower.to_string();
        }
    }
    codename_lower.to_string()
}

/// Run the tool against CSV text. `today` is days since epoch.
pub fn execute(
    args: &[String],
    csv: &str,
    today: i64,
    prog: &str,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let opts = match parse_args(args) {
        Ok(o) => o,
        Err(m) if m == HELP => {
            let _ = write!(out, "{USAGE}");
            return 0;
        }
        Err(m) => return fail(err, prog, &m),
    };
    if !opts.trailing.is_empty() {
        return fail(
            err,
            prog,
            &format!("unrecognized arguments: {}", opts.trailing.join(" ")),
        );
    }
    // days/milestone mode
    let milestone: Option<String> = if opts.days_mode {
        let m = opts
            .milestone
            .clone()
            .unwrap_or_else(|| "release".to_string());
        if !MILESTONES.contains(&m.as_str()) {
            return fail(err, prog, &format!("invalid milestone: {m}"));
        }
        Some(m)
    } else {
        None
    };
    // date validity
    let today = match &opts.date {
        Some(ds) => match parse_date(ds) {
            Some(d) => d,
            None => return fail(err, prog, &format!("invalid date `{ds}'")),
        },
        None => today,
    };
    if opts.selector_count != 1 {
        return fail(err, prog, EXACTLY_ONE);
    }
    let dists = match parse_csv(csv) {
        Ok(d) => d,
        Err(m) => return fail(err, prog, &m),
    };
    // series validity
    if let Some(s) = &opts.series {
        if !dists.iter().any(|d| &d.series == s) {
            return fail(err, prog, &format!("unknown distribution series `{s}'"));
        }
    }
    // outdated check: date must be >= earliest release and < latest eol
    let min_release = dists
        .iter()
        .filter(|d| !d.release.is_empty())
        .filter_map(|d| parse_date(&d.release))
        .min();
    let max_eol = dists
        .iter()
        .filter(|d| !d.eol.is_empty())
        .filter_map(|d| parse_date(&d.eol))
        .max();
    if min_release.is_some_and(|m| today < m) || max_eol.is_some_and(|m| today >= m) {
        return fail(err, prog, OUTDATED);
    }
    let sel = opts.selector.unwrap();
    if sel == Selector::Alias {
        let a = opts.alias.clone().unwrap_or_default();
        let _ = writeln!(out, "{}", alias_of(&dists, &a, today));
        return 0;
    }
    let series_arg = if sel == Selector::Series {
        opts.series.as_deref()
    } else {
        None
    };
    for d in select(&dists, sel, series_arg, today) {
        let _ = writeln!(
            out,
            "{}",
            format_row(d, opts.format, milestone.as_deref(), today)
        );
    }
    0
}

/// Convenience: run against the default CSV path.
pub fn run_default(args: &[String], prog: &str) -> i32 {
    let csv = match std::fs::read_to_string(DEFAULT_CSV) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{prog}: cannot read `{DEFAULT_CSV}': {e}");
            return 1;
        }
    };
    let mut out = std::io::stdout().lock();
    let mut err = std::io::stderr().lock();
    execute(args, &csv, today_days(), prog, &mut out, &mut err)
}
