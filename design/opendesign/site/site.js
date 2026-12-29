// 図面の表示範囲を、ボタンで選んだ場所へ移動する。範囲は用紙の座標 (mm)
const svg = document.querySelector(".sheet svg");
const say = document.querySelector(".say");
const buttons = [...document.querySelectorAll(".spots button")];
const still = matchMedia("(prefers-reduced-motion: reduce)");
let view = [0, 0, 420];
let frame = 0;

function show([x, y, w]) {
  view = [x, y, w];
  svg.setAttribute("viewBox", `${x} ${y} ${w} ${(w * 297) / 420}`);
}

function go(target) {
  cancelAnimationFrame(frame);
  if (still.matches) return show(target);
  const from = view;
  const start = performance.now();
  const step = (now) => {
    const t = Math.min((now - start) / 700, 1);
    const e = 1 - (1 - t) ** 3;
    show(from.map((v, i) => v + (target[i] - v) * e));
    if (t < 1) frame = requestAnimationFrame(step);
  };
  frame = requestAnimationFrame(step);
}

for (const b of buttons) {
  b.addEventListener("click", () => {
    for (const o of buttons) o.setAttribute("aria-pressed", String(o === b));
    say.textContent = b.dataset.say;
    go(b.dataset.view.split(" ").map(Number));
  });
}

// チャットの録画: 停止中は静止画を表示する。動きを減らす設定では、停止した状態で始める
const movie = document.querySelector(".demo img");
const toggle = document.querySelector(".demo button");
const files = { play: movie.getAttribute("src"), stop: movie.dataset.still };

function play(on) {
  movie.src = on ? files.play : files.stop;
  toggle.textContent = on ? toggle.dataset.stop : toggle.dataset.play;
  toggle.onclick = () => play(!on);
}

play(!still.matches);
toggle.hidden = false;
