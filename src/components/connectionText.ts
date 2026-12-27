// 接続の表示に使う文字。
import type { ConnectionInfo, EndKind } from "../ipc";

export const END_KINDS: EndKind[] = ["none", "ferrule", "twin_ferrule", "ring", "fork", "pin", "other"];

type Translate = (key: string) => string;

/** 「電線、芯」の欄: 芯があれば芯、無ければ線色と線径。 */
export function conductorText(row: Pick<ConnectionInfo, "cores" | "colors" | "sqs">, t: Translate): string {
  if (row.cores.length) return row.cores.join(", ");
  const colors = row.colors.map((c) => {
    const key = `properties.colors.${c}`;
    const name = t(key);
    return name === key ? c : name;
  });
  const sizes = row.sqs.length ? `${row.sqs.join("/")} sq` : "";
  return [colors.join("/"), sizes].filter(Boolean).join(" ");
}
