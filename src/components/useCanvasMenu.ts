// 作図領域の右クリックメニューを開く位置と項目、選んだ項目の操作 (画面01)。
import { shallowRef, watch } from "vue";
import { entityViewClass } from "../canvas/viewClasses";
import { isPanelSheet } from "../canvas/sheets";
import type { Entity, Wire } from "../ipc";
import { useConnectionsStore } from "../stores/connections";
import { useDocumentStore } from "../stores/document";
import { useMacrosStore } from "../stores/macros";
import { useUiStore } from "../stores/ui";
import { useWireNumberLabelsStore } from "../stores/wireNumberLabels";
import { useWireNumbersStore } from "../stores/wireNumbers";
import type { EditorController } from "../tools/controller";
import { canTransform, type TransformKind } from "../tools/editActions";
import { canvasMenuGroups, type CanvasMenuItem, type CanvasMenuState } from "./canvasMenu";
import { wireMenuItems, type WireMenuItem } from "./wireNumberStates";

export interface OpenCanvasMenu {
  x: number;
  y: number;
  groups: CanvasMenuItem[][];
}

/** `setup`で呼ぶ。 */
export function useCanvasMenu(controller: EditorController) {
  const store = useDocumentStore();
  const ui = useUiStore();
  const macros = useMacrosStore();
  const numbering = useWireNumbersStore();
  const labels = useWireNumberLabelsStore();
  const menu = shallowRef<OpenCanvasMenu | null>(null);
  const close = () => {
    menu.value = null;
  };
  watch(() => [store.activeSheetId, controller.tool], close);

  const selected = (): Entity[] => {
    const sheet = store.activeSheet;
    return sheet ? [...store.selection].flatMap((id) => sheet.entities[id] ?? []) : [];
  };
  const wires = () => selected().filter((e): e is Extract<Entity, { kind: "wire" }> => e.kind === "wire") as Wire[];

  function wireItems(): WireMenuItem[] {
    const list = selected();
    if (!store.project || !list.length || list.some((e) => e.kind !== "wire")) return [];
    return wireMenuItems(store.project, wires(), labels.groups);
  }

  function selectionState(): CanvasMenuState {
    const can = (kind: TransformKind) => canTransform(controller.tool, store.activeSheet, store.selection, kind);
    return {
      kind: "selection",
      transform: { rotate: can("rotate"), mirrorX: can("mirror_x"), mirrorY: can("mirror_y") },
      panelSheet: isPanelSheet(store.activeSheet),
      wireItems: wireItems(),
    };
  }

  /** `hit`は右クリックした位置の要素。選んでいない要素は、先にそれだけを選ぶ。 */
  function open(x: number, y: number, hit: string | null) {
    close();
    const sheet = store.activeSheet;
    if (!sheet) return;
    if (controller.drawingWire) {
      menu.value = { x, y, groups: canvasMenuGroups({ kind: "drawing" }) };
      return;
    }
    if (hit && !store.selection.has(hit)) store.selection = new Set([hit]);
    if (controller.tool !== "select") {
      // 作図ツールの間は、配線の上の右クリックで線番と接続の項目だけを出す
      const items = hit && sheet.entities[hit]?.kind === "wire" ? wireItems() : [];
      if (!items.length) return;
      const [group] = canvasMenuGroups({
        kind: "selection",
        transform: { rotate: false, mirrorX: false, mirrorY: false },
        panelSheet: false,
        wireItems: items,
      });
      menu.value = { x, y, groups: [group] };
      return;
    }
    const groups = selected().length
      ? canvasMenuGroups(selectionState())
      : canvasMenuGroups({
          kind: "empty",
          canPaste: !!macros.clipboard && !isPanelSheet(sheet),
          hasEntities: Object.values(sheet.entities).some((e) => !ui.hiddenViewClasses.has(entityViewClass(e))),
        });
    menu.value = { x, y, groups };
  }

  async function pickWire(item: WireMenuItem) {
    const sheet = store.activeSheet;
    if (!sheet) return;
    if (item.kind === "connections") void useConnectionsStore().open(sheet.id, wires()[0].id);
    else if (item.kind === "edit") {
      ui.propertiesOpen = true;
      numbering.focusRequest++;
    } else if (item.kind === "auto") numbering.openFor(sheet, wires().map((w) => w.id));
    else {
      const state = item.kind === "fix" ? "issued" : "manual";
      await store.execute({ type: "set_wire_number_state", ids: item.ids, state }).catch((err) => ui.log(String(err), "error"));
    }
  }

  async function pick(item: CanvasMenuItem) {
    close();
    if (item.wire) return pickWire(item.wire);
    const transform = async (kind: TransformKind) => void (await controller.transformAction(kind)?.());
    switch (item.id) {
      case "rotate":
        return transform("rotate");
      case "mirrorX":
        return transform("mirror_x");
      case "mirrorY":
        return transform("mirror_y");
      case "cut":
        return controller.cutSelection();
      case "copy":
        return void (await controller.copySelection());
      case "duplicate":
        return controller.duplicateSelection();
      case "delete":
        return controller.deleteSelection();
      case "revealSelection":
        return controller.zoomToSelection();
      case "properties":
        ui.propertiesOpen = true;
        return;
      case "confirm":
        return controller.confirmWire();
      case "backOne":
        return controller.backWirePoint();
      case "cancel":
        return controller.cancelWire();
      case "paste":
        return void controller.pasteMacro();
      case "selectAll":
        return controller.selectAll();
      case "fitAll":
        return controller.fitSheet();
    }
  }

  return { menu, open, pick, close };
}
