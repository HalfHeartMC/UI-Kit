# ui-diff

## Job

Compare two results and say what differs.

## Inputs and outputs

Two RGBA buffers, two sets of boxes or two sets of computed styles go in. A structured report comes out.

## Public pieces

`image::compare` with `Tolerance` and `Report`. `boxes::compare`. `style::compare`.

## What it depends on

ui-units.

## Who uses it

ui-testkit is the planned user.

## Rules it must keep

It never knows where data came from and never reads files. Boxes and styles must match exactly. Image tolerance is a largest channel difference and a number of differing pixels.

## How to test it

Run `cargo test -p ui-diff`.

## Ideas not yet done

PNG reading belongs to the caller. Display list comparison waits for paint.
