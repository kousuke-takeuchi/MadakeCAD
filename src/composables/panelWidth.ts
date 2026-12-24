// 左ドックの幅と折りたたみ。右端のドラッグで幅を変え、状態はlocalStorageに残す。
import { onScopeDispose, ref, watch } from "vue";

export const PANEL_DEFAULT_WIDTH = 260;
export const PANEL_MIN_WIDTH = 200;
export const PANEL_MAX_WIDTH = 480;

export interface PanelState {
  width: number;
  collapsed: boolean;
}

type PanelStorage = Pick<Storage, "getItem" | "setItem">;

export function clampPanelWidth(width: number): number {
  if (!Number.isFinite(width)) return PANEL_DEFAULT_WIDTH;
  return Math.min(PANEL_MAX_WIDTH, Math.max(PANEL_MIN_WIDTH, Math.round(width)));
}

/** 保存が無い・壊れている・使えないときは既定値。 */
export function loadPanelState(key: string, storage: PanelStorage | undefined = globalThis.localStorage): PanelState {
  const fallback = { width: PANEL_DEFAULT_WIDTH, collapsed: false };
  try {
    const raw = storage?.getItem(key);
    if (!raw) return fallback;
    const saved = JSON.parse(raw) as Partial<PanelState> | null;
    return {
      width: typeof saved?.width === "number" ? clampPanelWidth(saved.width) : PANEL_DEFAULT_WIDTH,
      collapsed: saved?.collapsed === true,
    };
  } catch {
    return fallback;
  }
}

export function savePanelState(key: string, state: PanelState, storage: PanelStorage | undefined = globalThis.localStorage) {
  try {
    storage?.setItem(key, JSON.stringify(state));
  } catch {
    // 保存できなくても、この起動中の幅はそのまま使える
  }
}

/** `revealRequest` の値が変わるたびに、折りたたんだパネルを開く。 */
export function usePanelWidth(key: string, revealRequest: () => number) {
  const initial = loadPanelState(key);
  const width = ref(initial.width);
  const collapsed = ref(initial.collapsed);
  const save = () => savePanelState(key, { width: width.value, collapsed: collapsed.value });

  function setCollapsed(value: boolean) {
    if (collapsed.value === value) return;
    collapsed.value = value;
    save();
  }
  watch(revealRequest, () => setCollapsed(false));

  let stop: (() => void) | null = null;
  /** 右端のつまみを押したところから、ドラッグで幅を変える。 */
  function startResize(ev: PointerEvent) {
    if (ev.button !== 0) return;
    ev.preventDefault();
    stop?.();
    const startX = ev.clientX;
    const startWidth = width.value;
    const move = (e: PointerEvent) => {
      width.value = clampPanelWidth(startWidth + e.clientX - startX);
    };
    stop = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", end);
      stop = null;
    };
    const end = () => {
      stop?.();
      save();
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", end);
    window.addEventListener("pointercancel", end);
  }
  onScopeDispose(() => stop?.());

  return { width, collapsed, setCollapsed, startResize };
}
