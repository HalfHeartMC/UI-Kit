# ui-arena

## Job

Store values under IDs that expire.

## Inputs and outputs

A value goes in. An `Id` comes out.

## Public pieces

`Arena` stores values. `Id` is an index and a generation.

## What it depends on

Nothing in this project.

## Who uses it

ui-tree is the planned user.

## Rules it must keep

A removed ID never works again. A slot whose generation is used up is retired.

## How to test it

The tests sit at the bottom of the source file. Run `cargo test -p ui-arena`.

## Ideas not yet done

Keep a live count if `len` ever shows up in a profile.
