// 実行環境の判定 (OSの修飾キー、システムの言語)。画面の文言はここを通して環境に合わせる。
// 判定は引数で受ける純関数にしてあり、`hostEnvironment()`だけがブラウザの`navigator`を読む。

import { SUPPORTED_LOCALES, type Locale } from "./locales";

export interface HostEnvironment {
  /** macOS / iOS か (修飾キーがCmd)。それ以外 (Windows / Linux) はCtrl。 */
  apple: boolean;
  /** システムの言語の優先順 (BCP 47)。 */
  languages: readonly string[];
}

/** `navigator`の内容から実行環境を読む。 */
export function environmentOf(nav: {
  platform?: string;
  userAgent?: string;
  language?: string;
  languages?: readonly string[];
}): HostEnvironment {
  const id = `${nav.platform ?? ""} ${nav.userAgent ?? ""}`;
  const languages = nav.languages?.length ? nav.languages : nav.language ? [nav.language] : [];
  return { apple: /Mac|iPhone|iPad|iPod/i.test(id), languages };
}

/**
 * このアプリが動いている環境。テストの実行中は、実行するOSや言語で結果が変わらないように
 * 「macOS・英語」に固定する (環境ごとの挙動は`environmentOf`と各関数の引数でテストする)。
 */
export function hostEnvironment(): HostEnvironment {
  if (import.meta.env?.MODE === "test" || typeof navigator === "undefined") {
    return { apple: true, languages: ["en"] };
  }
  return environmentOf(navigator);
}

/**
 * システムの言語の優先順から、実装済みロケールを選ぶ (`ja-JP` → `ja`、`zh-Hans-CN` → `zh`)。
 * 実装済みの言語が1つも無ければ英語。
 */
export function systemLocale(languages: readonly string[]): Locale {
  for (const tag of languages) {
    const primary = tag.trim().toLowerCase().split(/[-_]/)[0];
    if ((SUPPORTED_LOCALES as readonly string[]).includes(primary)) return primary as Locale;
  }
  return "en";
}

/**
 * 文言の中のショートカット表記をOSに合わせる。カタログは`Cmd+Z`の形で書き、
 * macOS以外では`Ctrl+Z`と表示する。
 */
export function shortcutText(text: string, apple: boolean): string {
  return apple ? text : text.replace(/\bCmd\+/g, "Ctrl+");
}
