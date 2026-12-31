# docs-check

## Job

Fail the build when documentation is incomplete.

## Inputs and outputs

The repository goes in. A list of problems comes out.

## Public pieces

`check`, `missing_headings` and `local_links`.

## What it depends on

Nothing in this project.

## Who uses it

Continuous integration.

## Rules it must keep

Module and feature pages keep their headings. Local links resolve.

## How to test it

Run `cargo test -p docs-check`, then `cargo run -p docs-check`.

## Ideas not yet done

Compile the code examples. Check deviation entries and feature links.
