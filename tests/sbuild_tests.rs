use pretty_assertions::assert_eq;
use sigmaos_sbuild_lib::{
    parse_dsc, plan_build, plan_to_json, render_buildinfo, render_changes, BuildSpec,
    ChrootBackend, SbuildError,
};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn plan_build_accepts_trixie_unshare_aaa() {
    // Arrange
    let spec = BuildSpec {
        suite: "trixie".to_string(),
        arch: "amd64".to_string(),
        dsc_path: PathBuf::from("pkg_1.0-1.dsc"),
        backend: ChrootBackend::Unshare,
        jobs: 8,
        source_date_epoch: 1_766_400_000,
        nocheck: false,
        dry_run: true,
    };

    // Act
    let plan = plan_build(&spec).expect("valid trixie build spec");

    // Assert
    assert_eq!(plan.chroot_name, "trixie-amd64-sbuild");
    assert_eq!(plan.env.get("SOURCE_DATE_EPOCH").unwrap(), "1766400000");
    assert_eq!(plan.env.get("DEB_BUILD_OPTIONS").unwrap(), "parallel=8");
    assert!(plan.command.contains(&"--dry-run".to_string()));
    assert!(plan_to_json(&plan).contains("\"chroot\":\"trixie-amd64-sbuild\""));
}

#[test]
fn plan_build_rejects_floating_stable_suite_aaa() {
    // Arrange
    let spec = BuildSpec {
        suite: "stable".to_string(),
        arch: "amd64".to_string(),
        dsc_path: PathBuf::from("pkg_1.0-1.dsc"),
        backend: ChrootBackend::Schroot,
        jobs: 2,
        source_date_epoch: 1_700_000_000,
        nocheck: false,
        dry_run: true,
    };

    // Act
    let err = plan_build(&spec).unwrap_err();

    // Assert
    assert_eq!(err, SbuildError::FloatingSuite("stable".to_string()));
}

#[test]
fn plan_build_rejects_path_traversal_and_bad_ext_aaa() {
    // Arrange
    let traversal = BuildSpec {
        suite: "trixie".to_string(),
        arch: "arm64".to_string(),
        dsc_path: PathBuf::from("../evil_1.0.dsc"),
        backend: ChrootBackend::Unshare,
        jobs: 2,
        source_date_epoch: 1_700_000_000,
        nocheck: true,
        dry_run: true,
    };
    let bad_ext = BuildSpec {
        dsc_path: PathBuf::from("pkg.tar.gz"),
        ..traversal.clone()
    };

    // Act & Assert
    assert!(matches!(
        plan_build(&traversal),
        Err(SbuildError::InvalidDscPath(_, _))
    ));
    assert!(matches!(
        plan_build(&bad_ext),
        Err(SbuildError::InvalidDscPath(_, _))
    ));
}

#[test]
fn shell_script_renders_env_and_quoted_command_aaa() {
    // Arrange
    let spec = BuildSpec {
        suite: "trixie".into(),
        arch: "amd64".into(),
        dsc_path: "pkg.dsc".into(),
        backend: ChrootBackend::Unshare,
        jobs: 2,
        source_date_epoch: 42,
        nocheck: true,
        dry_run: true,
    };
    let plan = plan_build(&spec).unwrap();

    // Act
    let script = plan.to_shell_script();

    // Assert
    assert!(script.starts_with("#!/bin/sh\nset -eu\n"));
    assert!(script.contains("export SOURCE_DATE_EPOCH='42'"));
    assert!(script.contains("export DEB_BUILD_OPTIONS='parallel=2 nocheck'"));
    assert!(script.contains("'sbuild' '--chroot-mode' 'unshare'"));
    assert!(script.trim_end().ends_with("'pkg.dsc'"));
}

#[test]
fn parse_dsc_and_render_buildinfo_and_changes_aaa() {
    // Arrange
    let dsc_raw = "\
-----BEGIN PGP SIGNED MESSAGE-----
Hash: SHA256

Format: 3.0 (quilt)
Source: sigmaos-doctor
Binary: sigmaos-doctor
Architecture: any
Version: 0.1.0-1
Maintainer: SigmaOS Maintainers <maintainers@sigmaos.org>
Build-Depends: debhelper-compat (= 13), cargo, rustc
Checksums-Sha256:
 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef 12345 sigmaos-doctor_0.1.0.orig.tar.xz
-----BEGIN PGP SIGNATURE-----
dummy
-----END PGP SIGNATURE-----
";
    let spec = BuildSpec {
        suite: "trixie-sigmaos".into(),
        arch: "amd64".into(),
        dsc_path: "sigmaos-doctor_0.1.0-1.dsc".into(),
        backend: ChrootBackend::Unshare,
        jobs: 4,
        source_date_epoch: 1_766_400_000,
        nocheck: false,
        dry_run: true,
    };

    // Act
    let manifest = parse_dsc(dsc_raw).unwrap();
    let plan = plan_build(&spec).unwrap();
    let buildinfo = render_buildinfo(&manifest, &spec, &plan);
    let changes = render_changes(&manifest, &spec);

    // Assert
    assert_eq!(manifest.source, "sigmaos-doctor");
    assert_eq!(manifest.build_depends.len(), 3);
    assert_eq!(manifest.checksums_sha256.len(), 1);
    assert!(buildinfo.contains("Build-Origin: SigmaOS"));
    assert!(buildinfo.contains("SOURCE_DATE_EPOCH=\"1766400000\""));
    assert!(changes.contains("Distribution: trixie-sigmaos"));
}

#[test]
fn parse_dsc_rejects_bad_sha256_and_traversal_aaa() {
    // Arrange
    let bad_sum = "Source: demo\nVersion: 1.0\nChecksums-Sha256:\n deadbeef 10 demo.tar.xz\n";
    let traversal = "Source: demo\nVersion: 1.0\nChecksums-Sha256:\n 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef 10 ../evil.tar.xz\n";

    // Act & Assert
    assert!(matches!(
        parse_dsc(bad_sum),
        Err(SbuildError::MalformedDsc(_))
    ));
    assert!(matches!(
        parse_dsc(traversal),
        Err(SbuildError::MalformedDsc(_))
    ));
}

#[test]
fn cli_inspect_dsc_and_emit_buildinfo_aaa() {
    // Arrange
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dsc_path = std::env::temp_dir().join(format!("sigmaos-sbuild-{nanos}.dsc"));
    fs::write(
        &dsc_path,
        "Format: 3.0 (native)\nSource: demo\nBinary: demo\nVersion: 1.0\n",
    )
    .unwrap();
    let bin = env!("CARGO_BIN_EXE_sigmaos-sbuild");

    // Act
    let inspect = Command::new(bin)
        .args(["--inspect-dsc", "--json", dsc_path.to_str().unwrap()])
        .output()
        .unwrap();
    let buildinfo = Command::new(bin)
        .args([
            "--suite",
            "trixie",
            "--emit-buildinfo",
            dsc_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    fs::remove_file(&dsc_path).unwrap();

    // Assert
    assert!(inspect.status.success());
    assert!(String::from_utf8_lossy(&inspect.stdout).contains("\"source\":\"demo\""));
    assert!(buildinfo.status.success());
    assert!(String::from_utf8_lossy(&buildinfo.stdout).contains("Format: 1.0"));
}
