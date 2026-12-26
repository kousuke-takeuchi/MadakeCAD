// 端子台チェックの結果の記録の仕様テスト。
import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { ipc, type Diagnostic } from "../ipc";
import { useTerminalsStore } from "../stores/terminals";
import { useUiStore } from "../stores/ui";
import { checkTerminals } from "./terminalCheck";

const t = ((key: string) => key) as never;

function setup() {
  const terminals = useTerminalsStore();
  terminals.open = true;
  terminals.entityId = "tb1";
  const log = vi.spyOn(useUiStore(), "log");
  const pending: { resolve: (d: Diagnostic[]) => void; reject: (e: unknown) => void }[] = [];
  vi.spyOn(ipc, "checkTerminalBlock").mockImplementation(
    () => new Promise((resolve, reject) => pending.push({ resolve, reject })),
  );
  return { terminals, log, pending };
}

describe("terminal block check log", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.restoreAllMocks();
  });

  // ja: チェックが終わると、結果を出力パネルに記録する
  it("logs the result when the check finishes", async () => {
    const { log, pending } = setup();
    const checking = checkTerminals(t);
    pending[0].resolve([]);
    await checking;
    expect(log.mock.calls).toEqual([["terminals.checkLog"]]);
  });

  // ja: チェックに失敗すると、エラーの内容を出力パネルに記録する
  it("logs the error when the check fails", async () => {
    const { log, pending } = setup();
    const checking = checkTerminals(t);
    pending[0].reject("broken");
    await checking;
    expect(log.mock.calls).toEqual([["broken", "error"]]);
  });

  // ja: チェックの途中で図面が変わると、結果を表示していない理由を出力パネルに記録する
  it("says why there is no result when the drawing changed during the check", async () => {
    const { terminals, log, pending } = setup();
    const checking = checkTerminals(t);
    terminals.discardCheck();
    pending[0].resolve([]);
    await checking;
    expect(log.mock.calls).toEqual([["terminals.checkStaleLog", "warning"]]);
  });

  // ja: 続けて2回実行したときは最後の結果だけを記録し、途中で閉じたときは何も記録しない
  it("logs only the last of two checks, and nothing after closing", async () => {
    const { terminals, log, pending } = setup();
    const first = checkTerminals(t);
    const second = checkTerminals(t);
    pending[0].resolve([]);
    pending[1].resolve([]);
    await Promise.all([first, second]);
    expect(log.mock.calls).toEqual([["terminals.checkLog"]]);
    const closed = checkTerminals(t);
    terminals.close();
    pending[2].resolve([]);
    await closed;
    expect(log).toHaveBeenCalledTimes(1);
  });
});
