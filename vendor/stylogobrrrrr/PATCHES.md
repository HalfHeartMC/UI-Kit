# Changes from stylo 0.26.0

These are kept here only and are not sent upstream.

- properties/longhands.toml: 62 properties that were limited to Gecko are enabled. content-visibility animates discretely.
- properties/shorthands.toml: the shorthands of those properties are enabled. container, offset and animation-range share a preference with their longhands.
- properties/shorthands.rs: the serializers for container, offset, animation-range, column-rule and -webkit-text-stroke are built.
- properties/properties.mako.rs: the expected size of ComputedValues is 248 bytes.
- stylesheets/rule_parser.rs: @container rules are parsed.
- values/specified/background.rs: background-attachment accepts local.
- device/servo.rs: the light theme button face, button border and mark colors are the Firefox ones.
- context.rs and style_resolver.rs: an option turns the bloom filter off, used by tests.
- values/specified/length.rs: container query units are parsed.
- values/specified/font.rs: font sizes are not rounded to app units, and FontPalette can be serialized.
- values/computed/font.rs: a quoted font family name stays quoted, as in Firefox.
- values/specified/position.rs: anchors-visible is the spelling that is written out.

Enabled means the property is parsed and computed. Nothing lays it out or paints it yet.

When stylo is upgraded, apply these again and run the style tests.
