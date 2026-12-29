// 図面に描く固定の語 (図枠の見出し、改訂欄、凡例の列見出し、線色の名前) の言語。
// Rust側 (frame_template.rs、wire_note.rs) と同じ対訳を持つ。保存した値は変えない。
import { shallowRef } from "vue";

/** 図面の語の言語。表示言語が日本語でなければ英語。`composables/relocalize.ts`が切り替える。 */
export const drawingLang = shallowRef<"ja" | "en">("ja");

const EN: Record<string, string> = {
  // 同梱の図枠の見出し
  図番: "Drawing no.",
  品名: "Title",
  尺度: "Scale",
  設計: "Designed",
  "{scale}    日付 {date}": "{scale}    Date {date}",
  "{title_block.designed}  製図 {title_block.drawn}  検図 {title_block.checked}  承認 {approver}":
    "{title_block.designed}  Drawn {title_block.drawn}  Checked {title_block.checked}  Approved {approver}",
  // 改訂欄と凡例の列見出し
  記号: "Mark",
  日付: "Date",
  内容: "Description",
  承認: "Approved",
  参照記号: "Reference designation",
  型番: "Part number",
  線色: "Wire color",
  電線品番: "Wire part number",
  "使用長 m": "Length m",
  // 行き先のシート名をつなぐ記号
  "・": ", ",
  他: " etc.",
  // 線色
  黒: "Black",
  白: "White",
  赤: "Red",
  青: "Blue",
  黄: "Yellow",
  緑: "Green",
  水色: "Light blue",
  橙: "Orange",
  茶: "Brown",
  灰: "Gray",
  紫: "Purple",
  桃: "Pink",
};

/** 固定の語を図面の言語にする。対訳のない語 (利用者が入力した語など) はそのまま返す。 */
export function shownWord(ja: string): string {
  return drawingLang.value === "ja" ? ja : (EN[ja] ?? ja);
}
