# ui-clock

## Job

Tell the library what time it is.

## Inputs and outputs

Nothing goes in. A duration since the start comes out.

## Public pieces

`Clock`, `RealClock`, `FixedStepClock` and `ReplayClock`.

## What it depends on

Nothing in this project.

## Who uses it

ui-compositor is the planned user.

## Rules it must keep

Only `RealClock` reads the wall clock.

## How to test it

The tests sit at the bottom of the source file. Run `cargo test -p ui-clock`.

## Ideas not yet done

Pause and slow motion wrappers.
