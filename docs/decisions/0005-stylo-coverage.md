# stylo coverage experiment

## Decision

Replaced later: the library now uses the fork stylogobrrrrr, listed in vendor/stylogobrrrrr/PATCHES.md. The text below records the experiment with the published crate.

Use the published stylo crate with no fork for now. Turn on the needed preferences at startup. Express host states as `:state(name)`, such as `:state(low-health)`, and not as new pseudo-class names.

## Reasons

The probe in tools/stylo-probe checked 503 properties that stylo defines for web content. 297 are enabled by default, 114 need a preference and 92 are not in the Servo build. The full list is in [the coverage page](../reference/stylo-coverage.md).

`:state(low-health)` parses and `:low-health` does not. `:has()` and `:nth-child(2 of .a)` parse once their preferences are on.

The missing group includes scroll snapping, scroll margin and padding, column rules, page and column breaks, `accent-color`, `resize`, `content-visibility` and `-webkit-line-clamp`. Supporting any of these needs an upstream change or a fork.

## Limits of this experiment

It shows that names parse. It does not show that computed values match Firefox, that every keyword value works, or that `:state()` matches elements in our tree. It does not show which properties Firefox 153 itself enables. The stylo version has not been matched to the pinned Firefox.

## How to repeat it

Run these from tools/stylo-probe.

```
cargo fetch
python3 generate.py inputs
cargo run --locked
python3 generate.py page
```
