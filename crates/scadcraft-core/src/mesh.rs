//! SCADCraft's public triangle mesh type and geometric measurements.

use scadcraft_geom::Mesh as GeomMesh;
use serde::{Deserialize, Serialize};

/// An indexed triangle mesh with `f64` positions and outward-facing CCW
/// winding. This is the neutral geometry exchanged by the core, CLI, wasm
/// bindings and exporters.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Mesh {
    pub positions: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

impl Mesh {
    pub fn new(positions: Vec<[f64; 3]>, triangles: Vec<[u32; 3]>) -> Self {
        Self {
            positions,
            triangles,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    pub fn from_geom(mesh: &GeomMesh) -> Self {
        Self {
            positions: mesh.verts.clone(),
            triangles: mesh.tris.clone(),
        }
    }

    pub fn to_geom(&self) -> GeomMesh {
        GeomMesh {
            verts: self.positions.clone(),
            tris: self.triangles.clone(),
        }
    }

    /// Signed volume: positive when triangles are wound outward.
    pub fn signed_volume(&self) -> f64 {
        let mut v = 0.0;
        for t in &self.triangles {
            let Some([a, b, c]) = self.triangle_points(t) else {
                continue;
            };
            v += dot(a, cross(b, c));
        }
        v / 6.0
    }

    pub fn volume(&self) -> f64 {
        self.signed_volume().abs()
    }

    pub fn surface_area(&self) -> f64 {
        let mut area = 0.0;
        for t in &self.triangles {
            let Some([a, b, c]) = self.triangle_points(t) else {
                continue;
            };
            area += norm(cross(sub(b, a), sub(c, a))) * 0.5;
        }
        area
    }

    pub fn bbox(&self) -> Option<([f64; 3], [f64; 3])> {
        let first = *self.positions.first()?;
        let (mut lo, mut hi) = (first, first);
        for v in &self.positions {
            for i in 0..3 {
                lo[i] = lo[i].min(v[i]);
                hi[i] = hi[i].max(v[i]);
            }
        }
        Some((lo, hi))
    }

    /// Volume centroid (falls back to the vertex average for flat or empty
    /// meshes).
    pub fn centroid(&self) -> Option<[f64; 3]> {
        if self.positions.is_empty() {
            return None;
        }
        let mut weighted = [0.0; 3];
        let mut signed = 0.0;
        for t in &self.triangles {
            let Some([a, b, c]) = self.triangle_points(t) else {
                continue;
            };
            let vol = dot(a, cross(b, c)) / 6.0;
            signed += vol;
            for i in 0..3 {
                weighted[i] += vol * (a[i] + b[i] + c[i]) / 4.0;
            }
        }
        if signed.abs() > 1e-18 {
            return Some([
                weighted[0] / signed,
                weighted[1] / signed,
                weighted[2] / signed,
            ]);
        }
        let n = self.positions.len() as f64;
        let mut avg = [0.0; 3];
        for p in &self.positions {
            for i in 0..3 {
                avg[i] += p[i];
            }
        }
        Some([avg[0] / n, avg[1] / n, avg[2] / n])
    }

    /// Expand to a non-indexed triangle soup with flat per-face normals.
    /// Returns `(positions, normals)`, nine `f32`s per triangle.
    pub fn to_triangle_soup_f32(&self) -> (Vec<f32>, Vec<f32>) {
        let n = self.triangles.len();
        let mut positions = Vec::with_capacity(n * 9);
        let mut normals = Vec::with_capacity(n * 9);
        for t in &self.triangles {
            let Some([a, b, c]) = self.triangle_points(t) else {
                continue;
            };
            let nrm = unit(cross(sub(b, a), sub(c, a)));
            for v in [a, b, c] {
                positions.extend_from_slice(&[v[0] as f32, v[1] as f32, v[2] as f32]);
                normals.extend_from_slice(&[nrm[0] as f32, nrm[1] as f32, nrm[2] as f32]);
            }
        }
        (positions, normals)
    }

    fn triangle_points(&self, t: &[u32; 3]) -> Option<[[f64; 3]; 3]> {
        Some([
            *self.positions.get(t[0] as usize)?,
            *self.positions.get(t[1] as usize)?,
            *self.positions.get(t[2] as usize)?,
        ])
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(v: [f64; 3]) -> f64 {
    dot(v, v).sqrt()
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let n = norm(v);
    if n > 0.0 && n.is_finite() {
        [v[0] / n, v[1] / n, v[2] / n]
    } else {
        [0.0, 0.0, 1.0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit_cube() -> Mesh {
        Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
                [1.0, 0.0, 1.0],
                [1.0, 1.0, 1.0],
                [0.0, 1.0, 1.0],
            ],
            vec![
                [0, 2, 1],
                [0, 3, 2],
                [4, 5, 6],
                [4, 6, 7],
                [0, 1, 5],
                [0, 5, 4],
                [1, 2, 6],
                [1, 6, 5],
                [2, 3, 7],
                [2, 7, 6],
                [3, 0, 4],
                [3, 4, 7],
            ],
        )
    }

    #[test]
    fn measures_a_unit_cube() {
        let m = unit_cube();
        assert!((m.volume() - 1.0).abs() < 1e-12);
        assert!((m.surface_area() - 6.0).abs() < 1e-12);
        assert_eq!(m.bbox(), Some(([0.0; 3], [1.0; 3])));
        let c = m.centroid().unwrap();
        for x in c {
            assert!((x - 0.5).abs() < 1e-12);
        }
    }
}
