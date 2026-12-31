use std::path::Path;
use std::process::ExitCode;

fn main() -> std::io::Result<ExitCode> {
    let found = docs_check::check(Path::new("."))?;
    for problem in &found {
        eprintln!("{problem}");
    }
    Ok(if found.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
