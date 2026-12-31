# Web Platform Tests

A first set of reference tests is copied into tests/wpt/files. The source commit and limits are in tests/wpt/source.toml. The imported pages are in tests/wpt/manifest.txt. Left out pages and the reason for each are in tests/wpt/skipped.tsv. The files keep their own licence in tests/wpt/files/LICENSE.md.

A page with a script is run in Firefox and saved without the script. It is kept only if the saved copy gives the same boxes, styles and pixels.

This is a small sample of each area, taken in file name order. It does not cover the areas.

## Import again

Run this in the reference image with a checkout of the tests.

```
ui-testkit import /path/to/wpt /opt/reference/bin/firefox /opt/reference/bin/geckodriver
```
