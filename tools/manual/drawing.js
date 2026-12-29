// Finds places on the drawing canvas. Called by manual_shots.py through page.evaluate().
// The canvas draws its own content, so its symbols have no DOM elements. This file reads the editor
// controller that the canvas component holds (Vue keeps the component on the element in a development build).
// Argument: {op: "box", target} -> {x, y, width, height} in page pixels, or null when the target is not found.
//           {op: "view", target} -> shows the target on the canvas; true, or null when it is not found.
//           {op: "script", code} -> runs an async function body with `controller`, `store` and `load(path)`.
(async ({ op, target, code }) => {
  const wrap = document.querySelector(".canvas-wrap");
  const controller = wrap?.__vueParentComponent?.setupState?.controller;
  const store = controller?.store;
  if (op === "script") {
    const load = (path) => import(/* @vite-ignore */ path);
    const AsyncFunction = Object.getPrototypeOf(async () => {}).constructor;
    await new AsyncFunction("controller", "store", "load", code)(controller, store, load);
    return true;
  }
  if (!store?.activeSheet) return null;

  // The target's rectangle in sheet millimetres.
  const boundsOf = (where) => {
    if (where.paper) {
      const [x1, y1, x2 = x1, y2 = y1] = where.paper;
      return { min: { x: Math.min(x1, x2), y: Math.min(y1, y2) }, max: { x: Math.max(x1, x2), y: Math.max(y1, y2) } };
    }
    const entities = Object.values(store.activeSheet.entities);
    const found = where.entity
      ? entities.filter((e) => e.id.endsWith(where.entity))
      : entities
          .filter((e) => e.reference === where.device && (!where.symbol || e.symbol_id === where.symbol))
          .sort((a, b) => (a.id < b.id ? -1 : 1));
    const one = found.at(where.nth ?? 0);
    return one ? controller.boundsOf([one.id]) : null;
  };
  const bounds = boundsOf(target);
  if (!bounds) return null;
  if (op === "view") {
    controller.vp.fitRect(bounds.min, bounds.max, controller.viewSize.w, controller.viewSize.h, 60, 40);
    controller.requestRedraw();
    return true;
  }
  const canvas = wrap.querySelector("canvas").getBoundingClientRect();
  const a = controller.vp.toScreen(bounds.min);
  const b = controller.vp.toScreen(bounds.max);
  return { x: canvas.left + a.x, y: canvas.top + a.y, width: b.x - a.x, height: b.y - a.y };
})
