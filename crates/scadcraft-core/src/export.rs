//! Exporters for 3D meshes, 2D profiles, CSG trees and echo output.
//!
//! STL is written and read through Storytold's `craft-mesh` (its bounded,
//! mirror-aware STL codec over the neutral `Scene` model). The remaining
//! formats are produced by the geometry layer and returned as bytes/UTF-8.

use craft_mesh::{Limits, Scene};
use scadcraft_geom::RustManifoldKernel;

use crate::{Mesh, RenderOutput, ScadError};

/// Every output format SCADCraft can write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    StlBinary,
    StlAscii,
    Off,
    Obj,
    ThreeMf,
    Amf,
    Wrl,
    Svg,
    Dxf,
    Pdf,
    Csg,
    Echo,
}

impl ExportFormat {
    /// Resolve an OpenSCAD spelling or a filename extension.
    pub fn parse(s: &str) -> Option<Self> {
        match s
            .trim()
            .trim_start_matches('.')
            .to_ascii_lowercase()
            .as_str()
        {
            "stl" | "binstl" | "binarystl" => Some(Self::StlBinary),
            "asciistl" | "ascii" => Some(Self::StlAscii),
            "off" => Some(Self::Off),
            "obj" => Some(Self::Obj),
            "3mf" => Some(Self::ThreeMf),
            "amf" => Some(Self::Amf),
            "wrl" | "vrml" => Some(Self::Wrl),
            "svg" => Some(Self::Svg),
            "dxf" => Some(Self::Dxf),
            "pdf" => Some(Self::Pdf),
            "csg" => Some(Self::Csg),
            "echo" => Some(Self::Echo),
            _ => None,
        }
    }

    pub fn from_path(path: &std::path::Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?;
        Self::parse(ext)
    }

    pub fn is_2d(self) -> bool {
        matches!(self, Self::Svg | Self::Dxf | Self::Pdf)
    }
}

/// Convert a SCADCraft mesh into `craft-mesh`'s neutral scene so its STL
/// codec can write it. One triangle-list part over shared positions.
pub fn to_craft_scene(mesh: &Mesh, name: &str) -> Scene {
    let mut corners = Vec::with_capacity(mesh.triangles.len() * 3);
    for t in &mesh.triangles {
        corners.push(craft_mesh::Corner::at(t[0]));
        corners.push(craft_mesh::Corner::at(t[1]));
        corners.push(craft_mesh::Corner::at(t[2]));
    }
    let part = craft_mesh::Part {
        corners,
        ..craft_mesh::Part::default()
    };
    let m = craft_mesh::Mesh {
        name: name.to_string(),
        positions: mesh.positions.clone(),
        parts: vec![part],
        ..craft_mesh::Mesh::default()
    };
    Scene::from_meshes(vec![m], Vec::new())
}

/// Binary STL via `craft-mesh`.
pub fn to_stl_binary(mesh: &Mesh, name: &str) -> Result<Vec<u8>, ScadError> {
    let scene = to_craft_scene(mesh, name);
    craft_mesh::stl::write_binary(&scene, name, &Limits::default())
        .map_err(|e| ScadError::export(format!("STL export failed: {e}")))
}

/// ASCII STL via `craft-mesh`.
pub fn to_stl_ascii(mesh: &Mesh, name: &str) -> Result<String, ScadError> {
    let scene = to_craft_scene(mesh, name);
    craft_mesh::stl::write_ascii(&scene, name, &Limits::default())
        .map_err(|e| ScadError::export(format!("STL export failed: {e}")))
}

/// Read binary or ASCII STL into a SCADCraft mesh using `craft-mesh`'s bounded
/// reader. Useful in tests, `import()` verification and embedding.
pub fn read_stl(bytes: &[u8]) -> Result<Mesh, ScadError> {
    let scene = craft_mesh::stl::read(bytes, &Limits::default())
        .map_err(|e| ScadError::export(format!("STL import failed: {e}")))?;
    let limits = Limits::default();
    let mut positions = Vec::new();
    let mut triangles = Vec::new();
    for (index, world) in scene
        .instances(&limits)
        .map_err(|e| ScadError::export(format!("STL import failed: {e}")))?
    {
        let Some(m) = scene.meshes.get(index) else {
            continue;
        };
        let base = positions.len() as u32;
        positions.extend(
            m.positions
                .iter()
                .map(|p| craft_mesh::transform_point(&world, *p)),
        );
        for t in m.parts.iter().flat_map(|p| p.triangles_in(&m.positions)) {
            let [a, b, c] = t.map(|c| c.position);
            if craft_mesh::is_mirror(&world) {
                triangles.push([base + a, base + c, base + b]);
            } else {
                triangles.push([base + a, base + b, base + c]);
            }
        }
    }
    Ok(Mesh::new(positions, triangles))
}

/// The triangles of a rendered model with a display color, for colored preview
/// and 3MF/VRML export.
pub fn render_2d_contours(output: &RenderOutput) -> Result<Vec<Vec<[f64; 2]>>, ScadError> {
    let kernel = RustManifoldKernel::new();
    match scadcraft_geom::render_contours_with(&output.node, &kernel) {
        Ok(Some(contours)) => Ok(contours),
        Ok(None) => Err(ScadError::export(
            "the model is not 2D; export it as a mesh format instead (STL/OBJ/OFF/3MF)",
        )),
        Err(e) => Err(ScadError::export(format!(
            "2D profile extraction failed: {e}"
        ))),
    }
}

/// Export a rendered model in the requested format.
pub fn export(
    output: &RenderOutput,
    format: ExportFormat,
    name: &str,
) -> Result<Vec<u8>, ScadError> {
    match format {
        ExportFormat::StlBinary => to_stl_binary(&output.mesh, name),
        ExportFormat::StlAscii => Ok(to_stl_ascii(&output.mesh, name)?.into_bytes()),
        ExportFormat::Off => Ok(output.mesh.to_geom().to_off().into_bytes()),
        ExportFormat::Obj => Ok(output.mesh.to_geom().to_obj().into_bytes()),
        ExportFormat::ThreeMf => Ok(output.mesh.to_geom().to_3mf()),
        ExportFormat::Amf => Ok(output.mesh.to_geom().to_amf().into_bytes()),
        ExportFormat::Wrl => Ok(output.mesh.to_geom().to_wrl().into_bytes()),
        ExportFormat::Csg => Ok(openrscad_eval::export_csg(&output.node).into_bytes()),
        ExportFormat::Echo => Ok(output.echo_text().into_bytes()),
        ExportFormat::Svg => {
            let contours = render_2d_contours(output)?;
            Ok(scadcraft_geom::export_svg(&contours).into_bytes())
        }
        ExportFormat::Dxf => {
            let contours = render_2d_contours(output)?;
            Ok(scadcraft_geom::export_dxf(&contours).into_bytes())
        }
        ExportFormat::Pdf => {
            let contours = render_2d_contours(output)?;
            Ok(scadcraft_geom::export_pdf(&contours))
        }
    }
}
