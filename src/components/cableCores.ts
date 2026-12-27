// ケーブルの芯の選択 (画面35) と、ケーブルの型番を変えたときの芯の表の適用。
import { ipc, type Cable, type Command, type ConnectionInfo, type Entity, type Project } from "../ipc";
import type { useDocumentStore } from "../stores/document";

export interface CoreChoice {
  key: string;
  color: string;
  /** ほかの配線か図が使っているか。 */
  used: boolean;
  /** 使っている芯の接続先 (分からなければ空)。 */
  usedBy: string;
}

export interface CoreSelection {
  sheetId: string;
  drawing: Extract<Entity, { kind: "cable" | "run_cable" }>;
  /** 選んだ配線が使っている芯の行。 */
  row: number;
  current: string;
  choices: CoreChoice[];
}

const isCableEntity = (e: Entity): e is Extract<Entity, { kind: "cable" | "run_cable" }> =>
  e.kind === "cable" || e.kind === "run_cable";

const drainCore = (c: Cable) => c.shield?.drain_core;

/** 図の芯が芯数を超えているか (ドレイン線は芯数に含めない)。 */
export function coresOverflow(c: Cable): boolean {
  return c.cores.filter((k) => k.core !== drainCore(c)).length > c.core_count;
}

type CableEntity = Extract<Entity, { kind: "cable" | "run_cable" }>;

/** 1本のケーブルを描くすべての図 (配置比較用の複製を除く)。 */
function drawingsOf(project: Project | null | undefined, drawing: CableEntity): CableEntity[] {
  return (project?.sheets ?? [])
    .filter((s) => !s.variant_of)
    .flatMap((s) => Object.values(s.entities))
    .filter((e): e is CableEntity => isCableEntity(e))
    .filter((e) => e.id === drawing.id || (!!drawing.device && e.device === drawing.device));
}

/** ケーブルの芯の一覧: 定めた芯の表か、どれかの図にある芯に、芯数まで番号を補ったもの。 */
function coreTable(project: Project | null | undefined, drawing: CableEntity, drawings: CableEntity[]) {
  const content = drawing.device ? project?.devices?.[drawing.device]?.content : undefined;
  const table = content?.type === "cable" && content.defined ? (content.cores ?? []) : [];
  if (table.length) return table;
  const drawn = drawings.flatMap((d) => d.cores);
  const keys = new Set(drawn.map((k) => k.core));
  const drain = drainCore(drawing);
  const wanted = drawing.core_count + (drain && keys.has(drain) ? 1 : 0);
  for (let n = 1; keys.size < wanted; n++) keys.add(String(n));
  return [...keys]
    .sort((a, b) => a.localeCompare(b, undefined, { numeric: true }))
    .map((key) => ({ key, color: drawn.find((k) => k.core === key)?.color }));
}

/** ケーブルの芯のうち、どの図でも使っていない芯の呼び (ドレイン線は含めない)。 */
export function spareCores(project: Project | null | undefined, drawing: CableEntity): string[] {
  const listed = drawingsOf(project, drawing);
  const drawings = listed.length ? listed : [drawing];
  const used = new Set([...drawings, drawing].flatMap((d) => d.cores.map((k) => k.core)));
  return coreTable(project, drawing, drawings)
    .map((k) => k.key)
    .filter((key) => !used.has(key) && key !== drainCore(drawing));
}

/** 配線`wireId`を芯にしているケーブルと、選べる芯。ケーブルの芯でなければnull。 */
export function coreChoices(
  project: Project | null | undefined,
  sheetId: string,
  wireId: string,
  connections: ConnectionInfo[],
): CoreSelection | null {
  const sheet = project?.sheets.find((s) => s.id === sheetId);
  const holds = (k: Cable["cores"][number]) =>
    k.wire === wireId || [k.end_a, k.end_b].some((e) => e?.kind === "wire" && e.wire === wireId);
  const drawing = Object.values(sheet?.entities ?? {}).find(
    (e): e is Extract<Entity, { kind: "cable" | "run_cable" }> => isCableEntity(e) && e.cores.some(holds),
  );
  if (!project || !drawing) return null;
  const row = drawing.cores.findIndex(holds);
  const current = drawing.cores[row].core;
  const drawings = drawingsOf(project, drawing);
  const drawn = drawings.flatMap((d) => d.cores.map((k, i) => ({ ...k, here: d.id === drawing.id && i === row })));
  const table = coreTable(project, drawing, drawings);
  const choices = table.map(({ key, color }) => {
    const other = drawn.find((k) => k.core === key && !k.here);
    const to = connections.find((c) => c.cores.includes(`${drawing.reference}/${key}`))?.to;
    return { key, color: color ?? "", used: !!other, usedBy: other ? (to ?? "") : "" };
  });
  return { sheetId, drawing, row, current, choices };
}

/** 選んだ芯へ付け替えるコマンド。線色は、選んだ芯の色が分かればそれにする。 */
export function coreChangeCommand(selection: CoreSelection, choice: CoreChoice): Command {
  const cores = selection.drawing.cores.map((k, i) =>
    i === selection.row ? { ...k, core: choice.key, color: choice.color || k.color } : k,
  );
  return { type: "update_entity", sheet_id: selection.sheetId, entity: { ...selection.drawing, cores } };
}

/** ケーブルの編集を適用する。型番を変えた先の部品に芯の表があれば、同じ1回の編集で芯の表にする。 */
export async function applyCableEdit(
  store: ReturnType<typeof useDocumentStore>,
  before: Cable,
  command: Command,
): Promise<void> {
  const after = command.type === "update_entity" ? (command.entity as unknown as Cable) : before;
  const part =
    after.part_no && after.part_no !== before.part_no ? await ipc.getPart(after.part_no).catch(() => null) : null;
  if (part?.cable_cores?.length) {
    await store.executeBatch([command, { type: "set_cable_cores", cable: before.id, cores: part.cable_cores }]);
  } else {
    await store.execute(command);
  }
}
