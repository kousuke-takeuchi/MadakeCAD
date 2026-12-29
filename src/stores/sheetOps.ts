// シートの操作 (デザイン: design/opendesign/screens/03-sheets.html、37-sheets-migration.html)。
// プロジェクトツリーと図面タブが共有する。編集はすべてコマンド1件 (元に戻す1回)。

import { defineStore } from "pinia";
import { isComposingKey } from "../composables/composingKey";
import { i18n } from "../i18n";
import { joinSentences } from "../i18n/sentences";
import type { Command, Sheet } from "../ipc";
import { useDocumentStore } from "./document";
import { useToastsStore } from "./toasts";
import { useUiStore } from "./ui";
import { useWireNumbersStore } from "./wireNumbers";

/** 操作を始めた場所。 */
export type SheetPlace = "tree" | "tab";

/** 行 (タブ) の中央の位置の並びから、ポインタの位置に挿入する場所 (0 = 先頭の前) を返す。 */
export function gapAt(middles: readonly number[], pointer: number): number {
  return middles.filter((m) => m < pointer).length;
}

/** 挿入する場所を、移動後の順番に直す。移動しないときはnull。 */
export function gapToIndex(from: number, gap: number): number | null {
  const index = gap > from ? gap - 1 : gap;
  return index === from ? null : index;
}

/** 名前の入力欄のキー操作。日本語入力の変換中のEnterとEscは、変換の操作として何もしない。 */
export function renameKey(ev: Pick<KeyboardEvent, "key" | "isComposing" | "keyCode">): "commit" | "cancel" | null {
  if (isComposingKey(ev)) return null;
  return ev.key === "Enter" ? "commit" : ev.key === "Escape" ? "cancel" : null;
}

/** シートの部品 (シンボルと盤の部品) と配線の数。同じ参照記号のコイルと接点は部品1個と数える。 */
export function sheetCounts(sheet: Sheet): { parts: number; wires: number } {
  const parts = new Set<string>();
  let wires = 0;
  for (const [id, e] of Object.entries(sheet.entities)) {
    if (e.kind === "symbol") parts.add(e.reference || id);
    else if (e.kind === "footprint") parts.add(id);
    else if (e.kind === "wire") wires += 1;
  }
  return { parts: parts.size, wires };
}

/** 複製で参照記号が変わった部品の数 (同じ参照記号のコイルと接点は1個)。 */
function renamedParts(source: Sheet, copy: Sheet): number {
  const used = new Set<string>();
  for (const e of Object.values(source.entities)) if (e.kind === "symbol") used.add(e.reference);
  const added = new Set<string>();
  for (const e of Object.values(copy.entities)) {
    if (e.kind === "symbol" && e.reference && !used.has(e.reference)) added.add(e.reference);
  }
  return added.size;
}

const t = (key: string, params: Record<string, unknown> = {}) => i18n.global.t(`sheetOps.${key}`, params);

function sheets(): Sheet[] {
  return useDocumentStore().project?.sheets ?? [];
}

/** コマンドを実行する。断られたときは、理由をトーストで伝えてnullを返す。 */
async function run(command: Command) {
  try {
    return await useDocumentStore().execute(command);
  } catch (e) {
    useToastsStore().push({ kind: "err", title: t("failed"), detail: String(e) });
    return null;
  }
}

export const useSheetOpsStore = defineStore("sheetOps", {
  state: () => ({
    /** `original`は入力を始めたときの名前。入力中にほかの利用側が名前を変えても、触っていなければ上書きしない。 */
    renaming: null as { id: string; where: SheetPlace; draft: string; original: string } | null,
    /** `order`はリボンの「シートの並べ替え」(上下の移動だけ)。 */
    menu: null as { id: string; where: SheetPlace | "order"; x: number; y: number } | null,
    /** ドラッグ中のシートと、挿入する場所。 */
    drag: null as { id: string; where: SheetPlace; gap: number } | null,
    deletingId: null as string | null,
  }),
  getters: {
    /** 入力中の名前を確定できない理由 (確定できるときは空)。 */
    renameError(state): string {
      if (!state.renaming) return "";
      const { id, draft, original } = state.renaming;
      const name = draft.trim();
      if (!name) return t("nameRequired");
      if (draft === original) return "";
      const others = sheets().filter((s) => s.id !== id);
      const own = sheets().find((s) => s.id === id)?.name.trim();
      return name !== own && others.some((s) => s.name.trim() === name) ? t("nameTaken") : "";
    },
    /** 削除の確認を出しているシート。 */
    deleting(state): Sheet | null {
      return sheets().find((s) => s.id === state.deletingId) ?? null;
    },
  },
  actions: {
    /** シートの並びが変わった (ほかの利用側の編集、元に戻す)。なくなったシートの操作と、位置の古いドラッグをやめる。 */
    sheetsChanged() {
      const gone = (id?: string | null) => !!id && !sheets().some((s) => s.id === id);
      this.drag = null;
      if (gone(this.renaming?.id)) this.renaming = null;
      if (gone(this.menu?.id)) this.menu = null;
      if (gone(this.deletingId)) this.deletingId = null;
    },
    openMenu(id: string, where: SheetPlace | "order", x: number, y: number) {
      this.menu = { id, where, x, y };
    },
    closeMenu() {
      this.menu = null;
    },
    startRename(id: string, where: SheetPlace) {
      const sheet = sheets().find((s) => s.id === id);
      if (!sheet) return;
      this.menu = null;
      // 表示中のシートは変えない (盤レイアウトのシートを開くと左ドックが切り替わり、入力欄が隠れる)
      this.renaming = { id, where, draft: sheet.name, original: sheet.name };
    },
    cancelRename() {
      this.renaming = null;
    },
    /** 名前を確定する。確定できないときは入力欄を開いたままfalseを返す。 */
    async commitRename(): Promise<boolean> {
      if (!this.renaming) return true;
      if (this.renameError) return false;
      const { id, draft, original } = this.renaming;
      this.renaming = null;
      if (draft === original) return true;
      const sheet = sheets().find((s) => s.id === id);
      const name = draft.trim();
      if (sheet && sheet.name !== name) await run({ type: "rename_sheet", sheet_id: id, name });
      return true;
    },
    /** 入力欄の外へ移った。確定できなければ元の名前に戻す。 */
    async blurRename() {
      if (!(await this.commitRename())) this.cancelRename();
    },
    async move(id: string, delta: -1 | 1) {
      this.menu = null;
      const index = sheets().findIndex((s) => s.id === id) + delta;
      if (index < 0 || index >= sheets().length) return;
      await run({ type: "move_sheet", sheet_id: id, index });
    },
    /** ドラッグを終えて、挿入する場所へ移動する。 */
    async drop() {
      const drag = this.drag;
      this.drag = null;
      if (!drag) return;
      const from = sheets().findIndex((s) => s.id === drag.id);
      const index = from < 0 ? null : gapToIndex(from, drag.gap);
      if (index !== null) await run({ type: "move_sheet", sheet_id: drag.id, index });
    },
    async duplicate(id: string) {
      this.menu = null;
      const source = sheets().find((s) => s.id === id);
      if (!source) return;
      const patch = await run({ type: "duplicate_sheet", sheet_id: id });
      const added = patch?.ops.find((op) => op.op === "sheet_added");
      if (added?.op !== "sheet_added") return;
      const copy = added.sheet;
      useDocumentStore().activeSheetId = copy.id;
      const parts = renamedParts(source, copy);
      const { wires } = sheetCounts(copy);
      const body = joinSentences([parts ? t("duplicatedRefs", { count: parts }) : "", wires ? t("duplicatedUnnumbered") : ""]);
      useToastsStore().push({
        kind: "ok",
        title: t("duplicatedTitle", { name: copy.name }),
        body: body || undefined,
        actions: wires ? [{ label: t("numberWires"), run: () => useWireNumbersStore().openFor(copy) }] : [],
      });
    },
    requestDelete(id: string) {
      this.menu = null;
      if (sheets().length <= 1) {
        useUiStore().log(t("lastSheet"), "warning");
        return;
      }
      this.deletingId = id;
    },
    cancelDelete() {
      this.deletingId = null;
    },
    async confirmDelete() {
      const id = this.deleting?.id;
      this.deletingId = null;
      if (id) await run({ type: "remove_sheet", sheet_id: id });
    },
  },
});
