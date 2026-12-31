import json
import pathlib
import sys

root = pathlib.Path(__file__).resolve().parents[2]
resources = pathlib.Path(sys.argv[1]) / "html/syntax/parsing/resources"


def sections(block):
    name, lines, found = None, [], {}
    for line in block.split("\n"):
        if line in ("#data", "#errors", "#new-errors", "#document-fragment", "#document", "#script-on", "#script-off"):
            if name:
                found[name] = "\n".join(lines)
            name, lines = line, []
        else:
            lines.append(line)
    if name:
        found[name] = "\n".join(lines)
    return found


cases = []
for path in sorted(resources.glob("*.dat")):
    text = path.read_bytes().decode("utf-8", "surrogatepass")
    blocks = ("\n" + text).split("\n#data\n")[1:]
    for index, block in enumerate(blocks):
        found = sections("#data\n" + block)
        if "#script-on" in found:
            continue
        data = found["#data"]
        try:
            data.encode("utf-8")
        except UnicodeEncodeError:
            continue
        context = found.get("#document-fragment", "").strip()
        cases.append({"name": f"wpt/{path.stem}/{index}", "input": data, "context": context})

pages = sorted((root / "tests/corpus").glob("*/index.html")) + sorted((root / "tests/wpt/files/css").rglob("*.html"))
for page in pages:
    try:
        data = page.read_bytes().decode("utf-8")
    except UnicodeDecodeError:
        continue
    cases.append({"name": f"page/{page.relative_to(root / 'tests')}", "input": data, "context": ""})

(root / "tests/markup/cases.json").write_text(json.dumps(cases, ensure_ascii=True, separators=(",", ":")).replace("},{", "},\n{") + "\n")
print(len(cases))
