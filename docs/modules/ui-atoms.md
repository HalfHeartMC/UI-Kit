# ui-atoms

## Job

Give each distinct string one small number.

## Inputs and outputs

Text goes in. An `Atom` comes out.

## Public pieces

`Atoms` is the table. `Atom` is the number.

## What it depends on

Nothing in this project.

## Who uses it

ui-tree is the planned user.

## Rules it must keep

Atoms from different tables must not be mixed. Comparison is case sensitive.

## How to test it

The tests sit at the bottom of the source file. Run `cargo test -p ui-atoms`.

## Ideas not yet done

Predefined atoms for common HTML names. stylo has its own atoms, which ui-css-adapter must convert.
