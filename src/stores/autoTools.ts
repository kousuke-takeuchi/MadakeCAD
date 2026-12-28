// 配線の引き直しと部品の並べ直し (画面05) のダイアログの状態。
// 実行はバックエンドの1回の編集で、計算中に図面が変わったときはバックエンドが計画を作り直す。

import { defineStore } from "pinia";
import { arrangeOutcome, parseNets, parseWidth, rerouteOutcome, unknownNets, widthError, type Outcome } from "../components/autoTools";
import { isPanelSheet } from "../canvas/sheets";
import { i18n } from "../i18n";
import { ipc, type Sheet } from "../ipc";
import { useDocumentStore } from "./document";
import { useToastsStore, type ToastAction } from "./toasts";

export type RerouteTarget = "selected" | "sheet" | "nets";

const t = (key: string, params: Record<string, unknown> = {}) => i18n.global.t(`autoTools.${key}`, params);

const sheetById = (id: string): Sheet | null => useDocumentStore().project?.sheets.find((s) => s.id === id) ?? null;

/** 「元に戻す」の操作。後から図面が変わっていたら、ほかの編集を戻さないように何もしない。 */
export function undoAction(revision: number | undefined): ToastAction[] {
  if (revision === undefined) return [];
  return [
    {
      label: t("result.undo"),
      run: () => {
        const doc = useDocumentStore();
        if (doc.revision > revision) useToastsStore().push({ kind: "warn", title: t("result.undoSkipped") });
        else void doc.undo();
      },
    },
  ];
}

function push(outcome: Outcome, actions: ToastAction[], detail?: string) {
  useToastsStore().push({
    kind: outcome.kind,
    title: t(`result.${outcome.title}`),
    body: outcome.body.map((b) => t(`result.${b.key}`, { count: b.count, total: b.total })).join(""),
    actions,
    detail,
  });
}

/** エラーの文から、通信の前置きを除く。 */
export function errorBody(e: unknown): string {
  return String(e instanceof Error ? e.message : e).replace(/^Link API \d+: /, "");
}

function fail(title: string, sheetId: string, e: unknown, japanese: boolean) {
  const deleted = !sheetById(sheetId);
  const detail = errorBody(e);
  useToastsStore().push({
    kind: "err",
    title: t(`result.${title}`),
    body: deleted ? t("sheetDeleted") : japanese ? detail : undefined,
    detail,
  });
}

export const useAutoToolsStore = defineStore("autoTools", {
  state: () => ({
    open: null as "reroute" | "arrange" | null,
    sheetId: "",
    running: false,
    target: "sheet" as RerouteTarget,
    netsText: "",
    /** 対象のシートのネットの名前 (読み込み前はnullで、名前を確かめない)。 */
    sheetNets: null as string[] | null,
    width: "10",
  }),
  getters: {
    sheet(state): Sheet | null {
      return sheetById(state.sheetId);
    },
    /** 選んでいる配線。 */
    selectedWires(): string[] {
      const sheet = this.sheet;
      return [...useDocumentStore().selection].filter((id) => sheet?.entities[id]?.kind === "wire");
    },
    badNets(state): string[] {
      return state.target === "nets" && state.sheetNets ? unknownNets(parseNets(state.netsText), state.sheetNets) : [];
    },
    canReroute(): boolean {
      if (this.running || !this.sheet || isPanelSheet(this.sheet)) return false;
      if (this.target === "selected") return this.selectedWires.length > 0;
      if (this.target === "nets") return parseNets(this.netsText).length > 0 && this.badNets.length === 0;
      return true;
    },
    widthProblem(state): ReturnType<typeof widthError> {
      return widthError(state.width);
    },
    canArrange(): boolean {
      return !this.running && !!this.sheet && !isPanelSheet(this.sheet) && !this.widthProblem;
    },
  },
  actions: {
    openReroute() {
      const sheet = useDocumentStore().activeSheet;
      if (!sheet || isPanelSheet(sheet) || this.running) return;
      this.$patch({ open: "reroute", sheetId: sheet.id, target: "sheet", netsText: "", sheetNets: null });
      void this.loadNets();
    },
    async loadNets() {
      const id = this.sheetId;
      try {
        const nets = await ipc.getNetlist(id);
        if (this.sheetId === id) this.sheetNets = nets.map((n) => n.name);
      } catch {
        // 読めないときは名前を確かめない (引き直しの返事で、無いネットは変えない)
        this.sheetNets = null;
      }
    },
    openArrange() {
      const sheet = useDocumentStore().activeSheet;
      if (!sheet || isPanelSheet(sheet) || this.running) return;
      this.$patch({ open: "arrange", sheetId: sheet.id, width: "10" });
    },
    close() {
      if (!this.running) this.open = null;
    },
    async reroute() {
      if (!this.canReroute) return;
      const sheetId = this.sheetId;
      const nets = this.target === "nets" ? parseNets(this.netsText) : [];
      const wires = this.target === "selected" ? [...this.selectedWires] : [];
      this.running = true;
      try {
        const reply = await ipc.rerouteWires(sheetId, nets, wires);
        const left = [...reply.no_route_wires, ...reply.kept_wires];
        const select: ToastAction = {
          label: t("result.select"),
          run: () => {
            const doc = useDocumentStore();
            const sheet = sheetById(sheetId);
            if (!sheet) return;
            doc.activeSheetId = sheetId;
            doc.selection = new Set(left.filter((id) => id in sheet.entities));
          },
        };
        const detail = reply.unchanged.filter((u) => u.reason !== "not selected").map((u) => `${u.net}: ${u.reason}`).join("\n");
        push(rerouteOutcome(reply), [...(left.length ? [select] : []), ...undoAction(reply.revision)], detail || undefined);
        this.open = null;
      } catch (e) {
        fail("rerouteFailed", sheetId, e, false);
      } finally {
        this.running = false;
      }
    },
    async arrange() {
      if (!this.canArrange) return;
      const sheetId = this.sheetId;
      this.running = true;
      try {
        const reply = await ipc.arrangeSheet(sheetId, parseWidth(this.width));
        if (sheetById(sheetId)) useDocumentStore().activeSheetId = sheetId;
        push(arrangeOutcome(reply), undoAction(reply.revision));
        this.open = null;
      } catch (e) {
        // 並べ直しを断る理由は日本語の文なので、そのまま表示する
        fail("arrangeFailed", sheetId, e, true);
      } finally {
        this.running = false;
      }
    },
  },
});
