// シート間クロスリファレンスの仕様 (docs/internal/specs/m2-drawing-parity.md §4)。
// Rust側 madake-base/src/xref.rs と同一ルール。
import { describe, expect, it } from "vitest";

import type { Entity, NetLabel, Project, Sheet, SymbolInstance } from "../ipc";
import {
  NET_LABEL_RISE,
  deviceSites,
  deviceXrefAddresses,
  deviceXrefAt,
  labelSites,
  sheetDeviceXrefs,
  sheetXrefs,
  xrefJumpTarget,
  xrefSites,
  xrefText,
  xrefTextAt,
  zoneAt,
} from "./xref";
import { isBlockView } from "./dynamicSymbol";
import {
  COIL_SYMBOL_ID,
  CONTACT_NO_SYMBOL_ID,
  sheetCoilLocations,
  sheetContactMaps,
} from "./relayXref";

function sheet(id: string, name: string, entities: Entity[]): Sheet {
  return {
    id,
    name,
    size: "A3",
    orientation: "Landscape",
    zone_cols: 4,
    zone_rows: 6,
    title_block: {},
    revisions: [],
    entities: Object.fromEntries(entities.map((e) => [e.id, e])),
  };
}

function netLabel(id: string, name: string, x: number, y: number): Entity {
  return { kind: "net_label", id, at: { x, y }, name, rotation: 0 };
}

function symbolEntity(
  id: string,
  symbolId: string,
  reference: string,
  x: number,
  y: number,
): SymbolInstance & { kind: "symbol" } {
  return {
    kind: "symbol",
    id,
    symbol_id: symbolId,
    at: { x, y },
    rotation: 0,
    mirror: false,
    reference,
    value: "",
    attrs: {},
  };
}

/** 2枚のA3シートに同じ参照記号のシンボルを1個ずつ置いたプロジェクト (シート1=A1、シート2=B3)。 */
function twoSheetDeviceProject(symbolId: string, reference: string): Project {
  return {
    format_version: 1,
    name: "t",
    wire_parts: [],
    plc_assignments: [],
    sheets: [
      sheet("s1", "Sheet1", [symbolEntity("e1", symbolId, reference, 20, 20)]),
      sheet("s2", "Sheet2", [symbolEntity("e2", symbolId, reference, 250, 70)]),
    ],
  };
}

/** 2枚のA3シートに同名ラベル (シート1=A1、シート2=B3) を置いたプロジェクト。 */
function twoSheetProject(): Project {
  return {
    format_version: 1,
    name: "t",
    wire_parts: [],
    plc_assignments: [],
    sheets: [
      sheet("s1", "Sheet1", [netLabel("l1", "24V_1", 20, 20)]),
      sheet("s2", "Sheet2", [netLabel("l2", "24V_1", 250, 70)]),
    ],
  };
}

describe("zoneAt", () => {
  // ja: ゾーンアドレスは行の英字(上から)と列の数字(左から)を組み合わせた「B3」形式になる
  it("combines the row letter (top to bottom) with the column number (left to right)", () => {
    const s = sheet("s", "Sheet1", []);
    expect(zoneAt(s, { x: 20, y: 20 })).toBe("A1");
    expect(zoneAt(s, { x: 250, y: 70 })).toBe("B3");
    expect(zoneAt(s, { x: 400, y: 280 })).toBe("F4");
  });

  // ja: 図枠の外にある点は、無効なアドレスにはならず最も近いゾーンに丸められる
  it("rounds points outside the drawing frame to the nearest zone", () => {
    const s = sheet("s", "Sheet1", []);
    expect(zoneAt(s, { x: -50, y: -50 })).toBe("A1");
    expect(zoneAt(s, { x: 9999, y: 9999 })).toBe("F4");
  });
});

describe("cross references", () => {
  // ja: ラベルの相手先は、他のシートにある同名ラベルの住所「/シート.ゾーン」になる
  it("addresses a counterpart as /sheet.zone", () => {
    const project = twoSheetProject();
    expect(xrefText(project, "s1", "24V_1")).toBe("/2.B3");
  });

  // ja: 相手側のシートのラベルからも元のシートが見えるので、双方に相手先が表示される
  it("shows the counterpart on both sides", () => {
    const project = twoSheetProject();
    expect(xrefText(project, "s2", "24V_1")).toBe("/1.A1");
  });

  // ja: 同じネットが複数のシートに続くときは、相手先の住所が全て列挙される
  it("lists every counterpart when the net continues onto several sheets", () => {
    const project = twoSheetProject();
    project.sheets.push(sheet("s3", "Sheet3", [netLabel("l3", "24V_1", 20, 20)]));
    expect(xrefText(project, "s1", "24V_1")).toBe("/2.B3 /3.A1");
  });

  // ja: 自分のシート内の所在は、同名ラベルが2つあっても相手先には出ない
  it("never lists the label's own sheet as a counterpart", () => {
    const project = twoSheetProject();
    project.sheets[0].entities["l1b"] = netLabel("l1b", "24V_1", 250, 70);
    expect(xrefText(project, "s1", "24V_1")).toBe("/2.B3");
  });

  // ja: 他のシートに相手がいないラベルには、クロスリファレンスが一切表示されない
  it("shows nothing for a label without a counterpart", () => {
    const project = twoSheetProject();
    project.sheets[0].entities["only"] = netLabel("only", "ONLY_HERE", 100, 100);
    expect(xrefText(project, "s1", "ONLY_HERE")).toBeNull();
    expect(sheetXrefs(project, "s1").has("only")).toBe(false);
  });

  // ja: 相手先の一覧はジャンプ先のシートidとラベルidを持つので、クリックで飛べる
  it("returns the target sheet and label id so the panel can jump to it", () => {
    const project = twoSheetProject();
    const sites = xrefSites(project, "s1", "24V_1");
    expect(sites).toHaveLength(1);
    expect(sites[0]).toMatchObject({
      sheet_id: "s2",
      sheet_no: 2,
      sheet_name: "Sheet2",
      zone: "B3",
      label_id: "l2",
      address: "/2.B3",
    });
  });

  // ja: シートごとのクロスリファレンス表は、各ラベルのidを脇に描くテキストへ対応付ける
  it("maps each label id to the text drawn beside it", () => {
    const table = sheetXrefs(twoSheetProject(), "s1");
    expect(table.get("l1")).toBe("/2.B3");
  });
});

describe("xrefJumpTarget", () => {
  // ja: 相手先をクリックすると、相手のシートへ切り替えて相手のラベルを選択・ズームする指示になる
  it("names the sheet to switch to and the label to select and zoom", () => {
    const [site] = xrefSites(twoSheetProject(), "s1", "24V_1");
    expect(xrefJumpTarget(site)).toEqual({ sheetId: "s2", entityIds: ["l2"] });
  });
});

describe("xrefTextAt", () => {
  // ja: クロスリファレンスのテキストは、ラベル本文の右側に同じベースラインで並ぶ
  it("places the text right of the label text on the same baseline", () => {
    const at = xrefTextAt({ at: { x: 100, y: 50 }, name: "24V_1" });
    expect(at.x).toBeCloseTo(100 + 2.5 * 0.6 * 5 + 1, 9);
    expect(at.y).toBeCloseTo(50 - NET_LABEL_RISE, 9);
  });
});

describe("G13 device cross-reference", () => {
  // ja: 2枚の違うシートに描かれた参照記号は相互に参照し合う: それぞれのインスタンスにもう一方のシートの住所が出る
  it("cross-references a designator on two sheets both ways", () => {
    const project = twoSheetDeviceProject("motor", "M1");
    expect(deviceXrefAddresses(project, "s1", "M1")).toEqual(["/2.B3"]);
    expect(deviceXrefAddresses(project, "s2", "M1")).toEqual(["/1.A1"]);
  });

  // ja: 1枚のシートにしか描かれていない参照記号には、クロスリファレンスが一切付かない
  it("shows nothing for a designator on a single sheet", () => {
    const project: Project = {
      format_version: 1,
      name: "t",
      wire_parts: [],
      plc_assignments: [],
      sheets: [sheet("s1", "Sheet1", [symbolEntity("e1", "motor", "M1", 20, 20)])],
    };
    expect(deviceXrefAddresses(project, "s1", "M1")).toEqual([]);
    expect(sheetDeviceXrefs(project, "s1").size).toBe(0);
  });

  // ja: 接点を従えたリレーのコイルと、その接点は、デバイス単位のクロスリファレンスの対象から外れる(コイル⇔接点クロスリファレンスが既に互いの所在を書いているため)
  it("skips a relay coil and the contact it drives", () => {
    const project: Project = {
      format_version: 1,
      name: "t",
      wire_parts: [],
      plc_assignments: [],
      sheets: [
        sheet("s1", "Sheet1", [symbolEntity("e1", COIL_SYMBOL_ID, "K1", 20, 20)]),
        sheet("s2", "Sheet2", [symbolEntity("e2", CONTACT_NO_SYMBOL_ID, "K1", 250, 70)]),
      ],
    };
    expect(sheetContactMaps(project, "s1").size).toBe(1);
    expect(sheetCoilLocations(project, "s2").size).toBe(1);
    expect(deviceXrefAddresses(project, "s1", "K1")).toEqual([]);
    expect(sheetDeviceXrefs(project, "s1").size).toBe(0);
    expect(sheetDeviceXrefs(project, "s2").size).toBe(0);
  });

  // ja: 接点をどこにも持たないコイルにはコイル⇔接点クロスリファレンスが何も描かないので、そういうコイルだけの参照記号には普通のデバイス単位クロスリファレンスが付く (G13)
  it("still cross-references a contactless coil that appears on two sheets", () => {
    const project = twoSheetDeviceProject(COIL_SYMBOL_ID, "K1");
    expect(sheetContactMaps(project, "s1").size).toBe(0);
    expect(deviceXrefAddresses(project, "s1", "K1")).toEqual(["/2.B3"]);
    expect(sheetDeviceXrefs(project, "s1").size).toBe(1);
    expect(sheetDeviceXrefs(project, "s2").size).toBe(1);
  });

  // ja: 整えバリアントの複製シートがあっても、元シートにも案シートにも住所注記は生えない (複製は「同じ参照記号を持つ別シート」として数えない)
  it("a tidy variant copy adds no cross-reference address to the original or to itself", () => {
    const project: Project = {
      format_version: 1,
      name: "t",
      wire_parts: [],
      plc_assignments: [],
      sheets: [
        sheet("s1", "Sheet1", [symbolEntity("e1", "motor", "M1", 20, 20)]),
        { ...sheet("v1", "Sheet1 · 案A", [symbolEntity("c1", "motor", "M1", 20, 20)]), variant_of: "s1" },
      ],
    };
    expect(sheetDeviceXrefs(project, "s1").size).toBe(0);
    expect(sheetDeviceXrefs(project, "v1").size).toBe(0);
    expect(deviceXrefAddresses(project, "s1", "M1")).toEqual([]);
    expect(deviceXrefAddresses(project, "v1", "M1")).toEqual([]);
    // 本物の2枚目 (複製ではない) は今までどおり住所が付き、案シートも元と同じ相手先を見る
    project.sheets.push(sheet("s2", "Sheet2", [symbolEntity("e2", "motor", "M1", 250, 70)]));
    expect(deviceXrefAddresses(project, "s1", "M1")).toEqual(["/3.B3"]);
    expect(deviceXrefAddresses(project, "v1", "M1")).toEqual(["/3.B3"]);
  });

  // ja: 同じ参照記号の部分表示ブロックは、別のシートにあっても場所の表記を出さない。印の無い普通のブロックなら今までどおり出る
  it("prints no location text for views of one reference on two sheets", () => {
    const project = twoSheetDeviceProject("block", "U7");
    expect(sheetDeviceXrefs(project, "s1").size).toBe(1);
    for (const s of project.sheets) {
      for (const e of Object.values(s.entities)) {
        if (e.kind === "symbol") e.attrs = { block_view: "1" };
      }
    }
    expect(sheetDeviceXrefs(project, "s1").size).toBe(0);
    expect(sheetDeviceXrefs(project, "s2").size).toBe(0);
    expect(deviceXrefAddresses(project, "s1", "U7")).toEqual([]);
  });

  // ja: 部分表示の印は「ブロックで、かつ block_view が 1」のときだけ。ブロックでないシンボルや別の値には効かない
  it("treats only a block with block_view 1 as a view", () => {
    const at = (symbolId: string, view: string | undefined) => ({
      symbol_id: symbolId,
      attrs: (view === undefined ? {} : { block_view: view }) as Record<string, string>,
    });
    expect(isBlockView(at("block", "1"))).toBe(true);
    expect(isBlockView(at("block", "0"))).toBe(false);
    expect(isBlockView(at("block", undefined))).toBe(false);
    expect(isBlockView(at("resistor", "1"))).toBe(false);
  });

  // ja: シートごとのデバイスXRef表は、各シンボルのentity idを脇に描くテキストへ対応付ける
  it("maps each symbol entity id to the text drawn beside it", () => {
    const table = sheetDeviceXrefs(twoSheetDeviceProject("motor", "M1"), "s1");
    expect(table.get("e1")).toBe("/2.B3");
  });

  // ja: 3枚のシートに跨る参照記号は、シート順で並んだ他シート全部の住所を1行に並べる
  it("lists every other sheet for a designator on three sheets", () => {
    const project: Project = {
      format_version: 1,
      name: "t",
      wire_parts: [],
      plc_assignments: [],
      sheets: [
        sheet("s1", "Sheet1", [symbolEntity("e1", "motor", "M1", 20, 20)]),
        sheet("s2", "Sheet2", [symbolEntity("e2", "motor", "M1", 20, 20)]),
        sheet("s3", "Sheet3", [symbolEntity("e3", "motor", "M1", 20, 20)]),
      ],
    };
    expect(deviceXrefAddresses(project, "s1", "M1")).toEqual(["/2.A1", "/3.A1"]);
  });

  // ja: デバイスXRefのテキストはシンボル外形の右側、参照記号のラベルと同じ高さに置かれる
  it("places the text right of the symbol outline, level with the designator label", () => {
    const bounds = { min: { x: 92.5, y: 47 }, max: { x: 107.5, y: 53 } };
    const topY = 47;
    const at = deviceXrefAt(symbolEntity("e1", "motor", "M1", 100, 50), bounds, topY);
    expect(at.x).toBeGreaterThan(bounds.max.x);
    expect(at.y).toBeCloseTo(topY - 4.5, 9);
  });

  // ja: 参照記号のラベルがシンボルの外形より横に長いときは、デバイスXRefはその右まで下がるので、ラベルと重ならない
  it("clears a designator label wider than the symbol itself", () => {
    const bounds = { min: { x: 92.5, y: 47 }, max: { x: 107.5, y: 53 } };
    const inst = symbolEntity("e1", "motor", "M1-CONVEYOR-DRIVE", 100, 50);
    // 参照記号は配置基準点を中心に描かれるので、右端は中心+幅の半分 (文字高2.5mm)
    const labelRight = inst.at.x + (2.5 * 0.6 * inst.reference.length) / 2;
    expect(labelRight).toBeGreaterThan(bounds.max.x);
    expect(deviceXrefAt(inst, bounds, 47).x).toBeGreaterThanOrEqual(labelRight + 1.0 - 1e-9);
  });

  // ja: 参照記号が外形の左上の角に右揃えで置かれるブロックでは、デバイスXRefは外形の右端から出て、高さは角の参照記号の行に揃う
  it("places the text right of the outline, level with a corner-anchored designator", () => {
    const bounds = { min: { x: 92.5, y: 47 }, max: { x: 107.5, y: 53 } };
    const inst = symbolEntity("e1", "motor", "M1-CONVEYOR-DRIVE", 100, 50);
    const corner = { x: 91.5, top: 40, end: true };
    const at = deviceXrefAt(inst, bounds, 47, corner);
    expect(at.x).toBeCloseTo(bounds.max.x + 1.0, 9);
    expect(at.y).toBeCloseTo(40 - 4.5, 9);
  });
});

function destProject(others: string[], style: "zone" | "sheet_name" | "none", extra: Record<string, string> = {}): Project {
  const own = { ...(netLabel("own", "PUMP", 20, 20) as NetLabel & { kind: "net_label" }), attrs: { tag: "right", ...extra } };
  const first = { ...sheet("s1", "Power", [own]), xref_style: style };
  const rest = others.map((name, i) => sheet(`o${i}`, name, [netLabel(`far${i}`, "PUMP", 250, 70)]));
  return { format_version: 1, name: "t", wire_parts: [], plc_assignments: [], sheets: [first, ...rest] } as unknown as Project;
}

describe("sheetXrefs for tagged labels", () => {
  // ja: シート名の書き方では、タグ付きラベルの文字は他のシートの名前になる。2枚なら「・」でつなぎ、3枚以上は先頭2枚のあとに「他」
  it("lists up to two sheet names then the other mark", () => {
    const text = (others: string[]) => sheetXrefs(destProject(others, "sheet_name"), "s1").get("own");
    expect(text(["Motor"])).toBe("Motor");
    expect(text(["Motor", "Panel"])).toBe("Motor・Panel");
    expect(text(["Motor", "Panel", "Aux"])).toBe("Motor・Panel他");
    expect(text([])).toBeUndefined();
  });

  // ja: 同名ラベルを2つ持つシートは1回だけ並び、シート名が空ならシート番号が使われる
  it("names a sheet once and falls back to the sheet number", () => {
    const p = destProject(["Motor", ""], "sheet_name");
    p.sheets[1].entities.extra = netLabel("extra", "PUMP", 300, 100);
    expect(sheetXrefs(p, "s1").get("own")).toBe("Motor・3");
  });

  // ja: tag_dest は、どちらの書き方でも自動の行き先に代わって使われ、空白なら自動になる
  it("lets tag_dest replace the automatic destination", () => {
    for (const style of ["zone", "sheet_name"] as const) {
      expect(sheetXrefs(destProject(["Motor"], style, { tag_dest: "Field" }), "s1").get("own")).toBe("Field");
      expect(sheetXrefs(destProject([], style, { tag_dest: "Field" }), "s1").get("own")).toBe("Field");
      const auto = style === "zone" ? "/2.B3" : "Motor";
      expect(sheetXrefs(destProject(["Motor"], style, { tag_dest: " " }), "s1").get("own")).toBe(auto);
    }
  });

  // ja: タグの無いラベルは、どちらの書き方でもゾーン住所のままで、tag_dest は無視される
  it("keeps the zone address for an untagged label", () => {
    for (const style of ["zone", "sheet_name"] as const) {
      const p = destProject(["Motor"], style, { tag_dest: "Ignored" });
      (p.sheets[0].entities.own as NetLabel).attrs = { tag_dest: "Ignored" };
      expect(sheetXrefs(p, "s1").get("own")).toBe("/2.B3");
    }
  });
});

describe("sheets that hide cross-references", () => {
  // ja: 相互参照を出さない設定のシートでは、他のシートに同名のラベルがあっても、タグの無いラベルにもタグ付きラベルにも自動の住所・行き先が出ない
  it("shows no automatic address or destination on the sheet", () => {
    const untagged = destProject(["Motor", "Panel"], "none");
    (untagged.sheets[0].entities.own as NetLabel).attrs = {};
    expect(sheetXrefs(untagged, "s1").size).toBe(0);
    expect(sheetXrefs(destProject(["Motor"], "none"), "s1").size).toBe(0);
  });

  // ja: 相互参照を出さないシートでも、タグ付きラベルが自分の tag_dest に書いた行き先は出る
  it("keeps a tagged label's own tag_dest", () => {
    expect(sheetXrefs(destProject(["Motor"], "none", { tag_dest: "Field" }), "s1").get("own")).toBe("Field");
  });

  // ja: あるシートで相互参照を出さなくしても、他のシートはそのシートのラベルを行き先として数える
  it("leaves the other sheets alone", () => {
    expect(sheetXrefs(destProject(["Motor"], "none"), "o0").get("far0")).toBe("/1.A1");
  });

  // ja: 相互参照を出さないシートでは、別のシートにもある参照記号に住所が付かない。もう一方のシートには従来どおり付く
  it("gives no device address on that sheet only", () => {
    const project = twoSheetDeviceProject("motor", "M1");
    project.sheets[0].xref_style = "none";
    expect(sheetDeviceXrefs(project, "s1").size).toBe(0);
    expect(sheetDeviceXrefs(project, "s2").size).toBe(1);
  });
});

describe("所在の並び順", () => {
  function oneSheet(entities: Entity[]): Project {
    const s = { ...sheet("s1", "Sheet1", entities), zone_cols: 12 };
    return { format_version: 1, name: "t", wire_parts: [], plc_assignments: [], sheets: [s] };
  }

  // ja: 同じラベルの所在は、ゾーンの列を数の大きさで比べ、同じゾーンの中では上から下、左から右の順に並ぶ
  it("orders the places of a label by zone number and then by position", () => {
    const p = oneSheet([
      netLabel("a", "P24", 320, 20),
      netLabel("b", "P24", 50, 30),
      netLabel("c", "P24", 60, 20),
      netLabel("d", "P24", 50, 20),
    ]);
    const sites = labelSites(p).get("P24")!;
    expect(sites.map((s) => s.label_id)).toEqual(["d", "c", "b", "a"]);
    expect(sites.map((s) => s.zone)).toEqual(["A2", "A2", "A2", "A10"]);
  });

  // ja: 同じ参照記号の機器の所在も、ゾーンの列の数、同じゾーンの中では位置の順に並ぶ
  it("orders the places of a device in the same way", () => {
    const p = oneSheet([
      symbolEntity("a", "motor", "M1", 320, 20),
      symbolEntity("b", "motor", "M1", 50, 30),
      symbolEntity("c", "motor", "M1", 50, 20),
    ]);
    expect(deviceSites(p).get("M1")!.map((s) => s.entity_id)).toEqual(["c", "b", "a"]);
  });
});
