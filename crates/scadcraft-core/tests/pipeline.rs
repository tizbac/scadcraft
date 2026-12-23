use scadcraft_core::export::{ExportFormat, export, read_stl, to_stl_ascii, to_stl_binary};
use scadcraft_core::{MapResolver, RenderContext, RenderOptions, Value, render, render_str};

fn approx(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "expected {b}, got {a} (tol {tol})");
}

#[test]
fn cube_volume_and_bounds() {
    let out = render_str("cube([10, 20, 30]);").unwrap();
    assert_eq!(out.stats.triangles, 12);
    approx(out.stats.volume, 6000.0, 1e-6);
    approx(out.stats.area, 2.0 * (200.0 + 300.0 + 600.0), 1e-6);
    let (lo, hi) = out.stats.bbox.unwrap();
    assert_eq!(lo, [0.0, 0.0, 0.0]);
    assert_eq!(hi, [10.0, 20.0, 30.0]);
    assert!(!out.is_2d);
}

#[test]
fn centered_cube_and_sphere() {
    let out = render_str("cube(10, center = true);").unwrap();
    let (lo, hi) = out.stats.bbox.unwrap();
    assert_eq!(lo, [-5.0, -5.0, -5.0]);
    assert_eq!(hi, [5.0, 5.0, 5.0]);
    approx(out.stats.volume, 1000.0, 1e-6);

    let out = render_str("sphere(r = 10, $fn = 48);").unwrap();
    let (lo, hi) = out.stats.bbox.unwrap();
    // A polygonal sphere leaves its equator vertices slightly inside the ideal radius.
    approx(lo[0], -10.0, 0.05);
    approx(hi[2], 10.0, 0.05);
    assert!(
        out.stats.volume > 3900.0 && out.stats.volume < 4189.0,
        "sphere volume {}",
        out.stats.volume
    );
}

#[test]
fn boolean_difference_removes_volume() {
    let out = render_str(
        "difference() { cube([20, 20, 10], center = true); cylinder(h = 12, r = 4, center = true, $fn = 48); }",
    )
    .unwrap();
    // 4000 - cylinder (pi*16*10 = ~502.65) with a polygonal approximation.
    assert!(
        out.stats.volume > 3400.0 && out.stats.volume < 3600.0,
        "volume {}",
        out.stats.volume
    );
    assert!(out.geom_errors.is_empty());
}

#[test]
fn transforms_and_mirror() {
    let out = render_str("translate([5, 0, 0]) cube([2, 2, 2]);").unwrap();
    let (lo, hi) = out.stats.bbox.unwrap();
    assert_eq!(lo, [5.0, 0.0, 0.0]);
    assert_eq!(hi, [7.0, 2.0, 2.0]);

    let out = render_str("mirror([1, 0, 0]) translate([5, 0, 0]) cube(2);").unwrap();
    let (lo, hi) = out.stats.bbox.unwrap();
    assert_eq!(lo, [-7.0, 0.0, 0.0]);
    assert_eq!(hi, [-5.0, 2.0, 2.0]);
}

#[test]
fn include_and_use_resolve_from_memory() {
    let resolver = MapResolver::with_files([(
        "lib.scad",
        "width = 12; function double(x) = x * 2; module block() { cube([width, 2, 3]); }",
    )]);
    let out = render("include <lib.scad>\nblock();", &resolver, ".", &[]).unwrap();
    approx(out.stats.volume, 72.0, 1e-6);

    let out = render(
        "use <lib.scad>\ncube([double(6), 2, 3]);",
        &resolver,
        ".",
        &[],
    )
    .unwrap();
    approx(out.stats.volume, 72.0, 1e-6);
}

#[test]
fn parameter_overrides_win() {
    let source = "width = 10; cube([width, 2, 3]);";
    let out = render_str(source).unwrap();
    approx(out.stats.volume, 60.0, 1e-6);
    let overrides = vec![("width".to_string(), Value::Number(20.0))];
    let out = render(source, &MapResolver::new(), ".", &overrides).unwrap();
    approx(out.stats.volume, 120.0, 1e-6);
    let (_, hi) = out.stats.bbox.unwrap();
    assert_eq!(hi[0], 20.0);
}

#[test]
fn parameter_schema_and_assignment_helpers() {
    let src = "// Outer width\nwidth = 72; // [30:140]\nmode = \"fast\";\n";
    let json = scadcraft_core::parameter_schema_json(src);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["params"][0]["name"], "width");
    assert_eq!(v["params"][0]["control"]["kind"], "slider");
    assert_eq!(v["params"][0]["control"]["min"], 30.0);
    assert_eq!(v["params"][1]["type"], "string");

    let (name, val) = scadcraft_core::parse_assignment("width=2*20").unwrap();
    assert_eq!(name, "width");
    assert_eq!(val, Value::Number(40.0));
    assert!(scadcraft_core::parse_assignment("missing_equals").is_err());
}

#[test]
fn craft_mesh_stl_roundtrip_binary_and_ascii() {
    let out = render_str(
        "difference() { cube(10); translate([5, 5, -1]) cylinder(h = 12, r = 2, $fn = 24); }",
    )
    .unwrap();

    let bin = to_stl_binary(&out.mesh, "model").unwrap();
    assert_eq!(&bin[..4], b"STL ");
    let parsed = read_stl(&bin).unwrap();
    approx(parsed.volume(), out.stats.volume, 1e-3);

    let ascii = to_stl_ascii(&out.mesh, "model").unwrap();
    assert!(ascii.starts_with("solid model\n"));
    assert!(ascii.trim_end().ends_with("endsolid model"));
    let parsed = read_stl(ascii.as_bytes()).unwrap();
    approx(parsed.volume(), out.stats.volume, 1e-3);
}

#[test]
fn export_formats_from_one_render() {
    let out = render_str("cube(4);").unwrap();
    assert!(
        export(&out, ExportFormat::Off, "m")
            .unwrap()
            .starts_with(b"OFF")
    );
    let obj = String::from_utf8(export(&out, ExportFormat::Obj, "m").unwrap()).unwrap();
    assert!(obj.contains("\nv ") && obj.contains("\nf "));
    let csg = String::from_utf8(export(&out, ExportFormat::Csg, "m").unwrap()).unwrap();
    assert!(csg.contains("cube"));
    assert!(!export(&out, ExportFormat::ThreeMf, "m").unwrap().is_empty());
    // A 3D solid cannot be exported as a 2D vector profile.
    let err = export(&out, ExportFormat::Svg, "m").unwrap_err();
    assert!(err.message.contains("not 2D"));
}

#[test]
fn two_dimensional_profile_exports_svg_and_dxf() {
    let out =
        render_str("difference() { square([30, 18], center = true); circle(r = 5, $fn = 32); }")
            .unwrap();
    assert!(out.is_2d);
    assert!(out.stats.area > 400.0);
    let svg = String::from_utf8(export(&out, ExportFormat::Svg, "profile").unwrap()).unwrap();
    assert!(svg.contains("<svg") && svg.contains("<path") && svg.contains("30mm"));
    let dxf = String::from_utf8(export(&out, ExportFormat::Dxf, "profile").unwrap()).unwrap();
    assert!(dxf.contains("SECTION") && dxf.contains("LINE"));
    assert!(
        export(&out, ExportFormat::Pdf, "profile")
            .unwrap()
            .starts_with(b"%PDF")
    );
}

#[test]
fn color_groups_reach_the_preview_channel() {
    let out = render_str("color(\"red\") cube(6);").unwrap();
    assert!(out.colored);
    assert_eq!(out.groups.len(), 1);
    assert!(out.groups[0].color[0] > 0.9);
    assert!(out.groups[0].color[1] < 0.05);
    assert_eq!(out.groups[0].mode, "solid");
    let (positions, normals, groups) = out.preview_channel();
    assert_eq!(positions.len(), out.mesh.triangles.len() * 9);
    assert_eq!(normals.len(), positions.len());
    let parsed: serde_json::Value = serde_json::from_str(&groups).unwrap();
    assert_eq!(parsed[0]["mode"], "solid");
    assert_eq!(parsed[0]["count"], positions.len() as u64 / 3);
}

#[test]
fn warnings_and_echo_are_surfaced() {
    let out = render_str("echo(\"hello\", 1 + 2); cube(2);").unwrap();
    assert_eq!(out.echo, vec!["ECHO: \"hello\", 3"]);
    assert_eq!(out.echo_text(), "ECHO: \"hello\", 3\n");
}

#[test]
fn parse_and_eval_errors_carry_diagnostics() {
    let err = render_str("cube(").unwrap_err();
    assert!(err.message.starts_with("parse error"), "{}", err.message);
    assert!(err.diagnostics.contains("\"severity\":\"error\""));
    let err = render_str("assert(false, \"boom\"); cube(1);").unwrap_err();
    assert!(err.message.contains("evaluation error"), "{}", err.message);
    assert!(err.diagnostics.contains("\"severity\":\"error\""));
}

#[test]
fn warm_context_rerenders_after_an_edit() {
    let mut ctx = RenderContext::new();
    let opts = RenderOptions::default();
    let a = ctx
        .render("cube(10);", &MapResolver::new(), ".", &[], &opts)
        .unwrap();
    let b = ctx
        .render("cube(12);", &MapResolver::new(), ".", &[], &opts)
        .unwrap();
    approx(a.stats.volume, 1000.0, 1e-6);
    approx(b.stats.volume, 1728.0, 1e-6);
    assert!(ctx.cache_len() > 0);
}
