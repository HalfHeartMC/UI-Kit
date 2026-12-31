use std::path::Path;
use std::process::ExitCode;

fn main() -> std::io::Result<ExitCode> {
    let root = Path::new(".");
    let mut found = repo_check::order::check(root)?;
    found.extend(repo_check::text::check(root)?);
    for problem in &found {
        eprintln!("{problem}");
    }
    Ok(if found.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
