//! SigmaOS-sbuild — Clean-room Debian package chroot builder for SigmaOS.
//!
//! Validates suites (rejecting floating `stable`), architectures, `.dsc` paths,
//! `SOURCE_DATE_EPOCH`, and `DEB_BUILD_OPTIONS`, and builds deterministic
//! `schroot`/`unshare` invocation plans.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

/// Supported target architectures for clean-room builds.
pub const SUPPORTED_ARCHES: &[&str] = &["amd64", "arm64", "riscv64", "i386", "all"];

/// Errors raised by clean-room build planning.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SbuildError {
    /// Floating suite names like `stable` or `testing` are rejected.
    #[error("floating suite '{0}' is forbidden; pin a named suite (e.g. trixie)")]
    FloatingSuite(String),
    /// Empty or invalid suite name.
    #[error("invalid suite name: '{0}'")]
    InvalidSuite(String),
    /// Unsupported target architecture.
    #[error("unsupported architecture '{0}'")]
    UnsupportedArch(String),
    /// Invalid or unsafe `.dsc` path.
    #[error("invalid .dsc path '{0}': {1}")]
    InvalidDscPath(String, &'static str),
    /// Invalid parallelism count.
    #[error("jobs must be >= 1, got {0}")]
    InvalidJobs(usize),
}

/// Chroot isolation backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChrootBackend {
    /// Unprivileged Linux user-namespace (`unshare`) chroot.
    Unshare,
    /// `schroot` session-managed chroot.
    Schroot,
}

impl ChrootBackend {
    /// Parse backend name.
    pub fn parse(raw: &str) -> Result<Self, SbuildError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "unshare" => Ok(Self::Unshare),
            "schroot" => Ok(Self::Schroot),
            other => Err(SbuildError::InvalidSuite(format!(
                "unknown backend '{other}'"
            ))),
        }
    }

    /// Canonical string representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unshare => "unshare",
            Self::Schroot => "schroot",
        }
    }
}

/// Clean-room build specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildSpec {
    /// Pinned suite name (e.g. `trixie`, `trixie-sigmaos`).
    pub suite: String,
    /// Target architecture (e.g. `amd64`, `arm64`, `riscv64`).
    pub arch: String,
    /// Path to the `.dsc` source package file.
    pub dsc_path: PathBuf,
    /// Isolation backend.
    pub backend: ChrootBackend,
    /// Parallel build jobs (`DEB_BUILD_OPTIONS=parallel=N`).
    pub jobs: usize,
    /// Deterministic build timestamp (`SOURCE_DATE_EPOCH`).
    pub source_date_epoch: u64,
    /// Whether to skip `%check` / `dh_auto_test`.
    pub nocheck: bool,
    /// Dry-run mode (plan only, no chroot mutation).
    pub dry_run: bool,
}

/// Deterministic clean-room build execution plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildPlan {
    /// Chroot profile identifier (e.g. `trixie-amd64-sbuild`).
    pub chroot_name: String,
    /// Deterministic environment variables for the build.
    pub env: BTreeMap<String, String>,
    /// Ordered command arguments.
    pub command: Vec<String>,
}

/// Validate a suite name, rejecting floating aliases (`stable`, `testing`, `unstable`).
pub fn validate_suite(suite: &str) -> Result<String, SbuildError> {
    let s = suite.trim();
    if s.is_empty()
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(SbuildError::InvalidSuite(suite.to_string()));
    }
    if matches!(s, "stable" | "oldstable" | "testing" | "unstable") {
        return Err(SbuildError::FloatingSuite(s.to_string()));
    }
    Ok(s.to_string())
}

/// Validate a `.dsc` path against traversal (`..`) and extension rules.
pub fn validate_dsc_path(path: &Path) -> Result<PathBuf, SbuildError> {
    let raw = path.display().to_string();
    if raw.is_empty() {
        return Err(SbuildError::InvalidDscPath(raw, "empty path"));
    }
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(SbuildError::InvalidDscPath(
            raw,
            "parent traversal '..' is forbidden",
        ));
    }
    if path.extension().and_then(|e| e.to_str()) != Some("dsc") {
        return Err(SbuildError::InvalidDscPath(raw, "file must end in .dsc"));
    }
    Ok(path.to_path_buf())
}

/// Build a deterministic clean-room [`BuildPlan`] from a [`BuildSpec`].
pub fn plan_build(spec: &BuildSpec) -> Result<BuildPlan, SbuildError> {
    let suite = validate_suite(&spec.suite)?;
    if !SUPPORTED_ARCHES.contains(&spec.arch.as_str()) {
        return Err(SbuildError::UnsupportedArch(spec.arch.clone()));
    }
    let dsc = validate_dsc_path(&spec.dsc_path)?;
    if spec.jobs == 0 {
        return Err(SbuildError::InvalidJobs(0));
    }

    let chroot_name = format!("{suite}-{}-sbuild", spec.arch);
    let mut deb_opts = vec![format!("parallel={}", spec.jobs)];
    if spec.nocheck {
        deb_opts.push("nocheck".to_string());
    }

    let mut env = BTreeMap::new();
    env.insert(
        "SOURCE_DATE_EPOCH".to_string(),
        spec.source_date_epoch.to_string(),
    );
    env.insert("DEB_BUILD_OPTIONS".to_string(), deb_opts.join(" "));
    env.insert("LC_ALL".to_string(), "C.UTF-8".to_string());
    env.insert("TZ".to_string(), "UTC".to_string());

    let mut command = vec![
        "sbuild".to_string(),
        "--chroot-mode".to_string(),
        spec.backend.as_str().to_string(),
        "-d".to_string(),
        suite,
        "--arch".to_string(),
        spec.arch.clone(),
        "-c".to_string(),
        chroot_name.clone(),
        "-j".to_string(),
        spec.jobs.to_string(),
    ];
    if spec.dry_run {
        command.push("--dry-run".to_string());
    }
    command.push(dsc.display().to_string());

    Ok(BuildPlan {
        chroot_name,
        env,
        command,
    })
}

/// Render a [`BuildPlan`] as compact JSON.
pub fn plan_to_json(plan: &BuildPlan) -> String {
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let env_items: Vec<String> = plan
        .env
        .iter()
        .map(|(k, v)| format!("\"{}\":\"{}\"", esc(k), esc(v)))
        .collect();
    let cmd_items: Vec<String> = plan
        .command
        .iter()
        .map(|c| format!("\"{}\"", esc(c)))
        .collect();
    format!(
        "{{\"chroot\":\"{}\",\"env\":{{{}}},\"command\":[{}]}}",
        esc(&plan.chroot_name),
        env_items.join(","),
        cmd_items.join(",")
    )
}

impl BuildPlan {
    /// Render the plan as an executable POSIX shell script: env exports
    /// followed by the quoted command. Suitable for `sh -n` validation
    /// or manual review before a real chroot run.
    pub fn to_shell_script(&self) -> String {
        let mut out = String::from("#!/bin/sh\nset -eu\n");
        for (k, v) in &self.env {
            out.push_str(&format!("export {k}='{}'\n", v.replace('\'', "'\\''")));
        }
        let cmd = self
            .command
            .iter()
            .map(|c| format!("'{}'", c.replace('\'', "'\\''")))
            .collect::<Vec<_>>()
            .join(" ");
        out.push_str(&format!("{cmd}\n"));
        out
    }
}
