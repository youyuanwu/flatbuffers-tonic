//! Workspace developer tasks. Run `cargo xtask help`.

use std::{
    env, fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

use sha2::{Digest, Sha256};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// SHA-256 digests published on the flatc GitHub release, as `(version, asset, sha256)`.
/// Add entries when bumping `flatbuffers` in the workspace `Cargo.toml`:
/// `gh api repos/google/flatbuffers/releases/tags/v<version> --jq '.assets[] | "\(.name) \(.digest)"'`
const FLATC_SHA256: &[(&str, &str, &str)] = &[
    (
        "26.12.11",
        "Windows.flatc.binary.zip",
        "941472ec6cddf8c08ffca6ad93d7b2894bfa58c57bac658ac3f059ecd148bb2f",
    ),
    (
        "26.12.11",
        "Linux.flatc.binary.clang++-18.zip",
        "14a98a8c2b8979e99edbbe0878e3cd50a0bec05bba69ffdb71319612d669060a",
    ),
    (
        "26.12.11",
        "Mac.flatc.binary.zip",
        "ab257bb0afb60c92548e725a3a70f7005bc78aff64d3e94f6687a0b10370b61c",
    ),
    (
        "26.12.11",
        "MacIntel.flatc.binary.zip",
        "eb4f53846be6984b22dbf20c1c27c39310ab6f1c0b7313843842d65cfeac29ab",
    ),
];

const USAGE: &str = "\
Usage: cargo xtask <command>

Commands:
  install-flatc  Download the pinned flatc release into .tools/flatc/<version>/
  flatc-path     Print the path of the workspace-local flatc
  clean-flatc    Remove .tools/flatc/

Environment:
  FLATC_VERSION  Override the version derived from Cargo.toml
  FLATC_SHA256   Override the pinned release zip digest";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["install-flatc"] => install_flatc(),
        ["flatc-path"] => flatc_path().map(|path| println!("{}", path.display())),
        ["clean-flatc"] => clean_flatc(),
        ["help" | "--help" | "-h"] => {
            println!("{USAGE}");
            Ok(())
        }
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the workspace root")
        .to_path_buf()
}

fn flatc_root() -> PathBuf {
    workspace_root().join(".tools").join("flatc")
}

/// flatc must match the `flatbuffers` crate version in `[workspace.dependencies]`.
fn flatc_version() -> Result<String> {
    let version = match env::var("FLATC_VERSION") {
        Ok(v) => v,
        Err(_) => {
            let manifest = fs::read_to_string(workspace_root().join("Cargo.toml"))?;
            workspace_flatbuffers_version(&manifest).unwrap_or_default()
        }
    };
    if !is_exact_version(&version) {
        return Err(format!(
            "flatc version must be X.Y.Z, got {version:?}; check FLATC_VERSION or \
             flatbuffers in [workspace.dependencies] in Cargo.toml"
        )
        .into());
    }
    Ok(version)
}

fn workspace_flatbuffers_version(manifest: &str) -> Option<String> {
    let mut in_section = false;
    for line in manifest.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.starts_with('[') {
            in_section = line == "[workspace.dependencies]";
            continue;
        }
        if !in_section {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() == "flatbuffers" {
            return value
                .trim()
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .map(str::to_owned);
        }
    }
    None
}

fn is_exact_version(version: &str) -> bool {
    let parts: Vec<_> = version.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

fn flatc_exe_name() -> &'static str {
    if cfg!(windows) { "flatc.exe" } else { "flatc" }
}

fn flatc_path() -> Result<PathBuf> {
    Ok(flatc_root().join(flatc_version()?).join(flatc_exe_name()))
}

fn release_asset() -> Result<&'static str> {
    match (env::consts::OS, env::consts::ARCH) {
        ("windows", _) => Ok("Windows.flatc.binary.zip"),
        ("linux", "x86_64") => Ok("Linux.flatc.binary.clang++-18.zip"),
        ("macos", "aarch64") => Ok("Mac.flatc.binary.zip"),
        ("macos", _) => Ok("MacIntel.flatc.binary.zip"),
        (os, arch) => Err(format!("no prebuilt flatc release binary for {os}/{arch}").into()),
    }
}

fn expected_sha256(version: &str, asset: &str) -> Result<String> {
    let sha256 = match env::var("FLATC_SHA256") {
        Ok(v) => v,
        Err(_) => FLATC_SHA256
            .iter()
            .find(|(v, a, _)| *v == version && *a == asset)
            .map(|(_, _, sha)| sha.to_string())
            .ok_or_else(|| {
                format!(
                    "no SHA-256 pinned for flatc {version} {asset}; add it to FLATC_SHA256 \
                     in xtask/src/main.rs or set the FLATC_SHA256 environment variable"
                )
            })?,
    };
    if sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("invalid SHA-256 digest {sha256:?}").into());
    }
    Ok(sha256.to_ascii_lowercase())
}

fn flatc_reports(exe: &Path, expected: &str) -> bool {
    Command::new(exe)
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == expected)
}

fn install_flatc() -> Result<()> {
    let version = flatc_version()?;
    let exe = flatc_path()?;
    let expected = format!("flatc version {version}");
    if flatc_reports(&exe, &expected) {
        println!("{expected} already installed at {}", exe.display());
        return Ok(());
    }

    let asset = release_asset()?;
    let sha256 = expected_sha256(&version, asset)?;
    let url = format!("https://github.com/google/flatbuffers/releases/download/v{version}/{asset}");

    let staging = flatc_root().join(format!(".download-{}", std::process::id()));
    fs::create_dir_all(&staging)?;
    let result = download_and_install(&url, &sha256, &staging, &exe, &expected);
    let _ = fs::remove_dir_all(&staging);
    result?;
    println!("Installed {expected} at {}", exe.display());
    Ok(())
}

fn download_and_install(
    url: &str,
    sha256: &str,
    staging: &Path,
    exe: &Path,
    expected: &str,
) -> Result<()> {
    let zip_path = staging.join("flatc.zip");
    println!("Downloading {url}");
    // curl ships with Windows 10+, macOS and Linux, which avoids a TLS stack here.
    let status = Command::new("curl")
        .args(["-fsSL", "--retry", "3", "-o"])
        .arg(&zip_path)
        .arg(url)
        .status()
        .map_err(|e| format!("failed to run curl: {e}"))?;
    if !status.success() {
        return Err(format!("curl failed to download {url}: {status}").into());
    }

    let bytes = fs::read(&zip_path)?;
    let actual: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if actual != sha256 {
        return Err(format!("SHA-256 mismatch for {url}: expected {sha256}, got {actual}").into());
    }

    let mut archive = zip::ZipArchive::new(io::Cursor::new(bytes))?;
    let mut entry = archive.by_name(flatc_exe_name())?;
    let mut contents = Vec::new();
    entry.read_to_end(&mut contents)?;
    let staged_exe = staging.join(flatc_exe_name());
    fs::write(&staged_exe, contents)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&staged_exe, fs::Permissions::from_mode(0o755))?;
    }
    if !flatc_reports(&staged_exe, expected) {
        return Err(format!("downloaded flatc does not report {expected:?}").into());
    }

    fs::create_dir_all(exe.parent().expect("flatc path has a parent"))?;
    if exe.exists() {
        fs::remove_file(exe)?;
    }
    fs::rename(&staged_exe, exe)?;
    Ok(())
}

fn clean_flatc() -> Result<()> {
    let root = flatc_root();
    if root.exists() {
        fs::remove_dir_all(&root)?;
        println!("Removed {}", root.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_flatbuffers_from_workspace_dependencies() {
        let manifest = "\
[dependencies]
flatbuffers = \"1.0.0\"

[workspace.dependencies]
flatbuffers-util = \"0.2\"
flatbuffers = \"26.12.11\" # pinned
";
        assert_eq!(
            workspace_flatbuffers_version(manifest).as_deref(),
            Some("26.12.11")
        );
        assert!(!is_exact_version("^26.12"));
        assert!(is_exact_version("26.12.11"));
    }
}
