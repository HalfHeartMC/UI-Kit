# Changelog

## Unreleased

- Workspace with every planned crate.
- Foundation crates with tests.
- stylo property and selector coverage experiment.
- Firefox capture experiment.
- Reference image with Firefox pinned by checksum.
- Checks for crate order, comments, non-ASCII text and documentation.
- ui-diff compares images, boxes and computed styles.
- ui-testkit captures and verifies Firefox references, with four local test pages.
- Web Platform Tests importer and a first set of 73 tests.
- Replay of recorded pointer and keyboard steps.
- Node tree with a mutation log, and HTML parsing checked against Firefox.
- html5ever is patched so every saved parsing case matches Firefox.
- html5ever patched locally so every saved parsing case matches Firefox.
- The patched parser is now the fork html5gobrrrrr.
- Styles computed with stylo and compared with Firefox.
- stylo forked as stylogobrrrrr with the missing properties enabled.
- Restyle of only affected elements, @import, container queries and input states.
- All compared style values match Firefox. Node changes restyle only the area around them.
- :has() updates after changes, and the bloom filter can be switched off for testing.
- Checked changes, containers, imports and input states against Firefox. Fixed headings, container units and button hover colors.
- A page with every element was compared with Firefox and the gaps it showed were fixed.
