//! CLI entrypoint for `sigmaos-sbuild`.

#![forbid(unsafe_code)]

use sigmaos_sbuild_lib::{plan_build, plan_to_json, BuildSpec, ChrootBackend};
use std::path::PathBuf;
use std::process::ExitCode;

fn print_help() {
    println!(
        "sigmaos-sbuild 0.1.0 — Clean-room package chroot builder\n\
         Usage: sigmaos-sbuild [--suite SUITE] [--arch ARCH] [--backend unshare|schroot] [--jobs N] [--epoch TS] [--nocheck] [--dry-run] [--execute] [--json|--script] <FILE.dsc>"
    );
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return ExitCode::SUCCESS;
    }

    let mut suite = "trixie".to_string();
    let mut arch = "amd64".to_string();
    let mut backend = ChrootBackend::Unshare;
    let mut jobs = 4usize;
    let mut epoch = 1_700_000_000u64;
    let mut nocheck = false;
    let mut dry_run = true;
    let mut json = false;
    let mut script = false;
    let mut dsc: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--suite" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    suite = v.clone();
                } else {
                    eprintln!("error: --suite requires a value");
                    return ExitCode::from(2);
                }
            }
            "--arch" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    arch = v.clone();
                } else {
                    eprintln!("error: --arch requires a value");
                    return ExitCode::from(2);
                }
            }
            "--backend" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("error: --backend requires a value");
                    return ExitCode::from(2);
                };
                match ChrootBackend::parse(v) {
                    Ok(b) => backend = b,
                    Err(e) => {
                        eprintln!("error: {e}");
                        return ExitCode::from(2);
                    }
                }
            }
            "--jobs" => {
                i += 1;
                let Some(v) = args.get(i).and_then(|s| s.parse().ok()) else {
                    eprintln!("error: --jobs requires a positive integer");
                    return ExitCode::from(2);
                };
                jobs = v;
            }
            "--epoch" => {
                i += 1;
                let Some(v) = args.get(i).and_then(|s| s.parse().ok()) else {
                    eprintln!("error: --epoch requires an integer timestamp");
                    return ExitCode::from(2);
                };
                epoch = v;
            }
            "--nocheck" => nocheck = true,
            "--dry-run" => dry_run = true,
            "--execute" => dry_run = false,
            "--json" => json = true,
            "--script" => script = true,
            other if !other.starts_with('-') => dsc = Some(PathBuf::from(other)),
            other => {
                eprintln!("error: unknown flag '{other}'");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }

    let Some(dsc_path) = dsc else {
        eprintln!("error: missing <FILE.dsc>");
        return ExitCode::from(2);
    };

    let spec = BuildSpec {
        suite,
        arch,
        dsc_path,
        backend,
        jobs,
        source_date_epoch: epoch,
        nocheck,
        dry_run,
    };

    match plan_build(&spec) {
        Ok(plan) => {
            if json {
                println!("{}", plan_to_json(&plan));
            } else if script {
                print!("{}", plan.to_shell_script());
            } else {
                println!("chroot: {}", plan.chroot_name);
                println!("command: {}", plan.command.join(" "));
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(1)
        }
    }
}
