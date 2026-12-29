/* 本文の画像をクリックすると、元の大きさで表示する。外部のライブラリは使わない。 */
document.addEventListener("DOMContentLoaded", () => {
  const images = document.querySelectorAll("article img");
  if (!images.length || !window.HTMLDialogElement) return;
  const words = document.documentElement.lang.startsWith("en")
    ? { close: "Close", enlarged: "Enlarged image", hint: "Click to enlarge" }
    : { close: "閉じる", enlarged: "画像の拡大表示", hint: "クリックで拡大" };
  const dialog = document.createElement("dialog");
  dialog.className = "image-zoom";
  const large = document.createElement("img");
  const close = document.createElement("button");
  close.type = "button";
  close.textContent = words.close;
  close.addEventListener("click", () => dialog.close());
  dialog.append(close, large);
  dialog.addEventListener("click", (event) => {
    if (event.target === dialog) dialog.close();
  });
  document.body.append(dialog);
  for (const image of images) {
    if (image.closest("a")) continue;
    const open = () => {
      large.src = image.src;
      large.alt = image.alt;
      dialog.setAttribute("aria-label", image.alt || words.enlarged);
      dialog.showModal();
    };
    image.classList.add("zoomable");
    image.tabIndex = 0;
    image.setAttribute("role", "button");
    image.title = words.hint;
    image.addEventListener("click", open);
    image.addEventListener("keydown", (event) => {
      if (event.key !== "Enter" && event.key !== " ") return;
      event.preventDefault();
      open();
    });
  }
});
