// UI多言語対応の仕様テスト (docs/internal/specs/i18n.md)。
import { describe, expect, it } from "vitest";
import { SUPPORTED_LOCALES, resolveLocale, i18n } from "./index";
import en from "../locales/en.json";
import ja from "../locales/ja.json";
import zh from "../locales/zh.json";
import es from "../locales/es.json";
import fr from "../locales/fr.json";
import de from "../locales/de.json";
import { CONNECTOR_KINDS } from "../canvas/connector";

/** 実装済みカタログ (ロケール → カタログ)。 */
const CATALOGS: Record<string, Record<string, unknown>> = { en, ja, zh, es, fr, de };

/** カタログのキーを "a.b.c" 形式で列挙する。 */
function keysOf(obj: Record<string, unknown>, prefix = ""): string[] {
  return Object.entries(obj).flatMap(([key, value]) => {
    const path = prefix ? `${prefix}.${key}` : key;
    return value !== null && typeof value === "object"
      ? keysOf(value as Record<string, unknown>, path)
      : [path];
  });
}

function valueAt(catalog: Record<string, unknown>, key: string): unknown {
  return key.split(".").reduce<unknown>((o, k) => (o as Record<string, unknown>)[k], catalog);
}

/** パターンに当たる文を "ロケール: キー" の形で列挙する。 */
function valuesMatching(pattern: RegExp, locales = Object.keys(CATALOGS)): string[] {
  return locales.flatMap((locale) =>
    keysOf(CATALOGS[locale])
      .filter((key) => pattern.test(String(valueAt(CATALOGS[locale], key))))
      .map((key) => `${locale}: ${key}`),
  );
}

/** 文字列中の名前付きプレースホルダ (`{count}` 等) を昇順で列挙する。 */
function placeholdersOf(text: string): string[] {
  return (text.match(/\{[a-zA-Z_]+\}/g) ?? []).sort();
}

/** カタログの元のテキスト。`import`した値では、2つ書いたキーの片方がもう消えている。 */
const CATALOG_SOURCES = import.meta.glob<string>("../locales/*.json", { query: "?raw", import: "default", eager: true });
const SCREEN_SOURCES = import.meta.glob<string>("../**/*.{vue,ts}", { query: "?raw", import: "default", eager: true });

/** 整形済みJSONの中で、同じ階層に2回以上あるキーを "a.b" 形式で列挙する (1行に1キーが前提)。 */
function duplicateKeysOf(json: string): string[] {
  const stack: { name: string; seen: Set<string> }[] = [];
  const found: string[] = [];
  let pending = "";
  for (const line of json.split("\n")) {
    const key = /^\s*"([^"]+)"\s*:/.exec(line)?.[1];
    const level = stack[stack.length - 1];
    if (key !== undefined && level) {
      if (level.seen.has(key)) found.push([...stack.slice(1).map((s) => s.name), key].join("."));
      level.seen.add(key);
      pending = key;
    }
    if (/\{\s*$/.test(line)) stack.push({ name: pending, seen: new Set() });
    else if (/^\s*\}/.test(line)) stack.pop();
  }
  return found;
}

/** ソースが文字列で直接書いている文言のキー。`.ts`の`t`は接頭辞つきの補助関数のことがあるので`i18n.global.t`だけを見る。 */
function namedKeysOf(path: string, source: string): string[] {
  const call = path.endsWith(".vue")
    ? /\bt\(\s*["']([\w.]*\w)["']\s*[,)]/g
    : /i18n\.global\.t\(\s*["']([\w.]*\w)["']\s*[,)]/g;
  return [...source.matchAll(call)].map((m) => m[1]);
}

describe("i18n", () => {
  // ja: 英語のシステムでは英語で起動し、訳のない文言も英語で表示する
  it("starts in English on an English system and falls back to English", () => {
    expect(i18n.global.locale.value).toBe("en");
    expect(i18n.global.fallbackLocale.value).toBe("en");
  });

  // ja: どのカタログでも、ショートカットは「Cmd+Z」の形で書く(表示のときにOSの修飾キーへ置き換える。「⌘」「Ctrl+」「Strg+」の直書きは不可)
  it("writes shortcuts as Cmd+key in every catalog so they can follow the platform", () => {
    for (const [locale, catalog] of Object.entries(CATALOGS)) {
      for (const key of keysOf(catalog)) {
        expect(String(valueAt(catalog, key)), `${locale}: ${key}`).not.toMatch(/⌘|⇧|Ctrl\s?\+|Strg\s?\+/);
      }
    }
  });

  // ja: どの言語の画面の文にも、長いダッシュ(em dash)を使わない(見出しは「: 」で区切る)
  it("uses no em dash in any catalog", () => {
    expect(valuesMatching(/\u2014/)).toEqual([]);
  });

  // ja: どの言語の画面の文にも、言葉の代わりの記号(✓、⚡、✕)を使わない
  it("uses no symbol in place of a word in any catalog", () => {
    expect(valuesMatching(/[✓⚡✕]/)).toEqual([]);
  });

  // ja: どの言語の画面にも、内部の名前(ツール名、属性名、Command、ERC)を表示しない
  it("shows no internal identifier in any catalog", () => {
    expect(
      valuesMatching(/connect_cable|update_entity|symbol_id|terminal_kind|terminal_numbers|revision_block|\bCommand\b|\bERC\b/),
    ).toEqual([]);
  });

  // ja: 日本語の画面は用語集の語を使う(接続点、部品、文字、元に戻す。ジャンクションやエンティティは使わない)
  it("uses the glossary words in Japanese", () => {
    const banned = /ジャンクション|エンティティ|コンポーネント|ワイヤーカラー|(?<!コン)テキスト|\bundo\b|\bredo\b|編集コマンド/;
    expect(valuesMatching(banned, ["ja"])).toEqual([]);
  });

  // ja: 日本語の画面で「チェック」と言うのは端子台チェックとチェックマークだけで、ほかは「検証」と言う
  it("says 検証 rather than チェック except for the terminal block check", () => {
    const hits = valuesMatching(/チェック(?!マーク)/, ["ja"]).filter((hit) => !hit.startsWith("ja: terminals."));
    expect(hits).toEqual([]);
  });

  // ja: 更新の説明文は「です・ます」で書く
  it("writes the update explanations in polite Japanese", () => {
    for (const text of [ja.updates.autoCheckDesc, ja.updates.manualHint]) {
      for (const sentence of text.split("。").filter(Boolean)) expect(sentence).toMatch(/(ます|です|ません|ください)$/);
    }
  });

  // ja: テンプレートのフォルダを開くボタンは、ファイルの読み込みではなく「フォルダを開く」と書く
  it("labels the template buttons as opening a folder", () => {
    expect(ja.templates.addUser).toBe("テンプレートのフォルダを開く");
    expect(ja.frameTemplates.addUser).toBe("図枠テンプレートのフォルダを開く");
    expect(en.frameTemplates.addUser).not.toContain("JSON");
  });

  // ja: ブロックのピン表の説明は、編集中のブロックのピッチと外形の刻み(5mmまたは2.5mm)を表示する
  it("shows the pin pitch and size step of the edited block", () => {
    for (const [locale, catalog] of Object.entries(CATALOGS)) {
      const texts = catalog.blockEditor as Record<string, string>;
      expect(texts.pinTableHint, locale).toContain("{pitch}");
      expect(texts.width, locale).toContain("{step}");
      expect(texts.height, locale).toContain("{step}");
    }
  });

  // ja: 言語をまだ選んでいない設定(空)はシステムの言語で表示し、日本語のシステムでは日本語になる
  it("follows the system language while no language has been chosen", () => {
    expect(resolveLocale("", ["ja-JP", "en-US"])).toBe("ja");
    expect(resolveLocale(null, ["fr-FR"])).toBe("fr");
    expect(resolveLocale("  ", ["ko-KR"])).toBe("en");
  });

  // ja: 設定で選んだ言語は、システムの言語より優先する
  it("prefers the chosen language over the system language", () => {
    expect(resolveLocale("en", ["ja-JP"])).toBe("en");
    expect(resolveLocale("de", ["ja-JP"])).toBe("de");
  });

  // ja: 設定の言語が未対応の値なら、システムの言語にかかわらず英語で表示する
  it("shows English for an unsupported language setting", () => {
    expect(resolveLocale("xx", ["ja-JP"])).toBe("en");
  });

  // ja: 実装済みロケールは英語・日本語・中国語・スペイン語・フランス語・ドイツ語の6つ
  it("ships English, Japanese, Chinese, Spanish, French and German catalogs", () => {
    expect(SUPPORTED_LOCALES).toEqual(["en", "ja", "zh", "es", "fr", "de"]);
    for (const locale of SUPPORTED_LOCALES) expect(Object.keys(CATALOGS)).toContain(locale);
  });

  // ja: 全ロケールのカタログは英語とキーが完全に一致する(訳し漏れ・余分なキーをCIで検出)
  it("keeps every catalog key-identical to the English one", () => {
    const expected = keysOf(en).sort();
    for (const [locale, catalog] of Object.entries(CATALOGS)) {
      expect(keysOf(catalog).sort(), locale).toEqual(expected);
    }
  });

  // ja: カタログの同じ階層に同じ名前のキーを2つ書けない(後の定義が前の文言を消し、画面にキー名が出るのを防ぐ)
  it("rejects a key defined twice at the same level of a catalog", () => {
    for (const [path, text] of Object.entries(CATALOG_SOURCES)) {
      expect(duplicateKeysOf(text), path).toEqual([]);
    }
  });

  // ja: 画面が使う文言は必ずカタログにある(文言の代わりにキー名が表示されない)
  it("has a text for every message a screen names", () => {
    const keys = new Set(keysOf(en));
    const missing = Object.entries(SCREEN_SOURCES)
      .filter(([path]) => !path.includes(".test."))
      .flatMap(([path, text]) => namedKeysOf(path, text).filter((key) => !keys.has(key)).map((key) => `${path}: ${key}`));
    expect(missing).toEqual([]);
  });

  // ja: どのカタログでも文字列は空にできない(キーだけ足して訳し忘れることを防ぐ)
  it("rejects empty strings in any catalog", () => {
    for (const [locale, catalog] of Object.entries(CATALOGS)) {
      for (const key of keysOf(catalog)) {
        const value = valueAt(catalog, key);
        expect(value, `${locale}: ${key}`).toBeTypeOf("string");
        expect((value as string).trim().length, `${locale}: ${key}`).toBeGreaterThan(0);
      }
    }
  });

  // ja: カタログの文字列はすべて表示できる(`@`などの記号は書き方を誤ると画面が真っ白になる)
  it("compiles every message in every catalog", () => {
    const original = i18n.global.locale.value;
    try {
      for (const locale of SUPPORTED_LOCALES) {
        i18n.global.locale.value = locale;
        for (const key of keysOf(locale === "ja" ? ja : en)) {
          expect(() => i18n.global.t(key), `${locale}: ${key}`).not.toThrow();
        }
      }
    } finally {
      i18n.global.locale.value = original;
    }
  });

  // ja: 翻訳は英語と同じ名前付きプレースホルダを持つ(`{count}`の欠落・綴り違いを検出)
  it("keeps the same named placeholders as English in every translation", () => {
    for (const [locale, catalog] of Object.entries(CATALOGS)) {
      for (const key of keysOf(en)) {
        expect(placeholdersOf(valueAt(catalog, key) as string), `${locale}: ${key}`).toEqual(
          placeholdersOf(valueAt(en, key) as string),
        );
      }
    }
  });

  // ja: 複数形の文(`|`区切り)は英語と同じ数の形を持つ
  it("keeps the same number of plural forms as English in every translation", () => {
    for (const [locale, catalog] of Object.entries(CATALOGS)) {
      for (const key of keysOf(en)) {
        const enForms = (valueAt(en, key) as string).split("|").length;
        expect((valueAt(catalog, key) as string).split("|").length, `${locale}: ${key}`).toBe(
          enForms,
        );
      }
    }
  });

  // ja: コネクタの13種類はどれも全ロケールに表示名がある (ピン表エディタの選択肢)
  it("names every connector kind in every locale", () => {
    for (const [locale, catalog] of Object.entries(CATALOGS)) {
      const names = ((catalog.blockEditor as Record<string, unknown>).connector ?? {}) as Record<string, unknown>;
      for (const kind of CONNECTOR_KINDS) {
        expect(typeof names[kind], `${locale}: ${kind}`).toBe("string");
      }
    }
  });

  // ja: 言語名は各言語の自称で表示される(英語に翻訳しない)
  it("shows each language name as its own endonym", () => {
    for (const [locale, catalog] of Object.entries(CATALOGS)) {
      expect((catalog.language as Record<string, string>).ja, locale).toBe("日本語");
      expect((catalog.language as Record<string, string>).de, locale).toBe("Deutsch");
    }
  });

  // ja: 言語タグは大文字・余白があっても解決でき、未知の値は英語になる
  it("resolves language tags leniently and falls back to English for unknown values", () => {
    expect(resolveLocale("ja")).toBe("ja");
    expect(resolveLocale(" JA ")).toBe("ja");
    expect(resolveLocale("de")).toBe("de");
    expect(resolveLocale("pt")).toBe("en");
  });
});
