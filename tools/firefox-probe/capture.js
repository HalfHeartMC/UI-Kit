const ids = [...document.querySelectorAll("[id]")];
const box = (rect) => [rect.x, rect.y, rect.width, rect.height];
const texts = [];
const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
for (let node = walker.nextNode(); node; node = walker.nextNode()) {
  if (!node.data.trim()) continue;
  const range = document.createRange();
  range.selectNodeContents(node);
  const characters = [...node.data].map((character, index) => {
    range.setStart(node, index);
    range.setEnd(node, index + 1);
    return [character, ...[...range.getClientRects()].map(box)];
  });
  range.selectNodeContents(node);
  texts.push({ text: node.data, lines: [...range.getClientRects()].map(box), characters });
}
const before = getComputedStyle(document.querySelector("#pseudo"), "::before");
return {
  elements: Object.fromEntries(ids.map((element) => [element.id, [...element.getClientRects()].map(box)])),
  texts,
  beforeStyle: [before.content, before.paddingLeft, before.width],
  quads: Object.fromEntries(ids.map((element) => [element.id, ["margin", "border", "padding", "content"].map((name) => element.getBoxQuads({ box: name }).map((quad) => box(quad.getBounds())))])),
  properties: getComputedStyle(document.body).length,
  ratio: devicePixelRatio,
};
