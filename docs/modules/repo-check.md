# repo-check

## Job

Enforce the crate order and the source text rules.

## Inputs and outputs

The repository goes in. A list of problems comes out.

## Public pieces

`order::check` and `text::check`.

## What it depends on

Nothing in this project.

## Who uses it

Continuous integration.

## Rules it must keep

A crate depends only on earlier crates. Source files have no comments and only ASCII. Exempt paths are listed in reference/lint-exempt.txt.

## How to test it

Run `cargo test -p repo-check`, then `cargo run -p repo-check`.

## Ideas not yet done

HTML, CSS and script files are not linted yet.
