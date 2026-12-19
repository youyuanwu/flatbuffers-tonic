use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

use flatbuffers_reflection::reflection::{Schema, root_as_schema, root_as_schema_unchecked};

/// Owned, verified BFBS data for the reflection crate's FlatBuffers runtime.
pub struct OwnedSchema {
    buf: Vec<u8>,
}

impl OwnedSchema {
    pub fn get_ref(&self) -> Schema<'_> {
        // SAFETY: compile_reflection_schema verifies the buffer before storing it.
        unsafe { root_as_schema_unchecked(&self.buf) }
    }

    pub fn get_slice(&self) -> &[u8] {
        &self.buf
    }

    pub fn into_bytes(self) -> bytes::Bytes {
        self.buf.into()
    }
}

fn get_temp_subdir_name(prefix: &str) -> String {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let pid = std::process::id();
    format!("{prefix}_{timestamp}_{pid}")
}

fn get_flatbuffers_util_temp_dir() -> PathBuf {
    let temp_dir = std::env::temp_dir().join("flatbuffers_util_bfbs");
    fs::create_dir_all(&temp_dir).expect("Failed to create temp dir");
    temp_dir
}

/// Use temp dir $TEMP/flatbuffers_util_bfbs/<file_stem>_<timestamp>_<pid>/<file_stem>.bfbs
/// to store the generated bfbs file, then read and verify it.
pub fn compile_reflection_schema(fbs_path: &Path) -> OwnedSchema {
    // out file has a different extension
    let fbs_file_name = fbs_path
        .file_stem()
        .expect("Failed to get file stem")
        .to_str()
        .expect("Failed to convert OsStr to str")
        .to_owned();
    let temp_subdir = get_temp_subdir_name(&fbs_file_name);
    let temp_full_dir = get_flatbuffers_util_temp_dir().join(temp_subdir);
    fs::create_dir_all(&temp_full_dir).expect("Failed to create temp dir");

    let status = flatc_command()
        .args(["--binary", "--schema", "-o"])
        .arg(&temp_full_dir)
        .arg(fbs_path)
        .status()
        .expect("Failed to execute flatc for reflection schema generation");
    assert!(
        status.success(),
        "flatc command for reflection schema generation failed"
    );

    let schema_file_path = temp_full_dir.join(format!("{fbs_file_name}.bfbs"));
    assert!(schema_file_path.exists());

    // Read the temp file
    let schema_data = fs::read(&schema_file_path).expect("Failed to read schema file");
    root_as_schema(&schema_data).expect("Failed to verify reflection schema");

    // remove temp file
    let _ = fs::remove_dir_all(temp_full_dir);
    OwnedSchema { buf: schema_data }
}

/// Use `FLATC_PATH` when set; otherwise look up `flatc` on `PATH`.
pub fn flatc_command() -> Command {
    Command::new(std::env::var_os("FLATC_PATH").unwrap_or_else(|| "flatc".into()))
}
