import base64
import json
import pathlib
import re
import subprocess
import sys
import tempfile
import time
import urllib.request

here = pathlib.Path(__file__).resolve().parent
firefox, geckodriver = sys.argv[1], sys.argv[2]
port = 4444


def call(method, path, body=None):
    data = None if body is None else json.dumps(body).encode()
    request = urllib.request.Request(f"http://127.0.0.1:{port}{path}", data, {"Content-Type": "application/json"}, method=method)
    with urllib.request.urlopen(request, timeout=90) as response:
        return json.load(response)["value"]


item_line = re.compile(r"^(\s*)(\w+) p=\S+ f=\S+?\((.*?)\) key=\d+ bounds\(([-\d,]+)\)")


def display_list(text):
    blocks = [block.split("Painting")[0] for block in text.split("Painting --- after optimization")]
    blocks = [block for block in blocks if "id:wrap" in block]
    items = []
    for line in blocks[-1].splitlines():
        match = item_line.match(line)
        if match and match[2] != "CompositorHitTestInfo":
            items.append([len(match[1]) // 2, match[2], match[3].strip(), [int(value) for value in match[4].split(",")]])
    return items


def capture():
    options = {"binary": firefox, "args": ["-headless"], "prefs": {"layout.css.devPixelsPerPx": "1.0", "gfx.webrender.software": True, "layout.css.getBoxQuads.enabled": True, "layout.display-list.dump": True}}
    session = call("POST", "/session", {"capabilities": {"alwaysMatch": {"moz:firefoxOptions": options}}})
    root = f"/session/{session['sessionId']}"
    try:
        call("POST", f"{root}/url", {"url": (here / "page.html").as_uri()})
        call("POST", f"{root}/execute/async", {"script": "document.fonts.ready.then(arguments[0]);", "args": []})
        result = call("POST", f"{root}/execute/sync", {"script": (here / "capture.js").read_text(), "args": []})
        shot = base64.b64decode(call("GET", f"{root}/screenshot"))
        time.sleep(1)
        log.flush()
        result["displayList"] = display_list(pathlib.Path(log.name).read_text(errors="replace"))
        return result, shot, session["capabilities"]["browserVersion"]
    finally:
        call("DELETE", root)


log = tempfile.NamedTemporaryFile("w", suffix=".log")
driver = subprocess.Popen([geckodriver, "--port", str(port), "--log", "fatal"], stdout=log, stderr=log)
try:
    for attempt in range(100):
        try:
            call("GET", "/status")
            break
        except OSError:
            time.sleep(0.2)
    first, second = capture(), capture()
finally:
    driver.terminate()

result, shot, version = first
rects = [value for rect_list in result["elements"].values() for rect in rect_list for value in rect]
for text in result["texts"]:
    rects += [value for _, *boxes in text["characters"] for rect in boxes for value in rect]
summary = {
    "firefox": version,
    "identical_data_across_two_runs": result == second[0],
    "identical_pixels_across_two_runs": shot == second[1],
    "values": len(rects),
    "display_items": len(result["displayList"]),
    "text_items": sum(item[1] == "Text" for item in result["displayList"]),
    "values_on_app_unit_grid": sum(abs(value * 60 - round(value * 60)) < 0.01 for value in rects),
}
(here / "capture.json").write_text(json.dumps({"summary": summary, **result}, indent=1) + "\n")
(here / "capture.png").write_bytes(shot)
print(json.dumps(summary, indent=1))
