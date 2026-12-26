// メッセージの一覧 (デザイン: design/opendesign/screens/27-log-list.html)。
// 操作の結果とトーストを1件ずつ保持する。ツールの操作の案内はここに入れない (`ui.hint`)。
// プロジェクトを切り替えても残し、アプリを終了すると残らない。

import { defineStore } from "pinia";
import { countSeverities, type Severity } from "./severity";

export interface Message {
  id: number;
  /** 記録した時刻 (epochミリ秒)。 */
  time: number;
  severity: Severity;
  text: string;
  /** 元のエラー文字列。画面の文には出さず、行のツールチップとコピーに含める。 */
  detail?: string;
}

/** 保持する件数の上限。超えた分は古いものから捨てる。 */
export const MESSAGE_LIMIT = 200;

/** 時、分、秒。 */
export function formatTime(time: number): string {
  const d = new Date(time);
  return [d.getHours(), d.getMinutes(), d.getSeconds()].map((n) => String(n).padStart(2, "0")).join(":");
}

/** クリップボードへ入れる文字列。1行に時刻、種類、内容をタブで区切る。 */
export function copyText(rows: readonly Message[], kindLabel: (severity: Severity) => string): string {
  return rows
    .map((m) => {
      const text = m.detail ? `${m.text} (${m.detail})` : m.text;
      return [formatTime(m.time), kindLabel(m.severity), text.replace(/[\t\r\n]+/g, " ")].join("\t");
    })
    .join("\n");
}

export const useMessagesStore = defineStore("messages", {
  state: () => ({
    /** 新しいものが末尾。 */
    items: [] as Message[],
    nextId: 1,
    /** 絞り込みで隠している重要度。 */
    hidden: new Set<Severity>(),
    selectedId: null as number | null,
    panelOpen: false,
    /** 一覧を最後に開いたあとに記録したエラーの数。 */
    unreadErrors: 0,
  }),
  getters: {
    counts: (state): Record<Severity, number> => countSeverities(state.items),
    /** 一覧に表示する行 (新しい順)。 */
    rows: (state): Message[] => state.items.filter((m) => !state.hidden.has(m.severity)).reverse(),
    /** 選択中の行 (隠れていれば無し)。 */
    selected(): Message | null {
      return this.rows.find((m) => m.id === this.selectedId) ?? null;
    },
  },
  actions: {
    add(text: string, severity: Severity = "info", detail?: string) {
      this.items.push({ id: this.nextId++, time: Date.now(), severity, text, detail });
      if (this.items.length > MESSAGE_LIMIT) this.items.shift();
      if (severity === "error" && !this.panelOpen) this.unreadErrors += 1;
    },
    open() {
      this.panelOpen = true;
      this.unreadErrors = 0;
    },
    close() {
      this.panelOpen = false;
    },
    toggle() {
      if (this.panelOpen) this.close();
      else this.open();
    },
    toggleSeverity(severity: Severity) {
      if (this.hidden.has(severity)) this.hidden.delete(severity);
      else this.hidden.add(severity);
      // 隠した行の選択は外す (表示し直したときに、選んだ覚えのない行がコピーされないように)
      if (!this.rows.some((m) => m.id === this.selectedId)) this.selectedId = null;
    },
    /** 行を選択する。選択中の行をもう一度選ぶと外す。 */
    select(id: number) {
      this.selectedId = this.selectedId === id ? null : id;
    },
    /** 一覧を空にする。ステータスバーの文も消すので、画面からは`ui.clearLog()`を呼ぶ。 */
    clear() {
      this.items = [];
      this.hidden = new Set();
      this.selectedId = null;
      this.unreadErrors = 0;
    },
  },
});
