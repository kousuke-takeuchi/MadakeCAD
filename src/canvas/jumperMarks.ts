// 端子台のジャンパのうち、隣り合う端子の太線で描けないものの図形。Rust側
// madake-base/src/strip_drawing.rs の jumper_marks と同じ規則 (SVG・PDF・DXF・KiCadはRust側が描く)。

import type { Device, Point, Project, Sheet, SymbolDef, SymbolInstance } from "../ipc";
import { transformLocal } from "./dynamicSymbol";
import { symbolPoles } from "./stripSplit";
import { parseTerminalNo } from "./terminalNo";
import { terminalNumbers, terminalsAreAdjacent } from "./terminalJumpers";
import { zoneAt } from "./xref";

export const JUMPER_LANE_MM = 1.25;
export const JUMPER_DOT_R_MM = 0.6;
export const JUMPER_TEXT_HEIGHT_MM = 2.0;
const BAR_WIDTH = 0.8;
const WIRE_WIDTH = 0.3;
/** 短い線の長さ (外側へ、用紙の上へ。端子が横に並ぶシンボルでは外側へ、用紙の左へ)。 */
const STUB = { x: 4 / 3, y: 1.5 };
const TEXT_GAP = 0.5;

export type JumperMark =
  | { kind: "line"; from: Point; to: Point; width: number }
  | { kind: "dot"; at: Point }
  /** `at`は文字の基準線の端。`end`なら文字の終わり。`vertical`なら下から上へ書く。 */
  | { kind: "text"; at: Point; text: string; end: boolean; vertical: boolean };

interface Member {
  sheetIndex: number;
  inst: SymbolInstance;
  def: SymbolDef;
  keys: string[];
  raws: string[];
  variant: boolean;
  paper: "left" | "right";
}

function paperSide(inst: SymbolInstance): "left" | "right" {
  const left = transformLocal({ x: -2.5, y: 0 }, inst);
  const right = transformLocal({ x: 2.5, y: 0 }, inst);
  const same = Math.abs(left.x - right.x) < 0.01;
  return (same ? left.y <= right.y : left.x < right.x) ? "left" : "right";
}

function memberOf(
  sheet: Sheet,
  sheetIndex: number,
  inst: SymbolInstance,
  resolve: (inst: SymbolInstance) => SymbolDef | undefined,
): Member | null {
  const def = resolve(inst);
  if (!def) return null;
  const poles = symbolPoles(def, inst.attrs);
  const raws = terminalNumbers(def);
  const keys = raws.map((raw) => {
    const [pole, level] = parseTerminalNo(raw);
    const p = poles[pole - 1];
    return p === undefined ? raw : `${p}${level ?? ""}`;
  });
  return { sheetIndex, inst, def, keys, raws, variant: !!sheet.variant_of, paper: paperSide(inst) };
}

function laneX(m: Member, side: "left" | "right", lane: number): number {
  const xs = m.def.primitives.flatMap((p) => (p.type === "rect" ? [p.p1.x, p.p2.x] : []));
  const out = JUMPER_LANE_MM * lane;
  return side === "left" ? Math.min(...xs) - out : Math.max(...xs) + out;
}

/** 端子台のシンボルを機器ごとにまとめる (比較用でないシート、先の極から)。 */
function stripMembers(
  project: Project,
  resolve: (inst: SymbolInstance) => SymbolDef | undefined,
  wanted: ReadonlySet<string>,
): Map<string, Member[]> {
  const out = new Map<string, Member[]>();
  project.sheets.forEach((sheet, i) => {
    for (const e of Object.values(sheet.entities)) {
      if (e.kind !== "symbol" || !e.device || !wanted.has(e.device) || !e.symbol_id.startsWith("terminal_block_")) continue;
      const m = memberOf(sheet, i, e, resolve);
      if (!m) continue;
      const list = out.get(e.device);
      if (list) list.push(m);
      else out.set(e.device, [m]);
    }
  });
  const pole = (m: Member) => (m.keys.length ? parseTerminalNo(m.keys[0])[0] : 0);
  for (const list of out.values()) {
    list.sort((a, b) => Number(a.variant) - Number(b.variant) || pole(a) - pole(b) || a.sheetIndex - b.sheetIndex);
  }
  return out;
}

/** シート`sheetId`に描くジャンパの図形。 */
export function jumperMarks(
  project: Project | null,
  sheetId: string,
  resolve: (inst: SymbolInstance) => SymbolDef | undefined,
): JumperMark[] {
  const index = project?.sheets.findIndex((s) => s.id === sheetId) ?? -1;
  if (!project || index < 0) return [];
  const wanted = new Set(
    Object.values(project.sheets[index].entities).flatMap((e) =>
      e.kind === "symbol" && e.device && e.symbol_id.startsWith("terminal_block_") ? [e.device] : [],
    ),
  );
  const out: JumperMark[] = [];
  for (const [deviceId, members] of stripMembers(project, resolve, wanted)) {
    const device: Device | undefined = project.devices?.[deviceId];
    const content = device?.content?.type === "terminal_strip" ? device.content : undefined;
    if (!content) continue;
    const numberOf = (key: string) => content.terminals?.find((t) => t.key === key)?.number ?? key;
    const holder = (key: string) =>
      members.find((m) => m.sheetIndex === index && m.keys.includes(key)) ??
      members.find((m) => !m.variant && m.keys.includes(key));
    const jumpers = (content.jumpers ?? []).filter((j) => !j.rejected && j.to);
    for (const m of members.filter((x) => x.sheetIndex === index)) {
      const side = content.sides?.internal ?? m.paper;
      const rawOf = (key: string) => m.raws[m.keys.indexOf(key)];
      const rowY = (raw: string) => m.def.pins.find((p) => p.number === raw)?.at.y;
      const paper = (x: number, y: number) => transformLocal({ x, y }, m.inst);
      const spans: { top: number; bottom: number; width: number }[] = [];
      const stubs = new Map<string, { y: number; swapped: boolean; order: number; width: number; texts: string[] }>();
      for (const j of jumpers) {
        const to = j.to as string;
        const a = rawOf(j.from);
        const b = rawOf(to);
        const width = j.kind === "wire" ? WIRE_WIDTH : BAR_WIDTH;
        if (a !== undefined && b !== undefined) {
          const [ya, yb] = [rowY(a), rowY(b)];
          if (terminalsAreAdjacent(a, b) || ya === undefined || yb === undefined) continue;
          spans.push({ top: Math.min(ya, yb), bottom: Math.max(ya, yb), width });
          continue;
        }
        const raw = a ?? b;
        if (raw === undefined) continue;
        const [here, there] = a !== undefined ? [j.from, to] : [to, j.from];
        const other = holder(there);
        const y = rowY(raw);
        if (!other || y === undefined || other.variant) continue;
        const otherSheet = project.sheets[other.sheetIndex];
        const address = `/${other.sheetIndex + 1}.${zoneAt(otherSheet, other.inst.at)}`;
        const [pole, level] = parseTerminalNo(raw);
        const stub = stubs.get(raw) ?? {
          y,
          swapped: !!content.sides?.swapped?.includes(here),
          order: pole * 100 + (level ? level.charCodeAt(0) - 96 : 0),
          width: 0,
          texts: [],
        };
        stub.width = Math.max(stub.width, width);
        stub.texts.push(`${other.inst.reference}:${numberOf(there)} ${address}`);
        stubs.set(raw, stub);
      }

      spans.sort((a, b) => a.top - b.top || a.bottom - b.bottom);
      const lanes: number[] = [];
      const placed: { top: number; bottom: number; lane: number }[] = [];
      for (const span of spans) {
        let lane = lanes.findIndex((end) => end < span.top - 1e-9);
        if (lane < 0) lane = lanes.length;
        lanes[lane] = span.bottom;
        placed.push({ top: span.top, bottom: span.bottom, lane: lane + 1 });
        const x = laneX(m, side, lane + 1);
        out.push({ kind: "line", from: paper(x, span.top), to: paper(x, span.bottom), width: span.width });
        out.push({ kind: "dot", at: paper(x, span.top) }, { kind: "dot", at: paper(x, span.bottom) });
      }

      for (const stub of [...stubs.values()].sort((a, b) => a.order - b.order)) {
        const { y } = stub;
        // 途中を通る線の上に黒丸を置くと、その線につながって見える。線の端なら同じ端子なので重ねる
        const covering = placed
          .filter((p) => p.top <= y && y <= p.bottom)
          .map((p) => (y === p.top || y === p.bottom ? p.lane : p.lane + 1));
        const lane = stub.swapped ? 1 : Math.max(1, ...covering);
        const at = stub.swapped ? (side === "left" ? "right" : "left") : side;
        const dot = paper(laneX(m, at, lane), y);
        const next = paper(laneX(m, at, lane + 1), y);
        const outX = Math.round((next.x - dot.x) / JUMPER_LANE_MM);
        const outY = Math.round((next.y - dot.y) / JUMPER_LANE_MM);
        const vertical = outX === 0;
        const tip = vertical
          ? { x: dot.x - STUB.y, y: dot.y + outY * STUB.x }
          : { x: dot.x + outX * STUB.x, y: dot.y - STUB.y };
        out.push({ kind: "dot", at: dot }, { kind: "line", from: dot, to: tip, width: stub.width });
        out.push({
          kind: "text",
          at: vertical
            ? { x: tip.x + TEXT_GAP, y: tip.y + outY * TEXT_GAP }
            : { x: tip.x + outX * TEXT_GAP, y: tip.y + TEXT_GAP },
          text: stub.texts.join(" "),
          end: vertical ? outY > 0 : outX < 0,
          vertical,
        });
      }
    }
  }
  return out;
}
