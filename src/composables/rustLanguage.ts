// Rust が作る文章 (検証の指摘、回路計算の前提など) の言語。
import { i18n } from "../i18n";

/** 日本語の表示では日本語、ほかの表示言語では英語。 */
export const rustLanguage = (): "ja" | "en" => (i18n.global.locale.value === "ja" ? "ja" : "en");

/** 文章を含む結果を頼む。待つ間に文章の言語が変わったら、新しい言語で頼み直す。 */
export async function inRustLanguage<T>(ask: () => Promise<T>): Promise<T> {
  for (;;) {
    const asked = rustLanguage();
    try {
      const answer = await ask();
      if (asked === rustLanguage()) return answer;
    } catch (e) {
      if (asked === rustLanguage()) throw e;
    }
  }
}
