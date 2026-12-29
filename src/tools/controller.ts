// 対話ツールの状態機械。ドラッグ中はローカルプレビュー、確定時にCommandを発行する。

import { useSheetPaperStore } from "../stores/sheetPaper";
import { shiftedCaption, type MovedCaption } from "../canvas/labelPlacement";
import { offGridPinNear } from "../canvas/pinSnap";
import { harnessAddCommand, harnessRectPoints, harnessWireCount } from "../canvas/harness";
import { changesConnections } from "./connectivity";
import { cableAddCommand, cableHit, cablePoints, isCable, isRunCable } from "../canvas/cable";
import { dimensionAddCommand, footprintAt, panelMarkHit } from "../canvas/panelMarks";
import { useNameplatesStore } from "../stores/nameplates";
import {
  DEFAULT_VARIANT,
  drawMacroGhost,
  macroEntities,
  macroVariantKeys,
  placeMacroEntities,
} from "../canvas/macroPreview";
import {
  DIN_RAIL_H,
  footprintRect,
  footprintSize,
  legendRect,
  panelOutlineRect,
  railRect,
} from "../canvas/panel";
import {
  dinRailAddCommand,
  ductAddCommand,
  footprintAddCommand,
  footprintPlaceAt,
  panelLegendAddCommand,
  panelOutlineAddCommand,
  panelToolsAllowed,
  railSnapDelta,
  schematicToolsAllowed,
  type PanelToolId,
} from "../canvas/panelTools";
import { drawHarness, drawShape, drawSymbol, junctionDotRMm, symbolBounds, transformLocal } from "../canvas/renderer";
import { deviceBlockBounds } from "../canvas/relayXref";
import {
  SHAPE_TOOLS,
  isShapeTool,
  newShape,
  shapeAddCommand,
  shapeHitTest,
  type ShapeToolId,
} from "../canvas/shapes";
import { noteBounds } from "../canvas/textStyle";
import { panelTheme, theme, wireColorScreen } from "../canvas/theme";
import { legendRect as wireLegendRect, wireLegendAddCommand } from "../canvas/wireLegend";
import { MIN_SCALE, GRID_PITCH, Viewport, type Pt } from "../canvas/viewport";
import { WheelClassifier, type PinchInput, type WheelInput } from "../canvas/wheel";
import { panelMisfit, paperInSheetMm } from "../canvas/sheetFit";
import { inSheetSize, scaleFactor } from "../canvas/sheets";
import { inTitleBlock } from "../canvas/titleBlockHit";
import { toRaw, watch } from "vue";
import { boxMode, boxSelect, defaultGeometry, type EntityGeometry } from "./boxSelect";
import {
  applyPlan,
  onPath,
  planCommands,
  planTransform,
  selectionPivot,
  type Box,
  type Transform,
  type TransformPlan,
} from "./connectedTransform";
import { scaleOfPercent, type TransformKind } from "./editActions";
import { mirrorMacro } from "./macroMirror";
import { missingJunctions } from "./junctions";
import { nextReference as nextProjectReference } from "./reference";
import { junctionTarget, labelTarget, netLabelAt, wireAt, type PlaceContext } from "./placeTools";
import { useTextEntryStore } from "../stores/textEntry";
import { useWireTypeStore } from "../stores/wireType";
import { prefixFor } from "../canvas/deviceTag";
import { expandAnchors, samePoint, type WireAnchor } from "./wireRoute";
import { i18n } from "../i18n";
import {
  ipc,
  type Command,
  type Entity,
  type Macro,
  type Point,
  type Sheet,
  type SymbolInstance,
  type UnplacedComponent,
  type DimAnchor,
  type PanelOutline,
} from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useMacrosStore } from "../stores/macros";
import { useUiStore } from "../stores/ui";
import { useToastsStore } from "../stores/toasts";
import { inlineErrorText } from "../composables/errorText";
import { entityViewClass, type ViewClass } from "../canvas/viewClasses";
import { drawingText, setDrawingFont } from "../canvas/textSize";

/** 接続点、ネットラベル、文字を置くツールと、配線の線色と線径を取得するツール。 */
export type PlaceToolId = "junction" | "net_label" | "text" | "wire_pick";
const PLACE_TOOLS: ToolId[] = ["junction", "net_label", "text", "wire_pick"];
/** 非表示なら、ツールを選んだときに表示へ戻す表示クラス (見えないものの上に置かない)。 */
const PLACE_VIEW_CLASS: Partial<Record<ToolId, ViewClass>> = {
  junction: "wires", net_label: "net_labels", text: "texts", wire_pick: "wires",
};

/**
 * 対話ツール。回路図のツール (配線・部品挿入・ハーネス・マクロ) と
 * 盤のツール (盤枠・DINレール・ダクト・フットプリント、M4 §8) は
 * **シートの種別で使える側が決まる** (`setTool`が弾く)。
 */
export type ToolId =
  | "select"
  | "wire"
  | "place"
  | "harness"
  | "cable"
  | "macro"
  | "wire_legend"
  | PlaceToolId
  | ShapeToolId
  | PanelToolId;

/** 回路図シートでしか使えないツール。 */
const SCHEMATIC_TOOLS: ToolId[] = [
  "wire",
  "place",
  "harness",
  "cable",
  "macro",
  "wire_legend",
  "junction",
  "net_label",
  "text",
  "wire_pick",
  "shape_rect",
  "shape_line",
  "shape_circle",
  "shape_polyline",
];
/** 盤レイアウトシートでしか使えないツール。 */
const PANEL_TOOLS: ToolId[] = [
  "panel_outline",
  "din_rail",
  "duct",
  "footprint",
  "panel_legend",
  "nameplate",
  "dimension",
];

/** 配置中のマクロ。`fromLibrary=false`は⌘Vの無名マクロ (ファイルに無いのでidを引けない)。 */
export interface MacroPlacement {
  macro: Macro;
  fromLibrary: boolean;
  /** 挿入ダイアログで選んだ値セットid (null=保存時の値のまま置く)。 */
  valueSet: string | null;
}

/** マクロ確定時にRustへ渡す引数 (ライブラリはid、無名マクロはマクロそのもの)。 */
export type MacroApplyArgs =
  | {
      kind: "library";
      macroId: string;
      variant: string;
      valueSet: string | null;
      sheetId: string;
      at: Point;
      rotation: number;
    }
  | {
      kind: "inline";
      macro: Macro;
      variant: string;
      valueSet: string | null;
      sheetId: string;
      at: Point;
      rotation: number;
    };

type DocumentStore = ReturnType<typeof useDocumentStore>;

/** 選択ヒット判定の許容距離 (画面px)。拡大率によらず同じ掴みやすさにする。 */
const HIT_TOLERANCE_PX = 5;
/** シンボル外形の外側でも掴める幅 (画面px)。 */
const SYMBOL_HIT_PAD_PX = 3;
/** これより小さいドラッグ (画面px) は範囲選択として扱わない。 */
const BOX_MIN_PX = 3;
/** ジャンプ先を表示するときの拡大率の上限 (px/mm)。部品1個でも周りが見える大きさ。 */
const REVEAL_MAX_SCALE = 8;
/** キーでの拡大・縮小の1回分。 */
const KEY_ZOOM_STEP = 1.25;
/** 定義を引けないシンボル(属性が壊れたブロック等)のクリック判定半径 (mm)。 */
const SYMBOL_HIT_RADIUS = 9.0;

/** 端子台のシンボルを分けるときの、新しいシンボルの位置の指定。 */
export interface StripSplitPlacement {
  /** 分ける前のシンボル。 */
  sheetId: string;
  entityId: string;
  /** 新しいシンボルに描く極 (例 "5-8")。 */
  poles: string;
  /** カーソルに付けて描くシンボル。 */
  ghost: SymbolInstance;
  reference: string;
  /** 案内に書く端子 (例 「端子 5 から 8」)。 */
  label: string;
}

/** 点が矩形の中 (辺の上を含む) にあるか。盤の要素の当たり判定。 */
function inRect(p: Pt, r: { x: number; y: number; w: number; h: number }): boolean {
  return p.x >= r.x && p.x <= r.x + r.w && p.y >= r.y && p.y <= r.y + r.h;
}

function segmentDistance(p: Pt, a: Point, b: Point): number {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const len2 = dx * dx + dy * dy;
  if (len2 < 1e-12) return Math.hypot(p.x - a.x, p.y - a.y);
  const t = Math.max(0, Math.min(1, ((p.x - a.x) * dx + (p.y - a.y) * dy) / len2));
  return Math.hypot(p.x - (a.x + t * dx), p.y - (a.y + t * dy));
}

export class EditorController {
  vp = new Viewport();
  tool: ToolId = "select";
  /** placeツールで配置するシンボルid。 */
  placeSymbolId: string | null = null;
  /** 端子台のシンボルを分けて、新しいシンボルの位置を指定している間の内容。 */
  placeSplit: StripSplitPlacement | null = null;
  /**
   * 予約接点の配置 (デバイスナビゲータの未配置行から): 参照記号を自動採番せずこの値で置き、
   * 1個置いたら選択ツールへ戻る。`placeLabel`はカーソル脇の操作チップの主文 (例 "K1 33-34 NO")。
   */
  placeReference: string | null = null;
  /** 寸法ツールで打った1点目 (2点目で寸法線を置く)。 */
  dimFirst: DimAnchor | null = null;
  placeLabel: string | null = null;
  placeRotation = 0;
  /** 部品DBから選択した部品情報 (配置時にvalue/attrsへ反映)。 */
  placePart: { value: string; attrs: Record<string, string> } | null = null;
  /** macroツールで配置中の回路マクロ。 */
  placeMacro: MacroPlacement | null = null;
  /** footprintツールで配置中の未配置部品 (未配置部品パネルの行から入る)。 */
  placeFootprint: UnplacedComponent | null = null;
  /** 配置中のバリアント (Tabで巡回する`macroVariantKeys`の添字)。 */
  macroVariantIndex = 0;
  /** 図面に反映する前の接続点の位置 (連打で同じ位置に重ねて置かない)。 */
  private placingJunctions: Point[] = [];
  /** 「配線から取得」のあとに戻るツール。 */
  private pickReturn: ToolId = "select";
  snapEnabled = true;
  orthoEnabled = true;

  cursorScreen: Pt | null = null;
  cursorWorld: Pt = { x: 0, y: 0 };

  /** 再描画要求 (CanvasViewが設定する)。 */
  requestRedraw: () => void = () => {};
  /** キャンバスの現在サイズ(px)。CanvasViewが描画時に更新する。 */
  viewSize = { w: 0, h: 0 };

  /** 配置中のシンボルを左右反転して置くか (X / Y キーで切り替える)。 */
  placeMirror = false;
  /** 配線ツールで打ち終えた点。点と点の間は確定時に直角の折れ線でつなぐ。 */
  private wireAnchors: WireAnchor[] = [];
  /** 次の区間を横から先に引くか (false = 縦から先)。/ キーで切り替える。 */
  private wireHorizontalFirst = true;
  /** 吸着前のカーソル位置 (用紙mm)。配線プレビューがグリッド外のピンへ吸着するのに使う。 */
  private cursorRaw: Pt | null = null;
  /** Alt (Option) を押している間は、部品を動かしても配線を追従させない。 */
  private altHeld = false;
  /** 最後に計算した移動ドラッグの計画と、そのときの条件 (`movePlan`)。 */
  private planned: { key: unknown[]; plan: TransformPlan | null } | null = null;
  /** シートごとの表示位置 (シートを切り替えても拡大率と位置を覚えておく)。 */
  private views = new Map<string, { scale: number; originX: number; originY: number }>();
  private wheel = new WheelClassifier();
  /** 折れ線ツールで打ち終えた点 (ダブルクリック・Enter・Escで確定する)。 */
  private shapePoints: Pt[] = [];
  private dragMode:
    | "none"
    | "pan"
    | "move"
    | "rubber"
    | "harness"
    | "cable"
    | "shape"
    | "panel_rect"
    | "panel_rail"
    | "zoom_window" = "none";
  /** 窓ズームの範囲を指定している (次の左ドラッグを範囲にする。作図ツールはそのまま)。 */
  zoomWindow = false;
  private dragStartWorld: Pt = { x: 0, y: 0 };
  private dragStartScreen: Pt = { x: 0, y: 0 };
  private moveDelta: Pt = { x: 0, y: 0 };
  private rubberEnd: Pt = { x: 0, y: 0 };
  private spaceHeld = false;

  constructor(private store: DocumentStore) {}

  /** 次に引く配線の線色と線径 (利用者ごとの設定)。 */
  get wireColor(): string {
    return useWireTypeStore().color;
  }

  get wireSq(): number {
    return useWireTypeStore().sq;
  }

  /**
   * シートの切り替えを受け取り始める。切り替えはどこから起きても (タブ・ツリー・検証結果のジャンプ) ここで受ける。
   * 画面が使うリアクティブな自分 (`reactive(controller)`) から呼ぶこと: そうしないと、ここで戻した
   * ツールや表示位置がリボン・ステータスバーへ伝わらない。
   * 同期で受けるのは、切り替えた直後に呼ばれる reveal より先に表示位置を戻しておくため。
   */
  attach(): () => void {
    const stopSheet = watch(
      () => this.store.activeSheetId,
      (next, prev) => this.onSheetChanged(next, prev),
      { flush: "sync" },
    );
    // 表示クラスを非表示にしたら、見えなくなった要素を選択から外す (見えないものを削除・移動しない)
    const ui = useUiStore();
    const stopHidden = watch(
      () => [...ui.hiddenViewClasses],
      () => this.dropHiddenFromSelection(),
      { flush: "sync" },
    );
    // 表示中のシートの尺度が変わったら (元に戻すを含む) 用紙全体を表示し直す
    const stopScale = watch(
      () => {
        const sheet = this.store.activeSheet;
        return sheet ? `${sheet.id} ${scaleFactor(sheet)}` : "";
      },
      (next, prev) => {
        this.vp.minScale = MIN_SCALE / scaleFactor(this.store.activeSheet);
        const [id] = next.split(" ");
        if (id && prev.startsWith(`${id} `)) this.fitSheet();
      },
      { flush: "sync" },
    );
    return () => {
      stopSheet();
      stopHidden();
      stopScale();
    };
  }

  /** 表示クラスで非表示にしていない要素か。非表示の要素はクリック・範囲選択・全選択の対象にしない。 */
  private isVisible = (e: Entity): boolean => !useUiStore().hiddenViewClasses.has(entityViewClass(e));

  /** その位置にある、表示中の盤の部品 (非表示の部品には銘板や寸法線を結び付けない)。 */
  private visibleFootprintAt(sheet: Sheet, p: Point) {
    const fp = footprintAt(sheet, p);
    return fp && this.isVisible(fp) ? fp : null;
  }

  /** 非表示になった要素を選択から外す。 */
  private dropHiddenFromSelection() {
    const sheet = this.store.activeSheet;
    if (!sheet || !this.store.selection.size) return;
    const kept = [...this.store.selection].filter((id) => {
      const e = sheet.entities[id];
      return !e || this.isVisible(e);
    });
    if (kept.length === this.store.selection.size) return;
    this.store.selection = new Set(kept);
    this.requestRedraw();
  }

  /** 図面から大きさが決まる要素 (凡例表) の矩形。回転・反転の中心を決めるのに使う。 */
  private boxOf = (e: Entity): Box | null => {
    const sheet = this.store.activeSheet;
    if (!sheet) return null;
    if (e.kind === "panel_legend") return legendRect(sheet, e);
    if (e.kind === "wire_legend") return wireLegendRect(sheet, this.store.project?.wire_parts, e);
    return null;
  };

  /**
   * 表示するシートが変わった: 描きかけの配線・図形を捨て、選択ツールへ戻し、選択を外す
   * (前のシートの描きかけが新しいシートへ確定されないように)。表示位置はシートごとに覚えておき、
   * 初めて開くシートは用紙全体を表示する。
   */
  private onSheetChanged(next: string | null, prev: string | null) {
    if (prev) this.views.set(prev, this.vp.getView());
    this.wireAnchors = [];
    this.shapePoints = [];
    this.dimFirst = null;
    this.endZoomWindow();
    this.dragMode = "none";
    this.moveDelta = { x: 0, y: 0 };
    this.planned = null;
    // 入力中の名前や文字は、入力を始めたシートへ確定する
    void useTextEntryStore().commit();
    if (this.tool !== "select" && !this.placeSplit) this.setTool("select");
    this.store.selection = new Set();
    const saved = next ? this.views.get(next) : undefined;
    if (saved) this.vp.setView(saved);
    else this.fitSheet();
    this.requestRedraw();
  }

  /** 描いた盤枠が図枠に収まらなければ、収まる尺度を1回だけ案内する。 */
  private warnOutlineMisfit(sheetId: string, outline: PanelOutline) {
    const sheet = this.store.project?.sheets.find((s) => s.id === sheetId);
    if (!sheet) return;
    const misfit = panelMisfit(sheet, this.store.frameTemplate, scaleFactor(sheet), outline);
    if (!misfit) return;
    const t = i18n.global.t;
    const scale = misfit.fitting[0];
    const paper = `${sheet.size} ${t(sheet.orientation === "Portrait" ? "sheetPaper.portrait" : "sheetPaper.landscape")}`;
    const values = { w: misfit.w, h: misfit.h, paper, scale };
    useToastsStore().push({
      kind: "warn",
      title: t("sheetScale.toastTitle"),
      body: t(scale ? "sheetScale.toastBody" : "sheetScale.toastNone", values),
      actions: scale
        ? [{ label: t("sheetScale.toastAction", values), run: () => void useSheetPaperStore().applyScale(sheetId, scale) }]
        : [],
    });
  }

  /** 用紙全体が収まるように表示する (F / Home)。 */
  fitSheet() {
    const sheet = this.store.activeSheet;
    if (!sheet || this.viewSize.w <= 0 || this.viewSize.h <= 0) return;
    const { w, h } = paperInSheetMm(sheet);
    this.vp.minScale = MIN_SCALE / scaleFactor(sheet);
    this.vp.fit(w, h, this.viewSize.w, this.viewSize.h);
    this.syncCursor();
    this.requestRedraw();
  }

  /** 選択範囲が収まるように表示する (Shift+F)。何も選んでいなければ図面の要素全体。 */
  zoomToSelection() {
    const sheet = this.store.activeSheet;
    if (!sheet) return;
    const ids = this.store.selection.size ? [...this.store.selection] : Object.keys(sheet.entities);
    const bounds = this.boundsOf(ids);
    if (!bounds || this.viewSize.w <= 0) return;
    // 拡大の上限は用紙上の大きさで決める
    this.vp.fitRect(bounds.min, bounds.max, this.viewSize.w, this.viewSize.h, 60, 40 / scaleFactor(sheet));
    this.syncCursor();
    this.requestRedraw();
  }

  /** カーソル位置 (キャンバスの外なら中央) を中心に拡大・縮小する (+ / -)。 */
  zoomBy(factor: number) {
    const anchor = this.cursorScreen ?? { x: this.viewSize.w / 2, y: this.viewSize.h / 2 };
    this.vp.zoomAt(anchor, factor);
    this.syncCursor();
    this.requestRedraw();
  }

  /** キャンバスの中央を保って、指定の倍率 (%) にする。上限と下限を超える値は上限と下限になる。 */
  setZoomPercent(percent: number) {
    const sheet = this.store.activeSheet;
    if (!sheet) return;
    const target = scaleOfPercent(percent, scaleFactor(sheet));
    this.vp.zoomAt({ x: this.viewSize.w / 2, y: this.viewSize.h / 2 }, target / this.vp.scale);
    this.syncCursor();
    this.requestRedraw();
  }

  /** 窓ズームを始める (もう一度呼ぶと取り消す)。 */
  toggleZoomWindow() {
    if (this.zoomWindow) this.endZoomWindow();
    else {
      this.zoomWindow = true;
      useUiStore().hint(i18n.global.t("editTools.windowZoomHint"));
    }
    this.requestRedraw();
  }

  /** 窓ズームを終える。範囲のドラッグの途中なら、ボタンを離しても拡大しない。案内も消す。 */
  private endZoomWindow() {
    if (!this.zoomWindow) return;
    this.zoomWindow = false;
    if (this.dragMode === "zoom_window") this.dragMode = "none";
    useUiStore().clearMessage();
    this.showToolHint();
  }

  /** 使っているツールの案内をステータスバーに出す。 */
  private showToolHint() {
    if (this.tool === "wire") useUiStore().hint(i18n.global.t("ui.wireHint"));
    if (PLACE_TOOLS.includes(this.tool)) useUiStore().hint(i18n.global.t(`placeTools.hint.${this.tool}`));
  }

  /**
   * エンティティが図面上で占める範囲 (範囲選択とジャンプ先の表示が使う)。
   * シンボルは外形、注記は文字の範囲、盤の要素は矩形、配線・図形は線分。
   */
  private geometryOf = (e: Entity): EntityGeometry | null => {
    const sheet = this.store.activeSheet;
    const rect = (r: { x: number; y: number; w: number; h: number }): EntityGeometry => ({
      rect: { min: { x: r.x, y: r.y }, max: { x: r.x + r.w, y: r.y + r.h } },
    });
    switch (e.kind) {
      case "symbol": {
        const def = this.store.resolveInstance(e);
        if (!def) return { rect: { min: e.at, max: e.at } };
        const block = this.store.sheetAnnotations?.relay.deviceBlocks.get(e.id);
        return { rect: block ? deviceBlockBounds(e, block) : symbolBounds(e, def) };
      }
      case "text":
        return { rect: noteBounds(sheet ? inSheetSize(sheet, e) : e) };
      case "footprint":
        return rect(footprintRect(e));
      case "din_rail":
        return rect(railRect(e));
      case "duct":
        return rect({ x: e.at.x, y: e.at.y, w: e.w, h: e.h });
      case "panel_outline":
        return rect(panelOutlineRect(e));
      case "panel_legend":
        return sheet ? rect(legendRect(sheet, e)) : null;
      case "wire_legend":
        return sheet ? rect(wireLegendRect(sheet, this.store.project?.wire_parts, e)) : null;
    }
    if (isCable(e)) {
      const pts = cablePoints(e);
      return { segments: pts.slice(1).map((p, i): [Point, Point] => [pts[i], p]) };
    }
    return defaultGeometry(e);
  };

  /** 指定したエンティティ全部を囲む範囲 (用紙mm)。1つも範囲を持たなければnull。 */
  private boundsOf(ids: string[]): { min: Pt; max: Pt } | null {
    const sheet = this.store.activeSheet;
    if (!sheet) return null;
    const pts: Point[] = [];
    for (const id of ids) {
      const e = sheet.entities[id];
      const g = e ? this.geometryOf(e) : null;
      if (!g) continue;
      if (g.rect) pts.push(g.rect.min, g.rect.max);
      for (const [a, b] of g.segments ?? []) pts.push(a, b);
    }
    if (!pts.length) return null;
    return {
      min: { x: Math.min(...pts.map((p) => p.x)), y: Math.min(...pts.map((p) => p.y)) },
      max: { x: Math.max(...pts.map((p) => p.x)), y: Math.max(...pts.map((p) => p.y)) },
    };
  }

  /** シート上の全シンボルのピン位置 (用紙mm)。 */
  private allPins(): Point[] {
    const sheet = this.store.activeSheet;
    return sheet ? this.pinsOf(sheet) : [];
  }

  private pinsOf(sheet: Sheet): Point[] {
    const pins: Point[] = [];
    for (const e of Object.values(sheet.entities)) {
      if (e.kind !== "symbol") continue;
      const def = this.store.resolveInstance(e);
      if (def) for (const pin of def.pins) pins.push(transformLocal(pin.at, e));
    }
    return pins;
  }

  /**
   * コマンドを実行する。2つ以上なら1回の編集としてまとめる (元に戻す1回で全体が戻る)。
   * 失敗したら理由をステータスバーへ出し、falseを返す (図面は変わらない)。
   */
  private async run(commands: Command[]): Promise<boolean> {
    if (!commands.length) return true;
    try {
      if (commands.length === 1) await this.store.execute(commands[0]);
      else await this.store.executeBatch(commands);
      return true;
    } catch (e) {
      useUiStore().log(String(e), "error");
      return false;
    }
  }

  /** 接続点を1つ置くコマンド。 */
  private junctionCommand(sheetId: string, at: Point): Command {
    return {
      type: "add_entity",
      sheet_id: sheetId,
      entity: { kind: "junction", id: crypto.randomUUID(), at: { x: at.x, y: at.y } },
    };
  }

  /**
   * ツールが表示中のシートで使えるか (M4 §8)。回路図のツールは盤レイアウトシートでは
   * 使えず、盤のツールは回路図シートでは使えない。**Commandエンジン側にシート種別の
   * ガードは無い**ので、置けてしまわないようにするのはこのUIの役目。
   */
  toolAllowed(tool: ToolId): boolean {
    const sheet = this.store.activeSheet;
    if (SCHEMATIC_TOOLS.includes(tool)) return schematicToolsAllowed(sheet);
    if (PANEL_TOOLS.includes(tool)) return panelToolsAllowed(sheet);
    return true;
  }

  setTool(
    tool: ToolId,
    symbolId?: string,
    part?: { value: string; attrs: Record<string, string> },
  ) {
    if (!this.toolAllowed(tool)) {
      useUiStore().log(
        i18n.global.t(
          SCHEMATIC_TOOLS.includes(tool) ? "panel.schematicToolLog" : "panel.panelToolLog",
        ), "warning",
      );
      return;
    }
    const changed = this.tool !== tool;
    void useTextEntryStore().commit();
    if (tool === "wire_pick" && changed) this.pickReturn = this.tool === "wire" ? "wire" : "select";
    this.tool = tool;
    this.endZoomWindow();
    this.placeMirror = false;
    this.placeRotation = 0;
    this.dimFirst = null;
    this.placeReference = null;
    this.placeLabel = null;
    this.placeSymbolId = tool === "place" ? (symbolId ?? this.placeSymbolId) : null;
    this.placeSplit = null;
    this.placePart = tool === "place" ? (part ?? null) : null;
    if (tool !== "macro") {
      this.placeMacro = null;
      this.macroVariantIndex = 0;
    }
    if (tool !== "footprint") this.placeFootprint = null;
    this.wireAnchors = [];
    this.shapePoints = [];
    this.dragMode = "none";
    const viewClass = PLACE_VIEW_CLASS[tool];
    if (viewClass) useUiStore().showViewClass(viewClass);
    if (changed) {
      // 前のツールで選んでいたものを、次のツールのキー操作 (削除など) に巻き込まない
      this.store.selection = new Set();
      // ツールを替えたら、前のツールの案内をステータスバーから消す (次のツールの案内はこの後に出る)
      useUiStore().clearMessage();
      this.showToolHint();
    }
    this.requestRedraw();
  }

  /**
   * 予約接点 (デバイスナビゲータの未配置機能) を置くモードに入る。参照記号は`reference`のまま
   * (自動採番しない)、クリックかドロップで1個置いたら選択ツールへ戻る。置くのは普通の
   * `add_entity` 1回なのでundo一発で戻り、接点マップ・XRefは図面から導出し直される。
   */
  startContactPlacement(reference: string, symbolId: string, label: string) {
    this.setTool("place", symbolId);
    if (this.tool !== "place") return;
    this.placeReference = reference;
    this.placeLabel = label;
    this.placeRotation = 0;
    this.requestRedraw();
  }

  /**
   * 端子台のシンボルを分ける位置の指定に入る。分ける前のシートを表示し、クリックで
   * `split_strip_symbol` 1回 (undo一発)。シートは切り替えられる。Escは何も変えずに終える。
   */
  startStripSplit(placement: StripSplitPlacement) {
    this.store.activeSheetId = placement.sheetId;
    this.setTool("place", placement.ghost.symbol_id);
    if (this.tool !== "place") return;
    this.placeSplit = placement;
    this.requestRedraw();
  }

  private async commitStripSplit(at: Pt, split: StripSplitPlacement) {
    const sheet = this.store.activeSheet;
    if (!sheet) return;
    try {
      await this.send({
        type: "split_strip_symbol",
        sheet_id: split.sheetId,
        entity_id: split.entityId,
        poles: split.poles,
        to_sheet_id: sheet.id,
        at,
      });
    } catch (e) {
      // 断られた理由は、クリックした図面の上に表示する。位置の指定は続ける
      useToastsStore().push({
        kind: "err",
        title: i18n.global.t("terminals.split.refused"),
        body: inlineErrorText(e, "write"),
        detail: String(e),
      });
      return;
    }
    this.setTool("select");
    useUiStore().log(i18n.global.t("terminals.split.placedLog", { reference: split.reference }));
    this.requestRedraw();
  }

  /** ナビゲータからドラッグした予約接点を、ドロップした位置 (キャンバス座標) へ置く。 */
  async dropPlacement(screen: Pt) {
    if (this.tool !== "place" || !this.placeReference) return;
    await this.commitPlace(this.snap(this.vp.toWorld(screen)));
  }

  /**
   * 未配置部品をフットプリントとして置くモードに入る (未配置部品パネルの行から)。
   * ゴーストがカーソルに付き、Rで0/90度を切り替え、クリックで確定する。
   */
  startFootprintPlacement(component: UnplacedComponent) {
    if (!this.toolAllowed("footprint")) {
      useUiStore().log(i18n.global.t("panel.panelToolLog"), "warning");
      return;
    }
    this.setTool("footprint");
    this.placeFootprint = component;
    this.placeRotation = 0;
    this.requestRedraw();
  }

  /**
   * 回路マクロの配置モードに入る (ゴースト表示 → クリックで確定)。
   * バリアントは既定の"A"、回転は0から始める。値セットは挿入ダイアログで選んだものを
   * そのまま持ち回る (⌘Vの無名マクロには値セットが無いのでnull)。
   */
  startMacroPlacement(macro: Macro, opts: { fromLibrary?: boolean; valueSet?: string | null } = {}) {
    this.tool = "macro";
    this.store.selection = new Set();
    this.placeMacro = {
      macro,
      fromLibrary: opts.fromLibrary ?? true,
      valueSet: opts.valueSet ?? null,
    };
    this.macroVariantIndex = 0;
    this.placeRotation = 0;
    this.placeMirror = false;
    this.placeSymbolId = null;
    this.placePart = null;
    this.wireAnchors = [];
    this.dragMode = "none";
    this.requestRedraw();
  }

  /**
   * 配置中のマクロ (左右反転して置くときは、反転した写し)。ゴーストと確定が同じものを使う。
   * 反転は「基準点を通る縦の軸で裏返す → 回転」の順で、配置中のシンボルの X / Y キーと同じ。
   */
  private placedMacro(): Macro | null {
    if (!this.placeMacro) return null;
    return this.placeMirror ? mirrorMacro(this.placeMacro.macro) : this.placeMacro.macro;
  }

  /** 配置中のマクロのバリアントキー ("A"が既定)。 */
  get macroVariantKey(): string {
    if (!this.placeMacro) return DEFAULT_VARIANT;
    const keys = macroVariantKeys(this.placeMacro.macro);
    return keys[this.macroVariantIndex % keys.length] ?? DEFAULT_VARIANT;
  }

  /** Tab: バリアントを次へ巡回する (1つしか無ければ変わらない)。 */
  cycleMacroVariant() {
    if (!this.placeMacro) return;
    const keys = macroVariantKeys(this.placeMacro.macro);
    this.macroVariantIndex = (this.macroVariantIndex + 1) % keys.length;
    this.requestRedraw();
  }

  /**
   * 確定時にRustへ渡す引数。ライブラリのマクロはidで、⌘Vの無名マクロは
   * マクロそのものを渡す (ファイルが無いのでidを引けない)。
   */
  macroApplyArgs(at: Pt): MacroApplyArgs | null {
    const sheet = this.store.activeSheet;
    if (!sheet || !this.placeMacro) return null;
    const common = {
      variant: this.macroVariantKey,
      valueSet: this.placeMacro.valueSet,
      sheetId: sheet.id,
      at: { x: at.x, y: at.y },
      rotation: this.placeRotation,
    };
    // 反転した写しはライブラリに無いので、マクロそのものを渡す (値セットとバリアントは写しも持つ)
    return this.placeMacro.fromLibrary && !this.placeMirror
      ? { kind: "library", macroId: this.placeMacro.macro.id, ...common }
      : { kind: "inline", macro: this.placedMacro()!, ...common };
  }

  /**
   * マクロを1回の編集として挿入する (undo一発で全体が戻る)。
   * 確定後もマクロツールのままなので、同じマクロを続けて何個でも置ける。
   */
  async commitMacro(at: Pt) {
    const args = this.macroApplyArgs(at);
    if (!args) return;
    try {
      await this.inOrder(async () => {
        const patch = await (args.kind === "library"
          ? ipc.applyMacro(
              args.macroId,
              args.variant,
              args.valueSet,
              args.sheetId,
              args.at,
              args.rotation,
            )
          : ipc.applyMacroInline(
              args.macro,
              args.variant,
              args.valueSet,
              args.sheetId,
              args.at,
              args.rotation,
            ));
        this.store.applyEdit(patch);
      });
    } catch (e) {
      // 利用者には失敗したことと対処をトーストで伝え、元の理由は一覧の行に残す
      useToastsStore().push({
        kind: "err",
        title: i18n.global.t("toast.macroInsertFailed"),
        body: inlineErrorText(e, "read"),
        detail: String(e),
      });
    }
    this.requestRedraw();
  }

  private snap(p: Pt): Pt {
    return this.snapEnabled ? this.vp.snap(p) : p;
  }

  /**
   * 配線の点を置く位置。グリッド外のピン (free_pins のシンボル) が近ければそのピンちょうど、
   * それ以外はグリッド。
   */
  private wireTarget(world: Pt): Pt {
    return offGridPinNear(this.store.activeSheet, this.store.resolveInstance, world) ?? this.snap(world);
  }

  /** 描きかけの配線にカーソルまでの区間を足した折れ線 (プレビュー用)。 */
  private wirePreviewPoints(): Point[] {
    if (!this.wireAnchors.length) return [];
    const to = this.cursorRaw ? this.wireTarget(this.cursorRaw) : this.cursorWorld;
    return expandAnchors([
      ...this.wireAnchors,
      { at: to, horizontalFirst: this.wireHorizontalFirst, ortho: this.orthoEnabled },
    ]);
  }

  /**
   * カーソル位置のエンティティid (上にあるものを優先)。
   *
   * シンボルは**外形の囲み矩形**で判定する (ブロックのように大きさがピン表で決まる
   * シンボルでも、外形の中ならどこでも掴めるようにするため)。実機ブロック表示 (G7) の
   * コイルは、描かれているブロックの外形そのもので判定する (小さなコイル図形の範囲だけ
   * しか掴めない、ということが起きないように)。定義を引けないシンボル
   * (属性が壊れたブロック) だけは、置いた位置まわりの固定半径で拾って直せるようにする。
   */
  hitTest(world: Pt): string | null {
    const sheet = this.store.activeSheet;
    if (!sheet) return null;
    const blocks = this.store.sheetAnnotations?.relay.deviceBlocks;
    // 表示クラスで非表示にした要素は掴めない (見えないものを選択・削除しない)
    const entities = Object.values(sheet.entities).filter(this.isVisible);
    // 許容距離は画面上の大きさで決める (縮小表示でも拡大表示でも同じ掴みやすさ)
    const HIT_TOLERANCE = HIT_TOLERANCE_PX / this.vp.scale;
    const SYMBOL_HIT_PAD = SYMBOL_HIT_PAD_PX / this.vp.scale;
    for (const e of entities) {
      if (e.kind === "symbol") {
        const def = this.store.resolveInstance(e);
        if (!def) {
          if (Math.hypot(world.x - e.at.x, world.y - e.at.y) <= SYMBOL_HIT_RADIUS) return e.id;
          continue;
        }
        const block = blocks?.get(e.id);
        const { min, max } = block ? deviceBlockBounds(e, block) : symbolBounds(e, def);
        if (
          world.x >= min.x - SYMBOL_HIT_PAD &&
          world.x <= max.x + SYMBOL_HIT_PAD &&
          world.y >= min.y - SYMBOL_HIT_PAD &&
          world.y <= max.y + SYMBOL_HIT_PAD
        ) {
          return e.id;
        }
      } else if (e.kind === "junction" || e.kind === "net_label") {
        if (Math.hypot(world.x - e.at.x, world.y - e.at.y) <= HIT_TOLERANCE * 1.5) return e.id;
      } else if (e.kind === "text") {
        // 注記は書かれている文字の範囲で掴む (基準位置で左右どちらへ伸びるかが変わる)
        const { min, max } = noteBounds(inSheetSize(sheet, e));
        if (
          world.x >= min.x - SYMBOL_HIT_PAD &&
          world.x <= max.x + SYMBOL_HIT_PAD &&
          world.y >= min.y - SYMBOL_HIT_PAD &&
          world.y <= max.y + SYMBOL_HIT_PAD
        ) {
          return e.id;
        }
      }
    }
    for (const e of entities) {
      if (e.kind !== "wire") continue;
      for (let i = 0; i + 1 < e.points.length; i++) {
        if (segmentDistance(world, e.points[i], e.points[i + 1]) <= HIT_TOLERANCE) return e.id;
      }
    }
    // 図形は輪郭で掴む (塗りの下にある配線・記号を選びたいことのほうが多い)
    for (const e of entities) {
      if (e.kind === "shape" && shapeHitTest(e, world, HIT_TOLERANCE)) return e.id;
    }
    // ケーブル定義線 (配線を横切る斜線そのもの)
    for (const e of entities) {
      if (isCable(e) && cableHit(e, world, HIT_TOLERANCE)) return e.id;
    }
    // ハーネス境界は最後 (囲みの中身を選びたいことのほうが多い)。破線そのものを掴む
    for (const e of entities) {
      if (e.kind !== "harness" || e.points.length < 2) continue;
      for (let i = 0; i < e.points.length; i++) {
        const a = e.points[i];
        const b = e.points[(i + 1) % e.points.length];
        if (segmentDistance(world, a, b) <= HIT_TOLERANCE) return e.id;
      }
    }
    // 電線品番凡例ブロックは矩形の中で掴む
    for (const e of entities) {
      if (e.kind === "wire_legend" && inRect(world, wireLegendRect(sheet, this.store.project?.wire_parts, e))) {
        return e.id;
      }
    }
    // 盤の要素は描いた順の逆 (凡例表→フットプリント→レール→ダクト→盤外形) に拾う。
    // 盤外形は中身を選びたいことのほうが多いので最後に見る
    for (const e of entities) {
      if (e.kind === "panel_legend" && inRect(world, legendRect(sheet, e))) return e.id;
    }
    // 銘板・寸法線はフットプリントより手前に描くので先に拾う
    for (const e of entities) {
      if ((e.kind === "nameplate" || e.kind === "dimension") && panelMarkHit(sheet, e, world, HIT_TOLERANCE)) {
        return e.id;
      }
    }
    for (const e of entities) {
      if (e.kind === "footprint" && inRect(world, footprintRect(e))) return e.id;
    }
    for (const e of entities) {
      if (e.kind === "din_rail" && inRect(world, railRect(e))) return e.id;
    }
    for (const e of entities) {
      if (e.kind === "duct" && inRect(world, { x: e.at.x, y: e.at.y, w: e.w, h: e.h })) return e.id;
    }
    for (const e of entities) {
      if (e.kind === "panel_outline" && inRect(world, panelOutlineRect(e))) return e.id;
    }
    return null;
  }

  onPointerDown(screen: Pt, ev: PointerEvent) {
    const world = this.vp.toWorld(screen);
    this.dragStartScreen = screen;
    this.dragStartWorld = world;
    if (ev.button === 1 || this.spaceHeld) {
      this.dragMode = "pan";
      return;
    }
    if (ev.button !== 0) return;
    if (this.zoomWindow) {
      this.dragMode = "zoom_window";
      this.rubberEnd = world;
      return;
    }

    switch (this.tool) {
      case "select": {
        const hit = this.hitTest(world);
        if (hit) {
          if (ev.shiftKey) {
            const sel = new Set(this.store.selection);
            if (sel.has(hit)) sel.delete(hit);
            else sel.add(hit);
            this.store.selection = sel;
          } else if (!this.store.selection.has(hit)) {
            this.store.selection = new Set([hit]);
          }
          this.dragMode = "move";
          this.moveDelta = { x: 0, y: 0 };
        } else {
          if (!ev.shiftKey) this.store.selection = new Set();
          this.dragMode = "rubber";
          this.rubberEnd = world;
        }
        break;
      }
      case "wire": {
        const target = this.wireTarget(world);
        const last = this.wireAnchors[this.wireAnchors.length - 1];
        // 同じ位置への2回目のクリック (ダブルクリックの2打目) は点を増やさない
        if (last && samePoint(last.at, target)) break;
        this.wireAnchors.push({
          at: target,
          horizontalFirst: this.wireHorizontalFirst,
          ortho: this.orthoEnabled,
        });
        // ピンに着いたら配線を確定する (配線ツールのまま次の配線を始められる)
        if (this.wireAnchors.length >= 2 && this.allPins().some((pin) => samePoint(pin, target))) {
          void this.commitWire();
        }
        break;
      }
      case "place":
        void this.commitPlace(this.snap(world));
        break;
      case "macro":
        void this.commitMacro(this.snap(world));
        break;
      case "harness": {
        // ハーネス境界は矩形ドラッグ。押した点をグリッドに乗せて始点にする
        this.dragStartWorld = this.snap(world);
        this.rubberEnd = this.dragStartWorld;
        this.dragMode = "harness";
        break;
      }
      case "cable": {
        // ケーブル定義線は配線を斜めに横切るドラッグ (始点・終点をグリッドに乗せる)
        this.dragStartWorld = this.snap(world);
        this.rubberEnd = this.dragStartWorld;
        this.dragMode = "cable";
        break;
      }
      // 図形 (G10): 矩形・線・円はドラッグ、折れ線はクリックを重ねてダブルクリックで確定
      case "shape_rect":
      case "shape_line":
      case "shape_circle": {
        this.dragStartWorld = this.snap(world);
        this.rubberEnd = this.dragStartWorld;
        this.dragMode = "shape";
        break;
      }
      case "shape_polyline":
        this.shapePoints.push(this.snap(world));
        break;
      // 盤枠・ダクトは矩形ドラッグ、DINレールは水平ドラッグ (取付線は押した点の高さ)
      case "panel_outline":
      case "duct":
      case "din_rail": {
        this.dragStartWorld = this.snap(world);
        this.rubberEnd = this.dragStartWorld;
        this.dragMode = this.tool === "din_rail" ? "panel_rail" : "panel_rect";
        break;
      }
      case "footprint":
        void this.commitFootprint(this.snap(world));
        break;
      case "panel_legend":
        void this.commitPanelLegend(this.snap(world));
        break;
      case "nameplate": {
        // 部品をクリックすればその部品に結び付け、何も無い所なら単独の銘板にする
        const sheet = this.store.activeSheet;
        if (sheet) {
          const fp = this.visibleFootprintAt(sheet, world);
          useNameplatesStore().openFor(fp?.id ?? null, this.snap(world));
        }
        break;
      }
      case "dimension": {
        // 1点目・2点目をクリック (部品の上なら部品の中心に結び付く)。2点目で寸法線を置く
        const sheet = this.store.activeSheet;
        if (!sheet) break;
        const fp = this.visibleFootprintAt(sheet, world);
        const anchor: DimAnchor = fp ? { kind: "footprint", id: fp.id } : { kind: "point", at: this.snap(world) };
        if (!this.dimFirst) {
          this.dimFirst = anchor;
          useUiStore().hint(i18n.global.t("panelMarks.dimension.secondLog"));
        } else {
          const command = dimensionAddCommand(sheet, this.dimFirst, anchor);
          this.dimFirst = null;
          if (command) {
            void this.send(command).then(() => useUiStore().log(i18n.global.t("panelMarks.dimension.placedLog")));
          }
        }
        break;
      }
      case "wire_legend":
        void this.commitWireLegend(this.snap(world));
        break;
      case "junction":
        void this.commitJunction(world);
        break;
      case "net_label":
        this.clickNetLabel(world);
        break;
      case "text":
        this.clickText(world);
        break;
      case "wire_pick":
        this.pickWireType(world);
        break;
    }
    this.requestRedraw();
  }

  /** 接続点とネットラベルの位置を判定する材料。 */
  private placeContext(sheet: Sheet): PlaceContext {
    // グリッドスナップ中は、グリッドの半分まで離れた配線も掴む
    const tolerance = Math.max(HIT_TOLERANCE_PX / this.vp.scale, this.snapEnabled ? GRID_PITCH / 2 : 0);
    return { sheet, visible: this.isVisible, tolerance, snap: this.snapEnabled };
  }

  private async commitJunction(world: Pt) {
    const sheet = this.store.activeSheet;
    if (!sheet) return;
    useUiStore().showViewClass("wires");
    const target = junctionTarget(this.placeContext(sheet), world);
    if ("error" in target) {
      useUiStore().log(i18n.global.t(`placeTools.junction.${target.error}`), "warning");
      return;
    }
    if (this.placingJunctions.some((p) => samePoint(p, target.at))) return;
    this.placingJunctions.push(target.at);
    try {
      await this.inOrder(async () => {
        // 前の編集で配線が動いていたら、いまの図面で位置を決め直す
        const now = this.sheetById(sheet.id);
        const spot = now && junctionTarget(this.placeContext(now), world);
        if (spot && "at" in spot) await this.run([this.junctionCommand(sheet.id, spot.at)]);
        else if (spot) useUiStore().log(i18n.global.t(`placeTools.junction.${spot.error}`), "warning");
      });
    } finally {
      this.placingJunctions = this.placingJunctions.filter((p) => !samePoint(p, target.at));
    }
    this.requestRedraw();
  }

  private clickNetLabel(world: Pt) {
    const sheet = this.store.activeSheet;
    if (!sheet) return;
    useUiStore().showViewClass("net_labels");
    const target = labelTarget(this.placeContext(sheet), world, this.allPins(), this.snap(world));
    if ("error" in target) useUiStore().log(i18n.global.t("placeTools.labelCrossing"), "warning");
    else if ("existing" in target) useTextEntryStore().openExisting(sheet.id, target.existing);
    else useTextEntryStore().openNew("net_label", sheet.id, target.at, !target.attached);
  }

  private clickText(world: Pt) {
    const sheet = this.store.activeSheet;
    if (!sheet) return;
    useUiStore().showViewClass("texts");
    const id = this.hitTest(world);
    const hit = id ? sheet.entities[id] : undefined;
    if (hit?.kind === "text") useTextEntryStore().openExisting(sheet.id, hit);
    else useTextEntryStore().openNew("text", sheet.id, this.snap(world));
  }

  /** クリックした配線の線色と線径を現在の設定にして、元のツールへ戻る。 */
  private pickWireType(world: Pt) {
    const sheet = this.store.activeSheet;
    // 部品の外形や接続点と重なる所でも配線を取る
    const hit = sheet ? wireAt({ ...this.placeContext(sheet), tolerance: HIT_TOLERANCE_PX / this.vp.scale }, world) : null;
    if (!hit) {
      useUiStore().log(i18n.global.t("placeTools.pickNoWire"), "warning");
      return;
    }
    useWireTypeStore().takeFrom(hit);
    this.setTool(this.pickReturn);
  }

  /** 表示位置や倍率を変えたあと、カーソルが指す図面上の位置を合わせ直す (プレビューと確定がずれないように)。 */
  private syncCursor() {
    if (!this.cursorScreen) return;
    const world = this.vp.toWorld(this.cursorScreen);
    this.cursorRaw = world;
    this.cursorWorld = this.snapEnabled ? this.vp.snap(world) : world;
  }

  onPointerMove(screen: Pt, ev?: { altKey: boolean }) {
    this.cursorScreen = screen;
    if (ev) this.altHeld = ev.altKey;
    this.syncCursor();
    const world = this.vp.toWorld(screen);
    switch (this.dragMode) {
      case "pan":
        this.vp.pan(screen.x - this.dragStartScreen.x, screen.y - this.dragStartScreen.y);
        this.dragStartScreen = screen;
        break;
      case "move": {
        const snapped = this.snap({
          x: world.x - this.dragStartWorld.x,
          y: world.y - this.dragStartWorld.y,
        });
        this.moveDelta = this.railSnappedDelta(snapped);
        break;
      }
      case "rubber":
      case "zoom_window":
        this.rubberEnd = world;
        break;
      case "harness":
      case "cable":
      case "shape":
      case "panel_rect":
      case "panel_rail":
        this.rubberEnd = this.snap(world);
        break;
    }
    this.requestRedraw();
  }

  async onPointerUp() {
    const sheet = this.store.activeSheet;
    // 編集が図面に入るのを待つ間に、次のドラッグを始められるようにする (待った後で終わりにすると、次のドラッグが消える)
    const mode = this.dragMode;
    this.dragMode = "none";
    switch (mode) {
      case "zoom_window": {
        const a = this.dragStartWorld;
        const b = this.rubberEnd;
        // 動かさないクリックは範囲にしない (窓ズームのまま、次のドラッグを待つ)
        if (Math.max(Math.abs(b.x - a.x), Math.abs(b.y - a.y)) * this.vp.scale <= BOX_MIN_PX) break;
        this.vp.fitRect(a, b, this.viewSize.w, this.viewSize.h, 0, Infinity);
        this.endZoomWindow();
        this.syncCursor();
        break;
      }
      case "move": {
        const delta = this.moveDelta;
        this.moveDelta = { x: 0, y: 0 };
        this.planned = null;
        if (delta.x !== 0 || delta.y !== 0) {
          await this.commitTransform({ kind: "translate", dx: delta.x, dy: delta.y }, !this.altHeld);
        }
        break;
      }
      case "rubber": {
        if (sheet) {
          const a = this.dragStartWorld;
          const b = this.rubberEnd;
          const px = Math.max(Math.abs(b.x - a.x), Math.abs(b.y - a.y)) * this.vp.scale;
          if (px > BOX_MIN_PX) {
            // 左から右は窓選択 (全部入ったもの)、右から左は交差選択 (触れたものも)
            const sel = new Set(this.store.selection);
            const visibleGeometry = (e: Entity) => (this.isVisible(e) ? this.geometryOf(e) : null);
            for (const id of boxSelect(sheet, visibleGeometry, a, b, boxMode(a, b))) sel.add(id);
            this.store.selection = sel;
          }
        }
        break;
      }
      case "panel_rect":
      case "panel_rail": {
        // 盤の要素も1回のadd_entityコマンドで作る (undo一発で消える)
        if (sheet) {
          const command =
            this.tool === "panel_outline"
              ? panelOutlineAddCommand(sheet, this.dragStartWorld, this.rubberEnd)
              : this.tool === "duct"
                ? ductAddCommand(sheet, this.dragStartWorld, this.rubberEnd)
                : dinRailAddCommand(sheet, this.dragStartWorld, this.rubberEnd);
          if (command) {
            const added = this.tool; // 待つ間に選択ツールへ戻ることがある
            await this.send(command);
            useUiStore().log(i18n.global.t(`panel.added.${added}`));
            if (command.type === "add_entity" && command.entity.kind === "panel_outline") {
              this.warnOutlineMisfit(command.sheet_id, command.entity);
            }
          }
        }
        break;
      }
      case "shape": {
        // 図形を1回のadd_entityコマンドで作る (undo一発で消える)
        if (sheet && isShapeTool(this.tool)) {
          const kind = SHAPE_TOOLS[this.tool];
          const command = shapeAddCommand(sheet, kind, [
            { x: this.dragStartWorld.x, y: this.dragStartWorld.y },
            { x: this.rubberEnd.x, y: this.rubberEnd.y },
          ]);
          if (command) {
            await this.send(command);
            useUiStore().log(i18n.global.t(`shapes.added.${kind}`));
          }
        }
        break;
      }
      case "cable": {
        // 定義線を1回のadd_cableコマンドで置く (芯線割当はRust側が交差順に決める。undo一発)
        if (sheet) {
          const command = cableAddCommand(sheet, this.dragStartWorld, this.rubberEnd, this.store.project?.devices, this.store.project?.sheets.filter((s) => s.id !== sheet.id));
          if (command && command.type === "add_cable") {
            await this.send(command);
            const after = this.store.activeSheet;
            const placed = after?.entities[command.cable.id];
            const cores = placed && placed.kind === "cable" ? placed.cores.length : 0;
            useUiStore().log(i18n.global.t("cable.createdLog", { reference: command.cable.reference, cores }));
          }
        }
        break;
      }
      case "harness": {
        // 囲みを1回のadd_entityコマンドで作る (undo一発で消える)
        if (sheet) {
          const command = harnessAddCommand(sheet, this.dragStartWorld, this.rubberEnd, this.store.project?.devices, this.store.project?.sheets.filter((s) => s.id !== sheet.id));
          if (command && command.type === "add_entity" && command.entity.kind === "harness") {
            const { id, name } = command.entity;
            await this.send(command);
            const after = this.store.activeSheet;
            const count = after ? harnessWireCount(after, id) : 0;
            useUiStore().log(i18n.global.t("harness.createdLog", { name, count }));
          }
        }
        break;
      }
    }
    this.requestRedraw();
  }

  /**
   * ホイール・トラックパッド。マウスのホイールとピンチ (Ctrl+ホイール) はカーソル位置を中心に
   * 拡大・縮小し、トラックパッドの2本指スクロールは表示位置を動かす。
   */
  onWheel(screen: Pt, ev: WheelInput) {
    const action = this.wheel.classify(ev);
    if (action.kind === "zoom") this.vp.zoomAt(screen, action.factor);
    else this.vp.pan(action.dx, action.dy);
    this.syncCursor();
    this.requestRedraw();
  }

  /**
   * トラックパッドのピンチ (WebKit の gesturestart / gesturechange)。Safari 系の WebView は
   * ピンチを Ctrl+ホイールではなくこのイベントで届ける。カーソル位置を中心に拡大・縮小する。
   */
  onPinch(screen: Pt | null, ev: PinchInput) {
    const factor = this.wheel.pinch(ev);
    if (factor === null) return;
    // イベントが位置を持たないときは、カーソルの位置 (キャンバスの外なら中央) を中心にする
    const anchor = screen ?? this.cursorScreen ?? { x: this.viewSize.w / 2, y: this.viewSize.h / 2 };
    this.vp.zoomAt(anchor, factor);
    this.syncCursor();
    this.requestRedraw();
  }

  /**
   * エンティティ群を選択し、全部が見える位置と大きさで表示する
   * (検証結果・検索結果・デバイスナビゲータ・参照サーフィンのジャンプ)。
   */
  reveal(entityIds: string[]) {
    const sheet = this.store.activeSheet;
    if (!sheet || entityIds.length === 0) return;
    const ids = entityIds.filter((id) => id in sheet.entities);
    // ジャンプ先が非表示の表示クラスなら表示へ戻す (選択したのに見えない、を避ける)
    const ui = useUiStore();
    for (const id of ids) ui.showViewClass(entityViewClass(sheet.entities[id]));
    this.store.selection = new Set(ids);
    const bounds = this.boundsOf(ids);
    if (bounds && this.viewSize.w > 0) {
      this.vp.fitRect(bounds.min, bounds.max, this.viewSize.w, this.viewSize.h, 80, REVEAL_MAX_SCALE);
    }
    this.requestRedraw();
  }

  /**
   * 右クリック。配線ツールでは描きかけの配線を確定し (ツールはそのまま)、折れ線ツールでは
   * 折れ線を確定する。ツールが右クリックを使ったらtrue (呼び出し側はメニューを出さない)。
   */
  onRightClick(): boolean {
    if (this.tool === "wire") {
      void this.commitWire();
      return true;
    }
    if (this.tool === "shape_polyline" && this.shapePoints.length) {
      void this.commitPolyline();
      return true;
    }
    return false;
  }

  /** 配線を描いている途中か (点を1つ以上打った)。右クリックのメニューの出し分けに使う。 */
  get drawingWire(): boolean {
    return this.tool === "wire" && this.wireAnchors.length > 0;
  }

  /** 描きかけの配線を確定する (Enter と同じ)。 */
  confirmWire(): Promise<void> {
    return this.commitWire();
  }

  /** 描きかけの配線の点を1つ戻す (Backspace と同じ)。 */
  backWirePoint() {
    this.wireAnchors.pop();
    this.requestRedraw();
  }

  /** 描きかけの配線を取り消す (Esc と同じ。配線ツールのまま)。 */
  cancelWire() {
    this.wireAnchors = [];
    this.requestRedraw();
  }

  onDoubleClick() {
    // 窓ズームの間のクリックは作図に使わないので、描きかけの線も確定しない
    if (this.zoomWindow) return;
    // 選択ツールでは、ネットラベルの名前と文字の内容をその場で変更する
    if (this.tool === "select") this.editTextAt(this.dragStartWorld);
    if (this.tool === "wire") void this.commitWire();
    // 折れ線はダブルクリックで確定する (最後のクリックは点として数えない)
    if (this.tool === "shape_polyline") void this.commitPolyline();
  }

  /**
   * 選択ツールで表題欄の何もない場所か (ダブルクリックでシートのプロパティを開く)。
   * 図枠を表示していないとき、窓ズームの間、要素やネットラベルの文字の上では開かない。
   */
  onEmptyTitleBlock(world: Pt): boolean {
    const sheet = this.store.activeSheet;
    const frame = this.store.frameOptions?.frame;
    if (!sheet || !frame || this.tool !== "select" || this.zoomWindow) return false;
    if (useUiStore().hiddenViewClasses.has("frame")) return false;
    return inTitleBlock(sheet, frame, world) && !this.hitTest(world) && !netLabelAt(this.placeContext(sheet), world);
  }

  private editTextAt(world: Pt) {
    const sheet = this.store.activeSheet;
    if (!sheet) return;
    const id = this.hitTest(world);
    const hit = id ? sheet.entities[id] : undefined;
    const target = hit?.kind === "text" || hit?.kind === "net_label" ? hit : netLabelAt(this.placeContext(sheet), world);
    if (target) useTextEntryStore().openExisting(sheet.id, target);
  }

  /** キー入力を処理する。処理したらtrue (テストと、待ってから結果を見たい呼び出し用)。 */
  async onKeyDown(ev: KeyboardEvent): Promise<boolean> {
    const action = this.keyAction(ev);
    if (!action) return false;
    await action();
    return true;
  }

  /**
   * キー入力に対する動作を**その場で**決めて返す (このキーを使わなければnull)。
   * 呼び出し側は、動作が返ったらすぐブラウザ既定の動作 (Spaceのスクロール、Tabのフォーカス移動、
   * Backspaceの「戻る」) を止めてから、返った動作を実行する。
   */
  keyAction(ev: KeyboardEvent): (() => void | Promise<void>) | null {
    const mod = ev.metaKey || ev.ctrlKey;
    const key = ev.key.length === 1 ? ev.key.toLowerCase() : ev.key;
    if (ev.key === "Alt") {
      this.altHeld = true;
      return null;
    }
    if (ev.code === "Space") {
      return () => {
        this.spaceHeld = true;
      };
    }
    if (mod) {
      const hasSelection = this.store.selection.size > 0;
      switch (key) {
        case "z":
          return async () => {
            if (ev.shiftKey) await this.store.redo();
            else await this.store.undo();
            this.requestRedraw();
          };
        case "y":
          return async () => {
            await this.store.redo();
            this.requestRedraw();
          };
        // ⌘C/X/V/D: 選択範囲を無名マクロとして覚え、貼り付け・複製は同じ配置モードで置く。
        // 選択が空のときはキー入力を横取りしない (通常のコピーを邪魔しない)
        case "c":
          return hasSelection ? async () => void (await this.copySelection()) : null;
        case "x":
          return hasSelection ? () => this.cutSelection() : null;
        case "d":
          return hasSelection ? () => this.duplicateSelection() : null;
        case "v":
          return useMacrosStore().clipboard ? () => void this.pasteMacro() : null;
        case "a":
          return () => this.selectAll();
      }
      // それ以外の ⌘/Ctrl との組み合わせ (⌘W でウィンドウを閉じる等) はツールのキーとして扱わない
      return null;
    }
    switch (key) {
      case "Escape":
        if (this.zoomWindow) return () => this.toggleZoomWindow();
        return () => {
          // 描きかけの配線は捨てる (配線ツールのまま)。確定は Enter・右クリック・ダブルクリック
          if (this.tool === "wire" && this.wireAnchors.length) {
            this.wireAnchors = [];
            this.requestRedraw();
          } else if (this.tool === "shape_polyline" && this.shapePoints.length) void this.commitPolyline();
          else if (this.tool !== "select") this.setTool("select");
          else {
            this.store.selection = new Set();
            this.requestRedraw();
          }
        };
      case "Delete":
        // 削除は選択ツールのときだけ (ほかのツールの最中に部品が消えないように)
        return this.tool === "select" ? () => this.deleteSelection() : null;
      case "Backspace":
        // Backspace は使っているツールのもの: 配線・折れ線では最後の点を1つ戻す
        if (this.tool === "wire") {
          return () => {
            this.wireAnchors.pop();
            this.requestRedraw();
          };
        }
        if (this.tool === "shape_polyline") {
          return () => {
            this.shapePoints.pop();
            this.requestRedraw();
          };
        }
        return this.tool === "select" ? () => this.deleteSelection() : () => {};
      case "w":
        return () => this.setTool("wire");
      case "r":
        return this.transformAction("rotate");
      case "x":
      case "y":
        // 反転: X = 左右、Y = 上下
        return this.transformAction(key === "x" ? "mirror_x" : "mirror_y");
      case "/":
        // 配線の折れ曲がりの向き (横から先 / 縦から先) を入れ替える
        if (this.tool !== "wire") return null;
        return () => {
          this.wireHorizontalFirst = !this.wireHorizontalFirst;
          this.requestRedraw();
        };
      case "h":
      case "v":
        // AutoCAD Electrical と同じ: H = 横から先、V = 縦から先 (配線を描いている間だけ)
        if (this.tool !== "wire" || !this.wireAnchors.length) return null;
        return () => {
          this.wireHorizontalFirst = key === "h";
          this.requestRedraw();
        };
      case "Tab":
        return this.tool === "macro" && this.placeMacro ? () => this.cycleMacroVariant() : null;
      case "Enter":
        if (this.tool === "wire") return () => void this.commitWire();
        if (this.tool === "shape_polyline") return () => void this.commitPolyline();
        return null;
      case "f":
        return ev.shiftKey ? () => this.zoomToSelection() : () => this.fitSheet();
      case "Home":
        return () => this.fitSheet();
      case "+":
      case "=":
      case ";":
        // 日本語配列では + が Shift+; にある
        if (key === ";" && !ev.shiftKey) return null;
        return () => this.zoomBy(KEY_ZOOM_STEP);
      case "-":
        return () => this.zoomBy(1 / KEY_ZOOM_STEP);
      case "ArrowLeft":
      case "ArrowRight":
      case "ArrowUp":
      case "ArrowDown": {
        // 選択したものをグリッド1つ分動かす (配線は追従する。Alt を押していれば部品だけ)
        if (this.tool !== "select" || !this.store.selection.size) return null;
        const dx = key === "ArrowLeft" ? -GRID_PITCH : key === "ArrowRight" ? GRID_PITCH : 0;
        const dy = key === "ArrowUp" ? -GRID_PITCH : key === "ArrowDown" ? GRID_PITCH : 0;
        return () => this.commitTransform({ kind: "translate", dx, dy }, !ev.altKey);
      }
    }
    return null;
  }

  onKeyUp(ev: KeyboardEvent) {
    if (ev.code === "Space") this.spaceHeld = false;
    if (ev.key === "Alt") this.altHeld = false;
  }

  /** 選択ツールで何か選んでいて、回転・反転できるか。 */
  private canTransformSelection(): boolean {
    return this.tool === "select" && this.store.selection.size > 0;
  }

  /**
   * 回転・反転の操作 (R / X / Y キー、リボン、右クリックメニュー)。配置の途中なら置くものの向きを
   * 変え、選択ツールなら選択を変える。いまはできなければnull。
   */
  transformAction(kind: TransformKind): (() => void | Promise<void>) | null {
    // 盤のフットプリントは0度と90度だけ (v1の描画がこの2つしか持たない)
    if (kind === "rotate" && this.tool === "footprint") {
      return () => {
        this.placeRotation = this.placeRotation === 0 ? 90 : 0;
        this.requestRedraw();
      };
    }
    const placing =
      kind === "rotate"
        ? this.tool === "place" || this.tool === "macro"
        : this.tool === "place" || (this.tool === "macro" && !!this.placeMacro);
    if (placing) {
      return () => {
        if (kind === "rotate") this.placeRotation = (this.placeRotation + 90) % 360;
        else {
          this.placeMirror = !this.placeMirror;
          this.placeRotation = ((kind === "mirror_x" ? 360 : 540) - this.placeRotation) % 360;
        }
        this.requestRedraw();
      };
    }
    return this.canTransformSelection() ? () => this.transformSelection(kind) : null;
  }

  /**
   * 選択したものを、その中心で90度回す・左右に反転する・上下に反転する。
   * 部品のピンにつながった配線は追従する。1回の編集 (元に戻す1回で戻る)。
   */
  private transformSelection(kind: TransformKind): Promise<void> {
    return this.commitTransform((sheet, ids) => ({ kind, pivot: selectionPivot(sheet, ids, this.boxOf, kind) }), true);
  }

  /** 前の編集が図面に反映されてから`edit`を始める。 */
  private inOrder<T>(edit: () => Promise<T>): Promise<T> {
    return this.store.inOrder(edit);
  }

  /** コマンドを1つ、前の編集のあとに実行する。 */
  private send(command: Command) {
    return this.inOrder(() => this.store.execute(command));
  }

  /**
   * 移動ドラッグ中の計画 (追従する配線をプレビューに出す)。描くときに求めるので、計算が追いつかない
   * 大きな図面でも、途中の位置の計算はたまらない。移動量・図面・選択・Altキーが同じなら計算し直さない。
   */
  private get movePlan(): TransformPlan | null {
    const sheet = this.store.activeSheet;
    const { x: dx, y: dy } = this.moveDelta;
    if (!sheet || (dx === 0 && dy === 0)) return null;
    const key = [dx, dy, this.altHeld, sheet.id, this.store.revision, this.store.selection];
    if (this.planned?.key.every((v, i) => v === key[i])) return this.planned.plan;
    const plan = this.planFor(sheet, [...this.store.selection], { kind: "translate", dx, dy }, !this.altHeld);
    this.planned = { key, plan };
    return plan;
  }

  /** 変形の計画。図面を調べる回数が多いので、変更の監視 (Vueの代理オブジェクト) を外した図面で計算する。 */
  private planFor(sheet: Sheet, ids: string[], t: Transform | ReadonlyMap<string, Transform>, follow: boolean): TransformPlan {
    const resolve = (inst: SymbolInstance) => toRaw(this.store.resolveInstance(inst));
    return planTransform(toRaw(sheet), resolve, ids, t, { follow, boxOf: this.boxOf });
  }

  /** 決まったときに表示していたシート (順番を待つ間に、タブを切り替えたりシートを削除したりすることがある)。 */
  private sheetById(id: string | undefined): Sheet | undefined {
    return this.store.project?.sheets.find((s) => s.id === id);
  }

  /**
   * 選択したものを動かす・回す・反転する。`follow`なら部品のピンにつながった配線の端も追従し、
   * 動いた配線の端がほかの配線の途中に乗ったらそこへ接続点を足す。全部で1回の編集。
   */
  private commitTransform(
    transform: Transform | ((sheet: Sheet, ids: string[]) => Transform),
    follow: boolean,
  ): Promise<void> {
    // キーを続けて押したとき、前の編集が届く前の図面から次を計算すると配線がピンから外れる。順に流す
    // 動かすものは、操作した時点のシートと選択で決める
    const sheetId = this.store.activeSheet?.id;
    const picked = [...this.store.selection];
    return this.inOrder(() => this.commitTransformNow(sheetId, picked, transform, follow));
  }

  private async commitTransformNow(
    sheetId: string | undefined,
    picked: string[],
    transform: Transform | ((sheet: Sheet, ids: string[]) => Transform),
    follow: boolean,
  ) {
    const sheet = this.sheetById(sheetId);
    // 待つ間に削除されたものは除く
    const ids = picked.filter((id) => sheet?.entities[id]);
    if (!sheet || !ids.length) return;
    const t = typeof transform === "function" ? transform(sheet, ids) : transform;
    const plan = this.planFor(sheet, ids, t, follow);
    // 回転・反転を受け付けない要素 (DINレールの回転、部品に結び付いた銘板) はそのまま残し、その数を伝える
    // (配線・接続点・ラベルが残るのは、動かない部品につながっているため)
    if (t.kind !== "translate") {
      const done = new Set(plan.updates.map((e) => e.id));
      const skipped = ids.filter((id) => !done.has(id) && !["wire", "junction", "net_label"].includes(sheet.entities[id].kind)).length;
      if (skipped) useUiStore().log(i18n.global.t("ui.transformSkippedLog", { count: skipped }), "warning");
    }
    await this.commitPlan(sheet, plan, t, follow ? ids : null);
  }

  /**
   * 部品・ネットラベル・盤の部品の向きを `degrees` にそろえる (複数選択のプロパティ、画面02)。
   * それぞれ自分の位置で回し、ピンにつながった配線は追従する。全部で1回の編集。
   */
  setRotation(ids: string[], degrees: number): Promise<void> {
    const sheetId = this.store.activeSheet?.id;
    return this.inOrder(() => this.setRotationNow(sheetId, ids, degrees));
  }

  private async setRotationNow(sheetId: string | undefined, ids: string[], degrees: number) {
    const sheet = this.sheetById(sheetId);
    if (!sheet) return;
    const turns = new Map<string, Transform>();
    const texts: Entity[] = [];
    for (const id of ids) {
      const e = sheet.entities[id];
      // 文字は配線とつながらないので、向きだけを書き換える
      if (e?.kind === "text" && (e.rotation ?? 0) !== degrees) texts.push({ ...e, rotation: degrees });
      if (e?.kind !== "symbol" && e?.kind !== "net_label" && e?.kind !== "footprint") continue;
      const quarters = ((((degrees - (e.rotation ?? 0)) % 360) + 360) % 360) / 90;
      // 盤の部品の向きは0度と90度だけなので、180度の違いは同じ向き
      const count = e.kind === "footprint" ? quarters % 2 : quarters;
      if (count) turns.set(id, { kind: "rotate", pivot: e.kind === "footprint" ? selectionPivot(sheet, [id]) : e.at, turns: count });
    }
    if (!turns.size && !texts.length) return;
    const plan = this.planFor(sheet, [...turns.keys()], turns, true);
    await this.commitPlan(sheet, { ...plan, updates: [...plan.updates, ...texts] }, { kind: "rotate", pivot: { x: 0, y: 0 } }, [...turns.keys()]);
  }

  /**
   * 計画を、配線の後始末と接続点を含めた1回の編集にして送る。回転・反転で接続が変わる場合は、何も変えずに断る
   * (Rustの`transform_commands`と同じ。`following`は追従させて動かしたもの。追従させないときはnull)。
   */
  private async commitPlan(sheet: Sheet, plan: TransformPlan, t: Transform, following: string[] | null) {
    const resolve = (inst: SymbolInstance) => toRaw(this.store.resolveInstance(inst));
    if (following && t.kind !== "translate" && changesConnections(toRaw(sheet), plan, t, resolve, following)) {
      useUiStore().log(i18n.global.t(t.kind === "rotate" ? "ui.rotateRefusedLog" : "ui.mirrorRefusedLog"), "warning");
      return;
    }
    // 追従した端が反対側の端に重なって長さが無くなった配線は、残さず消す。
    // ただし、配線を消すとつながりが無くなる位置なら残す: 2つのピンが重なった位置と、ほかの配線が通らない
    // ネットラベルの位置
    const after = applyPlan(sheet, plan, t);
    const others = Object.values(after.entities);
    const onlyLabel = (p: Point) =>
      others.some((e) => e.kind === "net_label" && samePoint(e.at, p)) &&
      !others.some((e) => e.kind === "wire" && !e.points.every((q) => samePoint(q, e.points[0])) && onPath(p, e.points));
    const joinsPins = (p: Point) => plan.pinsAfter.filter((q) => samePoint(q, p)).length >= 2 || onlyLabel(p);
    const dead = new Set(
      plan.updates
        .filter(
          (e) => e.kind === "wire" && e.points.every((p) => samePoint(p, e.points[0])) && !joinsPins(e.points[0]),
        )
        .map((e) => e.id),
    );
    const commands = planCommands(sheet.id, { ...plan, updates: plan.updates.filter((e) => !dead.has(e.id)) }, t);
    if (dead.size) commands.push({ type: "delete_entities", sheet_id: sheet.id, ids: [...dead] });
    // 接続点の過不足は、編集後の図面で調べる (一緒に動かした接続点は動いた先にある)
    const remaining = {
      ...after,
      entities: Object.fromEntries(Object.entries(after.entities).filter(([id]) => !dead.has(id))),
    };
    const changed = plan.changedWires.filter((w) => !dead.has(w.id));
    if (plan.stale.length) {
      commands.push({ type: "delete_entities", sheet_id: sheet.id, ids: plan.stale });
      for (const id of plan.stale) delete remaining.entities[id];
    }
    // 配線の途中に載っていたピンが離れたら、元の位置からつなぐ配線を足す
    for (const link of plan.links) {
      const entity: Entity = { ...link, kind: "wire", id: crypto.randomUUID() };
      changed.push({ id: entity.id, points: entity.points });
      commands.push({ type: "add_entity", sheet_id: sheet.id, entity });
    }
    const spots = missingJunctions(remaining, changed, plan.pinsAfter);
    const marked = Object.values(remaining.entities).flatMap((e) => (e.kind === "junction" ? [e.at] : []));
    for (const at of plan.ties) {
      if (![...marked, ...plan.pinsAfter, ...spots].some((q) => samePoint(q, at))) spots.push(at);
    }
    for (const at of spots) commands.push(this.junctionCommand(sheet.id, at));
    await this.run(commands);
    this.requestRedraw();
  }

  /** ⌘A: 表示中のシートの要素を全部選ぶ (選択ツールへ戻る)。 */
  selectAll() {
    const sheet = this.store.activeSheet;
    if (!sheet) return;
    if (this.tool !== "select") this.setTool("select");
    // 表示クラスで非表示にした要素は選ばない
    this.store.selection = new Set(
      Object.values(sheet.entities)
        .filter(this.isVisible)
        .map((e) => e.id),
    );
    this.requestRedraw();
  }

  /** ⌘X: 選択範囲を覚えてから削除する (⌘Vで別の場所へ置ける)。 */
  async cutSelection() {
    const sheetId = this.store.activeSheet?.id;
    const picked = [...this.store.selection]; // 覚えたものを削除する (待つ間に選び直すことがある)
    if (await this.copySelection()) await this.deleteItems(sheetId, picked);
  }

  /** ⌘D: 選択範囲の複製をカーソルに付けて、置く位置を選ぶ。 */
  async duplicateSelection() {
    if (await this.copySelection()) this.pasteMacro();
  }

  /**
   * ⌘C: 選択範囲を無名マクロとしてメモリに覚える (ファイルには書かない)。
   * 選択が空のときはキー入力を横取りしない (通常のコピーを邪魔しない)。
   */
  async copySelection(): Promise<boolean> {
    const sheet = this.store.activeSheet;
    if (!sheet || this.store.selection.size === 0) return false;
    const ids = [...this.store.selection];
    const copied = await this.inOrder(() => useMacrosStore().copy(sheet.id, ids));
    if (!copied) return false;
    useUiStore().log(i18n.global.t("macros.copiedLog", { count: ids.length }));
    return true;
  }

  /** ⌘V: 覚えている無名マクロの配置モードへ入る (何もコピーしていなければ何もしない)。 */
  pasteMacro(): boolean {
    const pasted = useMacrosStore().paste();
    if (!pasted) return false;
    this.startMacroPlacement(pasted, { fromLibrary: false });
    useUiStore().hint(i18n.global.t("macros.pasteMirrorLog"));
    return true;
  }

  async deleteSelection() {
    await this.deleteItems(this.store.activeSheet?.id, [...this.store.selection]);
  }

  private async deleteItems(sheetId: string | undefined, picked: string[]) {
    if (!sheetId || !picked.length) return;
    await this.inOrder(async () => {
      const ids = picked.filter((id) => this.sheetById(sheetId)?.entities[id]);
      if (ids.length) await this.store.execute({ type: "delete_entities", sheet_id: sheetId, ids });
    });
    // 待つ間に選び直したものは、選んだままにする
    this.store.selection = new Set([...this.store.selection].filter((id) => !picked.includes(id)));
    this.requestRedraw();
  }

  /**
   * 参照記号の自動採番 (接頭辞 + 既存最大値+1)。**プロジェクト全体**で数える:
   * シートごとに数えると2枚目の最初のリレーもK1になり、帳票で1枚目のK1と同じ機器になる。
   */
  nextReference(prefix: string, sheetId: string | null = this.store.activeSheetId): string {
    return nextProjectReference(this.store.project, prefix, sheetId);
  }

  /**
   * 配置ゴーストのシンボル (カーソル位置・現在の回転・配置に使う属性つき)。
   * ブロックは形が属性 (ピン表) で決まるので、ゴーストもこの属性から描く。
   */
  ghostInstance(): SymbolInstance | null {
    if (this.tool !== "place" || !this.placeSymbolId) return null;
    if (this.placeSplit) return { ...this.placeSplit.ghost, at: this.cursorWorld };
    return {
      id: "ghost",
      symbol_id: this.placeSymbolId,
      at: this.cursorWorld,
      rotation: this.placeRotation,
      mirror: this.placeMirror,
      reference: "",
      value: "",
      attrs: this.placePart?.attrs ?? {},
    };
  }

  /**
   * 移動量をDINレールへ吸い付かせる (フットプリントを1つだけ動かしているとき)。
   * 盤以外の要素・複数選択のときは何もしない。
   */
  private railSnappedDelta(delta: Pt): Pt {
    const sheet = this.store.activeSheet;
    if (!sheet || this.store.selection.size !== 1) return delta;
    const [id] = [...this.store.selection];
    const e = sheet.entities[id];
    if (!e || e.kind !== "footprint") return delta;
    return railSnapDelta(sheet, e, delta);
  }

  /**
   * 未配置部品をフットプリントとして確定する。置いたら選択ツールへ戻る
   * (同じ部品は1台しか無いので、続けて置けると二重配置になる)。
   */
  private async commitFootprint(at: Pt) {
    const sheet = this.store.activeSheet;
    const component = this.placeFootprint;
    if (!sheet || !component) return;
    await this.send(footprintAddCommand(sheet, component, at, this.placeRotation));
    // 選択ツールへ戻ると案内が消えるので、結果のメッセージはそのあとに出す
    this.setTool("select");
    useUiStore().log(
      i18n.global.t("panel.placedLog", {
        reference: component.reference,
        part: component.part_no,
      }),
    );
    this.requestRedraw();
  }

  /**
   * 凡例表を1つ置いて選択ツールへ戻る。中身は描画のたびにシートのフットプリントから
   * 導出するので、ここで決めるのは置き場所だけ。
   */
  private async commitPanelLegend(at: Pt) {
    const sheet = this.store.activeSheet;
    if (!sheet) return;
    await this.send(panelLegendAddCommand(sheet, at));
    this.setTool("select");
    useUiStore().log(i18n.global.t("panel.legendPlacedLog"));
    this.requestRedraw();
  }

  /**
   * 電線品番凡例ブロックを1つ置いて選択ツールへ戻る。中身は描画のたびにシートの配線から
   * 導出するので、ここで決めるのは置き場所だけ。
   */
  private async commitWireLegend(at: Pt) {
    const sheet = this.store.activeSheet;
    if (!sheet) return;
    await this.send(wireLegendAddCommand(sheet, at));
    this.setTool("select");
    useUiStore().log(i18n.global.t("wireLegend.placedLog"));
    this.requestRedraw();
  }

  private commitPlace(at: Pt): Promise<void> {
    if (this.placeSplit) return this.commitStripSplit(at, this.placeSplit);
    const sheet = this.store.activeSheet;
    const ghost = this.ghostInstance();
    const def = ghost ? this.store.resolveInstance(ghost) : undefined;
    if (!sheet || !ghost || !def) return Promise.resolve();
    // クリックした時点の向き・部品・予約接点を使う (順番を待つ間に道具が変わることがある)
    const rotation = this.placeRotation;
    const mirror = this.placeMirror;
    const placePart = this.placePart;
    const reserved = this.placeReference;
    const label = this.placeLabel;
    // 参照記号は前の部品が図面に入ってから決める (先に決めると、続けたクリックで番号が重なる)
    return this.inOrder(async () => {
      // 予約接点は1個だけ: 前のクリックで置き終えていたら、続きのクリックでは置かない
      if (reserved && this.placeReference !== reserved) return;
      const entity: Entity = {
        kind: "symbol",
        id: crypto.randomUUID(),
        symbol_id: ghost.symbol_id,
        at,
        rotation,
        mirror,
        // 値がネット名になる印 (電源の印) は部品ではないので、参照記号を振らない
        reference: reserved ?? (def.net_from_value ? "" : this.nextReference(prefixFor(this.store.project?.prefix_set, def.id, def.ref_prefix), sheet.id)),
        value: placePart?.value ?? "",
        attrs: placePart?.attrs ?? {},
      };
      if (!(await this.run([{ type: "add_entity", sheet_id: sheet.id, entity }]))) return;
      if (reserved) {
        // 予約接点は1個ずつ: 置いたら選択ツールへ戻る (同じ接点を二重に置かない)
        this.setTool("select");
        useUiStore().log(i18n.global.t("devices.placedLog", { label: label ?? entity.reference }));
      }
      this.requestRedraw();
    });
  }

  /**
   * 描きかけの配線を確定する (Enter・右クリック・ダブルクリック・ピンへの到着)。
   * 配線の端がほかの配線の途中に乗ったとき、ほかの配線の端がこの配線の途中に乗ったときは、
   * そこへ接続点を足す (配線と接続点で1回の編集)。途中どうしが交差しただけではつながない。
   * 確定後も配線ツールのまま。
   */
  private commitWire(): Promise<void> {
    const sheetId = this.store.activeSheet?.id;
    const pts = expandAnchors(this.wireAnchors);
    this.wireAnchors = [];
    if (!sheetId || pts.length < 2) {
      this.requestRedraw();
      return Promise.resolve();
    }
    const entity: Entity = {
      kind: "wire",
      id: crypto.randomUUID(),
      points: pts,
      color: this.wireColor,
      sq: this.wireSq,
      length_m: null,
      part_no: null,
      net: null,
    };
    // 分岐は前の配線が図面に入ってから調べる (先に調べると、続けて描いた分岐に接続点が付かない)
    return this.inOrder(async () => {
      const sheet = this.store.project?.sheets.find((s) => s.id === sheetId);
      if (!sheet) return;
      const commands: Command[] = [{ type: "add_entity", sheet_id: sheetId, entity }];
      for (const at of missingJunctions(sheet, [{ id: entity.id, points: pts }], this.pinsOf(sheet))) {
        commands.push(this.junctionCommand(sheetId, at));
      }
      if (await this.run(commands)) useWireTypeStore().used({ color: entity.color, sq: entity.sq });
      this.requestRedraw();
    });
  }

  /**
   * 折れ線を確定する (ダブルクリック・Enter・Esc)。点が1つ以下なら何も作らずに捨てる。
   * 確定後も折れ線ツールのままなので、続けて何本でも描ける。
   */
  private async commitPolyline() {
    const sheet = this.store.activeSheet;
    const pts = this.shapePoints;
    this.shapePoints = [];
    if (sheet && pts.length >= 2) {
      const command = shapeAddCommand(
        sheet,
        "polyline",
        pts.map((p) => ({ x: p.x, y: p.y })),
      );
      if (command) {
        await this.send(command);
        useUiStore().log(i18n.global.t("shapes.added.polyline"));
      }
    }
    this.requestRedraw();
  }

  private renderPlacePreview(ctx: CanvasRenderingContext2D) {
    const sheet = this.store.activeSheet;
    // 入力中と、カーソルが作図領域の外にあるときは表示しない
    if (!sheet || !this.cursorScreen || useTextEntryStore().session) return;
    const world = this.vp.toWorld(this.cursorScreen);
    if (this.tool === "junction") {
      const target = junctionTarget(this.placeContext(sheet), world);
      if ("at" in target) {
        drawPlaceMark(ctx, this.vp.toScreen(target.at), Math.max(2, junctionDotRMm(sheet) * this.vp.scale));
      }
    } else if (this.tool === "net_label") {
      const target = labelTarget(this.placeContext(sheet), world, this.allPins(), this.cursorWorld);
      if ("at" in target) drawPlaceMark(ctx, this.vp.toScreen(target.at), null);
    } else if (this.tool === "text") {
      drawPlaceMark(ctx, this.vp.toScreen(this.cursorWorld), null);
    }
  }

  /** 配線をよけて動かした、表示中のシートのシンボルの文字 (CanvasViewが描くたびに渡す)。 */
  movedCaptions?: ReadonlyMap<string, MovedCaption>;

  /** ツールのプレビューを描く (renderSheetの後に呼ぶ)。 */
  renderPreview(ctx: CanvasRenderingContext2D) {
    const vp = this.vp;
    // 窓ズームの範囲
    if (this.dragMode === "zoom_window") {
      const a = vp.toScreen(this.dragStartWorld);
      const b = vp.toScreen(this.rubberEnd);
      ctx.strokeStyle = theme.selection;
      ctx.setLineDash([4, 3]);
      ctx.lineWidth = 1.5;
      ctx.strokeRect(Math.min(a.x, b.x), Math.min(a.y, b.y), Math.abs(b.x - a.x), Math.abs(b.y - a.y));
      ctx.setLineDash([]);
    }
    // 配線プレビュー
    if (this.tool === "wire" && this.wireAnchors.length) {
      // 確定したときと同じ直角の折れ線を、カーソル (近くのピン) まで出す
      ctx.strokeStyle = wireColorScreen(this.wireColor);
      ctx.setLineDash([6, 4]);
      ctx.lineWidth = Math.max(1.2, 0.35 * vp.scale);
      ctx.beginPath();
      this.wirePreviewPoints().forEach((p, i) => {
        const s = vp.toScreen(p);
        if (i === 0) ctx.moveTo(s.x, s.y);
        else ctx.lineTo(s.x, s.y);
      });
      ctx.stroke();
      ctx.setLineDash([]);
    }
    this.renderPlacePreview(ctx);
    // 配置ゴースト (ブロックはピン表の属性どおりの形で出す)
    const ghost = this.ghostInstance();
    if (ghost) {
      const def = this.store.resolveInstance(ghost);
      if (def) {
        ctx.globalAlpha = 0.6;
        drawSymbol(ctx, vp, ghost, def, false, theme.selection);
        ctx.globalAlpha = 1;
      }
      if (this.placeSplit) {
        drawOperationChip(
          ctx,
          { x: 12, y: this.viewSize.h - 32 },
          i18n.global.t("terminals.split.placeChip", {
            reference: this.placeSplit.reference,
            terminals: this.placeSplit.label,
          }),
          i18n.global.t("terminals.split.placeChipHint"),
        );
      }
      if (this.placeLabel && this.cursorScreen) {
        drawOperationChip(
          ctx,
          { x: this.cursorScreen.x + 18, y: this.cursorScreen.y + 18 },
          i18n.global.t("devices.placeChip", { label: this.placeLabel }),
          i18n.global.t("devices.placeChipHint"),
        );
      }
    }
    // 回路マクロの配置ゴースト: 確定後と同じ回路をカーソル位置へ半透明で描く
    if (this.tool === "macro" && this.placeMacro) {
      const entities = placeMacroEntities(
        macroEntities(this.placedMacro()!, this.macroVariantKey),
        this.cursorWorld,
        this.placeRotation,
      );
      drawMacroGhost(ctx, vp, entities, (id) => this.store.resolveSymbol(id));
    }
    // 移動プレビュー: 選択物のピン/頂点を差分表示
    if (this.dragMode === "move" && (this.moveDelta.x || this.moveDelta.y)) {
      const sheet = this.store.activeSheet;
      if (sheet) {
        ctx.strokeStyle = theme.selection;
        ctx.setLineDash([4, 3]);
        ctx.lineWidth = 1.5;
        const plan = this.movePlan;
        const rigid = new Set(plan?.rigidIds);
        for (const id of this.store.selection) {
          const e = sheet.entities[id];
          // 選んだ配線でも、動かない部品につながっているものは追従する形で出す (下)
          if (!e || (plan && !rigid.has(id))) continue;
          if (e.kind === "wire" || e.kind === "harness" || e.kind === "shape" || isCable(e)) {
            ctx.beginPath();
            (isCable(e) && isRunCable(e) ? (e.run ?? []) : e.points).forEach((p, i) => {
              const s = vp.toScreen({ x: p.x + this.moveDelta.x, y: p.y + this.moveDelta.y });
              if (i === 0) ctx.moveTo(s.x, s.y);
              else ctx.lineTo(s.x, s.y);
            });
            if (e.kind === "harness") ctx.closePath();
            ctx.stroke();
          } else if (e.kind === "symbol") {
            const def = this.store.resolveInstance(e);
            const moved = { ...e, at: { x: e.at.x + this.moveDelta.x, y: e.at.y + this.moveDelta.y } };
            if (def) {
              ctx.globalAlpha = 0.5;
              // 文字は、つかんだときの並びのまま部品と一緒に動かす (置き直すのは離した後の1回だけ)
              const caption = this.movedCaptions?.get(id);
              const shifted = caption && shiftedCaption(caption, this.moveDelta);
              drawSymbol(ctx, vp, moved, def, false, theme.selection, true, undefined, shifted);
              ctx.globalAlpha = 1;
            }
          } else if ("at" in e && e.kind !== "dimension") {
            const s = vp.toScreen({ x: e.at.x + this.moveDelta.x, y: e.at.y + this.moveDelta.y });
            ctx.strokeRect(s.x - 4, s.y - 4, 8, 8);
          }
        }
        // 追従する配線 (選択していないが、動かす部品のピンにつながっている配線) の確定後の形
        const stroke = (points: Point[]) => {
          ctx.beginPath();
          points.forEach((p, i) => {
            const s = vp.toScreen(p);
            if (i === 0) ctx.moveTo(s.x, s.y);
            else ctx.lineTo(s.x, s.y);
          });
          ctx.stroke();
        };
        for (const w of plan?.changedWires ?? []) {
          if (!rigid.has(w.id) || !this.store.selection.has(w.id)) stroke(w.points);
        }
        for (const w of plan?.links ?? []) stroke(w.points);
        // 追従して動く定義線
        for (const e of plan?.updates ?? []) if (isCable(e) && !this.store.selection.has(e.id)) stroke(e.points);
        ctx.setLineDash([]);
      }
    }
    // ケーブル定義線のドラッグプレビュー
    if (this.dragMode === "cable") {
      const a = vp.toScreen(this.dragStartWorld);
      const b = vp.toScreen(this.rubberEnd);
      ctx.strokeStyle = theme.selection;
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(b.x, b.y);
      ctx.stroke();
    }
    // ハーネス境界のドラッグプレビュー (確定後と同じ破線で見せる)
    if (this.dragMode === "harness") {
      const preview = harnessRectPoints(this.dragStartWorld, this.rubberEnd);
      drawHarness(ctx, vp, preview, "", false);
    }
    // 図形のドラッグプレビュー (確定後と同じ形を選択色で見せる)
    if (this.dragMode === "shape" && isShapeTool(this.tool)) {
      const preview = newShape(SHAPE_TOOLS[this.tool], [
        { x: this.dragStartWorld.x, y: this.dragStartWorld.y },
        { x: this.rubberEnd.x, y: this.rubberEnd.y },
      ]);
      drawShape(ctx, vp, preview, true, scaleFactor(this.store.activeSheet));
    }
    // 折れ線の作図中プレビュー: 打った点 + カーソルまでの1本
    if (this.tool === "shape_polyline" && this.shapePoints.length) {
      const preview = newShape("polyline", [
        ...this.shapePoints.map((p) => ({ x: p.x, y: p.y })),
        { x: this.cursorWorld.x, y: this.cursorWorld.y },
      ]);
      drawShape(ctx, vp, preview, true, scaleFactor(this.store.activeSheet));
    }
    // 盤の作図プレビュー: 盤枠・ダクトは矩形、DINレールは帯 (確定後と同じ高さ)
    if (this.dragMode === "panel_rect" || this.dragMode === "panel_rail") {
      const a = vp.toScreen(this.dragStartWorld);
      const b = vp.toScreen(this.rubberEnd);
      ctx.strokeStyle = theme.selection;
      ctx.lineWidth = 1.5;
      ctx.setLineDash([5, 3]);
      if (this.dragMode === "panel_rail") {
        const half = (DIN_RAIL_H / 2) * vp.scale;
        ctx.strokeRect(Math.min(a.x, b.x), a.y - half, Math.abs(b.x - a.x), half * 2);
      } else {
        ctx.strokeRect(Math.min(a.x, b.x), Math.min(a.y, b.y), Math.abs(b.x - a.x), Math.abs(b.y - a.y));
      }
      ctx.setLineDash([]);
    }
    // フットプリントの配置ゴースト: 確定後と同じ矩形+参照記号をカーソル位置へ出す
    const sheetForGhost = this.store.activeSheet;
    if (this.tool === "footprint" && this.placeFootprint && sheetForGhost) {
      const component = this.placeFootprint;
      const at = footprintPlaceAt(sheetForGhost, component, this.cursorWorld, this.placeRotation);
      const size = footprintSize({ w: component.w, h: component.h, rotation: this.placeRotation });
      const s = vp.toScreen(at);
      ctx.globalAlpha = 0.7;
      ctx.fillStyle = panelTheme.footprint;
      ctx.strokeStyle = theme.selection;
      ctx.lineWidth = 1.5;
      ctx.fillRect(s.x, s.y, size.w * vp.scale, size.h * vp.scale);
      ctx.strokeRect(s.x, s.y, size.w * vp.scale, size.h * vp.scale);
      ctx.fillStyle = panelTheme.reference;
      setDrawingFont(ctx, 3, vp.scale * scaleFactor(sheetForGhost), "var(--mono-font, monospace)", "600 ");
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      drawingText(ctx, component.reference, s.x + (size.w * vp.scale) / 2, s.y + (size.h * vp.scale) / 2);
      ctx.textAlign = "start";
      ctx.textBaseline = "alphabetic";
      ctx.globalAlpha = 1;
    }
    // 矩形選択
    if (this.dragMode === "rubber") {
      const a = vp.toScreen(this.dragStartWorld);
      const b = vp.toScreen(this.rubberEnd);
      ctx.fillStyle = theme.selectionFill;
      ctx.strokeStyle = theme.selection;
      ctx.lineWidth = 1;
      // 交差選択 (右から左) は破線の枠で見分ける
      if (boxMode(this.dragStartWorld, this.rubberEnd) === "crossing") ctx.setLineDash([5, 3]);
      ctx.fillRect(a.x, a.y, b.x - a.x, b.y - a.y);
      ctx.strokeRect(a.x, a.y, b.x - a.x, b.y - a.y);
      ctx.setLineDash([]);
    }
    // ピンスナップマーカー: カーソル近傍のピンに菱形
    const sheet = this.store.activeSheet;
    if (sheet && ["wire", "place", "macro", "net_label"].includes(this.tool)) {
      for (const e of Object.values(sheet.entities)) {
        if (e.kind !== "symbol") continue;
        const def = this.store.resolveInstance(e);
        if (!def) continue;
        for (const pin of def.pins) {
          const wp = transformLocal(pin.at, e);
          if (Math.hypot(wp.x - this.cursorWorld.x, wp.y - this.cursorWorld.y) < 2.5) {
            const s = vp.toScreen(wp);
            ctx.strokeStyle = theme.annotation;
            ctx.lineWidth = 1.5;
            ctx.beginPath();
            ctx.moveTo(s.x, s.y - 6);
            ctx.lineTo(s.x + 6, s.y);
            ctx.lineTo(s.x, s.y + 6);
            ctx.lineTo(s.x - 6, s.y);
            ctx.closePath();
            ctx.stroke();
          }
        }
      }
    }
  }
}

/**
 * 接続点は置ける位置に丸を、ネットラベルと文字は置く位置に下線を表示する。
 */
function drawPlaceMark(ctx: CanvasRenderingContext2D, at: Pt, dot: number | null) {
  ctx.strokeStyle = theme.selection;
  ctx.fillStyle = theme.selection;
  ctx.lineWidth = 1.5;
  ctx.beginPath();
  if (dot !== null) {
    ctx.arc(at.x, at.y, dot, 0, Math.PI * 2);
    ctx.fill();
  } else {
    ctx.moveTo(at.x, at.y - 10);
    ctx.lineTo(at.x, at.y);
    ctx.lineTo(at.x + 24, at.y);
    ctx.stroke();
  }
}

/**
 * 作図領域の操作チップ (.pen DSキャンバス操作チップ): 主文+操作ヒントを1行で、暗い地+青枠で描く。
 * 予約接点の配置中にカーソルの右下へ出す。
 */
function drawOperationChip(ctx: CanvasRenderingContext2D, at: Pt, main: string, hint: string) {
  ctx.save();
  ctx.font = "10px 'Noto Sans JP', sans-serif";
  ctx.textAlign = "left";
  const pad = 8;
  const gap = 8;
  const w = ctx.measureText(main).width + gap + ctx.measureText(hint).width + pad * 2;
  const h = 20;
  ctx.fillStyle = theme.chipBg;
  ctx.strokeStyle = theme.chipBorder;
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.roundRect(at.x, at.y, w, h, 4);
  ctx.fill();
  ctx.stroke();
  ctx.textBaseline = "middle";
  ctx.fillStyle = theme.chipText;
  ctx.fillText(main, at.x + pad, at.y + h / 2);
  ctx.fillStyle = theme.chipHint;
  ctx.fillText(hint, at.x + pad + ctx.measureText(main).width + gap, at.y + h / 2);
  ctx.restore();
}
