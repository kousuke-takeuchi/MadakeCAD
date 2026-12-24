// 参照記号の採番
import { describe, expect, it } from "vitest";

import type { Project } from "../ipc";
import { nextReference } from "./reference";

const sheet = (refs: string[], variant_of?: string) => ({
  variant_of,
  entities: Object.fromEntries(refs.map((reference, i) => [`e${i}`, { kind: "symbol", reference }])),
});
const project = (...sheets: ReturnType<typeof sheet>[]) => ({ sheets }) as unknown as Project;

describe("numbering the next reference designator", () => {
  // ja: 部品が1つも無いプロジェクトでは1番から始まる
  it("starts at 1 in an empty project", () => {
    expect(nextReference(project(sheet([])), "K")).toBe("K1");
  });

  // ja: プロジェクトが開かれていないときは1番になる
  it("starts at 1 without a project", () => {
    expect(nextReference(null, "K")).toBe("K1");
    expect(nextReference(undefined, "SW")).toBe("SW1");
  });

  // ja: 番号は全シートを通して続く
  it("continues the numbering across all sheets", () => {
    expect(nextReference(project(sheet(["K1", "K2"]), sheet([])), "K")).toBe("K3");
    expect(nextReference(project(sheet(["K1"]), sheet(["K4"])), "K")).toBe("K5");
  });

  // ja: 配置案の比較用の複製シートは数えない
  it("ignores layout-comparison sheets", () => {
    expect(nextReference(project(sheet(["K1"]), sheet(["K9"], "s1")), "K")).toBe("K2");
  });

  // ja: 頭の文字が同じだけの別の接頭辞は数えない
  it("ignores other prefixes that merely start with the same letters", () => {
    const pj = project(sheet(["KA7", "SW3"]));
    expect(nextReference(pj, "K")).toBe("K1");
    expect(nextReference(pj, "S")).toBe("S1");
  });

  // ja: 欠番があっても最大の番号の次になる
  it("takes the number after the largest one even when there are gaps", () => {
    expect(nextReference(project(sheet(["K5", "K1"])), "K")).toBe("K6");
  });

  // ja: K12Aのように後ろに文字が付く番号も数える
  it("counts a number followed by suffix letters", () => {
    expect(nextReference(project(sheet(["K12A"])), "K")).toBe("K13");
  });

  // ja: 番号の後に別の数字が続く記号や番号の無い記号は数えない
  it("ignores references with a second number or no number", () => {
    expect(nextReference(project(sheet(["K3-4", "K", "K?"])), "K")).toBe("K1");
  });

  // ja: 部品以外の要素は数えない
  it("ignores entities that are not symbols", () => {
    const pj = { sheets: [{ entities: { f: { kind: "footprint", reference: "K8" } } }] } as unknown as Project;
    expect(nextReference(pj, "K")).toBe("K1");
  });
});
