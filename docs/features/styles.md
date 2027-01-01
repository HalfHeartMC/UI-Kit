# Styles

## What it is

Deciding the value of every CSS property on every element.

## Why it exists

Layout and paint read these values.

## How to use it

```
let mut engine = ui_css::Engine::new(viewport, tree.mode);
engine.add_sheet("menu", "p { color: red }");
let styled = engine.style(&tree, &ui_css::HostData::default());
```

## What you will see

Computed values as text. Nothing is drawn yet.

## How it works inside

stylo runs the cascade over the node tree through ui-css-adapter.

## What is supported and what is not

The cascade, custom properties, calc(), media queries, inline styles and host states written as `:state(name)` are supported. The library uses stylogobrrrrr, a fork of stylo that enables properties the published crate leaves out. Its changes are in vendor/stylogobrrrrr/PATCHES.md.

## How it differs from Firefox

The mismatches and their counts are listed in tests/style/known-mismatches.txt. Properties whose value depends on layout are not compared yet.

## Common mistakes

Expecting a new pseudo-class name such as :low-health to work. Use :state(low-health).

## Related features

[HTML parsing](html-parsing.md)

## Tests that cover it

The tests in crates/ui-css/tests.
