//! SigmaOS-sbuild — Clean-room Debian package chroot builder for SigmaOS.
//!
//! Validates suites (rejecting floating `stable`), architectures, `.dsc` paths,
//! `SOURCE_DATE_EPOCH`, and `DEB_BUILD_OPTIONS`, parses `.dsc` source manifests,
//! generates deterministic `.buildinfo` and `.changes` metadata, and builds
//! deterministic `schroot`/`unshare` invocation plans.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

/// Supported target architectures for clean-room builds.
pub const SUPPORTED_ARCHES: &[&str] = &["amd64", "arm64", "riscv64", "i386", "all"];

/// Errors raised by clean-room build planning and `.dsc` parsing.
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
    /// Malformed `.dsc` manifest content.
    #[error("malformed .dsc manifest: {0}")]
    MalformedDsc(String),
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

/// Additional sbuild flags controlling architecture-independent and source outputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BuildFlags {
    /// Build `Architecture: all` binary packages (`--arch-all` vs `--no-arch-all`).
    pub arch_all: bool,
    /// Also build source package (`-s` / `--source`).
    pub include_source: bool,
}

/// Checksum entry from a `.dsc` `Checksums-Sha256` or `Files` stanza.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DscChecksumEntry {
    /// Hex digest (64 chars for SHA-256).
    pub digest: String,
    /// File byte size.
    pub size: u64,
    /// Referenced tarball or debian tarball filename.
    pub filename: String,
}

/// Parsed RFC822 `.dsc` source package manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DscManifest {
    /// `Format` field (e.g. `3.0 (quilt)`).
    pub format: String,
    /// `Source` package name.
    pub source: String,
    /// `Binary` package names.
    pub binary: Vec<String>,
    /// `Architecture` list.
    pub architecture: Vec<String>,
    /// `Version` string.
    pub version: String,
    /// `Maintainer` identity.
    pub maintainer: String,
    /// `Build-Depends` clauses.
    pub build_depends: Vec<String>,
    /// `Build-Depends-Indep` clauses.
    pub build_depends_indep: Vec<String>,
    /// `Build-Conflicts` clauses.
    pub build_conflicts: Vec<String>,
    /// `Checksums-Sha256` entries.
    pub checksums_sha256: Vec<DscChecksumEntry>,
}

impl DscManifest {
    /// Render summary as compact JSON.
    pub fn to_json(&self) -> String {
        let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let list = |items: &[String]| {
            items
                .iter()
                .map(|x| format!("\"{}\"", esc(x)))
                .collect::<Vec<_>>()
                .join(",")
        };
        format!(
            "{{\"source\":\"{}\",\"version\":\"{}\",\"format\":\"{}\",\"binary\":[{}],\"architecture\":[{}],\"build_depends\":[{}],\"sha256_entries\":{}}}",
            esc(&self.source),
            esc(&self.version),
            esc(&self.format),
            list(&self.binary),
            list(&self.architecture),
            list(&self.build_depends),
            self.checksums_sha256.len(),
        )
    }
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
    if matches!(
        s,
        "stable" | "oldstable" | "oldoldstable" | "testing" | "unstable"
    ) {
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

/// Parse an RFC822 `.dsc` manifest (optionally PGP-clearsigned).
pub fn parse_dsc(input: &str) -> Result<DscManifest, SbuildError> {
    let mut fields: BTreeMap<String, String> = BTreeMap::new();
    let mut last_key: Option<String> = None;
    let mut in_pgp_header = false;
    let mut in_pgp_sig = false;

    for raw_line in input.lines() {
        let line = raw_line.trim_end_matches('\r');
        if line == "-----BEGIN PGP SIGNED MESSAGE-----" {
            in_pgp_header = true;
            continue;
        }
        if line == "-----BEGIN PGP SIGNATURE-----" {
            in_pgp_sig = true;
            continue;
        }
        if in_pgp_sig {
            if line == "-----END PGP SIGNATURE-----" {
                in_pgp_sig = false;
            }
            continue;
        }
        if in_pgp_header {
            if line.trim().is_empty() {
                in_pgp_header = false;
            }
            continue;
        }
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with(' ') || line.starts_with('\t') {
            if let Some(ref key) = last_key {
                if let Some(val) = fields.get_mut(key) {
                    if !val.is_empty() {
                        val.push('\n');
                    }
                    val.push_str(line.trim());
                }
            }
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            fields.insert(key.clone(), v.trim().to_string());
            last_key = Some(key);
        }
    }

    let source = fields
        .get("source")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| SbuildError::MalformedDsc("missing Source field".into()))?;
    let version = fields
        .get("version")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| SbuildError::MalformedDsc("missing Version field".into()))?;

    let mut checksums_sha256 = Vec::new();
    if let Some(raw_sums) = fields.get("checksums-sha256") {
        for entry_line in raw_sums.lines().filter(|l| !l.trim().is_empty()) {
            let parts: Vec<&str> = entry_line.split_whitespace().collect();
            if parts.len() != 3 {
                return Err(SbuildError::MalformedDsc(format!(
                    "invalid Checksums-Sha256 line: '{entry_line}'"
                )));
            }
            let digest = parts[0];
            if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(SbuildError::MalformedDsc(format!(
                    "invalid SHA-256 digest '{digest}'"
                )));
            }
            let size: u64 = parts[1].parse().map_err(|_| {
                SbuildError::MalformedDsc(format!("invalid file size '{}'", parts[1]))
            })?;
            let filename = parts[2];
            if filename.contains("..") || filename.starts_with('/') {
                return Err(SbuildError::MalformedDsc(format!(
                    "unsafe filename '{filename}' in Checksums-Sha256"
                )));
            }
            checksums_sha256.push(DscChecksumEntry {
                digest: digest.to_string(),
                size,
                filename: filename.to_string(),
            });
        }
    }

    Ok(DscManifest {
        format: fields
            .get("format")
            .cloned()
            .unwrap_or_else(|| "3.0 (quilt)".to_string()),
        source,
        binary: split_csv(fields.get("binary").map(String::as_str).unwrap_or("")),
        architecture: split_ws(fields.get("architecture").map(String::as_str).unwrap_or("")),
        version,
        maintainer: fields.get("maintainer").cloned().unwrap_or_default(),
        build_depends: split_csv(
            fields
                .get("build-depends")
                .map(String::as_str)
                .unwrap_or(""),
        ),
        build_depends_indep: split_csv(
            fields
                .get("build-depends-indep")
                .map(String::as_str)
                .unwrap_or(""),
        ),
        build_conflicts: split_csv(
            fields
                .get("build-conflicts")
                .map(String::as_str)
                .unwrap_or(""),
        ),
        checksums_sha256,
    })
}

fn split_csv(raw: &str) -> Vec<String> {
    raw.split([',', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect()
}

fn split_ws(raw: &str) -> Vec<String> {
    raw.split_whitespace().map(ToString::to_string).collect()
}

/// Build a deterministic clean-room [`BuildPlan`] from a [`BuildSpec`].
pub fn plan_build(spec: &BuildSpec) -> Result<BuildPlan, SbuildError> {
    plan_build_with_flags(spec, BuildFlags::default())
}

/// Build a deterministic clean-room [`BuildPlan`] with explicit [`BuildFlags`].
pub fn plan_build_with_flags(
    spec: &BuildSpec,
    flags: BuildFlags,
) -> Result<BuildPlan, SbuildError> {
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
    if flags.arch_all {
        command.push("--arch-all".to_string());
    } else {
        command.push("--no-arch-all".to_string());
    }
    if flags.include_source {
        command.push("--source".to_string());
    }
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

/// Render a deterministic `.buildinfo` (`Format: 1.0`) document for a [`DscManifest`] and [`BuildPlan`].
pub fn render_buildinfo(dsc: &DscManifest, spec: &BuildSpec, plan: &BuildPlan) -> String {
    let binary_str = if dsc.binary.is_empty() {
        dsc.source.clone()
    } else {
        dsc.binary.join(" ")
    };
    let mut out = format!(
        "Format: 1.0\n\
         Source: {}\n\
         Binary: {}\n\
         Architecture: {}\n\
         Version: {}\n\
         Build-Origin: SigmaOS\n\
         Build-Architecture: {}\n\
         Build-Date: @{}\n\
         Environment:\n",
        dsc.source, binary_str, spec.arch, dsc.version, spec.arch, spec.source_date_epoch
    );
    for (k, v) in &plan.env {
        out.push_str(&format!(" {k}=\"{v}\"\n"));
    }
    out
}

/// Render a deterministic `.changes` (`Format: 1.8`) document for a [`DscManifest`] and [`BuildSpec`].
pub fn render_changes(dsc: &DscManifest, spec: &BuildSpec) -> String {
    let binary_str = if dsc.binary.is_empty() {
        dsc.source.clone()
    } else {
        dsc.binary.join(" ")
    };
    let mut out = format!(
        "Format: 1.8\n\
         Date: @{}\n\
         Source: {}\n\
         Binary: {}\n\
         Architecture: {}\n\
         Version: {}\n\
         Distribution: {}\n\
         Urgency: medium\n\
         Maintainer: {}\n",
        spec.source_date_epoch,
        dsc.source,
        binary_str,
        spec.arch,
        dsc.version,
        spec.suite,
        if dsc.maintainer.is_empty() {
            "SigmaOS Maintainers <maintainers@sigmaos.org>"
        } else {
            &dsc.maintainer
        }
    );
    if !dsc.checksums_sha256.is_empty() {
        out.push_str("Checksums-Sha256:\n");
        for c in &dsc.checksums_sha256 {
            out.push_str(&format!(" {} {} {}\n", c.digest, c.size, c.filename));
        }
    }
    out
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
