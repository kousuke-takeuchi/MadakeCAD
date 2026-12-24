// 指摘の重さの仕様。
import { describe, expect, it } from "vitest";
import { severityOf } from "./severity";

describe("finding severity", () => {
  // ja: 知らない重さは「情報」として扱う。
  it("treats an unknown severity as info", () => {
    expect(severityOf("not_evaluated")).toBe("info");
    expect(severityOf("error")).toBe("error");
  });
});
