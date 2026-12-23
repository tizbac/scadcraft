# NOTICE

SCADCraft is a small wrapper application by **Tiziano Bacocco** around
[OpenRSCAD](https://github.com/matthova/openrscad). SCADCraft's own wrapper,
interface, runners, CLI wrapper, file handling and export code is licensed under
MIT OR Apache-2.0 (see `LICENSE-MIT` and `LICENSE-APACHE`).
Copyright (c) 2026 Tiziano Bacocco.

It incorporates or depends on the following open-source works:

## OpenRSCAD

- Source: https://github.com/matthova/openrscad
- Pinned commit: `1a45bd33f2886c32bda32fe6e8358a67ab03f5ef`
- License: Apache-2.0 OR MIT (copyright The OpenRSCAD Authors)
- Use:
  - `openrscad-syntax`, `openrscad-ir` and `openrscad-eval` are Cargo git dependencies.
    They provide the clean-room OpenSCAD lexer, parser, AST, CSG intermediate representation,
    evaluator, customizer schema extraction and CSG tree serializer.
  - `crates/scadcraft-geom` is vendored from `crates/openrscad-geom` of the same commit.
    SCADCraft removed the native-only C++ Manifold backend (`manifold-csg`) and uses the
    pure-Rust `manifold-rust` kernel unconditionally. All other files retain their upstream
    content. See `crates/scadcraft-geom/README.md`.

## Storytold craft-libs

- Source: https://github.com/storytold/craft-libs
- Pinned commit: `4be7bed28a06e3b2725c44e2ba59058a7bb6044c`
- License: MIT OR Apache-2.0 (copyright Storytold / The Craft Authors)
- Use: the `craft-mesh` crate (with only its `stl` feature enabled) writes binary and ASCII STL
  from a neutral `Scene` and reads STL back in tests. SCADCraft supplies the conversion from its
  triangle mesh to `craft_mesh::Scene`.

## Rust crates (via crates.io, in addition to the above transitives)

- `manifold-rust` — Apache-2.0 — pure-Rust port of the Manifold solid modeling kernel.
- `geo`, `earcutr`, `miniz_oxide`, `thiserror`, `serde`, `serde_json` — used by the geometry and
  core crates under their respective MIT/Apache-2.0 licenses.
- `egui`, `eframe`, `egui_glow`, `glow`, `epaint`, `ecolor`, `emath` — MIT OR Apache-2.0 — the
  shared desktop/browser interface and OpenGL/WebGL2 painting.
- `clap` — MIT OR Apache-2.0 — command line parsing.
- `rfd` — MIT — native open/save dialogs.
- `wasm-bindgen`, `web-sys`, `js-sys`, `wasm-bindgen-futures` — MIT OR Apache-2.0 — browser
  bindings.
- `web-time` — MIT OR Apache-2.0 — monotonic clock on wasm and native.
- `tracing`/`log` and other transitive dependencies under their respective permissive licenses.

## Test-only tools

- **Playwright** (Apache-2.0) drives Chromium for the browser end-to-end test.
- **OpenSCAD** (GPL-2.0-or-later) is used only as an external reference binary by
  `scripts/oracle.py`; no OpenSCAD code is linked, bundled or redistributed by SCADCraft, and
  OpenSCAD is not required to build or run SCADCraft.

Full license texts of dependencies are available from their respective crates and repositories.
