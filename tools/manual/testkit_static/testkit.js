// Test-run page behavior: platform filter, result counts, leave warning, print mirror.
// Nothing is persisted in the browser (no web storage, no cookies).
(() => {
  "use strict";
  const page = document.querySelector(".tc-page");
  if (!page) return;

  // Open How-to links in a new tab so the leave warning does not fire.
  for (const link of page.querySelectorAll(".tc-howto a")) {
    link.target = "_blank";
    link.rel = "noopener";
  }

  const cases = Array.from(page.querySelectorAll(".tc-case"));
  const select = page.querySelector("#tc-platform");
  const counters = {
    ok: page.querySelector("#tc-count-ok"),
    ng: page.querySelector("#tc-count-ng"),
    na: page.querySelector("#tc-count-na"),
  };
  let dirty = false;

  function updateCounts() {
    const n = { ok: 0, ng: 0, na: 0 };
    for (const c of cases) {
      if (c.hidden) continue;
      const checked = c.querySelector('input[type="radio"]:checked');
      n[checked ? checked.value : "na"] += 1;
    }
    for (const key of Object.keys(n)) counters[key].textContent = String(n[key]);
  }

  function applyFilter() {
    const platform = select.value;
    for (const c of cases) {
      const list = (c.dataset.platforms || "").split(" ");
      c.hidden = platform !== "" && !list.includes(platform);
    }
    updateCounts();
  }

  page.addEventListener("change", (event) => {
    if (event.target.matches('input[type="radio"]')) {
      dirty = true;
      updateCounts();
    }
  });

  page.addEventListener("input", (event) => {
    const target = event.target;
    if (target.matches("input, textarea")) dirty = true;
    if (target.matches("textarea.tc-memo")) {
      target.nextElementSibling.textContent = target.value;
    }
  });

  select.addEventListener("change", applyFilter);

  window.addEventListener("beforeunload", (event) => {
    if (!dirty) return;
    event.preventDefault();
    event.returnValue = "";
  });

  const requested = new URLSearchParams(window.location.search).get("platform");
  if (requested && Array.from(select.options).some((o) => o.value === requested)) {
    select.value = requested;
  }

  // Browsers may restore form values after reload or Back/Forward without firing
  // events: re-sync the print mirror and the leave warning with the restored state.
  for (const memo of page.querySelectorAll("textarea.tc-memo")) {
    const mirror = memo.nextElementSibling;
    if (mirror) mirror.textContent = memo.value;
    if (memo.value !== "") dirty = true;
  }
  for (const radio of page.querySelectorAll('input[type="radio"]:checked')) {
    if (radio.value !== "na") dirty = true;
  }
  applyFilter();
})();
