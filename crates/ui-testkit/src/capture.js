const boxes = {};
const styles = {};
const elements = (parent) => [...parent.children].filter((child) => child.localName !== "script");
const paths = new Map();
const visit = (element, path) => {
  paths.set(element, path);
  boxes[path] = [...element.getClientRects()].map((r) => [r.x, r.y, r.width, r.height]);
  const computed = getComputedStyle(element);
  styles[path] = Object.fromEntries([...computed].map((name) => [name, computed.getPropertyValue(name)]));
  elements(element).forEach((child, index) => visit(child, `${path}>${child.localName}:${index}`));
};
visit(document.body, "body");
const state = {
  focus: paths.get(document.activeElement) || "",
  scroll: `${scrollX},${scrollY}`,
};
for (const [element, path] of paths) {
  if ("value" in element && typeof element.value === "string") state[`value ${path}`] = element.value;
  if (element.checked) state[`checked ${path}`] = "true";
  if (element.scrollLeft || element.scrollTop) state[`scroll ${path}`] = `${element.scrollLeft},${element.scrollTop}`;
}
styles["#state"] = state;
return { boxes, styles };
