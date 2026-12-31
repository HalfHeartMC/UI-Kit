# ui-tree

## Job

Hold the document as nodes and record every change.

## Inputs and outputs

Calls that create and edit nodes go in. Nodes, walkers, a mutation log and HTML text come out.

## Public pieces

`Tree`, `Kind`, `Namespace`, `Mode`, `Attribute`, `Change`, `Reader`, the walkers `children`, `ancestors` and `descendants`, and `inner_html`, `outer_html` and `serialize_document`.

## What it depends on

ui-atoms and ui-arena.

## Who uses it

ui-markup.

## Rules it must keep

Each change writes exactly one record. A change to the class attribute writes a class record. Readers drain on their own. Creating a node that is not yet attached writes nothing. An ID of a removed node never works again.

## How to test it

Run `cargo test -p ui-tree`.

## Ideas not yet done

Slots for computed style, layout and listeners live in later crates. Finding a node by id walks the tree for now.
