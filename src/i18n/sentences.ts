import { i18n } from "./index";

/** 続けて表示する文をつなぐ。日本語と中国語は間を空けず、ほかの言語は空白を1つ入れる。空の文は飛ばす。 */
export function joinSentences(sentences: readonly string[]): string {
  const locale = String(i18n.global.locale.value);
  return sentences.filter(Boolean).join(locale === "ja" || locale === "zh" ? "" : " ");
}
