# Reference image

The image in reference/Dockerfile holds the pinned Firefox and geckodriver. Their exact files and checksums are in reference/firefox.lock.

```
docker build -t ui-reference reference
docker run --rm -v "$PWD/tools/firefox-probe:/probe" ui-reference python3 /probe/probe.py /opt/reference/bin/firefox /opt/reference/bin/geckodriver
```

## Capture goldens only inside the image

The probe ran both on a development machine and in the image with the same Firefox. Boxes, text rectangles, computed values and the display list were identical. 3025 screenshot pixels differed, all inside a region holding the text. Font rendering settings are the likely cause, which is not yet confirmed.

## Not yet pinned

The Ubuntu base image has no digest and the Ubuntu packages have no versions.

## Checking the saved references

```
cargo build --release -p ui-testkit
docker run --rm -v "$PWD:/repo" -w /repo ui-reference target/release/ui-testkit verify /opt/reference/bin/firefox /opt/reference/bin/geckodriver
```

Use capture in place of verify to replace them, and review the changes before committing.
