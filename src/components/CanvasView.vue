<script setup lang="ts">
import { computed, inject, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { labelPlaces } from "../canvas/labelPlacement";
import { renderSheet } from "../canvas/renderer";
import { backingSize } from "../canvas/viewport";
import type { WheelInput } from "../canvas/wheel";
import { onFrameImageLoaded } from "../canvas/frameImages";
import { setActiveStrokeFont, strokeFontLoader, textPenOf, textSpacingOf, textStretchOf } from "../canvas/strokeFont";
import { AgentOverlay, patchOverlayTargets } from "../canvas/agentOverlay";
import type { EditorController } from "../tools/controller";
import { ipc, type Entity, type Patch, type Wire } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useChatStore, type ChatToolCall } from "../stores/chat";
import { useUiStore } from "../stores/ui";
import { useVariantsStore } from "../stores/variants";
import { usePrintedLengthsStore } from "../stores/printedLengths";
import { useWireNumberLabelsStore } from "../stores/wireNumberLabels";
import ChatPanel from "./chat/ChatPanel.vue";
import SearchBar from "./SearchBar.vue";
import SurferPopup from "./SurferPopup.vue";
import WireContextMenu from "./WireContextMenu.vue";
import { wireMenuItems, type WireMenuItem } from "./wireNumberStates";
import { useWireNumbersStore } from "../stores/wireNumbers";
import { useConnectionsStore } from "../stores/connections";
import SimContextMenu from "./SimContextMenu.vue";
import { shownReference } from "../canvas/deviceTag";
import { simMenuItems, type SimMenuItem } from "../canvas/simMenu";
import { useSurferStore } from "../stores/surfer";
import { useSimulationStore } from "../stores/simulation";
import { formatProbe } from "../canvas/simOverlay";
import { useI18n } from "vue-i18n";

const store = useDocumentStore();
const wireNumbers = useWireNumberLabelsStore();
const printedLengths = usePrintedLengthsStore();
const chat = useChatStore();
const ui = useUiStore();
const surfer = useSurferStore();
const variants = useVariantsStore();
const sim = useSimulationStore();
const { t } = useI18n();

// シミュレーション結果のプローブ (マウスを乗せた電線・部品の値)。
const probe = ref<{ x: number; y: number; text: ReturnType<typeof formatProbe>; name: string; unknown: boolean } | null>(null);

function updateProbe(p: { x: number; y: number }) {
  if (!sim.overlay) {
    probe.value = null;
    return;
  }
  const id = controller.hitTest(controller.vp.toWorld(p));
  const load = id ? sim.loadOf(id) : null;
  if (!id || !load) {
    probe.value = null;
    return;
  }
  const e = store.activeSheet?.entities[id];
  const name = e && e.kind === "symbol" ? shownReference(store.project, e) || e.symbol_id : t("simulation.wire");
  probe.value = { x: p.x + 14, y: p.y + 14, text: formatProbe(load, t("simulation.none")), name, unknown: sim.currentUnknown(id) };
}

// シミュレーションの右クリックメニュー (パネルが開いているときだけ)。
const simMenu = ref<{ x: number; y: number; items: SimMenuItem[] } | null>(null);

function onContextMenu(e: MouseEvent) {
  simMenu.value = null;
  // 配線・折れ線の作図中の右クリックは「確定」(メニューは出さない)
  if (controller.onRightClick()) return;
  wireMenu.value = null;
  const sheet = store.activeSheet;
  if (!sheet) return;
  const p = toLocal(e);
  const world = controller.vp.toWorld(p);
  // シミュレーションのパネルが開いている間は、そのメニューを優先する
  if (sim.panelOpen) {
    const items = simMenuItems(controller.hitTest(world), sheet, store.resolveInstance, world, sim.selectedCase, store.project);
    if (items.length) simMenu.value = { x: p.x, y: p.y, items };
    return;
  }
  const id = controller.hitTest(world);
  if (!id || sheet.entities[id]?.kind !== "wire" || !store.project) return;
  if (!store.selection.has(id)) store.selection = new Set([id]);
  wireMenu.value = { x: p.x, y: p.y, items: wireMenuItems(store.project, selectedWires(), wireNumbers.groups) };
}

const wireMenu = ref<{ x: number; y: number; items: WireMenuItem[] } | null>(null);
const numbering = useWireNumbersStore();

function selectedWires(): Wire[] {
  const sheet = store.activeSheet;
  if (!sheet) return [];
  return [...store.selection]
    .map((id) => sheet.entities[id])
    .filter((e): e is Extract<Entity, { kind: "wire" }> => e?.kind === "wire");
}

async function onWireMenuPick(item: WireMenuItem) {
  wireMenu.value = null;
  const sheet = store.activeSheet;
  if (!sheet) return;
  if (item.kind === "connections") void useConnectionsStore().open(sheet.id, selectedWires()[0].id);
  else if (item.kind === "edit") numbering.focusRequest++;
  else if (item.kind === "auto") numbering.openFor(sheet, selectedWires().map((w) => w.id));
  else {
    const state = item.kind === "fix" ? "issued" : "manual";
    await store.execute({ type: "set_wire_number_state", ids: item.ids, state }).catch((err) => ui.log(String(err), "error"));
  }
}

function onSimMenuPick(item: SimMenuItem) {
  simMenu.value = null;
  if (item.kind === "short_wire") void sim.addFault({ kind: "short", target: { wire_id: item.wireId } });
  else if (item.kind === "open_wire") void sim.addFault({ kind: "open", wire_id: item.wireId });
  else if (item.kind === "short_pin") void sim.addFault({ kind: "short", target: { entity_id: item.entityId, pin: item.pin } });
  else if (item.kind === "operate" || item.kind === "release") void sim.setOperated(item.reference, item.kind === "operate");
  else if (item.kind === "open_switch" || item.kind === "close_switch") void sim.setOpenSwitch(item.reference, item.kind === "open_switch");
  else void sim.removeFault(item.fault);
}

function onCanvasPointerMove(e: PointerEvent) {
  const p = toLocal(e);
  controller.onPointerMove(p, e);
  updateProbe(p);
}

// 左ドックのエージェントタブが開いている間は入力欄が二重になるので浮きカードを出さない。
const dockChatOpen = computed(() => chat.panelOpen === "expanded" || ui.leftPanelTab === "chat");
const controller = inject<EditorController>("controller")!;
const canvasRef = ref<HTMLCanvasElement | null>(null);
const wrapRef = ref<HTMLDivElement | null>(null);
let observer: ResizeObserver | null = null;
let raf = 0;

// エージェント編集オーバーレイ。ストリーミング中だけアニメーションを回す。
const overlay = new AgentOverlay();
let overlayRaf = 0;

// 文字の置き場所。図面が変わったときだけ計算し直す (描くたびには計算しない)。
// ドラッグ中は図面が変わらないので、文字は離したときに1回だけ動く。
// 文字の幅は書体で変わるので、書体を切り替えたときも計算し直す。
const fontChanges = ref(0);
const places = computed(() => {
  void fontChanges.value;
  const sheet = store.activeSheet;
  if (!sheet) return undefined;
  const annotations = store.sheetAnnotations;
  return labelPlaces(printedLengths.sheet ?? sheet, store.symbolDefs, {
    contactMaps: annotations?.relay.contactMaps,
    deviceBlocks: annotations?.relay.deviceBlocks,
    deviceXrefs: annotations?.deviceXrefs,
    labelXrefs: annotations?.xrefs,
    numberGroups: wireNumbers.groups,
    everyWireNumber: store.project?.wire_numbering?.show === "every_wire",
    frame: store.frameTemplate,
    jumperMarks: annotations?.jumperMarks,
    wireParts: store.project?.wire_parts,
  });
});

function draw() {
  raf = 0;
  const canvas = canvasRef.value;
  const sheet = store.activeSheet;
  if (!canvas || !sheet) return;
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  // 描画は画面上の大きさ (CSS px) の座標で行い、高解像度ディスプレイの分は変換で拡大する
  ctx.setTransform(pixelRatio, 0, 0, pixelRatio, 0, 0);
  const now = Date.now();
  const regions = overlay.activeRegions(now);
  const annotations = store.sheetAnnotations;
  controller.movedCaptions = places.value?.captions;
  renderSheet(ctx, printedLengths.sheet ?? sheet, store.symbols, controller.vp, {
    wireNumberGroups: wireNumbers.groups,
    wireNumberEveryWire: store.project?.wire_numbering?.show === "every_wire",
    labelPlaces: places.value,
    selection: store.selection,
    hidden: ui.hiddenViewClasses,
    cursor: controller.cursorScreen,
    // チップ・パルスは実際に編集領域があるときだけ出す(テキスト応答だけのターンでは出さない)
    agent: regions.length > 0 ? { regions, active: chat.anyStreaming } : undefined,
    // 自動注記 (シート間XRef「/2.B3」・コイル⇔接点クロスリファレンス・実機ブロック・
    // デバイス単位XRef)。ドキュメントが変わったときだけ計算し直すストアのgetterを引く
    // (毎フレームでプロジェクト全体を走査しない)
    xrefs: annotations?.xrefs,
    relay: annotations?.relay,
    deviceXrefs: annotations?.deviceXrefs,
    jumperMarks: annotations?.jumperMarks,
    mateLinks: annotations?.mateLinks,
    // 図枠テンプレート (M4 §9) と表題欄バインドの文脈。差し替えは全シートへ効く
    frame: store.frameTemplate,
    bind: store.bindContextFor(sheet),
    // 電線品番凡例ブロック (G9残) の品番引き当てに使うプロジェクトの電線品番表
    wireParts: store.project?.wire_parts,
    // 盤の銘板の1行目を回路図の説明に追従させる
    deviceDescriptions: annotations?.deviceDescriptions,
    // シミュレーション結果の重ね表示 (パネルが開いていて、計算したシートを見ているときだけ)
    sim: sim.overlay ?? undefined,
  });
  controller.renderPreview(ctx);
}

function scheduleDraw() {
  if (!raf) raf = requestAnimationFrame(draw);
}

// --- オーバーレイの駆動 -----------------------------------------------------

/** アニメーションを続ける必要があるか(編集領域が残っている間だけ回す)。 */
function overlayRunning(): boolean {
  return overlay.hasActive();
}

function overlayTick() {
  overlayRaf = 0;
  draw();
  if (overlayRunning()) overlayRaf = requestAnimationFrame(overlayTick);
}

function startOverlayAnimation() {
  if (!overlayRaf) overlayRaf = requestAnimationFrame(overlayTick);
}

/**
 * 実行中の全会話のターンと、その会話の編集オーバーレイ色。
 *
 * 並列エージェントでは開いていない会話も同時に編集するので、開いている会話だけ
 * ではなく走っている会話をすべて見る(色で会話を見分ける)。
 */
function runningTurns(): { color: string; calls: ChatToolCall[] }[] {
  const colors = chat.conversationColors;
  return chat.conversations
    .filter((c) => chat.running[c.id])
    .map((c) => ({
      color: colors[c.id],
      calls: c.messages.filter((m) => m.streaming).flatMap((m) => m.tool_calls),
    }));
}

/** ストリーミング中のターンのツール呼び出しを取り込む。 */
function syncToolCalls() {
  for (const { color, calls } of runningTurns()) {
    for (const call of calls) {
      if (call.status === "running") {
        overlay.noteToolStart(call.tool, call.input, { id: call.id, color, sheet: store.activeSheet });
      } else {
        overlay.noteToolFinish(call.id || call.tool);
      }
    }
  }
  startOverlayAnimation();
}

watch(
  () =>
    runningTurns()
      .map(({ color, calls }) => `${color}:${calls.map((c) => `${c.id}:${c.status}`).join(",")}`)
      .join("|"),
  () => syncToolCalls(),
);

watch(
  () => chat.anyStreaming,
  (streaming) => {
    if (streaming) syncToolCalls();
    // 全ターン終了時は進行中の領域を畳む(完了イベントが来なかった場合の保険)
    else overlay.finishAll();
    startOverlayAnimation();
  },
);

// エージェントのターン中に届いたpatchの対象要素も編集箇所として光らせる。
// (document storeは書き換えず、適用済みpatchを覗くだけ)
// 表示中のシートの編集だけを拾い、色は案の複製なら会話色(patchOverlayTargets)。
store.$onAction(({ name, args, after }) => {
  if (name !== "applyPatch") return;
  after(() => {
    if (!chat.anyStreaming) return;
    const patch = args[0] as Patch | undefined;
    if (!patch) return;
    const targets = patchOverlayTargets(patch, {
      activeSheetId: store.activeSheetId,
      runningIds: chat.runningIds,
      conversationColors: chat.conversationColors,
      variantConversationId: variants.conversationForSheet(store.activeSheetId),
    });
    for (const { entity, color } of targets) overlay.noteEntityUpserted(entity, { color, sheet: store.activeSheet });
    startOverlayAnimation();
  });
});

let fitted = false;
/** 画面1pxあたりの実ピクセル数 (Retinaなら2)。キャンバスの実サイズをこの倍率で持つ。 */
let pixelRatio = 1;
let ratioQuery: MediaQueryList | null = null;

function resize() {
  const canvas = canvasRef.value;
  const wrap = wrapRef.value;
  if (!canvas || !wrap) return;
  const size = backingSize(wrap.clientWidth, wrap.clientHeight, window.devicePixelRatio);
  pixelRatio = size.ratio;
  canvas.width = size.width;
  canvas.height = size.height;
  canvas.style.width = `${wrap.clientWidth}px`;
  canvas.style.height = `${wrap.clientHeight}px`;
  controller.viewSize = { w: wrap.clientWidth, h: wrap.clientHeight };
  if (!fitted && wrap.clientWidth > 0 && store.activeSheet) {
    controller.fitSheet();
    fitted = true;
  }
  scheduleDraw();
}

/** 別の解像度のディスプレイへ移ったら、キャンバスの実サイズを取り直す。 */
function watchPixelRatio() {
  ratioQuery?.removeEventListener("change", onPixelRatioChange);
  ratioQuery = window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
  ratioQuery.addEventListener("change", onPixelRatioChange);
}
function onPixelRatioChange() {
  resize();
  watchPixelRatio();
}

/** ホイールイベントから判定に要る値だけ取り出す (wheelDeltaY は標準外だが Chromium と WebKit が持つ)。 */
function wheelInput(e: WheelEvent): WheelInput {
  return {
    deltaX: e.deltaX,
    deltaY: e.deltaY,
    deltaMode: e.deltaMode,
    ctrlKey: e.ctrlKey,
    metaKey: e.metaKey,
    wheelDeltaY: (e as WheelEvent & { wheelDeltaY?: number }).wheelDeltaY,
    timeStamp: e.timeStamp,
  };
}

/**
 * WebKit のジェスチャイベント (標準外。macOS の WKWebView はトラックパッドのピンチをこれで届ける)。
 * 位置を持たない実装では、カーソルの位置を中心にする。
 */
function onGesture(e: Event, phase: "start" | "change") {
  const g = e as Event & { scale?: number; clientX?: number; clientY?: number };
  if (typeof g.scale !== "number") return;
  const at = typeof g.clientX === "number" && typeof g.clientY === "number" ? toLocal(g as MouseEvent) : null;
  controller.onPinch(at, { phase, scale: g.scale, timeStamp: e.timeStamp });
}

function toLocal(ev: PointerEvent | WheelEvent | MouseEvent) {
  const rect = canvasRef.value!.getBoundingClientRect();
  return { x: ev.clientX - rect.left, y: ev.clientY - rect.top };
}

/**
 * キャンバスの押下。**Alt(Option)+クリックは参照サーフィン** (spec §4): 押した要素の
 * 「同じものが図面のどこに出てくるか」をポップアップで出す。素のクリックは今までどおり
 * 選択・作画なので、既存の操作は変わらない。開くのはボタンを離したとき (`onPointerUp`)。
 */
/** Alt(Option) を押したまま押した位置。動かさずに離したら参照サーフィンを開く。 */
let altPress: { local: { x: number; y: number }; clientX: number; clientY: number } | null = null;
/** これ以上動いたらドラッグとみなす距離 (px)。 */
const ALT_CLICK_SLOP_PX = 3;

function onPointerDown(ev: PointerEvent) {
  const local = toLocal(ev);
  altPress = ev.altKey && ev.button === 0 ? { local, clientX: ev.clientX, clientY: ev.clientY } : null;
  surfer.close();
  canvasRef.value?.focus();
  canvasRef.value?.setPointerCapture(ev.pointerId);
  controller.onPointerDown(local, ev);
}

/**
 * ボタンを離した。Alt(Option) を押したまま動かさずに離したときだけ参照サーフィンを開く。
 * 動かしていれば、部品だけを動かす Alt+ドラッグ (配線は付いてこない) として扱う。
 */
async function onPointerUp(ev: PointerEvent) {
  const press = altPress;
  altPress = null;
  const local = toLocal(ev);
  await controller.onPointerUp();
  if (!press || !store.activeSheet) return;
  if (Math.hypot(local.x - press.local.x, local.y - press.local.y) > ALT_CLICK_SLOP_PX) return;
  const hit = controller.hitTest(controller.vp.toWorld(press.local));
  if (hit) await surfer.openAt(store.project, store.activeSheet.id, hit, { x: press.clientX, y: press.clientY });
}

onMounted(() => {
  controller.requestRedraw = scheduleDraw;
  // 図枠のロゴ画像は非同期に読み込まれる。読めたら描き直す
  onFrameImageLoaded(scheduleDraw);
  observer = new ResizeObserver(resize);
  if (wrapRef.value) observer.observe(wrapRef.value);
  resize();
  watchPixelRatio();
});

onBeforeUnmount(() => {
  // 書体はキャンバスの外 (プレビュー等) へ持ち越さない
  unmounted = true;
  setActiveStrokeFont(null, "half");
  observer?.disconnect();
  ratioQuery?.removeEventListener("change", onPixelRatioChange);
  if (raf) cancelAnimationFrame(raf);
  if (overlayRaf) cancelAnimationFrame(overlayRaf);
});

store.$subscribe(() => scheduleDraw());
// 表示クラス (レイヤ) の切替でも再描画する
watch(() => [...ui.hiddenViewClasses], () => scheduleDraw());

// プロジェクトの書体 (ストロークフォント)。字形は1つのidにつき1回だけ受け取り、読めたら描き直す。
// 読み込み前・失敗時はシステムの書体で描く (図面の中身は変わらない)。失敗した取得は覚えず、次の変更で取り直す。
const loadStrokeFont = strokeFontLoader((id) => ipc.getStrokeFont(id));
let unmounted = false;
watch(
  () => store.project?.text_font ?? null,
  async (tf) => {
    if (!tf) {
      setActiveStrokeFont(null, "half");
      fontChanges.value += 1;
      scheduleDraw();
      return;
    }
    const pending = loadStrokeFont(tf.id);
    const data = await pending;
    // 待っている間に閉じられた・設定が変わっていたら、何もしない (新しい設定の呼び出しに任せる)
    if (unmounted) return;
    const now = store.project?.text_font;
    if (!now || now.id !== tf.id || (now.latin ?? "half") !== (tf.latin ?? "half") || textPenOf(now) !== textPenOf(tf) || textSpacingOf(now) !== textSpacingOf(tf) || textStretchOf(now) !== textStretchOf(tf)) return;
    setActiveStrokeFont(data, tf.latin ?? "half", textPenOf(tf), textSpacingOf(tf), textStretchOf(tf));
    fontChanges.value += 1;
    scheduleDraw();
  },
  { immediate: true, deep: true },
);
watch(() => [sim.overlay, sim.showOnDrawing], () => scheduleDraw());

// シートの切り替え (表示位置の復元・描きかけの破棄) はコントローラが受ける。ここは描き直すだけ
watch(() => store.activeSheetId, () => scheduleDraw());
watch([() => wireNumbers.groups, () => printedLengths.lengths], () => scheduleDraw());
</script>

<template>
  <div ref="wrapRef" class="canvas-wrap">
    <canvas
      ref="canvasRef"
      tabindex="0"
      @pointerdown="onPointerDown"
      @pointermove="onCanvasPointerMove"
      @pointerup="onPointerUp"
      @pointerleave="() => { controller.cursorScreen = null; probe = null; controller.requestRedraw(); }"
      @wheel.prevent="(e) => controller.onWheel(toLocal(e), wheelInput(e))"
      @gesturestart.prevent="(e: Event) => onGesture(e, 'start')"
      @gesturechange.prevent="(e: Event) => onGesture(e, 'change')"
      @dblclick="() => controller.onDoubleClick()"
      @contextmenu.prevent="onContextMenu"
      @dragover.prevent
      @drop.prevent="(e) => void controller.dropPlacement(toLocal(e))"
    />
    <div v-if="probe" class="sim-probe" :style="{ left: probe.x + 'px', top: probe.y + 'px' }">
      <div class="sim-probe-name">{{ probe.name }}</div>
      <div>{{ t("simulation.current") }} <b>{{ probe.unknown ? t("simulation.none") : probe.text.amps }}</b></div>
      <div>{{ t("simulation.voltages") }} {{ probe.text.volts }}</div>
      <div v-if="probe.text.limit">{{ t("simulation.limit") }} {{ probe.text.limit }} ({{ probe.text.ratio }})</div>
    </div>
    <WireContextMenu v-if="wireMenu" v-bind="wireMenu" @pick="onWireMenuPick" @close="wireMenu = null" />
    <SimContextMenu v-if="simMenu" :x="simMenu.x" :y="simMenu.y" :items="simMenu.items" @pick="onSimMenuPick" @close="simMenu = null" />
    <SearchBar />
    <SurferPopup />
    <ChatPanel v-if="!dockChatOpen" />
  </div>
</template>

<style scoped>
.canvas-wrap {
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  position: relative;
}
.sim-probe {
  position: absolute;
  pointer-events: none;
  z-index: 5;
  padding: 4px 8px;
  border-radius: 4px;
  font-size: 11px;
  line-height: 1.5;
  white-space: nowrap;
  color: var(--canvas-chip-text);
  background: var(--canvas-chip-bg);
  border: 1px solid var(--canvas-chip-border);
}
.sim-probe-name {
  font-family: var(--mono-font);
  font-weight: 600;
}
canvas {
  display: block;
  outline: none;
  cursor: none;
}
</style>
