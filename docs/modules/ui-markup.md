# ui-markup

## Job

Parse HTML into the tree.

## Inputs and outputs

Text and options go in. A tree and diagnostics come out.

## Public pieces

`parse`, `parse_in` for a fragment, `Options`, `Limits` and `Parsed`.

## What it depends on

ui-tree, ui-diag and a patched html5ever.

## Who uses it

No crate calls it yet.

## Rules it must keep

Bad input never panics. Script text is dropped. Handler attributes stay as raw text. Limits produce a diagnostic. Scripting is treated as off.

## How to test it

Run `cargo test -p ui-markup`. It compares the tree with saved Firefox results in tests/markup.

## Ideas not yet done

Coverage guided fuzzing. Loading stylesheets found in the document. Publishing the patched html5ever under its own name before release.
