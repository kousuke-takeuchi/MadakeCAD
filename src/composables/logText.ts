/** ステータスバーの文から、先頭のコマンド名風の英大文字 (SIM, AGENT, INSERT など) を取り除く。 */
export function stripCommandPrefix(line: string): string {
  return line.replace(/^[A-Z]{3,}\s{2,}/, "");
}
