Install the [`flatc` release](https://github.com/google/flatbuffers/releases)
matching `workspace.dependencies.flatbuffers` in [Cargo.toml](../Cargo.toml).
CI uses that version too. Add `flatc` to `PATH` or set `FLATC_PATH` to the compiler executable.

The published `flatbuffers-reflection` crate still uses FlatBuffers 25 internally.
`compile_reflection_schema` returns `OwnedSchema` so those reflection types stay
separate from the FlatBuffers 26 types used for application messages.