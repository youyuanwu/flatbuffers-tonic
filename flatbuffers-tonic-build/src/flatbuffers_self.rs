use std::{ffi::OsStr, path::Path};

use flatbuffers_util::reflect::flatc_command;

pub(crate) fn compile_flat_buffer_self<P>(fbs_path: &[P]) -> Result<(), Box<dyn std::error::Error>>
where
    P: AsRef<Path>,
{
    if fbs_path.is_empty() {
        return Ok(());
    }

    println!("cargo:rerun-if-env-changed=FLATC_PATH");
    println!("cargo:rerun-if-env-changed=FLATC_SKIP_VERSION_CHECK");
    let output_dir = std::env::var_os("OUT_DIR").ok_or("OUT_DIR is not set")?;
    if std::env::var_os("FLATC_SKIP_VERSION_CHECK").as_deref() != Some(OsStr::new("1")) {
        check_flatc_version()?;
    }

    // Generate each schema separately to avoid flatc's multi-file generation issues.
    for path in fbs_path {
        let path = path.as_ref();
        let file_stem = path
            .file_stem()
            .ok_or_else(|| format!("schema path has no file stem: {}", path.display()))?;
        let output_path = Path::new(&output_dir).join("flatbuffers").join(file_stem);
        let status = flatc_command()
            .args(["--rust", "--rust-module-root-file", "-o"])
            .arg(output_path)
            .arg(path)
            .status()
            .map_err(|err| format!("failed to run flatc for {}: {err}", path.display()))?;
        if !status.success() {
            return Err(format!("flatc failed for {} ({status})", path.display()).into());
        }
        println!("cargo:rerun-if-changed={}", path.display());
    }
    Ok(())
}

fn check_flatc_version() -> Result<(), Box<dyn std::error::Error>> {
    let version = flatc_command()
        .arg("--version")
        .output()
        .map_err(|err| format!("failed to run flatc --version: {err}"))?;
    if !version.status.success() {
        return Err(format!(
            "flatc --version failed ({}): {}",
            version.status,
            String::from_utf8_lossy(&version.stderr).trim()
        )
        .into());
    }
    let version = String::from_utf8_lossy(&version.stdout);
    if !version.trim().starts_with("flatc version 26.") {
        return Err(format!(
            "flatc 26 is required by default; got {:?}. Set FLATC_SKIP_VERSION_CHECK=1 to use a different version at your own risk",
            version.trim()
        )
        .into());
    }
    Ok(())
}
