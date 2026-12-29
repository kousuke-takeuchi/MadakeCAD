// DC動作点シミュレーション結果ストア (spec §3.6)。
// 条件は計算ケース (プロジェクトの sim_cases) に保存する。編集は Command (set_sim_case / remove_sim_case) を通す。
// 「通常」(caseId = null) は条件の無い基本の状態で、保存しない。

import { distinctView, shownReference } from "../canvas/deviceTag";
import { pinTerminals } from "../canvas/deviceTerminals";
import { defineStore } from "pinia";
import { ipc, type EntityLoad, type Point, type SimCase, type SimFault, type SimFinding, type SimOpResult, type VoltageDrops } from "../ipc";
import { addPath, buildOverlay, type OverlayItem } from "../canvas/simOverlay";
import { isPanelSheet } from "../canvas/sheets";
import { faultPoints } from "../canvas/simCaseView";
import { parseSimCondition } from "./simConditions";
import { inRustLanguage } from "../composables/rustLanguage";
import { countClasses, type FindingClass } from "./severity";
import { useDocumentStore } from "./document";
import { i18n } from "../i18n";

/** 新しいケースの名前: 空いている一番小さい番号の「ケース N」。 */
export function nextCaseName(cases: SimCase[], base: string = i18n.global.t("simulation.caseBase")): string {
  const names = new Set(cases.map((c) => c.name.trim()));
  for (let n = 1; ; n += 1) {
    if (!names.has(`${base} ${n}`)) return `${base} ${n}`;
  }
}

/** 一覧の切り替え: 定格の確認、電圧降下、計算していない部品。 */
export type SimTab = "ratings" | "drops" | "skipped";

/** 条件のチップ1つ (文字は画面が言語に合わせて作る)。 */
export interface SimConditionChip {
  key: string;
  /** 置き換えは「参照記号.属性=値」、操作と開路は参照記号。故障では空。 */
  label: string;
  kind: "set" | "operate" | "open_switch" | "short" | "open";
  /** 故障の対象が電線か。 */
  wire?: boolean;
  /** ピンの短絡の参照記号とピン番号。 */
  reference?: string;
  pin?: string;
  /** 対象の電線・部品・参照記号がどのシートにも無い。 */
  missing: boolean;
}

const sameFault = (a: SimFault, b: SimFault) => JSON.stringify(a) === JSON.stringify(b);

/** 計算できる電源がない結果か (理由の一覧だけを表示する)。 */
export function hasNoSource(result: SimOpResult | null): boolean {
  return result?.status?.state === "not_run" && result.status.cause === "no_source" && !result.ac;
}

/** ケースの編集の順番待ち (1つずつ保存する)。 */
let editQueue: Promise<unknown> = Promise.resolve();

export const useSimulationStore = defineStore("simulation", {
  state: () => ({
    result: null as SimOpResult | null,
    error: null as string | null,
    panelOpen: false,
    running: false,
    /** 最後に始めた計算の番号。それより前に始めた計算の答えは使わない。 */
    runNo: 0,
    /** 開路扱いにするスイッチ/接点の参照記号 (what-if、ケースとは別に足す)。 */
    openSwitches: [] as string[],
    /** 選んでいる計算ケースの id (null = 通常)。 */
    caseId: null as string | null,
    /** 最後に計算したシート (定格超過の行から部品へ移るときに使う)。null = 未計算。 */
    sheetId: null as string | null,
    /** 結果を計算したときの文書の revision (今と違えば結果は古い)。 */
    resultRevision: null as number | null,
    /** 結果を計算した時刻。 */
    ranAt: null as Date | null,
    /** 結果を図面に重ねて表示するか。 */
    showOnDrawing: true,
    /** 整えバリアントのシートだけを計算したときの、そのシート。null = プロジェクト全体。 */
    calcSheet: null as string | null,
    /** 一覧に表示するシート。null = プロジェクト全体。計算の範囲は変えない。 */
    viewSheet: null as string | null,
    /** 表示している一覧。 */
    tab: "ratings" as SimTab,
    /** 負荷ごとの電圧降下 (null = まだ受け取っていない)。 */
    drops: null as VoltageDrops | null,
    dropsError: null as string | null,
    /** 最後に始めた電圧降下の問い合わせの番号。それより前の答えは使わない。 */
    dropsNo: 0,
    /** 「電圧降下」で内訳を開いた負荷。 */
    dropLoad: null as string | null,
    /** 新しいケースの名前の先頭。nullなら表示言語の言葉。 */
    caseNameBase: null as string | null,
  }),
  getters: {
    /** プロジェクトの計算ケース。 */
    cases(): SimCase[] {
      return useDocumentStore().project?.sim_cases ?? [];
    },
    /** 選んでいるケース。消えていれば (undo など) null = 通常。 */
    selectedCase(state): SimCase | null {
      if (!state.caseId) return null;
      return this.cases.find((c) => c.id === state.caseId) ?? null;
    },
    /** 計算の後で図面が変わったか。 */
    stale(state): boolean {
      // 結果のrevisionは計算した側の番号。画面の図面は変更の通知が遅れて届くことがあるので、結果より先へ進んだときだけ古い
      return state.result !== null && state.resultRevision !== null && useDocumentStore().revision > state.resultRevision;
    },
    /** 図面に重ねる表示。パネルが閉じている・切ってある・結果が無い・別のシートなら null。 */
    overlay(state): { items: Map<string, OverlayItem>; stale: boolean; faults: { kind: "short" | "open"; at: Point }[] } | null {
      const doc = useDocumentStore();
      const sheet = doc.activeSheet;
      if (!state.panelOpen || !state.showOnDrawing || !state.result || !sheet || sheet.id !== doc.activeSheetId) return null;
      // プロジェクト全体の結果は、どの回路図にも重ねる。バリアントの結果は、そのシートにだけ
      const shown = state.calcSheet === null ? !isPanelSheet(sheet) && !sheet.variant_of : state.calcSheet === sheet.id;
      if (!shown) return null;
      const items = buildOverlay(state.result, sheet);
      const load = state.tab === "drops" ? state.drops?.loads.find((l) => l.entity_id === state.dropLoad) : undefined;
      if (load?.sections) addPath(items, load.sections.flatMap((s) => s.wire_ids), sheet);
      return {
        items,
        stale: this.stale,
        faults: faultPoints(this.selectedCase, sheet, doc.resolveInstance),
      };
    },
    /** エンティティ id から負荷を引く (無ければ null)。 */
    loadOf(state): (id: string) => EntityLoad | null {
      const byId = new Map((state.result?.loads ?? []).map((l) => [l.entity_id, l]));
      return (id: string) => byId.get(id) ?? null;
    },
    /** 電流の値が無い負荷か (計算上の電流はほぼ0だが、0 A とは見せない)。 */
    currentUnknown(state): (id: string) => boolean {
      const ids = new Set((state.result?.devices ?? []).filter((d) => d.unjudged === "no_current").map((d) => d.entity_id));
      return (id: string) => ids.has(id);
    },
    /** 図面で選んだ物のうち、最初に負荷のある物の値。 */
    selectedLoad(): EntityLoad | null {
      for (const id of useDocumentStore().selection) {
        const l = this.loadOf(id);
        if (l) return l;
      }
      return null;
    },
    /** 定格超過 (結果に無ければ空)。 */
    findings(state): SimFinding[] {
      return state.result?.findings ?? [];
    },
    /** 定格超過の重さ (と未評価) ごとの件数。知らない重さは「情報」に数える。 */
    counts(): Record<FindingClass, number> {
      return countClasses(this.findings);
    },
    /** 選んでいるケースの条件のチップ (置き換え → 操作 → 開路 → 故障の順)。 */
    conditions(): SimConditionChip[] {
      const c = this.selectedCase;
      if (!c) return [];
      const doc = useDocumentStore();
      // 故障の対象はどれか1枚のシートにある。どのシートにも無いときだけ「見つからない」
      const entityOf = (id: string) => {
        for (const sh of doc.project?.sheets ?? []) {
          const e = sh.entities[id];
          if (e) return e;
        }
        return undefined;
      };
      const out: SimConditionChip[] = [];
      for (const [reference, attrs] of Object.entries(c.overrides)) {
        for (const [attr, value] of Object.entries(attrs)) {
          out.push({ key: `set:${reference}.${attr}`, label: `${reference}.${attr}=${value}`, kind: "set", missing: false });
        }
      }
      const references = new Set<string>();
      for (const sh of (doc.project && distinctView(doc.project))?.sheets ?? []) {
        for (const e of Object.values(sh.entities ?? {})) {
          if (e.kind === "symbol" && e.reference) references.add(e.reference);
        }
      }
      for (const r of c.operated ?? []) {
        out.push({ key: `operate:${r}`, label: r, kind: "operate", missing: !references.has(r) });
      }
      for (const r of c.open_switches) {
        out.push({ key: `switch:${r}`, label: r, kind: "open_switch", missing: !references.has(r) });
      }
      c.faults.forEach((f, i) => {
        if (f.kind === "open") {
          out.push({ key: `open:${i}`, label: "", kind: "open", wire: true, missing: !entityOf(f.wire_id) });
        } else if ("wire_id" in f.target) {
          out.push({ key: `short:${i}`, label: "", kind: "short", wire: true, missing: !entityOf(f.target.wire_id) });
        } else {
          const e = entityOf(f.target.entity_id);
          const reference = e && e.kind === "symbol" ? shownReference(doc.project, e) || e.symbol_id : "";
          // 図面に印字した端子番号で示す
          const pin = (e?.kind === "symbol" && pinTerminals(doc.project?.devices, e)?.[f.target.pin]) || f.target.pin;
          out.push({ key: `short:${i}`, label: "", kind: "short", wire: false, reference, pin, missing: !e });
        }
      });
      return out;
    },
  },
  actions: {
    /** 計算して結果のパネルを開く。openPanel=false では、パネルの開閉と表示中の一覧を変えない。 */
    async run(sheetId: string | null, openPanel = true) {
      const no = (this.runNo += 1);
      this.running = true;
      // 計算を始めたときの図面の revision (計算中に編集されたら、結果は最初から古い)
      const revisionAtStart = useDocumentStore().revision;
      if (this.caseId && !this.selectedCase) this.caseId = null;
      // 整えバリアントは、そのシートだけを計算する。それ以外は、いつもプロジェクト全体
      const sheets = useDocumentStore().project?.sheets ?? [];
      const variant = sheets.find((s) => s.id === sheetId)?.variant_of ? sheetId : null;
      try {
        const result = await inRustLanguage(() => ipc.simulateOp(variant, this.openSwitches, this.caseId ? { caseId: this.caseId } : {}));
        // 続けてケースを切り替えたときに、前のケースの結果を今のケースの結果として見せない
        if (no !== this.runNo) return;
        // 計算できるようになったら、理由の一覧から定格の一覧に戻す
        if (hasNoSource(this.result) && !hasNoSource(result) && this.tab === "skipped") this.tab = "ratings";
        this.result = result;
        this.error = null;
        // 結果を表示するシート。定格超過の行から部品へ移るとき、このシートへ切り替える
        this.sheetId = sheetId ?? useDocumentStore().project?.sheets[0]?.id ?? null;
        this.resultRevision = result.revision ?? revisionAtStart;
        this.ranAt = new Date();
        this.calcSheet = variant;
        if (variant) this.viewSheet = variant;
        else if (!sheets.some((s) => s.id === this.viewSheet && !s.variant_of)) this.viewSheet = null;
        // 計算できる電源がないときは、理由の一覧を表示する
        if (openPanel && hasNoSource(result)) this.tab = "skipped";
        this.drops = null;
        this.dropsError = null;
        if (this.tab === "drops") void this.loadDrops();
      } catch (e) {
        if (no !== this.runNo) return;
        this.result = null;
        this.resultRevision = null;
        this.ranAt = null;
        this.drops = null;
        this.dropsError = null;
        this.error = e instanceof Error ? e.message : String(e);
      }
      this.running = false;
      if (openPanel) this.panelOpen = true;
    },
    /** 一覧を切り替える。電圧降下は計算に時間がかかるので、表示したときに受け取る。 */
    showTab(tab: SimTab) {
      this.tab = tab;
      if (tab === "drops" && !this.drops) void this.loadDrops();
    },
    /**
     * いまの結果の電圧降下を受け取る。内訳を開いた負荷があれば、その内訳も受け取る。
     * 図面が結果より新しければ受け取らない (結果と違う図面の値を、同じ計算の値として見せない)。
     */
    async loadDrops() {
      if (!this.result || this.stale) return;
      const run = this.runNo;
      const no = (this.dropsNo += 1);
      try {
        const drops = await ipc.voltageDrops(this.calcSheet, this.caseId, this.dropLoad);
        if (run !== this.runNo || no !== this.dropsNo) return;
        if (drops.revision !== undefined && this.resultRevision !== null && drops.revision !== this.resultRevision) return;
        this.drops = drops;
        this.dropsError = null;
      } catch (e) {
        if (run !== this.runNo || no !== this.dropsNo) return;
        this.drops = null;
        this.dropsError = e instanceof Error ? e.message : String(e);
      }
    },
    /** 負荷の内訳を開く (同じ負荷なら閉じる)。 */
    toggleDropLoad(id: string) {
      this.dropLoad = this.dropLoad === id ? null : id;
      if (this.dropLoad) void this.loadDrops();
    },
    toggleOpen(reference: string) {
      const i = this.openSwitches.indexOf(reference);
      if (i >= 0) this.openSwitches.splice(i, 1);
      else this.openSwitches.push(reference);
    },
    /** 条件が変わったら、結果が出ている (または失敗している) ときだけ同じシートで計算し直す (結果と条件をずらさない)。 */
    rerunAfterChange() {
      if (this.result || this.error) void this.run(this.sheetId);
    },
    /** 表示言語が変わったときに、出ている結果を同じシートで受け取り直す。実行中の計算は、自分で新しい言語の結果を受け取る。 */
    async relocalize() {
      if (this.running || (!this.result && !this.error)) return;
      await this.run(this.sheetId, false);
    },
    /** ケースを選ぶ (null = 通常) と、結果が出ていれば計算し直す。 */
    selectCase(id: string | null) {
      this.caseId = id;
      this.rerunAfterChange();
    },
    /** ケースを保存する (Command)。断られたら false。 */
    async saveCase(c: SimCase): Promise<boolean> {
      try {
        await useDocumentStore().execute({ type: "set_sim_case", case: c });
        return true;
      } catch {
        return false;
      }
    },
    /** 編集するケース。通常を選んでいれば「ケース N」を作って選ぶ。 */
    async ensureCase(): Promise<SimCase | null> {
      if (this.selectedCase) return this.selectedCase;
      const c: SimCase = { id: crypto.randomUUID(), name: nextCaseName(this.cases, this.caseNameBase ?? undefined), open_switches: [], operated: [], overrides: {}, faults: [] };
      if (!(await this.saveCase(c))) return null;
      this.caseId = c.id;
      return this.selectedCase;
    },
    /**
     * 選んでいるケースを書き換えて保存し、計算し直す。編集は1つずつ順に行う (前の保存が終わってから
     * 最新のケースを読み直して書き換える。速い連続の編集で、古いケースから書き換えて前の編集を消さない)。
     */
    editCase(change: (c: SimCase) => SimCase, target?: string | null): Promise<boolean> {
      const caseId = target === undefined ? this.caseId : target;
      const run = async () => {
        // 順番を待つ間に別のケースを選んでも、頼まれたときのケースを書き換える
        const c = this.cases.find((c) => c.id === caseId) ?? (await this.ensureCase());
        if (!c) return false;
        const ok = await this.saveCase(change(JSON.parse(JSON.stringify(c)) as SimCase));
        if (ok && c.id === this.caseId) this.rerunAfterChange();
        return ok;
      };
      const next = editQueue.then(run, run);
      editQueue = next.catch(() => false);
      return next;
    },
    async newCase(): Promise<boolean> {
      const c: SimCase = { id: crypto.randomUUID(), name: nextCaseName(this.cases, this.caseNameBase ?? undefined), open_switches: [], operated: [], overrides: {}, faults: [] };
      if (!(await this.saveCase(c))) return false;
      this.selectCase(c.id);
      return true;
    },
    async renameCase(name: string): Promise<boolean> {
      const c = this.selectedCase;
      if (!c) return false;
      const current = this.result !== null && !this.stale;
      const ok = await this.saveCase({ ...c, name });
      // 名前だけの変更で結果が「未実行」にならないように、計算し直す
      if (ok && current) void this.run(this.sheetId);
      return ok;
    },
    async duplicateCase(): Promise<boolean> {
      const c = this.selectedCase;
      if (!c) return false;
      const copy: SimCase = { ...JSON.parse(JSON.stringify(c)), id: crypto.randomUUID(), name: nextCaseName(this.cases, c.name) };
      if (!(await this.saveCase(copy))) return false;
      this.selectCase(copy.id);
      return true;
    },
    async deleteCase(): Promise<boolean> {
      const c = this.selectedCase;
      if (!c) return false;
      try {
        await useDocumentStore().execute({ type: "remove_sim_case", id: c.id });
      } catch {
        return false;
      }
      this.selectCase(null);
      return true;
    },
    /** 部品の属性をこのケースで置き換える (value が null か空なら置き換えを外す)。 */
    setOverride(reference: string, attr: string, value: string | null): Promise<boolean> {
      return this.editCase((c) => {
        const attrs = { ...(c.overrides[reference] ?? {}) };
        if (value === null || value.trim() === "") delete attrs[attr];
        else attrs[attr] = value.trim();
        const overrides = { ...c.overrides };
        if (Object.keys(attrs).length) overrides[reference] = attrs;
        else delete overrides[reference];
        return { ...c, overrides };
      });
    },
    /**
     * 参照記号を操作中 (operated) か開路 (open_switches) の一覧に足す・外す。足すともう一方からは外す。
     * ケースはプロジェクト全体のものなので、どのシートにも無い参照記号も受け付ける。
     */
    setSwitchStates(references: string[], list: "operated" | "open_switches", on: boolean): Promise<boolean> {
      return this.editCase((c) => {
        const other = list === "operated" ? "open_switches" : "operated";
        const lists = { operated: c.operated ?? [], open_switches: c.open_switches };
        const rest = lists[list].filter((r) => on || !references.includes(r));
        lists[list] = on ? [...new Set([...rest, ...references])] : rest;
        if (on) lists[other] = lists[other].filter((r) => !references.includes(r));
        return { ...c, ...lists };
      });
    },
    setOperated(reference: string, on: boolean): Promise<boolean> {
      return this.setSwitchStates([reference], "operated", on);
    },
    setOpenSwitch(reference: string, on: boolean): Promise<boolean> {
      return this.setSwitchStates([reference], "open_switches", on);
    },
    /** 故障を足す (同じ故障は重ねない)。 */
    addFault(fault: SimFault, caseId?: string | null): Promise<boolean> {
      return this.editCase(
        (c) => (c.faults.some((f) => sameFault(f, fault)) ? c : { ...c, faults: [...c.faults, fault] }),
        caseId,
      );
    },
    /** 故障を外す。 */
    removeFault(fault: SimFault): Promise<boolean> {
      return this.editCase((c) => ({ ...c, faults: c.faults.filter((f) => !sameFault(f, fault)) }));
    },
    /**
     * 条件の入力を足す。`参照記号.属性=値` は置き換え、`操作 参照記号` と `開路 参照記号` は部品の状態、
     * `短絡 ネット名` はそのネットの最初の電線への短絡。
     * 読めない・ネットが無いときは false (何も変えない)。
     */
    async addCondition(text: string): Promise<boolean> {
      const c = parseSimCondition(text);
      if (c.kind === "error") return false;
      if (c.kind === "set") return this.setOverride(c.reference, c.attr, c.value);
      if (c.kind === "operate") return this.setSwitchStates(c.references, "operated", true);
      if (c.kind === "open_switch") return this.setSwitchStates(c.references, "open_switches", true);
      const doc = useDocumentStore();
      const sheetId = this.sheetId ?? doc.activeSheetId;
      if (!sheetId) return false;
      const caseId = this.caseId;
      const nets = await ipc.getNetlist(sheetId);
      const net = nets.find((n) => n.name === c.net || n.label === c.net);
      const wireId = net?.wire_ids[0];
      if (!wireId) return false;
      return this.addFault({ kind: "short", target: { wire_id: wireId } }, caseId);
    },
    /** 条件を1つ外す (`conditions` の key)。 */
    removeCondition(key: string): Promise<boolean> {
      const c = this.selectedCase;
      if (!c) return Promise.resolve(false);
      if (key.startsWith("set:")) {
        const body = key.slice("set:".length);
        const dot = body.indexOf(".");
        return this.setOverride(body.slice(0, dot), body.slice(dot + 1), null);
      }
      if (key.startsWith("operate:")) return this.setOperated(key.slice("operate:".length), false);
      if (key.startsWith("switch:")) return this.setOpenSwitch(key.slice("switch:".length), false);
      const i = Number(key.slice(key.indexOf(":") + 1));
      const fault = c.faults[i];
      return fault ? this.removeFault(fault) : Promise.resolve(false);
    },
    /** 選んでいるケースの条件を全部外す (ケースは残す)。 */
    clearConditions(): Promise<boolean> {
      if (!this.selectedCase) return Promise.resolve(false);
      return this.editCase((c) => ({ ...c, open_switches: [], operated: [], overrides: {}, faults: [] }));
    },
    toggleShowOnDrawing() {
      this.showOnDrawing = !this.showOnDrawing;
    },
    close() {
      this.panelOpen = false;
    },
  },
});
