// Tauri IPCラッパとmadake-coreのserde表現に対応するTS型定義。
// Rust側のtagged enum表現: Command={type}, Entity={kind}, PatchOp={op}

import { invoke } from "@tauri-apps/api/core";
import { i18n } from "./i18n";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface Point {
  x: number;
  y: number;
}

export type PaperSize = "A4" | "A3" | "A2" | "A1" | "A0";
export type Orientation = "Landscape" | "Portrait";

export interface TitleBlock {
  company?: string;
  title?: string;
  drawing_no?: string;
  scale?: string;
  date?: string;
  designed?: string;
  drawn?: string;
  checked?: string;
  approved?: string;
  rev?: string;
  fields?: Record<string, string>;
}

export interface Revision {
  mark: string;
  date: string;
  description: string;
  by: string;
  rev_no?: string;
  approved?: string;
  count?: string;
}

export interface SymbolInstance {
  id: string;
  symbol_id: string;
  at: Point;
  rotation: number;
  mirror: boolean;
  reference: string;
  value: string;
  attrs: Record<string, string>;
  /** このシンボルが描く機器のid。参照記号は機器のタグの写し。エンジンが保つ。 */
  device?: string | null;
  /** 機器の中の機能の鍵。無ければ機器全体。 */
  function?: string | null;
}

/** 機器 (Rustの`Device`)。エンジンが参照記号から保つ (画面はまだ編集しない)。 */
export interface Device {
  id: string;
  tag: { function?: string; location?: string; product: string };
  tag_fixed?: boolean;
  kind:
    | "general"
    | "relay"
    | "contactor"
    | "breaker"
    | "switch"
    | "terminal_strip"
    | "connector"
    | "cable"
    | "plc_module"
    | "block";
  /** 先頭が主な部品。 */
  parts?: { part_no: string; quantity: number }[];
  description?: string;
  attrs?: Record<string, string>;
  functions?: { key: string; kind: string; terminals?: string[]; origin: string; delay?: "on" | "off" }[];
  /** この図面で入力した電気の定格 (項目名 → 値)。 */
  electrical?: Record<string, RatingValue>;
  /** 種類ごとの内容 (端子台とケーブルが持つ)。 */
  content?: ({ type: "terminal_strip" } & StripContent) | ({ type: "cable" } & CableContent);
}

/** ケーブルの芯の表の1本。 */
export interface CoreDef {
  key: string;
  color?: string;
  /** 線径 sq (未指定はケーブルの線径)。 */
  sq?: number | null;
}

/** ケーブルのデバイスの内容 (形式43)。 */
export interface CableContent {
  core_count: number;
  sq?: number;
  length_m?: number | null;
  shield?: CableShield | null;
  cores?: CoreDef[];
  /** 芯の表を部品か利用者が定めたか。 */
  defined?: boolean;
}

/** 端子台の内容。端子は鍵 (極の番号と段記号) で指す (Rust側 strip.rs)。 */
export interface StripContent {
  terminals?: { key: string; number: string }[];
  jumpers?: StripJumper[];
  accessories?: StripAccessory[];
  sides?: StripSides;
}

export interface StripJumper {
  from: string;
  /** 無いものは読めなかった指定 (`text`が指定の文字)。 */
  to?: string;
  kind?: "bar" | "wire" | "plug";
  text?: string;
  /** 前の版では無効だった指定 (接続しない)。 */
  rejected?: boolean;
}

export interface StripAccessory {
  /** この端子の直前に入る (鍵)。無ければ末尾。 */
  before?: string;
  /** 無いものは読めなかった指定。 */
  kind?: AccessoryKind;
  part_no?: string;
  text?: string;
}

export interface StripSides {
  /** 内部側にするシンボルの側。 */
  internal?: "left" | "right";
  /** 内外を入れ替える端子の鍵。 */
  swapped?: string[];
}

export interface Wire {
  id: string;
  points: Point[];
  color: string;
  sq: number;
  length_m: number | null;
  /** 電線長の出所 (手入力 / FreeCAD計測)。省略時は手入力。 */
  length_source?: LengthSource;
  part_no: string | null;
  /** 線番の文字 (線番の表の写し。無い配線では省かれる)。 */
  net: string | null;
  /** 指している線番 (線番の表のid)。 */
  number?: string | null;
  /** ネットの名前 (線番とは別に持つ)。 */
  net_name?: string | null;
  /** 破線で描く (母線など)。省略時は実線。 */
  dashed?: boolean;
  /** この配線だけの線の太さ (mm)。省略時はシートの太さ。 */
  weight_mm?: number | null;
}

/** 電線長の出所 (Rustの`LengthSource`)。 */
export type LengthSource = "manual" | "freecad";

/** エンティティとFreeCADオブジェクトの対応 (Rustの`MechLink`)。 */
export interface MechLink {
  entity_id: string;
  fcstd_path: string;
  object_name: string;
  synced_at: string;
  /** FreeCAD側の配置 (mm・Z軸回転deg)。未同期なら省略/null。 */
  placement?: MechPlacement | null;
}

export interface MechPlacement {
  x_mm: number;
  y_mm: number;
  z_mm: number;
  rotation_deg: number;
}

export interface Junction {
  id: string;
  at: Point;
}

export interface NetLabel {
  id: string;
  at: Point;
  name: string;
  rotation: number;
  /** 表示の追加指定。`tag`(`left`/`right`)で方向付きタグ形状で描く (canvas/netTag.ts)。 */
  attrs?: Record<string, string>;
}

/** 注記テキストの基準位置 = `at`に文字のどこを合わせるか (G4)。既定は左揃え。 */
export type TextAnchor = "start" | "middle" | "end";

/** 注記色のトークン名 (canvas/textStyle.ts の TEXT_COLOR_TOKENS)。生の色コードは不可。 */
export type TextColorToken = "default" | "accent" | "warning" | "success" | "muted";

export interface TextEntity {
  id: string;
  at: Point;
  text: string;
  height: number;
  rotation: number;
  /** 文字の基準位置 (既定 "start" = 左揃え)。 */
  anchor?: TextAnchor;
  /** 注記色のトークン名。null/未指定は既定色。 */
  color?: TextColorToken | null;
  /** 太字にするか (既定 false)。 */
  bold?: boolean;
  /**
   * 引き出し線の対象エンティティ (G20)。設定されていれば、注記の外接矩形のうち対象に
   * いちばん近い辺の中点から、対象の外接矩形上のいちばん近い点まで線を引く
   * (canvas/leader.ts leaderFor)。null/未指定なら引き出し線は描かない。
   */
  leader_to?: string | null;
  /** 字間 (字の送りに掛ける倍率)。ストロークフォントのときだけ効き、書体の字間に掛ける。未設定は1。 */
  spacing?: number | null;
  /** 字の横の伸縮率。ストロークフォントのときだけ効き、書体の伸縮率に掛ける。未設定は1。 */
  stretch?: number | null;
}

/**
 * ハーネス境界 (IEC 61082-1 のグループ囲み)。所属配線は幾何学的な内包で決まる。
 * **電線をまとめる境界専用**で、筐体・強調枠の囲みは`Shape`で描く (G11)。
 */
/** 銘板 (盤レイアウト。フットプリントに結び付くか単独。format v16)。 */
export interface Nameplate {
  id: string;
  /** 結び付くフットプリント (nullなら単独)。 */
  footprint: string | null;
  /** 単独の銘板の左上角。 */
  at: Point;
  w: number;
  h: number;
  /** 文字 (1〜2行)。 */
  lines: string[];
  /** 文字高 mm。 */
  text_mm: number;
  position: "below" | "above";
  /** 1行目を回路図の説明 (機能ラベル) に追従させる。 */
  follow_description: boolean;
  part_no: string;
}

/** 寸法線の端点 (点か、フットプリントの中心)。 */
export type DimAnchor = { kind: "point"; at: Point } | { kind: "footprint"; id: string };

/** 関連付き寸法線 (盤レイアウト。format v16)。 */
export interface Dimension {
  id: string;
  a: DimAnchor;
  b: DimAnchor;
  axis: "horizontal" | "vertical";
  /** 寸法線の位置: 水平寸法ならY、垂直寸法ならX。 */
  at: number;
}

/** 盤のフットプリントの揃え方 (基準=最初に選んだ部品)。 */
export type AlignMode = "left" | "center_x" | "right" | "top" | "center_y" | "bottom";

/** 多芯ケーブル (定義線で配線を横切り、芯線を割り当てる。format v15)。 */
export interface Cable {
  id: string;
  /** 参照記号 (W1, W2 …)。 */
  reference: string;
  /** 型番 (未設定は空)。 */
  part_no: string;
  /** 芯数。 */
  core_count: number;
  /** 線径 sq (0 = 未設定)。 */
  sq: number;
  /** 定義線の2点。 */
  points: Point[];
  /** 芯線割当 (定義線が横切った配線を交差順に)。 */
  cores: CableCore[];
  shield: CableShield | null;
  /** 長さ m (未設定はnull)。 */
  length_m: number | null;
  /** 1本線の区間 (format v17)。無ければ定義線ケーブル。区間のあるケーブルは種類 "run_cable" で届く。 */
  run?: Point[];
  /** この図を持つケーブルのデバイス (形式43)。 */
  device?: string;
}

/** ケーブルの芯線1本の割当。 */
export interface CableCore {
  core: string;
  color: string;
  /** 割り当てた配線 (消えていればnull)。 */
  wire: string | null;
  /** この芯の線径 sq (未指定はケーブルの線径)。 */
  sq?: number | null;
  /** 区間の始点 (run[0]) 側の行き先 (v17)。 */
  end_a?: CoreEnd | null;
  /** 区間の終点側の行き先 (v17)。 */
  end_b?: CoreEnd | null;
}

/** 区間ケーブルの芯の行き先: 1本線が着く部品のピンか、分岐して続く配線 (madake-coreの`CoreEnd`)。 */
export type CoreEnd =
  | { kind: "pin"; part: string; pin: string; index?: number | null; contact?: string | null }
  | { kind: "wire"; wire: string };

/** ケーブルのシールド。 */
export interface CableShield {
  /** シールドを接地するか。 */
  grounded: boolean;
  /** ドレイン線にする芯の呼び。 */
  drain_core?: string;
}

export interface Harness {
  id: string;
  /** 囲みの頂点 (現状は矩形の4点)。 */
  points: Point[];
  /** ハーネス名 (参照記号と同じ命名規則: W1, W2 …)。 */
  name: string;
  /** 備考 (製作指示など)。 */
  note: string;
}

/**
 * 図形の種類 (G10)。`points`の読み方がこれで決まる:
 * `rect`=対角の2点 / `line`=両端の2点 / `circle`=中心と円周上の1点 / `polyline`=通る点を順に。
 */
export type ShapeKind = "rect" | "line" | "circle" | "polyline";

/**
 * 図形 (G10) = 電気的な意味を持たない純粋な作図要素。筐体の囲み・強調枠・注記の枠に使う。
 * ネットリスト・ERC・部品表・電線リストのどれにも出てこないので、図面に何本描いても
 * 帳票は1行も変わらない (筐体をハーネス境界で囲まなくてよくなる = G11)。
 */
export interface Shape {
  id: string;
  /** 図形の種類。`points`の読み方がこれで決まる。 */
  shape: ShapeKind;
  /** 頂点 (用紙座標mm)。 */
  points: Point[];
  /** 線色のトークン名 (注記と同じトークン。生の色コードはコマンドが拒否する)。 */
  stroke: TextColorToken;
  /** 線幅 mm (0.1〜2.0)。 */
  stroke_width_mm: number;
  /** 塗りの色トークン。null/未指定なら塗らない。 */
  fill?: TextColorToken | null;
  /** 破線で描くか (既定 false = 実線)。 */
  dashed: boolean;
  /** 線・折れ線の終点に矢印を付ける。 */
  arrow_end?: boolean;
}

/** 盤の外形 (筐体) と取付板。盤レイアウトシート専用 (M4 §8)。 */
export interface PanelOutline {
  id: string;
  /** 外形の左上角 (用紙座標mm)。 */
  at: Point;
  w: number;
  h: number;
  /** 盤の名前 (例 "制御盤")。空なら描かない。 */
  name: string;
}

/** DINレール。v1は水平のみ。`y`は取付線 (帯の中心)。 */
export interface DinRail {
  id: string;
  y: number;
  x1: number;
  x2: number;
}

/** 配線ダクト (斜線ハッチで描く)。 */
export interface Duct {
  id: string;
  at: Point;
  w: number;
  h: number;
}

/** 部品が盤面に占める外形。`reference`で回路図のシンボルと結び付く。 */
export interface Footprint {
  id: string;
  /** 描かれる矩形の左上角 (用紙座標mm)。 */
  at: Point;
  /** 部品そのものの幅・高さ mm (回転前の値)。 */
  w: number;
  h: number;
  /** 回転角(度)。v1は0か90のみ。 */
  rotation: number;
  /** 回路図の参照記号 (例 "K1")。空なら盤だけの部品。 */
  reference: string;
  part_no: string;
  /**
   * バルーンに描くアイテム番号 (M4 §8)。`renumber_panel_items`が読み順で 1..N を振る。
   * null/未設定ならバルーンを描かない (まだ採番していない)。
   */
  item_no?: number | null;
  /** `reference`と同じタグの機器。1台に決まるときだけ。 */
  device?: string | null;
}

/**
 * 凡例表 (アイテム番号↔参照記号・型番)。盤レイアウトシート専用。
 * **中身は持たず**、描画のたびに同じシートのフットプリントから導出する。
 */
export interface PanelLegend {
  id: string;
  /** 表の左上角 (用紙座標mm)。 */
  at: Point;
}

/**
 * 電線品番凡例ブロック (色+sq+電線品番+使用長のテーブル、G9残)。回路図シート専用。
 * `PanelLegend`と同じく**中身は持たず**、描画のたびに同じシートの配線から導出する。
 */
export interface WireLegend {
  id: string;
  /** 表の左上角 (用紙座標mm)。 */
  at: Point;
}

/**
 * 回路図にあって、どの盤レイアウトシートにもフットプリントが無い部品
 * (未配置部品パネルの1行。Rustの`madake_core::panel::UnplacedComponent`)。
 */
export interface UnplacedComponent {
  /** 参照記号 (例 "K1")。盤のフットプリントとの結び付き。 */
  reference: string;
  /** 型番 (回路図のシンボルの値)。空なら未指定。 */
  part_no: string;
  /** 代表シンボルのid。 */
  symbol_id: string;
  /** その部品が最初に出てくる回路図シート。 */
  sheet_id: string;
  /** 置くときの外形の幅 mm (部品DBの寸法。無ければ既定の矩形)。 */
  w: number;
  /** 置くときの外形の高さ mm。 */
  h: number;
}

export type Entity =
  | ({ kind: "symbol" } & SymbolInstance)
  | ({ kind: "wire" } & Wire)
  | ({ kind: "junction" } & Junction)
  | ({ kind: "net_label" } & NetLabel)
  | ({ kind: "text" } & TextEntity)
  | ({ kind: "harness" } & Harness)
  | ({ kind: "shape" } & Shape)
  | ({ kind: "panel_outline" } & PanelOutline)
  | ({ kind: "din_rail" } & DinRail)
  | ({ kind: "duct" } & Duct)
  | ({ kind: "footprint" } & Footprint)
  | ({ kind: "panel_legend" } & PanelLegend)
  | ({ kind: "wire_legend" } & WireLegend)
  | ({ kind: "cable" } & Cable)
  | ({ kind: "run_cable" } & Cable)
  | ({ kind: "nameplate" } & Nameplate)
  | ({ kind: "dimension" } & Dimension);

/** シート種別。回路図 (既定) と2D盤レイアウト (M4 §8)。 */
export type SheetKind = "schematic" | "panel";

/** タグ付きネットラベルの行き先の書き方 (madake-coreの`XrefStyle`)。 */
/** "none" はこのシートに自動の相互参照を描かない (タグ付きラベル自身の tag_dest だけは出す)。 */
export type XrefStyle = "zone" | "sheet_name" | "none";

/** 配線の引き直しの返事。図面を変えたときは適用後の`revision`がある。 */
export interface RerouteReply {
  rerouted: string[];
  unchanged: { net: string; reason: string }[];
  wires: { target: number; changed: number };
  no_route_wires: string[];
  kept_wires: string[];
  revision?: number;
}

export interface ArrangeReply {
  moved: number;
  routed: string[];
  labelled: { net: string; label: string }[];
  revision?: number;
}

export interface DraftSourceDevice {
  reference: string;
  pins: number;
  placeable: boolean;
  /** 載せられない理由 (載せられるなら無い)。 */
  reason?: "no_pins" | "several_symbols" | "contact";
}

/** 機能シートの下書きで読んだ元の図。 */
export interface DraftSourceInfo {
  path: string;
  is_open_file: boolean;
  devices: DraftSourceDevice[];
  nets: string[];
  marked_nets: string[];
}

export interface DraftRequest {
  name: string;
  columns: string[][];
  power_nets: string[];
  ground_nets?: string[];
  paper: "A3" | "A4";
  pitch_mm: number;
}

export interface DraftReply {
  sheet_id: string;
  units: number;
  labelled: string[];
  skipped_pins: { reference: string; pin: string; reason: string }[];
  revision?: number;
}

export interface DraftCheckResult {
  ok: boolean;
  source_nets: number;
  matched: number;
  missing_pins: { reference: string; pin: string; source_net: string }[];
  extra_pins: { reference: string; pin: string }[];
  split: { source_net: string; parts: string[][] }[];
  merged: { source_nets: string[]; pins: string[] }[];
}

/** 作った1枚のシートだけの照合。 */
export interface SheetCheck {
  units: number;
  check: DraftCheckResult;
}

export interface Sheet {
  id: string;
  name: string;
  /** シート種別。旧ファイルは種別を持たないので省略可 (=回路図)。 */
  kind?: SheetKind;
  size: PaperSize;
  orientation: Orientation;
  /** 盤レイアウトシートの尺度の分母 S (1:S)。省略=1。 */
  scale?: number;
  zone_cols: number;
  zone_rows: number;
  title_block: TitleBlock;
  revisions: Revision[];
  /**
   * 注記文字高 (mm)。配線注記・線番・ネットタグの大きさをシート単位で決める図面規格
   * (canvas/annotationText.ts)。未設定 (旧ファイル) は既定の2.0mm。
   */
  annotation_text_mm?: number | null;
  /** 配線の線の太さ (mm)。未設定は既定の0.35mm (canvas/wireStyle.ts)。 */
  wire_weight_mm?: number | null;
  /** 配線注記 (線径・色名・長さ) を描かない。未設定は描く。 */
  hide_wire_notes?: boolean;
  /** シンボル・ブロックの外形の線の太さ (mm)。未設定は既定の0.3mm。 */
  symbol_weight_mm?: number | null;
  /** 配線を鮮やかな色 (純色) で描く。色名は変えない。 */
  vivid_wire_colors?: boolean;
  /** 線番 (配線のネット名・番号の文字) を描かない。 */
  hide_wire_numbers?: boolean;
  /** タグ付きネットラベルの行き先の書き方。未設定は "zone" (ゾーン住所を旗の外へ)。 */
  xref_style?: XrefStyle;
  /** このシートだけの図枠テンプレート。未指定ならプロジェクトの図枠に従う。 */
  frame_template?: string | null;
  /**
   * 整えバリアントの複製なら、その元シートのid (madake-coreの`Sheet::variant_of`)。
   *
   * 比較のあいだだけ増える一時シートの印。シート間クロスリファレンス (G13) は
   * この印が付いたシートを「同じ参照記号を持つ別シート」として数えない
   * (canvas/xref.ts)。普通のシートでは省略される。
   */
  variant_of?: string | null;
  entities: Record<string, Entity>;
}

export interface WirePart {
  part_no: string;
  color: string;
  sq: number;
  note: string;
}

/** 線番の表の1件。 */
export interface WireNumberEntry {
  id: string;
  text: string;
  state: "auto" | "manual" | "issued";
  seq: number;
}

/** 線番の文字を作る要素。 */
export type NumberToken =
  | { type: "text"; text: string }
  | { type: "sheet"; digits: number }
  | { type: "zone_row" }
  | { type: "zone_col" }
  | { type: "counter"; digits: number }
  | { type: "potential_name" };

/** 線番の書式 (Rustの NumberingRule)。 */
export interface NumberingRule {
  format: NumberToken[];
  reset: "project" | "sheet" | "potential";
  /** 番号を付ける単位 (省略はネットごと)。画面に入力欄は無い。 */
  scope?: "net" | "connection";
  /** 端子台の端子で番号を変えるか (省略は変えない)。画面に入力欄は無い。 */
  through_terminal?: "keep" | "change";
  start: number;
  step: number;
  exclude: { from: number; to: number }[];
  unique_in: "project" | "sheet";
  show: "once_per_sheet" | "every_wire";
}

/** 書式のプレビュー1行。 */
export interface NumberingPreviewRow {
  sheet: number;
  zone: string;
  number: string;
}

/** 配線1本のネットの線番の状況 (プロパティパネル用)。 */
export interface WireNumberInfo {
  /** ネットの配線が指す線番 (表示する番号が先)。 */
  numbers: WireNumberEntry[];
  net_wires: number;
  /** 表示する番号を持つネットの数 (2以上なら、つながっていない別のネットがある)。 */
  shared_nets: number;
  /** 指定した文字を、別のネットが使っている。 */
  duplicate: boolean;
  supply_name: string | null;
}

/** 採番の対象にあるネットの、状態ごとの件数。 */
export interface NumberCounts {
  unnumbered: number;
  auto: number;
  manual: number;
  issued: number;
  /** 「未採番のみ」の採番で変わる線番がある。 */
  changes: boolean;
}

/** シートに描く線番1件 (印刷と同じまとまり)。 */
export interface WireNumberGroup {
  number: string;
  wire_ids: string[];
  borrowing_wire_ids: string[];
  /** 接続ごとの線番を描く線分。あるときは、配線でなくこの線分に描く。 */
  segment?: Point[];
  /** `segment`に描く番号のid (配線の`number`には無い)。 */
  number_id?: string;
}

export interface Project {
  /** 線番の表 (空なら省かれる)。 */
  wire_numbers?: Record<string, WireNumberEntry>;
  /** 線番の書式 (既定の連番なら省かれる)。 */
  wire_numbering?: NumberingRule;
  format_version: number;
  name: string;
  sheets: Sheet[];
  wire_parts: WirePart[];
  /** PLC I/O割付表 (信号名・コメントの正。接続先・線番は図面から導出)。 */
  plc_assignments: PlcAssignment[];
  /** 電気の設定 (既定なら省かれる)。 */
  electrical?: ElectricalSettings;
  /**
   * 図枠テンプレート (プロットフレーム、M4 §9) のid。全シートの図枠・表題欄・改訂欄が
   * この定義で描かれる。未指定・未知idは既定の`jis-a3`。
   */
  frame_template?: string | null;
  /** プロジェクト番号 (G16)。表題欄バインド`{project.no}`の供給元。未設定はnull。 */
  no?: string | null;
  /** FreeCAD対応付け (entity UUIDがキー)。省略時は空。 */
  mech_links?: MechLink[];
  /** 接続ごとの長さと端末処理 (v41)。無ければ空。 */
  connection_data?: ConnectionDataEntry[];
  /** 指定した接続順 (v42)。無ければ空。 */
  net_sequences?: NetSequence[];
  /** 端末処理のルール (v41)。上が先。無ければ空。 */
  termination_rules?: TerminationRule[];
  /** PLC I/O図面の生成設定 (生成ダイアログで「プロジェクトに保存」したもの。format v14)。 */
  plc_generate?: PlcSheetOptions | null;
  /** シミュレーションの計算ケース (v27)。無ければ空。 */
  sim_cases?: SimCase[];
  /** 図面の文字の書体 (同梱ストロークフォント。format v21)。未設定はシステムの書体。 */
  text_font?: TextFont | null;
  /** 機器表。機器idがキー。無ければ空。 */
  devices?: Record<string, Device>;
  /** 参照記号の書き方。無ければ"plain"。 */
  tag_style?: "plain" | "aspects";
  /** 新しい部品の接頭文字。省略はMadakeCADの標準。 */
  prefix_set?: "standard" | "japanese";
}

/** ストロークフォントで英数字を半角・全角どちらの字で描くか。 */
export type Latin = "half" | "full";

/** 同梱ストロークフォントの字形 (Rustの`StrokeFontData`)。線は x, y の並びに平らにしてある。 */
export interface StrokeFontData {
  id: string;
  /** 半角の大文字が立つ格子の行と、届く行。 */
  baseline: number;
  cap_top: number;
  glyphs: Record<string, { wide: boolean; strokes: number[][] }>;
}

/** 図面の文字の書体 (Rustの`TextFont`)。 */
export interface TextFont {
  id: string;
  latin?: Latin;
  /** 文字のペンの太さ (mm)。あれば大きさによらずこの太さで描く (太字は1.5倍)。 */
  pen_mm?: number | null;
  /** 字間 (字の送りに掛ける倍率、0.3〜3)。図面の全ての文字に効く。未設定は1。 */
  spacing?: number | null;
  /** 字の横の伸縮率 (字形と送りの両方、0.3〜3)。図面の全ての文字に効く。未設定は1。 */
  stretch?: number | null;
}

/** PLC I/O割付表の1行 = I/O点1つ (Rustの`PlcAssignment`)。 */
export interface PlcAssignment {
  id: string;
  /** PLCモジュールの参照記号 (例 "PLC1")。 */
  module_ref: string;
  /** I/Oアドレス (例 "X0" / "%I0.0" / "I:0/0")。 */
  address: string;
  signal_name: string;
  comment: string;
  /** `module_ref`と同じタグの機器。1台に決まるときだけ。 */
  device?: string | null;
}

export type RenumberScope =
  | { type: "project" }
  | { type: "sheet"; sheet_id: string }
  | { type: "selection"; sheet_id: string; entity_ids: string[] };

/** 振り直しの一覧の1行。 */
export interface RenumberRow {
  device: string;
  current: string;
  next: string;
  kind: Device["kind"];
  part_no: string;
  symbol_id: string;
  sheet_id: string;
  sheet_no: number;
  zone: string;
  state: "fixed" | "change" | "same" | "duplicate" | "fixed_conflict" | "empty";
}

export interface RenumberRequest {
  scope: RenumberScope;
  start: number;
  overrides: Record<string, string>;
}

export type Command =
  | {
      type: "add_sheet";
      /** 追加するシートのid (省略時はエンジンが決める)。 */
      id?: string;
      name: string;
      size: PaperSize;
      orientation: Orientation;
      /** シート種別 (省略時は回路図)。 */
      kind?: SheetKind;
    }
  | { type: "remove_sheet"; sheet_id: string }
  | { type: "rename_sheet"; sheet_id: string; name: string }
  /** シートの並べ替え。indexは移動後の位置 (末尾を超える値は末尾)。 */
  | { type: "move_sheet"; sheet_id: string; index: number }
  /** シートを複製して元のすぐ後ろへ入れる。nameを省くと「元の名前 (2)」。 */
  | { type: "duplicate_sheet"; sheet_id: string; name?: string | null }
  | { type: "set_title_block"; sheet_id: string; title_block: TitleBlock }
  | { type: "set_revisions"; sheet_id: string; revisions: Revision[] }
  /** シートの注記文字高 (mm) の設定。nullで既定 (2.0mm) へ戻す。範囲は1.0〜3.5mm。 */
  | { type: "set_sheet_annotation_text"; sheet_id: string; height_mm: number | null }
  | {
      type: "set_sheet_wire_style";
      sheet_id: string;
      weight_mm: number | null;
      hide_notes: boolean;
      symbol_weight_mm?: number | null;
      vivid_colors?: boolean;
      hide_numbers?: boolean;
    }
  /**
   * シートの用紙サイズ・向きの変更 (G15)。既存エンティティの座標はそのまま
   * (動かない・消えない)。新しい用紙の外に出たエンティティはERC警告
   * (`erc.outside_paper`) で報告するだけで、動かしたり消したりしない。
   */
  /** シートのタグの行き先の書き方 ("zone" は旗の外へゾーン住所、"sheet_name" は旗の中へ行き先のシート名、"none" は自動の相互参照を描かない)。 */
  | { type: "set_sheet_xref_style"; sheet_id: string; style: XrefStyle }
  /** 1枚のシートだけの図枠テンプレート (null でプロジェクトの図枠へ戻す)。 */
  | { type: "set_sheet_frame_template"; sheet_id: string; frame_template: string | null }
  | { type: "set_sheet_paper"; sheet_id: string; size: PaperSize; orientation: Orientation; scale?: number }
  | { type: "add_entity"; sheet_id: string; entity: Entity }
  | { type: "update_entity"; sheet_id: string; entity: Entity }
  /** 機器の電気特性を変える。null は入力の取り消し。 */
  | { type: "set_device_electrical"; id: string; values: Record<string, RatingValue | null> }
  | { type: "set_electrical_settings"; settings: ElectricalSettings }
  | { type: "set_potential"; sheet_id: string; id: string; potential: PotentialDef | null }
  | { type: "delete_entities"; sheet_id: string; ids: string[] }
  | { type: "move_entities"; sheet_id: string; ids: string[]; dx: number; dy: number }
  | { type: "set_wire_parts"; wire_parts: WirePart[] }
  /** PLC I/O割付表の置換 (プロジェクト単位)。 */
  | { type: "set_plc_assignments"; assignments: PlcAssignment[] }
  | { type: "set_frame_template"; frame_template: string | null }
  | { type: "set_text_font"; text_font: TextFont | null }
  | { type: "set_plc_sheet_options"; options: PlcSheetOptions | null }
  | { type: "set_sim_case"; case: SimCase; at?: number }
  | { type: "remove_sim_case"; id: string }
  | { type: "add_cable"; sheet_id: string; cable: Cable }
  | { type: "align_footprints"; sheet_id: string; ids: string[]; mode: AlignMode }
  | {
      type: "distribute_footprints";
      sheet_id: string;
      ids: string[];
      axis: "horizontal" | "vertical";
      pitch?: number | null;
    }
  | { type: "set_tag_style"; style: "plain" | "aspects"; prefix_set?: "standard" | "japanese" }
  | { type: "set_mech_link"; link: MechLink }
  | { type: "remove_mech_link"; entity_id: string }
  | {
      type: "set_wire_lengths";
      sheet_id: string;
      lengths: { wire_id: string; length_m: number | null; source: LengthSource }[];
    }
  /** 接続ごとの長さと端末処理を記録する。dataがnullの接続は記録を削除する。 */
  | { type: "set_connection_data"; entries: ConnectionDataChange[]; skip_missing?: boolean }
  | { type: "set_connection_lengths"; lengths: { key: ConnectionKey; length_m: number | null; source: LengthSource }[] }
  | { type: "prune_connection_data" }
  | { type: "set_net_sequence"; ends: EndRef[]; skip_unfit?: boolean }
  | { type: "remove_net_sequence"; ends: EndRef[] }
  | { type: "set_termination_rules"; rules: TerminationRule[] }
  /** デバイスの参照記号・部品・番号の確定を変える。指定しない項目は変えない。 */
  | {
      type: "update_device";
      id: string;
      tag?: Device["tag"];
      parts?: { part_no: string; quantity: number }[];
      tag_fixed?: boolean;
    }
  /** 参照記号の振り直し。 */
  | { type: "renumber_devices"; scope: RenumberScope; start: number; overrides: Record<string, string> }
  /** このシンボルだけを別のデバイスへ移す。 */
  | {
      type: "move_to_device";
      sheet_id: string;
      entity_id: string;
      reference: string;
      /** 移る先の機能と位置 (省略はエンジンが探す)。 */
      aspects?: { function: string; location: string };
    }
  /** 線番のネット単位自動採番。sheet_id省略(null)で全シート。 */
  | {
      type: "renumber_wires";
      sheet_id?: string | null;
      mode: "append" | "except_manual" | "renumber";
      /** 省略すると線番の書式の開始番号。 */
      start?: number;
      /** 指定すると、この配線があるネットだけを採番する。 */
      wires?: string[];
    }
  /** ネットの配線すべてに1つの線番を付ける。textが空なら消す。stateを省くと手動。 */
  | {
      type: "set_wire_number";
      anchors: string[];
      text: string;
      state?: WireNumberEntry["state"];
      allow_duplicate?: boolean;
      /** 確定した線番の変更・削除を認める (画面の確認のあと)。 */
      change_issued?: boolean;
    }
  | { type: "set_wire_number_state"; ids: string[]; state: WireNumberEntry["state"] }
  | { type: "set_wire_numbering"; rule: NumberingRule }
  /** 線番の直接指定(個別編集)。numberがnullなら線番を消す。 */
  | {
      type: "set_wire_numbers";
      sheet_id: string;
      numbers: { wire_id: string; number: string | null }[];
    }
  /** 盤レイアウトシートのアイテム番号(バルーン)の自動採番。読み順に 1..N を振る。 */
  | { type: "renumber_panel_items"; sheet_id: string }
  /** アイテム番号の直接指定(自動採番の逆コマンド)。item_noがnullなら番号を消す。 */
  | {
      type: "set_panel_item_numbers";
      sheet_id: string;
      numbers: { footprint_id: string; item_no: number | null }[];
    }
  /**
   * 端子台1台の端子番号の自動採番 (spec §1.1)。ピン順に開始番号・増分・接頭辞で振り直す。
   * 多段端子台は段記号を保って極だけ採番する (`11a`,`11b`,…)。同じコマンドで
   * `attrs["jumpers"]`・`attrs["pin_groups"]`の端子番号も新しい番号へ書き換える。
   */
  | {
      type: "renumber_terminals";
      sheet_id: string;
      entity_id: string;
      start?: number;
      step?: number;
      prefix?: string;
    }
  /**
   * 端子台1台の端子番号の直接指定 (自動採番の逆コマンド・個別編集)。`numbers`はピン順の
   * ラベル。個数がピン数と合わない・重複がある・空要素があれば図面を変えずにエラーになる。
   * `null`ならシンボル定義の既定 (`1`,`2`,…) へ戻す。
   */
  | {
      type: "set_terminal_numbers";
      sheet_id: string;
      entity_id: string;
      numbers?: string[] | null;
    }
  /**
   * 端子台1台の段数を変える (spec §1.1「多段端子の生成・解除」)。`symbol_id`を
   * `terminal_block_{n}p` <-> `terminal_block_{n}p_{levels}l`へ書き換え、`terminal_numbers`・
   * `jumpers`・`pin_groups`の段記号も追従させる。段を減らして消える段に結線・ジャンパ・
   * ピングループ・付属品の指定が残っていれば、図面を変えずにエラーになる。
   */
  | { type: "set_strip_terminals"; id: string; terminals: { key: string; number: string }[] }
  | { type: "set_strip_jumpers"; id: string; jumpers: StripJumper[] }
  | { type: "set_strip_accessories"; id: string; accessories: StripAccessory[] }
  | { type: "set_strip_sides"; id: string; sides: StripSides }
  | { type: "split_strip_symbol"; sheet_id: string; entity_id: string; poles: string; to_sheet_id: string; at: Point }
  | { type: "set_cable_cores"; cable: string; cores: CoreDef[] }
  | {
      type: "set_terminal_levels";
      sheet_id: string;
      entity_id: string;
      levels: number;
    }
  /**
   * 端子台1台に予備端子を挿入する (spec §1.1「予備端子の挿入」)。物理的にはシンボルの
   * 末尾に`count`極を足す (多段なら1極につき段数ぶんの端子)。番号だけが`after`
   * (表示ラベル。省略/nullなら末尾) の直後に挿入されたように振られる。位置は
   * **チャートに出る順**で数えるので、挿入済みの端子台へもう1つ挿入しても見た目どおりの
   * 位置に入る。既存の極は座標を保つので結線は外れない。`count`が0以下、極数の上限を
   * 超える、`entity_id`が端子台でない、`after`が今の端子番号のどれとも一致しない、
   * 番号を決められない、または番号が重複するとエラーになる。
   */
  | {
      type: "insert_spare_terminals";
      sheet_id: string;
      entity_id: string;
      after?: string | null;
      count: number;
      /**
       * 番号の扱い。`true`(省略時)=詰める (`after`より後ろの端子の番号を繰り下げて
       * 番号を連続させる)、`false`=空ける (既存の番号は変えず、予備が空き番号を取る。
       * 空きが無ければエラー)。
       */
      renumber_following?: boolean;
    }
  /**
   * プロジェクト名・番号と、全シート共通の表題欄の供給元となる項目の一括設定 (G16)。
   * 各欄は省略(undefined)すれば変更しない。`name`/`no`はプロジェクト単位、
   * `company`/`drawing_no`/`title`は**全シートの表題欄**へ同じ値を書く(undo一発)。
   * `no`だけは3状態で、`null`を送ると番号を**未設定へ戻す**(空文字にはしない)。
   */
  | {
      type: "set_project_meta";
      name?: string;
      no?: string | null;
      company?: string | null;
      drawing_no?: string | null;
      title?: string | null;
    };

export type PatchOp =
  | { op: "project_replaced"; project: Project }
  | { op: "sheet_added"; index: number; sheet: Sheet }
  | { op: "sheet_removed"; sheet_id: string }
  | { op: "sheet_moved"; sheet_id: string; index: number }
  | { op: "sheet_meta_updated"; sheet: Sheet }
  | { op: "entity_upserted"; sheet_id: string; entity: Entity }
  | { op: "entity_removed"; sheet_id: string; id: string }
  | { op: "wire_number_upserted"; number: WireNumberEntry }
  | { op: "wire_number_removed"; id: string }
  | { op: "wire_numbering_changed"; rule: NumberingRule }
  | { op: "wire_parts_replaced"; wire_parts: WirePart[] }
  | { op: "plc_assignments_replaced"; assignments: PlcAssignment[] }
  | { op: "frame_template_changed"; frame_template: string | null }
  | { op: "text_font_changed"; text_font: TextFont | null }
  | { op: "plc_sheet_options_changed"; options: PlcSheetOptions | null }
  | { op: "sim_cases_replaced"; cases: SimCase[] }
  /** プロジェクト名・番号が変わった (G16)。表題欄側は各シートの`sheet_meta_updated`で届く。 */
  | { op: "project_meta_changed"; name: string; no: string | null }
  | { op: "mech_links_replaced"; mech_links: MechLink[] }
  | { op: "connection_data_replaced"; entries: ConnectionDataEntry[] }
  | { op: "termination_rules_replaced"; rules: TerminationRule[] }
  | { op: "net_sequences_replaced"; sequences: NetSequence[] }
  | { op: "device_upserted"; device: Device }
  | { op: "tag_settings_changed"; tag_style: "plain" | "aspects"; prefix_set: "standard" | "japanese" }
  | { op: "device_removed"; id: string }
  | { op: "electrical_settings_changed"; settings: ElectricalSettings };

/** 接続の端の端子。 */
export interface EndRef {
  entity: string;
  pin: string;
  side?: number;
  contact?: string;
}

export interface ConnectionKey {
  a: EndRef;
  b: EndRef;
}

export type EndKind = "none" | "ferrule" | "twin_ferrule" | "ring" | "fork" | "pin" | "other";

export interface EndTreatment {
  kind: EndKind;
  part_no?: string;
  strip_mm?: number;
}

export interface ConnectionData {
  length_m?: number;
  length_source?: LengthSource;
  a_end?: EndTreatment;
  b_end?: EndTreatment;
  note?: string;
  /** 接続ごとの線番のid。 */
  number?: string;
}

export interface ConnectionDataEntry {
  key: ConnectionKey;
  data: ConnectionData;
}

export interface ConnectionDataChange {
  key: ConnectionKey;
  data: ConnectionData | null;
}

export interface TerminationRule {
  sq_min?: number;
  sq_max?: number;
  terminal_kind?: string;
  treatment: EndTreatment;
}

export interface ProposedEnd {
  treatment: EndTreatment;
  source: "stored" | "rule";
}

/** 接続1件 (Rustの`ConnectionInfo`)。 */
export interface ConnectionInfo {
  key: ConnectionKey;
  from: string;
  to: string;
  from_reference: string;
  to_reference: string;
  /** 鍵の`a`がTo側。 */
  swapped: boolean;
  net: number;
  net_name: string;
  numbers: string[];
  conductor: "wire" | "core" | "jumper" | "direct" | "internal";
  colors: string[];
  sqs: number[];
  cores: string[];
  length_m: number | null;
  length_source: "manual" | "freecad" | "cable" | null;
  from_end: ProposedEnd | null;
  to_end: ProposedEnd | null;
  data: ConnectionData;
  wires: [string, string][];
  sheet_id: string | null;
}

/** ネット1つの接続順の指定。 */
export interface NetSequence {
  ends: EndRef[];
}

export type OrderProblemKind = "added" | "removed" | "changed" | "capacity" | "core" | "stacked" | "length" | "mixed";

export interface OrderProblem {
  kind: OrderProblemKind;
  terminals: string[];
}

export interface NetOrderRequest {
  sheet_id: string;
  wire_id?: string;
  /** 配線の代わりに、検証結果 conn.sequence_stale の entity_ids。 */
  terminals?: string[];
  order?: EndRef[] | null;
  reset?: boolean;
}

export interface NetOrderTerminal {
  end: EndRef;
  text: string;
  part: string;
  part_ja: string;
  sheet: number;
  zone: string;
  added: boolean;
}

/** 接続順の画面の内容 (Rustの`NetOrderView`)。 */
export interface NetOrderView {
  net_name: string;
  numbers: string[];
  terminals: NetOrderTerminal[];
  custom: boolean;
  stored: boolean;
  stale: OrderProblem | null;
  confirmable: boolean;
  error: OrderProblem | null;
  connections: ConnectionInfo[];
  changed: number;
  lost: number;
}

export interface OrphanInfo {
  key: ConnectionKey;
  from: string;
  to: string;
  data: ConnectionData;
}

export interface ConnectionListing {
  connections: ConnectionInfo[];
  orphans: OrphanInfo[];
  /** 図面に書く長さが、配線の`length_m`と違う配線。 */
  printed_lengths: PrintedLength[];
}

/** 配線1本の、図面に書く長さ。nullなら書かない (同じ接続のほかの配線に書く)。 */
export interface PrintedLength {
  sheet_id: string;
  wire_id: string;
  length_m: number | null;
}

/** 電気の設定 (プロジェクトごと)。 */
export interface ElectricalSettings {
  ampacity_table: string;
  reduction_factor: number;
  voltage_drop_percent: number;
  default_source_voltage: number;
}

/** 電気の設定の画面が表示する値 (Rust側 electrical::ElectricalReference)。 */
export interface ElectricalReference {
  ampacity: { sq: number; amps: number }[];
  defaults: ElectricalSettings;
}

export type PotentialKind = "dc" | "ac" | "pe" | "signal" | "unknown";
export type Pole = "plus" | "minus" | "l" | "l1" | "l2" | "l3" | "n";

/** ネットラベルや電源の印に入力する電位 (Rust側 potential::PotentialDef)。 */
export interface PotentialDef {
  kind: PotentialKind;
  nominal_v?: number;
  pole?: Pole;
}

export interface EntityRef {
  sheet_id: string;
  entity_id: string;
}

/** 食い違っているネットの、指定か電源の端子の1つ (Rust側 potential::PotentialFact)。 */
export interface PotentialFact {
  kind: PotentialKind;
  pole: Pole | null;
  nominal_v: number | null;
  entered: boolean;
  source: "net_label" | "mark" | "earth_mark" | "pin";
  name: string;
  pin: string;
  sheet_id: string;
  sheet_name: string;
  zone: string;
  entity_id: string;
}

/** ネット1つの電位 (Rust側 potential::PotentialRow)。 */
export interface PotentialRow {
  name: string;
  sheets: string[];
  kind: PotentialKind;
  pole: Pole | null;
  nominal_v: number | null;
  system: "dc" | "ac1" | "ac3" | null;
  supplies: string[];
  origin: "entered" | "supply" | "followed" | "unknown";
  labels: EntityRef[];
  conflicted?: boolean;
  sheet_ids: string[];
  /** シートのid → このネットの配線のid。 */
  wires: Record<string, string[]>;
  targets: EntityRef[];
  unnamed: boolean;
  first_pin: string | null;
  facts: PotentialFact[];
}

export interface PotentialList {
  nets: PotentialRow[];
}

/** 型付きの定格の値 (Rust側 electrical::RatingValue)。 */
export type RatingValue = number | string;

/** 電気特性の1項目の表示内容 (Rust側 electrical::FieldView)。 */
export interface ElectricalField {
  field: string;
  control: "number" | "choice" | "text";
  options?: string[];
  text: string;
  source: "part" | "input" | "unset" | "default";
  part_text?: string;
  old_text?: string;
  error?: "format" | "unit" | "range";
  detail: boolean;
  mixed: boolean;
}

export interface ElectricalView {
  role: "coil" | "protective" | "source" | "converter" | "transformer" | "load" | "passive" | "contact";
  devices: string[];
  fields: ElectricalField[];
}

export type NoteKind = "needs_check" | "changed";

export interface Conversion {
  /** `Patch.notes`の各行の種類 (同じ順)。 */
  note_kinds: NoteKind[];
  /** 最初の保存で古いファイルを残す名前 (写しを作らないときは無い)。 */
  kept_copy?: string;
}

export interface Patch {
  revision: number;
  ops: PatchOp[];
  /** 古い形式のファイルを開いたときの、変換の知らせ。 */
  notes?: string[];
  /** 古い形式のファイルを変換して開いたときの内訳。 */
  conversion?: Conversion;
  /** 線番の採番が変えた既存の線番と、選んだシートのほかに番号を書いたシートの名前。 */
  renumbered?: { changed: { old: string; new: string }[]; other_sheets: string[] };
}

export interface ProjectSnapshot {
  revision: number;
  project: Project;
  can_undo: boolean;
  can_redo: boolean;
}

/** 履歴の状態 (Rustの`HistoryState`)。 */
export interface HistoryState {
  revision: number;
  can_undo: boolean;
  can_redo: boolean;
}

/** ピンの接続方向 (シンボルの外側へ電線が出る向き。回転0度基準)。 */
export type PinDir = "up" | "down" | "left" | "right";

export interface PinDef {
  number: string;
  name: string;
  at: Point;
  dir?: PinDir;
  /** ポートの接点 (この1本のピンが運ぶ導体の名前)。普通のピンには無い。 */
  contacts?: string[];
}

/** 属性テキストの流し込み位置 (参照記号・型番・説明・定格)。 */
export interface TextSlot {
  key: string;
  at: Point;
  height: number;
}

export type Primitive =
  | { type: "line"; pts: Point[] }
  | { type: "circle"; center: Point; r: number; filled: boolean }
  | { type: "arc"; center: Point; r: number; start_deg: number; end_deg: number }
  | { type: "rect"; p1: Point; p2: Point; filled: boolean }
  | { type: "text"; at: Point; text: string; height: number; bold?: boolean };

export interface SymbolDef {
  id: string;
  name: string;
  name_ja: string;
  category: string;
  ref_prefix: string;
  /** 検索語 (英語+日本語+略称)。名称に無い呼び方でも部品挿入ダイアログで探せる。 */
  keywords?: string[];
  primitives: Primitive[];
  pins: PinDef[];
  text_slots?: TextSlot[];
  /** 接続点を2.5mmグリッドに縛らない (ユーザーシンボルだけの指定)。省略時はグリッド上に限る。 */
  free_pins?: boolean;
  /** このシンボルが載るネットの名前 (接地の印など)。置いたシンボルのピンが、その名前のネットラベルと同じ働きをする。 */
  net?: string;
  /** ネット名を置いた部品の値から取る (電源の印)。同じ値の印どうし・同名のネットラベルと1つのネットになる。値が空なら名前なし (検証が警告)。`net` とは同時に使えない。 */
  net_from_value?: boolean;
  /** 貫通: 同じ番号のピンどうしが1つの節点 (配線の途中のコネクタ接点)。参照記号を共有でき、部品表は同じ参照記号を1つと数える。同じ番号のピンが2つ以上要る。 */
  through?: boolean;
  /** シミュレーションでの役割と、役割が使うピン番号。値は置いた部品の属性 (voltage / current_a / rating_a / v_out / eta / i_limit_a / v_in_min など)。 */
  sim?: SymbolSimSpec;
}

/** シンボルのシミュレーションの役割。source / load は [+, −]、converter は [入力+, 入力−, 出力+, 出力−]、fuse / conductor は導通するピン (省略時は極の規則: 1..2n の番号は 1-2・3-4…、それ以外は全ピン)。 */
export interface SymbolSimSpec {
  role: "source" | "load" | "fuse" | "conductor" | "converter" | "none";
  pins?: string[];
}

/** ユーザーシンボルの分類 (部品挿入ダイアログの「ユーザー」グループ)。 */
export const USER_SYMBOL_CATEGORY = "user";

/** 保存できない理由1件 (madake-coreの`SymbolError`)。`code`は`symbol.pin_off_grid`等。 */
export interface SymbolError {
  code: string;
  message: string;
}

/** 読み込めなかったユーザーシンボル1件 (壊れたJSON・検証に落ちた・id重複)。 */
export interface SymbolIssue {
  path: string;
  message: string;
}

/**
 * ユーザーシンボルの一覧と、読み込めなかったファイルの理由 (madake-coreの`SymbolLibrary`)。
 *
 * ライブラリは**ファイルのドメイン**でCommandエンジンの外にあり、保存・削除は
 * undo履歴に乗らない。図面はシンボル定義のスナップショットを持たず`symbol_id`で
 * 参照するだけなので、定義を保存し直すとすでに置いてある部品も描き直される。
 */
export interface SymbolLibrary {
  symbols: SymbolDef[];
  issues: SymbolIssue[];
  /** ユーザーシンボルの置き場 (`~/MadakeCAD/symbols`)。 */
  user_dir?: string | null;
}

/** 部品DB (グローバル共有マスタ) の1部品。 */
export interface Part {
  part_no: string;
  maker: string;
  name: string;
  category: string;
  symbol_id: string;
  rated_voltage: string;
  rated_current_a: number | null;
  /** 型付きの定格 (項目名 → 値)。 */
  ratings?: Record<string, RatingValue>;
  purchase_url: string;
  datasheet_url: string;
  price: number | null;
  currency: string;
  note: string;
  model_3d: string;
  mounting: string;
  /** ケーブル部品の芯の表 (部品DB v11)。 */
  cable_cores?: CoreDef[];
  /** 接点構成 (リレー・コンタクタの実装数。例 "2NO+2NC")。配置時にattrsへ写る。 */
  contact_config?: string;
  /** 端子の定義JSON (リレー・電磁接触器、部品DB v8)。配置時にattrs.function_templateへ写る。 */
  functions?: string;
  /** PLC I/Oモジュールの定義JSON (空欄ならPLCモジュールではない)。 */
  plc_module?: string;
  /**
   * 端子台・端子台付属品の種別 (部品DB v7)。端子台なら feed_through / multi_level / fuse /
   * disconnect、付属品なら end_bracket / partition / end_plate。それ以外の部品は空。
   */
  terminal_kind?: string;
  /** 端子1つに接続できる電線の本数と最大の線径 (部品DB v10)。配置時にattrsへ写る。 */
  terminal_max_wires?: number | null;
  terminal_max_sq?: number | null;
}

/** KiCadインポートの結果要約。 */
export interface KicadImportResult {
  patch: Patch;
  report: {
    symbols: number;
    wires: number;
    junctions: number;
    labels: number;
    texts: number;
    skipped: string[];
    warnings: string[];
    /**
     * DXFで配線レイヤを1つも決められなかったときの、線分があるレイヤ名。
     * 「このレイヤで読み直す」の選択肢になる (空なら配線レイヤが決まっている)。
     */
    layers?: string[];
  };
}

/**
 * 書き出し結果の内訳 (DXF / KiCad)。`counts`は種別 (`Entity["kind"]`) → 件数、
 * `skipped`は出せなかった種別と理由。書き出しを黙らせないための報告。
 */
export interface ExportReport {
  counts: Record<string, number>;
  skipped: string[];
}

/** 電気の計算の状態。not_run の cause は、計算しなかった理由の分類。 */
export type SolveStatus =
  | { state: "solved" }
  | { state: "failed"; reason: string; cause?: "deck" | "solver" }
  | { state: "not_run"; reason: string; cause?: "no_source" | "no_solver" | "not_applicable" };

/** 図面検証の結果と、電気の計算の状態・前提。 */
export interface VerifyReport {
  /** 計算したときの図面のrevision (古い版のアプリ本体は返さない)。 */
  revision?: number;
  diagnostics: Diagnostic[];
  solve: SolveStatus;
  assumptions: string[];
  /** 検査の項目数 (古い版のアプリ本体は返さない)。 */
  checks?: CheckCounts;
  /** 一部の回路だけを近似計算で判定したか。 */
  partial?: boolean;
}

/** 検証で行った検査の項目数。 */
export interface CheckCounts {
  drawing: number;
  electrical: number;
}

/** DC動作点シミュレーションの結果。 */
export interface SimOpResult {
  /** 計算したときの図面のrevision (古い版のアプリ本体は返さない)。 */
  revision?: number;
  voltage: number;
  /** 電源につながらず、計算していないネットの電圧は null。 */
  nets: { name: string; volts_min: number | null; volts_max: number | null; wire_ids: string[] }[];
  /** 計算していない部品の電流と電力は null。 */
  components: { reference: string; entity_id: string; amps: number | null; watts: number | null }[];
  warnings: string[];
  /** 計算の状態。結果が返るときは常に solved (失敗は呼び出しの失敗になる)。 */
  status?: SolveStatus;
  /** 計算の前提 (利用者に見せる文)。 */
  assumptions?: string[];
  /** 最終結果で操作した状態の部品の参照記号すべて。 */
  operated?: string[];
  /** operated のうち、コイルが励磁されて動作したもの。 */
  auto_operated?: string[];
  /** 交流の計算の要約。交流の電源がない図面では返らない。 */
  ac?: { with_dc: boolean; parts: { entity_id: string; reference: string; symbol_id: string; amps: number | null; volts: number | null; drop_percent: number | null }[] };
  /** 定格超過 (重い順)。code は sim.fuse_rating / sim.pin_rating / sim.source_overload / sim.converter_overload / sim.load_voltage / sim.wire_ampacity / sim.wire_unchecked。 */
  findings?: SimFinding[];
  /** 電線・部品ごとの負荷 (電線が先)。 */
  loads?: EntityLoad[];
  /** 電源・変換器・ヒューズ・負荷などの部品ごとの電圧・電流・定格 (古い版のアプリ本体は返さない)。 */
  devices?: SimDevice[];
  /** 計算していない負荷と変換器 (参照記号順)。 */
  not_calculated?: NotCalculated[];
  /** 接点の状態が安定しなかったときの、解いた回数と機器。 */
  unstable?: { passes: number; devices: { reference: string; entity_id: string }[] };
}

export type SkipReason = "no_current" | "no_power_factor" | "not_fed" | "unreadable_supply" | "alternating" | "open_contact" | "other";

/** 計算していない部品1つと理由。supply は値を読み取れない電源の参照記号、message は補足の文。 */
export interface NotCalculated {
  entity_id: string;
  reference: string;
  symbol_id: string;
  reason: SkipReason;
  supply: string | null;
  message: string | null;
}

export type DropReason =
  | "no_length"
  | "no_size"
  | "no_current"
  | "no_supply"
  | "not_energized"
  | "unreadable_supply"
  | "partial_current"
  | "shared_neutral"
  | "unbalanced"
  | "transformer_capacity";

/** 電源から負荷までの経路の1区間。 */
export interface DropSection {
  from: string;
  to: string;
  color: string;
  sq: number;
  length_m: number | null;
  drop: number;
  wire_ids: string[];
}

/** 負荷1つの電圧降下。判定していなければ値は null で reason がある。sections は求めた負荷だけ。 */
export interface LoadDrop {
  entity_id: string;
  reference: string;
  supply_volts: number | null;
  load_volts: number | null;
  drop: number | null;
  percent: number | null;
  over: boolean;
  three_phase: boolean;
  /** 回路計算ができず、近似計算で求めた値。 */
  approximate?: boolean;
  reason: DropReason | null;
  sections?: DropSection[];
}

export interface VoltageDrops {
  /** 計算したときの図面の番号。 */
  revision?: number;
  limit_percent: number;
  loads: LoadDrop[];
}

/** シミュレーションの部品1つの結果。unjudged は定格を判定していない理由。 */
export interface SimDevice {
  entity_id: string;
  reference: string;
  symbol_id: string;
  volts: number | null;
  amps: number | null;
  rating: number | null;
  rating_unit: "A" | "V" | null;
  unjudged: "no_current" | "no_rating" | "not_in_circuit" | "open" | null;
}

/** シミュレーションの定格超過1件。value は測った値、limit は比べた限度 (A または V)。 */
export interface SimFinding {
  code: string;
  severity: "error" | "warning" | "info";
  reference: string;
  entity_ids: string[];
  value: number;
  limit: number;
  message: string;
}

/** 電線・部品1つの電流・電圧・限度 (図面に重ねる表示とプローブ)。volts は電線なら [始点, 終点]、部品ならピンの順。 */
export interface EntityLoad {
  entity_id: string;
  kind: "wire" | "component";
  /** 電源につながらず、計算していないものは null。 */
  amps: number | null;
  /** 計算していない所は null。 */
  volts: (number | null)[];
  limit: number | null;
  limit_kind: "wire_ampacity" | "fuse_rating" | "pin_rating" | "source_max" | "converter_out" | null;
  ratio: number | null;
}

/** 短絡の場所: 電線 (始点) か部品のピン。 */
export type FaultTarget = { wire_id: string } | { entity_id: string; pin: string };

/** 計算ケースの故障: 接地への短絡か電線の断線。 */
export type SimFault = { kind: "short"; target: FaultTarget } | { kind: "open"; wire_id: string };

/** シミュレーションの計算ケース (名前付きの条件の組)。 */
export interface SimCase {
  id: string;
  name: string;
  open_switches: string[];
  /** 操作した状態にする部品の参照記号 (古いプロジェクトには無い)。 */
  operated?: string[];
  overrides: Record<string, Record<string, string>>;
  faults: SimFault[];
}

/** シミュレーションの条件 (開路以外)。overrides は 参照記号 → {属性: 値}、shorts は接地へ短絡させるネット名。 */
export interface SimExtraOptions {
  overrides?: Record<string, Record<string, string>>;
  shorts?: string[];
  /** 操作した状態にする部品の参照記号。 */
  operated?: string[];
  /** 計算ケースの id。そのケースの条件を足して計算する。 */
  caseId?: string;
}

export interface Diagnostic {
  severity: "error" | "warning" | "info";
  code: string;
  message: string;
  sheet_id: string;
  entity_ids: string[];
}

export interface NetPin {
  reference: string;
  entity_id: string;
  pin: string;
  /** このネットで運ぶポートの接点 (例 "VBUS")。 */
  contact?: string | null;
}

export interface Net {
  /** 表示名。優先順は ネットラベル > 線番 > 自動名 (N001…)。 */
  name: string;
  pins: NetPin[];
  wire_ids: string[];
  /** ネットラベル由来の名前(手動指定)。 */
  label?: string | null;
  /** 線番。ネット内の全Wireで同値。 */
  wire_no?: string | null;
  /** このネットを通る区間ケーブルの芯 (v17)。 */
  cable_cores?: NetCableCore[];
  /** ポートから分けたネットなら、その接点 (v18)。 */
  contact?: string | null;
  /** 分けたネットがシートを跨いで呼ばれる名前 ("USB_MIC.VBUS")。 */
  contact_labels?: string[];
}

/** ネットを通る区間ケーブルの芯1本 (madake-coreの`NetCableCore`)。 */
export interface NetCableCore {
  cable_id: string;
  reference: string;
  core: string;
}

/** 端子台チャートの1行 = 端子1個 (madake-coreの`TerminalRow`)。 */
export interface TerminalRow {
  /** 端子番号 (例 "1"。多段端子台では段記号付きで "1a" のようになる)。 */
  terminal: string;
  /** 段記号 (例 "a")。多段端子台 (G6) の端子だけが持ち、単段の端子台では空文字。 */
  level: string;
  /** 内部側 (盤内) の接続先 "参照記号:ピン番号"。 */
  internal: string;
  /** 外部側 (盤外) の接続先。 */
  external: string;
  wire_no: string;
  /** 電線の仕様 (線色・sq・品番)。 */
  wire: string;
  internal_wire: string;
  external_wire: string;
  internal_harness: string;
  external_harness: string;
  /** この端子に掛かっているジャンパ (例 "1-2")。 */
  jumper: string;
  /** 予備端子 (内部側・外部側とも未結線)。 */
  spare: boolean;
  /** 内外を入れ替えた端子 (`attrs["swapped"]`)。`internal`/`external`は入れ替え後の値。 */
  swapped?: boolean;
  /** 端子の鍵 (採番し直しても変わらない)。 */
  key?: string;
  /** この端子を描くシンボルとそのシート。 */
  entity_id?: string;
  sheet_id?: string;
}

/** 読み取れなかったジャンパ指定1件。 */
export interface JumperIssue {
  text: string;
  code: string;
  message: string;
}

/**
 * 端子台チャートの並べ替え順 (madake-coreの`RowOrder`)。`attrs["row_order"]`の値と同じ表記。
 * 未設定・未知語は`"number"`に落ちる。
 */
export type RowOrder = "number" | "alnum" | "page" | "cable" | "jumper";

/** 端子台1つのチャート (madake-coreの`TerminalChart`)。 */
export interface TerminalChart {
  entity_id: string;
  /** 端子台のデバイス (参照記号の無い端子台には無い)。 */
  device?: string;
  /** この端子台を描くシンボルの数。 */
  symbols?: number;
  reference: string;
  value: string;
  sheet_name: string;
  /** 端子数 (`rows`の行数)。多段端子台では極数×段数。極数は`TerminalBlockInfo.poles`を見ること。 */
  terminal_count: number;
  rows: TerminalRow[];
  /** 正規化済みのジャンパ (並び順で先に来る端子番号が先)。多段端子台では段記号付き ("1a")。 */
  jumpers: [string, string][];
  jumper_issues: JumperIssue[];
  /**
   * この並びを作った並べ替え順 (`attrs["row_order"]`を解析した結果)。`rows`はすでにこの順に
   * 並んでいるので、CSV・図枠付き図面シート・端子接続図もここを並べ替え直したりしない。
   */
  row_order: RowOrder;
  /** 付属品 (`attrs["accessories"]`)。書いた順。`before`がnullなら末尾。 */
  accessories?: Accessory[];
  /** 読めなかった付属品の項 (端子台チェックがWarningにする)。 */
  accessory_issues?: AccessoryIssue[];
  /** `attrs["swapped"]`が指しているが端子台に無い端子番号 (端子台チェックがWarningにする)。 */
  swap_unknown?: string[];
}

/** 端子台付属品の種別 (M4 §1.1 の3種)。 */
export type AccessoryKind = "end_bracket" | "partition" | "end_plate";

/** 端子台の付属品1個。 */
export interface Accessory {
  /** この端子の直前に入る (表示ラベル)。nullは末尾。 */
  before: string | null;
  kind: AccessoryKind;
  /** 型番 (空なら部品表に載せない)。 */
  part_no: string;
}

/** 読めなかった付属品の項。 */
export interface AccessoryIssue {
  text: string;
  message: string;
}

/** 端子台1つの概要 (エディタの切替ドロップダウン・帳票の対象選択)。 */
export interface TerminalBlockInfo {
  entity_id: string;
  sheet_id: string;
  sheet_name: string;
  reference: string;
  value: string;
  terminal_count: number;
  /** 極数 (多段端子台でも段数は掛けない)。 */
  poles: number;
  /** 段数 (単段は1、多段端子台は2以上)。 */
  levels: number;
  /** ジャンパ指定の生の値 (`attrs["jumpers"]`)。 */
  jumpers: string;
}

/** 検索の対象種別 (madake-coreの`SearchKind`)。 */
export type SearchKind = "reference" | "value" | "net" | "wire_no" | "text";

/** デバイス (参照記号1つ) の種別。 */
export type DeviceKind = "relay" | "terminal_block" | "other";

/** デバイスを構成する機能1つの種別。 */
export type DeviceFunctionKind =
  | "coil"
  | "contact_no"
  | "contact_nc"
  | "contact_co"
  | "terminal"
  | "body";

/** 検索で見つかった1件 (madake-coreの`SearchHit`)。 */
export interface SearchHit {
  kind: SearchKind;
  /** マッチした文字列そのもの (結果パネルの先頭列)。 */
  text: string;
  /** 補足 (型番のヒットなら参照記号、参照記号のヒットなら型番)。 */
  detail: string;
  /** シンボルのヒットのとき、そのシンボルがデバイスで果たす機能。 */
  function: DeviceFunctionKind | null;
  /** 機能の端子の呼び名 (例 "13-14")。 */
  terminals: string;
  sheet_id: string;
  /** 1始まりのシート表示順。 */
  sheet_no: number;
  sheet_name: string;
  /** ゾーンアドレス (例 "B3")。 */
  zone: string;
  /** クリックしたときに選択+ズームするエンティティ。 */
  entity_id: string;
}

/** デバイスの機能1つ (コイル・接点・端子群・本体) と、その図面上の所在。 */
export interface DeviceFunction {
  kind: DeviceFunctionKind;
  /** 端子の呼び名 (コイル "A1-A2" / 接点 "13-14" / 端子台 "1-8" / 本体は空)。 */
  terminals: string;
  entity_id: string;
  sheet_id: string;
  sheet_no: number;
  sheet_name: string;
  zone: string;
}

/** 参照記号1つ分のデバイス (デバイスナビゲータのツリーの1ノード)。 */
export interface DeviceNode {
  reference: string;
  kind: DeviceKind;
  /** 型番・値。 */
  value: string;
  symbol_id: string;
  symbol_name: string;
  symbol_name_ja: string;
  /** 端子台の極数 (端子台以外は0)。多段端子台でも段数は掛けない。 */
  poles: number;
  /** 端子台の段数 (単段は1、多段端子台は2以上。端子台以外は0)。 */
  levels: number;
  functions: DeviceFunction[];
  /**
   * まだ図面に描いていない機能 (予約接点)。リレーの接点構成にあって接点シンボルが置かれて
   * いない接点。並びと端子の呼び名は接点マップの未使用行と同じ。古いバックエンドでは欠ける。
   */
  unplaced?: UnplacedFunction[];
}

/** 未配置の機能1つ (デバイスナビゲータの「未配置」行)。 */
export interface UnplacedFunction {
  role: "contact_no" | "contact_nc" | "contact_co";
  /** 端子の呼び名 (例 "33-34")。 */
  terminals: string;
  /** 置くときのシンボル。 */
  symbol_id: string;
}

/**
 * 開始テンプレート1件 (madake-coreの`Template`)。
 *
 * `commands`のUUIDはプレースホルダで、適用時にRust側が差し替える
 * (nil UUID=適用先シート、それ以外=新しいid)。ダイアログのプレビューはこの
 * コマンド列をそのまま描く。
 */
export interface Template {
  id: string;
  /** 英語名 (UI言語=enで表示)。 */
  name: string;
  name_ja: string;
  description: string;
  description_ja: string;
  commands: Command[];
  /** 同梱テンプレートならtrue、ユーザーの`~/MadakeCAD/templates`由来ならfalse。 */
  builtin: boolean;
}

/** 読み込めなかったテンプレートファイル1件。 */
export interface TemplateIssue {
  path: string;
  message: string;
}

/** テンプレート一覧と、読み込めなかったファイルの理由。 */
export interface TemplateList {
  templates: Template[];
  issues: TemplateIssue[];
  /** ユーザーテンプレートの置き場 (「ここへJSONを置けば並ぶ」の案内に使う)。 */
  user_dir?: string | null;
}

// 図枠テンプレート (プロットフレーム、M4 §9) の型はレイアウト計算と同居させている
// (型のみの参照なので実行時の循環は生じない)。
import type { FrameTemplate } from "./canvas/frameTemplate";
export type { FrameTemplate };

/** アプリ内アップデートの扱い (src-tauri/src/updates.rs の`UpdateSupport`+ブラウザ検証モード)。 */
export type UpdateSupport = "supported" | "manual" | "dev" | "unsupported";

/** 図枠テンプレート一覧と、読み込めなかったファイルの理由 (madake-coreの`FrameTemplateList`)。 */
export interface FrameTemplateList {
  templates: FrameTemplate[];
  issues: TemplateIssue[];
  /** ユーザー図枠の置き場 (`~/MadakeCAD/templates/frames`)。 */
  user_dir?: string | null;
}

/**
 * 回路マクロ1件 (madake-coreの`Macro`)。
 *
 * テンプレートと同じ「Command列のJSON」に、挿入時にカーソルへ来る`base_point`と
 * 代替形の`variants`を足したもの。座標は`base_point`からの**相対**で入っている。
 */
export interface Macro {
  id: string;
  name: string;
  name_ja: string;
  description: string;
  description_ja: string;
  /** 挿入ダイアログの左ツリーで束ねる分類 (空=分類なし)。 */
  category: string;
  base_point: Point;
  /** 既定バリアント("A")のCommand列。 */
  commands: Command[];
  variants: MacroVariant[];
  /** 可変値のスロット (定格・型番など。値セットが値を入れる先)。 */
  placeholders: MacroPlaceholder[];
  /** 値セット (挿入時に選ぶと関連する欄が一括設定される)。 */
  value_sets: MacroValueSet[];
}

/**
 * マクロのプレースホルダ1件 = 「この回路のこの値は現場で決める」というスロット。
 * `key`が値セットとの合言葉で、`targets`がその値の行き先。
 */
export interface MacroPlaceholder {
  /** 値セットから参照される名前 (例: "rating")。 */
  key: string;
  label: string;
  label_ja: string;
  targets: PlaceholderTarget[];
}

/** プレースホルダの値の行き先1つ (どのシンボルのどの欄へ書くか)。 */
export interface PlaceholderTarget {
  /** マクロ内のエンティティid (挿入時に新しいidへ振り直される)。 */
  entity: string;
  /** `"value"` (型番・値) または `"attrs.<名前>"`。 */
  field: string;
}

/** 値セット1件 = プレースホルダの値の組 (例: 「1.5kW」を選ぶと決まる値ぜんぶ)。 */
export interface MacroValueSet {
  /** 挿入時に指定するid (例: "1_5_kw")。 */
  id: string;
  label: string;
  label_ja: string;
  /** プレースホルダの`key` → 値。 */
  values: Record<string, string>;
}

/** マクロの代替バリアント1件 (EPLANのマクロバリアントA〜Hに相当)。 */
export interface MacroVariant {
  /** バリアントキー (例 "B")。 */
  key: string;
  name: string;
  name_ja: string;
  commands: Command[];
}

/** マクロ保存時に付ける情報 (idを空にすると名前から自動生成される)。 */
export interface MacroMeta {
  id?: string;
  name: string;
  name_ja?: string;
  description?: string;
  description_ja?: string;
  category?: string;
  /** 可変値のスロット (指定しなければプレースホルダ無しのマクロになる)。 */
  placeholders?: MacroPlaceholder[];
  /** 値セット (指定しなければ値セット無しのマクロになる)。 */
  value_sets?: MacroValueSet[];
  /** 既存のマクロ (`id`) へ足すバリアントのキー (A〜Z)。登録済みなら置き換える。 */
  variant?: string;
}

/** 読み込めなかったマクロファイル1件 (形はテンプレートと同じ)。 */
export type MacroIssue = TemplateIssue;

/** マクロ一覧と、読み込めなかったファイルの理由。 */
export interface MacroList {
  macros: Macro[];
  issues: MacroIssue[];
  /** ユーザーマクロの置き場 (`~/MadakeCAD/macros`)。 */
  user_dir?: string | null;
}

/** PLCモジュールの入出力の種別。 */
export type PlcIoKind = "DI" | "DO";
/** PLCのアドレス体系 (三菱=8進 / Siemens=バイト.ビット / AB=ワード/ビット)。 */
export type PlcAddressStyle = "mitsubishi" | "siemens" | "ab";

/** PLCモジュール1機種の定義 (部品DBの`plc_module`列と同じ形)。 */
export interface PlcModuleSpec {
  points: number;
  kind: PlcIoKind;
  address_prefix: string;
  address_style: PlcAddressStyle;
}

/** 図面に置かれているPLCモジュール1つの概要。 */
export interface PlcModuleInfo {
  entity_id: string;
  sheet_id: string;
  sheet_name: string;
  reference: string;
  value: string;
  points: number;
  kind: PlcIoKind;
}

/** 割付表エディタのグリッド1行 (接続先・線番は図面から読んだ読み取り専用の値)。 */
export interface PlcPoint {
  /** 1起点の点番号 (モジュールシンボルのピン番号)。 */
  point: number;
  address: string;
  signal_name: string;
  comment: string;
  target: string;
  wire_no: string;
}

/** ラダーの形式 (縦バス+横ラング / 横バス+縦ラング)。 */
export type LadderStyle = "vertical-bus" | "horizontal-bus";
/** モジュールの配置方針 (新しいページ / 収まれば同居 / 同居し必要なら分割)。 */
export type ModulePlacement = "new-ladder" | "share-if-fits" | "share-or-split";

/** I/O図面の生成設定。 */
export interface PlcSheetOptions {
  rung_spacing_mm: number;
  start_skip: number;
  ladder_style: LadderStyle;
  placement: ModulePlacement;
  /** 「同居し必要なら分割」で分ける単位 (点)。古いバックエンドでは欠ける (既定8)。 */
  split_unit?: number;
}

/** 整え指標 (Rustの`TidyMetrics`)。 */
export interface TidyMetrics {
  crossings: number;
  label_overlaps: number;
  symbol_overlaps: number;
  off_grid: number;
}

/** 整えバリアントの1案 (Rustの`VariantInfo`)。id_mapは元エンティティid→複製側id。 */
export interface VariantInfo {
  sheet_id: string;
  label: string;
  id_map: Record<string, string>;
}

/** 整えバリアントの実行情報 (Rustの`VariantRun`)。開始時に受け取り、終了時にそのまま返す。 */
export interface VariantRun {
  original_sheet_id: string;
  variants: VariantInfo[];
  /**
   * 開始時の元シートの中身の指紋 (Rustの`variants::sheet_digest`)。そのまま終了へ返す。
   * 比較中に元シートを手で編集していると合わなくなり、採用が断られる
   * (手編集を黙って案の状態へ戻さないため)。
   */
  original_digest?: string;
}

/** 帳票の種類 (Rustの`ReportKind`と同じケバブケース表記)。 */
export type ReportKind =
  | "wire-list"
  | "terminal-chart"
  | "terminal-diagram"
  | "bom"
  | "xref"
  | "plc-io"
  | "panel-placement"
  | "cable-list"
  | "panel-wiring"
  | "load-table"
  | "protection-table"
  | "harness"
  | "mark-tubes"
  | "wire-cut";
/** 帳票の出力形式 (CSV or 図枠付き図面シートのPDF)。 */
export type ReportFormat = "csv" | "pdf";

/** 図面の内訳 (Rustの`ProjectSummary`)。 */
export interface ProjectSummary {
  sheets: number;
  parts: number;
  wires: number;
}

export interface AutosaveMeta {
  id: string;
  original_path: string | null;
  project_name: string;
  /** UNIX秒。 */
  saved_at: number;
  summary: ProjectSummary;
}

/** 復元の一覧の1行 (Rustの`AutosaveEntry`)。 */
export interface AutosaveEntry {
  id: string;
  original_path: string | null;
  project_name: string;
  saved_at: number;
  summary: ProjectSummary | null;
  file_time: number | null;
  file_summary: ProjectSummary | null;
  readable: boolean;
}

export type BackupKind = "current" | "bak" | "autosave";

export interface BackupCandidate {
  kind: BackupKind;
  /** 自動保存のid (`stageAutosave`に渡す)。自動保存でなければnull。 */
  id: string | null;
  time: number;
  summary: ProjectSummary | null;
  readable: boolean;
}

/** 開いている図面のファイル状態 (Rust側の`FileState`)。 */
export interface FileState {
  /** 開いている図面のid。置き換えるたびに変わる。 */
  recovery_id: string;
  /** 保存・置き換えのたびに増える番号。 */
  serial: number;
  /** `unsaved`を調べた版番号。 */
  revision: number;
  path: string | null;
  unsaved: boolean;
}

export interface RestoreResult {
  patch: Patch;
  original_path: string | null;
}

/** 自動保存と復元の口。Tauri外では何もしない (一覧は空)。 */
interface RecoveryIpc {
  /**
   * `revision`は画面が見ている版。図面がそれと違えば、何も書かず`"stale"`を返す
   * (画面の持つ保存先が、入れ替わる前の図面のものかもしれない)。
   */
  writeAutosave(originalPath: string | null, revision: number): Promise<AutosaveMeta | "stale" | null>;
  listAutosaves(): Promise<AutosaveEntry[]>;
  discardAutosave(id: string): Promise<void>;
  listBackups(path: string): Promise<BackupCandidate[]>;
  /** 復元する内容を読んで預ける。図面はまだ変わらない。 */
  stageAutosave(id: string): Promise<void>;
  stageBackup(path: string, kind: BackupKind): Promise<void>;
  /** 預けた内容で図面を入れ替える。 */
  restoreStaged(): Promise<RestoreResult>;
}

interface Ipc extends RecoveryIpc {
  getProject(): Promise<ProjectSnapshot>;
  /** 部品挿入に並ぶ全シンボル (同梱+ユーザーの`~/MadakeCAD/symbols`。ユーザーが後ろ)。 */
  listSymbols(): Promise<SymbolDef[]>;
  /** ユーザーシンボルだけの一覧 (置き場・読めなかったファイルの理由つき)。 */
  listUserSymbols(): Promise<SymbolLibrary>;
  /**
   * ユーザーシンボルを保存する。検証に落ちたら**何も書かず**理由を全部投げる
   * (`SymbolError[]`)。undo履歴には乗らない。
   */
  saveUserSymbol(symbol: SymbolDef): Promise<{ symbol: SymbolDef; path: string }>;
  /** ユーザーシンボルを削除する。使用中は`force`なしでは消さない (undoで戻らない)。 */
  deleteUserSymbol(id: string, force: boolean): Promise<{ path: string; in_use: number }>;
  /** 既存シンボルを複製した**下書き**を返す (ファイルにはまだ書かない)。 */
  duplicateSymbol(sourceId: string): Promise<SymbolDef>;
  /** ユーザーシンボルの置き場をOSのファイラで開く (無ければ作る)。戻り値=そのパス。 */
  openSymbolsFolder(): Promise<string>;
  executeCommand(command: Command): Promise<Patch>;
  /**
   * 複数のコマンドを**1回の編集**として実行する (元に戻す1回で全体が戻る)。
   * 途中のコマンドが失敗したら何も適用されない。空の配列は何もしない。
   */
  executeBatch(commands: Command[]): Promise<Patch>;
  /** 履歴の状態 (版番号と、元に戻す・やり直しができるか)。図面は返さないので軽い。 */
  historyState(): Promise<HistoryState>;
  undo(): Promise<Patch | null>;
  redo(): Promise<Patch | null>;
  /** `document`は保存する図面のid。その図面が置き換わっていれば、何も書かずに失敗する。 */
  saveProject(path: string, document?: string): Promise<void>;
  /** 開いている図面の保存先と未保存の有無。 */
  fileState(): Promise<FileState>;
  /** ファイル状態の知らせ (`doc:file`) を受け取る。 */
  onFile(handler: (state: FileState) => void): Promise<UnlistenFn>;
  loadProject(path: string): Promise<Patch>;
  importKicad(path: string): Promise<KicadImportResult>;
  /** DXF (AutoCAD Electrical / EPLAN の中間形式) を読み込んでプロジェクトを置き換える。 */
  importDxf(path: string, wireLayers?: string[]): Promise<KicadImportResult>;
  newProject(name: string): Promise<Patch>;
  /** シートの整え指標 (交差・重なり・グリッド外)。 */
  getTidyMetrics(sheetId: string): Promise<TidyMetrics>;
  /** 整えバリアントの開始: シートを`count`枚複製する (1回の編集)。 */
  startVariants(sheetId: string, count: number): Promise<{ patch: Patch; run: VariantRun }>;
  /** 整えバリアントの終了: 採用 (chosenSheetId) または破棄 (null)。1回の編集。 */
  finishVariants(run: VariantRun, chosenSheetId: string | null): Promise<Patch>;
  /** 使える開始テンプレートの一覧 (同梱+ユーザーの`~/MadakeCAD/templates`)。 */
  listTemplates(): Promise<TemplateList>;
  /** テンプレートをシートへ適用する。1回の編集なのでundo一発で戻る。 */
  applyTemplate(templateId: string, sheetId: string): Promise<Patch>;
  /** ユーザーテンプレートの置き場をOSのファイラで開く (無ければ作る)。戻り値=そのパス。 */
  openTemplatesFolder(): Promise<string>;
  /** 使える図枠テンプレートの一覧 (同梱+ユーザーの`~/MadakeCAD/templates/frames`)。 */
  listFrameTemplates(): Promise<FrameTemplateList>;
  /** 同梱ストロークフォントの字形 (プロジェクトの書体で文字を描くのに使う)。 */
  getStrokeFont(id: string): Promise<StrokeFontData>;
  /** ユーザー図枠の置き場をOSのファイラで開く (無ければ作る)。戻り値=そのパス。 */
  openFrameTemplatesFolder(): Promise<string>;
  /**
   * 図枠エディタの保存: ユーザー図枠を`~/MadakeCAD/templates/frames/{id}.json`へ書く。
   * 検証に落ちたもの・同梱の図枠とidがぶつかるものは何も書かずに理由を投げる。undo履歴には乗らない。
   */
  saveFrameTemplate(template: FrameTemplate): Promise<{ template: FrameTemplate; path: string }>;
  /**
   * この実行環境でのアプリ内アップデートの扱い (`supported`=入れ替えまで / `manual`=知らせるだけ
   * (Linuxの.deb/.rpm) / `dev`=開発ビルドなので確認しない / `unsupported`=ブラウザ検証モード)。
   */
  updateSupport(): Promise<UpdateSupport>;
  /** 使える回路マクロの一覧 (ユーザーの`~/MadakeCAD/macros`)。 */
  listMacros(): Promise<MacroList>;
  /** 選択範囲をマクロへ組み立てるだけ (ファイルに書かない)。プレビューと⌘Cが使う。 */
  buildMacro(sheetId: string, entityIds: string[], meta: MacroMeta): Promise<Macro>;
  /** 選択範囲をマクロとしてユーザー領域へ保存する。図面は変わらない。 */
  saveMacro(
    sheetId: string,
    entityIds: string[],
    meta: MacroMeta,
  ): Promise<{ macro: Macro; path: string }>;
  /**
   * ライブラリのマクロをidで挿入する。1回の編集なのでundo一発で戻る。
   * `valueSet`を渡すと、その値セットの値がプレースホルダの行き先へ一括で入る。
   */
  applyMacro(
    macroId: string,
    variant: string | null,
    valueSet: string | null,
    sheetId: string,
    at: Point,
    rotation: number,
  ): Promise<Patch>;
  /** マクロそのものを挿入する (⌘C/Vの無名マクロ。ライブラリのidを引かない)。 */
  applyMacroInline(
    macro: Macro,
    variant: string | null,
    valueSet: string | null,
    sheetId: string,
    at: Point,
    rotation: number,
  ): Promise<Patch>;
  /** ユーザーマクロの置き場をOSのファイラで開く (無ければ作る)。戻り値=そのパス。 */
  openMacrosFolder(): Promise<string>;
  getNetlist(sheetId: string): Promise<Net[]>;
  getConnections(): Promise<ConnectionListing>;
  getNetOrder(request: NetOrderRequest): Promise<NetOrderView | null>;
  /** シートに描く線番のまとまり。 */
  getWireNumberLabels(sheetId: string): Promise<WireNumberGroup[]>;
  getWireNumberInfo(wireId: string, text: string): Promise<WireNumberInfo | null>;
  getWireNumberCounts(sheetId: string | null, wires: string[]): Promise<NumberCounts>;
  previewWireNumbering(rule: NumberingRule): Promise<NumberingPreviewRow[]>;
  /** 図面検証 (ERC+電気検証)。sheetId=nullで全シート。 */
  verify(sheetId: string | null): Promise<Diagnostic[]>;
  /** 図面検証に、電気の計算の状態と前提を添えた結果。sheetId=nullで全シート。 */
  verifyReport(sheetId: string | null): Promise<VerifyReport>;
  /** 部品DB検索 (query: 部分一致、category: 完全一致)。 */
  searchParts(query: string, category?: string): Promise<Part[]>;
  /** 部品DBの1件を型番で読む (登録が無ければnull)。 */
  getPart(partNo: string): Promise<Part | null>;
  /** 登録済みの型番の3Dモデルのパスだけを書き換える (空文字は解除)。 */
  setPartModel3d(partNo: string, path: string): Promise<void>;
  /** 端子1つに接続できる本数と線径を部品DBに保存する (nullは登録を削除)。図面は変えない。 */
  setPartTerminalCapacity(partNo: string, maxWires: number | null, maxSq: number | null): Promise<void>;
  /** 許容電流の表と、電気の設定の初期値 (値はコアの1か所にだけ持つ)。 */
  electricalReference(): Promise<ElectricalReference>;
  /** ファイルがこのコンピュータにあるか。ブラウザでは調べられないのでtrue (注意を出さない)。 */
  partModelExists(path: string): Promise<boolean>;
  /** DC動作点シミュレーション。openSwitchesの参照記号は開路扱い。 */
  simulateOp(sheetId: string | null, openSwitches: string[], options?: SimExtraOptions): Promise<SimOpResult>;
  /** 負荷ごとの電圧降下。sheetId は整えバリアントのシートを計算するときだけ渡す。detail の負荷は区間の内訳も返る。 */
  voltageDrops(sheetId: string | null, caseId: string | null, detail: string | null): Promise<VoltageDrops>;
  exportSvg(sheetId: string, path: string): Promise<void>;
  exportPdf(sheetId: string, path: string): Promise<void>;
  /** シートをDXF (AutoCAD 2000形式) で書き出す。戻り値=書き出した種別の内訳。 */
  exportDxf(sheetId: string, path: string): Promise<ExportReport>;
  /** シートをKiCad回路図 (.kicad_sch) で書き出す。戻り値=書き出した種別の内訳。 */
  exportKicad(sheetId: string, path: string): Promise<ExportReport>;
  exportBom(path: string): Promise<void>;
  exportWireList(path: string): Promise<void>;
  /**
   * プロジェクト内検索 (⌘F)。kindsが空なら全種別を対象にする。
   * 結果は図面の読み順 (シート→ゾーン→id) で返る。
   */
  searchProject(query: string, kinds: SearchKind[]): Promise<SearchHit[]>;
  /** デバイスナビゲータのツリー (参照記号 → 機能)。 */
  getDeviceTree(): Promise<DeviceNode[]>;
  /** 選んだシンボルの電気特性。役割のない部品と、役割の違う部品を混ぜて選んだときは null。 */
  electricalView(sheetId: string, entityIds: string[], drafts: Record<string, string>): Promise<ElectricalView | null>;
  /** プロジェクト全体の電位の一覧。 */
  potentialList(): Promise<PotentialList>;
  /** 参照記号の振り直しの一覧 (図面は変えない)。 */
  renumberPreview(request: RenumberRequest): Promise<RenumberRow[]>;
  /**
   * 未配置部品 (回路図にあって、どの盤レイアウトシートにもフットプリントが無い部品)。
   * 外形寸法は部品DBから引き、登録の無い型番は既定の矩形になる (M4仕様 §8)。
   */
  unplacedComponents(): Promise<UnplacedComponent[]>;
  /** シート内 (nullでプロジェクト全体) の端子台一覧。 */
  listTerminalBlocks(sheetId: string | null): Promise<TerminalBlockInfo[]>;
  /** 端子台1つのチャート。端子台でなければnull。 */
  getTerminalChart(entityId: string): Promise<TerminalChart | null>;
  /** 端子台チェック (未結線・不正なジャンパ)。 */
  checkTerminalBlock(entityId: string): Promise<Diagnostic[]>;
  /** 図面に置かれているPLC I/Oモジュールの一覧。 */
  listPlcModules(): Promise<PlcModuleInfo[]>;
  /** 部品DBのPLCモジュールライブラリ (機種一覧)。 */
  listPlcModuleParts(): Promise<Part[]>;
  /** 1つのモジュールのI/O割付表 (接続先・線番は図面から導出)。 */
  getPlcAssignments(moduleRef: string): Promise<PlcPoint[]>;
  /** I/O割付表を丸ごと置き換える (undo一発で戻る)。 */
  setPlcAssignments(assignments: PlcAssignment[]): Promise<Patch>;
  /** 割付表のCSVを取り込む (対象モジュールの行だけ置き換え)。 */
  importPlcAssignmentsCsv(moduleRef: string, csv: string): Promise<Patch>;
  /**
   * 電線品番表 (線色+線径→品番) のCSVを取り込む。表全体を置き換え、undo一発で戻る。
   * 列は 線色・線径sq・電線品番 (+備考)。読めないCSVは理由つきで失敗し、表は変わらない。
   */
  importWirePartsCsv(csv: string): Promise<Patch>;
  /** 配線の引き直し (1回の編集)。`nets`と`wires`が両方空ならシートの全ての配線。 */
  rerouteWires(sheetId: string, nets: string[], wires: string[]): Promise<RerouteReply>;
  /** 部品の並べ直し (1回の編集)。 */
  arrangeSheet(sheetId: string, channelMm: number): Promise<ArrangeReply>;
  /** 下書きの元の図を読む (図面は変えない)。 */
  draftSource(sourcePath: string): Promise<DraftSourceInfo>;
  /** 機能シートの下書き (1回の編集)。 */
  draftFunctionSheet(sourcePath: string, request: DraftRequest): Promise<DraftReply>;
  /** 作った1枚のシートと元の図の照合 (図面は変えない)。 */
  checkDraftSheet(sourcePath: string, sheetId: string): Promise<SheetCheck>;
  /** 電線品番表のCSVを読むだけ (適用しない)。読めないCSVは行番号つきの理由で失敗する。 */
  parseWirePartsCsv(csv: string): Promise<WirePart[]>;
  /** 渡した行を電線品番表のCSVに書き出す (図面は変えない)。 */
  exportWirePartsCsv(wireParts: WirePart[], path: string): Promise<void>;
  /** PLC I/O図面 (ラダーページ) を生成する (1回の編集 = undo一発)。 */
  generatePlcSheet(
    moduleRef: string,
    module: PlcModuleSpec,
    options?: PlcSheetOptions,
  ): Promise<Patch>;
  /**
   * 帳票1種を1ファイルへ書き出す。entityIdは端子台チャート・端子接続図の対象を
   * 1つの端子台に絞るときだけ渡す。戻り値=CSVなら行数、PDFならページ数。
   */
  exportReport(
    kind: ReportKind,
    format: ReportFormat,
    entityId: string | null,
    path: string,
  ): Promise<number>;
  /** 表紙+回路図全シート+選択帳票を1つのPDFへ。戻り値=ページ数。 */
  exportPdfBook(path: string, reports: ReportKind[], cover: boolean): Promise<number>;
  onPatch(handler: (patch: Patch) => void): Promise<UnlistenFn>;
}

/** 画面の表示言語。Rust が作る文章 (検証の指摘など) をこの言語で受け取る。 */
const lang = (): string => String(i18n.global.locale.value);

const tauriIpc: Ipc = {
  writeAutosave: async (originalPath, revision) =>
    (await invoke<AutosaveMeta | null>("write_autosave", { originalPath, revision })) ?? "stale",
  listAutosaves: () => invoke<AutosaveEntry[]>("list_autosaves"),
  discardAutosave: (id) => invoke<void>("discard_autosave", { id }),
  listBackups: (path) => invoke<BackupCandidate[]>("list_backups", { path }),
  stageAutosave: (id) => invoke<void>("stage_autosave", { id }),
  stageBackup: (path, kind) => invoke<void>("stage_backup", { path, kind }),
  restoreStaged: () => invoke<RestoreResult>("restore_staged"),
  getProject: () => invoke<ProjectSnapshot>("get_project"),
  listSymbols: () => invoke<SymbolDef[]>("list_symbols"),
  listUserSymbols: () => invoke<SymbolLibrary>("list_user_symbols"),
  saveUserSymbol: (symbol: SymbolDef) =>
    invoke<{ symbol: SymbolDef; path: string }>("save_user_symbol", { symbol }),
  deleteUserSymbol: (id: string, force: boolean) =>
    invoke<{ path: string; in_use: number }>("delete_user_symbol", { id, force }),
  duplicateSymbol: (sourceId: string) => invoke<SymbolDef>("duplicate_symbol", { sourceId }),
  openSymbolsFolder: () => invoke<string>("open_symbols_folder"),
  executeCommand: (command: Command) => invoke<Patch>("execute_command", { command }),
  executeBatch: (commands: Command[]) => invoke<Patch>("execute_commands", { commands }),
  historyState: () => invoke<HistoryState>("history_state"),
  undo: () => invoke<Patch | null>("undo"),
  redo: () => invoke<Patch | null>("redo"),
  saveProject: (path, document) =>
    invoke<void>("save_project", document ? { path, document } : { path }),
  fileState: () => invoke<FileState>("file_state"),
  onFile: (handler) => listen<FileState>("doc:file", (e) => handler(e.payload)),
  loadProject: (path: string) => invoke<Patch>("load_project", { path, lang: lang() }),
  importKicad: (path: string) => invoke<KicadImportResult>("import_kicad", { path }),
  importDxf: (path: string, wireLayers?: string[]) =>
    invoke<KicadImportResult>("import_dxf", { path, wireLayers: wireLayers ?? null }),
  newProject: (name: string) => invoke<Patch>("new_project", { name }),
  getTidyMetrics: (sheetId) => invoke<TidyMetrics>("get_tidy_metrics", { sheetId }),
  startVariants: (sheetId, count) =>
    invoke<{ patch: Patch; run: VariantRun }>("start_variants", { sheetId, count, lang: lang() }),
  finishVariants: (run, chosenSheetId) =>
    invoke<Patch>("finish_variants", { run, chosenSheetId }),
  listTemplates: () => invoke<TemplateList>("list_templates"),
  applyTemplate: (templateId: string, sheetId: string) =>
    invoke<Patch>("apply_template", { templateId, sheetId }),
  openTemplatesFolder: () => invoke<string>("open_templates_folder"),
  listFrameTemplates: () => invoke<FrameTemplateList>("list_frame_templates"),
  getStrokeFont: (id: string) => invoke<StrokeFontData>("get_stroke_font", { id }),
  openFrameTemplatesFolder: () => invoke<string>("open_frame_templates_folder"),
  saveFrameTemplate: (template) =>
    invoke<{ template: FrameTemplate; path: string }>("save_frame_template", { template }),
  updateSupport: () => invoke<UpdateSupport>("update_support_info"),
  listMacros: () => invoke<MacroList>("list_macros"),
  buildMacro: (sheetId, entityIds, meta) =>
    invoke<Macro>("build_macro", { sheetId, entityIds, meta }),
  saveMacro: (sheetId, entityIds, meta) =>
    invoke<{ macro: Macro; path: string }>("save_macro", { sheetId, entityIds, meta }),
  applyMacro: (macroId, variant, valueSet, sheetId, at, rotation) =>
    invoke<Patch>("apply_macro", { macroId, variant, valueSet, sheetId, at, rotation }),
  applyMacroInline: (macro, variant, valueSet, sheetId, at, rotation) =>
    invoke<Patch>("apply_macro_inline", { macro, variant, valueSet, sheetId, at, rotation }),
  openMacrosFolder: () => invoke<string>("open_macros_folder"),
  getNetlist: (sheetId: string) => invoke<Net[]>("get_netlist", { sheetId }),
  getConnections: () => invoke<ConnectionListing>("get_connections"),
  getNetOrder: (request) => invoke<NetOrderView | null>("get_net_order", { request }),
  getWireNumberLabels: (sheetId: string) => invoke<WireNumberGroup[]>("get_wire_number_labels", { sheetId }),
  getWireNumberInfo: (wireId: string, text: string) =>
    invoke<WireNumberInfo | null>("get_wire_number_info", { wireId, text }),
  getWireNumberCounts: (sheetId: string | null, wires: string[]) =>
    invoke<NumberCounts>("get_wire_number_counts", { sheetId, wires }),
  previewWireNumbering: (rule: NumberingRule) =>
    invoke<NumberingPreviewRow[]>("preview_wire_numbering", { rule }),
  verify: (sheetId: string | null) => invoke<Diagnostic[]>("run_verification", { sheetId, lang: lang() }),
  verifyReport: (sheetId: string | null) => invoke<VerifyReport>("run_verification_report", { sheetId, lang: lang() }),
  searchParts: (query: string, category?: string) =>
    invoke<Part[]>("search_parts", { query, category }),
  getPart: (partNo) => invoke<Part | null>("get_part", { partNo }),
  setPartModel3d: (partNo, path) => invoke<void>("set_part_model_3d", { partNo, model3d: path }),
  setPartTerminalCapacity: (partNo, maxWires, maxSq) =>
    invoke<void>("set_part_terminal_capacity", { partNo, maxWires, maxSq }),
  electricalReference: () => invoke<ElectricalReference>("electrical_reference"),
  partModelExists: (path) => invoke<boolean>("part_model_exists", { path }),
  simulateOp: (sheetId: string | null, openSwitches: string[], options?: SimExtraOptions) =>
    invoke<SimOpResult>("simulate_op", {
      sheetId,
      openSwitches,
      overrides: options?.overrides,
      shorts: options?.shorts,
      operated: options?.operated,
      caseId: options?.caseId,
      // 画面は、計算できる電源がないときも計算していない部品を示す
      listWithoutSource: true,
      lang: lang(),
    }),
  voltageDrops: (sheetId: string | null, caseId: string | null, detail: string | null) =>
    invoke<VoltageDrops>("voltage_drops", { sheetId, caseId, detail }),
  exportSvg: (sheetId: string, path: string) => invoke<void>("export_svg", { sheetId, path, lang: lang() }),
  exportPdf: (sheetId: string, path: string) => invoke<void>("export_pdf", { sheetId, path, lang: lang() }),
  exportDxf: (sheetId: string, path: string) =>
    invoke<ExportReport>("export_dxf", { sheetId, path, lang: lang() }),
  exportKicad: (sheetId: string, path: string) =>
    invoke<ExportReport>("export_kicad", { sheetId, path, lang: lang() }),
  exportBom: (path: string) => invoke<void>("export_bom", { path, lang: lang() }),
  exportWireList: (path: string) => invoke<void>("export_wire_list", { path, lang: lang() }),
  searchProject: (query: string, kinds: SearchKind[]) =>
    invoke<SearchHit[]>("search_project", { query, kinds }),
  getDeviceTree: () => invoke<DeviceNode[]>("get_device_tree"),
  electricalView: (sheetId, entityIds, drafts) =>
    invoke<ElectricalView | null>("electrical_view", { sheetId, entityIds, drafts }),
  potentialList: () => invoke<PotentialList>("potential_list"),
  renumberPreview: (request: RenumberRequest) => invoke<RenumberRow[]>("renumber_preview", { request }),
  unplacedComponents: () => invoke<UnplacedComponent[]>("unplaced_components"),
  listTerminalBlocks: (sheetId: string | null) =>
    invoke<TerminalBlockInfo[]>("list_terminal_blocks", { sheetId }),
  getTerminalChart: (entityId: string) =>
    invoke<TerminalChart | null>("get_terminal_chart", { entityId, lang: lang() }),
  checkTerminalBlock: (entityId: string) =>
    invoke<Diagnostic[]>("check_terminal_block", { entityId, lang: lang() }),
  listPlcModules: () => invoke<PlcModuleInfo[]>("list_plc_modules"),
  listPlcModuleParts: () => invoke<Part[]>("list_plc_module_parts"),
  getPlcAssignments: (moduleRef: string) =>
    invoke<PlcPoint[]>("get_plc_assignments", { moduleRef }),
  setPlcAssignments: (assignments: PlcAssignment[]) =>
    invoke<Patch>("set_plc_assignments", { assignments }),
  importPlcAssignmentsCsv: (moduleRef: string, csv: string) =>
    invoke<Patch>("import_plc_assignments_csv", { moduleRef, csv }),
  importWirePartsCsv: (csv: string) => invoke<Patch>("import_wire_parts_csv", { csv }),
  rerouteWires: (sheetId, nets, wires) => invoke<RerouteReply>("reroute_wires", { sheetId, nets, wires }),
  arrangeSheet: (sheetId, channelMm) => invoke<ArrangeReply>("arrange_sheet", { sheetId, channelMm }),
  draftSource: (sourcePath) => invoke<DraftSourceInfo>("draft_source", { sourcePath }),
  draftFunctionSheet: (sourcePath, request) => invoke<DraftReply>("draft_function_sheet", { sourcePath, request }),
  checkDraftSheet: (sourcePath, sheetId) => invoke<SheetCheck>("check_draft_sheet", { sourcePath, sheetId }),
  parseWirePartsCsv: (csv: string) => invoke<WirePart[]>("parse_wire_parts_csv", { csv }),
  exportWirePartsCsv: (wireParts: WirePart[], path: string) =>
    invoke<void>("export_wire_parts_csv", { wireParts, path }),
  generatePlcSheet: (moduleRef, module, options) =>
    invoke<Patch>("generate_plc_sheet", { moduleRef, module, options }),
  exportReport: (kind, format, entityId, path) =>
    invoke<number>("export_report", { kind, format, entityId, path, lang: lang() }),
  exportPdfBook: (path, reports, cover) =>
    invoke<number>("export_pdf_book", { path, includeReports: reports, cover, lang: lang() }),
  onPatch: (handler: (patch: Patch) => void): Promise<UnlistenFn> =>
    listen<Patch>("doc:patch", (e) => handler(e.payload)),
};

// Tauri外(ブラウザでのUI開発・E2E検証)では、起動中のMadakeCADのLink APIに接続する。
// **接続先のホスト名はページと同じものを使う**: `localhost:1420` で開いたページから
// `127.0.0.1:9310` へ繋ぐと、ブラウザによってはプライベートネットワーク扱いで
// 応答が返ってこないため。ページのホスト名が取れない場合だけ 127.0.0.1 へ倒す。
export const LINK_API_PORT = 9310;
export const linkApiBase = (): string => {
  const host =
    typeof window !== "undefined" && window.location?.hostname
      ? window.location.hostname
      : "127.0.0.1";
  return `http://${host}:${LINK_API_PORT}/api/v1`;
};
const API_BASE = linkApiBase();

async function http<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(`${API_BASE}${path}`, {
    headers: { "Content-Type": "application/json" },
    ...init,
  });
  if (!res.ok) throw new Error(`Link API ${res.status}: ${await res.text()}`);
  return (await res.json()) as T;
}

const httpIpc: Ipc = {
  writeAutosave: () => Promise.resolve(null),
  listAutosaves: () => Promise.resolve([]),
  discardAutosave: () => Promise.resolve(),
  listBackups: () => Promise.resolve([]),
  stageAutosave: () => Promise.reject(new Error("browser mode: not supported")),
  stageBackup: () => Promise.reject(new Error("browser mode: not supported")),
  restoreStaged: () => Promise.reject(new Error("browser mode: not supported")),
  getProject: () => http<ProjectSnapshot>("/project"),
  listSymbols: () => http<SymbolDef[]>("/symbols"),
  listUserSymbols: () => http<SymbolLibrary>("/symbols/user"),
  saveUserSymbol: async (symbol) => {
    // 検証に落ちたときは`{ errors: SymbolError[] }`が400で返る (理由を全部拾って投げる)
    const res = await fetch(`${API_BASE}/symbols/user/save`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(symbol),
    });
    const body = await res.json().catch(() => null);
    if (!res.ok) {
      const errors = (body?.errors ?? []) as SymbolError[];
      throw new Error(errors.map((e) => e.message).join(" / ") || `Link API ${res.status}`);
    }
    return body as { symbol: SymbolDef; path: string };
  },
  deleteUserSymbol: (id, force) =>
    http<{ path: string; in_use: number }>("/symbols/user/delete", {
      method: "POST",
      body: JSON.stringify({ id, force }),
    }),
  duplicateSymbol: (sourceId) =>
    http<SymbolDef>("/symbols/duplicate", {
      method: "POST",
      body: JSON.stringify({ source_id: sourceId }),
    }),
  openSymbolsFolder: () => Promise.reject(new Error("browser mode: not supported")),
  executeCommand: async (command) => {
    const patches = await http<Patch[]>("/commands", {
      method: "POST",
      body: JSON.stringify([command]),
    });
    return patches[0];
  },
  executeBatch: async (commands) => {
    const patches = await http<Patch[]>("/commands?batch=true", {
      method: "POST",
      body: JSON.stringify(commands),
    });
    return patches[0];
  },
  // Link APIには履歴だけを返す口が無いので、スナップショットから拾う (ブラウザ検証モード専用)
  historyState: async () => {
    const snap = await http<ProjectSnapshot>("/project");
    return { revision: snap.revision, can_undo: snap.can_undo, can_redo: snap.can_redo };
  },
  undo: () => http<Patch | null>("/undo", { method: "POST", body: "{}" }),
  redo: () => http<Patch | null>("/redo", { method: "POST", body: "{}" }),
  fileState: async () => (await http<{ file: FileState }>("")).file,
  // ブラウザ検証モードはファイル状態の知らせを受け取らない (操作のたびに読み直す)
  onFile: () => Promise.resolve(() => {}),
  saveProject: async (path, document) => {
    await http("/save", { method: "POST", body: JSON.stringify({ path, document }) });
  },
  loadProject: (path) => http<Patch>("/load", { method: "POST", body: JSON.stringify({ path, lang: lang() }) }),
  importKicad: (path) =>
    http<KicadImportResult>("/import/kicad", { method: "POST", body: JSON.stringify({ path }) }),
  importDxf: (path, wireLayers) =>
    http<KicadImportResult>("/import/dxf", {
      method: "POST",
      body: JSON.stringify({ path, wire_layers: wireLayers ?? [] }),
    }),
  newProject: () => Promise.reject(new Error("browser mode: not supported")),
  getTidyMetrics: (sheetId) => http<TidyMetrics>(`/tidy-metrics?sheet_id=${sheetId}`),
  startVariants: (sheetId, count) =>
    http<{ patch: Patch; run: VariantRun }>("/variants/start", {
      method: "POST",
      body: JSON.stringify({ sheet_id: sheetId, count, lang: lang() }),
    }),
  finishVariants: (run, chosenSheetId) =>
    http<Patch>("/variants/finish", {
      method: "POST",
      body: JSON.stringify({ ...run, chosen_sheet_id: chosenSheetId }),
    }),
  listTemplates: () => http<TemplateList>("/templates"),
  applyTemplate: (templateId, sheetId) =>
    http<Patch>("/templates/apply", {
      method: "POST",
      body: JSON.stringify({ template_id: templateId, sheet_id: sheetId }),
    }),
  // ブラウザ検証モードではOSのファイラを開けない (呼び出し側がパスを案内する)
  openTemplatesFolder: () => Promise.reject(new Error("browser mode: not supported")),
  listFrameTemplates: () => http<FrameTemplateList>("/frame-templates"),
  getStrokeFont: (id: string) => http<StrokeFontData>(`/stroke-fonts/${encodeURIComponent(id)}`),
  openFrameTemplatesFolder: () => Promise.reject(new Error("browser mode: not supported")),
  // ブラウザ検証モードはアプリ本体ではないので更新の対象外
  updateSupport: () => Promise.resolve("unsupported"),
  saveFrameTemplate: (template) =>
    http<{ template: FrameTemplate; path: string }>("/frame-templates/save", {
      method: "POST",
      body: JSON.stringify(template),
    }),
  listMacros: () => http<MacroList>("/macros"),
  buildMacro: (sheetId, entityIds, meta) =>
    http<Macro>("/macros/build", {
      method: "POST",
      body: JSON.stringify({ sheet_id: sheetId, entity_ids: entityIds, ...meta }),
    }),
  saveMacro: (sheetId, entityIds, meta) =>
    http<{ macro: Macro; path: string }>("/macros/save", {
      method: "POST",
      body: JSON.stringify({ sheet_id: sheetId, entity_ids: entityIds, ...meta }),
    }),
  applyMacro: (macroId, variant, valueSet, sheetId, at, rotation) =>
    http<Patch>("/macros/apply", {
      method: "POST",
      body: JSON.stringify({
        id: macroId,
        variant,
        value_set: valueSet,
        sheet_id: sheetId,
        at,
        rotation,
      }),
    }),
  applyMacroInline: (macro, variant, valueSet, sheetId, at, rotation) =>
    http<Patch>("/macros/apply-inline", {
      method: "POST",
      body: JSON.stringify({ macro, variant, value_set: valueSet, sheet_id: sheetId, at, rotation }),
    }),
  openMacrosFolder: () => Promise.reject(new Error("browser mode: not supported")),
  getNetlist: (sheetId) => http<Net[]>(`/netlist?sheet_id=${sheetId}`),
  getConnections: () => http<ConnectionListing>("/connections"),
  getNetOrder: (request) => http<NetOrderView | null>("/net-order", { method: "POST", body: JSON.stringify(request) }),
  getWireNumberLabels: (sheetId) => http<WireNumberGroup[]>(`/wire-numbers?sheet_id=${sheetId}`),
  getWireNumberInfo: (wireId, text) =>
    http<WireNumberInfo | null>(`/wire-numbers/info?wire_id=${wireId}&text=${encodeURIComponent(text)}`),
  getWireNumberCounts: (sheetId, wires) => {
    const query = new URLSearchParams({ wires: wires.join(",") });
    if (sheetId) query.set("sheet_id", sheetId);
    return http<NumberCounts>(`/wire-numbers/counts?${query}`);
  },
  previewWireNumbering: (rule) =>
    http<NumberingPreviewRow[]>("/wire-numbers/preview", {
      method: "POST",
      body: JSON.stringify(rule),
    }),
  verify: (sheetId) => http<Diagnostic[]>(`/verify?${sheetId ? `sheet_id=${sheetId}&` : ""}lang=${lang()}`),
  verifyReport: (sheetId) => http<VerifyReport>(`/verify/report?${sheetId ? `sheet_id=${sheetId}&` : ""}lang=${lang()}`),
  simulateOp: (sheetId, openSwitches, options) =>
    http<SimOpResult>("/simulate/op", {
      method: "POST",
      body: JSON.stringify({
        sheet_id: sheetId,
        open_switches: openSwitches,
        overrides: options?.overrides,
        shorts: options?.shorts,
        operated: options?.operated,
        case_id: options?.caseId,
        list_without_source: true,
        lang: lang(),
      }),
    }),
  voltageDrops: (sheetId, caseId, detail) =>
    http<VoltageDrops>("/simulate/voltage-drops", {
      method: "POST",
      body: JSON.stringify({ sheet_id: sheetId, case_id: caseId, detail }),
    }),
  searchParts: (query, category) => {
    const params = new URLSearchParams();
    if (query) params.set("query", query);
    if (category) params.set("category", category);
    const qs = params.toString();
    return http<Part[]>(`/parts${qs ? `?${qs}` : ""}`);
  },
  getPart: (partNo) => http<Part | null>(`/parts/${encodeURIComponent(partNo)}`),
  setPartTerminalCapacity: async (partNo, maxWires, maxSq) => {
    await http(`/parts/${encodeURIComponent(partNo)}/terminal-capacity`, {
      method: "PUT",
      body: JSON.stringify({ max_wires: maxWires, max_sq: maxSq }),
    });
  },
  electricalReference: () => http<ElectricalReference>("/electrical/reference"),
  setPartModel3d: async (partNo, path) => {
    await http(`/parts/${encodeURIComponent(partNo)}/model-3d`, {
      method: "PUT",
      body: JSON.stringify({ model_3d: path }),
    });
  },
  partModelExists: () => Promise.resolve(true),
  exportSvg: async (sheetId, path) => {
    await http("/export/svg", { method: "POST", body: JSON.stringify({ sheet_id: sheetId, path, lang: lang() }) });
  },
  exportPdf: async (sheetId, path) => {
    await http("/export/pdf", { method: "POST", body: JSON.stringify({ sheet_id: sheetId, path, lang: lang() }) });
  },
  exportDxf: async (sheetId, path) => {
    const res = await http<{ report: ExportReport }>("/export/dxf", {
      method: "POST",
      body: JSON.stringify({ sheet_id: sheetId, path, lang: lang() }),
    });
    return res.report;
  },
  exportKicad: async (sheetId, path) => {
    const res = await http<{ report: ExportReport }>("/export/kicad", {
      method: "POST",
      body: JSON.stringify({ sheet_id: sheetId, path, lang: lang() }),
    });
    return res.report;
  },
  exportBom: async (path) => {
    await http("/export/bom", { method: "POST", body: JSON.stringify({ path, lang: lang() }) });
  },
  exportWireList: async (path) => {
    await http("/export/wire-list", { method: "POST", body: JSON.stringify({ path, lang: lang() }) });
  },
  searchProject: async (query, kinds) => {
    const params = new URLSearchParams({ q: query });
    if (kinds.length) params.set("kinds", kinds.join(","));
    const res = await http<{ hits: SearchHit[] }>(`/search?${params.toString()}`);
    return res.hits;
  },
  getDeviceTree: async () => (await http<{ devices: DeviceNode[] }>("/devices")).devices,
  electricalView: async (sheetId, entityIds, drafts) =>
    (
      await http<{ view: ElectricalView | null }>("/electrical/view", {
        method: "POST",
        body: JSON.stringify({ sheet_id: sheetId, entity_ids: entityIds, drafts }),
      })
    ).view,
  potentialList: () => http<PotentialList>("/potentials/list"),
  renumberPreview: async (request) =>
    (await http<{ rows: RenumberRow[] }>("/devices/renumber-preview", { method: "POST", body: JSON.stringify(request) })).rows,
  unplacedComponents: async () =>
    (await http<{ unplaced: UnplacedComponent[] }>("/panel/unplaced")).unplaced,
  listTerminalBlocks: (sheetId) =>
    http<TerminalBlockInfo[]>(`/terminals${sheetId ? `?sheet_id=${sheetId}` : ""}`),
  getTerminalChart: async (entityId) => {
    try {
      return await http<TerminalChart>(`/terminals/chart?entity_id=${entityId}&lang=${lang()}`);
    } catch {
      // 端子台ではない (400) 場合はチャート無し
      return null;
    }
  },
  checkTerminalBlock: (entityId) => http<Diagnostic[]>(`/terminals/check?entity_id=${entityId}&lang=${lang()}`),
  listPlcModules: async () =>
    (await http<{ modules: PlcModuleInfo[] }>("/plc/modules")).modules,
  listPlcModuleParts: () => http<Part[]>("/parts?category=plc"),
  getPlcAssignments: async (moduleRef) => {
    const res = await http<{ modules: { module_ref: string; points: PlcPoint[] }[] }>(
      `/plc/assignments?module_ref=${encodeURIComponent(moduleRef)}`,
    );
    return res.modules[0]?.points ?? [];
  },
  setPlcAssignments: (assignments) =>
    http<Patch>("/plc/assignments", { method: "PUT", body: JSON.stringify({ assignments }) }),
  importWirePartsCsv: (csv) =>
    http<Patch>("/project/wire-parts/csv", { method: "POST", body: JSON.stringify({ csv }) }),
  parseWirePartsCsv: async (csv) =>
    (
      await http<{ wire_parts: WirePart[] }>("/project/wire-parts/parse", {
        method: "POST",
        body: JSON.stringify({ csv }),
      })
    ).wire_parts,
  exportWirePartsCsv: async (wireParts, path) => {
    await http<{ written: string }>("/export/wire-parts", {
      method: "POST",
      body: JSON.stringify({ path, wire_parts: wireParts }),
    });
  },
  rerouteWires: (sheetId, nets, wires) =>
    http<RerouteReply>("/route/reroute", { method: "POST", body: JSON.stringify({ sheet_id: sheetId, nets, wires }) }),
  arrangeSheet: (sheetId, channelMm) =>
    http<ArrangeReply>("/route/arrange", {
      method: "POST",
      // 空きの上限 (既定20mm) は通り道の幅より狭くできない
      body: JSON.stringify({ sheet_id: sheetId, options: { channel_mm: channelMm, max_gap_mm: Math.max(20, channelMm) } }),
    }),
  draftSource: (sourcePath) =>
    http<DraftSourceInfo>("/draft/source", { method: "POST", body: JSON.stringify({ source_path: sourcePath }) }),
  draftFunctionSheet: (sourcePath, request) =>
    http<DraftReply>("/draft/function-sheet", { method: "POST", body: JSON.stringify({ source_path: sourcePath, ...request }) }),
  checkDraftSheet: (sourcePath, sheetId) =>
    http<SheetCheck>("/draft/check-sheet", { method: "POST", body: JSON.stringify({ source_path: sourcePath, sheet_id: sheetId }) }),
  importPlcAssignmentsCsv: (moduleRef, csv) =>
    http<Patch>("/plc/assignments/import", {
      method: "POST",
      body: JSON.stringify({ module_ref: moduleRef, csv }),
    }),
  generatePlcSheet: (moduleRef, module, options) =>
    http<Patch>("/plc/generate", {
      method: "POST",
      body: JSON.stringify({ module_ref: moduleRef, module, options }),
    }),
  exportReport: async (kind, format, entityId, path) => {
    const res = await http<{ count: number }>("/export/report", {
      method: "POST",
      body: JSON.stringify({ kind, format, entity_id: entityId, path, lang: lang() }),
    });
    return res.count;
  },
  exportPdfBook: async (path, reports, cover) => {
    const res = await http<{ pages: number }>("/export/pdf-book", {
      method: "POST",
      body: JSON.stringify({ path, include_reports: reports, cover, lang: lang() }),
    });
    return res.pages;
  },
  onPatch: (handler) => {
    const es = new EventSource(`${API_BASE}/events`);
    es.addEventListener("patch", (e) => {
      try {
        handler(JSON.parse((e as MessageEvent).data) as Patch);
      } catch {
        // 不正なイベントは無視
      }
    });
    return Promise.resolve(() => es.close());
  },
};

/** Tauri内で動作しているか。falseならLink API経由(ブラウザ検証モード)。 */
export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const ipc: Ipc = inTauri ? tauriIpc : httpIpc;
