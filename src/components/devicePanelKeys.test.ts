// デバイスタブの行でのキー操作の仕様。
import { describe, expect, it } from "vitest";
import source from "./DevicePanel.vue?raw";

/** ツリーの行 (デバイス、未配置の接点、機能) の開始タグ。 */
const rows = [...source.matchAll(/<button\s(?:[^>"]|"[^"]*")*class="row [^>]*>/g)].map((m) => m[0]);

describe("keys on the rows of the device tab", () => {
  // ja: デバイスの行だけでなく、その下の本体や接点の行、未配置の接点の行でも、F2で参照記号の変更に移る
  it("starts the change of the reference with F2 on every kind of row", () => {
    expect(rows).toHaveLength(3);
    for (const row of rows) expect(row).toContain('@keydown.f2.prevent="renameDevice(row.device)"');
  });

  // ja: 行をクリックすると、macOSのアプリでもその行がキー入力を受け取り、続けて押したF2が効く
  it("gives the clicked row the keyboard focus, also in the macOS app", () => {
    // macOSのwebviewは、ボタンをクリックしてもフォーカスを移さない
    for (const row of rows) expect(row).toContain('@click="onRow(row, $event)"');
    expect(source).toMatch(/function onRow\(row: DeviceRow, event: MouseEvent\) \{\s*\(event\.currentTarget as HTMLElement\)\.focus\(\);/);
  });
});
