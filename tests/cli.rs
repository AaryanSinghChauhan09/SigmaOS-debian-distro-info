//! Integration tests for debian-distro-info against a fixture CSV.

use sigmaos_debian_distro_info as di;

// Canonical distro-info CSV style: absent milestones are omitted by
// truncating trailing fields, never written as empty `,,` cells (an
// empty-but-present date field is a parse error in the reference tool).
const CSV: &str = "version,codename,series,created,release,eol,eol-lts,eol-elts\n\
1.1,Buzz,buzz,1993-08-16,1996-06-17,1997-06-05\n\
10,Buster,buster,2017-07-05,2019-07-06,2022-06-30,2024-06-30\n\
11,Bullseye,bullseye,2019-07-06,2021-08-14,2024-08-14,2026-08-31,2031-06-30\n\
12,Bookworm,bookworm,2021-08-14,2023-06-10,2026-07-11,2028-06-30,2033-06-30\n\
13,Trixie,trixie,2023-06-10,2025-08-09,2028-08-09,2030-06-30,2035-06-30\n\
14,Forky,forky,2025-08-09\n\
15,Duke,duke,2027-08-01\n\
,Sid,sid,1993-08-16\n\
,Experimental,experimental,1993-08-16\n";

// 2026-12-09
const TODAY: i64 = 20796;

fn run(args: &[&str]) -> (String, String, i32) {
    let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let rc = di::execute(&argv, CSV, TODAY, "debian-distro-info", &mut out, &mut err);
    (
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
        rc,
    )
}

#[test]
fn stable_oldstable_testing_devel() {
    // Arrange/Act/Assert
    assert_eq!(run(&["-s"]), ("trixie\n".into(), String::new(), 0));
    assert_eq!(run(&["-o"]), ("bookworm\n".into(), String::new(), 0));
    assert_eq!(run(&["-t"]), ("forky\n".into(), String::new(), 0));
    assert_eq!(run(&["-d"]), ("sid\n".into(), String::new(), 0));
}

#[test]
fn lists_and_formats() {
    let (out, _, rc) = run(&["--supported"]);
    assert_eq!(rc, 0);
    assert_eq!(out, "trixie\nforky\nsid\nexperimental\n");
    let (out, _, _) = run(&["-l"]);
    assert_eq!(out, "bookworm\n");
    let (out, _, _) = run(&["-e"]);
    assert_eq!(out, "bullseye\n");
    let (out, _, _) = run(&["-s", "-f"]);
    assert_eq!(out, "Debian 13 \"Trixie\"\n");
    let (out, _, _) = run(&["-d", "-f"]);
    assert_eq!(out, "Debian  \"Sid\"\n");
    let (out, _, _) = run(&["-s", "-r"]);
    assert_eq!(out, "13\n");
}

#[test]
fn dates_and_aliases() {
    let (out, _, _) = run(&["--date=2020-01-01", "-s"]);
    assert_eq!(out, "buster\n");
    let (out, _, _) = run(&["--date=2020-01-01", "--alias=buster"]);
    assert_eq!(out, "stable\n");
    let (out, _, _) = run(&["--alias=bookworm"]);
    assert_eq!(out, "oldstable\n");
    let (out, _, _) = run(&["--alias=sid"]);
    assert_eq!(out, "unstable\n");
    let (out, _, _) = run(&["--alias=nosuchcodename"]);
    assert_eq!(out, "nosuchcodename\n");
}

#[test]
fn days_until_milestones() {
    let (out, _, _) = run(&["-s", "-y"]);
    assert_eq!(out, "-487\n");
    let (out, _, _) = run(&["-s", "--days=eol"]);
    assert_eq!(out, "609\n");
    let (out, _, _) = run(&["-d", "-y"]);
    assert_eq!(out, "(unknown)\n");
}

#[test]
fn error_paths() {
    let (_, err, rc) = run(&[]);
    assert_eq!(rc, 1);
    assert!(err.contains("You have to select exactly one of"));
    let (_, err, rc) = run(&["-s", "-t"]);
    assert_eq!(rc, 1);
    assert!(err.contains("exactly one"));
    let (_, err, rc) = run(&["--series=Sid"]);
    assert_eq!(rc, 1);
    assert_eq!(
        err,
        "debian-distro-info: invalid distribution series `Sid'\n"
    );
    let (_, err, rc) = run(&["--series=nosuch", "-c"]);
    assert_eq!(rc, 1);
    assert!(err.contains("unknown distribution series `nosuch'"));
    let (_, err, rc) = run(&["--date=bad", "-s"]);
    assert_eq!(rc, 1);
    assert!(err.contains("invalid date `bad'"));
    let (_, err, rc) = run(&["--days=bad", "-s"]);
    assert_eq!(rc, 1);
    assert!(err.contains("invalid milestone: bad"));
    let (_, err, rc) = run(&["--date=2028-08-09", "-s"]);
    assert_eq!(rc, 1);
    assert!(err.contains("Distribution data outdated."));
    let (_, err, rc) = run(&["--bogus"]);
    assert_eq!(rc, 1);
    assert!(err.contains("unrecognized option `--bogus'"));
    let (_, err, rc) = run(&["-s", "extra"]);
    assert_eq!(rc, 1);
    assert!(err.contains("unrecognized arguments: extra"));
}

#[test]
fn help_exits_zero() {
    let (out, err, rc) = run(&["--help"]);
    assert_eq!(rc, 0);
    assert!(err.is_empty());
    assert!(out.starts_with("Usage: debian-distro-info [options]"));
    assert!(out.contains("See debian-distro-info(1) for more info."));
}
