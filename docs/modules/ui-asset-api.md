# ui-asset-api

## Job

Describe how bytes are asked for.

## Inputs and outputs

A name goes in. Bytes or an error come out.

## Public pieces

`AssetSource`, `AssetError` and `TextureHandle`.

## What it depends on

Nothing in this project.

## Who uses it

ui-text, ui-render and ui-assets are the planned users.

## Rules it must keep

This crate never opens a file.

## How to test it

The tests sit at the bottom of the source file. Run `cargo test -p ui-asset-api`.

## Ideas not yet done

Memory mapped and texture results, once a caller needs them.
