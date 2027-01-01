# ui-css-adapter

## Job

Answer the questions stylo asks about a document.

## Inputs and outputs

A tree and host data go in. Nodes that stylo can style come out.

## Public pieces

`StyleDocument`, `Node` and `HostData`.

## What it depends on

ui-tree and stylogobrrrrr, our fork of stylo.

## Who uses it

ui-css.

## Rules it must keep

It only translates. stylo types do not leak past ui-css. The document is a snapshot, so a tree change needs a new one.

## How to test it

It is tested through `cargo test -p ui-css`.

## Ideas not yet done

Keeping nodes between frames. Presentational hints from attributes such as width and height. The language attribute.
