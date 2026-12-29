<script setup lang="ts">
// プロパティパレット (Pencilデザイン準拠): セクション見出し + ラベル列(灰)/値列(白)のグリッド。
import { ChevronDown, Pin } from "lucide-vue-next";
import { computed, inject, reactive, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { BLOCK_SYMBOL_ID } from "../canvas/dynamicSymbol";
import { harnessWireCount } from "../canvas/harness";
import { deviceDescriptions, dimensionGeometry, nameplateLines } from "../canvas/panelMarks";
import {
  SHAPE_STROKE_CHOICES,
  shapeUpdateCommand,
  type ShapePatch,
} from "../canvas/shapes";
import { panelUpdateCommand, railOfFootprint, type PanelPatch } from "../canvas/panelTools";
import { legendRows } from "../canvas/panel";
import { legendRows as wireLegendRows } from "../canvas/wireLegend";
import { autoWirePartNo, WIRE_COLORS } from "../canvas/wireParts";
import { useWireColorName } from "../composables/wireColorName";
import { type NetSite, xrefJumpTarget, xrefSites } from "../canvas/xref";
import { entityKindLabels } from "./entityKindLabels";
import { mechLinkText as formatMechLinkText } from "./mechLink";
import StripSymbolSection from "./StripSymbolSection.vue";
import DeviceAspectRows from "./DeviceAspectRows.vue";
import MultiProperties from "./MultiProperties.vue";
import { selectedEntities, targetGroups } from "./multiProperties";
import { selectionBadge } from "./multiText";
import { invalidAspect, productOf } from "./deviceReference";
import PartModelRow from "./PartModelRow.vue";
import DeviceReferenceRows from "./DeviceReferenceRows.vue";
import TerminalCapacityRow from "./TerminalCapacityRow.vue";
import DeviceUsageRow from "./DeviceUsageRow.vue";
import { referenceState, type ReferenceScope } from "./deviceReference";
import WireNumberPanel from "./WireNumberPanel.vue";
import { ipc } from "../ipc";
import type { Command, CoreEnd, Entity, TextColorToken } from "../ipc";
import { coreEndPin, coreEndSheet, isCable, isRunCable } from "../canvas/cable";
import { FUNCTION_LABEL_ATTR, TEXT_COLOR_TOKENS } from "../canvas/textStyle";
import { onEnter } from "../composables/composingKey";
import { WIRE_SQ_CHOICES } from "../stores/wireType";
import TextProperties from "./TextProperties.vue";
import { isDeviceBlock, relayRole } from "../canvas/relayXref";
import { MATES_WITH_ATTR, isConnectorInstance } from "../canvas/mate";
import { useBlockEditorStore } from "../stores/blockEditor";
import { portPinCount } from "../canvas/blockEditor";
import { useDocumentStore } from "../stores/document";
import { useUiStore } from "../stores/ui";
import type { EditorController } from "../tools/controller";
import {
  annotationTextCommand,
  harnessUpdateCommand,
  cableUpdateCommand,
  hasApplicableProperties,
  nameplateUpdateCommand,
  symbolDisplayName,
  wireUpdateCommand,
} from "./propertyCommands";
import { createSymbolApply } from "./symbolApply";
import ElectricalSection from "./ElectricalSection.vue";
import PotentialSection from "./PotentialSection.vue";
import { sameDef, storedDef } from "./potential";
import ConnectionSection from "./ConnectionSection.vue";
import { applyCableEdit, coresOverflow, spareCores } from "./cableCores";
import {
  MAX_ANNOTATION_TEXT_MM,
  MIN_ANNOTATION_TEXT_MM,
  annotationTextMm,
} from "../canvas/annotationText";

const store = useDocumentStore();
const ui = useUiStore();
const blockEditor = useBlockEditorStore();
const { t, locale } = useI18n();
const wireColorName = useWireColorName();
const controller = inject<EditorController>("controller")!;

const selected = computed<Entity | null>(() => {
  const sheet = store.activeSheet;
  if (!sheet || store.selection.size !== 1) return null;
  const [id] = [...store.selection];
  return sheet.entities[id] ?? null;
});

/** 複数選択の見出し (「3 個を選択」「配線 5 本」)。2個以上を選んでいなければnull。 */
const multiBadge = computed(() => {
  const list = selectedEntities(store.activeSheet, store.selection);
  return list.length > 1 ? selectionBadge(targetGroups(list), t) : null;
});

/** 「電気特性」を調べるシンボル (シンボルだけを選んでいるとき)。 */
const electrical = ref<InstanceType<typeof ElectricalSection> | null>(null);
const electricalIds = computed(() => {
  const sheet = store.activeSheet;
  const ids = [...store.selection];
  return sheet && ids.every((id) => sheet.entities[id]?.kind === "symbol") ? ids : [];
});

/** 電源か接地の印を選んでいるときの、印の種類とネット名。 */
const mark = computed(() => {
  const e = selected.value;
  if (e?.kind !== "symbol") return null;
  const def = store.resolveSymbol(e.symbol_id);
  if (!def) return null;
  const earth = def.id === "ground" || def.id === "earth_protective" || def.id === "frame_ground";
  if (!earth && !def.net_from_value && !def.net?.trim()) return null;
  return { kind: earth ? "potential.earthMark" : "potential.powerMark", name: (def.net_from_value ? e.value : (def.net ?? "")).trim() };
});
/** 「電位」を表示する要素 (ネットラベル、電源と接地の印、配線)。 */
const potential = ref<InstanceType<typeof PotentialSection> | null>(null);
const potentialTarget = computed(() => {
  const e = selected.value;
  if (e?.kind === "net_label" || e?.kind === "wire") return e;
  return e?.kind === "symbol" && mark.value ? e : null;
});

/** 選んでいるのが1本線の区間を持つケーブルか (芯の表に端A・端Bの列を出す)。 */
const selectedIsRun = computed(() => isCable(selected.value) && isRunCable(selected.value));

/** 芯の行き先の表記 (ピンは "USB1.2"、分岐の配線は「分岐の配線」、無ければ「—」)。 */
function coreEndText(end: CoreEnd | null | undefined): string {
  if (!end) return "—";
  const sheet = store.activeSheet;
  return (sheet ? coreEndPin(coreEndSheet(store.project, sheet, end), end, store.project) : null) ?? t("cable.endWire");
}

const sqValues = [0.2, ...WIRE_SQ_CHOICES];
/** ネットラベルのタグ向き (G3)。空 = 従来どおり文字だけ。 */
const tagDirs = [
  ["", "netLabel.tagNone"],
  ["left", "netLabel.tagLeft"],
  ["right", "netLabel.tagRight"],
] as const;

const buf = reactive({
  color: "red",
  sq: 0.75,
  part_no: "",
  length_m: "",
  reference: "",
  /** デバイスの機能 (=) と位置 (+)。 */
  function: "",
  location: "",
  scope: "all" as ReferenceScope,
  value: "",
  name: "",
  /** ハーネスの備考。 */
  note: "",
  /** 図形 (G10) の線色トークン・線幅mm・塗りトークン ("" = 塗らない)・破線。 */
  shapeStroke: "default" as TextColorToken,
  shapeWidth: 0.25,
  shapeFill: "" as TextColorToken | "",
  shapeDashed: false,
  /** ネットラベルのタグ向き ("" / "left" / "right")。 */
  tag: "",
  /** 注記を太字にするか (G4)。 */
  /** シンボルの機能ラベル (G4の第3テキスト欄)。 */
  functionLabel: "",
  /** リレーコイルの実機ブロック表示 (G7)。 */
  deviceBlock: false,
  /** 嵌合コネクタ対 (G14): 相手の参照記号。空 = 未宣言。 */
  mate: "",
  /** 盤の要素 (M4 §8): 外形・ダクト・フットプリントの寸法、レールの取付線と両端。 */
  w: "",
  h: "",
  rotation: 0,
  railY: "",
  railX1: "",
  railX2: "",
  /** シートの注記文字高 (mm。G20)。空欄 = 既定 (2.0mm)。数値入力欄なので数値も入る。 */
  annotationText: "" as string | number,
  /** 多芯ケーブル (M4 §5): 芯数・線径・シールド・接地・長さ (入力欄の文字列)。 */
  cableCores: "" as string | number,
  cableSq: "" as string | number,
  cableShield: false,
  cableGrounded: false,
  cableLength: "" as string | number,
  /** 盤の銘板 (M4 §8)。 */
  npLine1: "",
  npLine2: "",
  npText: "" as string | number,
  npPosition: "below" as "below" | "above",
  npFollow: false,
});

/**
 * 選択中のネットラベルの相手先 (同名ラベルが置かれている他シートの所在)。
 * 相手がいなければ空 (プロパティには「なし」と出す)。
 */
const xrefTargets = computed<NetSite[]>(() => {
  const sheet = store.activeSheet;
  const e = selected.value;
  if (!sheet || !store.project || e?.kind !== "net_label") return [];
  return xrefSites(store.project, sheet.id, e.name);
});

/** 相手先クリック: 相手のシートへ切り替えて、相手のラベルを選択+ズームする。 */
function jumpToXref(site: NetSite) {
  const { sheetId, entityIds } = xrefJumpTarget(site);
  if (store.activeSheetId !== sheetId) store.activeSheetId = sheetId;
  controller.reveal(entityIds);
  ui.log(t("xref.jumpLog", { address: site.address, sheet: site.sheet_name }));
}

/** 選択中のエンティティに対応するFreeCADオブジェクト (M5-2の対応付け。無ければnull)。 */
const mechLink = computed(() => {
  const e = selected.value;
  if (!e) return null;
  // 部品の対応付けの鍵はデバイスのid、配線は配線のid
  const key = (e.kind === "symbol" || e.kind === "footprint") && e.device ? e.device : e.id;
  return store.project?.mech_links?.find((l) => l.entity_id === key) ?? null;
});

/** 「3D対応付け」行の文面: オブジェクト名と、同期済みなら配置 (mm / deg)。 */
const mechLinkText = computed(() => formatMechLinkText(mechLink.value));

/** 選択中のハーネスが囲んでいる電線の本数 (幾何学的な内包で決まる)。 */
/**
 * 線色+線径から電線品番表 (G11) を引いた品番。品番欄が空のワイヤは、この品番で
 * 電線リストに載る。編集中の色・太さで引くので、選び直すとその場で変わる。
 */
const autoPartNo = computed(() =>
  selected.value?.kind === "wire" ? autoWirePartNo(store.project, buf.color, buf.sq) : "",
);

/** 選択中の寸法線の値 (部品の位置から決まる)。 */
const dimensionText = computed(() => {
  const sheet = store.activeSheet;
  const e = selected.value;
  return sheet && e?.kind === "dimension" ? (dimensionGeometry(sheet, e)?.text ?? "—") : "";
});

const harnessWires = computed(() => {
  const sheet = store.activeSheet;
  const e = selected.value;
  return sheet && e?.kind === "harness" ? harnessWireCount(sheet, e.id) : 0;
});

/** 「適用」を押した時点の入力欄の内容。 */
type Buffer = typeof buf;
/** ケーブルの入力欄の内容 (図面の値)。 */
function cableFields(e: Extract<Entity, { kind: "cable" | "run_cable" }>) {
  return {
    reference: e.reference,
    part_no: e.part_no,
    cableCores: String(e.core_count),
    cableSq: e.sq > 0 ? String(e.sq) : "",
    cableShield: e.shield != null,
    cableGrounded: e.shield?.grounded ?? false,
    cableLength: e.length_m != null ? String(e.length_m) : "",
  };
}
const numberPanel = ref<InstanceType<typeof WireNumberPanel> | null>(null);
/** 要素の種類ごとの、入力欄に出す図面の値。 */
function drawnFields(e: Entity): Partial<Buffer> {
  if (e.kind === "wire") {
    return { color: e.color, sq: e.sq, part_no: e.part_no ?? "", length_m: e.length_m?.toString() ?? "" };
  } else if (e.kind === "symbol") {
    const device = e.device ? store.project?.devices?.[e.device] : undefined;
    return {
      reference: productOf(store.project, e),
      function: device?.tag.function ?? "",
      location: device?.tag.location ?? "",
      scope: "all",
      value: e.value,
      functionLabel: e.attrs?.[FUNCTION_LABEL_ATTR] ?? "",
      deviceBlock: isDeviceBlock(e),
      mate: e.attrs?.[MATES_WITH_ATTR] ?? "",
    };
  } else if (e.kind === "net_label") {
    return { name: e.name, tag: e.attrs?.tag === "left" || e.attrs?.tag === "right" ? e.attrs.tag : "" };
  } else if (e.kind === "harness") {
    return { name: e.name ?? "", note: e.note ?? "" };
  } else if (e.kind === "nameplate") {
    // 説明に追従する銘板は、図面に描いている文字 (回路図の説明) をそのまま見せる
    const shown = store.activeSheet ? nameplateLines(store.activeSheet, e, deviceDescriptions(store.project)) : e.lines;
    return {
      npLine1: shown[0] ?? "",
      npLine2: shown[1] ?? "",
      npText: String(e.text_mm),
      npPosition: e.position,
      npFollow: e.follow_description,
      part_no: e.part_no,
    };
  } else if (isCable(e)) {
    return cableFields(e);
  } else if (e.kind === "shape") {
    return { shapeStroke: e.stroke, shapeWidth: e.stroke_width_mm, shapeFill: e.fill ?? "", shapeDashed: e.dashed };
  } else if (e.kind === "footprint") {
    return { reference: e.reference, part_no: e.part_no, w: String(e.w), h: String(e.h), rotation: e.rotation };
  } else if (e.kind === "panel_outline") {
    return { name: e.name ?? "", w: String(e.w), h: String(e.h) };
  } else if (e.kind === "duct") {
    return { w: String(e.w), h: String(e.h) };
  } else if (e.kind === "din_rail") {
    return { railY: String(e.y), railX1: String(e.x1), railX2: String(e.x2) };
  }
  return {};
}

/** 入力欄に最後に出した図面の値。これと違う欄だけが、利用者の入力した欄。 */
let drawn: Partial<Buffer> = {};
/** `now`のうち、`shown`から変えていない欄を`fresh`の値にする (数値の欄は数値を返すので、文字で比べる)。 */
function keepTyped<T extends Partial<Buffer>>(now: T, shown: Partial<Buffer>, fresh: Partial<Buffer>): T {
  const untouched = Object.entries(fresh).filter(([k]) => String(now[k as keyof Buffer]) === String(shown[k as keyof Buffer]));
  return { ...now, ...Object.fromEntries(untouched) };
}
watch(
  selected,
  (e) => {
    if (e) Object.assign(buf, (drawn = drawnFields(e)));
  },
  { immediate: true },
);
// 参照記号、機能、位置はデバイスが持つので、シンボルが変わらなくても変わる。入力した欄は残す
watch(
  () => (selected.value?.kind === "symbol" ? JSON.stringify(drawnFields(selected.value)) : ""),
  () => {
    const e = selected.value;
    if (e?.kind !== "symbol") return;
    const fresh = drawnFields(e);
    Object.assign(buf, keepTyped(buf, drawn, fresh));
    drawn = fresh;
  },
);

// 選択が無いときはシートのプロパティを出す。シートを切り替えたときも、undoや他の
// クライアントの編集でシートの設定が変わったときも、下書きを実際の値へ取り直す
watch(
  () => [store.activeSheetId, store.activeSheet?.annotation_text_mm] as const,
  ([, height]) => {
    buf.annotationText = height != null ? String(height) : "";
  },
  { immediate: true },
);

/** シートの注記文字高 (mm)。設定が無ければ既定値を表示に使う。 */
const sheetAnnotationText = computed(() => annotationTextMm(store.activeSheet));

/**
 * 注記文字高を確定する (G20)。範囲外・数値でない入力は送らずに下書きを戻す。
 * 配線注記・線番・ネットタグがまとめて新しい高さで描き直される。
 */
async function applyAnnotationText() {
  const sheetId = store.activeSheet?.id;
  const typed = buf.annotationText;
  await store.inOrder(async () => {
    const sheet = store.project?.sheets.find((s) => s.id === sheetId);
    if (!sheet) return;
    const command = annotationTextCommand(sheet, typed);
    if (!command) {
      // 待つ間に別のシートへ移っていたら、欄はそのシートのもの
      if (store.activeSheet?.id === sheetId) buf.annotationText = sheet.annotation_text_mm != null ? String(sheet.annotation_text_mm) : "";
      return;
    }
    await store.execute(command);
    ui.log(t("annotationText.changedLog", { height: annotationTextMm(store.project?.sheets.find((s) => s.id === sheetId)) }));
  });
}

/** 入力欄の文字を数値へ (空欄・文字はundefined = その欄は変えない)。 */
function num(text: string): number | undefined {
  const value = Number(text);
  return text.trim() === "" || Number.isNaN(value) ? undefined : value;
}

/** 盤の要素の編集内容 (種別ごとに使う欄だけが効く)。 */
function panelPatch(e: Entity, typed: Buffer): PanelPatch {
  switch (e.kind) {
    case "footprint":
      return { part_no: typed.part_no, w: num(typed.w), h: num(typed.h), rotation: typed.rotation };
    case "panel_outline":
      return { name: typed.name, w: num(typed.w), h: num(typed.h) };
    case "duct":
      return { w: num(typed.w), h: num(typed.h) };
    case "din_rail":
      return { y: num(typed.railY), x1: num(typed.railX1), x2: num(typed.railX2) };
    default:
      return {};
  }
}

/** 選択中のフットプリントが乗っているレール (無ければnull)。 */
const footprintRail = computed(() => {
  const sheet = store.activeSheet;
  const e = selected.value;
  if (!sheet || e?.kind !== "footprint") return null;
  return railOfFootprint(sheet, e);
});

/** 選択中の凡例表に並ぶ行数 (中身はシートのフットプリントから導出する)。 */
const legendRowCount = computed(() => {
  const sheet = store.activeSheet;
  return sheet ? legendRows(sheet).length : 0;
});

/** 選択中の電線品番凡例ブロックに並ぶ行数 (中身はシートの配線から導出する)。 */
const wireLegendRowCount = computed(() => {
  const sheet = store.activeSheet;
  return sheet ? wireLegendRows(sheet, store.project?.wire_parts).length : 0;
});

const applySymbol = createSymbolApply({
  find: (sheetId, entityId) => {
    const e = store.project?.sheets.find((s) => s.id === sheetId)?.entities[entityId];
    return e?.kind === "symbol" ? e : null;
  },
  resolve: (e) => store.resolveInstance(e),
  search: (q) => ipc.searchParts(q),
  execute: (command) => store.execute(command),
  executeBatch: (commands) => store.executeBatch(commands),
  inputs: (deviceId) => store.project?.devices?.[deviceId]?.electrical,
  log: (line, severity) => ui.log(line, severity),
  t: (key, values) => t(key, values ?? {}),
  project: () => store.project,
});

/** 参照記号がエラーのとき、またはシンボルかケーブルに変更が無いときは適用できない (画面32)。 */
const applyBlocked = computed(() => {
  const e = selected.value;
  // 誤りがある間は、欄の Enter やタグの向きの変更でも適用しない
  if (potential.value?.invalid) return true;
  if (isCable(e)) {
    // 数値の欄は数値を返すので、文字にして比べる。シールドがなければ、接地の欄は使わない
    const now = { ...buf, cableGrounded: buf.cableShield && buf.cableGrounded };
    return Object.entries(cableFields(e)).every(([key, value]) => String(now[key as keyof Buffer]) === String(value));
  }
  if (e?.kind !== "symbol" || !store.project) return false;
  const device = e.device ? store.project.devices?.[e.device] : undefined;
  const moved = buf.function.trim() !== (device?.tag.function ?? "") || buf.location.trim() !== (device?.tag.location ?? "");
  const state = referenceState(store.project, e, buf.reference, buf.scope, { function: buf.function, location: buf.location });
  if (state.error && (moved || buf.reference.trim() !== productOf(store.project, e))) return true;
  if (invalidAspect(buf.function) || invalidAspect(buf.location)) return true;
  if (electrical.value?.dirty || potential.value?.dirty) return false;
  return (
    !moved &&
    buf.reference === productOf(store.project, e) &&
    buf.value === e.value &&
    buf.functionLabel === (e.attrs?.[FUNCTION_LABEL_ATTR] ?? "") &&
    buf.deviceBlock === isDeviceBlock(e) &&
    buf.mate === (e.attrs?.[MATES_WITH_ATTR] ?? "")
  );
});

async function apply() {
  if (applyBlocked.value) return;
  const sheet = store.activeSheet;
  const picked = selected.value;
  if (!sheet || !picked) return;
  // 空白だけの名前は名前のないラベルになり、つながりが切れるので反映しない
  if (picked.kind === "net_label" && !buf.name.trim()) {
    buf.name = picked.name;
    ui.log(t("placeTools.blank.net_label"), "warning");
    return;
  }
  // 入力した内容は押した時点で控え、図面の内容は順番が来たときに読む (前の編集を打ち消さない)
  const typed: Buffer = { ...buf };
  const shown = drawn;
  const set = potential.value?.command() ?? null;
  const electric = picked.kind === "symbol" ? electrical.value?.pending() : undefined;
  const applied = store.inOrder(() => applyTo(sheet.id, picked.id, typed, shown, set, electric));
  // 線番はネット単位の属性なので、線番の欄が書く (同じ列で、この編集の次に送る)
  const numbered = picked.kind === "wire" ? numberPanel.value?.apply() : undefined;
  await applied;
  await numbered;
}

/** 控えた入力を図面へ書く。`inOrder`の中で呼ぶ。 */
async function applyTo(
  sheetId: string,
  entityId: string,
  input: Buffer,
  shown: Partial<Buffer>,
  potentialSet: Command | null,
  electric: ReturnType<InstanceType<typeof ElectricalSection>["pending"]> | undefined,
) {
  const electricCommands = (await electric?.commands()) ?? [];
  const sheet = store.project?.sheets.find((s) => s.id === sheetId);
  const e = sheet?.entities[entityId];
  if (!sheet || !e) return;
  // 入力していない欄は、待つ間に変わった図面の値のままにする
  const typed = keepTyped(input, shown, drawnFields(e));
  // 続けて押した2回目は、もう反映されている指定を送り直さない
  const attrsNow = "attrs" in e ? (e.attrs as Record<string, string> | undefined) : undefined;
  const stored = storedDef(attrsNow?.potential);
  const same = potentialSet?.type === "set_potential" && stored !== undefined && sameDef(stored, potentialSet.potential);
  const set = same ? null : potentialSet;
  let entity: Entity;
  if (e.kind === "wire") {
    // 色・線径・品番・長さ (長さの出所つき。FreeCAD計測値の手上書きは警告する)
    const wireEdit = wireUpdateCommand(sheet.id, e, typed);
    if (wireEdit.command) await store.execute(wireEdit.command);
    if (wireEdit.overwroteMeasured) ui.log(t("mech.overwroteLog"), "warning");
    return;
  } else if (e.kind === "symbol") {
    const extra = [...electricCommands, ...(set ? [set] : [])];
    await applySymbol(sheet.id, e.id, typed, extra, () => electric?.applied());
    return;
  } else if (e.kind === "text") {
    // 文字の欄は TextProperties が変更した時点で反映する
    return;
  } else if (e.kind === "net_label") {
    // タグ向きはattrsに入れる。「なし」はキーごと消して従来の図面と同じ形に戻す
    if (e.name === typed.name && (e.attrs?.tag ?? "") === typed.tag) {
      if (set) await store.execute(set);
      return;
    }
    const attrs = { ...(e.attrs ?? {}) };
    if (typed.tag) attrs.tag = typed.tag;
    else delete attrs.tag;
    entity = { ...e, name: typed.name, attrs };
    if ((e.attrs?.tag ?? "") !== typed.tag) {
      const tag = tagDirs.find(([v]) => v === typed.tag)?.[1] ?? "netLabel.tagNone";
      ui.log(t("netLabel.tagChangedLog", { name: typed.name.trim(), tag: t(tag) }));
    }
  } else if (e.kind === "nameplate") {
    const command = nameplateUpdateCommand(sheet.id, e, {
      line1: typed.npLine1,
      line2: typed.npLine2,
      text_mm: String(typed.npText),
      position: typed.npPosition,
      follow: typed.npFollow,
      part_no: typed.part_no,
    });
    if (command) {
      await store.execute(command);
      ui.log(t("panelMarks.nameplate.updatedLog"));
    }
    return;
  } else if (isCable(e)) {
    // ケーブルは型番・芯数・線径・シールド・長さを書き換える (芯線割当は定義線が決めたまま)
    const command = cableUpdateCommand(sheet.id, e, {
      reference: typed.reference,
      part_no: typed.part_no,
      core_count: String(typed.cableCores),
      sq: String(typed.cableSq),
      shield: typed.cableShield,
      grounded: typed.cableGrounded,
      length_m: String(typed.cableLength),
    });
    if (command) {
      await applyCableEdit(store, e, command);
      ui.log(t("cable.updatedLog", { reference: typed.reference.trim() }));
    } else {
      ui.log(t("cable.invalidLog"), "warning");
    }
    return;
  } else if (e.kind === "harness") {
    // ハーネスは名前・備考だけを書き換える (囲みの形はキャンバス側の操作で変える)
    const command = harnessUpdateCommand(sheet.id, e, typed.name, typed.note);
    if (command) {
      await store.execute(command);
      ui.log(t("harness.renamedLog", { name: typed.name.trim() }));
    }
    return;
  } else if (e.kind === "shape") {
    // 図形 (G10) は見た目だけを書き換える (形はキャンバス側の操作で変える)
    const patch: ShapePatch = {
      stroke: typed.shapeStroke,
      stroke_width_mm: typed.shapeWidth,
      fill: typed.shapeFill === "" ? null : typed.shapeFill,
      dashed: typed.shapeDashed,
    };
    const command = shapeUpdateCommand(sheet.id, e, patch);
    if (command) {
      await store.execute(command);
      ui.log(t("shapes.styledLog", { kind: t(`shapes.kind.${e.shape}`) }));
    }
    return;
  } else if (
    e.kind === "footprint" ||
    e.kind === "panel_outline" ||
    e.kind === "duct" ||
    e.kind === "din_rail"
  ) {
    // 盤の要素 (M4 §8): 寸法・向き・型番の編集。変わっていなければ何も送らない
    const command = panelUpdateCommand(sheet.id, e, panelPatch(e, typed));
    if (command) await store.execute(command);
    return;
  } else {
    return;
  }
  const update: Command = { type: "update_entity", sheet_id: sheet.id, entity };
  // 電位の指定は、名前とタグの変更と1回の操作にまとめる
  if (e.kind === "net_label" && set) await store.executeBatch([update, set]);
  else await store.execute(update);
}

/** 選択中がブロック (ピン表で形が決まるシンボル) か。 */
const isBlock = computed(
  () => selected.value?.kind === "symbol" && selected.value.symbol_id === BLOCK_SYMBOL_ID,
);

/** 選択中がリレーコイルか (実機ブロック切替 (G7) を出す条件)。 */
const isRelayCoil = computed(
  () => selected.value?.kind === "symbol" && relayRole(selected.value.symbol_id) === "coil",
);

/** 選択中が嵌合コネクタ一族か (嵌合相手欄 (G14) を出す条件)。 */
const isConnector = computed(
  () => selected.value?.kind === "symbol" && isConnectorInstance(selected.value.symbol_id),
);

/** 選択中のブロックのピン構成 (「左5 / 右3」)。 */
const blockPinCounts = computed(() => {
  const e = selected.value;
  if (e?.kind !== "symbol") return "";
  const def = store.resolveInstance(e);
  if (!def) return t("blockEditor.broken");
  const count = (dir: string) => def.pins.filter((p) => p.dir === dir).length;
  const counts = t("blockEditor.pinCounts", { left: count("left"), right: count("right") });
  const ports = portPinCount(def);
  return ports ? `${counts} · ${t("blockEditor.portCount", { count: ports })}` : counts;
});

/** ピン表エディタを開く (確定でupdate_entityコマンド)。 */
function editBlockPins() {
  const e = selected.value;
  if (e?.kind === "symbol") blockEditor.startEdit(e);
}

// 種別ラベルは`entityKindLabels`が正 (全種類そろっているかを型とテストで守る)
const kindLabel = computed<Record<string, string>>(() => entityKindLabels(t));
</script>

<template>
  <aside class="panel">
    <div class="panel-head">
      <span>{{ t("properties.title") }}</span>
      <span v-if="multiBadge" class="badge">{{ multiBadge }}</span>
      <Pin v-else :size="11" class="muted" />
    </div>
    <MultiProperties v-if="multiBadge" />
    <div v-else class="type-row">
      <span v-if="selected">{{ mark ? t(mark.kind) : kindLabel[selected.kind] }} (1)</span>
      <span v-else class="muted">{{ t("properties.none") }}</span>
      <ChevronDown :size="11" class="muted" />
    </div>

    <template v-if="selected?.kind === 'wire'">
      <div class="sec"><ChevronDown :size="10" /> {{ t("properties.general") }}</div>
      <div class="prow">
        <span class="plabel">{{ t("properties.color") }}</span>
        <span class="pvalue">
          <span class="swatch" :data-color="buf.color" />
          <select v-model="buf.color" class="bare">
            <option v-for="v in WIRE_COLORS" :key="v" :value="v">{{ t(`properties.colors.${v}`) }} ({{ v }})</option>
          </select>
        </span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("properties.lineType") }}</span>
        <span class="pvalue">Continuous</span>
      </div>
      <div class="sec"><ChevronDown :size="10" /> {{ t("properties.electrical") }}</div>
      <div class="prow">
        <span class="plabel">{{ t("properties.gauge") }}</span>
        <span class="pvalue">
          <select v-model.number="buf.sq" class="bare">
            <option v-for="v in sqValues" :key="v" :value="v">{{ v }} sq</option>
          </select>
        </span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("properties.partNo") }}</span>
        <span class="pvalue">
          <input
            v-model="buf.part_no"
            class="bare"
            :placeholder="autoPartNo || 'SAMPLE0001'"
            :title="t('wireParts.manualHint')"
          />
        </span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("wireParts.autoRow") }}</span>
        <span class="pvalue" :title="t('wireParts.autoHint')">
          {{ autoPartNo || t("wireParts.autoNone") }}
        </span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("properties.length") }}</span>
        <span class="pvalue">
          <input v-model="buf.length_m" class="bare" placeholder="0.4" />
          <span v-if="selected.length_source === 'freecad'" class="badge" :title="t('mech.measuredHint')">{{ t("mech.measured") }}</span>
        </span>
      </div>
      <div v-if="mechLink" class="prow">
        <span class="plabel">{{ t("mech.linkLabel") }}</span>
        <span class="pvalue mono" :title="mechLink.fcstd_path">{{ mechLinkText }}</span>
      </div>
      <WireNumberPanel ref="numberPanel" :wires="[selected]" />
    </template>

    <template v-else-if="selected?.kind === 'symbol'">
      <div class="sec"><ChevronDown :size="10" /> {{ t("properties.identity") }}</div>
      <DeviceReferenceRows v-model="buf.reference" v-model:scope="buf.scope" :entity="selected" :aspects="{ function: buf.function, location: buf.location }" @enter="apply" />
      <DeviceAspectRows v-model:function-name="buf.function" v-model:location="buf.location" :entity="selected" :reference="buf.reference" :scope="buf.scope" @enter="apply" />
      <div class="prow">
        <span class="plabel">{{ t("properties.value") }}</span>
        <span class="pvalue"><input v-model="buf.value" class="bare" :placeholder="t('note.valuePlaceholder')" /></span>
      </div>
      <TerminalCapacityRow :entity="selected" />
      <PartModelRow :part-no="selected.value" />
      <div class="prow">
        <span class="plabel">{{ t("note.functionRow") }}</span>
        <span class="pvalue" :title="t('note.functionHint')">
          <input
            v-model="buf.functionLabel"
            class="bare"
            :placeholder="t('note.functionPlaceholder')"
            @keydown.enter="onEnter($event, apply)"
          />
        </span>
      </div>
      <DeviceUsageRow :device-id="selected.device" />
      <div class="prow">
        <span class="plabel">{{ t("properties.symbol") }}</span>
        <span class="pvalue" :title="selected.symbol_id">{{ symbolDisplayName(selected.symbol_id, store.resolveSymbol(selected.symbol_id), locale) }}</span>
      </div>
      <div v-if="mechLink" class="prow">
        <span class="plabel">{{ t("mech.linkLabel") }}</span>
        <span class="pvalue mono" :title="mechLink.fcstd_path">{{ mechLinkText }}</span>
      </div>
      <div v-if="isRelayCoil" class="prow">
        <span class="plabel">{{ t("relay.deviceBlockRow") }}</span>
        <span class="pvalue" :title="t('relay.deviceBlockHint')">
          <label class="check">
            <input v-model="buf.deviceBlock" type="checkbox" @change="apply" />
            {{ t("relay.deviceBlockLabel") }}
          </label>
        </span>
      </div>
      <div v-if="isConnector" class="prow">
        <span class="plabel">{{ t("mate.row") }}</span>
        <span class="pvalue" :title="t('mate.hint')">
          <input
            v-model="buf.mate"
            class="bare mono"
            :placeholder="t('mate.placeholder')"
            spellcheck="false"
            @keydown.enter="onEnter($event, apply)"
          />
        </span>
      </div>
      <template v-if="isBlock">
        <div class="prow">
          <span class="plabel">{{ t("blockEditor.pinsRow") }}</span>
          <span class="pvalue mono">{{ blockPinCounts }}</span>
        </div>
        <div class="apply-row">
          <button class="secondary" :title="t('blockEditor.editHint')" @click="editBlockPins">
            {{ t("blockEditor.editPins") }}
          </button>
        </div>
      </template>
      <StripSymbolSection v-if="selected.symbol_id.startsWith('terminal_block_')" :symbol="selected" />
    </template>

    <template v-else-if="selected?.kind === 'harness'">
      <div class="sec"><ChevronDown :size="10" /> {{ t("harness.kindLabel") }}</div>
      <div class="prow">
        <span class="plabel">{{ t("harness.kindRow") }}</span>
        <span class="pvalue" :title="t('harness.kindHint')">{{ t("harness.kindLabel") }}</span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("harness.nameRow") }}</span>
        <span class="pvalue">
          <input
            v-model="buf.name"
            class="bare mono"
            :title="t('harness.nameHint')"
            placeholder="W1"
            spellcheck="false"
            @keydown.enter="onEnter($event, apply)"
          />
        </span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("harness.wireCountRow") }}</span>
        <span class="pvalue stacked">
          <span>{{ t("harness.wireCount", { count: harnessWires }) }}</span>
          <span class="hint">
            {{
              buf.name.trim()
                ? t("harness.wireCountHint", { name: buf.name.trim() })
                : t("harness.wireCountHintUnnamed")
            }}
          </span>
        </span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("harness.noteRow") }}</span>
        <span class="pvalue">
          <input
            v-model="buf.note"
            class="bare"
            :placeholder="t('harness.notePlaceholder')"
            @keydown.enter="onEnter($event, apply)"
          />
        </span>
      </div>
    </template>

    <!-- 盤の銘板 (M4 §8): 文字・文字高・位置・追従・型番 -->
    <template v-else-if="selected?.kind === 'nameplate'">
      <div class="sec"><ChevronDown :size="10" /> {{ t("panelMarks.nameplate.kindLabel") }}</div>
      <div class="prow"><span class="plabel">{{ t("panelMarks.nameplate.line1") }}</span><span class="pvalue"><input v-model="buf.npLine1" class="bare" :disabled="buf.npFollow && !!selected.footprint" @keydown.enter="onEnter($event, apply)" /></span></div>
      <div class="prow"><span class="plabel">{{ t("panelMarks.nameplate.line2") }}</span><span class="pvalue"><input v-model="buf.npLine2" class="bare" @keydown.enter="onEnter($event, apply)" /></span></div>
      <div class="prow"><span class="plabel">{{ t("panelMarks.nameplate.textHeight") }}</span><span class="pvalue"><input v-model="buf.npText" class="bare mono" type="number" min="1" step="0.5" @keydown.enter="onEnter($event, apply)" /></span></div>
      <div class="prow" v-if="selected.footprint">
        <span class="plabel">{{ t("panelMarks.nameplate.position") }}</span>
        <span class="pvalue">
          <select v-model="buf.npPosition" class="bare">
            <option value="below">{{ t("panelMarks.nameplate.below") }}</option>
            <option value="above">{{ t("panelMarks.nameplate.above") }}</option>
          </select>
        </span>
      </div>
      <div class="prow"><span class="plabel">{{ t("panelMarks.nameplate.partNo") }}</span><span class="pvalue"><input v-model="buf.part_no" class="bare mono" @keydown.enter="onEnter($event, apply)" /></span></div>
      <div class="prow" v-if="selected.footprint">
        <span class="plabel" />
        <span class="pvalue"><label><input v-model="buf.npFollow" type="checkbox" /> {{ t("panelMarks.nameplate.follow") }}</label></span>
      </div>
    </template>

    <!-- 盤の寸法線 (M4 §8): 値と向き (値は部品の位置から決まるので読み取りだけ) -->
    <template v-else-if="selected?.kind === 'dimension'">
      <div class="sec"><ChevronDown :size="10" /> {{ t("panelMarks.dimension.kindLabel") }}</div>
      <div class="prow"><span class="plabel">{{ t("panelMarks.dimension.valueRow") }}</span><span class="pvalue mono">{{ dimensionText }} mm</span></div>
      <div class="prow"><span class="plabel">{{ t("panelMarks.dimension.axisRow") }}</span><span class="pvalue">{{ t(`panelMarks.dimension.${selected.axis}`) }}</span></div>
      <p class="cable-hint">{{ t("panelMarks.dimension.ribbonHint") }}</p>
    </template>

    <!-- 多芯ケーブル (M4 §5、.pen「M4残りデザイン④」): 型番・芯数・線径・シールド・長さと芯線割当 -->
    <template v-else-if="selected?.kind === 'cable' || selected?.kind === 'run_cable'">
      <div class="sec"><ChevronDown :size="10" /> {{ t("cable.kindLabel") }}</div>
      <div class="prow">
        <span class="plabel">{{ t("cable.referenceRow") }}</span>
        <span class="pvalue"><input v-model="buf.reference" class="bare mono" spellcheck="false" @keydown.enter="onEnter($event, apply)" /></span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("cable.partRow") }}</span>
        <span class="pvalue"><input v-model="buf.part_no" class="bare mono" spellcheck="false" @keydown.enter="onEnter($event, apply)" /></span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("cable.coresRow") }}</span>
        <span class="pvalue"><input v-model="buf.cableCores" class="bare mono" type="number" min="1" step="1" @keydown.enter="onEnter($event, apply)" /></span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("cable.sqRow") }}</span>
        <span class="pvalue"><input v-model="buf.cableSq" class="bare mono" type="number" min="0" step="0.25" placeholder="—" @keydown.enter="onEnter($event, apply)" /></span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("cable.shieldRow") }}</span>
        <span class="pvalue">
          <label><input v-model="buf.cableShield" type="checkbox" /> {{ t("cable.shieldOn") }}</label>
          <label v-if="buf.cableShield"><input v-model="buf.cableGrounded" type="checkbox" /> {{ t("cable.grounded") }}</label>
        </span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("cable.lengthRow") }}</span>
        <span class="pvalue"><input v-model="buf.cableLength" class="bare mono" type="number" min="0" step="0.1" placeholder="—" @keydown.enter="onEnter($event, apply)" /></span>
      </div>
      <div class="sec"><ChevronDown :size="10" /> {{ t("cable.coresSection") }}</div>
      <table class="cores">
        <thead>
          <tr>
            <th>{{ t("cable.colCore") }}</th>
            <th>{{ t("cable.colColor") }}</th>
            <th v-if="!selectedIsRun">{{ t("cable.colWire") }}</th>
            <th v-if="selectedIsRun">{{ t("cable.colEndA") }}</th>
            <th v-if="selectedIsRun">{{ t("cable.colEndB") }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="c in selected.cores" :key="c.core">
            <td class="mono">{{ c.core }}</td>
            <td>{{ wireColorName(c.color) }}</td>
            <td v-if="!selectedIsRun" class="mono">{{ c.wire ? t("cable.assigned") : t("cable.spare") }}</td>
            <td v-if="selectedIsRun" class="mono">{{ coreEndText(c.end_a) }}</td>
            <td v-if="selectedIsRun" class="mono">{{ coreEndText(c.end_b) }}</td>
          </tr>
          <tr v-for="key in spareCores(store.project, selected)" :key="`spare-${key}`" class="spare">
            <td class="mono">{{ key }}</td>
            <td>—</td>
            <td>{{ t("cable.spare") }}</td>
            <td v-if="selectedIsRun">—</td>
          </tr>
        </tbody>
      </table>
      <p v-if="coresOverflow(selected)" class="cable-hint warn">{{ t("cable.overflowHint") }}</p>
      <p class="cable-hint">{{ selectedIsRun ? t("cable.runHint") : t("cable.hint") }}</p>
    </template>

    <!-- 図形 (G10): 電気的な意味を持たない作図要素。見た目だけを編集する -->
    <template v-else-if="selected?.kind === 'shape'">
      <div class="sec"><ChevronDown :size="10" /> {{ t("shapes.kindLabel") }}</div>
      <div class="prow">
        <span class="plabel">{{ t("shapes.kindRow") }}</span>
        <span class="pvalue">{{ t(`shapes.kind.${selected.shape}`) }}</span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("shapes.strokeRow") }}</span>
        <span class="pvalue" :title="t('shapes.strokeHint')">
          <select v-model="buf.shapeStroke" class="bare" @change="apply">
            <option v-for="c in TEXT_COLOR_TOKENS" :key="c" :value="c">
              {{ t(`note.color.${c}`) }}
            </option>
          </select>
        </span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("shapes.widthRow") }}</span>
        <span class="pvalue">
          <select v-model.number="buf.shapeWidth" class="bare mono" @change="apply">
            <option v-for="w in SHAPE_STROKE_CHOICES" :key="w" :value="w">{{ w }} mm</option>
          </select>
        </span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("shapes.fillRow") }}</span>
        <span class="pvalue" :title="t('shapes.fillHint')">
          <select v-model="buf.shapeFill" class="bare" @change="apply">
            <option value="">{{ t("shapes.fillNone") }}</option>
            <option v-for="c in TEXT_COLOR_TOKENS" :key="c" :value="c">
              {{ t(`note.color.${c}`) }}
            </option>
          </select>
        </span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("shapes.dashedRow") }}</span>
        <span class="pvalue">
          <input v-model="buf.shapeDashed" type="checkbox" @change="apply" />
        </span>
      </div>
      <div class="hint hint-block">{{ t("shapes.prop.hint") }}</div>
    </template>

    <!-- 盤レイアウト (M4 §8): フットプリント -->
    <template v-else-if="selected?.kind === 'footprint'">
      <div class="sec"><ChevronDown :size="10" /> {{ t("panel.prop.kind.footprint") }}</div>
      <div class="prow">
        <span class="plabel">{{ t("panel.prop.reference") }}</span>
        <span class="pvalue mono" :title="t('panel.prop.referenceHint')">
          {{ selected.reference || "—" }}
        </span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("panel.prop.partNo") }}</span>
        <span class="pvalue">
          <input v-model="buf.part_no" class="bare mono" spellcheck="false" @keydown.enter="onEnter($event, apply)" />
        </span>
      </div>
      <PartModelRow :part-no="selected.part_no ?? ''" />
      <div class="prow">
        <span class="plabel">{{ t("panel.prop.width") }}</span>
        <span class="pvalue"><input v-model="buf.w" class="bare mono" @keydown.enter="onEnter($event, apply)" /></span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("panel.prop.height") }}</span>
        <span class="pvalue"><input v-model="buf.h" class="bare mono" @keydown.enter="onEnter($event, apply)" /></span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("panel.prop.rotation") }}</span>
        <span class="pvalue">
          <select v-model.number="buf.rotation" class="bare" @change="apply">
            <option :value="0">0°</option>
            <option :value="90">90°</option>
          </select>
        </span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("panel.prop.itemNo") }}</span>
        <span class="pvalue">
          <span v-if="selected.item_no != null" class="mono">{{ selected.item_no }}</span>
          <span v-else class="muted">{{ t("panel.prop.itemNoNone") }}</span>
        </span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("panel.prop.rail") }}</span>
        <span class="pvalue">
          <span v-if="footprintRail">{{ t("panel.prop.railName", { index: footprintRail.index }) }}</span>
          <span v-else class="muted">{{ t("panel.prop.railNone") }}</span>
        </span>
      </div>
    </template>

    <!-- 盤レイアウト: 凡例表 (中身は図面から導出するので置き場所だけ) -->
    <template v-else-if="selected?.kind === 'panel_legend'">
      <div class="sec"><ChevronDown :size="10" /> {{ t("panel.prop.kind.panel_legend") }}</div>
      <div class="prow">
        <span class="plabel">{{ t("panel.prop.legendRows") }}</span>
        <span class="pvalue mono">{{ legendRowCount }}</span>
      </div>
      <div class="hint hint-block">{{ t("panel.prop.legendHint") }}</div>
    </template>

    <!-- 電線品番凡例ブロック (G9残、中身は図面から導出するので置き場所だけ) -->
    <template v-else-if="selected?.kind === 'wire_legend'">
      <div class="sec"><ChevronDown :size="10" /> {{ t("wireLegend.prop.title") }}</div>
      <div class="prow">
        <span class="plabel">{{ t("wireLegend.prop.rows") }}</span>
        <span class="pvalue mono">{{ wireLegendRowCount }}</span>
      </div>
      <div class="hint hint-block">{{ t("wireLegend.prop.hint") }}</div>
    </template>

    <!-- 盤レイアウト: 盤の外形 (取付板つき) -->
    <template v-else-if="selected?.kind === 'panel_outline'">
      <div class="sec"><ChevronDown :size="10" /> {{ t("panel.prop.kind.panel_outline") }}</div>
      <div class="prow">
        <span class="plabel">{{ t("panel.prop.name") }}</span>
        <span class="pvalue"><input v-model="buf.name" class="bare" @keydown.enter="onEnter($event, apply)" /></span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("panel.prop.width") }}</span>
        <span class="pvalue"><input v-model="buf.w" class="bare mono" @keydown.enter="onEnter($event, apply)" /></span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("panel.prop.height") }}</span>
        <span class="pvalue"><input v-model="buf.h" class="bare mono" @keydown.enter="onEnter($event, apply)" /></span>
      </div>
    </template>

    <!-- 盤レイアウト: 配線ダクト -->
    <template v-else-if="selected?.kind === 'duct'">
      <div class="sec"><ChevronDown :size="10" /> {{ t("panel.prop.kind.duct") }}</div>
      <div class="prow">
        <span class="plabel">{{ t("panel.prop.width") }}</span>
        <span class="pvalue"><input v-model="buf.w" class="bare mono" @keydown.enter="onEnter($event, apply)" /></span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("panel.prop.height") }}</span>
        <span class="pvalue"><input v-model="buf.h" class="bare mono" @keydown.enter="onEnter($event, apply)" /></span>
      </div>
    </template>

    <!-- 盤レイアウト: DINレール (yは取付線) -->
    <template v-else-if="selected?.kind === 'din_rail'">
      <div class="sec"><ChevronDown :size="10" /> {{ t("panel.prop.kind.din_rail") }}</div>
      <div class="prow">
        <span class="plabel">{{ t("panel.prop.railY") }}</span>
        <span class="pvalue"><input v-model="buf.railY" class="bare mono" @keydown.enter="onEnter($event, apply)" /></span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("panel.prop.railX1") }}</span>
        <span class="pvalue"><input v-model="buf.railX1" class="bare mono" @keydown.enter="onEnter($event, apply)" /></span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("panel.prop.railX2") }}</span>
        <span class="pvalue"><input v-model="buf.railX2" class="bare mono" @keydown.enter="onEnter($event, apply)" /></span>
      </div>
    </template>

    <!-- 注記テキストの装飾 (G4): 基準位置・色トークン・太字 -->
    <TextProperties
      v-else-if="selected?.kind === 'text' && store.activeSheet"
      :key="selected.id"
      :sheet-id="store.activeSheet.id"
      :entity="selected"
    />

    <template v-else-if="selected?.kind === 'net_label'">
      <div class="sec"><ChevronDown :size="10" /> {{ t("properties.net") }}</div>
      <div class="prow">
        <span class="plabel">{{ t("properties.netName") }}</span>
        <span class="pvalue"><input v-model="buf.name" class="bare" @keydown.enter="onEnter($event, apply)" /></span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("netLabel.tagRow") }}</span>
        <span class="pvalue" :title="t('netLabel.tagHint')">
          <select v-model="buf.tag" class="bare" @change="apply">
            <option v-for="[value, key] in tagDirs" :key="value" :value="value">{{ t(key) }}</option>
          </select>
        </span>
      </div>
      <div class="prow">
        <span class="plabel">{{ t("xref.propertyLabel") }}</span>
        <span class="pvalue stacked" :title="t('xref.propertyHint')">
          <template v-if="xrefTargets.length">
            <button
              v-for="site in xrefTargets"
              :key="site.label_id"
              class="xref-link"
              :title="site.sheet_name"
              @click="jumpToXref(site)"
            >
              {{ site.address }}
            </button>
          </template>
          <template v-else>
            <span class="muted">{{ t("xref.none") }}</span>
            <span class="hint">{{ t("xref.noneHint") }}</span>
          </template>
        </span>
      </div>
    </template>

    <!-- 選択が無いときはシート全体の設定 (図面規格) を出す -->
    <template v-if="!selected && store.selection.size === 0">
      <template v-if="store.activeSheet">
        <div class="sec"><ChevronDown :size="10" /> {{ t("sheetProps.sheetGroup") }}</div>
        <div class="prow">
          <span class="plabel">{{ t("sheetProps.name") }}</span>
          <span class="pvalue">{{ store.activeSheet.name }}</span>
        </div>
        <div class="prow">
          <span class="plabel">{{ t("sheetProps.tb.drawing_no") }}</span>
          <span class="pvalue">{{ store.activeSheet.title_block?.drawing_no ?? "" }}</span>
        </div>
      </template>
      <div class="sec"><ChevronDown :size="10" /> {{ t("annotationText.section") }}</div>
      <div class="prow">
        <span class="plabel">{{ t("annotationText.row") }}</span>
        <span class="pvalue" :title="t('annotationText.hint')">
          <input
            v-model="buf.annotationText"
            class="bare mono"
            type="number"
            :min="MIN_ANNOTATION_TEXT_MM"
            :max="MAX_ANNOTATION_TEXT_MM"
            step="0.1"
            :placeholder="String(sheetAnnotationText)"
            @change="applyAnnotationText"
            @keydown.enter="onEnter($event, applyAnnotationText)"
          />
        </span>
      </div>
      <div class="hint hint-block">
        {{ t("annotationText.range", { min: MIN_ANNOTATION_TEXT_MM, max: MAX_ANNOTATION_TEXT_MM }) }}
      </div>
    </template>

    <ConnectionSection
      v-if="store.activeSheet && selected?.kind === 'wire'"
      :sheet-id="store.activeSheet.id"
      :wire-id="selected.id"
    />

    <ElectricalSection
      v-if="store.activeSheet && electricalIds.length"
      ref="electrical"
      :sheet-id="store.activeSheet.id"
      :entity-ids="electricalIds"
    />

    <PotentialSection
      v-if="store.activeSheet && potentialTarget"
      :key="potentialTarget.id"
      ref="potential"
      :sheet-id="store.activeSheet.id"
      :entity="potentialTarget"
      :mark-name="mark?.name"
      @apply="apply"
    />

    <div v-if="selected && selected.kind !== 'text' && hasApplicableProperties(selected.kind)" class="apply-row">
      <button class="apply" :disabled="applyBlocked" @click="apply">{{ t("properties.apply") }}</button>
    </div>
  </aside>
</template>

<style scoped src="./wireSwatch.css"></style>
<style scoped>
.panel {
  width: 240px;
  flex: none;
  background: var(--palette-bg);
  border-left: 1px solid var(--ribbon-line);
  display: flex;
  flex-direction: column;
  overflow-y: auto;
  user-select: none;
}
.panel-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 5px 9px;
  background: var(--palette-head);
  font-size: 11px;
  font-weight: 600;
  color: var(--ui-text);
}
.type-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 5px 9px;
  font-size: 11px;
  color: var(--ui-text);
  border-bottom: 1px solid var(--ribbon-line);
}
.muted { color: var(--ui-muted); }
.sec {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 4px 9px;
  font-size: 10px;
  font-weight: 600;
  color: var(--ui-text);
  background: var(--hover-bg);
}
.prow {
  display: flex;
  border-bottom: 1px solid var(--ribbon-line);
  font-size: 10px;
}
.plabel {
  width: 88px;
  flex: none;
  padding: 5px 9px;
  color: var(--ui-muted);
}
.pvalue {
  flex: 1;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 3px 8px;
  background: #fff;
  color: var(--ui-text);
}
.bare {
  width: 100%;
  border: none;
  outline: none;
  background: transparent;
  font-size: 10px;
  color: var(--ui-text);
  padding: 2px 0;
}
.mono { font-family: var(--mono-font); }
.badge {
  margin-left: 6px;
  font-size: 10px;
  font-weight: 600;
  border-radius: 999px;
  padding: 1px 6px;
  color: var(--info-fg);
  background: var(--info-bg);
}
.hint { color: var(--ui-muted); }
/* 行の下に単独で置く補足 (プロパティ行と同じ字送り・余白のcaption) */
.hint-block {
  font-size: 10px;
  line-height: 1.45;
  padding: 5px 9px;
}
.pvalue.stacked {
  flex-direction: column;
  align-items: flex-start;
  gap: 1px;
}
/* 参照リンク値 (XRef相手先「/2.B3」): acad-blue mono 600、クリックでジャンプ */
.xref-link {
  border: 0;
  background: none;
  padding: 0;
  font: 600 10px var(--mono-font);
  color: var(--acad-blue);
  cursor: pointer;
}
.xref-link:hover { text-decoration: underline; }
/* 注記色トークンの見本 (印刷色。画面のキャンバスは canvas/theme.ts の textColors) */
.swatch[data-note-color="default"] { background: var(--note-default); }
.swatch[data-note-color="accent"] { background: var(--note-accent); }
.swatch[data-note-color="warning"] { background: var(--note-warning); }
.swatch[data-note-color="success"] { background: var(--note-success); }
.swatch[data-note-color="muted"] { background: var(--note-muted); }
.check {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: 10px;
  cursor: pointer;
}
.apply:disabled { opacity: 0.5; cursor: default; }
.apply-row {
  display: flex;
  justify-content: flex-end;
  padding: 10px;
}
/* セカンダリ操作 (ピン表を編集…): 白+枠 */
.secondary {
  background: var(--card-bg);
  color: var(--ui-text);
  border: 1px solid var(--ribbon-line);
  border-radius: 4px;
  padding: 5px 12px;
  font-size: 11px;
  cursor: pointer;
}
.secondary:hover { background: var(--hover-bg); }
.apply {
  background: var(--acad-blue);
  color: #fff;
  border: none;
  border-radius: 4px;
  padding: 5px 16px;
  font-size: 12px;
  cursor: pointer;
}
.cores { width: 100%; border-collapse: collapse; font-size: 10px; color: var(--ui-text); }
.cores th { text-align: left; font-weight: 600; color: var(--ui-muted); padding: 2px 10px; border-bottom: 1px solid var(--ribbon-line); }
.cores td { padding: 2px 10px; border-bottom: 1px solid var(--ribbon-line); }
.cores tr.spare td { color: var(--ui-placeholder); }
.cable-hint { margin: 0; padding: 4px 10px; font-size: 10px; line-height: 1.4; color: var(--ui-muted); }
.cable-hint.warn { color: var(--err-fg); }
</style>
