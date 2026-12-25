// Draws numbered rectangle callouts over a page. Called by manual_shots.py through page.evaluate().
// Argument: {marks: [{n, rect: {left, top, width, height}, badge: {left, top}}]}.
// The badge position is computed in Python (badge_position) so one rule serves the tests and the page.
// Change the colour and sizes here to match your manual's CSS; keep BADGE_SIZE in manual_shots.py equal to the size below.
(({ marks }) => {
  const layer = document.createElement("div");
  layer.id = "manual-shots-layer";
  layer.style.cssText = "position:fixed;left:0;top:0;width:0;height:0;z-index:2147483647;pointer-events:none;";
  for (const { n, rect, badge } of marks) {
    const frame = document.createElement("div");
    frame.style.cssText =
      `position:fixed;left:${rect.left}px;top:${rect.top}px;width:${rect.width}px;height:${rect.height}px;` +
      "outline:3px solid #d9480f;outline-offset:3px;border-radius:2px;box-sizing:border-box;";
    const dot = document.createElement("div");
    dot.textContent = String(n);
    dot.style.cssText =
      `position:fixed;left:${badge.left}px;top:${badge.top}px;width:26px;height:26px;border-radius:50%;` +
      "background:#d9480f;color:#fff;font:700 14px/26px sans-serif;text-align:center;box-shadow:0 0 0 3px #fff;";
    layer.append(frame, dot);
  }
  document.body.append(layer);
})
