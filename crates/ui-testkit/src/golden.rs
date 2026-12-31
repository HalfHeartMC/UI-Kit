use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use ui_diff::boxes::Boxes;
use ui_diff::image::{self, Image, Tolerance};
use ui_diff::{boxes, style};
use ui_units::{Au, Rect};

use crate::Result;
use crate::capture::Capture;

fn boxes_to_json(boxes: &Boxes) -> Value {
    boxes
        .iter()
        .map(|(path, rects)| {
            let list: Vec<_> = rects
                .iter()
                .map(|r| {
                    json!([
                        r.origin.x.units(),
                        r.origin.y.units(),
                        r.size.width.units(),
                        r.size.height.units()
                    ])
                })
                .collect();
            (path.clone(), Value::from(list))
        })
        .collect::<serde_json::Map<_, _>>()
        .into()
}

fn boxes_from_json(text: &str) -> Result<Boxes> {
    let raw: std::collections::BTreeMap<String, Vec<[i32; 4]>> = serde_json::from_str(text)?;
    Ok(raw
        .into_iter()
        .map(|(path, list)| {
            let rects = list
                .into_iter()
                .map(|[x, y, w, h]| Rect::new(Au::new(x), Au::new(y), Au::new(w), Au::new(h)))
                .collect();
            (path, rects)
        })
        .collect())
}

pub fn save(folder: &Path, capture: &Capture) -> Result<()> {
    fs::create_dir_all(folder)?;
    let boxes = serde_json::to_string(&boxes_to_json(&capture.boxes))?;
    fs::write(folder.join("boxes.json"), boxes + "\n")?;
    let mut rows = Vec::new();
    for (path, values) in &capture.styles {
        rows.push(format!(
            "{}:{}",
            serde_json::to_string(path)?,
            serde_json::to_string(values)?
        ));
    }
    let styles = format!("{{\n{}\n}}\n", rows.join(",\n"));
    fs::write(folder.join("styles.json"), styles)?;
    fs::write(folder.join("screenshot.png"), &capture.screenshot)?;
    Ok(())
}

fn decode(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info()?;
    let mut pixels = vec![0; reader.output_buffer_size().ok_or("image too large")?];
    let info = reader.next_frame(&mut pixels)?;
    if info.color_type != png::ColorType::Rgba {
        return Err("screenshot is not a color image".into());
    }
    pixels.truncate(info.buffer_size());
    Ok((info.width, info.height, pixels))
}

fn compare_pixels(expected: &[u8], actual: &[u8]) -> Result<Option<String>> {
    let (width, height, rgba) = decode(expected)?;
    let (actual_width, actual_height, actual_rgba) = decode(actual)?;
    let want = Image {
        width,
        height,
        rgba: &rgba,
    };
    let got = Image {
        width: actual_width,
        height: actual_height,
        rgba: &actual_rgba,
    };
    Ok(match image::compare(want, got, Tolerance::default()) {
        Ok(report) if report.differing == 0 => None,
        Ok(report) => Some(format!(
            "pixels: {} differ, largest {}, inside {:?}",
            report.differing, report.largest, report.bounds
        )),
        Err(error) => Some(format!("pixels: {error:?}")),
    })
}

pub fn load(folder: &Path) -> Result<Capture> {
    Ok(Capture {
        boxes: boxes_from_json(&fs::read_to_string(folder.join("boxes.json"))?)?,
        styles: serde_json::from_str(&fs::read_to_string(folder.join("styles.json"))?)?,
        screenshot: fs::read(folder.join("screenshot.png"))?,
    })
}

pub fn compare(expected: &Capture, actual: &Capture) -> Result<Vec<String>> {
    let mut found: Vec<String> = boxes::compare(&expected.boxes, &actual.boxes)
        .into_iter()
        .map(|difference| format!("box: {difference:?}"))
        .collect();
    found.extend(
        style::compare(&expected.styles, &actual.styles)
            .into_iter()
            .map(|difference| format!("style: {difference:?}")),
    );
    found.extend(compare_pixels(&expected.screenshot, &actual.screenshot)?);
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_survive_saving_and_loading() {
        let rect = Rect::new(Au::new(1), Au::new(-2), Au::new(3), Au::new(4));
        let boxes = Boxes::from([("body".to_owned(), vec![rect])]);
        let text = boxes_to_json(&boxes).to_string();
        assert_eq!(boxes_from_json(&text).unwrap(), boxes);
    }
}
