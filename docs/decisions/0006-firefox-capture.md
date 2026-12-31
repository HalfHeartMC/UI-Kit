# What Firefox can report

## Decision

Compare against an unpatched Firefox. Use these sources.

- Element boxes: `getClientRects` for fragments and `getBoxQuads` for margin, border, padding and content boxes.
- Text: range rectangles for each line and character.
- Paint order and paint bounds: the display list dump.
- Glyph positions: pixel comparison only.

## Reasons

The probe in tools/firefox-probe ran Firefox 153.9.0esr headless twice. The collected data and the screenshots were identical. All 388 rectangle values it checked fall on the app unit grid.

`getBoxQuads` needs the preference `layout.css.getBoxQuads.enabled`. The preference `layout.display-list.dump` prints display items with app unit bounds in a release build. Text made by `::before` appears there as a text item.

## What is still not visible

- Anonymous boxes that paint nothing have no record of their own. Their position can only be inferred from their text.
- Range rectangles split a ligature evenly between its characters, so they are not glyph positions.
- Display list text items carry bounds and no glyphs. The bounds are padded beyond the text.
- The dump is a debugging output. Its format can change in any Firefox release, so only one module may read it.

A patched Firefox is reconsidered if layout differences cannot be located with these sources.

## Limits of this experiment

It used one small page, one device pixel ratio and the conda-forge build of Firefox, not the Mozilla download. Screenshots depend on the machine, as the [reference image page](../testing/reference-image.md) shows. Used font reporting was not tested.

## How to repeat it

Run this from tools/firefox-probe with the paths to Firefox and geckodriver.

```
python3 probe.py /path/to/firefox /path/to/geckodriver
```
