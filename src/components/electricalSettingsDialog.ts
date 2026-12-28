// 「電気の設定...」(画面42) を開く入口。画面42のダイアログができたら、ここで開く関数を返す。

/** 「電気の設定」を開く関数。ダイアログがない間は null で、呼び出し側はボタンを表示しない。 */
export function electricalSettingsOpener(): (() => void) | null {
  return null;
}
