#![forbid(unsafe_code)]

//! debian-distro-info CLI — drop-in compatible with the reference tool.

use sigmaos_debian_distro_info as di;
use std::process::ExitCode;

fn main() -> ExitCode {
    let prog = std::env::args()
        .next()
        .and_then(|a| {
            std::path::Path::new(&a)
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| di::PROG.to_string());
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(di::run_default(&args, &prog) as u8)
}
