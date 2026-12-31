use style::properties::PropertyId;
use style::selector_parser::SelectorParser;
use style::stylesheets::UrlExtraData;

mod prefs;

fn enabled(name: &str) -> bool {
    PropertyId::parse_enabled_for_all_content(name).is_ok()
}

fn main() {
    let input = std::fs::read_to_string("input.tsv").expect("input.tsv");
    let rows: Vec<Vec<&str>> = input
        .lines()
        .map(|line| line.split('\t').collect())
        .collect();
    let before: Vec<bool> = rows.iter().map(|row| enabled(row[0])).collect();
    prefs::enable_all();
    let mut counts = [0usize; 3];
    let mut table = String::new();
    for (row, default) in rows.iter().zip(before) {
        let status = match (default, enabled(row[0])) {
            (true, _) => 0,
            (false, true) => 1,
            (false, false) => 2,
        };
        counts[status] += 1;
        let label = ["on", "preference", "missing"][status];
        table.push_str(&format!("{}\t{}\t{label}\t{}\n", row[0], row[1], row[4]));
    }
    std::fs::write("coverage.tsv", table).expect("coverage.tsv");
    println!(
        "total {} on {} preference {} missing {}",
        rows.len(),
        counts[0],
        counts[1],
        counts[2]
    );

    let url = UrlExtraData::from(url::Url::parse("about:blank").expect("url"));
    for selector in [
        ":hover",
        ":state(low-health)",
        ":low-health",
        "div:has(> a)",
        "[data-low-health]",
        "::before",
        "::marker",
        "::placeholder",
        "::selection",
        ":nth-child(2 of .a)",
        ":focus-visible",
    ] {
        let parsed = SelectorParser::parse_author_origin_no_namespace(selector, &url).is_ok();
        println!("{selector} {parsed}");
    }
}
