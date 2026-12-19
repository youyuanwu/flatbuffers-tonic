set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-NonInteractive", "-Command"]

# Task logic lives in xtask/ so it runs the same on every platform.
# Cargo recipes below use the workspace-local flatc.
export FLATC_PATH := `cargo xtask flatc-path`

default:
    @just --list

# Download the pinned flatc release into .tools/flatc/<version>
install-flatc:
    cargo xtask install-flatc

# Print the workspace-local flatc path
flatc-path:
    @cargo xtask flatc-path

# Remove all workspace-local flatc installs
clean-flatc:
    cargo xtask clean-flatc

build: install-flatc
    cargo build --workspace --all-targets

test: install-flatc
    cargo test --workspace

clippy: install-flatc
    cargo clippy --workspace --all-targets -- -D warnings
