/** 日本語入力の変換中のキーか。WebKitは変換を確定するEnterを`isComposing=false`、keyCode 229で届ける。 */
export function isComposingKey(ev: Pick<KeyboardEvent, "isComposing" | "keyCode">): boolean {
  return ev.isComposing || ev.keyCode === 229;
}
