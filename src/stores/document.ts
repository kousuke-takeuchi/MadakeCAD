// ドキュメントミラーストア。
// 信頼できる唯一の情報源はRust側(madake-core)。ここはpatch(doc:patchイベント)だけを
// 適用するミラーで、モデルを直接書き換えるコードを置いてはならない。

import { deviceDescriptions } from "../canvas/panelMarks";
import { defineStore } from "pinia";
import { toRaw } from "vue";
import { useProjectFileStore } from "./projectFile";
import { useToastsStore } from "./toasts";
import { useWirePartTableStore } from "./wireParts";
import { useUiStore } from "./ui";
import { errorText } from "../composables/errorText";
import { i18n } from "../i18n";
import { resolveInstanceDef, resolveSymbolDef } from "../canvas/dynamicSymbol";
import {
  sheetCoilLocations,
  sheetContactMaps,
  sheetDeviceBlocks,
  type ContactMapRow,
  type DeviceBlock,
} from "../canvas/relayXref";
import { sheetDeviceXrefs, sheetXrefs } from "../canvas/xref";
import { jumperMarks, type JumperMark } from "../canvas/jumperMarks";
import { mateLinks, type MateLink } from "../canvas/mate";
import {
  DEFAULT_FRAME_TEMPLATE,
  DEFAULT_FRAME_TEMPLATE_ID,
  bindContextForProject,
  bindContextForSheet,
  type BindContext,
  type FrameTemplate,
} from "../canvas/frameTemplate";
import {
  ipc,
  type Command,
  type FrameTemplateList,
  type Patch,
  type Project,
  type Sheet,
  type SymbolDef,
  type SymbolInstance,
} from "../ipc";

/** 表示中のシートに自動で添える注記 (`renderSheet`へ渡すものと、クリック判定が引くもの)。 */
export interface SheetAnnotations {
  /** ネットラベルのid → シート間XRefテキスト。 */
  xrefs: Map<string, string>;
  /** コイル⇔接点クロスリファレンス (M4 §4) と実機ブロック (G7)。 */
  relay: {
    contactMaps: Map<string, ContactMapRow[]>;
    coilLocations: Map<string, string>;
    deviceBlocks: Map<string, DeviceBlock>;
  };
  /** シンボルのid → デバイス単位シート間XRefテキスト (G13)。 */
  deviceXrefs: Map<string, string>;
  /** 端子台の離れた端子・別のシンボルの端子のジャンパの図形。 */
  jumperMarks: JumperMark[];
  /** このシート上で図面に破線を描くべき嵌合コネクタ対 (G14)。 */
  mateLinks: MateLink[];
  /** 参照記号 → 回路図の説明 (盤の銘板の1行目、M4 §8)。 */
  deviceDescriptions: Map<string, string>;
}

/** 編集を1つずつ順に流すための列 (ストアごと)。 */
const editQueues = new WeakMap<object, Promise<void>>();

interface DocumentState {
  project: Project | null;
  revision: number;
  canUndo: boolean;
  canRedo: boolean;
  symbols: SymbolDef[];
  /** 使える図枠テンプレート (同梱+ユーザー)。描画はこの中からプロジェクトのidを引く。 */
  frameTemplates: FrameTemplate[];
  /** 現在表示中のシートid。 */
  activeSheetId: string | null;
  /** 選択中エンティティid集合。 */
  selection: Set<string>;
  /** 図面全体の読み直しが走っているか (重ねて走らせない)。 */
  resyncing: boolean;
  /** 読み直しの途中で、また読み直しが必要になった。 */
  resyncAgain: boolean;
}

/** 履歴の状態を問い合わせた回数 (最後の問い合わせを見分ける)。 */
let historyRequests = 0;

/**
 * 問い合わせ中のundo/redoの可否を捨てる。自分の編集や読み込みで可否を直接決めた直後に、
 * それより前に出した問い合わせの古い答えが上書きしないようにする。
 */
export function dropPendingHistory() {
  historyRequests++;
}

export const useDocumentStore = defineStore("document", {
  state: (): DocumentState => ({
    project: null,
    revision: 0,
    canUndo: false,
    canRedo: false,
    symbols: [],
    frameTemplates: [],
    activeSheetId: null,
    selection: new Set(),
    resyncing: false,
    resyncAgain: false,
  }),

  getters: {
    /** 静的ライブラリのid→定義Map。 */
    symbolDefs(state): Map<string, SymbolDef> {
      return new Map(state.symbols.map((d) => [d.id, d]));
    },
    /** symbol_id→定義。静的ライブラリ優先、動的ID(terminal_block_{n}p等)にフォールバック。 */
    resolveSymbol(): (id: string) => SymbolDef | undefined {
      return (id) => resolveSymbolDef(id, this.symbolDefs);
    },
    /**
     * 配置済みシンボル→定義。ブロック(symbol_id="block")は形がインスタンスの属性で
     * 決まるので、symbol_idだけで引く`resolveSymbol`ではなくこちらを使う。
     */
    resolveInstance(): (inst: SymbolInstance) => SymbolDef | undefined {
      return (inst) => resolveInstanceDef(inst, this.symbolDefs);
    },
    activeSheet(state) {
      return (
        state.project?.sheets.find((s) => s.id === state.activeSheetId) ??
        state.project?.sheets[0] ??
        null
      );
    },

    /**
     * いま図面を描いている図枠テンプレート (M4 §9)。
     * 未指定・知らないidは同梱の`jis-a3`へ落とす(他所で作った図面も必ず開ける)。
     */
    frameTemplate(state): FrameTemplate {
      const byId = (id: string) => state.frameTemplates.find((t) => t.id === id);
      // シート自身の図枠 > プロジェクトの図枠 (madake-core frame_template::for_sheet と同じ)
      const sheet =
        state.project?.sheets.find((s) => s.id === state.activeSheetId) ?? state.project?.sheets[0];
      return (
        byId(sheet?.frame_template || state.project?.frame_template || "") ??
        byId(DEFAULT_FRAME_TEMPLATE_ID) ??
        DEFAULT_FRAME_TEMPLATE
      );
    },

    /** シートの表題欄バインドをプロジェクト文脈で解決する (シート番号・総数が入る)。 */
    bindContextFor(state) {
      return (sheet: Sheet): BindContext =>
        state.project ? bindContextForProject(state.project, sheet) : bindContextForSheet(sheet);
    },

    /**
     * 表示中のシートに自動で添える注記 (シート間XRef・コイル⇔接点クロスリファレンス・
     * 実機ブロック・デバイス単位XRef)。`renderSheet`の`xrefs`/`relay`/`deviceXrefs`と、
     * クリック判定 (実機ブロックの外形) が引く。
     *
     * どれもプロジェクト全体を走査するので、**ドキュメントが変わったときだけ**計算し直す:
     * pinia の getter はキャッシュされ、patch を当てて`project`が変わったときにだけ
     * 無効化される (描画フレームごとに計算し直さない)。
     */
    sheetAnnotations(state): SheetAnnotations | null {
      const sheet = this.activeSheet;
      const project = state.project;
      if (!sheet) return null;
      return {
        xrefs: sheetXrefs(project, sheet.id),
        relay: {
          contactMaps: sheetContactMaps(project, sheet.id),
          coilLocations: sheetCoilLocations(project, sheet.id),
          deviceBlocks: sheetDeviceBlocks(project, sheet.id),
        },
        deviceXrefs: sheetDeviceXrefs(project, sheet.id),
        jumperMarks: jumperMarks(project, sheet.id, this.resolveInstance),
        mateLinks: project ? mateLinks(project, this.symbolDefs).filter((l) => l.sheetId === sheet.id) : [],
        deviceDescriptions: sheet.kind === "panel" ? deviceDescriptions(project) : new Map(),
      };
    },

    /**
     * 表示中のシートをキャンバスへ描くときの図枠指定 (`renderSheet`の`frame`/`bind`)。
     * シートが無ければnull。
     */
    frameOptions(): { frame: FrameTemplate; bind: BindContext } | null {
      const sheet = this.activeSheet;
      return sheet ? { frame: this.frameTemplate, bind: this.bindContextFor(sheet) } : null;
    },
  },

  actions: {
    /** 起動時に全状態を取得し、patch購読を開始する。 */
    async bootstrap() {
      const [snapshot, symbols] = await Promise.all([ipc.getProject(), ipc.listSymbols()]);
      this.project = snapshot.project;
      this.revision = snapshot.revision;
      this.canUndo = snapshot.can_undo;
      this.canRedo = snapshot.can_redo;
      this.symbols = symbols;
      this.activeSheetId = snapshot.project.sheets[0]?.id ?? null;
      await this.loadFrameTemplates();
      await ipc.onPatch((patch) => {
        // 自分の編集は戻り値で適用済みなので、ここで新しく当たるのは他所 (AI・外部ツール) の編集
        if (!this.applyPatch(patch)) return;
        void this.refreshHistory();
        // 画面の「開く」「新規」は戻り値で適用したあと自分で保存先を決める (通知が先に届いた
        // 場合も、そのあとで決め直す)。ここで新しく当たった入れ替えは外からのもの
        if (patch.ops.some((op) => op.op === "project_replaced")) {
          useProjectFileStore().replacedFromOutside(patch.revision);
          // 前のプロジェクトの表の下書きは、新しいプロジェクトには当てはまらない
          useWirePartTableStore().cancel();
        }
      });
    },

    /**
     * 部品挿入に並ぶシンボルの一覧を読み直す (同梱+ユーザーの`~/MadakeCAD/symbols`)。
     * シンボルエディタでユーザーシンボルを保存したあとに呼ぶと、保存した記号が
     * 「ユーザー」カテゴリへ現れ、すでに配置済みの部品も新しい定義で描き直される。
     */
    async reloadSymbols(): Promise<SymbolDef[]> {
      try {
        this.symbols = await ipc.listSymbols();
      } catch (e) {
        // 一覧が読めなくても図面は開いたままにする (次の保存でまた試す)。読めなかったことは伝える
        useToastsStore().push({
          kind: "err",
          title: i18n.global.t("toast.symbolsLoadFailed"),
          body: errorText(e, "read"),
          detail: String(e),
        });
      }
      return this.symbols;
    },

    /**
     * 図枠テンプレートの一覧を読み込む (起動時と、ユーザーが図枠JSONを足したあと)。
     * 読めなくても図面は開ける: 一覧が空なら同梱のjis-a3で描く。
     */
    async loadFrameTemplates(): Promise<FrameTemplateList> {
      try {
        const list = await ipc.listFrameTemplates();
        this.frameTemplates = list.templates;
        return list;
      } catch (e) {
        this.frameTemplates = [];
        // 図面は同梱の図枠で描けるので警告にとどめる
        useToastsStore().push({
          kind: "warn",
          title: i18n.global.t("toast.frameTemplatesLoadFailed"),
          body: `${errorText(e, "read")} ${i18n.global.t("toast.frameTemplatesFallback")}`,
          detail: String(e),
        });
        return { templates: [], issues: [] };
      }
    },

    /**
     * Rustからのpatchをミラーに適用する。適用したらtrue、適用済み(重複)で捨てたらfalse。
     *
     * エンジンのrevisionは編集ごとに1ずつ増える。番号が飛んで届いたら途中のpatchを
     * 取りこぼしているので、届いた分は当てたうえで図面全体を読み直す (`resync`)。
     */
    applyPatch(patch: Patch): boolean {
      // 同一patchがinvoke戻り値とdoc:patchイベントの両方から届くため、適用済み(以下)のrevisionは捨てる
      if (patch.revision <= this.revision) return false;
      // 図面を丸ごと差し替えるpatchは全状態を持つので、番号が飛んでいても取りこぼしは無い
      const replaces = patch.ops.some((op) => op.op === "project_replaced");
      const gap = patch.revision > this.revision + 1 && !replaces;
      for (const op of patch.ops) {
        switch (op.op) {
          case "project_replaced":
            this.project = op.project;
            this.activeSheetId = op.project.sheets[0]?.id ?? null;
            this.selection = new Set();
            break;
          case "sheet_added":
            this.project?.sheets.splice(op.index, 0, op.sheet);
            break;
          case "sheet_removed": {
            if (!this.project) break;
            this.project.sheets = this.project.sheets.filter((s) => s.id !== op.sheet_id);
            if (this.activeSheetId === op.sheet_id) {
              this.activeSheetId = this.project.sheets[0]?.id ?? null;
            }
            break;
          }
          case "sheet_moved": {
            const sheets = this.project?.sheets;
            const from = sheets?.findIndex((s) => s.id === op.sheet_id) ?? -1;
            if (sheets && from >= 0) sheets.splice(op.index, 0, ...sheets.splice(from, 1));
            break;
          }
          case "sheet_meta_updated": {
            const sheet = this.project?.sheets.find((s) => s.id === op.sheet.id);
            if (sheet) {
              // 未設定へ戻った項目 (配線の太さなど) はパッチに現れないので、パッチに無いキーは消す
              const target = sheet as unknown as Record<string, unknown>;
              for (const key of Object.keys(target)) {
                if (key !== "entities" && !(key in op.sheet)) delete target[key];
              }
              Object.assign(sheet, { ...op.sheet, entities: sheet.entities });
            }
            break;
          }
          case "entity_upserted": {
            const sheet = this.project?.sheets.find((s) => s.id === op.sheet_id);
            if (sheet) sheet.entities[op.entity.id] = op.entity;
            break;
          }
          case "entity_removed": {
            const sheet = this.project?.sheets.find((s) => s.id === op.sheet_id);
            if (sheet) {
              delete sheet.entities[op.id];
              this.selection.delete(op.id);
            }
            break;
          }
          case "wire_number_upserted":
            if (this.project) (this.project.wire_numbers ??= {})[op.number.id] = op.number;
            break;
          case "wire_number_removed":
            delete this.project?.wire_numbers?.[op.id];
            break;
          case "wire_numbering_changed":
            if (this.project) this.project.wire_numbering = op.rule;
            break;
          case "wire_parts_replaced":
            if (this.project) this.project.wire_parts = op.wire_parts;
            break;
          case "plc_assignments_replaced":
            if (this.project) this.project.plc_assignments = op.assignments;
            break;
          case "frame_template_changed":
            if (this.project) this.project.frame_template = op.frame_template;
            break;
          case "text_font_changed":
            if (this.project) this.project.text_font = op.text_font;
            break;
          case "plc_sheet_options_changed":
            if (this.project) this.project.plc_generate = op.options;
            break;
          case "sim_cases_replaced":
            if (this.project) this.project.sim_cases = op.cases;
            break;
          case "project_meta_changed":
            if (this.project) {
              this.project.name = op.name;
              this.project.no = op.no;
            }
            break;
          case "connection_data_replaced":
            if (this.project) {
              if (op.entries.length) this.project.connection_data = op.entries;
              else delete this.project.connection_data;
            }
            break;
          case "net_sequences_replaced":
            if (this.project) {
              if (op.sequences.length) this.project.net_sequences = op.sequences;
              else delete this.project.net_sequences;
            }
            break;
          case "termination_rules_replaced":
            if (this.project) {
              if (op.rules.length) this.project.termination_rules = op.rules;
              else delete this.project.termination_rules;
            }
            break;
          case "mech_links_replaced":
            if (this.project) this.project.mech_links = op.mech_links;
            break;
          case "electrical_settings_changed":
            if (this.project) this.project.electrical = op.settings;
            break;
          case "device_upserted":
            if (this.project) (this.project.devices ??= {})[op.device.id] = op.device;
            break;
          case "tag_settings_changed":
            if (this.project) {
              this.project.tag_style = op.tag_style;
              this.project.prefix_set = op.prefix_set;
            }
            break;
          case "device_removed":
            delete this.project?.devices?.[op.id];
            break;
        }
      }
      this.revision = patch.revision;
      if (gap) void this.resync();
      return true;
    },

    /**
     * 図面全体を読み直してミラーを合わせ直す (patchを取りこぼしたとき)。
     * 表示中のシートは残っていればそのまま、消えた要素は選択から外す。
     * 読めなかったときは今の状態のまま続ける (次のpatchでまた試す)。
     */
    async resync() {
      // 読み直しの途中でまた取りこぼしたら、終わったあとにもう一度読む
      if (this.resyncing) {
        this.resyncAgain = true;
        return;
      }
      this.resyncing = true;
      try {
        for (let attempt = 0; attempt < 5; attempt++) {
          this.resyncAgain = false;
          const snapshot = await ipc.getProject();
          if (!snapshot?.project) break;
          // 読んでいる間に先の版のpatchが当たっていたら、この写しは古い。読み直す
          if (snapshot.revision < this.revision) continue;
          this.project = snapshot.project;
          this.revision = snapshot.revision;
          dropPendingHistory();
          this.canUndo = snapshot.can_undo;
          this.canRedo = snapshot.can_redo;
          const sheet =
            snapshot.project.sheets.find((s) => s.id === this.activeSheetId) ?? snapshot.project.sheets[0];
          this.activeSheetId = sheet?.id ?? null;
          this.selection = new Set([...this.selection].filter((id) => !!sheet && id in sheet.entities));
          if (!this.resyncAgain) break;
        }
      } catch {
        // 読めなくても図面は開いたままにする
      } finally {
        this.resyncing = false;
      }
    },

    /**
     * 「元に戻す」「やり直し」の可否を図面の側の履歴から受け取る。
     * AIや外部ツールの編集はpatchだけが届くので、こちらで数えていると可否がずれる。
     */
    async refreshHistory() {
      const request = ++historyRequests;
      try {
        const state = await ipc.historyState();
        // 続けて問い合わせたときは、最後の問い合わせの答えだけを使う (古い答えが後から届いても戻さない)
        if (!state || request !== historyRequests) return;
        this.canUndo = state.can_undo;
        this.canRedo = state.can_redo;
      } catch {
        // 取れなければ今の表示のまま
      }
    },

    /**
     * 前の編集が図面に反映されてから`edit`を始める。図面を見て内容を決める編集 (追従する配線、接続点、
     * 参照記号) と元に戻す操作を、操作した順に1つずつ流す。`edit`の中からもう一度呼ばないこと (終わらなくなる)。
     * 失敗しても、次の編集は始まる。
     */
    inOrder<T>(edit: () => Promise<T>): Promise<T> {
      const store = toRaw(this) as object;
      const step = (editQueues.get(store) ?? Promise.resolve()).then(edit);
      editQueues.set(
        store,
        step.then(
          () => undefined,
          () => undefined,
        ),
      );
      return step;
    },

    /**
     * コマンドを実行する。patchは戻り値で即時適用(イベントは重複適用されない)。
     * 呼び出し側が結果 (変更されたエンティティ) を要約できるよう、適用したpatchを返す。
     */
    async execute(command: Command): Promise<Patch> {
      const patch = await ipc.executeCommand(command);
      this.applyEdit(patch);
      return patch;
    },

    /**
     * 自分が起こした編集のpatchをミラーへ適用し、undo/redoの可否も更新する。
     * `execute()`を通さない専用の編集入口(テンプレート適用など)もここを通す。
     */
    applyEdit(patch: Patch) {
      this.applyPatch(patch);
      dropPendingHistory();
      this.canUndo = true;
      this.canRedo = false;
    },

    /**
     * 複数のコマンドを1回の編集として実行する (元に戻す1回で全体が戻る)。
     * 空の配列は何も送らずnullを返す。
     */
    async executeBatch(commands: Command[]): Promise<Patch | null> {
      if (commands.length === 0) return null;
      const patch = await ipc.executeBatch(commands);
      this.applyEdit(patch);
      return patch;
    },

    /**
     * 直前の編集を元に戻す。失敗したらトーストで伝え、例外は投げない (キー操作とボタンの
     * どちらの呼び出し元も、続けて描き直すだけでよい)。
     */
    async undo() {
      await this.inOrder(() => this.stepHistory(() => ipc.undo(), "toast.undoFailed"));
    },

    /** 元に戻した編集をやり直す。失敗したときの扱いは`undo`と同じ。 */
    async redo() {
      await this.inOrder(() => this.stepHistory(() => ipc.redo(), "toast.redoFailed"));
    },

    /** 履歴を1段動かす。失敗しても可否は読み直す (それより前の編集が戻せなくなることがある)。 */
    async stepHistory(step: () => Promise<Patch | null>, failedTitle: string) {
      try {
        const patch = await step();
        if (patch) this.applyPatch(patch);
      } catch (e) {
        // 元の理由は記録に残し、利用者には失敗したことと図面への影響を伝える
        useUiStore().log(String(e));
        useToastsStore().push({ kind: "err", title: i18n.global.t(failedTitle), body: errorText(e, "read") });
      }
      await this.refreshHistory();
    },
  },
});
