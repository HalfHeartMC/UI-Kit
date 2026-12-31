# HTML parsing

## What it is

Turning HTML text into a tree of nodes, including inline SVG and MathML.

## Why it exists

Every later stage reads this tree, so it has to match the tree Firefox builds.

## How to use it

```
let parsed = ui_markup::parse("<p>Hello</p>", &ui_markup::Options::default());
let html = ui_tree::serialize_document(&parsed.tree);
```

## What you will see

Nothing is drawn yet. You get a tree, its document mode and a list of diagnostics.

## How it works inside

html5ever follows the HTML parsing rules and writes into ui-tree.

## What is supported and what is not

Documents, fragments, templates and inline SVG and MathML are supported. Scripts never run. Strict mode reports parse errors with line numbers.

## How it differs from Firefox

No difference is known in the saved cases. The html5ever changes that make this so are listed in vendor/html5gobrrrrr/PATCHES.md. Exceeding a limit gives a different tree from Firefox.

## Common mistakes

Expecting strict mode to reject a document. It only reports, and the tree is the same.

## Related features

Styles and handlers, which are not built yet.

## Tests that cover it

The tests in crates/ui-markup/tests and the saved results in tests/markup.
