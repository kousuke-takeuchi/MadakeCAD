// 実装済みロケールの一覧。カタログの追加時はsrc/locales/へ置き、ここと`index.ts`の`messages`に足す
// (設定の言語ドロップダウンはこの配列から自動で増える。翻訳者向け手順: docs/internal/specs/i18n.md §6)。

export const SUPPORTED_LOCALES = ["en", "ja", "zh", "es", "fr", "de"] as const;
export type Locale = (typeof SUPPORTED_LOCALES)[number];
