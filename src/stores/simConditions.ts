// シミュレーションの条件 (属性の置き換え、操作、開路、短絡) の入力を読む (デザイン: MadakeCAD.pen「シミュレーション結果パネル」の条件バー)。

/** 入力1行を読んだ結果。 */
export type SimCondition =
  | { kind: "set"; reference: string; attr: string; value: string }
  | { kind: "short"; net: string }
  | { kind: "operate"; references: string[] }
  | { kind: "open_switch"; references: string[] };

/** 読めなかったとき。 */
export interface SimConditionError {
  kind: "error";
}

/**
 * 条件の入力を読む。`参照記号.属性=値` は属性の置き換え、`短絡 ネット名` (または `short ネット名`) は短絡、
 * `操作 参照記号` (`operate`) と `開路 参照記号` (`open`) は部品の状態 (参照記号はカンマで複数指定できる)。
 * 前後と区切りの空白は無視する。どの形でもなければ error。
 */
export function parseSimCondition(text: string): SimCondition | SimConditionError {
  // 全角の英数字・記号 (日本語入力の ． ＝ など) は半角にそろえてから読む
  const s = text.normalize("NFKC").trim();
  const short = /^(?:短絡|short)\s+(\S+)$/i.exec(s);
  if (short) return { kind: "short", net: short[1] };
  const state = /^(操作|operate|開路|open)\s+(.+)$/i.exec(s);
  if (state) {
    const references = state[2].split(/[,、]/).map((r) => r.trim());
    if (references.some((r) => r === "" || /\s/.test(r))) return { kind: "error" };
    return { kind: /^(操作|operate)$/i.test(state[1]) ? "operate" : "open_switch", references };
  }
  const set = /^([^.=\s]+)\s*\.\s*([^=\s]+)\s*=\s*(\S.*)$/.exec(s);
  if (set) return { kind: "set", reference: set[1], attr: set[2], value: set[3].trim() };
  return { kind: "error" };
}
