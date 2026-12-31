# Use stylo for style

## Decision

stylo computes styles.

## Reasons

It is the Firefox style engine. The build usable outside Firefox supports less, and the [coverage experiment](0005-stylo-coverage.md) records how much. Writing a cascade was rejected.
