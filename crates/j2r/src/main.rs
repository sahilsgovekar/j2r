mod codegen;
mod ir;

use std::{
    env,
    ffi::OsString,
    fs,
    path::Path,
    process::{Command, ExitCode},
};

fn run() -> Result<(), String> {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [command, path] if command == "validate" => {
            let app = load(Path::new(path))?;
            let summary = match (&app.console_main, &app.http_endpoint) {
                (_, Some(endpoint)) => format!("GET {}", endpoint.route),
                (Some(main), _) => format!("{} print operations", main.lines.len()),
                (None, None) if !app.http_routes.is_empty() => {
                    format!("{} HTTP routes", app.http_routes.len())
                }
                (None, None) => format!("{} methods", app.methods.len()),
            };
            println!("{}: {summary} ({})", app.class_name, app.profile);
            Ok(())
        }
        [command, project, output, jar] if command == "build" => {
            build(Path::new(project), Path::new(output), Path::new(jar))
        }
        _ => Err(
            "usage: j2r validate APPLICATION.ir.pb | j2r build PROJECT NEW_OUTPUT_DIR FRONTEND.jar"
                .into(),
        ),
    }
}

fn load(path: &Path) -> Result<ir::Application, String> {
    ir::load(path).map_err(|error| format!("J2R-E501 {} {error}", path.display()))
}

fn build(project: &Path, output: &Path, jar: &Path) -> Result<(), String> {
    fs::create_dir(output).map_err(|error| format!("J2R-E701 {} {error}", output.display()))?;
    let frontend = output.join("frontend");
    let generated = output.join("generated-rust");
    invoke(
        Command::new("java")
            .arg("-jar")
            .arg(jar)
            .args(["analyze", "--project"])
            .arg(project)
            .arg("--output")
            .arg(&frontend),
        "J2R-E103 frontend",
    )?;
    let app = load(&frontend.join("application.ir.pb"))?;
    let source = generated.join("src/main.rs");
    fs::create_dir_all(generated.join("src")).map_err(io_error)?;
    let mut cargo = Command::new("cargo");
    cargo.args(["+1.96.0", "build", "--release", "--offline"]);
    let manifest = if app.http_endpoint.is_some() || !app.http_routes.is_empty() {
        fs::write(
            generated.join("Cargo.lock"),
            include_str!("../../../runtime/spring-http/Cargo.lock"),
        )
        .map_err(io_error)?;
        fs::write(
            generated.join("src/lib.rs"),
            include_str!("../../../runtime/spring-http/src/lib.rs"),
        )
        .map_err(io_error)?;
        fs::write(
            generated.join("src/request.rs"),
            include_str!("../../../runtime/spring-http/src/request.rs"),
        )
        .map_err(io_error)?;
        fs::write(
            generated.join("src/dto.rs"),
            include_str!("../../../runtime/spring-http/src/dto.rs"),
        )
        .map_err(io_error)?;
        cargo.arg("--locked");
        include_str!("../../../runtime/spring-http/Cargo.toml")
    } else {
        "[package]\nname = \"j2r-native\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n"
    };
    fs::write(generated.join("Cargo.toml"), manifest).map_err(io_error)?;
    fs::write(&source, codegen::emit(&app).to_string()).map_err(io_error)?;
    invoke(
        Command::new("rustfmt")
            .args(["+1.96.0", "--edition", "2024"])
            .arg(&source),
        "J2R-E601 rustfmt",
    )?;
    invoke(
        cargo
            .arg("--manifest-path")
            .arg(generated.join("Cargo.toml"))
            .arg("--target-dir")
            .arg(generated.join("target")),
        "J2R-E701 Cargo",
    )?;
    let filename = format!("j2r-native{}", env::consts::EXE_SUFFIX);
    let release = output.join("release");
    fs::create_dir(&release).map_err(io_error)?;
    fs::rename(
        generated.join("target/release").join(&filename),
        release.join(&filename),
    )
    .map_err(io_error)?;
    println!("{}", release.join(filename).display());
    Ok(())
}

fn io_error(error: std::io::Error) -> String {
    format!("J2R-E701 {error}")
}

fn invoke(command: &mut Command, stage: &str) -> Result<(), String> {
    let status = command
        .status()
        .map_err(|error| format!("{stage}: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{stage}: {status}"))
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
