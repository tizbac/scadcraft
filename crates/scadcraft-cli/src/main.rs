//! `scadcraft` — command-line renderer for OpenSCAD-compatible `.scad` files.
//!
//! The flag surface follows OpenSCAD's CLI so existing scripts and Makefiles
//! keep working: `scadcraft model.scad -o model.stl`, `-D name=value`, `-p
//! params.json -P set`, `-d deps.d`, `--check`, `--hardwarnings`, `-q`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result};
use clap::{ArgAction, Parser};
use scadcraft_core::export::{ExportFormat, export};
use scadcraft_core::{DiskResolver, RenderContext, RenderMode, RenderOptions, ScadError, Value};

/// A pure-Rust, OpenSCAD-compatible solid modeling CLI.
#[derive(Parser, Debug)]
#[command(name = "scadcraft", version, about, long_about = None)]
struct Cli {
    /// Input `.scad` file.
    input: Option<PathBuf>,

    /// Output file. The extension selects the format. May be repeated. Use `-`
    /// for stdout together with `--export-format`.
    #[arg(short = 'o', long = "output", value_name = "FILE", action = ArgAction::Append)]
    output: Vec<PathBuf>,

    /// Override the format selected by the output extension: stl, binstl,
    /// asciistl, off, obj, 3mf, amf, wrl, svg, dxf, pdf, csg, echo.
    #[arg(long = "export-format", value_name = "FORMAT")]
    export_format: Option<String>,

    /// Override a top-level parameter, e.g. `-D width=20`. Repeatable.
    #[arg(short = 'D', long = "param", value_name = "NAME=VALUE")]
    params: Vec<String>,

    /// OpenSCAD customizer parameter-set file (`.json`).
    #[arg(short = 'p', long = "params-file", value_name = "FILE")]
    params_file: Option<PathBuf>,

    /// Parameter set to apply from `-p`'s JSON file.
    #[arg(short = 'P', long = "set", value_name = "NAME")]
    param_set: Option<String>,

    /// Validate the selected parameter set against the model's customizer schema.
    #[arg(long = "check-parameters")]
    check_parameters: bool,

    /// Validate parameter values against slider ranges and dropdown choices.
    #[arg(long = "check-parameter-ranges")]
    check_parameter_ranges: bool,

    /// Evaluate and print echo/warnings only; do not render geometry.
    #[arg(long = "check")]
    check: bool,

    /// Suppress echo, warnings and statistics; errors still go to stderr.
    #[arg(short = 'q', long = "quiet")]
    quiet: bool,

    /// Exit non-zero if the model produces any warning.
    #[arg(long = "hardwarnings")]
    hardwarnings: bool,

    /// Print version, engine, kernel and build information.
    #[arg(long = "info")]
    info: bool,

    /// Write a Make dependency rule for every file the model read. Requires -o.
    #[arg(short = 'd', long = "deps_file", value_name = "FILE")]
    deps_file: Option<PathBuf>,

    /// Command written into the dependency rule (make's `-m` sense).
    #[arg(short = 'm', long = "make", value_name = "CMD")]
    make: Option<String>,

    /// Accepted for OpenSCAD compatibility (experimental features are always on).
    #[arg(long = "enable", value_name = "FEATURE")]
    enable: Vec<String>,

    /// Accepted for OpenSCAD compatibility.
    #[arg(long = "render")]
    render: bool,

    /// Print geometry statistics after rendering.
    #[arg(long = "summary")]
    summary: bool,
}

fn main() {
    if let Err(e) = run() {
        eprintln!("ERROR: {e:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();

    if cli.info {
        print_info();
        return Ok(());
    }

    let input = cli
        .input
        .clone()
        .context("no input file given (usage: scadcraft model.scad -o out.stl)")?;
    let src =
        std::fs::read_to_string(&input).with_context(|| format!("reading {}", input.display()))?;
    let base_dir = input
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| ".".to_string());
    let resolver = DiskResolver::from_env();

    // Parameter sets first, then -D on top so -D wins.
    let mut overrides: Vec<(String, Value)> = Vec::new();
    if let Some(file) = &cli.params_file {
        let json = std::fs::read_to_string(file)
            .with_context(|| format!("reading parameter-set file {}", file.display()))?;
        if let Some(set) = cli.param_set.as_deref() {
            let raw = openrscad_syntax::customizer::parameter_set_overrides(
                &json,
                set,
                &openrscad_syntax::customizer::extract(&src),
            )
            .map_err(|e| anyhow::anyhow!("{e}"))?;
            if cli.check_parameters || cli.check_parameter_ranges {
                validate_param_set(&raw, &src, cli.check_parameters, cli.check_parameter_ranges)?;
            }
            for (name, pv) in raw {
                overrides.push((name, openrscad_eval::value_from_param(&pv)));
            }
        }
    } else if cli.param_set.is_some() {
        anyhow::bail!("-P <set> requires -p <file.json>");
    }
    for spec in &cli.params {
        let (name, value) =
            scadcraft_core::parse_assignment(spec).map_err(|e| anyhow::anyhow!(e))?;
        overrides.push((name, value));
    }

    // Decide what to produce.
    let mut targets: Vec<(Option<PathBuf>, ExportFormat)> = Vec::new();
    for out in &cli.output {
        let fmt = match &cli.export_format {
            Some(f) => ExportFormat::parse(f).with_context(|| {
                format!(
                    "unknown --export-format '{f}'; expected stl, binstl, asciistl, off, obj, 3mf, amf, wrl, svg, dxf, pdf, csg, echo"
                )
            })?,
            None => ExportFormat::from_path(out).with_context(|| {
                format!(
                    "cannot infer output format from '{}'; use a known extension or --export-format",
                    out.display()
                )
            })?,
        };
        targets.push((Some(out.clone()), fmt));
    }
    if cli.check {
        targets.clear();
    }

    let stdout_export = targets
        .iter()
        .any(|(p, _)| p.as_deref() == Some(Path::new("-")));
    if targets
        .iter()
        .filter(|(p, _)| p.as_deref() == Some(Path::new("-")))
        .count()
        > 1
    {
        anyhow::bail!("only one output may be written to stdout");
    }
    if stdout_export && cli.export_format.is_none() {
        anyhow::bail!("writing to stdout requires --export-format");
    }

    // `.csg` and echo are tree/evaluation outputs and report `$preview == true`.
    let mode_for = |fmt: ExportFormat| match fmt {
        ExportFormat::Csg | ExportFormat::Echo => RenderMode::Preview,
        _ => RenderMode::Exact,
    };

    // Evaluate once in the "most exact" mode needed, then render aux outputs.
    // In practice a single invocation either checks/echoes or exports geometry.
    let started = Instant::now();
    let mut ctx = RenderContext::new();

    let (first_output, first_fmt) = if targets.is_empty() {
        (None, ExportFormat::Echo)
    } else {
        targets.remove(0)
    };
    let mode = mode_for(first_fmt);
    let options = RenderOptions {
        mode,
        include_groups: false,
    };
    let rendered = ctx.render(&src, &resolver, &base_dir, &overrides, &options);

    let output = match rendered {
        Ok(o) => o,
        Err(e) => {
            report_scad_error(&e, cli.quiet);
            if e.diagnostics != "[]" && !cli.quiet {
                eprintln!("DIAGNOSTICS: {}", e.diagnostics);
            }
            std::process::exit(1);
        }
    };

    let name = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("model");
    if !cli.quiet && !stdout_export {
        for line in &output.echo {
            println!("{line}");
        }
    }
    if !cli.quiet {
        for w in &output.warnings {
            eprintln!("WARNING: {w}");
        }
        for e in &output.geom_errors {
            eprintln!("GEOMETRY WARNING: {e}");
        }
    }

    if !cli.check {
        let mut all_targets = vec![(first_output, first_fmt)];
        all_targets.extend(targets);
        for (path, fmt) in all_targets {
            // A second target may need a different evaluation mode. Re-render in
            // preview mode only if this target is CSG/echo and the first was not.
            let bytes = if mode_for(fmt) != mode {
                let opts = RenderOptions {
                    mode: mode_for(fmt),
                    include_groups: false,
                };
                match ctx.render(&src, &resolver, &base_dir, &overrides, &opts) {
                    Ok(o) => export(&o, fmt, name)?,
                    Err(e) => {
                        report_scad_error(&e, cli.quiet);
                        std::process::exit(1);
                    }
                }
            } else {
                export(&output, fmt, name)?
            };
            match path {
                Some(p) if p == Path::new("-") => {
                    std::io::stdout().write_all(&bytes)?;
                    std::io::stdout().flush()?;
                }
                Some(p) => {
                    if let Some(parent) = p.parent().filter(|p| !p.as_os_str().is_empty()) {
                        std::fs::create_dir_all(parent).ok();
                    }
                    std::fs::write(&p, &bytes)
                        .with_context(|| format!("writing {}", p.display()))?;
                    if !cli.quiet {
                        let fmt_name = match fmt {
                            ExportFormat::StlBinary => "STL (binary)",
                            ExportFormat::StlAscii => "STL (ASCII)",
                            ExportFormat::Off => "OFF",
                            ExportFormat::Obj => "OBJ",
                            ExportFormat::ThreeMf => "3MF",
                            ExportFormat::Amf => "AMF",
                            ExportFormat::Wrl => "WRL",
                            ExportFormat::Svg => "SVG",
                            ExportFormat::Dxf => "DXF",
                            ExportFormat::Pdf => "PDF",
                            ExportFormat::Csg => "CSG",
                            ExportFormat::Echo => "echo",
                        };
                        eprintln!(
                            "Wrote {} as {} ({} bytes)",
                            p.display(),
                            fmt_name,
                            std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0)
                        );
                    }
                }
                None => {}
            }
        }
    }

    if let Some(deps_file) = &cli.deps_file {
        let out = cli
            .output
            .first()
            .context("-d/--deps_file requires at least one -o/--output")?;
        let mut line = format!("{}: {}", out.display(), input.display());
        for dep in resolver.dependencies() {
            if dep != input {
                line.push(' ');
                line.push_str(&dep.to_string_lossy());
            }
        }
        line.push('\n');
        if let Some(make) = &cli.make {
            line.push_str(&format!("\t{make} {}\n", out.display()));
        }
        std::fs::write(deps_file, line)
            .with_context(|| format!("writing {}", deps_file.display()))?;
    }

    if cli.hardwarnings && !output.warnings.is_empty() {
        anyhow::bail!(
            "treated {} warning(s) as errors (--hardwarnings)",
            output.warnings.len()
        );
    }

    // Never print statistics after binary data on stdout.
    if !stdout_export && !cli.quiet && !cli.check && (cli.summary || cli.output.is_empty()) {
        print_summary(&output, started.elapsed());
    }

    Ok(())
}

fn report_scad_error(e: &ScadError, quiet: bool) {
    eprintln!("ERROR: {}", e.message);
    if !quiet {
        for line in &e.echo {
            println!("{line}");
        }
        for w in &e.warnings {
            eprintln!("WARNING: {w}");
        }
    }
}

fn print_summary(output: &scadcraft_core::RenderOutput, elapsed: std::time::Duration) {
    let s = &output.stats;
    println!("   Facets: {}", s.triangles);
    println!("   Vertices: {}", s.vertices);
    println!("   Volume: {:.4}", s.volume);
    println!("   Surface area: {:.4}", s.area);
    if let Some((lo, hi)) = s.bbox {
        println!(
            "   Bounding box: [{:.4}, {:.4}, {:.4}] .. [{:.4}, {:.4}, {:.4}]",
            lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]
        );
    }
    if output.is_2d {
        println!("   Kind: 2D profile");
    }
    println!("   Render time: {} ms", elapsed.as_millis());
}

fn validate_param_set(
    set: &[(String, openrscad_syntax::customizer::ParamValue)],
    src: &str,
    check_parameters: bool,
    check_ranges: bool,
) -> Result<()> {
    use openrscad_syntax::customizer::{Control, ParamValue};
    let schema = openrscad_syntax::customizer::extract(src);
    let mut problems = Vec::new();
    for (name, value) in set {
        let Some(param) = schema.params.iter().find(|p| &p.name == name) else {
            if check_parameters {
                problems.push(format!("unknown parameter '{name}' (not in the model)"));
            }
            continue;
        };
        if !check_ranges {
            continue;
        }
        match (&param.control, value) {
            (Control::Slider { min, max, .. }, ParamValue::Number(n)) => {
                if n < min || n > max {
                    problems.push(format!(
                        "'{name}' = {n} is outside the slider range [{min}:{max}]"
                    ));
                }
            }
            (Control::Dropdown(choices), v) if !choices.iter().any(|c| &c.value == v) => {
                problems.push(format!(
                    "'{name}' = {v:?} is not one of the dropdown options"
                ));
            }
            _ => {}
        }
    }
    if !problems.is_empty() {
        for p in &problems {
            eprintln!("PARAMETER ERROR: {p}");
        }
        anyhow::bail!("{} parameter-set problem(s)", problems.len());
    }
    Ok(())
}

fn print_info() {
    println!("SCADCraft version: {}", env!("CARGO_PKG_VERSION"));
    println!("OpenSCAD language baseline: 2021.01 core");
    println!("Geometry kernel: Manifold (pure-Rust port), all targets");
    println!("Targets: native CLI, WebAssembly (wasm32-unknown-unknown)");
    println!("STL codec: Storytold craft-mesh");
    println!("Always-on experimental features: roof, object-values, fill, lazy-union");
    let osp = std::env::var("OPENSCADPATH").unwrap_or_default();
    println!(
        "OPENSCADPATH: {}",
        if osp.is_empty() { "(unset)" } else { &osp }
    );
}
