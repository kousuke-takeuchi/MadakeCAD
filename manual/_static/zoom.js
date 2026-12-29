/* 本文の画像をクリックすると、元の大きさで表示する。外部のライブラリは使わない。 */
document.addEventListener("DOMContentLoaded", () => {
  const images = document.querySelectorAll("article img");
  if (!images.length || !window.HTMLDialogElement) return;
  const dialog = document.createElement("dialog");
  dialog.className = "image-zoom";
  const large = document.createElement("img");
  const close = document.createElement("button");
  close.type = "button";
  close.textContent = "閉じる";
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
      dialog.setAttribute("aria-label", image.alt || "画像の拡大表示");
      dialog.showModal();
    };
    image.classList.add("zoomable");
    image.tabIndex = 0;
    image.setAttribute("role", "button");
    image.title = "クリックで拡大";
    image.addEventListener("click", open);
    image.addEventListener("keydown", (event) => {
      if (event.key !== "Enter" && event.key !== " ") return;
      event.preventDefault();
      open();
    });
  }
});
