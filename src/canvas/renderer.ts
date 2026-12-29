// Canvas2Dレンダラ本体。純関数でDOM非依存(ctxとviewportを受け取るだけ)。
// 描画順: 背景 → グリッド → JIS図枠 → 配線 → シンボル → ジャンクション → ラベル → 選択

import { shownWord } from "./drawingLang";
import { inSheetSize, scaleFactor } from "./sheets";
import { paperInSheetMm } from "./sheetFit";
import type { WireNumberGroup, Point, Shape, Sheet, SymbolDef, SymbolInstance, WireLegend as WireLegendEntity, WirePart } from "../ipc";
import type { Region } from "./agentOverlay";
import type { OverlayItem } from "./simOverlay";
import { frameImage } from "./frameImages";
import { withLatin } from "./strokeFont";
import {
  DEFAULT_FRAME_TEMPLATE,
  LINE_PITCH,
  REV_HEADERS,
  bindContextForSheet,
  effectiveRev,
  frameLayout,
  paperSizeMm,
  revisionLayout,
  visibleRevisions,
  type BindContext,
  type CellAlign,
  type FrameLayout,
  type FrameTemplate,
  type RevisionLayout,
  type RevisionRowLayout,
  type RevisionText,
} from "./frameTemplate";
import {
  captionLineAnchors,
  resolveInstanceDef,
  symbolBounds,
  captionAnchor,
  captionBounds,
  transformLocal,
} from "./dynamicSymbol";
// 循環import防止のため定義はdynamicSymbol.tsへ移した。他モジュールとの互換のため再エクスポートする
export { symbolBounds, transformLocal } from "./dynamicSymbol";
import { LEADER_STROKE_MM, leaderFor } from "./leader";
import { drawCable, isCable, isRunCable } from "./cable";
import { DIM_FONT, DIM_TICK, dimensionGeometry, nameplateLines, nameplateRect } from "./panelMarks";
import { HARNESS_DASH, HARNESS_FONT, harnessLabelAt } from "./harness";
import { MATE_LINE_DASH, mateLinkSegment, type MateLink } from "./mate";
import {
  SHAPE_DASH,
  shapeCircle,
  shapeFillColor,
  shapeRectCorners,
  shapeStrokeColor,
} from "./shapes";
import {
  JUMPER_BAR_STROKE_MM,
  jumperBars,
  parseJumperSpec,
  terminalLabels,
  terminalNumbers,
  terminalNumbersOfInstance,
} from "./terminalJumpers";
import { PIN_GROUP_CAPTION_TEXT_MM, PIN_GROUPS_ATTR, pinGroupBrackets } from "./pinGroups";
import { entityViewClass, type ViewClass } from "./viewClasses";
import {
  BALLOON_FONT,
  BALLOON_R,
  balloon,
  ductHatch,
  ducts,
  footprintRect,
  footprints,
  LEGEND_COLUMNS,
  LEGEND_COL_W,
  LEGEND_FONT,
  LEGEND_ROW_H,
  legendRect,
  legendRows,
  panelLegends,
  panelOutlineRect,
  panelOutlines,
  panelPlateRect,
  railRect,
  rails,
  type Rect,
} from "./panel";
import {
  LEGEND_COLUMNS as WIRE_LEGEND_COLUMNS,
  LEGEND_COL_W as WIRE_LEGEND_COL_W,
  LEGEND_FONT as WIRE_LEGEND_FONT,
  LEGEND_ROW_H as WIRE_LEGEND_ROW_H,
  legendRect as wireLegendRect,
  legendRows as wireLegendRows,
} from "./wireLegend";
import { agentRgba, panelTheme, theme, wireColorScreen } from "./theme";
import {
  FUNCTION_LABEL_FONT,
  LABEL_FONT,
  noteTurnDeg,
  REF_LABEL_DY,
  VALUE_LABEL_DY,
  canvasTextAlign,
  functionLabelBelow,
  functionLabelText,
  noteColor,
} from "./textStyle";
import { labelPlaces, type LabelPlaces, type MovedCaption, type WireText } from "./labelPlacement";
import { wireNumberFont } from "./wireNumbers";
import { JUMPER_DOT_R_MM, JUMPER_TEXT_HEIGHT_MM, type JumperMark } from "./jumperMarks";
import { wireNoteFont } from "./wireNotes";
import { JUNCTION_DOT_R_MM, junctionDotRMm, symbolWeightMm, vividWireColorScreen, WIRE_DASH, wireWeightOf } from "./wireStyle";
import { captionLayoutOf, type CaptionLine } from "./caption";
import { arrowHead } from "./shapes";
import { textSpacingOf, textStretchOf, withTextSpacing, withTextStretch } from "./strokeFont";
import { TAG_FONT, netTag, tagDest, tagDir } from "./netTag";
import { XREF_FONT, deviceXrefAt, xrefTextAt } from "./xref";
import { annotationScale } from "./annotationText";
import {
  CONTACT_MAP_FONT,
  contactMapLayout,
  deviceBlockBounds,
  deviceBlockLayout,
  deviceBlockLeadAxis,
  deviceBlockLeadEnd,
  deviceBlockTexts,
  type ContactMapRow,
  type DeviceBlock,
} from "./relayXref";
import { coilLocationAmong, coilLocationObstacles, contactMapOrigin, functionLabelPlacement, wireRects } from "./relayMarks";
import { GRID_PITCH, Viewport } from "./viewport";
import { drawingText, setDrawingFont } from "./textSize";

/** シンボル本体・ピングループ括弧の線幅 (mm)。svg.rsのSYMBOL_STROKEと一致。 */
export const SYMBOL_STROKE_MM = 0.3;
export { JUNCTION_DOT_R_MM, junctionDotRMm };
/** 盤の名前を外形の上端からどれだけ上に置くか (mm)。svg.rsのPANEL_LABEL_DYと一致。 */
const PANEL_LABEL_DY = 1.5;
/** フットプリントの型番の文字高さ (mm) と、参照記号からの送り (mm)。svg.rsと一致。 */
const FOOTPRINT_PART_NO_FONT = 2;
const FOOTPRINT_PART_NO_DY = 3;
/** 改訂欄の列幅 (記号 / 日付 / 内容 / 承認) mm。既定の図枠テンプレートのもの。 */
export const REV_COL_W = DEFAULT_FRAME_TEMPLATE.revision_block.col_w;
/** 改訂欄に描く最大行数。溢れた分は古い行から省略する (データは保持)。 */
export const REV_MAX_ROWS = DEFAULT_FRAME_TEMPLATE.revision_block.rows_max;

// 図枠の寸法・表題欄のセルは図枠テンプレート (frameTemplate.ts) が持つ。
// 既存の呼び出し元のために、そこから再輸出する。
export {
  DEFAULT_FRAME_TEMPLATE,
  REV_HEADERS,
  effectiveRev,
  frameLayout,
  paperSizeMm,
  revisionLayout,
  visibleRevisions,
};
export type { FrameTemplate, RevisionLayout, RevisionRowLayout };

export interface RenderOptions {
  selection: Set<string>;
  /** 非表示中の表示クラス (レイヤ、spec §4)。省略時は全表示。 */
  hidden?: ReadonlySet<ViewClass>;
  /** クロスヘア位置(スクリーンpx)。nullで非表示。 */
  cursor: { x: number; y: number } | null;
  /** 線番のまとまり (バックエンドの答え)。省略時は同じ文字の配線を束ねる。 */
  wireNumberGroups?: readonly WireNumberGroup[];
  /** 線番を配線ごとに描く (線番の書式の「すべての配線」)。 */
  wireNumberEveryWire?: boolean;
  /** 文字の置き場所。図面が変わったときだけ計算して渡す。省略時は描くたびに計算する。 */
  labelPlaces?: LabelPlaces;
  /** エージェント編集オーバーレイ。省略時は描かない。 */
  agent?: AgentPaint;
  /**
   * シート間クロスリファレンス (ネットラベルのid → 「/2.B3」等の相手先テキスト)。
   * `sheetXrefs()` の戻り。省略時は描かない。表示クラスは「ネットラベル」に含まれる。
   */
  xrefs?: ReadonlyMap<string, string>;
  /**
   * コイル⇔接点クロスリファレンス (M4 §4)。`sheetContactMaps()` / `sheetCoilLocations()`
   * の戻り。省略時は描かない。表示クラスは「参照記号」に含める。
   */
  relay?: {
    /** コイルのid → その下に描く接点マップの行 (分散配置のコイルだけ)。 */
    contactMaps?: ReadonlyMap<string, ContactMapRow[]>;
    /** 接点のid → 脇に描くコイル所在 (例 "(/1.C2)")。 */
    coilLocations?: ReadonlyMap<string, string>;
    /** コイルのid → 実機ブロック表示の中身 (G7、`sheetDeviceBlocks()`の戻り)。 */
    deviceBlocks?: ReadonlyMap<string, DeviceBlock>;
  };
  /**
   * デバイス単位シート間クロスリファレンス (G13)。`sheetDeviceXrefs()` の戻り。
   * 省略時は描かない。表示クラスは「参照記号」に含める。
   */
  deviceXrefs?: ReadonlyMap<string, string>;
  /** 端子台のジャンパの図形 (`jumperMarks()`の戻り)。 */
  jumperMarks?: readonly JumperMark[];
  /**
   * このシート上で図面に破線を描くべき嵌合コネクタ対 (G14)。`mateLinks()` の戻りを
   * このシートで絞ったもの。省略時は描かない。表示クラスは「シンボル」に含める
   * (シンボルどうしを結ぶ線なので)。表示クラスは画面だけのもので、SVG/PDF出力は
   * 他のクラスと同じく常に全部を描く。
   */
  mateLinks?: readonly MateLink[];
  /** 図枠テンプレート (M4 §9)。省略時は同梱のjis-a3。 */
  frame?: FrameTemplate;
  /** 表題欄バインドの文脈。省略時はシート単体 (1枚中1枚目・プロジェクト名は空)。 */
  bind?: BindContext;
  /**
   * プロジェクトの電線品番表 (G11)。電線品番凡例ブロック (G9残) の品番引き当てに使う。
   * 省略時は空 (ワイヤ自身に書かれた品番だけで引く)。
   */
  wireParts?: WirePart[];
  /** 参照記号 → 回路図の説明 (盤の銘板の1行目を追従させる。`deviceDescriptions()`の戻り)。 */
  deviceDescriptions?: ReadonlyMap<string, string>;
  /** シミュレーション結果の重ね表示。省略時は描かない。 */
  sim?: SimPaint;
}


/** シミュレーション結果の重ね表示 (spec 2026-11-17-sim-overlay-design §2)。 */
export interface SimPaint {
  items: ReadonlyMap<string, OverlayItem>;
  /** 図面が計算の後に変わった (薄く塗り、札は出さない)。 */
  stale: boolean;
  /** 選んでいる計算ケースの故障の印 (短絡は電線の始点かピン、断線は電線の長さの半分)。 */
  faults?: { kind: "short" | "open"; at: Point }[];
}

/** 故障の印 (画面上で一定の大きさ)。結果が古くても描く (条件そのものなので)。 */
export function drawSimFaults(ctx: CanvasRenderingContext2D, vp: Viewport, paint: SimPaint): void {
  ctx.save();
  ctx.strokeStyle = theme.simFault;
  ctx.lineWidth = 2;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  for (const f of paint.faults ?? []) {
    const p = vp.toScreen(f.at);
    ctx.beginPath();
    if (f.kind === "short") {
      // 稲妻: 右上から左下へのジグザグ
      ctx.moveTo(p.x + 4, p.y - 9);
      ctx.lineTo(p.x - 2, p.y - 1);
      ctx.lineTo(p.x + 2, p.y - 1);
      ctx.lineTo(p.x - 4, p.y + 7);
    } else {
      ctx.moveTo(p.x - 5, p.y - 5);
      ctx.lineTo(p.x + 5, p.y + 5);
      ctx.moveTo(p.x + 5, p.y - 5);
      ctx.lineTo(p.x - 5, p.y + 5);
    }
    ctx.stroke();
  }
  ctx.restore();
}

const SIM_STALE_ALPHA = 0.35;
const SIM_ALPHA = 0.55;
/** 下敷き線の太さ (画面 px)。 */
const SIM_UNDERLAY_PX = 7;

function simColor(level: OverlayItem["level"]): string {
  return level === "over" ? theme.simOver : level === "path" ? theme.selection : theme.simNear;
}

/** 重ね表示で線として塗る点の並び (電線と、区間のあるケーブルの区間)。線でなければnull。 */
function simLinePoints(e: Sheet["entities"][string]): Point[] | null {
  const points = e.kind === "wire" ? e.points : isCable(e) && isRunCable(e) ? e.run : undefined;
  return points && points.length >= 2 ? points : null;
}

/** 注意・超過の電線と部品を図面の下に塗る (電線と区間ケーブルは太い下敷き線、部品は外形の枠)。 */
export function drawSimUnderlay(
  ctx: CanvasRenderingContext2D,
  vp: Viewport,
  sheet: Sheet,
  defs: Map<string, SymbolDef>,
  paint: SimPaint,
): void {
  ctx.save();
  ctx.globalAlpha = paint.stale ? SIM_STALE_ALPHA * 0.5 : SIM_ALPHA;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  for (const item of paint.items.values()) {
    const e = sheet.entities[item.entityId];
    if (!e) continue;
    ctx.strokeStyle = simColor(item.level);
    const path = simLinePoints(e);
    if (path) {
      ctx.lineWidth = SIM_UNDERLAY_PX;
      ctx.beginPath();
      const p0 = vp.toScreen(path[0]);
      ctx.moveTo(p0.x, p0.y);
      for (const p of path.slice(1)) {
        const s = vp.toScreen(p);
        ctx.lineTo(s.x, s.y);
      }
      ctx.stroke();
    } else if (e.kind === "symbol") {
      const def = defs.get(e.symbol_id);
      if (!def) continue;
      const { min, max } = symbolBounds(e, def);
      const a = vp.toScreen({ x: min.x - 1, y: min.y - 1 });
      const b = vp.toScreen({ x: max.x + 1, y: max.y + 1 });
      ctx.lineWidth = 3;
      ctx.strokeRect(a.x, a.y, b.x - a.x, b.y - a.y);
    }
  }
  ctx.restore();
}

/** 超過の札 (画面上で一定の大きさ)。古い結果では描かない。 */
export function drawSimLabels(
  ctx: CanvasRenderingContext2D,
  vp: Viewport,
  sheet: Sheet,
  defs: Map<string, SymbolDef>,
  paint: SimPaint,
): void {
  if (paint.stale) return;
  ctx.save();
  ctx.font = CHIP_FONT; // キャンバスの font は CSS 変数を読めないので、操作チップと同じ指定を使う
  ctx.textBaseline = "middle";
  for (const item of paint.items.values()) {
    if (!item.label) continue;
    const e = sheet.entities[item.entityId];
    if (!e) continue;
    const path = simLinePoints(e);
    let anchor: { x: number; y: number } | null = null;
    if (path) {
      const mid = Math.floor((path.length - 1) / 2);
      const a = path[mid];
      const b = path[mid + 1];
      anchor = vp.toScreen({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });
    } else if (e.kind === "symbol") {
      const def = defs.get(e.symbol_id);
      if (def) {
        const { max, min } = symbolBounds(e, def);
        anchor = vp.toScreen({ x: max.x + 1, y: min.y });
      }
    }
    if (!anchor) continue;
    const w = ctx.measureText(item.label).width + 8;
    ctx.fillStyle = theme.simLabelBg;
    ctx.fillRect(anchor.x + 4, anchor.y - 8, w, 16);
    ctx.fillStyle = theme.simLabelText;
    ctx.fillText(item.label, anchor.x + 8, anchor.y);
  }
  ctx.restore();
}

/** エージェント編集オーバーレイの描画入力。 */
export interface AgentPaint {
  /** パルス表示する領域(用紙mm)。AgentOverlay.activeRegions()の戻り。 */
  regions: Region[];
  /** ターン進行中か。領域が無くてもラベルチップだけ出す。 */
  active: boolean;
  /** ラベルチップの文 (表示言語の文字列)。 */
  label: string;
}

/**
 * 弧の開始・終了角をシンボルの回転・ミラーに追従させる
 * (netlist.rs rotate_arc_anglesと同一。描画は常に開始→終了を時計回り)。
 */
export function rotateArcAngles(
  startDeg: number,
  endDeg: number,
  inst: SymbolInstance,
): [number, number] {
  const [s, e] = inst.mirror ? [180 - endDeg, 180 - startDeg] : [startDeg, endDeg];
  const span = e - s;
  const start = (((s + (inst.rotation % 360)) % 360) + 360) % 360;
  return [start, start + span];
}

function drawGrid(ctx: CanvasRenderingContext2D, vp: Viewport, w: number, h: number, pw: number, ph: number) {
  // ズームが小さいときは間引く (pw, ph はシート座標の範囲)
  let pitch = GRID_PITCH;
  while (pitch * vp.scale < 6) pitch *= 2;
  ctx.fillStyle = theme.grid;
  for (let gx = 0; gx <= pw; gx += pitch) {
    for (let gy = 0; gy <= ph; gy += pitch) {
      const s = vp.toScreen({ x: gx, y: gy });
      if (s.x < -2 || s.y < -2 || s.x > w + 2 || s.y > h + 2) continue;
      ctx.fillRect(s.x - 0.5, s.y - 0.5, 1, 1);
    }
  }
}

function line(ctx: CanvasRenderingContext2D, vp: Viewport, a: Point, b: Point) {
  const sa = vp.toScreen(a);
  const sb = vp.toScreen(b);
  ctx.moveTo(sa.x, sa.y);
  ctx.lineTo(sb.x, sb.y);
}

/** CellAlign → Canvas2Dの textAlign。 */
function canvasAlign(align: CellAlign): CanvasTextAlign {
  return align === "middle" ? "center" : align === "end" ? "right" : "left";
}

/**
 * 図枠・ゾーン目盛・改訂欄・表題欄を描く。寸法と中身は図枠テンプレート
 * (`frameTemplate.ts` = Rust側 frame_template.rs と同じデータ) が決める。
 */
function drawFrame(
  ctx: CanvasRenderingContext2D,
  vp: Viewport,
  sheet: Sheet,
  frame: FrameTemplate = DEFAULT_FRAME_TEMPLATE,
  bind: BindContext = bindContextForSheet(sheet),
) {
  // 図枠の文字は、テンプレートが英数字の字 (半角・全角) を決めていればそれで描く
  withLatin(frame.text_latin, () => drawFrameInner(ctx, vp, sheet, frame, bind));
}

function drawFrameInner(
  ctx: CanvasRenderingContext2D,
  vp: Viewport,
  sheet: Sheet,
  frame: FrameTemplate,
  bind: BindContext,
) {
  const l: FrameLayout = frameLayout(sheet, frame, bind);
  const { w: pw, h: ph } = l.paper;
  const { x0, y0, x1, y1 } = l.frame;

  // 用紙外形 (点線)
  ctx.strokeStyle = theme.dim;
  ctx.lineWidth = 1;
  ctx.setLineDash([4, 4]);
  const p0 = vp.toScreen({ x: 0, y: 0 });
  const p1 = vp.toScreen({ x: pw, y: ph });
  ctx.strokeRect(p0.x, p0.y, p1.x - p0.x, p1.y - p0.y);
  ctx.setLineDash([]);

  // 図枠
  ctx.strokeStyle = theme.line;
  ctx.lineWidth = Math.max(1, 0.5 * vp.scale);
  const f0 = vp.toScreen({ x: x0, y: y0 });
  const f1 = vp.toScreen({ x: x1, y: y1 });
  ctx.strokeRect(f0.x, f0.y, f1.x - f0.x, f1.y - f0.y);

  // ゾーン目盛 (分割数はシート、文字種はテンプレート)。テンプレートが隠していれば描かない
  if (l.zones.show) {
    ctx.fillStyle = theme.dim;
    setDrawingFont(ctx, 3, vp.scale, "sans-serif");
    ctx.textAlign = "center";
    const { zw, zh, colLabels, rowLabels } = l.zones;
    ctx.beginPath();
    colLabels.forEach((label, i) => {
      const cx = x0 + zw * (i + 0.5);
      const top = vp.toScreen({ x: cx, y: y0 - 4 });
      const bottom = vp.toScreen({ x: cx, y: y1 + 6.5 });
      drawingText(ctx, label, top.x, top.y);
      drawingText(ctx, label, bottom.x, bottom.y);
      if (i > 0) {
        line(ctx, vp, { x: x0 + zw * i, y: y0 - 2 }, { x: x0 + zw * i, y: y0 });
        line(ctx, vp, { x: x0 + zw * i, y: y1 }, { x: x0 + zw * i, y: y1 + 2 });
      }
    });
    rowLabels.forEach((label, i) => {
      const cy = y0 + zh * (i + 0.5) + 1;
      const left = vp.toScreen({ x: x0 - 4, y: cy });
      const right = vp.toScreen({ x: x1 + 4, y: cy });
      drawingText(ctx, label, left.x, left.y);
      drawingText(ctx, label, right.x, right.y);
    });
    ctx.strokeStyle = theme.dim;
    ctx.lineWidth = 1;
    ctx.stroke();
  }

  // 裁断マーク・中心マーク (図枠の外)
  ctx.strokeStyle = theme.line;
  for (const m of l.marks) {
    ctx.lineWidth = Math.max(1, m.stroke * vp.scale);
    ctx.beginPath();
    line(ctx, vp, { x: m.x1, y: m.y1 }, { x: m.x2, y: m.y2 });
    ctx.stroke();
  }
  // 中心マークの矢印 (開いたV字)
  for (const head of l.markHeads) {
    ctx.lineWidth = Math.max(1, head.stroke * vp.scale);
    ctx.beginPath();
    head.points.forEach(([x, y], i) => {
      const p = vp.toScreen({ x, y });
      if (i === 0) ctx.moveTo(p.x, p.y);
      else ctx.lineTo(p.x, p.y);
    });
    ctx.stroke();
  }

  // 改訂欄 (表題欄の直上)
  drawRevisionBlock(ctx, vp, l.revision);

  // 表題欄 (テンプレートの基準隅・寸法・罫線・セル)
  const tb = l.titleBlock;
  const t0 = vp.toScreen({ x: tb.x, y: tb.y });
  const t1 = vp.toScreen({ x: tb.x + tb.w, y: tb.y + tb.h });
  ctx.strokeStyle = theme.line;
  ctx.lineWidth = Math.max(1, 0.5 * vp.scale);
  ctx.strokeRect(t0.x, t0.y, t1.x - t0.x, t1.y - t0.y);
  // 罫線は太さごとに1本ずつ描く (細線は従来どおり画面上1px以上)
  for (const g of tb.gridLines) {
    ctx.lineWidth = Math.max(1, g.stroke * vp.scale);
    ctx.beginPath();
    line(ctx, vp, { x: g.x1, y: g.y1 }, { x: g.x2, y: g.y2 });
    ctx.stroke();
  }
  ctx.lineWidth = 1;
  ctx.fillStyle = theme.line;
  for (const cell of tb.cells) {
    ctx.textAlign = canvasAlign(cell.align);
    const bold = cell.weight === "bold" ? "bold " : "";
    setDrawingFont(ctx, cell.size, vp.scale, "sans-serif", bold);
    const p = vp.toScreen({ x: cell.x, y: cell.y });
    const turned = cell.rotation !== 0;
    if (turned) {
      // アンカー点を中心に時計回り (Rust側の rotate(θ x y) と同じ)
      ctx.save();
      ctx.translate(p.x, p.y);
      ctx.rotate((cell.rotation * Math.PI) / 180);
      ctx.translate(-p.x, -p.y);
    }
    cell.lines.forEach((text, i) => {
      const q = vp.toScreen({ x: cell.x, y: cell.y + cell.size * LINE_PITCH * i });
      drawingText(ctx, text, q.x, q.y, cell.spacing);
    });
    if (cell.box) {
      const a = vp.toScreen({ x: cell.box.x, y: cell.box.y });
      const b = vp.toScreen({ x: cell.box.x + cell.box.w, y: cell.box.y + cell.box.h });
      ctx.strokeStyle = theme.line;
      ctx.lineWidth = 1;
      ctx.strokeRect(a.x, a.y, b.x - a.x, b.y - a.y);
    }
    if (turned) ctx.restore();
  }
  ctx.textAlign = "left";

  // ロゴ: 画像を読めていれば枠の中に縦横比を保って中央に描く。無ければ置き場所を示す枠だけ
  if (l.logo) {
    const a = vp.toScreen({ x: l.logo.x, y: l.logo.y });
    const b = vp.toScreen({ x: l.logo.x + l.logo.w, y: l.logo.y + l.logo.h });
    const image = l.logo.dataUrl ? frameImage(l.logo.dataUrl) : null;
    const [iw, ih] = image ? [image.naturalWidth || image.width, image.naturalHeight || image.height] : [0, 0];
    if (image && iw > 0 && ih > 0) {
      const k = Math.min((b.x - a.x) / iw, (b.y - a.y) / ih);
      const [dw, dh] = [iw * k, ih * k];
      ctx.drawImage(image, a.x + (b.x - a.x - dw) / 2, a.y + (b.y - a.y - dh) / 2, dw, dh);
    } else {
      ctx.strokeStyle = theme.dim;
      ctx.lineWidth = 1;
      ctx.strokeRect(a.x, a.y, b.x - a.x, b.y - a.y);
    }
  }
}

/**
 * 改訂欄 (ISO 7200 / JIS Z 8311) を描く。表題欄の直上に同じ右端・同じ幅で置き、
 * 最下段が列見出し、その上に古い改訂から順に積む (最新が最上段)。0行なら何も描かない。
 * Rust側 svg.rs の revision_block と同一ルール。
 */
function drawRevisionBlock(
  ctx: CanvasRenderingContext2D,
  vp: Viewport,
  l: RevisionLayout | null,
) {
  if (!l) return;
  const bottom = l.y + l.h;
  const right = l.x + l.w;

  // 外枠
  ctx.strokeStyle = theme.line;
  ctx.lineWidth = Math.max(1, 0.5 * vp.scale);
  const a = vp.toScreen({ x: l.x, y: l.y });
  const b = vp.toScreen({ x: right, y: bottom });
  ctx.strokeRect(a.x, a.y, b.x - a.x, b.y - a.y);

  // 罫線 (行境界+列境界)。固定行数の表は、改訂の無い行にも罫線を引く
  ctx.beginPath();
  for (const ry of l.ruleYs) {
    line(ctx, vp, { x: l.x, y: ry }, { x: right, y: ry });
  }
  for (const col of l.columns.slice(1)) {
    line(ctx, vp, { x: col.left, y: l.y }, { x: col.left, y: bottom });
  }
  ctx.lineWidth = 1;
  ctx.stroke();

  // 文字の配置 (揃え・収めたサイズ・行ごとのベースライン) はレイアウトが決めている
  const drawText = (t: RevisionText) => {
    ctx.textAlign = canvasAlign(t.align);
    setDrawingFont(ctx, t.size, vp.scale, "sans-serif");
    t.lines.forEach((text, i) => {
      const p = vp.toScreen({ x: t.x, y: t.baselines[i] });
      drawingText(ctx, text, p.x, p.y);
    });
  };
  // 列見出し (最下段、表題欄側)
  ctx.fillStyle = theme.dim;
  for (const col of l.columns) drawText(col.header);
  // 改訂行
  ctx.fillStyle = theme.line;
  for (const row of l.rows) {
    row.cells.forEach(drawText);
    row.extras.forEach(drawText);
  }
  // 記号を囲む三角 (切れ目の無いものは多角形、切れ目のあるものと空行のぶんは線)
  ctx.strokeStyle = theme.line;
  ctx.lineWidth = 1;
  for (const polygon of l.markShapes.polygons) {
    ctx.beginPath();
    polygon.forEach(([x, y], i) => {
      const p = vp.toScreen({ x, y });
      if (i === 0) ctx.moveTo(p.x, p.y);
      else ctx.lineTo(p.x, p.y);
    });
    ctx.closePath();
    ctx.stroke();
  }
  ctx.beginPath();
  for (const s of l.markShapes.lines) line(ctx, vp, { x: s.x1, y: s.y1 }, { x: s.x2, y: s.y2 });
  ctx.stroke();
  ctx.textAlign = "left";
}

/** シンボル1個を描画する。colorOverride指定時は配置プレビュー等のゴースト描画用。 */
export function drawSymbol(
  ctx: CanvasRenderingContext2D,
  vp: Viewport,
  inst: SymbolInstance,
  def: SymbolDef,
  selected: boolean,
  colorOverride?: string,
  /** falseで参照記号・型番の注記を描かない (表示クラス "refs")。 */
  showLabels = true,
  /** 外形の線の太さ (mm)。シートの設定 (wireStyle.symbolWeightMm)。省略時は既定の0.3mm。 */
  weightMm: number = SYMBOL_STROKE_MM,
  /** 配線に横切られるので動かした文字 (labelPlacement)。無い行はこれまでの置き場所に描く。 */
  movedCaption?: MovedCaption | null,
) {
  ctx.strokeStyle = colorOverride ?? (selected ? theme.selection : theme.line);
  ctx.fillStyle = ctx.strokeStyle;
  ctx.lineWidth = Math.max(1, weightMm * vp.scale);
  // 端子番号の上書き (Task 2, spec §1.1): シンボル定義に焼き込まれた生のピン番号のテキストを
  // このインスタンスの表示ラベルへ差し替える。上書きが無ければnullで、差し替えは起きない
  // (SVG出力 svg.rs::render_symbol の双子)。
  const labels = terminalLabels(def, inst.attrs);
  const terminalRename = labels.renameMap;
  for (const prim of def.primitives) {
    switch (prim.type) {
      case "line": {
        ctx.beginPath();
        prim.pts.forEach((p, i) => {
          const s = vp.toScreen(transformLocal(p, inst));
          if (i === 0) ctx.moveTo(s.x, s.y);
          else ctx.lineTo(s.x, s.y);
        });
        ctx.stroke();
        break;
      }
      case "circle": {
        const c = vp.toScreen(transformLocal(prim.center, inst));
        ctx.beginPath();
        ctx.arc(c.x, c.y, prim.r * vp.scale, 0, Math.PI * 2);
        if (prim.filled) ctx.fill();
        else ctx.stroke();
        break;
      }
      case "arc": {
        const c = vp.toScreen(transformLocal(prim.center, inst));
        const [a0, a1] = rotateArcAngles(prim.start_deg, prim.end_deg, inst);
        ctx.beginPath();
        ctx.arc(c.x, c.y, prim.r * vp.scale, (a0 * Math.PI) / 180, (a1 * Math.PI) / 180);
        ctx.stroke();
        break;
      }
      case "rect": {
        const corners: Point[] = [
          { x: prim.p1.x, y: prim.p1.y },
          { x: prim.p2.x, y: prim.p1.y },
          { x: prim.p2.x, y: prim.p2.y },
          { x: prim.p1.x, y: prim.p2.y },
        ];
        ctx.beginPath();
        corners.forEach((p, i) => {
          const s = vp.toScreen(transformLocal(p, inst));
          if (i === 0) ctx.moveTo(s.x, s.y);
          else ctx.lineTo(s.x, s.y);
        });
        ctx.closePath();
        if (prim.filled) ctx.fill();
        else ctx.stroke();
        break;
      }
      case "text": {
        // 文字は常に水平に書くので、ベースラインへのずらしはシンボルと一緒に回さず
        // 画面の下向きに取る(Rust側svg.rsと同じ規則)
        const p = vp.toScreen(transformLocal(prim.at, inst));
        // 太字 (ブロックの見出しの行) は SVG の font-weight="bold" と同じ
        setDrawingFont(ctx, prim.height, vp.scale, "sans-serif", prim.bold ? "bold " : "");
        ctx.textAlign = "center";
        const label = terminalRename?.get(prim.text) ?? prim.text;
        drawingText(ctx, label, p.x, p.y + (prim.height * vp.scale) / 2.8);
        break;
      }
    }
  }
  // ジャンパバー (G5): 端子台のattrs.jumpersを、端子の印の隙間を埋める太い線として描く
  // (SVG出力のrender_jumper_barsと同じジオメトリ。表示クラスは"symbols"に含まれる)
  if (inst.symbol_id.startsWith("terminal_block_")) {
    const rawTerminals = terminalNumbers(def);
    const displayTerminals = terminalNumbersOfInstance(def, inst.attrs);
    const pairs = parseJumperSpec(inst.attrs.jumpers ?? "", displayTerminals, rawTerminals);
    // ジオメトリ(jumperBars)はシンボル定義の生のピン番号でしか端子を探せないので、
    // 表示ラベルの組を生の番号の組へ戻してから渡す(端子番号の上書き = Task 2)
    const dispToRaw = new Map(displayTerminals.map((d, i) => [d, rawTerminals[i]] as const));
    const rawPairs: [string, string][] = pairs.map(([a, b]) => [
      dispToRaw.get(a) ?? a,
      dispToRaw.get(b) ?? b,
    ]);
    const bars = jumperBars(def, rawPairs);
    if (bars.length > 0) {
      const lineWidth = ctx.lineWidth;
      ctx.lineWidth = Math.max(1, JUMPER_BAR_STROKE_MM * vp.scale);
      for (const [a, b] of bars) {
        const sa = vp.toScreen(transformLocal(a, inst));
        const sb = vp.toScreen(transformLocal(b, inst));
        ctx.beginPath();
        ctx.moveTo(sa.x, sa.y);
        ctx.lineTo(sb.x, sb.y);
        ctx.stroke();
      }
      ctx.lineWidth = lineWidth;
    }
  }
  // ピングループ括弧 (G8): attrs.pin_groupsが指す範囲ごとに角括弧とキャプションを描く
  // (SVG出力のrender_pin_group_bracketsと同じジオメトリ)。読めない・重なる項目は
  // pinGroupBrackets側で既に除いているので、ここでは求まったものをそのまま描くだけ
  const pinGroupsSpec = inst.attrs[PIN_GROUPS_ATTR];
  if (pinGroupsSpec) {
    for (const bracket of pinGroupBrackets(def, pinGroupsSpec, terminalRename)) {
      const lineWidth = ctx.lineWidth;
      ctx.lineWidth = Math.max(1, SYMBOL_STROKE_MM * vp.scale);
      ctx.beginPath();
      bracket.bracket.forEach((p, i) => {
        const s = vp.toScreen(transformLocal(p, inst));
        if (i === 0) ctx.moveTo(s.x, s.y);
        else ctx.lineTo(s.x, s.y);
      });
      ctx.stroke();
      ctx.lineWidth = lineWidth;
      setDrawingFont(ctx, PIN_GROUP_CAPTION_TEXT_MM, vp.scale, "sans-serif");
      ctx.textAlign = "center";
      // キャプションの行は用紙座標で積む (文字は回転しても横書きなので、ローカル座標で
      // 積むと回転90/270度で行が横に並んで重なる。Rust側 caption_line_anchors と同じ)
      for (const [text, at] of captionLineAnchors(inst, bracket)) {
        const p = vp.toScreen(at);
        drawingText(ctx, text, p.x, p.y + (PIN_GROUP_CAPTION_TEXT_MM * vp.scale) / 2.8);
      }
      ctx.textAlign = "left";
    }
  }
  if (!showLabels) return;
  // 参照記号・型番: シンボル外形の上に併記(縦長シンボルでも重ならない。Rust側svg.rsと同ルール)
  // 上辺にピンのあるブロックは外形の左上の角へ右揃え (Rust側 svg::caption_anchor と同じ)
  const caption = captionAnchor(inst, def);
  ctx.fillStyle = colorOverride ?? (selected ? theme.selection : theme.annotation);
  setDrawingFont(ctx, LABEL_FONT, vp.scale, "monospace");
  // 部品ごとの置き場所 (属性 caption_layout) があれば、その行はそこへ書く。無い行はこれまでの場所 (svg.rs と同じ)
  const layout = captionLayoutOf(inst.attrs);
  const line = (custom: CaptionLine | null | undefined, moved: Point | null | undefined, defaultY: number, text: string) => {
    if (custom?.hide) return;
    if (custom) {
      setDrawingFont(ctx, custom.h ?? LABEL_FONT, vp.scale, "monospace");
      ctx.textAlign = custom.anchor === "start" ? "left" : custom.anchor === "end" ? "right" : "center";
      const p = vp.toScreen({ x: inst.at.x + custom.x, y: inst.at.y + custom.y });
      drawingText(ctx, text, p.x, p.y);
      setDrawingFont(ctx, LABEL_FONT, vp.scale, "monospace");
      return;
    }
    ctx.textAlign = moved ? canvasTextAlign(movedCaption?.anchor) : caption.end ? "right" : "center";
    const p = vp.toScreen(moved ?? { x: caption.x, y: defaultY });
    drawingText(ctx, text, p.x, p.y);
  };
  // hide_reference="true" は印字しない (嵌合の組の片方。svg.rsのshows_referenceと同ルール)
  if (inst.reference && inst.attrs?.hide_reference !== "true") {
    line(layout?.ref, movedCaption?.reference, caption.top - REF_LABEL_DY, inst.reference);
  }
  if (inst.value) {
    line(layout?.value, movedCaption?.value, caption.top - VALUE_LABEL_DY, inst.value);
  }
  // 機能ラベル (G4の第3テキスト欄): 参照記号・型番の反対側=外形の下 (svg.rsと同ルール)
  const functionLabel = functionLabelText(inst);
  const placed = functionLabelPlacement(inst, def);
  if (functionLabel && placed) {
    setDrawingFont(ctx, placed.height, vp.scale, "monospace");
    // 参照記号・型番を右揃えにした (ブロックの左上の角) あとでも、機能ラベルは中央揃え
    ctx.textAlign = movedCaption?.function ? canvasTextAlign(movedCaption.anchor) : "center";
    const p = vp.toScreen(movedCaption?.function ?? placed.at);
    drawingText(ctx, functionLabel, p.x, p.y);
  }
}

/**
 * コイルの下に接点マップ (端子対 | 所在) の表を描く (M4 §4)。
 * 位置・列幅は relayXref.contactMapLayout が決め、SVG出力 (svg.rs) と同じ数式。
 */
export function drawContactMap(
  ctx: CanvasRenderingContext2D,
  vp: Viewport,
  inst: SymbolInstance,
  def: SymbolDef,
  rows: ContactMapRow[],
  moved?: MovedCaption | null,
) {
  if (!rows.length) return;
  const origin = contactMapOrigin(inst, def, moved);
  const layout = contactMapLayout(rows, origin.x, origin.y);
  const topLeft = vp.toScreen({ x: layout.x, y: layout.y });
  const bottomRight = vp.toScreen({
    x: layout.x + layout.width,
    y: layout.y + layout.height,
  });
  ctx.strokeStyle = theme.xref;
  ctx.lineWidth = 1;
  ctx.strokeRect(
    topLeft.x,
    topLeft.y,
    bottomRight.x - topLeft.x,
    bottomRight.y - topLeft.y,
  );
  ctx.beginPath();
  const divider = vp.toScreen({ x: layout.colX(1), y: layout.y });
  ctx.moveTo(divider.x, topLeft.y);
  ctx.lineTo(divider.x, bottomRight.y);
  for (let i = 1; i < rows.length; i += 1) {
    const y = vp.toScreen({ x: layout.x, y: layout.rowTop(i) }).y;
    ctx.moveTo(topLeft.x, y);
    ctx.lineTo(bottomRight.x, y);
  }
  ctx.stroke();
  ctx.fillStyle = theme.xref;
  setDrawingFont(ctx, CONTACT_MAP_FONT, vp.scale, "monospace");
  ctx.textAlign = "left";
  rows.forEach((row, i) => {
    const y = vp.toScreen({ x: layout.x, y: layout.baseline(i) }).y;
    drawingText(ctx, row.terminals, vp.toScreen({ x: layout.textX(0), y: 0 }).x, y);
    drawingText(ctx, row.address, vp.toScreen({ x: layout.textX(1), y: 0 }).x, y);
  });
}

/**
 * コイルを実機ブロック (G7) として描く: 参照記号+型番のヘッダと、接点の「機器イメージ」
 * (端子対+所在) を1つの外形にまとめる。コイル自身の小さな図形 (rect+リード) の代わりに
 * これを描く。
 *
 * 外形・仕切り線・引き出し線は、シンボルの図形と同じようにインスタンスの回転・ミラーを
 * 掛けて描く (transformLocal)。引き出し線はシンボル定義の実際のピン (A1/A2) から外形の縁まで
 * 引くので、コイルをどの向きに置いても配線は繋がったまま。文字はシンボル内の文字と同じく
 * 常に水平に書き、回した後のセルの中へ置く。SVG出力 (svg.rs render_device_block) と同じ数式。
 *
 * 接点の行 (機器イメージ) は表示クラス「参照記号」に属するので、分散配置の接点マップと
 * 同じく showContacts=false で消える。外形とヘッダはシンボルそのものなので常に描く。
 */
export function drawDeviceBlock(
  ctx: CanvasRenderingContext2D,
  vp: Viewport,
  inst: SymbolInstance,
  def: SymbolDef,
  block: DeviceBlock,
  selected: boolean,
  /** falseで接点の「機器イメージ」を描かない (表示クラス "refs")。 */
  showContacts = true,
) {
  const layout = deviceBlockLayout(block);
  const bounds = deviceBlockBounds(inst, block);
  const topLeft = vp.toScreen(bounds.min);
  const bottomRight = vp.toScreen(bounds.max);
  const rule = (x0: number, y0: number, x1: number, y1: number) => {
    const a = vp.toScreen({ x: x0, y: y0 });
    const b = vp.toScreen({ x: x1, y: y1 });
    ctx.moveTo(a.x, a.y);
    ctx.lineTo(b.x, b.y);
  };
  ctx.strokeStyle = selected ? theme.selection : theme.line;
  ctx.lineWidth = Math.max(1, SYMBOL_STROKE_MM * vp.scale);
  ctx.strokeRect(topLeft.x, topLeft.y, bottomRight.x - topLeft.x, bottomRight.y - topLeft.y);
  // ピン (A1/A2) から外形の縁までの引き出し線。ピン自身の軸 (配線と同じ向き) に沿って引く
  ctx.beginPath();
  for (const pin of def.pins) {
    const at = transformLocal(pin.at, inst);
    const tip = transformLocal(deviceBlockLeadAxis(pin.at), inst);
    const axis = { x: tip.x - inst.at.x, y: tip.y - inst.at.y };
    const end = deviceBlockLeadEnd(at, axis, bounds);
    if (end) rule(at.x, at.y, end.x, end.y);
  }
  ctx.stroke();
  // ヘッダ行・接点行の仕切り線 (表は常に正立)
  const [left, right] = [bounds.min.x, bounds.max.x];
  ctx.strokeStyle = selected ? theme.selection : theme.xref;
  ctx.lineWidth = 1;
  ctx.beginPath();
  for (let i = 1; i < layout.headerRows; i += 1) {
    const y = bounds.min.y + layout.rowH * i;
    rule(left, y, right, y);
  }
  if (layout.contactRows > 0 && showContacts) {
    const headerBottom = bounds.min.y + layout.rowH * layout.headerRows;
    const col1 = inst.at.x + layout.colX(1);
    rule(left, headerBottom, right, headerBottom);
    rule(col1, headerBottom, col1, bounds.max.y);
    for (let i = 1; i < layout.contactRows; i += 1) {
      const y = inst.at.y + layout.contactRowTop(i);
      rule(left, y, right, y);
    }
  }
  ctx.stroke();
  // 文字 (ヘッダは中央揃え、接点の行は左揃え)。接点の行は表示クラス「参照記号」で消える
  ctx.fillStyle = selected ? theme.selection : theme.xref;
  setDrawingFont(ctx, CONTACT_MAP_FONT, vp.scale, "monospace");
  for (const t of deviceBlockTexts(inst, block)) {
    if (!showContacts && t.align === "left") continue;
    ctx.textAlign = t.align === "center" ? "center" : "left";
    const at = vp.toScreen(t.at);
    drawingText(ctx, t.text, at.x, at.y);
  }
  // 機能ラベル (G4): 分散配置と同じく外形の下に置く (ここではブロックの外形の下)
  const functionLabel = functionLabelText(inst);
  if (functionLabel) {
    setDrawingFont(ctx, FUNCTION_LABEL_FONT, vp.scale, "monospace");
    ctx.textAlign = "center";
    const at = vp.toScreen(functionLabelBelow((bounds.min.x + bounds.max.x) / 2, bounds.max.y));
    drawingText(ctx, functionLabel, at.x, at.y);
  }
}

/** 配置後のシンボル外形の上端Y(用紙座標)。 */
export function symbolTopY(inst: SymbolInstance, def: SymbolDef): number {
  return captionBounds(inst, def).min.y;
}

// --- エージェント編集オーバーレイ -------------------------------------------

/** 領域の角丸 (px)。デザイン: border-radius 8px。 */
const OVERLAY_RADIUS = 8;
const CHIP_FONT = '600 11px "Noto Sans JP", system-ui, sans-serif';
const CHIP_PAD_X = 9;
const CHIP_PAD_Y = 5;
const CHIP_HEIGHT = 11 + CHIP_PAD_Y * 2;
const CHIP_INSET = 4;

function roundRectPath(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number,
) {
  const rr = Math.max(0, Math.min(r, w / 2, h / 2));
  ctx.beginPath();
  ctx.moveTo(x + rr, y);
  ctx.lineTo(x + w - rr, y);
  ctx.arcTo(x + w, y, x + w, y + rr, rr);
  ctx.lineTo(x + w, y + h - rr);
  ctx.arcTo(x + w, y + h, x + w - rr, y + h, rr);
  ctx.lineTo(x + rr, y + h);
  ctx.arcTo(x, y + h, x, y + h - rr, rr);
  ctx.lineTo(x, y + rr);
  ctx.arcTo(x, y, x + rr, y, rr);
  ctx.closePath();
}

function drawAgentChip(
  ctx: CanvasRenderingContext2D,
  label: string,
  x: number,
  y: number,
  alpha: number,
  color: string,
) {
  ctx.font = CHIP_FONT;
  ctx.textAlign = "left";
  const textW = ctx.measureText(label).width;
  const w = textW + CHIP_PAD_X * 2;
  ctx.fillStyle = agentRgba(alpha, color);
  roundRectPath(ctx, x, y, w, CHIP_HEIGHT, CHIP_HEIGHT / 2);
  ctx.fill();
  ctx.fillStyle = theme.agentInk;
  ctx.fillText(label, x + CHIP_PAD_X, y + CHIP_HEIGHT / 2 + 4);
}

/** チップの幅 (px)。fontを設定した状態で呼ぶこと。 */
function chipWidth(ctx: CanvasRenderingContext2D, label: string): number {
  ctx.font = CHIP_FONT;
  return ctx.measureText(label).width + CHIP_PAD_X * 2;
}

/** 編集中領域のパルスとラベルチップを、既存の描画の上に重ねる。 */
export function drawAgentOverlay(
  ctx: CanvasRenderingContext2D,
  vp: Viewport,
  paint: AgentPaint,
): void {
  const { regions, active, label } = paint;
  if (!active && regions.length === 0) return;
  const { w, h } = canvasViewSize(ctx);

  // 会話ごとに色が違う (並列エージェント)。チップは代表領域の色に合わせる
  let primary: { x: number; y: number; w: number; h: number; color: string } | null = null;
  for (const region of regions) {
    const a = vp.toScreen(region.min);
    const b = vp.toScreen(region.max);
    const color = region.color || theme.agent;
    const rect = { x: a.x, y: a.y, w: b.x - a.x, h: b.y - a.y, color };
    ctx.fillStyle = agentRgba(region.opacity * region.strength, color);
    roundRectPath(ctx, rect.x, rect.y, rect.w, rect.h, OVERLAY_RADIUS);
    ctx.fill();
    ctx.strokeStyle = agentRgba(region.strength, color);
    ctx.lineWidth = 1.5;
    ctx.stroke();
    // ラベルは最も上(同率なら左)の領域に添える
    if (!primary || rect.y < primary.y || (rect.y === primary.y && rect.x < primary.x)) {
      primary = rect;
    }
  }

  if (!active) return;
  const cw = chipWidth(ctx, label);
  let cx: number;
  let cy: number;
  if (primary && primary.w >= cw + CHIP_INSET * 2 && primary.h >= CHIP_HEIGHT + CHIP_INSET * 2) {
    cx = primary.x + CHIP_INSET;
    cy = primary.y + CHIP_INSET;
  } else if (primary) {
    cx = primary.x;
    cy = primary.y - CHIP_HEIGHT - CHIP_INSET;
  } else {
    cx = (w - cw) / 2;
    cy = 16;
  }
  // 画面外へはみ出す場合はキャンバス上部中央へ逃がす
  if (cx < 4 || cy < 4 || cx + cw > w - 4 || cy + CHIP_HEIGHT > h - 4) {
    cx = Math.max(4, (w - cw) / 2);
    cy = 16;
  }
  drawAgentChip(ctx, label, cx, cy, 0.92, primary?.color ?? theme.agent);
}

/** 線番 (IEC 62491) か配線注記 (G2) を、labelPlacement が決めた場所へ描く (svg.rs の render_wire_texts と同じ)。 */
function drawWireTexts(ctx: CanvasRenderingContext2D, vp: Viewport, texts: readonly WireText[], font: number, color: string) {
  if (texts.length === 0) return;
  ctx.fillStyle = color;
  setDrawingFont(ctx, font, vp.scale, "monospace");
  for (const { text, place } of texts) {
    const s = vp.toScreen(place.at);
    ctx.textAlign = canvasTextAlign(place.anchor);
    if (place.turned) {
      ctx.save();
      ctx.translate(s.x, s.y);
      ctx.rotate(-Math.PI / 2);
      drawingText(ctx, text, 0, 0);
      ctx.restore();
    } else drawingText(ctx, text, s.x, s.y);
  }
  ctx.textAlign = "left";
}

/**
 * ハーネス境界 (IEC 61082-1) を描く。破線の閉じた多角形+左上角の外側にハーネス名。
 * Rust側 svg.rs の render_harnesses と同一ルール (破線3mm/間隔2mm、名前は右へ1mm・上へ1mm)。
 * 配線より先に描いて背面に置く。
 */
export function drawHarness(
  ctx: CanvasRenderingContext2D,
  vp: Viewport,
  points: Point[],
  name: string,
  selected: boolean,
): void {
  if (points.length < 2) return;
  ctx.strokeStyle = selected ? theme.selection : theme.harness;
  ctx.lineWidth = selected ? 2 : 1;
  ctx.setLineDash(HARNESS_DASH.map((d) => Math.max(2, d * vp.scale)));
  ctx.beginPath();
  points.forEach((p, i) => {
    const s = vp.toScreen(p);
    if (i === 0) ctx.moveTo(s.x, s.y);
    else ctx.lineTo(s.x, s.y);
  });
  ctx.closePath();
  ctx.stroke();
  ctx.setLineDash([]);
  const at = name ? harnessLabelAt(points) : null;
  if (!at) return;
  const s = vp.toScreen(at);
  ctx.fillStyle = selected ? theme.selection : theme.harness;
  setDrawingFont(ctx, HARNESS_FONT, vp.scale, "monospace");
  ctx.textAlign = "left";
  drawingText(ctx, name, s.x, s.y);
}

/**
 * 嵌合コネクタ対 (G14) の破線。svg.rsのrender_mate_linksと同一ルール:
 * 両方の外形のうち、相手の配置基準点にいちばん近い点どうしを短い破線で結ぶ。
 * 配線・シンボルより先に描いて背面に置く (ハーネス境界と同じ扱い)。
 */
export function drawMateLink(
  ctx: CanvasRenderingContext2D,
  vp: Viewport,
  sheet: Sheet,
  link: MateLink,
  defs: ReadonlyMap<string, SymbolDef>,
): void {
  const seg = mateLinkSegment(sheet, link, defs);
  if (!seg) return;
  ctx.strokeStyle = theme.harness;
  ctx.lineWidth = 1;
  ctx.setLineDash(MATE_LINE_DASH.map((d) => Math.max(2, d * vp.scale)));
  ctx.beginPath();
  const a = vp.toScreen(seg.a);
  const b = vp.toScreen(seg.b);
  ctx.moveTo(a.x, a.y);
  ctx.lineTo(b.x, b.y);
  ctx.stroke();
  ctx.setLineDash([]);
}

/**
 * 図形 (G10) を1つ描く。矩形・線・円・折れ線を、色トークン・線幅・破線・塗りのとおりに。
 * Rust側 svg.rs の render_shapes と同一ルール (破線3mm/間隔2mm、塗りは下が透ける濃さ)。
 * 配線・シンボルより先に描いて背面に置く。
 */
export function drawShape(
  ctx: CanvasRenderingContext2D,
  vp: Viewport,
  shape: Shape,
  selected: boolean,
  scale = 1,
): void {
  if (shape.points.length < 2) return;
  // 線の太さ・破線・矢じりは用紙上の大きさ
  const paper = vp.scale * scale;
  const fill = shapeFillColor(shape);
  ctx.strokeStyle = shapeStrokeColor(shape, selected);
  // 紙の線幅をそのまま拡大すると細すぎて見えないので、画面では最低1pxを保つ
  ctx.lineWidth = Math.max(1, shape.stroke_width_mm * paper) + (selected ? 1 : 0);
  ctx.setLineDash(shape.dashed ? SHAPE_DASH.map((d) => Math.max(2, d * paper)) : []);
  ctx.beginPath();
  switch (shape.shape) {
    case "rect": {
      const r = shapeRectCorners(shape.points);
      if (!r) break;
      const a = vp.toScreen(r.min);
      const b = vp.toScreen(r.max);
      ctx.rect(a.x, a.y, b.x - a.x, b.y - a.y);
      break;
    }
    case "circle": {
      const c = shapeCircle(shape.points);
      if (!c) break;
      const s = vp.toScreen(c.center);
      ctx.arc(s.x, s.y, c.r * vp.scale, 0, Math.PI * 2);
      break;
    }
    case "line":
    case "polyline": {
      // 矢印のある線は、三角の付け根の中央で止める (太い線の角が先端からはみ出さない。svg.rs と同じ)
      const head0 = arrowHead(shape, scale);
      const last = shape.points.length - 1;
      shape.points.forEach((p, i) => {
        const q = head0 && i === last ? { x: (head0[1].x + head0[2].x) / 2, y: (head0[1].y + head0[2].y) / 2 } : p;
        const s = vp.toScreen(q);
        if (i === 0) ctx.moveTo(s.x, s.y);
        else ctx.lineTo(s.x, s.y);
      });
      break;
    }
  }
  if (fill && shape.shape !== "line") {
    ctx.fillStyle = fill;
    ctx.fill();
  }
  ctx.stroke();
  ctx.setLineDash([]);
  // 終点の矢印 (線と同じ色の塗り。svg.rs と同じ三角)
  const head = arrowHead(shape, scale);
  if (head) {
    ctx.fillStyle = ctx.strokeStyle;
    ctx.beginPath();
    head.forEach((q, i) => {
      const s = vp.toScreen(q);
      if (i === 0) ctx.moveTo(s.x, s.y);
      else ctx.lineTo(s.x, s.y);
    });
    ctx.closePath();
    ctx.fill();
  }
}

/** 用紙座標の矩形をスクリーンへ変換して塗る/描く (盤レイアウト用の共通処理)。 */
function paintRect(
  ctx: CanvasRenderingContext2D,
  vp: Viewport,
  rect: Rect,
  fill: string | null,
  stroke: string,
  lineWidth: number,
): void {
  const a = vp.toScreen({ x: rect.x, y: rect.y });
  const b = vp.toScreen({ x: rect.x + rect.w, y: rect.y + rect.h });
  if (fill) {
    ctx.fillStyle = fill;
    ctx.fillRect(a.x, a.y, b.x - a.x, b.y - a.y);
  }
  ctx.strokeStyle = stroke;
  ctx.lineWidth = lineWidth;
  ctx.strokeRect(a.x, a.y, b.x - a.x, b.y - a.y);
}

/**
 * 盤レイアウト (M4 §8) を描く。奥から順に **盤外形+取付板 → ダクト → DINレール →
 * フットプリント**。寸法の数式は `panel.ts` (Rustの`panel.rs`と同一) が持ち、
 * 配色は `panelTheme` (.pen「M4デザイン - 盤レイアウト」)。選択中は sel-blue の枠で囲む。
 */
export function drawPanel(
  ctx: CanvasRenderingContext2D,
  vp: Viewport,
  sheet: Sheet,
  selection: Set<string>,
  descriptions: ReadonlyMap<string, string> = new Map(),
): void {
  const edge = (id: string, normal: string) => (selection.has(id) ? theme.selection : normal);
  const width = (id: string, normal = 1) => (selection.has(id) ? 2 : normal);
  // 名前・記号の文字は用紙上の大きさ (paper = 用紙1mmあたりのpx)。形と寸法は実寸
  const k = scaleFactor(sheet);
  const paper = vp.scale * k;

  for (const o of panelOutlines(sheet)) {
    paintRect(
      ctx,
      vp,
      panelOutlineRect(o),
      panelTheme.enclosure,
      edge(o.id, panelTheme.enclosureEdge),
      width(o.id, 1.5),
    );
    const plate = panelPlateRect(o);
    if (plate) paintRect(ctx, vp, plate, panelTheme.plate, panelTheme.plateEdge, 1);
    const name = o.name?.trim();
    if (name) {
      const s = vp.toScreen({ x: o.at.x + 2 * k, y: o.at.y - PANEL_LABEL_DY * k });
      ctx.fillStyle = edge(o.id, panelTheme.label);
      setDrawingFont(ctx, 3, paper, "sans-serif");
      ctx.textAlign = "left";
      drawingText(ctx, name, s.x, s.y);
    }
  }

  for (const duct of ducts(sheet)) {
    paintRect(
      ctx,
      vp,
      { x: duct.at.x, y: duct.at.y, w: duct.w, h: duct.h },
      panelTheme.duct,
      edge(duct.id, panelTheme.ductEdge),
      width(duct.id),
    );
    ctx.strokeStyle = panelTheme.ductHatch;
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (const line of ductHatch(duct, k)) {
      const a = vp.toScreen({ x: line.x1, y: line.y1 });
      const b = vp.toScreen({ x: line.x2, y: line.y2 });
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(b.x, b.y);
    }
    ctx.stroke();
  }

  for (const rail of rails(sheet)) {
    paintRect(ctx, vp, railRect(rail), panelTheme.rail, edge(rail.id, panelTheme.railEdge), width(rail.id));
    // 取付線 (部品が乗る中心線)
    const a = vp.toScreen({ x: Math.min(rail.x1, rail.x2), y: rail.y });
    const b = vp.toScreen({ x: Math.max(rail.x1, rail.x2), y: rail.y });
    ctx.strokeStyle = panelTheme.railEdge;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(a.x, a.y);
    ctx.lineTo(b.x, b.y);
    ctx.stroke();
  }

  for (const fp of footprints(sheet)) {
    const rect = footprintRect(fp);
    paintRect(
      ctx,
      vp,
      rect,
      panelTheme.footprint,
      edge(fp.id, panelTheme.footprintEdge),
      width(fp.id),
    );
    const center = vp.toScreen({ x: rect.x + rect.w / 2, y: rect.y + rect.h / 2 });
    ctx.textAlign = "center";
    const reference = fp.reference?.trim();
    if (reference) {
      ctx.fillStyle = panelTheme.reference;
      setDrawingFont(ctx, LABEL_FONT, paper, "monospace");
      drawingText(ctx, reference, center.x, center.y);
    }
    const partNo = fp.part_no?.trim();
    if (partNo) {
      ctx.fillStyle = panelTheme.partNo;
      setDrawingFont(ctx, FOOTPRINT_PART_NO_FONT, paper, "sans-serif");
      drawingText(ctx, partNo, center.x, center.y + Math.max(9, FOOTPRINT_PART_NO_DY * paper));
    }
    ctx.textAlign = "left";
  }

  drawBalloons(ctx, vp, sheet);
  drawLegends(ctx, vp, sheet, selection);
  drawPanelMarks(ctx, vp, sheet, selection, descriptions);
}

/** 銘板 (枠+中央揃えの文字) と関連付き寸法線を描く (SVG出力と同じ形)。 */
function drawPanelMarks(
  ctx: CanvasRenderingContext2D,
  vp: Viewport,
  sheet: Sheet,
  selection: Set<string>,
  descriptions: ReadonlyMap<string, string>,
): void {
  for (const e of Object.values(sheet.entities)) {
    if (e.kind !== "nameplate") continue;
    const r = nameplateRect(sheet, e);
    if (!r) continue;
    const selected = selection.has(e.id);
    paintRect(ctx, vp, r, panelTheme.nameplate, selected ? theme.selection : panelTheme.nameplateEdge, selected ? 2 : 1);
    const lines = nameplateLines(sheet, e, descriptions);
    const pitch = e.text_mm * 1.3;
    const top = r.y + r.h / 2 - (pitch * (Math.max(lines.length, 1) - 1)) / 2 + e.text_mm * 0.35;
    ctx.fillStyle = panelTheme.nameplateText;
    setDrawingFont(ctx, e.text_mm, vp.scale, "sans-serif");
    ctx.textAlign = "center";
    lines.forEach((line, i) => {
      const s = vp.toScreen({ x: r.x + r.w / 2, y: top + i * pitch });
      drawingText(ctx, line, s.x, s.y);
    });
    ctx.textAlign = "left";
  }
  const k = scaleFactor(sheet);
  for (const e of Object.values(sheet.entities)) {
    if (e.kind !== "dimension") continue;
    const g = dimensionGeometry(sheet, e);
    if (!g) continue;
    const color = selection.has(e.id) ? theme.selection : panelTheme.dimension;
    ctx.strokeStyle = color;
    ctx.lineWidth = selection.has(e.id) ? 2 : 1;
    ctx.beginPath();
    for (const [a, b] of [...g.extensions, g.line]) {
      const sa = vp.toScreen(a);
      const sb = vp.toScreen(b);
      ctx.moveTo(sa.x, sa.y);
      ctx.lineTo(sb.x, sb.y);
    }
    const t = (DIM_TICK / 2) * k;
    for (const p of g.line) {
      const sa = vp.toScreen({ x: p.x - t, y: p.y + t });
      const sb = vp.toScreen({ x: p.x + t, y: p.y - t });
      ctx.moveTo(sa.x, sa.y);
      ctx.lineTo(sb.x, sb.y);
    }
    ctx.stroke();
    const s = vp.toScreen(g.textAt);
    ctx.fillStyle = color;
    setDrawingFont(ctx, DIM_FONT, vp.scale * k, "sans-serif");
    ctx.textAlign = "center";
    drawingText(ctx, g.text, s.x, s.y);
    ctx.textAlign = "left";
  }
}

/**
 * バルーン (アイテム番号) を描く。採番済みのフットプリントだけに付き、
 * 白丸の下は塗りつぶす (盤面が透けて番号が読めなくならないため)。
 */
function drawBalloons(ctx: CanvasRenderingContext2D, vp: Viewport, sheet: Sheet): void {
  const k = scaleFactor(sheet);
  const paper = vp.scale * k;
  for (const fp of footprints(sheet)) {
    const b = balloon(fp, k);
    if (!b) continue;
    const from = vp.toScreen(b.leaderFrom);
    const to = vp.toScreen(b.leaderTo);
    ctx.strokeStyle = panelTheme.balloonEdge;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(from.x, from.y);
    ctx.lineTo(to.x, to.y);
    ctx.stroke();

    const center = vp.toScreen(b.center);
    const r = Math.max(6, BALLOON_R * paper);
    ctx.beginPath();
    ctx.arc(center.x, center.y, r, 0, Math.PI * 2);
    ctx.fillStyle = panelTheme.balloon;
    ctx.fill();
    ctx.stroke();

    ctx.fillStyle = panelTheme.balloonText;
    setDrawingFont(ctx, BALLOON_FONT, paper, "monospace", "600 ");
    ctx.textAlign = "center";
    drawingText(ctx, String(b.itemNo), center.x, center.y + Math.max(3, (BALLOON_FONT / 2) * paper));
    ctx.textAlign = "left";
  }
}

/**
 * 凡例表 (アイテム番号↔参照記号・型番) を描く。中身は同じシートのフットプリントから
 * 導出する (`legendRows`) ので、部品を足しても採番し直しても図面と食い違わない。
 */
function drawLegends(
  ctx: CanvasRenderingContext2D,
  vp: Viewport,
  sheet: Sheet,
  selection: Set<string>,
): void {
  const legends = panelLegends(sheet);
  if (legends.length === 0) return;
  const rows: string[][] = [LEGEND_COLUMNS.map((c) => shownWord("panelLegend", c)), ...legendRows(sheet)];
  const k = scaleFactor(sheet);
  for (const legend of legends) {
    const rect = legendRect(sheet, legend);
    const edge = selection.has(legend.id) ? theme.selection : panelTheme.legendEdge;
    paintRect(ctx, vp, rect, panelTheme.legend, edge, selection.has(legend.id) ? 2 : 1);
    ctx.strokeStyle = panelTheme.legendRule;
    ctx.lineWidth = 1;
    ctx.beginPath();
    let x = rect.x;
    for (const cw of LEGEND_COL_W.slice(0, -1)) {
      x += cw * k;
      const a = vp.toScreen({ x, y: rect.y });
      const b = vp.toScreen({ x, y: rect.y + rect.h });
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(b.x, b.y);
    }
    for (let r = 1; r < rows.length; r += 1) {
      const y = rect.y + LEGEND_ROW_H * r * k;
      const a = vp.toScreen({ x: rect.x, y });
      const b = vp.toScreen({ x: rect.x + rect.w, y });
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(b.x, b.y);
    }
    ctx.stroke();

    const fontMm = LEGEND_FONT;
    rows.forEach((row, r) => {
      const baseline = rect.y + (LEGEND_ROW_H * r + LEGEND_ROW_H / 2 + LEGEND_FONT / 2) * k;
      let cx = rect.x;
      row.forEach((cell, i) => {
        if (cell) {
          const p = vp.toScreen({ x: cx + k, y: baseline });
          ctx.fillStyle = r === 0 ? panelTheme.legendHead : panelTheme.legendText;
          setDrawingFont(ctx, fontMm, vp.scale * k, i === 2 ? "sans-serif" : "monospace", r === 0 ? "600 " : "");
          drawingText(ctx, cell, p.x, p.y);
        }
        cx += LEGEND_COL_W[i] * k;
      });
    });
  }
}

/**
 * 電線品番凡例ブロック (色・sq・電線品番・使用長のテーブル、G9残) を描く。中身は
 * 同じシートの配線から導出する (`wireLegendRows`) ので、配線を足しても図面と食い違わない。
 * 回路図の他の表 (接点マップ等) と同じく塗りは無し。
 */
function drawWireLegend(
  ctx: CanvasRenderingContext2D,
  vp: Viewport,
  sheet: Sheet,
  legend: WireLegendEntity,
  wireParts: WirePart[] | undefined,
  selected: boolean,
): void {
  const rows: string[][] = [WIRE_LEGEND_COLUMNS.map((c) => shownWord("wireLegend", c)), ...wireLegendRows(sheet, wireParts)];
  const rect = wireLegendRect(sheet, wireParts, legend);
  const edge = selected ? theme.selection : theme.line;
  const k = scaleFactor(sheet);
  const topLeft = vp.toScreen({ x: rect.x, y: rect.y });
  const bottomRight = vp.toScreen({ x: rect.x + rect.w, y: rect.y + rect.h });
  ctx.strokeStyle = edge;
  ctx.lineWidth = selected ? 2 : 1;
  ctx.strokeRect(topLeft.x, topLeft.y, bottomRight.x - topLeft.x, bottomRight.y - topLeft.y);

  ctx.strokeStyle = theme.dim;
  ctx.lineWidth = 1;
  ctx.beginPath();
  let x = rect.x;
  for (const cw of WIRE_LEGEND_COL_W.slice(0, -1)) {
    x += cw * k;
    const a = vp.toScreen({ x, y: rect.y });
    const b = vp.toScreen({ x, y: rect.y + rect.h });
    ctx.moveTo(a.x, a.y);
    ctx.lineTo(b.x, b.y);
  }
  for (let r = 1; r < rows.length; r += 1) {
    const y = rect.y + WIRE_LEGEND_ROW_H * r * k;
    const a = vp.toScreen({ x: rect.x, y });
    const b = vp.toScreen({ x: rect.x + rect.w, y });
    ctx.moveTo(a.x, a.y);
    ctx.lineTo(b.x, b.y);
  }
  ctx.stroke();

  ctx.textAlign = "left";
  ctx.textBaseline = "alphabetic";
  const fontMm = WIRE_LEGEND_FONT;
  rows.forEach((row, r) => {
    const baseline = rect.y + (WIRE_LEGEND_ROW_H * r + WIRE_LEGEND_ROW_H / 2 + WIRE_LEGEND_FONT / 2) * k;
    let cx = rect.x;
    row.forEach((cell, i) => {
      if (cell) {
        const p = vp.toScreen({ x: cx + k, y: baseline });
        ctx.fillStyle = r === 0 ? theme.dim : theme.line;
        setDrawingFont(ctx, fontMm, vp.scale * k, "monospace", r === 0 ? "600 " : "");
        drawingText(ctx, cell, p.x, p.y);
      }
      cx += WIRE_LEGEND_COL_W[i] * k;
    });
  });
  ctx.textAlign = "left";
}

/**
 * キャンバスの画面上の大きさ (CSS px)。高解像度ディスプレイでは実サイズが倍率ぶん大きく、
 * その倍率は描画の変換に入っているので、実サイズを変換の倍率で割る。
 */
export function canvasViewSize(ctx: CanvasRenderingContext2D): { w: number; h: number } {
  const ratio = (typeof ctx.getTransform === "function" ? ctx.getTransform()?.a : 1) || 1;
  return { w: ctx.canvas.width / ratio, h: ctx.canvas.height / ratio };
}

/** 端子台のジャンパの図形 (SVG出力の render_jumper_marks と同じ)。 */
function drawJumperMarks(ctx: CanvasRenderingContext2D, vp: Viewport, marks: readonly JumperMark[]): void {
  ctx.strokeStyle = theme.line;
  ctx.fillStyle = theme.line;
  for (const mark of marks) {
    if (mark.kind === "line") {
      const a = vp.toScreen(mark.from);
      const b = vp.toScreen(mark.to);
      ctx.lineWidth = Math.max(1, mark.width * vp.scale);
      ctx.beginPath();
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(b.x, b.y);
      ctx.stroke();
    } else {
      const p = vp.toScreen(mark.at);
      if (mark.kind === "dot") {
        ctx.beginPath();
        ctx.arc(p.x, p.y, JUMPER_DOT_R_MM * vp.scale, 0, Math.PI * 2);
        ctx.fill();
      } else {
        setDrawingFont(ctx, JUMPER_TEXT_HEIGHT_MM, vp.scale, "monospace");
        ctx.textAlign = mark.end ? "right" : "left";
        ctx.textBaseline = "alphabetic";
        ctx.save();
        ctx.translate(p.x, p.y);
        if (mark.vertical) ctx.rotate(-Math.PI / 2);
        drawingText(ctx, mark.text, 0, 0);
        ctx.restore();
      }
    }
  }
}

export function renderSheet(
  ctx: CanvasRenderingContext2D,
  sheet: Sheet,
  symbols: SymbolDef[],
  vp: Viewport,
  opts: RenderOptions,
): void {
  const { w, h } = canvasViewSize(ctx);
  ctx.fillStyle = theme.background;
  ctx.fillRect(0, 0, w, h);

  // 盤レイアウトの尺度: 座標は実寸のまま。図枠は用紙の座標なので、倍率を S 倍したビューで描く
  const k = scaleFactor(sheet);
  const paperVp = k === 1 ? vp : Object.assign(new Viewport(), vp.getView(), { scale: vp.scale * k });
  const { w: pw, h: ph } = paperInSheetMm(sheet);
  const hidden = opts.hidden ?? new Set<ViewClass>();
  if (!hidden.has("grid")) drawGrid(ctx, vp, w, h, pw, ph);
  if (!hidden.has("frame")) drawFrame(ctx, paperVp, sheet, opts.frame, opts.bind);

  const defs = new Map(symbols.map((d) => [d.id, d]));
  const entities = Object.values(sheet.entities)
    .filter((e) => !hidden.has(entityViewClass(e)))
    .map((e) => inSheetSize(sheet, e));
  // シンボルの文字・線番・配線注記の置き場所。コイル所在 (G22) はそれを避ける
  const places =
    opts.labelPlaces ??
    labelPlaces(sheet, defs, {
      contactMaps: opts.relay?.contactMaps,
      deviceBlocks: opts.relay?.deviceBlocks,
      deviceXrefs: opts.deviceXrefs,
      labelXrefs: opts.xrefs,
      numberGroups: opts.wireNumberGroups,
      everyWireNumber: opts.wireNumberEveryWire,
      frame: opts.frame ?? DEFAULT_FRAME_TEMPLATE,
      jumperMarks: opts.jumperMarks,
      wireParts: opts.wireParts,
    });
  const coilTexts = opts.relay?.coilLocations?.size ? coilLocationObstacles(places, wireNoteFont(sheet)) : [];
  const wires = opts.relay?.coilLocations?.size ? wireRects(sheet) : [];

  // 盤レイアウト (盤外形・ダクト・レール・フットプリント) は最背面
  if (!hidden.has("panel")) drawPanel(ctx, vp, sheet, opts.selection, opts.deviceDescriptions);

  // 図形 (G10) は配線・シンボルの背面 (塗りつぶした強調枠が回路を隠さない)
  for (const e of entities) {
    if (e.kind !== "shape") continue;
    drawShape(ctx, vp, e, opts.selection.has(e.id), k);
  }
  // ハーネス境界は配線・シンボルの背面
  for (const e of entities) {
    if (e.kind !== "harness") continue;
    drawHarness(ctx, vp, e.points, e.name, opts.selection.has(e.id));
  }
  // シミュレーション結果の重ね表示は配線・シンボルの下に塗る (線と文字を隠さない)
  if (opts.sim) drawSimUnderlay(ctx, vp, sheet, defs, opts.sim);
  // 多芯ケーブルの定義線は配線の上に重ねて描く (配線を横切る斜線なので後で描く)
  const cables = entities.filter(isCable);
  // 嵌合コネクタ対 (G14) の破線も配線・シンボルの背面。シンボルどうしを結ぶ線なので
  // 表示クラスは「シンボル」に属する (シンボルを隠せば線も消える)
  if (!hidden.has("symbols")) {
    for (const link of opts.mateLinks ?? []) {
      drawMateLink(ctx, vp, sheet, link, defs);
    }
  }
  for (const e of entities) {
    if (e.kind !== "wire") continue;
    const selected = opts.selection.has(e.id);
    const vivid = sheet.vivid_wire_colors ? vividWireColorScreen(e.color) : null;
    ctx.strokeStyle = selected ? theme.selection : (vivid ?? wireColorScreen(e.color));
    ctx.lineWidth = Math.max(1.2, wireWeightOf(sheet, e) * vp.scale) + (selected ? 1.5 : 0);
    ctx.setLineDash(e.dashed ? WIRE_DASH.map((d) => Math.max(2, d * vp.scale)) : []);
    ctx.beginPath();
    e.points.forEach((p, i) => {
      const s = vp.toScreen(p);
      if (i === 0) ctx.moveTo(s.x, s.y);
      else ctx.lineTo(s.x, s.y);
    });
    ctx.stroke();
    ctx.setLineDash([]);
  }
  for (const e of cables) {
    drawCable(ctx, vp, e, opts.selection.has(e.id), sheet, defs);
  }
  for (const e of entities) {
    if (e.kind !== "symbol") continue;
    const def = resolveInstanceDef(e, defs);
    if (!def) continue;
    const block = opts.relay?.deviceBlocks?.get(e.id);
    const moved = places.captions.get(e.id);
    if (block) {
      // 実機ブロック表示 (G7): コイル自身の小さな図形の代わりにこれを描く。接点の
      // 「機器イメージ」は分散配置の接点マップと同じ表示クラス「参照記号」に属する
      drawDeviceBlock(ctx, vp, e, def, block, opts.selection.has(e.id), !hidden.has("refs"));
    } else {
      drawSymbol(ctx, vp, e, def, opts.selection.has(e.id), undefined, !hidden.has("refs"), symbolWeightMm(sheet), moved);
    }
    // コイル⇔接点クロスリファレンス・デバイス単位XRef (表示クラスは「参照記号」に含める)
    if (hidden.has("refs")) continue;
    if (!block) {
      const rows = opts.relay?.contactMaps?.get(e.id);
      if (rows?.length) drawContactMap(ctx, vp, e, def, rows, moved);
    }
    const location = opts.relay?.coilLocations?.get(e.id);
    if (location) {
      const at = vp.toScreen(
        coilLocationAmong(e, def, location, coilTexts, !!moved, wires),
      );
      ctx.fillStyle = theme.xref;
      setDrawingFont(ctx, CONTACT_MAP_FONT, vp.scale, "monospace");
      ctx.textAlign = "left";
      drawingText(ctx, location, at.x, at.y);
    }
    const deviceXref = opts.deviceXrefs?.get(e.id);
    if (deviceXref) {
      const at = vp.toScreen(
        moved?.deviceXref ?? deviceXrefAt(e, symbolBounds(e, def), symbolTopY(e, def), captionAnchor(e, def)),
      );
      ctx.fillStyle = theme.xref;
      setDrawingFont(ctx, XREF_FONT, vp.scale, "monospace");
      ctx.textAlign = "left";
      drawingText(ctx, deviceXref, at.x, at.y);
    }
  }
  for (const e of entities) {
    if (e.kind === "junction") {
      const s = vp.toScreen(e.at);
      const selected = opts.selection.has(e.id);
      const r = Math.max(2, junctionDotRMm(sheet) * vp.scale);
      ctx.fillStyle = selected ? theme.selection : theme.line;
      ctx.beginPath();
      ctx.arc(s.x, s.y, r, 0, Math.PI * 2);
      ctx.fill();
      if (selected) {
        // 点は小さいので、選択中は外側に輪を足して見分けやすくする
        ctx.strokeStyle = theme.selection;
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.arc(s.x, s.y, r + 3, 0, Math.PI * 2);
        ctx.stroke();
      }
    } else if (e.kind === "net_label") {
      // 方向付きタグ (G3/G19)。attrs.tagがある時だけ旗の枠で囲む (Rust側 net_tag.rs と同形)
      const labelFont = TAG_FONT * annotationScale(sheet);
      // 脇に添える文字: 相手のいるラベルのXRefテキスト (自分の tag_dest はそれより優先)
      const tagged = tagDir(e) !== null;
      const xref = opts.xrefs?.get(e.id) ?? (tagged ? tagDest(e) : null);
      const tag = netTag(e, labelFont, sheet.xref_style ?? "zone", xref);
      const labelColor = opts.selection.has(e.id) ? theme.selection : theme.annotation;
      ctx.fillStyle = labelColor;
      setDrawingFont(ctx, labelFont, vp.scale, "monospace");
      ctx.textAlign = "left";
      if (tag) {
        ctx.strokeStyle = labelColor;
        ctx.lineWidth = opts.selection.has(e.id) ? 2 : 1;
        ctx.beginPath();
        tag.points.forEach((p, i) => {
          const t = vp.toScreen(p);
          if (i === 0) ctx.moveTo(t.x, t.y);
          else ctx.lineTo(t.x, t.y);
        });
        ctx.closePath();
        ctx.stroke();
        const t = vp.toScreen(tag.textAt);
        if (tag.bold) {
          setDrawingFont(ctx, labelFont, vp.scale, "monospace", "bold ");
          drawingText(ctx, e.name, t.x, t.y);
          setDrawingFont(ctx, labelFont, vp.scale, "monospace");
        } else {
          drawingText(ctx, e.name, t.x, t.y);
        }
        if (tag.destAt && xref) {
          const d = vp.toScreen(tag.destAt);
          setDrawingFont(ctx, tag.destFont, vp.scale, "monospace");
          drawingText(ctx, xref, d.x, d.y);
          setDrawingFont(ctx, labelFont, vp.scale, "monospace");
        }
      } else {
        const s = vp.toScreen(e.at);
        drawingText(ctx, e.name, s.x, s.y - 2);
      }
      // シート間クロスリファレンス (IEC 61082-1)。相手のいるラベルだけ右脇に添える。
      // 行き先を旗の中に書いたタグには、旗の外へは何も書かない
      if (xref && !(tag && (tag.bold || tag.destAt))) {
        // タグ付きは旗の本体側の外へ逃がす (枠にも自分の配線にも重ねない)
        const at = vp.toScreen(tag ? tag.xrefAt : xrefTextAt(e, labelFont));
        ctx.fillStyle = theme.xref;
        setDrawingFont(ctx, XREF_FONT * annotationScale(sheet), vp.scale, "monospace");
        ctx.textAlign = tag ? canvasTextAlign(tag.xrefAnchor) : "left";
        drawingText(ctx, xref, at.x, at.y);
        ctx.textAlign = "left";
      }
    } else if (e.kind === "text") {
      // 注記の装飾 (G4): 色トークン・基準位置・太字 (紙の色は text_style.rs が持つ)
      const s = vp.toScreen(e.at);
      ctx.fillStyle = noteColor(e.color, opts.selection.has(e.id));
      // SVG の font-weight="bold" と同じ太さ (ストロークフォントでは線が1.5倍になる)
      const weight = e.bold ? "bold " : "";
      setDrawingFont(ctx, e.height, vp.scale, "sans-serif", weight);
      ctx.textAlign = canvasTextAlign(e.anchor);
      // 回転 (90・180・270、時計回り) は基準点を中心に回す (svg.rs と同じ)。0 は従来どおり
      const turn = noteTurnDeg(e.rotation);
      withTextStretch(textStretchOf(e), () => withTextSpacing(textSpacingOf(e), () => {
        if (turn) {
          ctx.save();
          ctx.translate(s.x, s.y);
          ctx.rotate((turn * Math.PI) / 180);
          drawingText(ctx, e.text, 0, 0);
          ctx.restore();
        } else {
          drawingText(ctx, e.text, s.x, s.y);
        }
      }));
      ctx.textAlign = "left";
      // 引き出し線 (G20): 対象がシート上に実在すれば、注記の辺から対象の外形まで
      // 毎回求め直して引く (位置は保存しないので、どちらを動かしても追従する)
      const leader = leaderFor(sheet, e, defs);
      if (leader) {
        const [start, end] = leader;
        const sa = vp.toScreen(start);
        const sb = vp.toScreen(end);
        ctx.strokeStyle = theme.line;
        ctx.lineWidth = Math.max(1, LEADER_STROKE_MM * vp.scale * k);
        ctx.beginPath();
        ctx.moveTo(sa.x, sa.y);
        ctx.lineTo(sb.x, sb.y);
        ctx.stroke();
        ctx.fillStyle = theme.line;
        ctx.beginPath();
        ctx.arc(sb.x, sb.y, Math.max(2, JUNCTION_DOT_R_MM * vp.scale * k), 0, Math.PI * 2);
        ctx.fill();
      }
    }
  }

  // 電線品番凡例ブロック (G9残)。表示クラスは「注記」に含める (entitiesが既に絞り込み済み)
  for (const e of entities) {
    if (e.kind !== "wire_legend") continue;
    drawWireLegend(ctx, vp, sheet, e, opts.wireParts, opts.selection.has(e.id));
  }

  // 端子台の離れた端子・別のシンボルの端子のジャンパ (表示クラス "symbols")
  if (!hidden.has("symbols")) drawJumperMarks(ctx, vp, opts.jumperMarks ?? []);
  // 線番 (表示クラス "wire_numbers")。SVG出力と同じ位置・等幅フォントで描く
  if (!hidden.has("wire_numbers")) drawWireTexts(ctx, vp, places.numbers, wireNumberFont(sheet), theme.wireNumber);
  // 配線注記 (表示クラス "wire_notes")。画面では消せるが、SVG/PDF出力には必ず出る
  if (!hidden.has("wire_notes")) drawWireTexts(ctx, vp, places.notes, wireNoteFont(sheet), theme.wireNote);

  // 超過の札は図面の上
  if (opts.sim) drawSimLabels(ctx, vp, sheet, defs, opts.sim);
  if (opts.sim) drawSimFaults(ctx, vp, opts.sim);

  // エージェント編集オーバーレイ(図面の上、クロスヘアの下)
  if (opts.agent) drawAgentOverlay(ctx, vp, opts.agent);

  // クロスヘア
  if (opts.cursor) {
    ctx.strokeStyle = theme.crosshair;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(0, opts.cursor.y);
    ctx.lineTo(w, opts.cursor.y);
    ctx.moveTo(opts.cursor.x, 0);
    ctx.lineTo(opts.cursor.x, h);
    ctx.stroke();
    ctx.strokeStyle = theme.line;
    ctx.strokeRect(opts.cursor.x - 5, opts.cursor.y - 5, 10, 10);
  }
}
