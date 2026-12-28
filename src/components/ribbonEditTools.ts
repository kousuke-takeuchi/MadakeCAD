// リボンの回転と反転 (画面01)、表示タブのズームとパネル (画面01、02)。`RibbonBar`が`setup`で呼ぶ。
import {
  Bot, FlipHorizontal2, FlipVertical2, Maximize, PanelLeft, PanelRight, RotateCw, ScanSearch,
  SquareDashedMousePointer, ZoomIn,
} from "lucide-vue-next";
import { useI18n } from "vue-i18n";
import { useDocumentStore } from "../stores/document";
import { useUiStore } from "../stores/ui";
import type { EditorController } from "../tools/controller";
import { canTransform, type TransformKind } from "../tools/editActions";

export function useRibbonEditTools(controller: EditorController) {
  const store = useDocumentStore();
  const ui = useUiStore();
  const { t } = useI18n();

  const transformButton = (kind: TransformKind, label: string, icon: typeof RotateCw, key: string) => ({
    label: t(label),
    icon,
    title: t("editTools.shortcutHint", { name: t(label), key }),
    isDisabled: () => !canTransform(controller.tool, store.activeSheet, store.selection, kind),
    action: () => {
      const run = canTransform(controller.tool, store.activeSheet, store.selection, kind) ? controller.transformAction(kind) : null;
      if (run) void run();
      else ui.log(t("editTools.transformNothingLog"), "warning");
    },
  });

  /** 「編集」グループの回転と反転の列。 */
  const transformColumn = () => [
    transformButton("rotate", "editTools.rotate", RotateCw, "R"),
    transformButton("mirror_x", "editTools.mirrorX", FlipHorizontal2, "X"),
    transformButton("mirror_y", "editTools.mirrorY", FlipVertical2, "Y"),
  ];

  const zoomGroup = () => ({
    name: t("editTools.zoomGroup"),
    big: { label: t("editTools.fitAll"), icon: Maximize, color: "var(--acad-blue)", action: () => controller.fitSheet() },
    small: [
      [
        { label: t("editTools.revealSelection"), icon: ScanSearch, action: () => controller.zoomToSelection() },
        {
          label: t("editTools.windowZoom"),
          icon: SquareDashedMousePointer,
          action: () => controller.toggleZoomWindow(),
          isActive: () => controller.zoomWindow,
        },
        { label: t("editTools.actualSize"), icon: ZoomIn, action: () => controller.setZoomPercent(100) },
      ],
    ],
  });

  const panelGroup = () => ({
    name: t("editTools.panelsGroup"),
    small: [
      [
        { label: t("editTools.panelProject"), icon: PanelLeft, action: () => ui.toggleProjectPanel(), isActive: () => ui.projectPanelShown },
        {
          label: t("editTools.panelProperties"),
          icon: PanelRight,
          action: () => (ui.propertiesOpen = !ui.propertiesOpen),
          isActive: () => ui.propertiesOpen,
        },
        { label: t("editTools.panelAgent"), icon: Bot, action: () => ui.toggleAgentPanel(), isActive: () => ui.agentPanelShown },
      ],
    ],
  });

  return { transformColumn, zoomGroup, panelGroup };
}
