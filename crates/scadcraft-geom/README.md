# scadcraft-geom

SCADCraft's pure-Rust geometry renderer: tessellation, 2D profiles, extrusions,
booleans, hulls, Minkowski sums, text/import geometry and mesh/2D exporters.

It is vendored from OpenRSCAD's `openrscad-geom` crate (Apache-2.0 OR MIT,
commit `1a45bd33f2886c32bda32fe6e8358a67ab03f5ef`). The native-only C++ Manifold
backend and the `manifold-csg` dependency were removed, leaving the pure-Rust
`manifold-rust` kernel as the single backend on every target. This keeps desktop
and browser geometry identical and means the whole project builds without a C++
toolchain.

Changes from upstream:

- removed `ManifoldKernel` / `manifold-csg` (C++); `RustManifoldKernel` is used
  unconditionally
- default constructors (`render`, `render_groups`, `render_provenance`,
  `render_contours`) always use the pure-Rust kernel

Everything else is upstream code and retains its copyright and license.
