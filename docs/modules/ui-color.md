# ui-color

## Job

Hold and mix sRGB colors.

## Inputs and outputs

Hex text or channel values go in. Colors come out.

## Public pieces

`Rgba8` with `parse_hex`, `premultiply` and `interpolate`.

## What it depends on

Nothing in this project.

## Who uses it

No crate calls it yet.

## Rules it must keep

Interpolation is premultiplied, so a clear color never tints the result.

## How to test it

The tests sit at the bottom of the source file. Run `cargo test -p ui-color`.

## Ideas not yet done

Other color spaces. CSS color syntax is left to stylo.
