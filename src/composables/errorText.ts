// 内部のエラー文字列を、利用者に見せる1文へ直す。元の文字列はログ (`ui.log`) だけに残す。
// 判定の元はRust側の`CoreError` / `std::io::Error` / KiCad・DXF読み込みのDisplay表記。

import { i18n } from "../i18n";

export type ErrorKind =
  | "notFound"
  | "permission"
  | "diskFull"
  | "inUse"
  | "newerFormat"
  | "invalidContent"
  | "historyBroken"
  | "drawingReplaced"
  | "projectExtension"
  | "generic";

/** 失敗した操作の向き。同じ原因でも、読み取りと書き込みで案内する対処が違う。 */
export type FileOperation = "read" | "write";

/** `std::io::Error`の末尾に付くOSのエラー番号 (無ければnull)。 */
export function osErrorCode(message: string): number | null {
  const match = /os error (\d+)/i.exec(message);
  return match ? Number(match[1]) : null;
}

/** OSのエラー番号ごとの原因 (macOS / Linux / Windows)。 */
const OS_ERROR_KINDS: Record<number, ErrorKind> = {
  1: "permission",
  2: "notFound",
  3: "notFound",
  5: "permission",
  13: "permission",
  16: "inUse",
  19: "permission",
  26: "inUse",
  28: "diskFull",
  30: "permission",
  32: "inUse",
  33: "inUse",
  39: "diskFull",
  69: "diskFull",
  112: "diskFull",
};

const TEXT_KINDS: [RegExp, ErrorKind][] = [
  [/undo history is broken/i, "historyBroken"],
  [/図面が別のものに置き換わった/, "drawingReplaced"],
  [/拡張子 \.\w+ のファイルには保存できません/, "projectExtension"],
  [/uses project format \d+/i, "newerFormat"],
  [/no such file|file not found|cannot find the (file|path)|\bnotfound\b|ファイルが見つかりません/i, "notFound"],
  [/permission denied|access is denied|read-only file system|読み取り専用です/i, "permission"],
  [/no space left|disk (is )?full|quota exceeded/i, "diskFull"],
  [/being used by another process|resource busy|text file busy/i, "inUse"],
  [
    /serialization error|valid utf-8|invalid json|S式の構文エラー|kicad_schではありません|DXFの構文エラー|DXFファイルではありません|線番の表にありません/i,
    "invalidContent",
  ],
];

/** エラー文字列から原因を見分ける。分からなければ`generic`。 */
export function errorKindOf(message: string): ErrorKind {
  const code = osErrorCode(message);
  // 番号5はWindowsではアクセス拒否、macOS / Linuxでは入出力エラー
  if (code !== null && OS_ERROR_KINDS[code] && !/input\/output error/i.test(message)) {
    return OS_ERROR_KINDS[code];
  }
  return TEXT_KINDS.find(([pattern]) => pattern.test(message))?.[1] ?? "generic";
}

/** 利用者に見せる1文。内部のパス・ID・英語の理由は含めない。 */
export function errorText(e: unknown, operation: FileOperation): string {
  const t = i18n.global.t;
  const kind = errorKindOf(String(e));
  if (kind === "notFound" || kind === "permission") {
    return t(`failure.${kind}${operation === "read" ? "Read" : "Write"}`);
  }
  // 書き込みの失敗に「ファイルの内容を読み取れない」は当てはまらない
  if (operation === "write" && (kind === "newerFormat" || kind === "invalidContent")) return t("failure.generic");
  return t(`failure.${kind}`);
}

/**
 * ダイアログの中に出す文。入力の誤り (`invalid command: 3行目: 列数が…`) は、
 * どこを修正すればよいかを書いた説明なので、接頭辞だけを外してそのまま見せる。
 */
export function inlineErrorText(e: unknown, operation: FileOperation): string {
  const message = String(e);
  const detail = /^(?:Error: )?invalid command: ([\s\S]+)$/.exec(message)?.[1];
  return detail && errorKindOf(message) === "generic" ? detail : errorText(message, operation);
}

/** 設定ストアの操作のうち、失敗すると`error`に理由が入るもの。 */
export type SettingsOperation = "load" | "save" | "saveApiKey" | "clearApiKey" | "loadProviderStatus";

const SETTINGS_FAILURE_KEYS: Record<SettingsOperation, string> = {
  load: "failure.settingsLoad",
  save: "failure.settingsSave",
  saveApiKey: "failure.apiKeySave",
  clearApiKey: "failure.apiKeyRemove",
  loadProviderStatus: "failure.providerStatus",
};

export function isSettingsOperation(name: string): name is SettingsOperation {
  return Object.prototype.hasOwnProperty.call(SETTINGS_FAILURE_KEYS, name);
}

/**
 * 設定ダイアログに出す文。設定には保存先を選ぶ欄が無いため、ファイルの失敗の文は使わず、
 * 失敗した操作ごとの文を出す。ストアの合図`empty-api-key`は入力を促す文にする。
 * 操作が分からないときは一般の文にする (元の文字列はログに残す)。
 */
export function settingsErrorText(error: string | null, operation: SettingsOperation | null): string {
  if (!error) return "";
  const t = i18n.global.t;
  if (error === "empty-api-key") return t("settings.agent.apiKeyEmpty");
  return t(operation ? SETTINGS_FAILURE_KEYS[operation] : "failure.generic");
}
