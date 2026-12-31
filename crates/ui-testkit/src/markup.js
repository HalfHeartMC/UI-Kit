const cases = arguments[0];
const spaces = { svg: "http://www.w3.org/2000/svg", math: "http://www.w3.org/1998/Math/MathML" };
const emptyScripts = (root) => {
  for (const element of root.querySelectorAll("*")) {
    if (element.localName === "script") element.textContent = "";
    if (element.content?.querySelectorAll) emptyScripts(element.content);
  }
};
return cases.map(({ input, context }) => {
  const parser = new DOMParser();
  if (context) {
    const doc = parser.parseFromString("<!DOCTYPE html>", "text/html");
    const [first, second] = context.split(" ");
    const element = second ? doc.createElementNS(spaces[first], second) : doc.createElement(first);
    element.innerHTML = input;
    emptyScripts(element.content?.querySelectorAll ? element.content : element);
    return element.innerHTML;
  }
  const doc = parser.parseFromString(input, "text/html");
  emptyScripts(doc);
  const nodes = [...doc.childNodes].map((node) => {
    if (node.nodeType === 10) return `<!DOCTYPE ${node.name}>`;
    if (node.nodeType === 8) return `<!--${node.data}-->`;
    return node.outerHTML;
  });
  return `${doc.compatMode === "BackCompat" ? "quirks" : "standards"}\n${nodes.join("")}`;
});
