use pretty_assertions::assert_eq;
use sigmaos_sbuild_lib::{plan_build, plan_to_json, BuildSpec, ChrootBackend, SbuildError};
use std::path::PathBuf;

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
    let spec = sigmaos_sbuild_lib::BuildSpec {
        suite: "trixie".into(),
        arch: "amd64".into(),
        dsc_path: "pkg.dsc".into(),
        backend: sigmaos_sbuild_lib::ChrootBackend::Unshare,
        jobs: 2,
        source_date_epoch: 42,
        nocheck: true,
        dry_run: true,
    };
    let plan = sigmaos_sbuild_lib::plan_build(&spec).unwrap();

    // Act
    let script = plan.to_shell_script();

    // Assert
    assert!(script.starts_with("#!/bin/sh\nset -eu\n"));
    assert!(script.contains("export SOURCE_DATE_EPOCH='42'"));
    assert!(script.contains("export DEB_BUILD_OPTIONS='parallel=2 nocheck'"));
    assert!(script.contains("'sbuild' '--chroot-mode' 'unshare'"));
    assert!(script.trim_end().ends_with("'pkg.dsc'"));
}
