use std::path::Path;
use std::process::ExitCode;

use ui_testkit::capture::{Capture, Session};
use ui_testkit::import::Import;
use ui_testkit::webdriver::Driver;
use ui_testkit::{Result, case, golden, markup, server};

const WEB_TESTS: &str = "tests/wpt";

fn lines(path: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    text.lines().map(str::to_owned).collect()
}

fn import(checkout: &str, firefox: &str, geckodriver: &str) -> Result<bool> {
    let target = Path::new(WEB_TESTS).join("files");
    std::fs::create_dir_all(&target)?;
    let base = server::serve(target.canonicalize()?)?;
    let driver = Driver::start(geckodriver, 4444)?;
    let session = Session::new(&driver, firefox, 1.0)?;
    let mut import = Import {
        checkout: Path::new(checkout),
        target: &target,
        base: &base,
        session: &session,
        manifest: Vec::new(),
        skipped: Vec::new(),
    };
    for area in ["css/css-flexbox", "css/css-backgrounds", "css/css-position"] {
        import.area(area, 20, 8)?;
    }
    for (file, rows) in [
        ("manifest.txt", &import.manifest),
        ("skipped.tsv", &import.skipped),
    ] {
        std::fs::write(Path::new(WEB_TESTS).join(file), rows.join("\n") + "\n")?;
    }
    println!(
        "imported {} skipped {}",
        import.manifest.len(),
        import.skipped.len()
    );
    Ok(true)
}

struct Run {
    mode: String,
    clean: bool,
    total: usize,
    failed: usize,
}

impl Run {
    fn check(&mut self, name: &str, version: &str, result: &Capture) -> Result<()> {
        let folder = Path::new("tests/golden").join(version).join(name);
        self.total += 1;
        if self.mode == "capture" {
            return golden::save(&folder, result);
        }
        let differences = golden::compare(&golden::load(&folder)?, result)?;
        if !differences.is_empty() {
            println!("{name}: {} differences", differences.len());
            for difference in differences.iter().take(10) {
                println!("  {difference}");
            }
            self.failed += 1;
            self.clean = false;
        }
        Ok(())
    }
}

fn run(mode: &str, firefox: &str, geckodriver: &str) -> Result<bool> {
    let mut cases = case::load_all(Path::new("tests/corpus"))?;
    let web = Path::new(WEB_TESTS);
    let base = server::serve(web.join("files").canonicalize()?)?;
    let manifest = lines(&web.join("manifest.txt"));
    cases.extend(
        manifest
            .iter()
            .filter(|line| !line.is_empty())
            .map(|page| case::web_case(&base, page)),
    );
    let driver = Driver::start(geckodriver, 4444)?;
    let mut run = Run {
        mode: mode.to_owned(),
        clean: true,
        total: 0,
        failed: 0,
    };
    let mut shared: Option<Session> = None;
    for case in &cases {
        if shared.as_ref().is_some_and(|s| s.ratio != case.ratio) {
            shared = None;
        }
        let session = match &mut shared {
            Some(session) => session,
            empty => empty.insert(Session::new(&driver, firefox, case.ratio)?),
        };
        session.open(case)?;
        run.check(&case.name, &session.version, &session.snapshot()?)?;
        for (index, step) in case.steps.iter().enumerate() {
            session.act(step)?;
            let name = format!("{}/step-{}", case.name, index + 1);
            run.check(&name, &session.version, &session.snapshot()?)?;
        }
        for (index, changes) in case.changes.iter().enumerate() {
            session.change(changes)?;
            let name = format!("{}/step-{}", case.name, index + 1);
            run.check(&name, &session.version, &session.snapshot()?)?;
        }
        if !case.steps.is_empty() {
            shared = None;
        }
    }
    println!("{mode}: {} snapshots, {} failed", run.total, run.failed);
    drop(shared);
    let session = Session::new(&driver, firefox, 1.0)?;
    run.clean &= markup::run(&session, Path::new("tests/markup"), mode == "capture")?;
    Ok(run.clean)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let outcome = match args.as_slice() {
        [mode @ ("capture" | "verify"), firefox, geckodriver] => run(mode, firefox, geckodriver),
        ["import", checkout, firefox, geckodriver] => import(checkout, firefox, geckodriver),
        _ => Err("usage: ui-testkit capture|verify FIREFOX GECKODRIVER, or import WPT FIREFOX GECKODRIVER".into()),
    };
    match outcome {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}
