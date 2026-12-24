// 作図領域の浮き入力カードを最小化しているか。初回は最小化 (表題欄に重ねない)。
const KEY = "madake.chatCard.minimized";

type CardStorage = Pick<Storage, "getItem" | "setItem">;

export function loadCardMinimized(storage: CardStorage | undefined = globalThis.localStorage): boolean {
  try {
    return storage?.getItem(KEY) !== "false";
  } catch {
    return true;
  }
}

export function saveCardMinimized(minimized: boolean, storage: CardStorage | undefined = globalThis.localStorage) {
  try {
    storage?.setItem(KEY, String(minimized));
  } catch {
    // 保存できなくても、この起動中の状態はそのまま使える
  }
}
