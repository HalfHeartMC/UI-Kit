# ui-diag

## Job

Report errors and warnings in one shape.

## Inputs and outputs

A `Diagnostic` goes into a `Sink`.

## Public pieces

`Severity`, `Diagnostic` and `Sink`.

## What it depends on

Nothing in this project.

## Who uses it

No crate calls it yet.

## Rules it must keep

Every message names a file and a line.

## How to test it

The tests sit at the bottom of the source file. Run `cargo test -p ui-diag`.

## Ideas not yet done

Node paths for tree errors.
