# SCADCraft

**OpenSCAD syntax. Pure-Rust geometry. One desktop-class egui UI on native and WebAssembly.**

[![CI](https://github.com/tizbac/scadcraft/actions/workflows/ci.yml/badge.svg)](https://github.com/tizbac/scadcraft/actions/workflows/ci.yml)
[![Deploy WebAssembly app to GitHub Pages](https://github.com/tizbac/scadcraft/actions/workflows/pages.yml/badge.svg)](https://github.com/tizbac/scadcraft/actions/workflows/pages.yml)
[![Live demo](https://img.shields.io/badge/live%20demo-tizbac.github.io%2Fscadcraft-f5b942)](https://tizbac.github.io/scadcraft/)

**▶ Live demo in the browser:** <https://tizbac.github.io/scadcraft/>

SCADCraft is a small wrapper application by [Tiziano Bacocco](https://github.com/tizbac)
around [OpenRSCAD](https://github.com/matthova/openrscad). OpenRSCAD provides the clean-room,
OpenSCAD-compatible language front end (`openrscad-syntax`, `openrscad-ir`,
`openrscad-eval`) and the pure-Rust geometry renderer (`openrscad-geom`, vendored here as
`scadcraft-geom`). SCADCraft adds the shared egui desktop/browser interface, the native and
WebAssembly runners, the CLI wrapper, file handling and export workflow.

The result is an OpenSCAD-compatible scripted solid modeler written entirely in Rust. A `.scad`
file opens as-is: the same language, modules, functions, primitives, transformations, boolean
operations, extrusions and `include`/`use` rules as OpenSCAD. The same Rust application runs as
a native desktop app, as a WebAssembly app in the browser (WebGL2), and as an OpenSCAD-style
command-line renderer.

![SCADCraft desktop](docs/screenshots/desktop.png)

> SCADCraft is an independent project, not affiliated with or endorsed by the OpenSCAD project.
> It targets the stable OpenSCAD 2021.01 language and modeling surface and is checked
> case-by-case against the stock OpenSCAD CLI. See [Compatibility](#compatibility) for the
> measured differences.

---

## Why it is different

- **One UI, two runners — like WordCraft.** The complete interface lives in
  [`crates/scadcraft-ui`](crates/scadcraft-ui): top bar, syntax-highlighted editor, customizer,
  console, OpenGL viewport, export menu and file drag-and-drop. The desktop binary and the
  browser build are thin `eframe` wrappers around the same `ScadcraftApp`. There is no separate
  HTML/JavaScript clone of the interface.
- **Completely in Rust.** Parsing, evaluation, CSG, tessellation, 2D booleans, export and the UI
  are Rust. The geometry kernel is the pure-Rust Manifold port. The native-only C++ Manifold
  backend that upstream ships was removed from the vendored geometry crate, so desktop and
  WebAssembly execute identical geometry code and building needs no C++ toolchain.
- **OpenSCAD CLI workflow.** `-o`, `-D`, `-p`/`-P`, `-d`, `--check`, `--hardwarnings`,
  `--export-format`, multiple outputs, `-` for stdout, `--check-parameters` and
  `--check-parameter-ranges` follow OpenSCAD's command-line conventions.
- **Storytold craft libraries.** STL import/export goes through `craft-mesh`, the Craft suite's
  bounded, mirror-aware mesh codec over its neutral `Scene` model.
- **Output checked against OpenSCAD.** The test suite renders each corpus `.scad` file with both
  engines and compares geometry: volume, surface area, bounding box, centroid (3D), filled
  area/perimeter/contour count (2D), and `ECHO:` output. Current result: **58/58 oracle cases
  pass**, plus a **browser end-to-end test** against the WebAssembly build.

| | |
|---|---|
| **Desktop screenshot** | ![desktop](docs/screenshots/desktop.png) |
| **Browser screenshot** | ![browser](docs/screenshots/web.png) |

---

## Feature overview

### Language and evaluator

- Full OpenSCAD expression language: numbers, booleans, strings, vectors, ranges, `undef`,
  arithmetic, comparison, ternary, indexing, member access, function literals.
- `module` and `function` definitions, recursion, named and positional arguments, defaults,
  lexical closures, `children()` / `children(i)` / `$children`, `$parent_modules`.
- `for`, `intersection_for`, `if` / `else`, `let`, `assign`, list comprehensions with `for`,
  `if`, `let` and `each`.
- Dynamically scoped `$` special variables (`$fn`, `$fa`, `$fs`, `$t`, `$preview`, `$vpr`,
  `$vpt`, `$vpd`, `$vpf`, …).
- `include <file>` and `use <file>` with relative resolution and `OPENSCADPATH` libraries.
- `echo()`, `assert()`, warnings with source spans, structured diagnostics.
- Customizer annotations parsed into a schema (`// [min:step:max]`, dropdowns, checkboxes,
  strings, vectors, descriptions, groups) and rendered as live controls in the UI.
- `*`, `!`, `#`, `%` modifiers (disabled, root, highlight, background).
- OpenSCAD-compatible `text()` with bundled Liberation fonts; native builds also discover
  installed system fonts.

### Geometry

- **3D primitives:** `cube`, `sphere`, `cylinder` (including cones and the exact OpenSCAD
  `$fn`/`$fa`/`$fs` fragment formula), `polyhedron` (convex and concave n-gon faces).
- **2D primitives:** `square`, `circle`, `polygon` with optional hole `paths`.
- **Booleans:** `union`, `difference`, `intersection` in 2D and 3D on a manifold kernel.
- **Transforms:** `translate`, `rotate` (Euler, axis-angle, `a=` forms), `scale`, `mirror`,
  `multmatrix`, `resize`.
- **Sweeps and 2D operations:** `linear_extrude` (`height`, `center`, `twist`, `slices`,
  `segments`, scalar/non-uniform `scale`), `rotate_extrude` (`angle`), `offset` (`r`, `delta`,
  `chamfer`), `projection` (`cut`), `roof` (convex profiles).
- **Combinations:** `hull`, `minkowski` (2D exact; 3D exact for convex operands and unions of
  convex parts, warned convex approximation for concave leaves).
- **Imports:** STL, OBJ, OFF, 3MF, AMF, SVG, DXF via `import()`; PNG/DAT heightmaps via
  `surface()`.
- **Display:** `color()` names, hex, RGB vectors and alpha; `#` highlight and `%` background
  groups reach the preview viewport.

### Desktop + web UI (the same code)

- Dark "workshop" theme shared by both targets.
- **OpenSCAD syntax highlighting** inside the editor (see
  [`highlight.rs`](crates/scadcraft-ui/src/highlight.rs)): keywords, built-in modules, built-in
  and user functions, numbers, strings, comments, `$special` variables and punctuation each get
  their own token style, with contiguous byte-range layout jobs so editing stays fast.
- **Customizer** panel with sliders (step snapping only when changed), drag numbers, checkboxes,
  dropdowns, text fields and vectors. Changing a control re-renders live, preserving every other
  literal exactly.
- **Live mode** with a short debounce, warm geometry cache and `Ctrl/Cmd+Enter` to render now.
- **OpenGL 3D viewport** embedded in egui through a glow paint callback: depth-tested shaded
  triangles, flat/wireframe overlay, model-scaled ground grid with X/Y axes, orbit / pan / zoom,
  fit/reset, transparent highlight groups, stats overlay and badges.
- **Console** showing `ECHO:`, warnings, geometry diagnostics, parse/eval errors with line and
  column, and render timings. Syntax errors show an error card over the last good model; fixing
  the source recovers immediately.
- **Export menu:** binary STL, ASCII STL, OBJ, 3MF, OFF, WRL, AMF, SVG, DXF, PDF, CSG and echo
  output. Native uses a save dialog; web downloads a Blob.
- **Files:** open dialog and drag-and-drop on native; file picker and drag-and-drop on web.
  Dropped `.scad` files become the active model; other files become companion assets for
  `include` / `use` / `import`.

---

## Screenshots

| Desktop (egui + glow, native) | Browser (same egui app via WebAssembly + WebGL2) |
|---|---|
| ![desktop](docs/screenshots/desktop.png) | ![browser](docs/screenshots/web.png) |

---

## Repository layout

```text
scadcraft/
├── apps/
│   ├── scadcraft/            native desktop runner (eframe + glow)
│   └── scadcraft-web/        browser runner (eframe WebRunner + glow)
├── crates/
│   ├── scadcraft-core/       parse → eval → render → measure/export API
│   ├── scadcraft-geom/       pure-Rust geometry renderer (vendored from OpenRSCAD,
│   │                         C++ backend removed, manifold-rust only)
│   ├── scadcraft-ui/         shared egui application: editor, highlighter, customizer,
│   │                         console, glow 3D viewport, file bridge, examples
│   ├── scadcraft-cli/        `scadcraft` command-line renderer
│   └── scadcraft-wasm/       headless wasm-bindgen engine for embedding
├── web/                      the browser shell that loads web/pkg (generated)
├── tests/
│   ├── corpus/               58 oracle cases (3D, 2D, echo)
│   ├── known_divergences/    documented cases outside the strict oracle
│   └── web/                  Playwright end-to-end test of the wasm app
├── scripts/
│   ├── oracle.py             compare SCADCraft with stock OpenSCAD
│   ├── build-web.sh          build wasm + wasm-bindgen glue
│   ├── serve-web.sh          serve web/ locally
│   └── e2e-web.sh            build, serve and run the browser test
└── docs/                     screenshots, compatibility notes
```

### Pipeline

```text
 .scad source
     │
     ▼   openrscad-syntax  (lexer + parser, git dependency, Apache-2.0 OR MIT)
   AST
     │
     ▼   openrscad-eval    (tree-walk + bytecode evaluator, Apache-2.0 OR MIT)
 CSG tree (openrscad-ir::Node)
     │
     ▼   scadcraft-geom    (vendored renderer, pure-Rust Manifold kernel)
 triangle mesh / 2D contours / display groups
     │
     ├──▶ scadcraft-core  metrics, preview channel, parameter/override helpers
     ├──▶ craft-mesh      STL read/write over the neutral Scene model
     └──▶ scadcraft-ui / scadcraft-cli / scadcraft-wasm / apps
```

`scadcraft-wasm` is the headless engine binding (mesh arrays, stats, diagnostics, export) for
embedding SCADCraft in other web apps; `apps/scadcraft-web` is the full shared-UI application.

---

## Build and run

Requirements: Rust 1.89+ (edition 2024), Python 3 for the oracle script, a GPU/OpenGL driver
(or WebGL2 browser) for the UI. No C++ compiler or CMake is needed.

### Command line

```bash
cargo build --release -p scadcraft-cli
./target/release/scadcraft --help
./target/release/scadcraft model.scad -o model.stl
./target/release/scadcraft -D width=40 -D depth=30 model.scad -o model.stl
./target/release/scadcraft -o profile.svg profile.scad
./target/release/scadcraft --check -D debug=true model.scad
```

The CLI binary is named **`scadcraft`**. The desktop binary is **`scadcraft-desktop`** so the two
never collide in `target/`.

Frequently used flags:

| Flag | Meaning |
|---|---|
| `-o FILE` | Output file; extension picks the format. Repeat for several files. `-` writes stdout with `--export-format`. |
| `--export-format FMT` | `stl`/`binstl`, `asciistl`, `off`, `obj`, `3mf`, `amf`, `wrl`, `svg`, `dxf`, `pdf`, `csg`, `echo`. |
| `-D NAME=VALUE` | Override a top-level parameter. Values are expressions (`-D "n=2*20"`). |
| `-p FILE.json -P SET` | Apply an OpenSCAD customizer parameter set. |
| `--check-parameters`, `--check-parameter-ranges` | Validate a parameter set against the model's schema/ranges. |
| `--check` | Evaluate and print echo/warnings only; no geometry output. |
| `--hardwarnings` | Exit non-zero if any warning was produced. |
| `-d FILE -m CMD` | Write a Make dependency rule for every file read. |
| `--summary`, `--info` | Print geometry statistics / build and kernel information. |
| `-q` | Quiet mode (errors only). |

Output formats: binary STL (default), ASCII STL, OFF, OBJ, 3MF, AMF, WRL, SVG, DXF, PDF, CSG tree
and echo text. STL is written and read with Storytold's `craft-mesh`.

### Desktop app

```bash
cargo run --release -p scadcraft-desktop
# or open a file directly:
cargo run --release -p scadcraft-desktop -- examples/enclosure.scad
```

The desktop app opens on the built-in Parametric enclosure example and renders it immediately.
Linux builds require the usual winit/OpenGL runtime libraries (X11 or Wayland).

### Browser (WebAssembly)

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130   # match Cargo.lock
./scripts/build-web.sh
./scripts/serve-web.sh                              # http://127.0.0.1:8080/
```

`web/pkg/` is generated by `scripts/build-web.sh`; a prebuilt copy is committed so the app can
be served from `web/` directly (for example GitHub Pages). The browser build uses WebGL2 and
does not need COOP/COEP headers or threads.

For deployment, `.github/workflows/pages.yml` rebuilds the wasm app and publishes `web/` to
GitHub Pages on every push to `main`.

### Release packages

Every GitHub release publishes, with a combined `SHA256SUMS.txt`:

- **Windows**: `scadcraft-<ver>-windows-x86_64-setup.exe` (NSIS per-user installer with Start Menu/Desktop shortcuts, `.scad` file association and uninstaller) and `scadcraft-<ver>-windows-x86_64-portable.zip`.
- **Linux**: `scadcraft_<ver>_amd64.deb`, `scadcraft-<ver>-1.x86_64.rpm` and `scadcraft-<ver>-linux-x86_64-portable.tar.gz`, containing `scadcraft-desktop`, the `scadcraft` CLI, desktop entry, icons, examples and license files.
- **Web**: `scadcraft-web-<ver>.zip`.

Local packaging: `scripts/package-linux.sh` (requires `dpkg-deb` and `rpmbuild`) and `scripts/package-windows.ps1` (Windows + NSIS). The CI workflow `.github/workflows/release.yml` builds all artifacts on tags `v*` and can be tested with `workflow_dispatch`.

### Embedding the headless engine

`crates/scadcraft-wasm` exposes `render(source, names, values, file_names, file_contents,
font_blobs) -> RenderResult`, `export_bytes(...)`, `parameters(source)`, `render_simple(source)`
and `version()`. Build it with:

```bash
cargo build --release -p scadcraft-wasm --target wasm32-unknown-unknown
wasm-bindgen target/wasm32-unknown-unknown/release/scadcraft_wasm.wasm \
  --target web --out-dir pkg --out-name scadcraft --no-typescript
```

---

## Testing

```bash
# Rust unit + integration tests (core pipeline, craft-mesh STL roundtrip, CLI flags,
# headless wasm API, syntax highlighter)
cargo test --workspace

# Output-wise oracle against the installed OpenSCAD (apt install openscad)
cargo build --release -p scadcraft-cli
python3 scripts/oracle.py --verbose

# Browser end-to-end test of the WebAssembly build (Playwright Chromium)
./scripts/e2e-web.sh
```

### Oracle corpus

`tests/corpus/` contains 58 cases. Each case is rendered by stock OpenSCAD and by SCADCraft from
the same source and compared by metrics, not bytes:

- **3D (38 cases)** → STL → volume (≤0.3 % or 0.03), surface area (≤0.8 %), bounding box
  (≤0.03), centroid (≤0.05), triangle count reported. Covers primitives, `$fn`/`$fa`/`$fs`,
  cones, polyhedra including a concave face, all transforms, booleans, hull, Minkowski, scale and
  twist extrusions, rotate-extrude, offset in both modes, polygons with holes, projection cuts,
  custom modules/functions, recursion, `children`, list comprehensions, `for`/`let`/`if`, STL
  import and nested CSG.
- **2D (14 cases)** → SVG → filled area with even-odd holes, perimeter, contour count and
  bounds. Covers square/circle, booleans, offset round/delta, holes, hull, Minkowski, projection,
  transforms, mirror and fragment settings.
- **Echo (6 cases)** → exact line-by-line comparison of `ECHO:` output for values, functions,
  comprehensions, scoping, `$special` variables, `children`, math and vector indexing.

Last run in this repository:

```text
58 passed, 0 failed in 6.7s
```

Every 3D and 2D case above matches to the reported precision (volume/area deltas print as
`0.000%`; only triangle counts differ where coplanar faces triangulate differently).

`tests/web/e2e.mjs` checks the wasm app in headless Chromium: first paint, orbit drag,
customizer slider → live re-render, editing source → re-render, STL export downloaded and its
binary volume verified (480 mm³), syntax error banner and recovery, and 2D SVG export. Last
run: **all checks passed, no browser console errors**.

---

## Compatibility

SCADCraft aims to open existing `.scad` files unchanged and match OpenSCAD's geometry and
console output. It targets OpenSCAD's stable 2021.01 surface and tracks the language/evaluator
behavior of OpenRSCAD's Apache/MIT crates. The strict oracle corpus passes in full; the
following differences are known and are either intentional or outside the strict corpus. The
longer register with measurements lives in [`docs/COMPATIBILITY.md`](docs/COMPATIBILITY.md).

| Area | Behavior |
|---|---|
| `linear_extrude` twist edge refinement | Matches OpenSCAD 2024.12+ (profile edges are refined along a twist, giving a smoother swept surface). OpenSCAD 2021.01 twists only corner vertices, so twisted extrusions can differ by up to ~2 % volume (a 90° twisted 10×6 square: 602.73 vs 614.40). `tests/known_divergences/linear_extrude_twist.scad`. |
| `roof()` | Exact for convex profiles. Concave profiles or holes need a general straight skeleton and are warned and skipped. Always enabled (experimental upstream). |
| 3D `minkowski()` | Exact for convex operands and for unions of convex parts (distributes over union). A genuinely concave leaf is approximated by its convex hull with a warning. 2D Minkowski is exact. |
| `rands()` | Reproducible xorshift PRNG; values differ from OpenSCAD's generator. |
| `textmetrics()` | Within ~0.01 mm of OpenSCAD's FreeType-quantized outline box. `text()` geometry uses the bundled Liberation fonts on web; native also registers system fonts. |
| Multi-object 3MF import | All build objects are assembled; OpenSCAD 2021.01 imports one. Single-object files match. |
| CLI extras not implemented | Raster PNG export, `--animate`, `--camera`, `--viewall`, and `ast`/`term`/`nef*` outputs. `--enable` and `--csglimit` are accepted and ignored; experimental features are always on. |
| `version()` / `version_num()` | Report the targeted baseline `[2021, 1, 0]` / `20210100`, not the installed OpenSCAD build. |
| `import()` paths | Resolved relative to the `.scad` file first, then `OPENSCADPATH`/libraries. OpenSCAD also accepts paths relative to the process working directory. |
| Customizer | Sliders, numbers, checkboxes, dropdowns, text and vectors are supported. Parameter-set JSON matches OpenSCAD's `parameterSets` format. |

Not every OpenSCAD corner is exercised by the 58 cases; the test corpus is deliberately kept
strict, and any newly discovered gap should be added to `docs/COMPATIBILITY.md` or
`tests/known_divergences/` with a minimal repro.

---

## Design notes

- **Why egui for both targets?** The request was to use the same UI as the desktop app, the way
  WordCraft does. `scadcraft-ui` has no `eframe` dependency: the native and web runners implement
  `eframe::App` by forwarding `ui()` to `ScadcraftApp::show()` and `on_exit()` to `destroy()`.
  The browser binary is the same layout and widget code, not a reimplementation.
- **3D viewport.** `egui` has no depth-buffered 3D primitive, so the viewer registers an
  `egui_glow::CallbackFn`. One GLSL program shades triangles, wireframe lines and the grid from
  a `(position, normal, color)` vertex stream. The callback clears the depth buffer in its own
  viewport rectangle, draws grid → solid → depth-tested wireframe, and restores GL state for
  egui. On native, `depth_buffer = 24` and 4× MSAA are requested; on web the default WebGL2
  drawing buffer already has a depth buffer.
- **Syntax highlighting.** A small hand-written OpenSCAD tokenizer builds an `epaint::LayoutJob`
  with contiguous `ByteIndex` ranges. Comments are italic gray, keywords purple, built-in
  modules teal, built-in/user-called functions blue, numbers amber, strings green, `$special`
  variables orange, punctuation slate. Because it runs inside `TextEdit::layouter`, it works
  identically on native and web.
- **STL through `craft-mesh`.** `scadcraft-core::export::to_stl_binary/ascii` convert the
  rendered mesh to a one-part `craft_mesh::Scene`; `craft_mesh::stl` validates limits, applies
  node transforms and handles mirrored winding. `read_stl` wraps the same reader for round-trip
  tests and embedding.
- **Pure-Rust geometry.** `crates/scadcraft-geom` is vendored from OpenRSCAD's `openrscad-geom`
  (Apache-2.0 OR MIT) with the native C++ `manifold-csg` backend deleted. Only
  `manifold-rust`, `geo`, `earcutr` and `miniz_oxide` remain. That is why the same geometry code
  runs in the desktop and browser apps and why there is no CMake/C++ step.

---

## Attribution and license

SCADCraft is licensed under **MIT OR Apache-2.0**. See [`LICENSE-MIT`](LICENSE-MIT),
[`LICENSE-APACHE`](LICENSE-APACHE) and [`NOTICE.md`](NOTICE.md).

It builds on open-source work, with thanks:

- **OpenRSCAD** (`matthova/openrscad`, Apache-2.0 OR MIT, pinned commit
  `1a45bd33f2886c32bda32fe6e8358a67ab03f5ef`): the `openrscad-syntax`, `openrscad-ir` and
  `openrscad-eval` crates are git dependencies; `openrscad-geom` is vendored into
  `crates/scadcraft-geom` with its C++ backend removed.
- **Storytold craft-libs** (`storytold/craft-libs`, MIT OR Apache-2.0, pinned commit
  `4be7bed28a06e3b2725c44e2ba59058a7bb6044c`): `craft-mesh` writes and reads STL.
- **egui / eframe / egui_glow / glow** (MIT OR Apache-2.0): the shared UI, windowing and
  OpenGL/WebGL2 rendering.
- **manifold-rust** (Apache-2.0): the pure-Rust Manifold geometry kernel.
- **rfd** (MIT): native open/save dialogs. **Playwright** (Apache-2.0): browser tests.
