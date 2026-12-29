// 「機能シートの下書き」ダイアログ (画面05) の状態。元の図は読むだけで変えない。
// 下書きは1回の編集で、照合は作ったシートだけを対象にする。

import { defineStore } from "pinia";
import { watch } from "vue";
import {
  addDevice,
  autoGroundNets,
  draftFindings,
  draftProblems,
  draftReason,
  MAX_COLUMNS,
  mismatchCount,
  movePick,
  removeDevice,
  type ColumnPick,
  type Columns,
} from "../components/draftSheet";
import { parseNets } from "../components/autoTools";
import { errorKindOf } from "../composables/errorText";
import { i18n } from "../i18n";
import { joinSentences } from "../i18n/sentences";
import { ipc, type DraftReply, type DraftSourceInfo } from "../ipc";
import { errorBody, shownReason, undoAction } from "./autoTools";
import { useDocumentStore } from "./document";
import { useToastsStore, type ToastAction } from "./toasts";
import { useVerificationStore } from "./verification";

const t = (key: string, params: Record<string, unknown> = {}) => i18n.global.t(`autoTools.${key}`, params);

/** 作ったシートが図面に現れるのを待つ上限 (ミリ秒)。 */
const SHEET_WAIT_MS = 5000;

/** 作ったシートが図面に現れるまで待つ。変更の通知は、作成の返事よりあとに届くことがある。 */
function sheetArrives(id: string): Promise<boolean> {
  const doc = useDocumentStore();
  const present = () => !!doc.project?.sheets.some((s) => s.id === id);
  if (present()) return Promise.resolve(true);
  return new Promise((resolve) => {
    const finish = (found: boolean) => {
      stop();
      clearTimeout(timer);
      resolve(found);
    };
    const stop = watch(present, (found) => found && finish(true), { flush: "sync" });
    const timer = setTimeout(() => finish(false), SHEET_WAIT_MS);
  });
}

/** 作成できなかった理由の文 (分からなければundefined)。 */
function failureBody(detail: string): string | undefined {
  const reason = draftReason(detail);
  if (reason) return t(`draftReason.${reason.key}`, reason.params);
  const kind = errorKindOf(detail);
  if (["notFound", "permission", "newerFormat"].includes(kind)) return t(`sourceError.${kind}`);
  return shownReason(detail);
}

export const useDraftSheetStore = defineStore("draftSheet", {
  state: () => ({
    open: false,
    running: false,
    sourcePath: "",
    source: null as DraftSourceInfo | null,
    loading: false,
    /** 元の図を読めなかった理由 (i18nの鍵)。 */
    sourceError: "",
    sourceDetail: "",
    name: "",
    paper: "A3" as "A3" | "A4",
    pitch: "5.0",
    powerText: "",
    groundText: "",
    search: "",
    /** 左の表で選んでいる機器。 */
    picked: null as string | null,
    columns: [[]] as Columns,
    pick: { column: 0, reference: null } as ColumnPick,
    check: true,
    /** 載せられない機器をクリックしたときの参照記号。 */
    refused: "",
    /** 載せられない理由の文 (i18nの鍵)。 */
    refusedKey: "refused" as "refused" | "refusedSeveral" | "refusedContact",
  }),
  getters: {
    /** 左の表 (どの列にも載せていない機器)。 */
    available(state): DraftSourceInfo["devices"] {
      const placed = new Set(state.columns.flat());
      const query = state.search.normalize("NFKC").trim().toLowerCase();
      return (state.source?.devices ?? []).filter((d) => !placed.has(d.reference) && d.reference.toLowerCase().includes(query));
    },
    problems(state): { key: string; nets?: string }[] {
      return draftProblems(state, state.source, useDocumentStore().project?.sheets.map((s) => s.name) ?? []);
    },
    canCreate(): boolean {
      return !this.running && !this.loading && !this.problems.length;
    },
    autoGround(state): string[] {
      return autoGroundNets(state.source?.marked_nets ?? [], state.powerText);
    },
    canAddColumn: (state) => state.columns.length < MAX_COLUMNS,
  },
  actions: {
    openDialog() {
      if (this.running) return;
      this.$reset();
      this.open = true;
    },
    close() {
      if (!this.running) this.open = false;
    },
    async load(path: string) {
      this.sourcePath = path;
      const target = path.trim();
      this.$patch({ source: null, loading: false, sourceError: "", sourceDetail: "", columns: [[]], picked: null, refused: "" });
      this.pick = { column: 0, reference: null };
      if (!target) return;
      this.loading = true;
      try {
        const source = await ipc.draftSource(target);
        if (this.sourcePath === path) this.source = source;
      } catch (e) {
        if (this.sourcePath !== path) return;
        const detail = errorBody(e);
        const kind = errorKindOf(detail);
        this.sourceError = ["notFound", "permission", "newerFormat"].includes(kind) ? kind : "invalid";
        this.sourceDetail = detail;
      } finally {
        if (this.sourcePath === path) this.loading = false;
      }
    },
    add() {
      const device = this.available.find((d) => d.reference === this.picked);
      if (!device?.placeable) return;
      this.columns = addDevice(this.columns, this.pick.column, device.reference);
      this.picked = null;
    },
    choose(reference: string) {
      const device = this.source?.devices.find((d) => d.reference === reference);
      if (!device) return;
      this.refused = device.placeable ? "" : reference;
      this.refusedKey = device.reason === "contact" ? "refusedContact" : device.pins > 0 ? "refusedSeveral" : "refused";
      this.picked = device.placeable ? reference : null;
    },
    remove() {
      this.columns = removeDevice(this.columns, this.pick);
      this.pick = { column: Math.min(this.pick.column, this.columns.length - 1), reference: null };
    },
    addColumn() {
      if (!this.canAddColumn) return;
      this.columns = [...this.columns, []];
      this.pick = { column: this.columns.length - 1, reference: null };
    },
    move(delta: number) {
      const moved = movePick(this.columns, this.pick, delta);
      this.columns = moved.columns;
      this.pick = moved.pick;
    },
    async create() {
      if (!this.canCreate || !this.source) return;
      const toasts = useToastsStore();
      const doc = useDocumentStore();
      const path = this.source.path;
      const name = this.name.trim();
      const ground = parseNets(this.groundText);
      this.running = true;
      let reply: DraftReply;
      try {
        reply = await ipc.draftFunctionSheet(path, {
          name,
          columns: this.columns.filter((c) => c.length),
          power_nets: parseNets(this.powerText),
          ...(ground.length ? { ground_nets: ground } : {}),
          paper: this.paper,
          pitch_mm: Number(this.pitch),
        });
      } catch (e) {
        toasts.push({ kind: "err", title: t("result.draftFailed"), body: failureBody(errorBody(e)), detail: errorBody(e) });
        return;
      } finally {
        this.running = false;
      }
      this.open = false;
      if (await sheetArrives(reply.sheet_id)) doc.activeSheetId = reply.sheet_id;
      await this.report(path, name, reply);
    },
    /** 作成の知らせ。照合する設定なら、結果も知らせる。 */
    async report(path: string, name: string, reply: DraftReply) {
      const toasts = useToastsStore();
      const doc = useDocumentStore();
      const notes = joinSentences([
        reply.labelled.length ? t("result.draftLabelled", { count: reply.labelled.length }) : "",
        reply.skipped_pins.length ? t("result.draftSkipped", { count: reply.skipped_pins.length }) : "",
      ]);
      const detail = reply.skipped_pins.map((p) => `${p.reference}:${p.pin}`).join(", ") || undefined;
      const created = { title: t("result.draftTitle", { name }), detail };
      const undo = undoAction(reply.revision);
      if (!this.check) {
        toasts.push({ kind: notes ? "warn" : "ok", ...created, body: notes || undefined, actions: undo });
        return;
      }
      try {
        const result = await ipc.checkDraftSheet(path, reply.sheet_id);
        if (result.check.ok) {
          const matched = t("result.draftMatched", { devices: result.units, nets: result.check.matched });
          toasts.push({ kind: notes ? "warn" : "ok", ...created, body: matched + notes, actions: undo });
          return;
        }
        toasts.push({ kind: "ok", ...created, body: notes || undefined });
        const show: ToastAction = {
          label: t("result.showFindings"),
          run: () => {
            const sheet = doc.project?.sheets.find((s) => s.id === reply.sheet_id);
            if (sheet) useVerificationStore().showFindings(draftFindings(result.check, sheet, (k, p) => i18n.global.t(k, p)));
          },
        };
        toasts.push({
          kind: "err",
          title: t("result.draftMismatch"),
          body: t("result.draftMismatchBody", { count: mismatchCount(result.check) }),
          actions: [show, ...undo],
        });
      } catch (e) {
        toasts.push({ kind: "warn", ...created, body: t("result.draftCheckFailed") + notes, actions: undo, detail: errorBody(e) });
      }
    },
  },
});
