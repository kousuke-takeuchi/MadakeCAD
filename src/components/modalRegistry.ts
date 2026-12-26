// 開いているモーダル (ダイアログ・エディタ) の台帳。
//
// ダイアログは自分の`<script setup>`で`useModal`を1回呼んで登録する。図面側のキー操作
// (Delete、⌘Z、⌘N/⌘O/⌘S、ツールのキー) はこの台帳だけを見て止めるので、ダイアログを足した人が
// `EditorLayout.vue`の一覧を直す必要は無い。登録を忘れたダイアログは`modalRegistry.test.ts`が見つける。

import { getCurrentScope, onScopeDispose, watch } from "vue";

export interface ModalOptions {
  /**
   * 開いたまま⌘Z/⇧⌘Zで図面を元に戻せるダイアログ (図面をその場で編集する端子台エディタ)。
   * 既定はfalse: 開いている間は図面の履歴を動かさない。
   */
  allowsHistory?: boolean;
}

interface ModalEntry {
  close: () => void;
  allowsHistory: boolean;
}

/** 開いているモーダル。開いた順 (末尾が最前面)。 */
const openModals: ModalEntry[] = [];

function remove(entry: ModalEntry) {
  const index = openModals.indexOf(entry);
  if (index >= 0) openModals.splice(index, 1);
}

/**
 * モーダルを台帳へ登録する (ダイアログのセットアップで1回呼ぶ)。
 * `isOpen`が真の間だけ「開いている」と数え、Escでは最前面のモーダルの`close`を呼ぶ。
 * `close`はダイアログの［×］と同じ処理を渡す (未保存の確認を出す、ポップオーバーを先に閉じる、など)。
 */
export function useModal(isOpen: () => boolean, close: () => void, options: ModalOptions = {}): void {
  const entry: ModalEntry = { close, allowsHistory: options.allowsHistory ?? false };
  watch(
    isOpen,
    (open) => {
      remove(entry);
      if (open) openModals.push(entry);
    },
    // 開いた直後のキー入力にも間に合うよう、状態が変わったその場で反映する
    { immediate: true, flush: "sync" },
  );
  if (getCurrentScope()) onScopeDispose(() => remove(entry));
}

/** モーダルが1つでも開いているか。 */
export function anyModalOpen(): boolean {
  return openModals.length > 0;
}

/** 開いているモーダルの数。 */
export function openModalCount(): number {
  return openModals.length;
}

/** 最前面のモーダルを閉じる (Esc)。開いているものが無ければfalse。 */
export function closeTopModal(): boolean {
  const top = openModals[openModals.length - 1];
  if (!top) return false;
  top.close();
  return true;
}

/** 最前面のモーダルが、開いたままの「元に戻す」「やり直し」を受け付けるか。 */
export function topModalAllowsHistory(): boolean {
  return openModals[openModals.length - 1]?.allowsHistory ?? false;
}

/** 台帳を空にする (テスト用)。 */
export function resetModals(): void {
  openModals.length = 0;
}
