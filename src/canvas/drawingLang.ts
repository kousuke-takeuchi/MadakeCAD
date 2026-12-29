// 図面に描く固定の語 (図枠の見出し、改訂欄、凡例の列見出し、線色の名前) の言語。
// Rust側 (frame_template.rs、wire_note.rs) と同じ対訳を持つ。保存した値は変えない。
import { shallowRef } from "vue";

/** 図面の語の言語。表示言語が日本語でなければ英語。`composables/relocalize.ts`が切り替える。 */
export const drawingLang = shallowRef<"ja" | "en">("ja");

/**
 * 固定の語の英語。場所ごとに分ける: 同じ文字でも、利用者が入力した線色やシート名は訳さない。
 * Rust側の表と同じであることは`drawingLang.test.ts`が確認する。
 */
export const DRAWING_WORDS_EN = {
  /** 同梱の図枠の見出し (frame_template.rs BUILTIN_LABELS_EN)。 */
  frameLabel: { 図番: "Drawing no.", 品名: "Title", 尺度: "Scale", 設計: "Designed" },
  /** 同梱の図枠の、見出しを含むバインド (frame_template.rs BUILTIN_BINDS_EN)。 */
  frameBind: {
    "{scale}    日付 {date}": "{scale}    Date {date}",
    "{title_block.designed}  製図 {title_block.drawn}  検図 {title_block.checked}  承認 {approver}":
      "{title_block.designed}  Drawn {title_block.drawn}  Checked {title_block.checked}  Approved {approver}",
  },
  /** 改訂欄の列見出し (svg.rs REV_HEADERS_EN)。 */
  revision: { 記号: "Mark", 日付: "Date", 内容: "Description", 承認: "Approved" },
  /** 盤の凡例の列見出し (panel.rs LEGEND_COLUMNS_EN)。 */
  panelLegend: { No: "No", 参照記号: "Reference", 型番: "Part number" },
  /** 電線品番凡例の列見出し (wire_legend.rs LEGEND_COLUMNS_EN)。 */
  wireLegend: { 線色: "Wire color", sq: "sq", 電線品番: "Wire part number", "使用長 m": "Length (m)" },
  /** 行き先のシート名をつなぐ記号 (xref.rs join_dest_names_in)。 */
  destination: { "・": ", ", 他: " etc." },
  /** 標準の線色。保存した語 (`blue`など) から引く (wire_note.rs color_en)。 */
  color: {
    black: "Black",
    white: "White",
    red: "Red",
    blue: "Blue",
    yellow: "Yellow",
    green: "Green",
    light_blue: "Light blue",
    sky: "Light blue",
    orange: "Orange",
    brown: "Brown",
    gray: "Gray",
    grey: "Gray",
    purple: "Purple",
    violet: "Purple",
    pink: "Pink",
  },
} as const satisfies Record<string, Record<string, string>>;

/** `group`の固定の語を図面の言語にする。表にない語 (利用者が入力した語など) はそのまま返す。 */
export function shownWord(group: keyof typeof DRAWING_WORDS_EN, word: string): string {
  const words: Record<string, string> = DRAWING_WORDS_EN[group];
  return drawingLang.value === "en" && Object.keys(words).includes(word) ? words[word] : word;
}
