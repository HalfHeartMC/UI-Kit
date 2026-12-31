# ui-testkit

## Job

Capture what Firefox does for each test page and compare against saved references.

## Inputs and outputs

Test folders in tests/corpus and the pages listed in tests/wpt/manifest.txt go in. An optional actions.json lists input steps in WebDriver actions form, and each step gets its own reference. Boxes, computed styles and a screenshot go to tests/golden, in a folder named after the Firefox version. Each test folder holds index.html and test.json with width, height and an optional ratio.

## Public pieces

`case::load_all`, `capture::Session`, `import::Import`, `server::serve`, `golden::save`, `golden::compare` and `webdriver::Driver`. The command takes capture or verify, then the Firefox and geckodriver paths. It also takes import, then a Web Platform Tests checkout and the same two paths.

## What it depends on

ui-diff, ui-units, serde_json, png and base64.

## Who uses it

Continuous integration. ui-fuzz and ui-triage are planned users.

## Rules it must keep

References are captured only inside the reference image. Everything is compared exactly.

## How to test it

Run `cargo test -p ui-testkit`. For the full check, build with `cargo build --release -p ui-testkit` and run `ui-testkit verify` in the reference image as described in the [reference image page](../testing/reference-image.md).

## Ideas not yet done

Comparing the library against the references. Display list capture. Text rectangles. Importing more than the first tests of each area. Checking Firefox test pages against their own reference pages. Recording input from a person, since steps are written by hand today.
