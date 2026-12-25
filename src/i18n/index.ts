// UI多言語対応の入口 (仕様: docs/internal/specs/i18n.md)。
// 初回はシステムの言語 (未対応なら英語)、フォールバック=英語。利用者が設定で言語を選んだあとは
// アプリ設定の`language`に従い、変更は即時反映される(再起動不要)。
import { createI18n } from "vue-i18n";
import en from "../locales/en.json";
import ja from "../locales/ja.json";
import zh from "../locales/zh.json";
import es from "../locales/es.json";
import fr from "../locales/fr.json";
import de from "../locales/de.json";

import { SUPPORTED_LOCALES, type Locale } from "./locales";
import { hostEnvironment, shortcutText, systemLocale } from "./platform";

export { SUPPORTED_LOCALES, type Locale };

const host = hostEnvironment();

/**
 * 設定の言語タグを実装済みロケールへ解決する。空 (利用者がまだ言語を選んでいない) は
 * システムの言語、未知の値は英語。
 */
export function resolveLocale(
  language: string | null | undefined,
  systemLanguages: readonly string[] = host.languages,
): Locale {
  const tag = (language ?? "").trim().toLowerCase();
  if (tag === "") return systemLocale(systemLanguages);
  return (SUPPORTED_LOCALES as readonly string[]).includes(tag) ? (tag as Locale) : "en";
}

export const i18n = createI18n({
  legacy: false,
  locale: systemLocale(host.languages),
  fallbackLocale: "en",
  messages: { en, ja, zh, es, fr, de },
  // 全ての文言で、ショートカットの修飾キーをOSの表記にする (カタログは`Cmd+Z`の形で書く)
  postTranslation: (text) => (typeof text === "string" ? shortcutText(text, host.apple) : text),
});

/** アクティブなUI言語を切り替える(設定の読込時・変更時に呼ぶ)。 */
export function setLocale(language: string | null | undefined): void {
  i18n.global.locale.value = resolveLocale(language);
}
