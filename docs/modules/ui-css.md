# ui-css

## Job

Compute the style of every element.

## Inputs and outputs

Stylesheets, a viewport, a tree and host data go in. Computed values come out, printed the way Firefox prints them.

## Public pieces

`Engine`, `Styled`, `Computed`, `Viewport`, `HostData` and `sheet_requests`.

## What it depends on

ui-css-adapter, ui-tree, ui-diag and stylogobrrrrr, our fork of stylo.

## Who uses it

No crate calls it yet.

## Rules it must keep

The default stylesheets are copied from Firefox and not edited.

## How to test it

Run `cargo test -p ui-css`. It compares with the saved Firefox styles and fails if the known mismatches change. Set STYLE_REPORT to write details to /tmp/style.tsv.

## Ideas not yet done

Restyling only what changed. Loading @import. Host control of hover and focus. Container queries. Replacing the default stylesheet. Font metrics for ex and ch.
