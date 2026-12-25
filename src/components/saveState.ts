// タイトルバーの文書名と保存状態。未保存の確認ダイアログも同じ文書名を使う。

export type SaveState = "saved" | "unsaved" | "autosaved" | "failed";

/**
 * 保存状態。未保存の変更があれば`unsaved` (直前の保存に失敗していれば`failed`、いまの内容を
 * 自動保存できていれば`autosaved`)、ファイルを開いていて変更が無ければ`saved`。
 * 一度も保存していない空の図面は、表示する状態が無いのでnull。
 */
export function saveStateOf(
  path: string | null,
  dirty: boolean,
  { failed = false, autosaved = false } = {},
): SaveState | null {
  if (dirty && failed) return "failed";
  if (dirty) return autosaved ? "autosaved" : "unsaved";
  return path ? "saved" : null;
}

/** 文書名: 開いているファイル名、無ければ「<プロジェクト名>.mdkproj」。 */
export function documentName(
  fileName: string | null,
  projectName: string | undefined,
  untitled: string,
): string {
  return fileName ?? `${projectName || untitled}.mdkproj`;
}
