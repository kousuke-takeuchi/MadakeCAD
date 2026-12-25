// 実行環境に合わせた文言の仕様: ショートカットの修飾キーと、初回の表示言語。
import { describe, expect, it } from "vitest";
import { environmentOf, hostEnvironment, shortcutText, systemLocale } from "./platform";

describe("shortcut labels", () => {
  // ja: macOSでは、ショートカットを「Cmd+Z」のように表示する
  it("shows shortcuts with Cmd on macOS", () => {
    expect(shortcutText("元に戻す (Cmd+Z)", true)).toBe("元に戻す (Cmd+Z)");
  });

  // ja: WindowsとLinuxでは、同じショートカットを「Ctrl+Z」のように表示する
  it("shows the same shortcuts with Ctrl on Windows and Linux", () => {
    expect(shortcutText("元に戻す (Cmd+Z)", false)).toBe("元に戻す (Ctrl+Z)");
    expect(shortcutText("やり直し (Cmd+Shift+Z)", false)).toBe("やり直し (Ctrl+Shift+Z)");
  });

  // ja: 1つの文にショートカットが複数あっても、すべてOSの表記になる
  it("converts every shortcut in one message", () => {
    expect(shortcutText("Cmd+N / Cmd+O / Cmd+S", false)).toBe("Ctrl+N / Ctrl+O / Ctrl+S");
  });

  // ja: ショートカットを含まない文は、どのOSでも変わらない
  it("leaves text without shortcuts unchanged", () => {
    expect(shortcutText("保存しました", false)).toBe("保存しました");
  });
});

describe("host environment", () => {
  // ja: macOSとiPadはCmdを使う環境、WindowsとLinuxはCtrlを使う環境と判定する
  it("treats macOS and iPad as Cmd platforms and Windows and Linux as Ctrl platforms", () => {
    expect(environmentOf({ platform: "MacIntel" }).apple).toBe(true);
    expect(environmentOf({ platform: "", userAgent: "Mozilla/5.0 (iPad; CPU OS 17_0)" }).apple).toBe(true);
    expect(environmentOf({ platform: "Win32" }).apple).toBe(false);
    expect(environmentOf({ platform: "Linux x86_64" }).apple).toBe(false);
  });

  // ja: システムの言語は優先順の一覧で読み、一覧が無ければ単独の言語を使う
  it("reads the system languages in order of preference", () => {
    expect(environmentOf({ languages: ["ja-JP", "en-US"], language: "ja-JP" }).languages).toEqual(["ja-JP", "en-US"]);
    expect(environmentOf({ language: "de-DE" }).languages).toEqual(["de-DE"]);
    expect(environmentOf({}).languages).toEqual([]);
  });

  // ja: テストの実行中は、実行するOSや言語にかかわらずmacOS・英語として扱う
  it("is fixed to macOS and English while tests run", () => {
    expect(hostEnvironment()).toEqual({ apple: true, languages: ["en"] });
  });
});

describe("system language", () => {
  // ja: 日本語のシステムでは、初回から日本語で表示する
  it("starts in Japanese on a Japanese system", () => {
    expect(systemLocale(["ja-JP", "en-US"])).toBe("ja");
    expect(systemLocale(["ja"])).toBe("ja");
  });

  // ja: 地域や文字の指定が付いた言語は、言語の部分だけで選ぶ
  it("matches on the language part of a regional tag", () => {
    expect(systemLocale(["zh-Hans-CN"])).toBe("zh");
    expect(systemLocale(["fr_CA"])).toBe("fr");
    expect(systemLocale(["DE-at"])).toBe("de");
  });

  // ja: 最優先の言語が未対応なら、次に優先する対応済みの言語で表示する
  it("falls through to the next preferred language that is supported", () => {
    expect(systemLocale(["ko-KR", "es-ES", "en-US"])).toBe("es");
  });

  // ja: 対応済みの言語が1つも無いシステムでは、英語で表示する
  it("starts in English when no system language is supported", () => {
    expect(systemLocale(["ko-KR", "pt-BR"])).toBe("en");
    expect(systemLocale([])).toBe("en");
  });
});
