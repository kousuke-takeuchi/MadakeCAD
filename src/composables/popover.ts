// ポップアップ(モデルピッカー / 会話履歴 / コンテキスト追加)の共通開閉ロジック。
//
// 閉じる操作は2経路:
//  - 外側クリック: 呼び出し側が `<div class="backdrop" @click="popover.close()" />` を
//    トリガーの手前に描いて拾う。documentのclick購読にするとトリガー自身のクリックが
//    伝播して「開いた直後に閉じる」ため、あえてbackdrop方式で統一している。
//  - Esc: keydownの購読はこのcomposableが持つ(開いている間だけ張る)。

import { onScopeDispose, ref, watch, type ObjectDirective } from "vue";
import { openModalCount } from "../components/modalRegistry";

export interface PopoverOptions {
  /** 開いた直後に呼ばれる(検索欄へのフォーカス等)。 */
  onOpen?: () => void | Promise<void>;
  /** 閉じた直後に呼ばれる(検索語のクリア等)。 */
  onClose?: () => void;
  /** 画面の座標に固定して開くポップアップは、ウィンドウの大きさが変わったら閉じる(位置がずれるため)。 */
  closeOnResize?: boolean;
}

/** ポップアップと画面の端のあいだに残す余白 (px)。 */
const EDGE_MARGIN = 4;

/**
 * 画面の座標に固定するポップアップの左上の位置。ボタンの左下にそろえ、
 * 右端からはみ出すときは画面に収まるところまで左へ寄せる。
 */
export function anchoredPosition(
  anchor: { left: number; bottom: number },
  popupWidth: number,
  viewportWidth: number,
): { left: number; top: number } {
  const maxLeft = viewportWidth - popupWidth - EDGE_MARGIN;
  return { left: Math.max(EDGE_MARGIN, Math.min(anchor.left, maxLeft)), top: anchor.bottom };
}

/** 画面の座標に置くメニューの左上の位置。指定した点から、メニュー全体が画面に収まるところまで寄せる。 */
export function positionInside(
  at: { x: number; y: number },
  size: { width: number; height: number },
  viewport: { width: number; height: number },
): { x: number; y: number } {
  const fit = (value: number, length: number, limit: number) =>
    Math.max(EDGE_MARGIN, Math.min(value, limit - length - EDGE_MARGIN));
  return { x: fit(at.x, size.width, viewport.width), y: fit(at.y, size.height, viewport.height) };
}

/** 要素をいったん本来の位置へ戻して測り、画面からはみ出す分だけずらす。 */
function shiftInside(el: HTMLElement): void {
  el.style.translate = "none";
  const rect = el.getBoundingClientRect();
  const at = positionInside({ x: rect.left, y: rect.top }, rect, { width: window.innerWidth, height: window.innerHeight });
  el.style.translate = `${at.x - rect.left}px ${at.y - rect.top}px`;
}

const insideWatchers = new WeakMap<HTMLElement, () => void>();

/**
 * ボタンの下に開くポップアップを、画面の中に収める (`v-keep-inside`)。
 * 開いたとき、中身の増減で大きさが変わったとき、ウィンドウの大きさが変わったときに位置を合わせる。
 */
export const vKeepInside: ObjectDirective<HTMLElement> = {
  mounted(el) {
    const refit = () => shiftInside(el);
    const observer = new ResizeObserver(refit);
    observer.observe(el);
    window.addEventListener("resize", refit);
    insideWatchers.set(el, () => {
      observer.disconnect();
      window.removeEventListener("resize", refit);
    });
    refit();
  },
  unmounted(el) {
    insideWatchers.get(el)?.();
    insideWatchers.delete(el);
  },
};

export function usePopover(options: PopoverOptions = {}) {
  const open = ref(false);
  /** 開いたときに、すでに開いていたモーダルの数。 */
  let modalsBelow = 0;

  function close() {
    open.value = false;
  }

  function toggle() {
    open.value = !open.value;
  }

  function onWindowKeydown(ev: KeyboardEvent) {
    if (ev.key !== "Escape") return;
    // ポップアップの上に開いたメニューや確認が先に閉じる (EditorLayoutが最前面のモーダルを閉じる)
    if (openModalCount() > modalsBelow) return;
    // Escはポップアップを閉じるだけで消費する。バブリングまで流すと
    // EditorLayoutのwindowリスナ経由でキャンバスツールのEsc処理
    // (作画キャンセル/ツールリセット)まで同時に発火してしまう
    ev.preventDefault();
    ev.stopPropagation();
    close();
  }

  function removeListeners() {
    window.removeEventListener("keydown", onWindowKeydown, { capture: true });
    window.removeEventListener("resize", close);
  }

  watch(open, (isOpen) => {
    if (isOpen) {
      modalsBelow = openModalCount();
      if (options.closeOnResize) window.addEventListener("resize", close);
      window.addEventListener("keydown", onWindowKeydown, { capture: true });
      void options.onOpen?.();
    } else {
      removeListeners();
      options.onClose?.();
    }
  });

  // 開いたままアンマウントされてもリスナを残さない
  onScopeDispose(removeListeners);

  return { open, toggle, close };
}
