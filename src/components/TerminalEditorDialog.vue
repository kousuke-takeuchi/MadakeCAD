<script setup lang="ts">
// 端子台エディタ (デザイン: design/opendesign/screens/13-terminal-editor.html)。
// CAD調モーダル(幅広): ヘッダ+端子台切替ドロップダウン+ツールバー+白グリッド+
// フッタ(チェック結果+生成ボタン)。
//
// グリッドの中身は図面から導出した端子台チャートそのもの。ツールバーから、ジャンパ、
// 並べ替え順、端子番号の採番、段数、予備端子、部品割当、付属品、内外の入れ替え、
// 図面へのジャンプを実行できる。図面への書き込みはすべて stores/terminals.ts 経由の
// Command で、Cmd+Z で戻せる。
// 文字列はすべてi18nカタログ経由 (docs/internal/specs/i18n.md)。
import { computed, onUnmounted, ref, watch } from "vue";
import TerminalCheckList from "./TerminalCheckList.vue";
import { checkTone } from "./diagnosticText";
import { useI18n } from "vue-i18n";
import { ArrowLeftRight, Info, Layers, ListOrdered, Minus, Package, PanelLeft, Plus, Puzzle, Scissors, ShieldCheck, SquareStack, Trash2, TriangleAlert, Unplug, X } from "lucide-vue-next";
import StripSplitDialog from "./StripSplitDialog.vue";
import { clampLevels } from "./symbolPickerDynamic";
import { wireCellText } from "./wireCellText";
import { filterFor, pickSave } from "../composables/fileActions";
import { checkTerminals } from "../composables/terminalCheck";
import { useReveal } from "../composables/reveal";
import { ipc } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { usePopover, vKeepInside } from "../composables/popover";
import { type Part } from "../ipc";
import {
  ACCESSORY_END,
  ACCESSORY_KINDS,
  accessoryDrafts,
  type AccessoryDraft,
  ROW_ORDERS,
  rowOrderOf,
  TERMINAL_LEVEL_MAX,
  JUMPER_KINDS,
  type JumperKind,
  type RowJumper,
  useTerminalsStore,
} from "../stores/terminals";
import { errorText } from "../composables/errorText";
import { useToastsStore } from "../stores/toasts";
import { useUiStore } from "../stores/ui";

import { useModal } from "./modalRegistry";
import { dynamicSymbol, symbolDisplayName } from "../canvas/dynamicSymbol";
import { zoneAt } from "../canvas/xref";
const terminals = useTerminalsStore();
const doc = useDocumentStore();
const ui = useUiStore();
const toasts = useToastsStore();
const reveal = useReveal();
const { t, locale } = useI18n();

/** 端子台のシンボルの表示名。内部のidは画面に出さない。 */
const blockName = (id: string) => symbolDisplayName(dynamicSymbol(id) ?? undefined, locale.value) ?? "";

// 図面が変われば (undo/redo・AIチャット・CLIからの編集も含む) グリッドを取り直す
watch(
  () => doc.revision,
  () => void terminals.refresh(),
);

// --- 部品割当ポップオーバー (デザイン「P 部品割当」準拠) ---
// 部品DBから端子台の型番を検索し、`value`=型番と`attrs["terminal_kind"]`=種別を
// update_entity 1回で書く。候補は「端子台の種別を持つ部品」と「端子台シンボルの部品」。
const TERMINAL_ACCESSORY_KINDS = new Set<string>(ACCESSORY_KINDS);
const partQuery = ref("");
const partResults = ref<Part[]>([]);
const partPicked = ref<Part | null>(null);
const partError = ref("");
let partSearchSeq = 0;

async function searchTerminalParts() {
  const seq = ++partSearchSeq;
  try {
    const found = await ipc.searchParts(partQuery.value.trim());
    if (seq !== partSearchSeq) return;
    partResults.value = found.filter(
      (p) =>
        (p.terminal_kind && !TERMINAL_ACCESSORY_KINDS.has(p.terminal_kind)) ||
        p.symbol_id.startsWith("terminal_block_"),
    );
  } catch (e) {
    if (seq !== partSearchSeq) return;
    ui.log(String(e), "error");
    partError.value = errorText(e, "read");
  }
}

const partPop = usePopover({
  onOpen: () => {
    partQuery.value = "";
    partPicked.value = null;
    partError.value = "";
    void searchTerminalParts();
  },
});
watch(partQuery, () => void searchTerminalParts());

function terminalKindLabel(kind: string | undefined): string {
  return kind ? t(`terminals.terminalKind.${kind}`) : "";
}

async function applyPart() {
  const part = partPicked.value;
  if (!part) return;
  partError.value = "";
  if (!(await terminals.assignPart(part))) {
    partError.value = terminals.error ?? "";
    return;
  }
  partPop.close();
  ui.log(t("terminals.assignPart.assignedLog", { reference: terminals.reference, partNo: part.part_no }));
}

// --- 付属品ポップオーバー (デザイン「P 付属品 (既定)」/「(型番が部品DBに無い)」準拠) ---
// 位置 (その端子の直前 / 末尾)・種別 (3種)・型番の表。部品DBに無い型番は**警告だけ**出して
// 適用は止めない (BOMにはその型番で載り、端子台チェックは読めない項だけを知らせる)。
const accessoryRows = ref<AccessoryDraft[]>([]);
const accessoryKnownParts = ref<Set<string>>(new Set());
const accessoryError = ref("");
const accPop = usePopover({
  onOpen: async () => {
    accessoryRows.value = accessoryDrafts(terminals.accessories);
    accessoryError.value = "";
    try {
      const parts = await ipc.searchParts("", "terminal_accessory");
      accessoryKnownParts.value = new Set(parts.map((p) => p.part_no));
    } catch {
      accessoryKnownParts.value = new Set();
    }
  },
});
const accessoryPositions = computed(() => [...terminals.rows.map((r) => r.terminal), ACCESSORY_END]);
const unknownAccessoryParts = computed(() =>
  [...new Set(accessoryRows.value.map((r) => r.partNo.trim()))].filter(
    (no) => no !== "" && !accessoryKnownParts.value.has(no),
  ),
);

function addAccessoryRow() {
  accessoryRows.value.push({ position: ACCESSORY_END, kind: "end_bracket", partNo: "" });
}

function removeAccessoryRow(i: number) {
  accessoryRows.value.splice(i, 1);
}

async function applyAccessoryRows() {
  accessoryError.value = "";
  if (!(await terminals.applyAccessories(accessoryRows.value))) {
    accessoryError.value = terminals.error ?? "";
    return;
  }
  accPop.close();
  ui.log(t("terminals.accessory.appliedLog", { reference: terminals.reference, count: accessoryRows.value.length }));
}

// --- 採番ポップオーバー (デザイン「採番 (既定)」/「採番 (エラー)」準拠) ---
// 開始番号・増分・接頭辞・対象・プレビュー (対応表+ジャンパの追従)・指摘行・適用/キャンセル。
// 適用できない案は**ポップオーバーの中で**理由を出し、適用ボタンを無効にする
// (Rust側のエラー文をログへ流すのではなく、打っている場所で断る)。
const showRenumber = ref(false);
const renumberStart = ref(1);
const renumberStep = ref(1);
const renumberPrefix = ref("");
const renumberPopover = ref<HTMLElement | null>(null);
/** プレビュー (適用前に、実際に付く端子番号の一覧を見せる)。 */
const renumberPreview = computed(() =>
  terminals.renumberPreview(renumberStart.value, renumberStep.value, renumberPrefix.value),
);
/** プレビューの対応表 (`1 → 11`)。多段端子台は段記号を保った対応がそのまま出る。 */
const renumberMapping = computed(() =>
  terminals.renumberMapping(renumberStart.value, renumberStep.value, renumberPrefix.value),
);
/** ジャンパ指定の追従 (ジャンパが無ければnull)。 */
const renumberJumperPreview = computed(() =>
  terminals.renumberJumperPreview(renumberStart.value, renumberStep.value, renumberPrefix.value),
);
/** 適用できない理由 (適用できるならnull)。 */
const renumberIssue = computed(() =>
  terminals.renumberIssue(renumberStart.value, renumberStep.value, renumberPrefix.value),
);
/** 指摘行の文。 */
const renumberIssueText = computed(() => {
  const issue = renumberIssue.value;
  if (!issue) return "";
  const key = `terminals.renumber.issue${issue.code[0].toUpperCase()}${issue.code.slice(1)}`;
  return t(key, { ...issue });
});

function toggleRenumber() {
  if (showRenumber.value) {
    showRenumber.value = false;
    return;
  }
  renumberStart.value = 1;
  renumberStep.value = 1;
  renumberPrefix.value = "";
  showRenumber.value = true;
}

function cancelRenumber() {
  showRenumber.value = false;
}

// Escとポップオーバーの外側クリックで閉じる (このフェーズの残り4つのポップオーバーが
// 真似する型になるので、最初のここで閉じ方まで決めておく)
function onRenumberKeydown(e: KeyboardEvent) {
  if (e.key === "Escape" && showRenumber.value) {
    e.stopPropagation();
    showRenumber.value = false;
  }
}

function onRenumberOutsideClick(e: MouseEvent) {
  if (!showRenumber.value) return;
  const el = renumberPopover.value;
  const target = e.target as Node | null;
  // 採番ボタン自身のクリックは toggleRenumber に任せる (ここで閉じると開き直せない)
  if (el && target && !el.contains(target) && !(target instanceof Node && el.parentElement?.contains(target))) {
    showRenumber.value = false;
  }
}

watch(showRenumber, (open) => {
  if (open) {
    window.addEventListener("keydown", onRenumberKeydown, true);
    window.addEventListener("mousedown", onRenumberOutsideClick, true);
  } else {
    window.removeEventListener("keydown", onRenumberKeydown, true);
    window.removeEventListener("mousedown", onRenumberOutsideClick, true);
  }
});

onUnmounted(() => {
  window.removeEventListener("keydown", onRenumberKeydown, true);
  window.removeEventListener("mousedown", onRenumberOutsideClick, true);
});

async function applyRenumber() {
  const from = terminals.displayTerminalNumbers.join(",");
  if (!(await terminals.renumberTerminals(renumberStart.value, renumberStep.value, renumberPrefix.value))) {
    if (terminals.error) ui.log(terminals.error, "error");
    return;
  }
  showRenumber.value = false;
  ui.log(
    t("terminals.renumberedLog", {
      reference: terminals.reference,
      from,
      to: renumberPreview.value.join(","),
    }),
  );
}

// --- 多段ポップオーバー (Task 3。デザイン「P 段数 (既定)」/「P 段数 (解除不可)」準拠、
// 採番ポップオーバーと同じ開閉の型) ---
// 段数ステッパー (デザインシステムの共通ステッパー = SymbolPickerDialogの挿入ダイアログと
// 同じマークアップ・CSS) + プレビュー囲み (`symbol_id`・端子番号・ジャンパの追従)。
// 段を減らす対象に参照が残っていれば「解除で消える段」を並べて**適用ボタンを先に無効化**する
// (採番ポップオーバーと同じ、押す前に分かる形)。先読みで拾えない結線 (配線を伴わない
// ネットラベル・ジャンクション) はRust側が拒否するので、その理由も同じ指摘行に出す。
const showLevels = ref(false);
const levelsInput = ref(1);
const levelsError = ref("");
const levelsPopover = ref<HTMLElement | null>(null);
const levelsPreview = computed(() => terminals.levelsPreview(levelsInput.value));
const levelsBlockers = computed(() => terminals.levelsBlockers(levelsInput.value));

function toggleLevels() {
  if (showLevels.value) {
    showLevels.value = false;
    return;
  }
  levelsInput.value = terminals.levels;
  levelsError.value = "";
  showLevels.value = true;
}

function cancelLevels() {
  showLevels.value = false;
}

// `v-model`で書き戻される生の入力を、変更確定 (change) の時点で1〜上限へ丸める。
// `:value`束縛だと丸めた結果が現在値と同じ (例 "abc" → NaN → 1 のまま1) のときVueに変化が
// 見えず、DOMに打った文字が残ってしまうため、モデル側を直に書き換える形にする。
function stepLevels(n: number) {
  levelsInput.value = clampLevels(n);
}

function clampLevelsInput(e: Event) {
  const el = e.target as HTMLInputElement;
  const next = clampLevels(Number(el.value));
  levelsInput.value = next;
  // 丸めた結果が現在値と同じ (例 "abc" → 1 で、すでに1だった) ときはVueに変化が見えないので、
  // 打った文字がDOMに残らないようここで書き戻す
  el.value = String(next);
}

function onLevelsKeydown(e: KeyboardEvent) {
  if (e.key === "Escape" && showLevels.value) {
    e.stopPropagation();
    showLevels.value = false;
  }
}

function onLevelsOutsideClick(e: MouseEvent) {
  if (!showLevels.value) return;
  const el = levelsPopover.value;
  const target = e.target as Node | null;
  if (el && target && !el.contains(target) && !(target instanceof Node && el.parentElement?.contains(target))) {
    showLevels.value = false;
  }
}

watch(showLevels, (open) => {
  if (open) {
    window.addEventListener("keydown", onLevelsKeydown, true);
    window.addEventListener("mousedown", onLevelsOutsideClick, true);
  } else {
    window.removeEventListener("keydown", onLevelsKeydown, true);
    window.removeEventListener("mousedown", onLevelsOutsideClick, true);
  }
});

onUnmounted(() => {
  window.removeEventListener("keydown", onLevelsKeydown, true);
  window.removeEventListener("mousedown", onLevelsOutsideClick, true);
});

async function applyLevels() {
  levelsError.value = "";
  const before = terminals.levels;
  if (levelsInput.value === before) {
    showLevels.value = false;
    return;
  }
  if (!(await terminals.setLevels(levelsInput.value))) {
    levelsError.value = terminals.error ?? "";
    if (terminals.error) ui.log(terminals.error, "error");
    return;
  }
  showLevels.value = false;
  ui.log(
    t("terminals.levelsChangedLog", { reference: terminals.reference, from: before, to: levelsInput.value }),
  );
}

// --- 予備挿入ポップオーバー (Task 4。デザイン「P 予備端子の挿入 (既定)」/「(エラー)」準拠、
// 段数ポップオーバーと同じ開閉の型) ---
// 挿入位置ドロップダウン ("末尾"=空文字/`null` + 極ごとの選択肢) + 個数ステッパー +
// 番号の扱い (デザイン`eTFE5`の2つのラジオ。どちらも選べる: 詰める=後ろの番号を繰り下げる /
// 空ける=既存の番号は変えず予備が空き番号を取る) + プレビュー囲み (symbol_id・新しい予備のラベル)。
const showSpare = ref(false);
/** ドロップダウンの生の値。空文字が「末尾」(`after: null`) を表す。 */
const spareAfterRaw = ref("");
const spareCount = ref(1);
/** 番号の扱い。true=詰める (デザインで既定選択のラジオ)、false=空ける。 */
const spareRenumberFollowing = ref(true);
const spareError = ref("");
const sparePopover = ref<HTMLElement | null>(null);
const spareAfter = computed<string | null>(() => (spareAfterRaw.value === "" ? null : spareAfterRaw.value));
const sparePreview = computed(() =>
  terminals.sparePreview(spareAfter.value, spareCount.value, spareRenumberFollowing.value),
);
const spareIssue = computed(() =>
  terminals.spareIssue(spareAfter.value, spareCount.value, spareRenumberFollowing.value),
);
const spareIssueText = computed(() => {
  const issue = spareIssue.value;
  if (!issue) return "";
  const key = `terminals.spareInsert.issue${issue.code[0].toUpperCase()}${issue.code.slice(1)}`;
  return t(key, { ...issue });
});

function toggleSpare() {
  if (showSpare.value) {
    showSpare.value = false;
    return;
  }
  spareAfterRaw.value = "";
  spareCount.value = 1;
  spareRenumberFollowing.value = true;
  spareError.value = "";
  showSpare.value = true;
}

function cancelSpare() {
  showSpare.value = false;
}

function stepSpareCount(n: number) {
  spareCount.value = terminals.clampSpareCount(n);
}

function clampSpareCountInput(e: Event) {
  const el = e.target as HTMLInputElement;
  const next = terminals.clampSpareCount(Number(el.value));
  spareCount.value = next;
  el.value = String(next);
}

function onSpareKeydown(e: KeyboardEvent) {
  if (e.key === "Escape" && showSpare.value) {
    e.stopPropagation();
    showSpare.value = false;
  }
}

function onSpareOutsideClick(e: MouseEvent) {
  if (!showSpare.value) return;
  const el = sparePopover.value;
  const target = e.target as Node | null;
  if (el && target && !el.contains(target) && !(target instanceof Node && el.parentElement?.contains(target))) {
    showSpare.value = false;
  }
}

watch(showSpare, (open) => {
  if (open) {
    window.addEventListener("keydown", onSpareKeydown, true);
    window.addEventListener("mousedown", onSpareOutsideClick, true);
  } else {
    window.removeEventListener("keydown", onSpareKeydown, true);
    window.removeEventListener("mousedown", onSpareOutsideClick, true);
  }
});

onUnmounted(() => {
  window.removeEventListener("keydown", onSpareKeydown, true);
  window.removeEventListener("mousedown", onSpareOutsideClick, true);
});

async function applySpare() {
  spareError.value = "";
  const after = spareAfter.value;
  const count = spareCount.value;
  // ログに出すラベルは**適用前**のプレビューから取る (適用後のプレビューは「次に挿入したら
  // どうなるか」に変わってしまうため)
  const labels = sparePreview.value?.spareLabels.join(",") ?? "";
  if (!(await terminals.insertSpareTerminals(after, count, spareRenumberFollowing.value))) {
    spareError.value = terminals.error ?? "";
    if (terminals.error) ui.log(terminals.error, "error");
    return;
  }
  showSpare.value = false;
  ui.log(t("terminals.spareInsertedLog", { reference: terminals.reference, count, labels }));
}

const title = computed(() =>
  terminals.reference
    ? t("terminals.titleWith", { reference: terminals.reference, poles: terminals.poleCount })
    : t("terminals.title"),
);

/** チェック結果の表示文。 */
const checkText = computed(() => {
  if (terminals.diagnostics === null) return t("terminals.checkPending");
  if (terminals.checkOk) return t("terminals.checkOk");
  return t("terminals.checkCounts", terminals.checkCounts);
});

function close() {
  terminals.close();
}

const jumperPop = usePopover();
const sidePop = usePopover();
const splitOpen = ref(false);
const jumperKind = ref<JumperKind>("bar");
const sideChoice = ref<"left" | "right">("left");

function toggleJumper() {
  // 変えるときは今の種類、作るときはバーを選んでおく
  const { create, change } = terminals.jumperPlan;
  jumperKind.value = create.length ? "bar" : (change[0]?.kind ?? "bar");
  jumperPop.toggle();
}

function toggleSide() {
  sideChoice.value = terminals.internalSide;
  sidePop.toggle();
}

async function applyJumper() {
  const { create } = terminals.jumperPlan;
  const jumper = create.map((pair) => pair.join("-")).join(", ");
  const applied = await terminals.applyJumpers(jumperKind.value);
  jumperPop.close();
  if (!applied) {
    if (terminals.error) ui.log(terminals.error, "error");
    return;
  }
  if (jumper) ui.log(t("terminals.jumperAddedLog", { reference: terminals.reference, jumper }));
}

async function applySide() {
  const applied = await terminals.setInternalSide(sideChoice.value);
  sidePop.close();
  if (!applied && terminals.error) ui.log(terminals.error, "error");
}

/** 「ジャンパ」の列 (例 "1-2 バー、2-7 電線")。 */
function jumperText(r: { jumper: string; jumpers: RowJumper[] }): string {
  if (!r.jumpers.length) return r.jumper;
  return r.jumpers
    .map((j) => t("terminals.jumperCell", { pair: j.pair, kind: t(`terminals.jumperKind.${j.kind}`) }))
    .join(t("terminals.listSeparator"));
}

/** 「シート・位置」の列 (例 "制御回路 · C2")。 */
function placeText(r: { sheetId: string; entityId: string }): string {
  const sheet = doc.project?.sheets.find((s) => s.id === r.sheetId);
  const entity = sheet?.entities[r.entityId];
  return sheet && entity && entity.kind === "symbol" ? `${sheet.name} · ${zoneAt(sheet, entity.at)}` : "";
}

async function removeJumper() {
  const terminalList = terminals.selectedTerminals.join(", ");
  if (!(await terminals.removeJumper())) {
    if (terminals.error) ui.log(terminals.error, "error");
    return;
  }
  ui.log(
    t("terminals.jumperRemovedLog", { reference: terminals.reference, terminals: terminalList }),
  );
}

async function toggleSwap() {
  const terminalList = terminals.selectedTerminals.join(", ");
  if (!(await terminals.toggleSwap())) {
    if (terminals.error) ui.log(terminals.error, "error");
    return;
  }
  ui.log(t("terminals.swapLog", { reference: terminals.reference, terminals: terminalList }));
}

function runCheck() {
  return checkTerminals(t);
}

/** 並べ替え順のドロップダウンを変える (update_entity 1回。Cmd+Zで戻る)。 */
async function changeSort(event: Event) {
  // ドロップダウンが返す生の文字列は双子の純関数で`RowOrder`に落とす (未知語は数値順)
  const order = rowOrderOf({ row_order: (event.target as HTMLSelectElement).value });
  if (!(await terminals.setRowOrder(order))) {
    if (terminals.error) ui.log(terminals.error, "error");
    return;
  }
  ui.log(
    t("terminals.sortChangedLog", {
      reference: terminals.reference,
      order: t(`terminals.sort.${order}`),
    }),
  );
}

/**
 * 「図面へジャンプ」 (ツールバー・行のダブルクリック共通)。既存のreveal動線をそのまま使う。
 * ストア側がエディタを閉じてからrevealするので、ジャンプ先がスクリムの下に隠れない
 * (開き直せば同じ端子台・同じ行選択に戻る)。
 */
function gotoTerminal() {
  const reference = terminals.reference;
  if (!reference) return;
  terminals.gotoTerminal(reveal);
  ui.log(t("terminals.gotoLog", { reference }));
}

/**
 * 行クリックで選択をトグルする。ダブルクリックの2回目 (`detail > 1`) は数えない
 * ——数えると1回のダブルクリックで選択が2回動いてしまう (打ち消し合うのは偶然)。
 */
function clickRow(terminal: string, event: MouseEvent) {
  if (event.detail > 1) return;
  terminals.toggleRow(terminal);
}

/** 帳票の書き出し失敗をトーストで知らせる (一覧の行には元のエラー文字列も残る)。 */
function reportFailed(e: unknown) {
  toasts.push({ kind: "err", title: t("toast.reportFailed"), body: errorText(e, "write"), detail: String(e) });
}

/** 端子台チャートをCSVで書き出す (OSの保存ダイアログ経由)。 */
async function generateChart() {
  const id = terminals.entityId;
  if (!id) return;
  const path = await pickSave(`${terminals.reference}-terminal-chart.csv`, filterFor("csv"));
  if (!path) return;
  try {
    const count = await ipc.exportReport("terminal-chart", "csv", id, path);
    ui.log(t("terminals.chartLog", { reference: terminals.reference, count, path }));
  } catch (e) {
    reportFailed(e);
  }
}

/** 端子接続図を図枠付きのPDFで書き出す。 */
async function generateDiagram() {
  const id = terminals.entityId;
  if (!id) return;
  const path = await pickSave(`${terminals.reference}-terminal-diagram.pdf`, filterFor("pdf"));
  if (!path) return;
  try {
    const count = await ipc.exportReport("terminal-diagram", "pdf", id, path);
    ui.log(t("terminals.diagramLog", { reference: terminals.reference, count, path }));
  } catch (e) {
    reportFailed(e);
  }
}

// 開いている間は、図面側のキー操作を止める (Esc はこのダイアログを閉じる)
useModal(() => terminals.open, close, { allowsHistory: true });
watch(
  () => terminals.open,
  (open) => {
    if (!open) splitOpen.value = false;
  },
);
</script>

<template>
  <div v-if="terminals.open" class="overlay" @click.self="close">
    <div class="dialog">
      <div class="titlebar">
        <span class="title">{{ title }}</span>
        <select
          v-if="terminals.blocks.length > 0"
          class="picker mono"
          :value="terminals.entityId ?? ''"
          @change="terminals.selectBlock(($event.target as HTMLSelectElement).value)"
        >
          <option v-for="b in terminals.blocks" :key="b.entity_id" :value="b.entity_id">
            {{ t("terminals.blockOption", { reference: b.reference, poles: b.poles, sheet: b.sheet_name }) }}
          </option>
        </select>
        <span class="spacer" />
        <button class="close" :title="t('terminals.close')" @click="close"><X :size="14" /></button>
      </div>

      <div class="toolbar">
        <div class="popover-anchor">
          <button
            class="tool"
            :disabled="!terminals.canAddJumper && terminals.jumperPlan.change.length === 0"
            @click="toggleJumper"
          >
            {{ t("terminals.addJumper") }}
          </button>
          <template v-if="jumperPop.open.value">
            <div class="backdrop" @click="jumperPop.close()" />
            <div v-keep-inside class="popover" @click.stop>
              <div class="popover-title">{{ t("terminals.jumperKind.title") }}</div>
              <label v-for="k in JUMPER_KINDS" :key="k" class="popover-radio">
                <input v-model="jumperKind" type="radio" :value="k" />
                {{ t(`terminals.jumperKind.${k}Choice`) }}
              </label>
              <div class="popover-note">
                {{ t(terminals.jumperPlan.create.length ? "terminals.jumperKind.creating" : "terminals.jumperKind.selected") }}
              </div>
              <div class="popover-box">
                <span
                  v-for="pair in terminals.jumperPlan.create.length
                    ? terminals.jumperPlan.create
                    : terminals.jumperPlan.change.map((c) => c.pair)"
                  :key="pair.join('-')"
                  class="mono map"
                >
                  {{ pair.join("-") }}
                </span>
              </div>
              <div v-for="[from, to] in terminals.jumperPlan.skipped" :key="from" class="popover-issue info">
                <Info :size="12" class="issue-icon" />
                <span>
                  {{ from === to ? t("terminals.jumperKind.skippedOne", { terminal: from }) : t("terminals.jumperKind.skipped", { from, to }) }}
                </span>
              </div>
              <div class="popover-actions">
                <button class="btn primary" :disabled="terminals.busy" @click="applyJumper">
                  {{ t(terminals.jumperPlan.create.length ? "terminals.jumperKind.create" : "terminals.jumperKind.change") }}
                </button>
                <button class="btn secondary" @click="jumperPop.close()">{{ t("terminals.jumperKind.cancel") }}</button>
              </div>
            </div>
          </template>
        </div>
        <button class="tool" :disabled="!terminals.canRemoveJumper" @click="removeJumper">
          {{ t("terminals.removeJumper") }}
        </button>
        <span class="tool-sep" />
        <div class="popover-anchor">
          <button class="tool" :disabled="!terminals.deviceContent" @click="toggleSide">
            <PanelLeft :size="12" class="tool-icon" />
            {{ t("terminals.internalSide.button") }}
          </button>
          <template v-if="sidePop.open.value">
            <div class="backdrop" @click="sidePop.close()" />
            <div v-keep-inside class="popover" @click.stop>
              <div class="popover-title">{{ t("terminals.internalSide.title") }}</div>
              <label v-for="side in (['left', 'right'] as const)" :key="side" class="popover-radio">
                <input v-model="sideChoice" type="radio" :value="side" />
                {{ t(`terminals.internalSide.${side}`) }}
              </label>
              <div class="popover-note">{{ t("terminals.internalSide.note") }}</div>
              <div v-if="terminals.swappedTerminals.length" class="popover-issue warn">
                <TriangleAlert :size="12" class="issue-icon" />
                <span>
                  {{ t("terminals.internalSide.swapped", { terminals: terminals.swappedTerminals.join(", ") }) }}
                </span>
              </div>
              <div class="popover-actions">
                <button
                  class="btn primary"
                  :disabled="terminals.busy || sideChoice === terminals.internalSide"
                  @click="applySide"
                >
                  {{ t("terminals.internalSide.apply") }}
                </button>
                <button class="btn secondary" @click="sidePop.close()">{{ t("terminals.internalSide.cancel") }}</button>
              </div>
            </div>
          </template>
        </div>
        <button class="tool" :disabled="!terminals.canSwap" :title="t('terminals.swapHint')" @click="toggleSwap">
          <ArrowLeftRight :size="12" class="tool-icon" />
          {{ t("terminals.swap") }}
        </button>
        <span class="tool-sep" />
        <label class="sort-label">
          {{ t("terminals.sort.label") }}
          <select
            class="picker mono sort-picker"
            :value="terminals.rowOrder"
            :disabled="!terminals.entityId"
            @change="changeSort"
          >
            <option v-for="o in ROW_ORDERS" :key="o" :value="o">{{ t(`terminals.sort.${o}`) }}</option>
          </select>
        </label>
        <span class="tool-sep" />
        <div class="popover-anchor">
          <button class="tool" :disabled="!terminals.entityId" @click="toggleRenumber">
            <ListOrdered :size="12" class="tool-icon" />
            {{ t("terminals.autoNumber") }}
          </button>
          <div v-if="showRenumber" ref="renumberPopover" v-keep-inside class="popover" @click.stop>
            <div class="popover-title">{{ t("terminals.autoNumber") }}</div>
            <div class="popover-desc">{{ t("terminals.renumber.description") }}</div>
            <label class="popover-field">
              <span>{{ t("terminals.renumber.start") }}</span>
              <input v-model.number="renumberStart" type="number" min="0" class="popover-input mono" />
            </label>
            <label class="popover-field">
              <span>{{ t("terminals.renumber.step") }}</span>
              <input v-model.number="renumberStep" type="number" min="1" class="popover-input mono" />
            </label>
            <label class="popover-field">
              <span>{{ t("terminals.renumber.prefix") }}</span>
              <input v-model="renumberPrefix" type="text" class="popover-input mono" />
            </label>
            <div class="popover-preview">
              <span>{{ t("terminals.renumber.preview") }}</span>
              <div class="popover-box" :class="{ invalid: renumberIssue !== null }">
                <span v-for="m in renumberMapping" :key="m.from" class="mono map">
                  {{ m.from }} → {{ m.to }}
                </span>
              </div>
              <span v-if="renumberJumperPreview" class="mono jumper-follow">
                {{
                  t("terminals.renumber.jumpers", {
                    from: renumberJumperPreview.from,
                    to: renumberJumperPreview.to,
                  })
                }}
              </span>
            </div>
            <div v-if="renumberIssue" class="popover-issue">
              <TriangleAlert :size="12" class="issue-icon" />
              <span>{{ renumberIssueText }}</span>
            </div>
            <div class="popover-note">{{ t("terminals.renumber.note") }}</div>
            <div class="popover-actions">
              <button
                class="btn primary"
                :disabled="terminals.busy || renumberIssue !== null"
                @click="applyRenumber"
              >
                {{ t("terminals.renumber.apply") }}
              </button>
              <button class="btn secondary" @click="cancelRenumber">
                {{ t("terminals.renumber.cancel") }}
              </button>
            </div>
          </div>
        </div>
        <div class="popover-anchor">
          <button class="tool" :disabled="!terminals.entityId" @click="toggleLevels">
            <Layers :size="12" class="tool-icon" />
            {{ t("terminals.multiLevel") }}
          </button>
          <div v-if="showLevels" ref="levelsPopover" v-keep-inside class="popover" @click.stop>
            <div class="popover-title">{{ t("terminals.multiLevel") }}</div>
            <div class="popover-desc">{{ t("terminals.levels.description") }}</div>
            <label class="popover-field">
              <span>{{ t("terminals.levels.label") }}</span>
              <div class="stepper">
                <button class="step" :disabled="levelsInput <= 1" @click="stepLevels(levelsInput - 1)">
                  <Minus :size="12" />
                </button>
                <input v-model.number="levelsInput" class="step-value" @change="clampLevelsInput" />
                <button
                  class="step"
                  :disabled="levelsInput >= TERMINAL_LEVEL_MAX"
                  @click="stepLevels(levelsInput + 1)"
                >
                  <Plus :size="12" />
                </button>
              </div>
            </label>
            <div class="popover-note">{{ t("terminals.levels.range", { max: TERMINAL_LEVEL_MAX }) }}</div>
            <div v-if="levelsPreview" class="popover-preview">
              <span>{{ t("terminals.levels.preview") }}</span>
              <div class="popover-box" :class="{ invalid: levelsBlockers.length > 0 }">
                <span class="map">{{ blockName(levelsPreview.symbolFrom) }} → {{ blockName(levelsPreview.symbolTo) }}</span>
                <span class="mono map">
                  {{
                    t("terminals.levels.previewNumbers", {
                      from: levelsPreview.numbersFrom,
                      to: levelsPreview.numbersTo,
                    })
                  }}
                </span>
                <span v-if="levelsPreview.jumpers" class="mono map">
                  {{
                    t("terminals.levels.previewJumpers", {
                      from: levelsPreview.jumpers.from,
                      to: levelsPreview.jumpers.to,
                    })
                  }}
                </span>
              </div>
            </div>
            <div v-if="levelsBlockers.length > 0" class="popover-issue">
              <TriangleAlert :size="12" class="issue-icon" />
              <span>{{ t("terminals.levels.issue", { terminal: levelsBlockers[0].terminal }) }}</span>
            </div>
            <div v-if="levelsBlockers.length > 0" class="popover-preview">
              <span>{{ t("terminals.levels.blockers") }}</span>
              <div class="popover-box invalid">
                <span v-for="b in levelsBlockers" :key="b.terminal" class="mono map">
                  {{ b.terminal }}<template v-if="b.connection">: {{ b.connection }}</template>
                  ({{ t(`terminals.levels.blocker.${b.reason}`) }})
                </span>
              </div>
            </div>
            <div v-if="levelsError" class="popover-issue">
              <TriangleAlert :size="12" class="issue-icon" />
              <span>{{ levelsError }}</span>
            </div>
            <div class="popover-note">{{ t("terminals.levels.hint") }}</div>
            <div class="popover-actions">
              <button
                class="btn primary"
                :disabled="terminals.busy || levelsBlockers.length > 0"
                @click="applyLevels"
              >
                {{ t("terminals.levels.apply") }}
              </button>
              <button class="btn secondary" @click="cancelLevels">
                {{ t("terminals.levels.cancel") }}
              </button>
            </div>
          </div>
        </div>
        <div class="popover-anchor">
          <button class="tool" :disabled="!terminals.entityId" @click="toggleSpare">
            <SquareStack :size="12" class="tool-icon" />
            {{ t("terminals.insertSpare") }}
          </button>
          <div v-if="showSpare" ref="sparePopover" v-keep-inside class="popover" @click.stop>
            <div class="popover-title">{{ t("terminals.spareInsert.title") }}</div>
            <div class="popover-desc">{{ t("terminals.spareInsert.description") }}</div>
            <label class="popover-field">
              <span>{{ t("terminals.spareInsert.positionLabel") }}</span>
              <select v-model="spareAfterRaw" class="picker mono">
                <option value="">{{ t("terminals.spareInsert.positionEnd") }}</option>
                <option v-for="a in terminals.spareAfterOptions" :key="a" :value="a">{{ a }}</option>
              </select>
            </label>
            <label class="popover-field">
              <span>{{ t("terminals.spareInsert.countLabel") }}</span>
              <div class="stepper">
                <button class="step" :disabled="spareCount <= 1" @click="stepSpareCount(spareCount - 1)">
                  <Minus :size="12" />
                </button>
                <input v-model.number="spareCount" class="step-value" @change="clampSpareCountInput" />
                <button class="step" @click="stepSpareCount(spareCount + 1)">
                  <Plus :size="12" />
                </button>
              </div>
            </label>
            <div class="popover-field">
              <span>{{ t("terminals.spareInsert.numberMode") }}</span>
              <span class="popover-radios">
                <label class="popover-radio" :title="t('terminals.spareInsert.modeShiftHint')">
                  <input v-model="spareRenumberFollowing" type="radio" :value="true" />
                  {{ t("terminals.spareInsert.modeShift") }}
                </label>
                <label class="popover-radio" :title="t('terminals.spareInsert.modeKeepHint')">
                  <input v-model="spareRenumberFollowing" type="radio" :value="false" />
                  {{ t("terminals.spareInsert.modeKeep") }}
                </label>
              </span>
            </div>
            <div v-if="sparePreview" class="popover-preview">
              <span>{{ t("terminals.spareInsert.previewLabel") }}</span>
              <div class="popover-box" :class="{ invalid: spareIssue !== null }">
                <span class="map">{{ blockName(sparePreview.symbolFrom) }} → {{ blockName(sparePreview.symbolTo) }}</span>
                <span class="mono map">
                  {{
                    t("terminals.spareInsert.previewLine", {
                      position: spareAfter === null ? t("terminals.spareInsert.positionEnd") : t("terminals.spareInsert.positionAfter", { after: spareAfter }),
                      count: spareCount,
                      labels: sparePreview.spareLabels.join(","),
                    })
                  }}
                </span>
              </div>
            </div>
            <div v-if="spareIssue" class="popover-issue">
              <TriangleAlert :size="12" class="issue-icon" />
              <span>{{ spareIssueText }}</span>
            </div>
            <div v-if="spareError" class="popover-issue">
              <TriangleAlert :size="12" class="issue-icon" />
              <span>{{ spareError }}</span>
            </div>
            <div class="popover-note">{{ t("terminals.spareInsert.note") }}</div>
            <div class="popover-actions">
              <button class="btn primary" :disabled="terminals.busy || spareIssue !== null" @click="applySpare">
                {{ t("terminals.spareInsert.apply") }}
              </button>
              <button class="btn secondary" @click="cancelSpare">
                {{ t("terminals.spareInsert.cancel") }}
              </button>
            </div>
          </div>
        </div>
        <div class="popover-anchor">
          <button class="tool" :disabled="!terminals.entityId" @click="partPop.toggle()">
            <Package :size="12" class="tool-icon" />
            {{ t("terminals.assignPart.button") }}
          </button>
          <template v-if="partPop.open.value">
            <div class="backdrop" @click="partPop.close()" />
            <div v-keep-inside class="popover wide" @click.stop>
              <div class="popover-title">{{ t("terminals.assignPart.title") }}</div>
              <div class="popover-desc">{{ t("terminals.assignPart.description") }}</div>
              <input
                v-model="partQuery"
                type="search"
                class="popover-input full"
                :placeholder="t('terminals.assignPart.search')"
              />
              <div class="popover-note">{{ t("terminals.assignPart.results", { count: partResults.length }) }}</div>
              <div class="part-list">
                <button
                  v-for="p in partResults"
                  :key="p.part_no"
                  class="part-row"
                  :class="{ picked: partPicked?.part_no === p.part_no, current: terminals.partNo === p.part_no }"
                  @click="partPicked = p"
                >
                  <span class="mono">{{ p.part_no }}</span>
                  <span class="kind">{{ terminalKindLabel(p.terminal_kind) }}<span v-if="p.terminal_kind" class="mono muted"> {{ p.terminal_kind }}</span></span>
                  <span class="muted">{{ p.maker }}</span>
                </button>
                <div v-if="partResults.length === 0" class="popover-note">{{ t("terminals.assignPart.empty") }}</div>
              </div>
              <div v-if="partError" class="popover-issue">
                <TriangleAlert :size="12" class="issue-icon" />
                <span>{{ partError }}</span>
              </div>
              <div class="popover-note">{{ t("terminals.assignPart.hint") }}</div>
              <div class="popover-actions">
                <button class="btn primary" :disabled="terminals.busy || !partPicked" @click="applyPart">
                  {{ t("terminals.assignPart.apply") }}
                </button>
                <button class="btn secondary" @click="partPop.close()">{{ t("terminals.assignPart.cancel") }}</button>
              </div>
            </div>
          </template>
        </div>
        <div class="popover-anchor">
          <button class="tool" :disabled="!terminals.entityId" @click="accPop.toggle()">
            <Puzzle :size="12" class="tool-icon" />
            {{ t("terminals.accessory.button") }}
          </button>
          <template v-if="accPop.open.value">
            <div class="backdrop" @click="accPop.close()" />
            <div v-keep-inside class="popover wide" @click.stop>
              <div class="popover-title">{{ t("terminals.accessory.title") }}</div>
              <div class="popover-desc">{{ t("terminals.accessory.description") }}</div>
              <div class="acc-table">
                <span class="acc-head">{{ t("terminals.accessory.position") }}</span>
                <span class="acc-head">{{ t("terminals.accessory.kind") }}</span>
                <span class="acc-head">{{ t("terminals.accessory.partNo") }}</span>
                <span />
                <template v-for="(row, i) in accessoryRows" :key="i">
                  <select v-model="row.position" class="popover-input full">
                    <option v-for="pos in accessoryPositions" :key="pos" :value="pos">
                      {{ pos === ACCESSORY_END ? t("terminals.accessory.positionEnd") : t("terminals.accessory.positionBefore", { terminal: pos }) }}
                    </option>
                  </select>
                  <select v-model="row.kind" class="popover-input full">
                    <option v-for="k in ACCESSORY_KINDS" :key="k" :value="k">{{ t(`terminals.accessoryKind.${k}`) }}</option>
                  </select>
                  <input v-model="row.partNo" type="text" class="popover-input full mono" />
                  <button class="icon-btn" :title="t('terminals.accessory.removeRow')" @click="removeAccessoryRow(i)">
                    <Trash2 :size="11" />
                  </button>
                </template>
              </div>
              <button class="btn secondary add-row" @click="addAccessoryRow">
                <Plus :size="11" /> {{ t("terminals.accessory.addRow") }}
              </button>
              <div v-if="unknownAccessoryParts.length > 0" class="popover-issue warn">
                <TriangleAlert :size="12" class="issue-icon" />
                <span>{{ t("terminals.accessory.unknownPart", { partNo: unknownAccessoryParts.join(", ") }) }}</span>
              </div>
              <div v-if="terminals.accessoryIssues.length > 0" class="popover-issue warn">
                <TriangleAlert :size="12" class="issue-icon" />
                <span>{{ t("terminals.accessory.skipped", { items: terminals.accessoryIssues.map((i) => i.text).join(", ") }) }}</span>
              </div>
              <div v-if="accessoryError" class="popover-issue">
                <TriangleAlert :size="12" class="issue-icon" />
                <span>{{ accessoryError }}</span>
              </div>
              <div class="popover-note">{{ t("terminals.accessory.hint") }}</div>
              <div class="popover-note">{{ t("terminals.accessory.bomNote") }}</div>
              <div class="popover-actions">
                <button class="btn primary" :disabled="terminals.busy" @click="applyAccessoryRows">
                  {{ t("terminals.accessory.apply") }}
                </button>
                <button class="btn secondary" @click="accPop.close()">{{ t("terminals.accessory.cancel") }}</button>
              </div>
            </div>
          </template>
        </div>
        <span class="tool-sep" />
        <button class="tool" :disabled="!terminals.deviceContent" @click="splitOpen = true">
          <Scissors :size="12" class="tool-icon" />
          {{ t("terminals.split.button") }}
        </button>
        <button class="tool" :disabled="!terminals.entityId" @click="gotoTerminal">
          <Unplug :size="12" class="tool-icon" />
          {{ t("terminals.goto") }}
        </button>
      </div>

      <div class="body">
        <div class="grid">
          <div class="row head">
            <div class="cell no">{{ t("terminals.col.no") }}</div>
            <div class="cell target">{{ t("terminals.col.external") }}</div>
            <div class="cell cable">{{ t("terminals.col.externalCable") }}</div>
            <div class="cell jumper">{{ t("terminals.col.jumper") }}</div>
            <div class="cell terminal">{{ t("terminals.col.terminal") }}</div>
            <div v-if="terminals.hasLevels" class="cell level">{{ t("terminals.col.level") }}</div>
            <div class="cell target">{{ t("terminals.col.internal") }}</div>
            <div class="cell wire-no">{{ t("terminals.col.wireNo") }}</div>
            <div class="cell wire">{{ t("terminals.col.wire") }}</div>
            <div class="cell place">{{ t("terminals.col.place") }}</div>
            <div class="cell status">{{ t("terminals.col.status") }}</div>
          </div>
          <div v-if="terminals.rows.length === 0" class="empty">{{ t("terminals.noBlocks") }}</div>
          <div
            v-for="r in terminals.rows"
            :key="r.terminal"
            class="row"
            :class="{ selected: r.selected }"
            :title="t('terminals.gotoHint')"
            @click="clickRow(r.terminal, $event)"
            @dblclick="gotoTerminal"
          >
            <div class="cell no mono">{{ r.no }}</div>
            <div class="cell target mono">{{ r.external }}</div>
            <div class="cell cable mono">{{ r.externalCable }}</div>
            <div class="cell jumper" :title="jumperText(r)">{{ jumperText(r) }}</div>
            <div class="cell terminal mono strong">{{ r.terminal }}</div>
            <div v-if="terminals.hasLevels" class="cell level mono">{{ r.level }}</div>
            <div class="cell target mono">{{ r.internal }}</div>
            <div class="cell wire-no mono">{{ r.wireNo }}</div>
            <div class="cell wire">{{ wireCellText(r.wire) }}</div>
            <div class="cell place">{{ placeText(r) }}</div>
            <div class="cell status">
              <span v-if="r.spare" class="badge">{{ t("terminals.spare") }}</span>
              <span v-if="r.swapped" class="badge">{{ t("terminals.swapped") }}</span>
            </div>
          </div>
        </div>
        <p class="caption">{{ t("terminals.hint") }}</p>
        <p v-if="terminals.error" class="error">{{ terminals.error }}</p>
      </div>

      <TerminalCheckList :diagnostics="terminals.diagnostics ?? []" />

      <div class="footer">
        <button class="btn secondary" :disabled="!terminals.entityId" @click="runCheck">
          <ShieldCheck :size="13" />
          {{ t("terminals.check") }}
        </button>
        <span class="check-result" :class="checkTone(terminals.diagnostics)">
          {{ checkText }}
        </span>
        <span class="spacer" />
        <button class="btn secondary" :disabled="!terminals.entityId" @click="generateDiagram">
          {{ t("terminals.generateDiagram") }}
        </button>
        <button class="btn primary" :disabled="!terminals.entityId" @click="generateChart">
          {{ t("terminals.generateChart") }}
        </button>
      </div>
    </div>
    <StripSplitDialog :open="splitOpen" @close="splitOpen = false" />
  </div>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  background: var(--scrim);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 100;
}
.dialog {
  width: min(1040px, 96vw);
  max-height: 90vh;
  background: var(--ribbon-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 8px;
  box-shadow: var(--shadow-panel-lg);
  display: flex;
  flex-direction: column;
  /* ツールバーのポップオーバーがダイアログの外へ出るので overflow: hidden にしない。角は上下の帯で丸める */
}
.titlebar { border-radius: 7px 7px 0 0; }
.footer { border-radius: 0 0 7px 7px; }

/* --- タイトルバー --- */
.titlebar {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 12px;
  background: var(--palette-head);
  flex: none;
}
.title { font-size: 12px; font-weight: 600; color: var(--ui-text); }
.spacer { flex: 1; }
.picker {
  background: var(--card-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 4px;
  padding: 4px 8px;
  font-size: 11px;
  color: var(--ui-text);
}
.close {
  border: none;
  background: transparent;
  color: var(--ui-muted);
  display: flex;
  cursor: pointer;
  padding: 0;
}

/* --- ツールバー --- */
.toolbar {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  padding: 8px 12px;
  border-bottom: 1px solid var(--ribbon-line);
  flex: none;
}
.tool {
  display: flex;
  align-items: center;
  gap: 5px;
  background: var(--card-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 4px;
  padding: 4px 10px;
  font-size: 11px;
  color: var(--ui-text);
  cursor: pointer;
}
.tool:hover:not(:disabled) { background: var(--hover-bg); }
.tool:disabled { opacity: 0.45; cursor: default; }
.tool-icon { color: var(--ribbon-icon); }
.tool-sep { width: 1px; align-self: stretch; background: var(--ribbon-line); margin: 0 2px; }
.sort-label {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: 11px;
  color: var(--ui-muted);
}
.sort-picker { padding: 3px 6px; font-size: 11px; }

/* --- 採番ポップオーバー --- */
.popover-anchor { position: relative; display: flex; }
.popover {
  position: absolute;
  top: calc(100% + 6px);
  left: 0;
  z-index: 10;
  display: flex;
  flex-direction: column;
  gap: 8px;
  width: 248px;
  max-height: calc(100vh - 8px);
  overflow-y: auto;
  padding: 10px;
  background: var(--card-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 6px;
  box-shadow: var(--shadow-panel-lg);
}
.popover-title { font-size: 11px; font-weight: 600; color: var(--ui-text); }
.popover.wide { width: 420px; }
.popover-input.full { width: 100%; box-sizing: border-box; }
.backdrop { position: fixed; inset: 0; z-index: 9; }
.part-list { display: flex; flex-direction: column; max-height: 180px; overflow-y: auto; border: 1px solid var(--ribbon-line); border-radius: 4px; }
.part-row {
  display: grid;
  grid-template-columns: 1.1fr 1.4fr 0.8fr;
  gap: 6px;
  align-items: center;
  padding: 4px 6px;
  font-size: 11px;
  text-align: left;
  background: none;
  border: none;
  border-bottom: 1px solid var(--ribbon-line);
  color: var(--ui-text);
  cursor: pointer;
}
.part-row:hover { background: var(--hover-bg); }
.part-row.picked { background: var(--sel-blue); outline: 1px solid var(--acad-blue); }
.part-row .muted { color: var(--ui-muted); }
.part-row .kind .muted { margin-left: 4px; }
.acc-table { display: grid; grid-template-columns: 0.9fr 1.5fr 1fr 20px; gap: 4px 6px; align-items: center; }
.acc-head { font-size: 10px; color: var(--ui-muted); }
.add-row { align-self: flex-start; display: flex; align-items: center; gap: 4px; }
.icon-btn { display: flex; align-items: center; justify-content: center; background: none; border: none; color: var(--ui-muted); cursor: pointer; }
.popover-issue.warn { color: var(--warn-fg); }
.popover-issue.info { background: var(--info-bg); color: var(--info-fg); }

.popover-field {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  font-size: 11px;
  color: var(--ui-muted);
}
.popover-input {
  width: 96px;
  background: var(--input-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 4px;
  padding: 3px 6px;
  font-size: 11px;
  color: var(--ui-text);
}
.popover-desc { font-size: 10px; color: var(--ui-muted); }
.popover-radios { display: flex; gap: 10px; }
.popover-radio { display: flex; align-items: center; gap: 4px; font-size: 11px; color: var(--ui-text); }
.popover-radio input { margin: 0; }
.popover-preview {
  display: flex;
  flex-direction: column;
  gap: 2px;
  font-size: 10px;
  color: var(--ui-muted);
  padding-top: 4px;
  border-top: 1px solid var(--ribbon-line);
}
.popover-preview .mono { color: var(--ui-text); word-break: break-all; }
.popover-box {
  display: flex;
  flex-wrap: wrap;
  gap: 2px 10px;
  max-height: 88px;
  overflow-y: auto;
  padding: 4px 6px;
  background: var(--input-bg);
  border-radius: 4px;
}
.popover-box.invalid { background: var(--err-bg); }
.popover-box.invalid .map { color: var(--err-fg); }
.jumper-follow { padding-top: 2px; }
.popover-issue {
  display: flex;
  align-items: flex-start;
  gap: 4px;
  padding: 5px 6px;
  border-radius: 4px;
  background: var(--err-bg);
  color: var(--err-fg);
  font-size: 10px;
}
.popover-issue .issue-icon { flex: none; margin-top: 1px; }
.popover-note { font-size: 10px; color: var(--ui-muted); }
.popover-actions { display: flex; justify-content: flex-end; gap: 6px; }
.popover-actions .btn { min-width: 0; padding: 4px 12px; }

/* --- 段数ステッパー (デザインシステムの共通ステッパー。SymbolPickerDialogと同じ見た目) --- */
.stepper {
  display: flex;
  align-items: center;
  background: var(--input-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 8px;
  overflow: hidden;
}
.step {
  width: 22px;
  height: 24px;
  border: none;
  background: transparent;
  color: var(--ui-muted);
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}
.step:hover:not(:disabled) { background: var(--hover-bg); }
.step:disabled { opacity: 0.4; cursor: default; }
.step-value {
  width: 36px;
  height: 24px;
  border: none;
  border-left: 1px solid var(--ribbon-line);
  border-right: 1px solid var(--ribbon-line);
  background: var(--card-bg);
  text-align: center;
  font-family: var(--mono-font);
  font-size: 12px;
  font-weight: 600;
  color: var(--ui-text);
  outline: none;
}

/* --- 本体グリッド --- */
.body {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 12px;
  overflow-y: auto;
}
.grid {
  background: var(--card-bg);
  border: 1px solid var(--ribbon-line);
  border-radius: 4px;
  overflow: hidden;
}
.row {
  display: flex;
  align-items: stretch;
  border-bottom: 1px solid var(--ribbon-line);
  cursor: default;
}
.row:last-child { border-bottom: none; }
.row:not(.head):hover { background: var(--hover-bg); }
.row.head { background: var(--input-bg); }
.row.head .cell {
  font-size: 10px;
  font-weight: 600;
  color: var(--ui-placeholder);
  padding: 6px 8px;
}
.row.selected { background: var(--sel-blue); }
.cell {
  display: flex;
  align-items: center;
  padding: 5px 8px;
  font-size: 11px;
  color: var(--ui-text);
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}
.cell.no { width: 40px; flex: none; }
.cell.target { width: 128px; flex: none; }
.cell.cable { width: 104px; flex: none; }
.cell.jumper { width: 104px; flex: none; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.cell.place { width: 124px; flex: none; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.cell.terminal { width: 56px; flex: none; }
.cell.level { width: 32px; flex: none; }
.cell.wire-no { width: 60px; flex: none; }
.cell.wire { flex: 1; min-width: 0; }
.cell.status { width: 64px; flex: none; }
.mono { font-family: var(--mono-font); }
.strong { font-weight: 600; }
.badge {
  font-size: 10px;
  color: var(--ui-muted);
  background: var(--hover-bg);
  border-radius: 999px;
  padding: 1px 7px;
}
.empty {
  padding: 12px 8px;
  font-size: 11px;
  color: var(--ui-muted);
}
.caption { margin: 0; font-size: 10px; line-height: 15px; color: var(--ui-muted); }
.error { margin: 0; font-size: 11px; color: var(--err-fg); }

/* --- フッタ --- */
.footer {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 12px;
  border-top: 1px solid var(--ribbon-line);
}
.check-result { font-size: 10px; color: var(--ui-muted); }
.check-result.ok { color: var(--ok-fg); }
.check-result.error { color: var(--err-fg); }
.check-result.warning { color: var(--warn-fg); }
.btn {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-width: 72px;
  border-radius: 4px;
  padding: 5px 14px;
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
}
.btn:disabled { opacity: 0.5; cursor: default; }
.btn.primary { background: var(--acad-blue); border: 1px solid var(--acad-blue); color: var(--card-bg); }
.btn.secondary { background: var(--card-bg); border: 1px solid var(--ribbon-line); color: var(--ui-text); }
.btn.secondary:hover:not(:disabled) { background: var(--hover-bg); }
</style>
