# ui-units

## Job

Express lengths in whole app units and round them.

## Inputs and outputs

CSS pixels go in. App units and device pixels come out.

## Public pieces

`Au` is a length. `Point`, `Size`, `Edges` and `Rect` are built from it. `DeviceRect` holds snapped edges.

## What it depends on

Nothing in this project.

## Who uses it

No crate calls it yet. Layout, paint and input are planned users.

## Rules it must keep

60 units make one CSS pixel. Values clamp and never overflow. Halves round up. Snapping works on edges, so neighbours never leave a gap.

## How to test it

The tests sit at the bottom of the source file. Run `cargo test -p ui-units`.

## Ideas not yet done

Transforms arrive with paint. Rounding behavior still has to be compared with Firefox.
