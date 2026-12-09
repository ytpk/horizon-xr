# Horizon Quest

Minecraft: Java Edition 26.3 rewritten in Rust (wgpu), with a standalone Meta Quest 3/3S VR port
(`horizon-xr`, `horizon-visor`, `horizon-vivecraft`, `horizon-quest*` in `crates/`). Vanilla, and the
Visor and Vivecraft mods for VR, are the specification.

- While editing: `cargo check -p <crate>`.
- Before finishing: `cargo fmt`, `cargo clippy -p <crate> --all-targets -- -D warnings`,
  `cargo test -p <crate>`.
