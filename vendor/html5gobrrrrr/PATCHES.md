# Changes from html5ever 0.40.1

These make the tree match Firefox 153. They are kept here only and are not sent upstream.

- tag_sets.rs: search is a special element.
- rules.rs: a template before the body exists, and the text inside it, no longer block a later frameset.
- rules.rs: input is ignored when the fragment context is select.
- rules.rs: a nested nobr does not close an nobr that sits behind a marker.

When html5ever is upgraded, apply these again and run the markup tests.
