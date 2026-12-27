// 接続の「電線、芯」の欄の仕様。
import { describe, expect, it } from "vitest";
import { conductorText } from "./connectionText";

const t = (key: string) => (key === "properties.colors.red" ? "赤" : key);

describe("conductor text of a connection", () => {
  // ja: 電線の接続は線色の名前と線径を、ケーブル芯の接続は芯を表示する
  it("shows the color name and size of a wire, and the core of a cable", () => {
    expect(conductorText({ cores: [], colors: ["red"], sqs: [0.75] }, t)).toBe("赤 0.75 sq");
    expect(conductorText({ cores: ["W3/2"], colors: ["red"], sqs: [0.75] }, t)).toBe("W3/2");
    expect(conductorText({ cores: [], colors: ["clear"], sqs: [] }, t)).toBe("clear");
  });
});
