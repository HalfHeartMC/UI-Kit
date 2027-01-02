# Styles

## What it is

Deciding the value of every CSS property on every element.

## Why it exists

Layout and paint read these values.

## How to use it

```
let mut engine = ui_css::Engine::new(viewport, tree.mode);
engine.add_document_sheets(&tree, &assets);
let mut host = ui_css::HostData::default();
let mut styled = engine.style(&tree, &host);
host.hover = Some(button);
engine.update(&mut styled, &tree, &host);
```

## What you will see

Computed values as text. Nothing is drawn yet.

## How it works inside

stylo runs the cascade over the node tree through ui-css-adapter.

## What is supported and what is not

The cascade, custom properties, calc(), media queries, inline styles @import, container queries, hover, press and focus set by the host, and host states written as `:state(name)` are supported. The host gives container sizes. After a change to attributes or states only the affected elements are restyled. Adding, removing or moving a node restyles the subtree around the change. :has() is updated after attribute, state and node changes, and only the area around a possible match is restyled. The library uses stylogobrrrrr, a fork of stylo that enables properties the published crate leaves out. Its changes are in vendor/stylogobrrrrr/PATCHES.md.

## How it differs from Firefox

Every compared value on the test pages matches, including after :has() changes, container resizes, imports, pointer input and focus. Two kinds of mismatch are known and listed in tests/style/known-mismatches.txt. Firefox hides noscript because its scripting is on, while this library runs no scripts and shows the content. Smaller text inside MathML fractions is not computed by stylo.

The hidden and dir attributes, table borders, list numbering, image sizes and basic SVG shape attributes are applied. Other legacy attributes are not yet. Properties whose value depends on layout are not compared yet.

## Common mistakes

Expecting a new pseudo-class name such as :low-health to work. Use :state(low-health).

## Related features

[HTML parsing](html-parsing.md)

## Tests that cover it

The tests in crates/ui-css/tests.
