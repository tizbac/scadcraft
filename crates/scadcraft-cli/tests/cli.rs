use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use scadcraft_core::export::read_stl;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_scadcraft")
}

fn run(cwd: &Path, args: &[&str]) -> Output {
    let mut cmd = Command::new(bin());
    cmd.current_dir(cwd).args(args);
    cmd.output().expect("run scadcraft")
}

fn project() -> tempfile::TempDir {
    tempfile::tempdir().expect("tempdir")
}

fn write(dir: &Path, name: &str, contents: &str) -> PathBuf {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&path, contents).unwrap();
    path
}

fn volume_of(path: &Path) -> f64 {
    read_stl(&fs::read(path).unwrap()).unwrap().volume()
}

#[test]
fn exports_binary_stl_and_zeroes_in_on_volume() {
    let dir = project();
    write(dir.path(), "model.scad", "cube([10, 20, 30]);\n");
    let out = run(dir.path(), &["-q", "-o", "out.stl", "model.scad"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stl = dir.path().join("out.stl");
    assert!(stl.exists());
    assert_eq!(volume_of(&stl), 6000.0);
}

#[test]
fn stdout_ascii_stl_does_not_mix_echo_output() {
    let dir = project();
    write(
        dir.path(),
        "model.scad",
        "echo(\"should not corrupt STL\"); cube(3);\n",
    );
    let out = run(
        dir.path(),
        &["-o", "-", "--export-format", "asciistl", "model.scad"],
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
        stdout.starts_with("solid "),
        "stdout: {}",
        &stdout[..stdout.len().min(80)]
    );
    assert!(stdout.trim_end().ends_with("endsolid model"));
    assert!(!stdout.contains("ECHO"));
}

#[test]
fn defines_override_literals_and_expressions() {
    let dir = project();
    write(
        dir.path(),
        "model.scad",
        "width = 10;\ndepth = 5;\ncube([width, depth, 2]);\n",
    );
    let out = run(
        dir.path(),
        &[
            "-q",
            "-D",
            "width=20",
            "-D",
            "depth=2*3",
            "-o",
            "out.stl",
            "model.scad",
        ],
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(volume_of(&dir.path().join("out.stl")), 240.0);
}

#[test]
fn parameter_set_file_and_define_precedence() {
    let dir = project();
    write(
        dir.path(),
        "model.scad",
        "width = 10;\ndepth = 5;\ncube([width, depth, 2]);\n",
    );
    write(
        dir.path(),
        "params.json",
        r#"{"parameterSets":{"Big":{"width":"40","depth":"10"}},"fileFormatVersion":"1"}"#,
    );
    let out = run(
        dir.path(),
        &[
            "-q",
            "-p",
            "params.json",
            "-P",
            "Big",
            "-o",
            "a.stl",
            "model.scad",
        ],
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(volume_of(&dir.path().join("a.stl")), 800.0);

    let out = run(
        dir.path(),
        &[
            "-q",
            "-p",
            "params.json",
            "-P",
            "Big",
            "-D",
            "width=30",
            "-o",
            "b.stl",
            "model.scad",
        ],
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(volume_of(&dir.path().join("b.stl")), 600.0);
}

#[test]
fn parameter_checks_report_unknown_and_out_of_range_values() {
    let dir = project();
    write(
        dir.path(),
        "model.scad",
        "// Width\nwidth = 50; // [10:100]\ncube([width, 2, 2]);\n",
    );
    write(
        dir.path(),
        "bad.json",
        r#"{"parameterSets":{"Bad":{"width":"150","nope":"1"}},"fileFormatVersion":"1"}"#,
    );
    let out = run(
        dir.path(),
        &[
            "--check-parameters",
            "-p",
            "bad.json",
            "-P",
            "Bad",
            "model.scad",
        ],
    );
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("unknown parameter 'nope'"),
        "stderr: {stderr}"
    );

    let out = run(
        dir.path(),
        &[
            "--check-parameter-ranges",
            "-p",
            "bad.json",
            "-P",
            "Bad",
            "model.scad",
        ],
    );
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("outside the slider range"),
        "stderr: {stderr}"
    );

    write(
        dir.path(),
        "good.json",
        r#"{"parameterSets":{"Good":{"width":"60"}},"fileFormatVersion":"1"}"#,
    );
    let out = run(
        dir.path(),
        &[
            "-q",
            "--check-parameters",
            "--check-parameter-ranges",
            "-p",
            "good.json",
            "-P",
            "Good",
            "-o",
            "g.stl",
            "model.scad",
        ],
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(volume_of(&dir.path().join("g.stl")), 240.0);
}

#[test]
fn include_resolution_and_make_dependencies() {
    let dir = project();
    write(
        dir.path(),
        "lib/util.scad",
        "width = 7;\nmodule block() { cube([width, 2, 3]); }\n",
    );
    write(
        dir.path(),
        "main.scad",
        "include <lib/util.scad>\nblock();\n",
    );
    let out = run(
        dir.path(),
        &["-q", "-d", "deps.d", "-o", "out.stl", "main.scad"],
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(volume_of(&dir.path().join("out.stl")), 42.0);
    let deps = fs::read_to_string(dir.path().join("deps.d")).unwrap();
    assert!(deps.starts_with("out.stl: main.scad"), "deps: {deps}");
    assert!(deps.contains("util.scad"), "deps: {deps}");
}

#[test]
fn use_imports_modules_but_not_variables() {
    let dir = project();
    write(
        dir.path(),
        "lib.scad",
        "width = 99;\nfunction twice(x) = 2 * x;\nmodule block() { cube([twice(3), 2, 2]); }\n",
    );
    write(dir.path(), "main.scad", "use <lib.scad>\nblock();\n");
    let out = run(dir.path(), &["-q", "-o", "out.stl", "main.scad"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(volume_of(&dir.path().join("out.stl")), 24.0);
}

#[test]
fn multiple_outputs_in_one_invocation() {
    let dir = project();
    write(
        dir.path(),
        "model.scad",
        "difference() { cube(10); sphere(6, $fn = 24); }\n",
    );
    let out = run(
        dir.path(),
        &[
            "-q",
            "-o",
            "a.stl",
            "-o",
            "b.obj",
            "-o",
            "c.csg",
            "model.scad",
        ],
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(dir.path().join("a.stl").exists());
    let obj = fs::read_to_string(dir.path().join("b.obj")).unwrap();
    assert!(obj.contains("\nf ") && obj.contains("\nv "));
    let csg = fs::read_to_string(dir.path().join("c.csg")).unwrap();
    assert!(csg.contains("cube") && csg.contains("sphere"));
}

#[test]
fn check_mode_prints_echo_without_rendering() {
    let dir = project();
    write(
        dir.path(),
        "model.scad",
        "echo(\"hello\", 1 + 1);\ncube(2);\n",
    );
    let out = run(dir.path(), &["--check", "model.scad"]);
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert_eq!(stdout.trim(), "ECHO: \"hello\", 2");
    assert!(!dir.path().join("model.stl").exists());
}

#[test]
fn two_dimensional_svg_and_dxf_export() {
    let dir = project();
    write(
        dir.path(),
        "plate.scad",
        "difference() { square([30, 20], center = true); circle(r = 5, $fn = 32); }\n",
    );
    let out = run(
        dir.path(),
        &["-q", "-o", "plate.svg", "-o", "plate.dxf", "plate.scad"],
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let svg = fs::read_to_string(dir.path().join("plate.svg")).unwrap();
    assert!(svg.contains("<svg") && svg.contains("<path"));
    let dxf = fs::read_to_string(dir.path().join("plate.dxf")).unwrap();
    assert!(dxf.contains("SECTION") && dxf.contains("LINE"));
}

#[test]
fn hardwarnings_turns_warnings_into_failure() {
    let dir = project();
    write(
        dir.path(),
        "model.scad",
        "import(\"does_not_exist.stl\");\ncube(1);\n",
    );
    let plain = run(dir.path(), &["-q", "-o", "ok.stl", "model.scad"]);
    assert!(
        plain.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&plain.stderr)
    );
    let hard = run(
        dir.path(),
        &["--hardwarnings", "-o", "no.stl", "model.scad"],
    );
    assert!(!hard.status.success(), "expected --hardwarnings to fail");
    let stderr = String::from_utf8_lossy(&hard.stderr);
    assert!(stderr.contains("WARNING"), "stderr: {stderr}");
}

#[test]
fn invalid_source_and_bad_arguments_fail_cleanly() {
    let dir = project();
    write(dir.path(), "bad.scad", "cube(\n");
    let out = run(dir.path(), &["-o", "bad.stl", "bad.scad"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("ERROR: parse error"), "stderr: {stderr}");

    let out = run(dir.path(), &["-o", "out.unknown", "bad.scad"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("cannot infer output format"));
}

#[test]
fn info_reports_pure_rust_kernel() {
    let dir = project();
    let out = run(dir.path(), &["--info"]);
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("SCADCraft version"));
    assert!(stdout.contains("pure-Rust"));
    assert!(stdout.contains("craft-mesh"));
}
