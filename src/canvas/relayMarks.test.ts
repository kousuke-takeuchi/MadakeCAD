import { describe, expect, it } from "vitest";
import type { Sheet, SymbolDef, SymbolInstance, Wire } from "../ipc";
import { symbolBounds, transformLocal } from "./dynamicSymbol";
import { COIL_LOCATION_VGAP, coilLocationAt, contactMapOrigin, functionLabelPlacement, wireRects } from "./relayMarks";
import { CONTACT_MAP_FONT, CONTACT_MAP_GAP } from "./relayXref";
import { WIRE_NOTE_FONT } from "./wireNotes";

const contactDef: SymbolDef = {
  id: "relay_contact_no",
  name: "",
  name_ja: "",
  category: "relay",
  ref_prefix: "K",
  primitives: [
    { type: "line", pts: [{ x: -7.5, y: 0 }, { x: -2.5, y: 0 }, { x: 2.5, y: -2.5 }] },
    { type: "line", pts: [{ x: 2.5, y: 0 }, { x: 7.5, y: 0 }] },
  ],
  pins: [
    { number: "1", name: "", at: { x: -7.5, y: 0 }, dir: "left" },
    { number: "2", name: "", at: { x: 7.5, y: 0 }, dir: "right" },
  ],
};
const coilDef: SymbolDef = { ...contactDef, id: "relay_coil" };

function placed(over: Partial<SymbolInstance> = {}): SymbolInstance {
  return {
    id: "s1",
    symbol_id: "relay_contact_no",
    at: { x: 100, y: 100 },
    rotation: 0,
    mirror: false,
    reference: "K1",
    value: "",
    attrs: {},
    ...over,
  } as SymbolInstance;
}

function sheetWithWires(lines: Wire["points"][]): Pick<Sheet, "entities"> {
  const entities: Sheet["entities"] = {};
  lines.forEach((points, i) => {
    entities[`w${i}`] = { kind: "wire", id: `w${i}`, points, color: "red", sq: 0.75 } as Sheet["entities"][string];
  });
  return { entities };
}

const at = (inst: SymbolInstance, wires: Wire["points"][] = []) =>
  coilLocationAt(inst, contactDef, "(/1.B3)", [], WIRE_NOTE_FONT, wireRects(sheetWithWires(wires)));

describe("relayMarks", () => {
  // ja: コイル所在の文字は、接点を回転・ミラーしても、ピンから出る配線に重ならない。
  it("keeps the coil location off the wires of the contact in every orientation", () => {
    for (const rotation of [0, 90, 180, 270]) {
      for (const mirror of [false, true]) {
        for (const label of ["", "自己保持"]) {
          const inst = placed({ rotation, mirror, attrs: { function_label: label } });
          const ends = [-1, 1].map((side) =>
            [7.5, 40].map((d) => transformLocal({ x: side * d, y: 0 }, inst)),
          );
          const p = at(inst, ends);
          // 7文字 × 2mm × 0.6
          const box = { x0: p.x, x1: p.x + 8.4, y0: p.y - CONTACT_MAP_FONT, y1: p.y };
          for (const [a, b] of ends) {
            const apart =
              box.x1 <= Math.min(a.x, b.x) ||
              box.x0 >= Math.max(a.x, b.x) ||
              box.y1 <= Math.min(a.y, b.y) ||
              box.y0 >= Math.max(a.y, b.y);
            expect(apart, `${rotation} ${mirror} ${label}`).toBe(true);
          }
          expect(at(inst)).toEqual(p);
        }
      }
    }
  });

  // ja: 縦向きの接点のコイル所在は、これまでどおり右の中央に置かれる。
  it("keeps the coil location at the right of a vertical contact", () => {
    const p = at(placed({ rotation: 90 }));
    expect(p.x).toBeGreaterThan(100);
    expect(p.y).toBe(100);
  });

  // ja: 接点のすぐ上を別の配線が通るときは、コイル所在は接点の下に置かれる。機能ラベルがあれば、さらにその下に置かれる。
  it("moves the coil location below when another wire passes above the contact", () => {
    const wire = [[{ x: 50, y: 95.5 }, { x: 150, y: 95.5 }]];
    const plain = placed();
    const below = symbolBounds(plain, contactDef).max.y + COIL_LOCATION_VGAP + CONTACT_MAP_FONT;
    expect(at(plain, wire).y).toBe(below);
    const labelled = placed({ attrs: { function_label: "自己保持" } });
    const label = functionLabelPlacement(labelled, contactDef)!;
    expect(at(labelled, wire).y - CONTACT_MAP_FONT).toBeGreaterThanOrEqual(label.at.y);
  });

  // ja: どこも塞がっているときは、注記と重なっても配線に重ならない場所を選ぶ。
  it("prefers a wire note over a wire when every place is taken", () => {
    const inst = placed();
    const free = at(inst);
    const notes = [free, at(inst, [[{ x: 50, y: 95.5 }, { x: 150, y: 95.5 }]])].map((p, i) => ({
      wireId: `n${i}`,
      text: "0.75sq 0.75sq 0.75sq 0.75sq",
      at: { x: p.x - 10, y: p.y },
      align: "left" as const,
    }));
    const walls = sheetWithWires([
      [{ x: 50, y: 106 }, { x: 150, y: 106 }],
    ]);
    const p = coilLocationAt(inst, contactDef, "(/1.B3)", notes, WIRE_NOTE_FONT, wireRects(walls));
    expect(p).toEqual(free);
  });

  // ja: 限時接点とタイマのコイルの注記は、同じ形のリレーの接点、コイルと同じ場所に置かれる。
  it("places the marks of a timer by the same rule as those of a relay", () => {
    const wire = [[{ x: 50, y: 95.5 }, { x: 150, y: 95.5 }]];
    for (const rotation of [0, 90, 180, 270]) {
      for (const symbol_id of ["timer_on_contact_no", "timer_off_contact_nc"]) {
        expect(at(placed({ symbol_id, rotation }), wire)).toEqual(at(placed({ rotation }), wire));
      }
      const relay = placed({ symbol_id: "relay_coil", rotation, attrs: { function_label: "運転" } });
      for (const symbol_id of ["timer_on_coil", "timer_off_coil"]) {
        const timer = { ...relay, symbol_id } as SymbolInstance;
        expect(contactMapOrigin(timer, { ...coilDef, id: symbol_id })).toEqual(contactMapOrigin(relay, coilDef));
      }
    }
  });

  // ja: コイルの機能ラベルがあるときは接点マップがその下にぶら下がり、無いときは外形のすぐ下にぶら下がる。
  it("hangs the contact map below the function label of the coil", () => {
    const coil = placed({ symbol_id: "relay_coil" });
    const bottom = symbolBounds(coil, coilDef).max.y;
    expect(contactMapOrigin(coil, coilDef)).toEqual({ x: 100, y: bottom + CONTACT_MAP_GAP });
    const labelled = placed({ symbol_id: "relay_coil", attrs: { function_label: "運転" } });
    const label = functionLabelPlacement(labelled, coilDef)!;
    expect(label.at.y).toBe(bottom + 3.5);
    expect(contactMapOrigin(labelled, coilDef).y).toBe(label.at.y + 1.5);
    expect(functionLabelPlacement(coil, coilDef)).toBeNull();
  });
});
