The build needs the [`flatc` release](https://github.com/google/flatbuffers/releases)
matching `workspace.dependencies.flatbuffers` in [Cargo.toml](../Cargo.toml).
Install it into the workspace with `cargo xtask install-flatc`, or with
[`just`](https://github.com/casey/just):

```sh
just install-flatc  # downloads flatc into .tools/flatc/<version>/
just test           # also: just build, just clippy
```

`install-flatc` verifies the release zip against the SHA-256 digest pinned in
[xtask/src/main.rs](../xtask/src/main.rs). Add the digests there when bumping `flatbuffers`.

The `just` recipes set `FLATC_PATH` to the local compiler. For plain `cargo`,
set `FLATC_PATH` to the output of `cargo xtask flatc-path`, or put a matching `flatc` on `PATH`.
`cargo xtask clean-flatc` removes local installs. CI uses the same commands.

The published `flatbuffers-reflection` crate still uses FlatBuffers 25 internally.
`compile_reflection_schema` returns `OwnedSchema` so those reflection types stay
separate from the FlatBuffers 26 types used for application messages.