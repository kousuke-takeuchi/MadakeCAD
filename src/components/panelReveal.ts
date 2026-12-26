/** 下部のパネルの見える位置。パネルが並んで収まらないとき、いま開いた (実行した) パネルまでスクロールする。 */

/** パネルの状態を表す番号。閉じている間と実行中は null、開いている間は実行の番号。 */
export type RevealKey = number | null;

export function revealKey(open: boolean, run = 0, running = false): RevealKey {
  return open && !running ? run : null;
}

/** 見える位置へ動かすパネルの番目。開いたとき、または実行が終わったときだけ選ぶ。 */
export function panelToReveal(before: readonly RevealKey[], after: readonly RevealKey[]): number | null {
  const i = after.findIndex((key, n) => key !== null && key !== before[n]);
  return i < 0 ? null : i;
}
