# Compatibility notes

SCADCraft's target is OpenSCAD's stable language and modeling surface (2021.01 baseline) as
documented publicly and measured through the installed `openscad` CLI. This register records
what is verified and every known difference. If you find a new one, add a minimal `.scad` repro
under `tests/corpus/` if SCADCraft already matches, or under `tests/known_divergences/` with a
short explanation here.

## Verified in the oracle corpus

`python3 scripts/oracle.py` renders the same source with stock OpenSCAD and SCADCraft. Metrics
come from parsed STL/SVG files, never from SCADCraft's own reported statistics.

### 3D tolerances

| Metric | Tolerance |
|---|---|
| Volume | `max(0.03, 0.3 % of OpenSCAD volume)` |
| Surface area | `0.8 %` relative |
| Bounding box, per axis | `0.03` absolute |
| Centroid, per axis | `0.05` absolute |
| Triangle count | reported, not required to match (coplanar triangulation may differ) |

38 cases: cube (offset/centered), sphere (`$fn` and `$fa`/`$fs`), cylinder/cone and default
fragments, difference, union, intersection, hull, Minkowski, all transforms including
`multmatrix`, `resize`, negative `scale` and `mirror`, polyhedron cube and a concave polygon
face, linear extrude (scale, non-uniform scale, center), rotate extrude (full and 270°),
2D booleans extruded, offset round and delta, polygon with a hole, modules/functions/list
comprehensions, recursive `children`, `color` opacity (geometry only), projection cut, STL
import, `let`/`if`/ternary in geometry, `$fn = 1`, nested CSG, offset rotate-extrude.

### 2D tolerances

| Metric | Tolerance |
|---|---|
| Filled area (even-odd with holes) | `max(0.02, 0.25 %)` |
| Total perimeter | `0.4 %` relative |
| Bounds | `0.03` absolute |
| Contour count | exact |

14 cases: centered square, `$fn` circle, difference, union overlap, intersection, round offset,
delta offset, polygon with hole, hull, Minkowski, projection cut, transforms, mirror,
`$fa`/`$fs`.

### Echo

6 cases: literals/strings/undef/`str`, recursive functions and comprehensions, lexical vs
dynamic scoping, `children`/`$children`/`$parent_modules`, trig and rounding, vector indexing
and `each`. `ECHO:` lines must match OpenSCAD exactly, in order.

## Known divergences

### 1. `linear_extrude` edge refinement under twist (`tests/known_divergences/`)

SCADCraft uses the refined profile refinement introduced in newer OpenSCAD (2024.12+): when a
profile is twisted, its edges are subdivided according to the fragment settings so the swept
surface is closer to the ideal helix. OpenSCAD 2021.01 only rotates the original corner
vertices.

Measured with OpenSCAD 2021.01 installed in this environment:

```scad
linear_extrude(height = 10, twist = 90, slices = 24)
    square([10, 6], center = true);
```

| | OpenSCAD 2021.01 | SCADCraft |
|---|---:|---:|
| Triangles | 196 | 896 |
| Volume | 614.3966 | 602.7329 (−1.90 %) |
| Surface area | 503.7053 | 464.3996 (−7.81 %) |

A twist combined with a non-uniform top scale behaves the same way. Pure scale, center, height,
slices and segments cases pass in the strict corpus (`19b_linear_extrude_nonuniform_scale`). If
exact 2021.01 twisted-surface geometry is required, this is the first place to add a
compatibility switch.

### 2. `roof()`

- Convex profile: exact straight-skeleton roof, verified in upstream geometry tests.
- Concave profile or profile with holes: skipped with a warning. A general straight-skeleton
  algorithm (split events and inner wavefronts) is not implemented.

### 3. 3D `minkowski()`

- Convex + convex: exact (convex hull of pairwise vertex sums plus Minkowski sum).
- Union of convex parts: exact, because Minkowski distributes over union.
- A genuinely concave leaf mesh: approximated by its convex hull and reported as a geometry
  warning.
- 2D Minkowski: exact via triangulation and union.

### 4. Random numbers (`rands()`)

SCADCraft uses a deterministic xorshift generator. Same seed and call sequence are reproducible,
but values are not bit-identical to OpenSCAD's PRNG.

### 5. Text and font metrics

- `textmetrics()` reports ink boxes from exact glyph outlines; OpenSCAD reads FreeType's
  26.6 fixed-point metrics, so dimensions can differ by roughly 0.01 mm. Advance widths and
  alignments agree.
- Native builds register system fonts (fontconfig) when `text` appears in the source. Web
  builds use the bundled Liberation family unless the host registers font bytes through
  `register_font_data`; OS font access inside the browser is limited to hosts that feed fonts.
- `fontmetrics()` is a direct scaling of the font's tables and agrees closely.

### 6. 3MF import

OpenSCAD 2021.01 imports a single object from a multi-object 3MF. SCADCraft assembles the build
(components, build items, transforms) so nothing is silently discarded. Single-object packages
are identical.

### 7. CLI surface

Implemented: `-o` (repeatable, `-` for stdout with `--export-format`), `--export-format`, `-D`,
`-p`, `-P`, `--check-parameters`, `--check-parameter-ranges`, `--check`, `-q`, `--hardwarnings`,
`--info`, `-d`, `-m`, `--summary`, `--enable` (accepted, ignored), `--render` (accepted,
ignored). Outputs: `stl`/`binstl`, `asciistl`, `off`, `obj`, `3mf`, `amf`, `wrl`, `svg`, `dxf`,
`pdf`, `csg`, `echo`.

Not implemented in the CLI: PNG raster export (`-o out.png`), `--animate`, `--camera`,
`--imgsize`, `--viewall`, `--autocenter`, `--projection`, `--view`, `--colorscheme`, and the
`ast`/`term`/`nef3`/`nefdbg` outputs. The desktop/web GUI provides interactive shaded viewing
and camera orbit instead. `--enable` never gates features: `roof`, object values, `fill` and
lazy union are always on.

`-p file.json` without `-P` applies nothing (matching OpenSCAD's "no set selected" behavior).
`-P` without `-p` is an error.

### 8. `import()` path resolution

SCADCraft searches the including `.scad` file's directory first, then library directories from
`OPENSCADPATH` (or the user/shared OpenSCAD library directories when unset). OpenSCAD also
accepts paths relative to the process working directory; write paths relative to the model or
set `OPENSCADPATH` for portable models.

### 9. Version identifiers

`version()` / `version_num()` report the targeted language baseline `[2021, 1, 0]` and
`20210100`, not the installed upstream build. Scripts that gate on a newer date branch take the
2021.01 path.

### 10. Numbers and trig

The evaluator preserves libm precision and rounds `echo` output the way OpenSCAD prints values.
Edge cases where upstream snaps exact results (for example `acos(0.5)` exactly 60) can carry
floating-point noise in the last bits, as in upstream OpenRSCAD's notes.

## Deliberate clean-room choices

- Geometry comparison never compares STL bytes: triangle order, diagonal choice on coplanar
  polygons and vertex sharing differ between kernels while describing the same solid.
- `.csg` export is a serialization of the evaluated tree, not necessarily identical formatting
  to OpenSCAD's; it round-trips SCADCraft's model for inspection.
- The UI is not a pixel copy of OpenSCAD's Qt interface. It is a dark desktop-class egui
  workspace shared by native and web, with OpenSCAD-colored syntax highlighting and equivalent
  controls.

## Adding coverage

1. Put the `.scad` file under `tests/corpus/{3d,2d,echo}/` with a two-digit prefix.
2. Run `python3 scripts/oracle.py --only <prefix> -v` against a stock `openscad`.
3. If it fails, decide:
   - fix SCADCraft, or
   - if the difference is intentional or a documented upstream limitation, move the case to
     `tests/known_divergences/` and record the measured numbers above.
