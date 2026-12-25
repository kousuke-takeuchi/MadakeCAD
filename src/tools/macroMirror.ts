// 回路マクロを左右反転した写しを作る (配置中の X / Y キー)。
// マクロの座標は基準点からの相対なので、基準点を通る縦の軸で裏返す。上下反転は、この写しを
// 180度回して置くのと同じなので、ここでは左右反転だけを扱う (配置中のシンボルと同じ決まり)。
import type { Command, Macro } from "../ipc";
import { transformEntity, type Transform } from "./connectedTransform";

const FLIP: Transform = { kind: "mirror_x", pivot: { x: 0, y: 0 } };

function mirrorCommands(commands: Command[]): Command[] {
  return commands.map((c) => {
    if (c.type !== "add_entity") return c;
    return { ...c, entity: transformEntity(c.entity, FLIP) ?? c.entity };
  });
}

/**
 * マクロを左右反転した写し。既定のコマンド列と全バリアントを反転する。
 * 要素のid・プレースホルダ・値セットはそのままなので、値セットの行き先と芯線の割当は保たれる。
 * 元のマクロは書き換えない。
 */
export function mirrorMacro(macro: Macro): Macro {
  return {
    ...macro,
    commands: mirrorCommands(macro.commands),
    variants: macro.variants.map((v) => ({ ...v, commands: mirrorCommands(v.commands) })),
  };
}
