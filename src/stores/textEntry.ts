// 作図領域の入力欄 (ネットラベルの名前と文字の内容)。置くときも、ダブルクリックで変更するときも使う。
// 確定するまで図面は変わらない。確定は add_entity か update_entity の1回 (元に戻す1回で戻る)。

import { defineStore } from "pinia";
import { toRaw } from "vue";
import { i18n } from "../i18n";
import type { Command, Entity, Point } from "../ipc";
import { useDocumentStore } from "./document";
import { useUiStore } from "./ui";

/** 新しく置く文字の高さ (mm)。画面02の値。 */
export const DEFAULT_TEXT_HEIGHT = 3.5;

export type TextEntryKind = "net_label" | "text";

export interface TextEntrySession {
  /** 入力欄を区別する番号 (古い入力欄の blur が新しい入力を確定しないように)。 */
  id: number;
  kind: TextEntryKind;
  sheetId: string;
  at: Point;
  /** 変更する要素。null なら新しく置く。 */
  entityId: string | null;
  /** 開いたときの内容。変えずに閉じたら、開いている間にほかの操作で変わった内容を上書きしない。 */
  original: string;
  /** 複数行の文字 (DXFから読み込んだものなど) か。改行を残すため、複数行の欄で入力する。 */
  multiline: boolean;
  /** 新しいネットラベルが配線にも端子にもつながらない位置か。 */
  dangling: boolean;
}

/** 図面へ書いている途中の確定 (ストアごと)。 */
const writing = new WeakMap<object, Promise<void>>();

export const useTextEntryStore = defineStore("textEntry", {
  state: () => ({
    session: null as TextEntrySession | null,
    value: "",
    /** 空のまま確定しようとしたときの案内。 */
    error: null as string | null,
    serial: 0,
  }),
  actions: {
    openNew(kind: TextEntryKind, sheetId: string, at: Point, dangling = false) {
      this.value = "";
      this.error = null;
      this.session = { id: ++this.serial, kind, sheetId, at: { x: at.x, y: at.y }, entityId: null, original: "", multiline: false, dangling };
    },
    openExisting(sheetId: string, entity: Extract<Entity, { kind: TextEntryKind }>) {
      this.value = entity.kind === "text" ? entity.text : entity.name;
      this.error = null;
      this.session = {
        id: ++this.serial, kind: entity.kind, sheetId, at: { ...entity.at }, entityId: entity.id,
        original: this.value, multiline: entity.kind === "text" && /[\r\n]/.test(this.value), dangling: false,
      };
    },
    cancel() {
      this.session = null;
      this.value = "";
      this.error = null;
    },
    /** Enter: 空白だけなら案内を出して入力を続け、それ以外は確定する。 */
    async confirm() {
      if (this.session && !this.value.trim()) {
        this.error = i18n.global.t(`placeTools.blank.${this.session.kind}`);
        return;
      }
      await this.commit();
    },
    /**
     * 入力中の内容を図面へ反映して閉じる。空白だけなら何も変えずに閉じる。
     * `id` を指定すると、その入力欄がまだ開いているときだけ反映する。
     */
    async commit(id?: number) {
      const session = this.session;
      if (!session || (id !== undefined && id !== session.id)) return;
      const raw = this.value;
      const value = session.kind === "net_label" ? raw.trim() : raw;
      this.cancel();
      if (!value.trim() || (session.entityId && raw === session.original)) return;
      const doc = useDocumentStore();
      // 前の編集が図面に反映されてから、そのときの図面を見て内容を決める
      const written = doc.inOrder(() => this.write(session, value));
      const store = toRaw(this) as object;
      writing.set(store, written);
      try {
        await written;
      } finally {
        if (writing.get(store) === written) writing.delete(store);
      }
    },
    /**
     * 入力中の内容があれば確定する。図面へ書いている途中の内容があれば (入力欄を離れて始まった
     * 確定も含む)、書き終わりを返す。なければnull。
     */
    settle(): Promise<void> | null {
      if (this.session) void this.commit();
      return writing.get(toRaw(this) as object) ?? null;
    },
    /** 入力した内容を図面へ書く。`inOrder`の中で呼ぶ。 */
    async write(session: TextEntrySession, value: string) {
      const doc = useDocumentStore();
      const sheet = doc.project?.sheets.find((s) => s.id === session.sheetId);
      const gone = () => useUiStore().log(i18n.global.t("placeTools.goneLog", { text: value }), "warning");
      if (!sheet) return gone();
      let command: Command;
      if (session.entityId) {
        const e = sheet.entities[session.entityId];
        // 入力中にほかの操作で削除された。入力した内容が消えたことを知らせる
        if (!e) return gone();
        if (e?.kind === "net_label" && e.name !== value) {
          command = { type: "update_entity", sheet_id: sheet.id, entity: { ...e, name: value } };
        } else if (e?.kind === "text" && e.text !== value) {
          command = { type: "update_entity", sheet_id: sheet.id, entity: { ...e, text: value } };
        } else return;
      } else {
        const id = crypto.randomUUID();
        const at = session.at;
        const entity: Entity =
          session.kind === "net_label"
            ? { kind: "net_label", id, at, name: value, rotation: 0, attrs: {} }
            : { kind: "text", id, at, text: value, height: DEFAULT_TEXT_HEIGHT, rotation: 0, anchor: "start", color: null, bold: false };
        command = { type: "add_entity", sheet_id: sheet.id, entity };
      }
      try {
        await doc.execute(command);
      } catch (e) {
        useUiStore().log(String(e), "error");
        return;
      }
      if (session.dangling) useUiStore().log(i18n.global.t("placeTools.danglingLog", { name: value }), "warning");
    },
  },
});
