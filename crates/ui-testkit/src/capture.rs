use base64::Engine;
use serde_json::{Value, json};
use ui_diff::boxes::Boxes;
use ui_diff::style::Styles;
use ui_units::{Au, Rect};

use crate::Result;
use crate::case::Case;
use crate::webdriver::Driver;

#[derive(Debug)]
pub struct Capture {
    pub boxes: Boxes,
    pub styles: Styles,
    pub screenshot: Vec<u8>,
}

const SETTLE: &str = "const done = arguments[0];
const root = document.documentElement;
const wait = () => root.classList.contains('reftest-wait')
  ? setTimeout(wait, 20)
  : document.fonts.ready.then(() => requestAnimationFrame(() => requestAnimationFrame(() => done(true))));
if (document.readyState === 'complete') { root.dispatchEvent(new Event('TestRendered', { bubbles: true })); wait(); }
else addEventListener('load', () => { root.dispatchEvent(new Event('TestRendered', { bubbles: true })); wait(); });";

const FREEZE: &str = "const copy = document.documentElement.cloneNode(true);
copy.querySelectorAll('script').forEach((script) => script.remove());
const doctype = document.compatMode === 'CSS1Compat' ? '<!DOCTYPE html>\\n' : '';
return doctype + copy.outerHTML + '\\n';";

pub fn rects_from_px(value: &Value) -> Result<Vec<Rect>> {
    let rect = |value: &Value| -> Option<Rect> {
        let at = |index: usize| Some(Au::from_px_f32(value.get(index)?.as_f64()? as f32));
        Some(Rect::new(at(0)?, at(1)?, at(2)?, at(3)?))
    };
    value
        .as_array()
        .and_then(|list| list.iter().map(rect).collect())
        .ok_or_else(|| "bad rectangle data".into())
}

pub struct Session<'a> {
    driver: &'a Driver,
    root: String,
    pub ratio: f64,
    pub version: String,
}

impl<'a> Session<'a> {
    pub fn new(driver: &'a Driver, firefox: &str, ratio: f64) -> Result<Session<'a>> {
        let body = json!({ "capabilities": { "alwaysMatch": {
            "timeouts": { "script": 10000, "pageLoad": 20000 },
            "moz:firefoxOptions": {
                "binary": firefox,
                "args": ["-headless"],
                "prefs": {
                    "layout.css.devPixelsPerPx": ratio.to_string(),
                    "gfx.webrender.software": true
                }
            }
        } } });
        let session = driver.call("POST", "/session", Some(&body))?;
        let text = |value: &Value| value.as_str().map(str::to_owned);
        let id = text(&session["sessionId"]).ok_or("no session id")?;
        let version =
            text(&session["capabilities"]["browserVersion"]).ok_or("no browser version")?;
        Ok(Session {
            driver,
            root: format!("/session/{id}"),
            ratio,
            version,
        })
    }

    fn post(&self, path: &str, body: &Value) -> Result<Value> {
        self.driver
            .call("POST", &format!("{}{path}", self.root), Some(body))
    }

    fn run(&self, kind: &str, script: &str) -> Result<Value> {
        self.post(
            &format!("/execute/{kind}"),
            &json!({ "script": script, "args": [] }),
        )
    }

    fn set_viewport(&self, case: &Case) -> Result<()> {
        let (mut width, mut height) = (case.width, case.height);
        for _ in 0..3 {
            self.post("/window/rect", &json!({ "width": width, "height": height }))?;
            let size = self.run("sync", "return [innerWidth, innerHeight];")?;
            let inner = |index: usize| size[index].as_u64().ok_or("bad viewport size");
            let (got_width, got_height) = (inner(0)?, inner(1)?);
            if (got_width, got_height) == (case.width, case.height) {
                return Ok(());
            }
            width = (width + case.width).saturating_sub(got_width);
            height = (height + case.height).saturating_sub(got_height);
        }
        Err(format!("{}: could not set the viewport size", case.name).into())
    }

    pub fn open(&self, case: &Case) -> Result<()> {
        self.set_viewport(case)?;
        self.post("/url", &json!({ "url": case.url }))?;
        self.run("async", SETTLE)?;
        Ok(())
    }

    pub fn act(&self, step: &Value) -> Result<()> {
        self.post("/actions", &json!({ "actions": step }))?;
        self.run("async", SETTLE)?;
        Ok(())
    }

    pub fn call(&self, script: &str, args: Value) -> Result<Value> {
        self.post("/execute/sync", &json!({ "script": script, "args": args }))
    }

    pub fn change(&self, changes: &Value) -> Result<()> {
        self.call(include_str!("change.js"), json!([changes]))?;
        self.run("async", SETTLE)?;
        Ok(())
    }

    pub fn frozen_markup(&self) -> Result<String> {
        let markup = self.run("sync", FREEZE)?;
        Ok(markup.as_str().ok_or("no markup")?.to_owned())
    }

    pub fn snapshot(&self) -> Result<Capture> {
        let mut data = self.run("sync", include_str!("capture.js"))?;
        let boxes = data["boxes"]
            .as_object()
            .ok_or("no boxes")?
            .iter()
            .map(|(path, value)| Ok((path.clone(), rects_from_px(value)?)))
            .collect::<Result<Boxes>>()?;
        let styles = serde_json::from_value(data["styles"].take())?;
        let shot = self
            .driver
            .call("GET", &format!("{}/screenshot", self.root), None)?;
        let screenshot = base64::engine::general_purpose::STANDARD
            .decode(shot.as_str().ok_or("no screenshot")?)?;
        Ok(Capture {
            boxes,
            styles,
            screenshot,
        })
    }
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        let _ = self.driver.call("DELETE", &self.root, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_pixels_to_app_units() {
        let rects = rects_from_px(&json!([[0.5, 0, 123.4, 20]])).unwrap();
        assert_eq!(rects[0].size.width, Au::new(7404));
        assert!(rects_from_px(&json!([[1, 2, 3]])).is_err());
    }
}
