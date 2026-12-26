// 失敗の理由を利用者向けの文に直す処理の仕様テスト。
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { i18n } from "../i18n";
import { errorText, inlineErrorText, settingsErrorText } from "./errorText";

describe("error sentences", () => {
  const original = i18n.global.locale.value;
  beforeAll(() => {
    i18n.global.locale.value = "ja";
  });
  afterAll(() => {
    i18n.global.locale.value = original;
  });

  // ja: 開くファイルが無いときは、移動または削除された可能性があることを表示する
  it("says the file may have been moved or deleted when it is missing", () => {
    expect(errorText("io error: No such file or directory (os error 2)", "read")).toBe(
      "ファイルが見つかりません。移動または削除された可能性があります。",
    );
  });

  // ja: 保存先のフォルダが無いときは、保存先の変更を案内する
  it("suggests another location when the destination folder is missing", () => {
    expect(errorText("io error: No such file or directory (os error 2)", "write")).toBe(
      "保存先のフォルダが見つかりません。保存先を変更してください。",
    );
  });

  // ja: 書き込む権限が無いときは、保存先の変更を案内する
  it("suggests another location when writing is not permitted", () => {
    expect(errorText("a.mdkproj: io error: Permission denied (os error 13)", "write")).toBe(
      "ファイルを書き込む権限がありません。保存先を変更してください。",
    );
  });

  // ja: 読み取り専用のファイルへの保存は、書き込む権限が無いときと同じ文を表示する
  it("treats a read-only file as missing write permission", () => {
    expect(errorText("io error: /a.mdkproj は読み取り専用です。別の名前で保存してください", "write")).toBe(
      "ファイルを書き込む権限がありません。保存先を変更してください。",
    );
  });

  // ja: 別の図面に入れ替わっていて保存しなかったときは、表示中の図面の確認を案内する
  it("explains that nothing was saved because another drawing replaced this one", () => {
    expect(errorText("図面が別のものに置き換わったため、保存しませんでした。もう一度保存してください", "write")).toBe(
      "ほかの操作で別の図面に入れ替わったため、保存しませんでした。表示中の図面を確認してから、もう一度保存してください。",
    );
  });

  // ja: KiCad や DXF の拡張子では保存できないときは、拡張子の変更を案内する
  it("suggests the project extension when saving under a KiCad or DXF name", () => {
    for (const extension of ["dxf", "kicad_sch"]) {
      expect(errorText(`拡張子 .${extension} のファイルには保存できません。`, "write")).toBe(
        "この拡張子では保存できません。拡張子を .mdkproj に変更してください。",
      );
    }
  });

  // ja: 開く権限が無いときは、アクセス権の確認を案内する
  it("suggests checking the access rights when reading is not permitted", () => {
    expect(errorText("io error: Permission denied (os error 13)", "read")).toBe(
      "ファイルを開く権限がありません。ファイルのアクセス権を確認してください。",
    );
  });

  // ja: ディスクの空き容量が足りないときは、ファイルが無いときの文と取り違えずに表示する
  it("reports a full disk and does not mistake it for a missing file", () => {
    expect(errorText("io error: No space left on device (os error 28)", "write")).toContain(
      "ディスクの空き容量が不足しています。",
    );
  });

  // ja: ほかのアプリが使用中のファイルは、アプリの終了を案内する
  it("suggests closing the other app when the file is in use", () => {
    expect(
      errorText("io error: The process cannot access the file (os error 32)", "write"),
    ).toContain("ファイルがほかのアプリで使用されています。");
  });

  // ja: 新しいバージョンで作成されたファイルは、アプリの更新を案内する
  it("suggests updating the app for a file from a newer version", () => {
    const raw = "this file uses project format 30, but this MadakeCAD reads up to format 19; update MadakeCAD to open it";
    expect(errorText(raw, "read")).toContain("新しいバージョンの MadakeCAD で作成されたファイルです。");
  });

  // ja: 線番の情報が欠けたファイルは、内容を読み取れないことを表示する
  it("says a file with missing wire numbers cannot be read", () => {
    const raw = "invalid command: ファイルが壊れています。2本の配線の線番が、線番の表にありません (シートと配線: 主回路 (1))";
    expect(errorText(raw, "read")).toContain("ファイルの内容を読み取れません。");
  });

  // ja: 壊れたファイルや対応していない形式のファイルは、内容を読み取れないことを表示する
  it("says the content cannot be read for a broken or unsupported file", () => {
    for (const raw of ["serialization error: EOF at line 1", "kicad_schではありません", "DXFの構文エラー (行 3): x"]) {
      expect(errorText(raw, "read"), raw).toContain("ファイルの内容を読み取れません。");
    }
  });

  // ja: 原因が分からない失敗は、内部の文字列を出さずに「処理を完了できませんでした。」と表示する
  it("falls back to a general sentence without the internal text", () => {
    expect(errorText("sheet not found: 0b7c", "write")).toBe("処理を完了できませんでした。");
    expect(errorText(new Error("Input/output error (os error 5)"), "read")).toBe("処理を完了できませんでした。");
  });

  // ja: 読み込むCSVの誤りは、何行目をどう修正するかの説明をダイアログに表示する
  it("keeps the explanation of an input mistake inside a dialog", () => {
    expect(inlineErrorText("invalid command: 3行目: 列数が2です", "read")).toBe("3行目: 列数が2です");
  });

  // ja: ダイアログの中でも、入力の誤り以外の内部の文字列は表示しない
  it("hides other internal text inside a dialog as well", () => {
    expect(inlineErrorText("sheet not found: 0b7c", "write")).toBe("処理を完了できませんでした。");
  });
});

describe("settings dialog error", () => {
  // ja: 失敗した操作が分からないときは、内部のエラー文字列ではなく「処理を完了できませんでした。」と表示する
  it("shows a general sentence instead of the raw error when the failed operation is unknown", () => {
    const text = settingsErrorText("io error: broken pipe (os error 99)", null);
    expect(text).not.toContain("os error");
    expect(text).toBe(i18n.global.t("failure.generic"));
  });

  // ja: APIキーが空のまま保存すると、入力を促す文を表示する
  it("asks for the API key when it is empty", () => {
    expect(settingsErrorText("empty-api-key", "saveApiKey")).toBe(i18n.global.t("settings.agent.apiKeyEmpty"));
  });

  // ja: エラーが無いときは、設定ダイアログにエラーの文を表示しない
  it("shows nothing without an error", () => {
    expect(settingsErrorText(null, "save")).toBe("");
  });
});
