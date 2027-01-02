# Firefox default stylesheets

These files are copied word for word from Firefox 153.9.0esr (omni.ja in the conda-forge build). They are under the Mozilla Public License 2.0, as their headers say.

controls.css is not from Firefox. It stands in for the Gecko system fonts that forms.css asks for, using the values Firefox reports on the reference platform.

Some rules in these files sit behind Gecko-only media conditions. The conditions that are true on the reference platform are rewritten to all when the sheet is loaded. The files themselves are not edited.

A rule with a list of selectors is split into one rule per selector when loaded, so that a selector stylo does not know cannot remove the others.
