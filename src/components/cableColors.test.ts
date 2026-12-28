// ケーブルの芯の線色を、選択中の言語の色名で表示する仕様。
import { createPinia, setActivePinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => []) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { createSSRApp, h, type Component } from "vue";
import { renderToString } from "vue/server-renderer";
import { i18n } from "../i18n";
import type { Entity, Project } from "../ipc";
import { useDocumentStore } from "../stores/document";
import CoreSelect from "./CoreSelect.vue";
import PropertiesPanel from "./PropertiesPanel.vue";

const cable = {
  kind: "cable", id: "c1", reference: "W1", part_no: "", core_count: 2, sq: 0.75, points: [{ x: 0, y: 0 }, { x: 10, y: 0 }],
  cores: [{ core: "1", color: "black", wire: "w1" }, { core: "2", color: "識別用", wire: "w2" }], shield: null, length_m: null,
} as unknown as Entity;

async function render(component: Component, props: Record<string, unknown> = {}) {
  const app = createSSRApp({ render: () => h(component, props) });
  app.provide("controller", {});
  return renderToString(app.use(i18n));
}

describe("colours of the cable cores", () => {
  const original = i18n.global.locale.value;
  beforeEach(() => {
    setActivePinia(createPinia());
    i18n.global.locale.value = "ja";
    const store = useDocumentStore();
    store.project = { sheets: [{ id: "s1", kind: "schematic", title_block: {}, revisions: [], entities: { c1: cable } }] } as unknown as Project;
    store.activeSheetId = "s1";
    store.selection = new Set(["c1"]);
  });
  afterEach(() => {
    i18n.global.locale.value = original;
  });

  // ja: ケーブルの［芯線割当］の表には、線色を「黒」のように色名で表示する。色名のない文字は、入力したまま表示する
  it("shows the colour names in the table of cores, and an unknown name as it is", async () => {
    const cells = [...(await render(PropertiesPanel)).matchAll(/<td[^>]*>([^<]*)<\/td>/g)].map((m) => m[1]);
    expect(cells).toContain("黒");
    expect(cells).toContain("識別用");
    expect(cells).not.toContain("black");
  });

  // ja: 配線の［芯］の選択肢にも、線色を色名で表示する
  it("shows the colour name in the choice of a core", async () => {
    const selection = { drawing: cable, current: "1", choices: [{ key: "1", color: "black", used: false, usedBy: "" }] };
    expect(await render(CoreSelect, { selection })).toContain("芯 1 (黒)");
  });
});
