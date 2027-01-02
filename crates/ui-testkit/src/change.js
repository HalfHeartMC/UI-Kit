const [changes] = arguments;
for (const [op, id, first, second] of changes) {
  const element = document.getElementById(id);
  if (op === "set") element.setAttribute(first, second);
  if (op === "remove") element.removeAttribute(first);
  if (op === "delete") element.remove();
  if (op === "append") {
    const child = document.createElement(first);
    child.id = second;
    element.appendChild(child);
  }
}
