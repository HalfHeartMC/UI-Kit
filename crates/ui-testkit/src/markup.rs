use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use crate::Result;
use crate::capture::Session;

pub fn capture(session: &Session, folder: &Path) -> Result<BTreeMap<String, String>> {
    let cases: Vec<Value> = serde_json::from_str(&fs::read_to_string(folder.join("cases.json"))?)?;
    let mut all = BTreeMap::new();
    for batch in cases.chunks(100) {
        let outputs = session.call(include_str!("markup.js"), json!([batch]))?;
        for (case, output) in batch.iter().zip(outputs.as_array().ok_or("no results")?) {
            let name = case["name"].as_str().ok_or("case without a name")?;
            let output = output.as_str().ok_or("result is not text")?;
            all.insert(name.to_owned(), output.to_owned());
        }
    }
    if all.len() != cases.len() {
        return Err("case names are not unique".into());
    }
    Ok(all)
}

pub fn run(session: &Session, folder: &Path, save: bool) -> Result<bool> {
    let found = capture(session, folder)?;
    let file = folder.join("firefox.json");
    if save {
        fs::write(&file, serde_json::to_string_pretty(&found)? + "\n")?;
        println!("markup: saved {} results", found.len());
        return Ok(true);
    }
    let saved: BTreeMap<String, String> = serde_json::from_str(&fs::read_to_string(file)?)?;
    let same = saved == found;
    println!("markup: {} results, unchanged: {same}", found.len());
    Ok(same)
}
