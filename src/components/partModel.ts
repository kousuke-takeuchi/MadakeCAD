// 部品の3Dモデルのパスの扱い (画面29)。表示と入力の検査だけを持つ。

/** FreeCADアドオンが挿入できる拡張子 (`madakecad_link/linking.py`と同じ。一致はテストで固定)。 */
export const MODEL_EXTENSIONS = ["step", "stp", "iges", "igs", "brep", "brp", "FCStd"];

export type ModelPathError = "format" | "relative";

/**
 * 登録できないパスの理由。空欄は登録の解除なので誤りにしない。
 * FreeCADアドオンは保存されたパスをそのまま読むため、絶対パスだけを受け付ける。
 */
export function modelPathError(path: string): ModelPathError | null {
  if (!path) return null;
  const lower = path.toLowerCase();
  if (!MODEL_EXTENSIONS.some((e) => lower.endsWith(`.${e.toLowerCase()}`))) return "format";
  // POSIXの "/..."、Windowsの "C:\..." と "\\server\..."
  return /^(\/|[a-z]:[\\/]|\\\\)/i.test(path) ? null : "relative";
}

/** パスの最後の部分 (区切りは / と \ の両方)。 */
export function modelFileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}
