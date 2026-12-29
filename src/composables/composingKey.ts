/** 日本語入力の変換中のキーか。WebKitは変換を確定するEnterを`isComposing=false`、keyCode 229で届ける。 */
export function isComposingKey(ev: Pick<KeyboardEvent, "isComposing" | "keyCode">): boolean {
  return ev.isComposing || ev.keyCode === 229;
}

/**
 * 入力欄のEnterで`run`を実行する (`@keydown.enter`から呼ぶ)。変換を確定するEnterと、押し続けたときの
 * 繰り返しでは実行しない。`keyup`では変換を確定したEnterと区別できないため、`keydown`で受ける。
 */
export function onEnter(ev: Event, run: () => unknown): void {
  const key = ev as KeyboardEvent;
  if (!isComposingKey(key) && !key.repeat) run();
}
