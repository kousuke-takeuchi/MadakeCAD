// プロパティの「3Dモデル」の行を読み直すきっかけの仕様テスト (画面29)。
import { createPinia, setActivePinia } from "pinia";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { effectScope, nextTick, ref, type EffectScope } from "vue";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { usePartModelStore } from "../stores/partModel";
import { usePartsStore } from "../stores/parts";
import { usePartModelRow } from "./partModelRow";

describe("when the 3D model row is read again", () => {
  let scope: EffectScope;
  const partNo = ref("RLY-24V");
  beforeEach(() => {
    vi.stubGlobal("window", new EventTarget());
    setActivePinia(createPinia());
    partNo.value = "RLY-24V";
    scope = effectScope();
  });
  afterEach(() => {
    scope.stop();
    vi.unstubAllGlobals();
  });

  function shown() {
    const load = vi.spyOn(usePartModelStore(), "loadRow").mockResolvedValue();
    scope.run(() => usePartModelRow(() => partNo.value));
    return load;
  }

  // ja: 部品を選択したときと、型番が変わったときに読み込む
  it("reads the part when it is shown and when the part number changes", async () => {
    const load = shown();
    partNo.value = "SAMPLE0001";
    await nextTick();
    expect(load.mock.calls).toEqual([["RLY-24V"], ["SAMPLE0001"]]);
  });

  // ja: 別のアプリからMadakeCADに戻ると読み直す (FreeCADやコマンドで部品DBを変更した場合に反映する)
  it("reads the part again when the window gets the focus", () => {
    const load = shown();
    window.dispatchEvent(new Event("focus"));
    expect(load.mock.calls).toEqual([["RLY-24V"], ["RLY-24V"]]);
  });

  // ja: エージェントが部品DBを変更すると読み直す
  it("reads the part again after the agent changed the parts database", async () => {
    const load = shown();
    usePartsStore().changed();
    await nextTick();
    expect(load).toHaveBeenCalledTimes(2);
  });

  // ja: 行を表示しなくなったら読み直さない
  it("stops reading once the row is gone", () => {
    const load = shown();
    scope.stop();
    window.dispatchEvent(new Event("focus"));
    expect(load).toHaveBeenCalledTimes(1);
  });
});
