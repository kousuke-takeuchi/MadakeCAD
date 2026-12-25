// 自動保存と復元の画面の仕様 (ダイアログ、タイトルバー、リボン、設定)。
import { createPinia, type Pinia, setActivePinia } from "pinia";
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import { type Component, createSSRApp } from "vue";
import { renderToString } from "vue/server-renderer";
import { i18n } from "../i18n";
import type { AutosaveEntry } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { useProjectFileStore } from "../stores/projectFile";
import { useRecoveryStore } from "../stores/recovery";
import { useUiStore } from "../stores/ui";
import BackupRestoreDialog from "./BackupRestoreDialog.vue";
import RecoveryDialog from "./RecoveryDialog.vue";
import RibbonBar from "./RibbonBar.vue";
import settingsSource from "./settings/SettingsDialog.vue?raw";
import TitleBar from "./TitleBar.vue";

let pinia: Pinia;

function render(component: Component): Promise<string> {
  const app = createSSRApp(component).use(pinia).use(i18n);
  app.provide("controller", { requestRedraw() {} });
  return renderToString(app);
}

const text = (html: string) => html.replace(/<!--[\s\S]*?-->/g, "").replace(/<[^>]*>/g, " ");

const summary = { sheets: 4, parts: 58, wires: 96 };
const entry = (over: Partial<AutosaveEntry>): AutosaveEntry => ({
  id: "p-a",
  original_path: "/work/panel.mdkproj",
  project_name: "panel",
  saved_at: 1_800_000_000,
  summary,
  file_time: 1_799_990_000,
  file_summary: { sheets: 4, parts: 51, wires: 80 },
  readable: true,
  ...over,
});

const original = i18n.global.locale.value;
beforeAll(() => {
  i18n.global.locale.value = "ja";
});
afterAll(() => {
  i18n.global.locale.value = original;
});
beforeEach(() => {
  pinia = createPinia();
  setActivePinia(pinia);
});

describe("recovery dialog", () => {
  function open(entries: AutosaveEntry[], selected = entries[0].id) {
    const recovery = useRecoveryStore();
    recovery.atStartup = true;
    recovery.entries = entries;
    recovery.selectedId = selected;
    recovery.checked = entries.filter((e) => e.readable).map((e) => e.id);
    recovery.dialogOpen = true;
  }

  // ja: ファイル名とフォルダ、選んだ行の内訳、3つのボタンを表示する
  it("shows the file, the content comparison and the three buttons", async () => {
    open([entry({})]);
    const shown = text(await render(RecoveryDialog));
    for (const word of [
      "図面の復元",
      "panel.mdkproj",
      "/work",
      "シート 4 枚、部品 58 個、配線 96 本",
      "シート 4 枚、部品 51 個、配線 80 本",
      "自動保存した内容を破棄",
      "復元して開く",
      "あとで確認",
    ])
      expect(shown).toContain(word);
  });

  // ja: 一度も保存していない図面は、その旨を表示し、最後に保存した日時は「なし」になる
  it("marks a drawing never saved and shows no last-saved time", async () => {
    open([entry({ original_path: null, file_time: null, file_summary: null })]);
    const shown = text(await render(RecoveryDialog));
    expect(shown).toContain("一度も保存していない図面");
    expect(shown).toContain("なし");
  });

  // ja: 起動時は前回の終了を知らせ、リボンから開いたときは残っている自動保存があることだけを知らせる
  it("mentions the last exit only at startup, not when opened from the ribbon", async () => {
    open([entry({})]);
    expect(text(await render(RecoveryDialog))).toContain("前回、保存する前に MadakeCAD が終了しました。");
    useRecoveryStore().atStartup = false;
    const shown = text(await render(RecoveryDialog));
    expect(shown).not.toContain("前回、");
    expect(shown).toContain("保存していない内容の自動保存が残っています。");
  });

  // ja: 読み込めない行は「読み込めません」と表示し、チェックできず、復元ボタンを押せない
  it("disables an unreadable row and the restore button", async () => {
    open([entry({ readable: false, summary: null })]);
    const html = await render(RecoveryDialog);
    expect(text(html)).toContain("読み込めません");
    expect(html).toMatch(/type="checkbox"[^>]*disabled/);
    expect(html).toMatch(/<button[^>]*class="btn primary"[^>]*disabled/);
  });
});

describe("backup restore dialog", () => {
  // ja: ファイル名を題に出し、3種類の行と注意書き、2つのボタンを表示する
  it("lists the three choices with a warning and two buttons", async () => {
    useRecoveryStore().backup = {
      path: "/work/panel.mdkproj",
      selected: "bak",
      candidates: (["current", "bak", "autosave"] as const).map((kind) => ({
        kind,
        id: null,
        time: 1_800_000_000,
        summary,
        readable: true,
      })),
    };
    const shown = text(await render(BackupRestoreDialog));
    for (const word of [
      "バックアップから復元 - panel.mdkproj",
      "現在のファイル",
      "1 つ前の保存 (.bak)",
      "自動保存",
      "シート 4 枚、部品 58 個",
      "現在のファイルは、保存の操作をするまで変わりません。",
      "復元して開く",
      "キャンセル",
    ])
      expect(shown).toContain(word);
  });
});

describe("save state in the title bar", () => {
  function dirtyDrawing() {
    useDocumentStore().revision = 2;
  }

  // ja: 自動保存できていれば、時刻つきの「自動保存済み」を表示する
  it("shows the autosave time", async () => {
    dirtyDrawing();
    const saved = new Date(2026, 11, 25, 14, 32).getTime() / 1000;
    useRecoveryStore().autosaved = { revision: 2, time: saved };
    expect(text(await render(TitleBar))).toContain("自動保存済み 14:32");
  });

  // ja: 自動保存のあとに変更すると「未保存の変更があります」に戻る
  it("goes back to unsaved after a further change", async () => {
    dirtyDrawing();
    useRecoveryStore().autosaved = { revision: 1, time: 0 };
    expect(text(await render(TitleBar))).toContain("未保存の変更があります");
  });

  // ja: 保存に失敗すると「保存できませんでした」を表示する
  it("shows that saving failed", async () => {
    dirtyDrawing();
    useRecoveryStore().saveFailed = true;
    expect(text(await render(TitleBar))).toContain("保存できませんでした");
  });
});

describe("ribbon and settings", () => {
  // ja: ホームタブに「復元」グループと「バックアップから復元...」を表示する
  it("has the restore group on the Home tab", async () => {
    useUiStore().setRibbonTab("home");
    useProjectFileStore().path = "/work/panel.mdkproj";
    const shown = text(await render(RibbonBar));
    expect(shown).toContain("復元");
    expect(shown).toContain("バックアップから復元...");
  });

  // ja: 設定の「一般」に自動保存のオンオフと間隔があり、.bakを止めるチェックは置かない
  it("offers autosave on/off and the interval in the general settings, with no .bak switch", () => {
    for (const key of ["autosaveEnabled", "autosaveInterval", "autosaveHint"])
      expect(settingsSource).toContain(`settings.general.${key}`);
    expect(settingsSource).not.toContain(".bak");
  });
});
