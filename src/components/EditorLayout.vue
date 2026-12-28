<script setup lang="ts">
import { onBeforeUnmount, onMounted, provide, reactive, ref, watch, type ComponentPublicInstance } from "vue";
import { useFileActions } from "../composables/fileActions";
import { fileShortcutOf, historyShortcutOf, type FileShortcut } from "./editorShortcuts";
import { EditorController } from "../tools/controller";
import { useDocumentStore } from "../stores/document";
import { savePropertiesOpen, useUiStore } from "../stores/ui";
import CanvasView from "./CanvasView.vue";
import SearchResultsPanel from "./SearchResultsPanel.vue";
import MessagesPanel from "./MessagesPanel.vue";
import SimulationPanel from "./SimulationPanel.vue";
import VerificationPanel from "./VerificationPanel.vue";
import PotentialPanel from "./PotentialPanel.vue";
import { usePotentialsStore } from "../stores/potentials";
import VariantsPanel from "./VariantsPanel.vue";
import FileTabs from "./FileTabs.vue";
import LeftPanel from "./LeftPanel.vue";
import PropertiesPanel from "./PropertiesPanel.vue";
import RibbonBar from "./RibbonBar.vue";
import StatusBar from "./StatusBar.vue";
import RevisionsDialog from "./RevisionsDialog.vue";
import WirePartsDialog from "./WirePartsDialog.vue";
import TerminationRulesDialog from "./TerminationRulesDialog.vue";
import TerminalCapacityDialog from "./TerminalCapacityDialog.vue";
import ElectricalSettingsDialog from "./ElectricalSettingsDialog.vue";
import ProjectInfoDialog from "./ProjectInfoDialog.vue";
import TagStyleDialog from "./TagStyleDialog.vue";
import ArrangeDialog from "./ArrangeDialog.vue";
import DraftSheetDialog from "./DraftSheetDialog.vue";
import RerouteDialog from "./RerouteDialog.vue";
import SheetPropertiesDialog from "./SheetPropertiesDialog.vue";
import SheetPaperDialog from "./SheetPaperDialog.vue";
import PartModelDialog from "./PartModelDialog.vue";
import WireNumberDialog from "./WireNumberDialog.vue";
import ConnectionDialog from "./ConnectionDialog.vue";
import ConnectionOrphanDialog from "./ConnectionOrphanDialog.vue";
import RenumberDialog from "./RenumberDialog.vue";
import WireNumberStateDialog from "./WireNumberStateDialog.vue";
import WireNumberFormatDialog from "./WireNumberFormatDialog.vue";
import { useWireNumbersStore } from "../stores/wireNumbers";
import TerminalEditorDialog from "./TerminalEditorDialog.vue";
import PlcIoDialog from "./PlcIoDialog.vue";
import PlcGenerateDialog from "./PlcGenerateDialog.vue";
import ReportDialog from "./ReportDialog.vue";
import PdfBookDialog from "./PdfBookDialog.vue";
import TemplateDialog from "./TemplateDialog.vue";
import FrameTemplateDialog from "./FrameTemplateDialog.vue";
import MacroSaveDialog from "./MacroSaveDialog.vue";
import NameplateDialog from "./NameplateDialog.vue";
import SymbolPickerDialog from "./SymbolPickerDialog.vue";
import SymbolEditorDialog from "./SymbolEditorDialog.vue";
import FrameEditorDialog from "./FrameEditorDialog.vue";
import BlockEditorDialog from "./BlockEditorDialog.vue";
import TitleBar from "./TitleBar.vue";
import SettingsDialog from "./settings/SettingsDialog.vue";
import ToastHost from "./ToastHost.vue";
import ConversionDialog from "./ConversionDialog.vue";
import UnsavedChangesDialog from "./UnsavedChangesDialog.vue";
import RecoveryDialog from "./RecoveryDialog.vue";
import BackupRestoreDialog from "./BackupRestoreDialog.vue";
import { useSymbolEditorStore } from "../stores/symbolEditor";
import { useMessagesStore } from "../stores/messages";
import { useSearchStore } from "../stores/search";
import { useSimulationStore } from "../stores/simulation";
import { useVariantsStore } from "../stores/variants";
import { useVerificationStore } from "../stores/verification";
import { panelToReveal, revealKey } from "./panelReveal";
import { anyModalOpen, closeTopModal, topModalAllowsHistory } from "./modalRegistry";

const store = useDocumentStore();
const ui = useUiStore();
watch(() => ui.propertiesOpen, savePropertiesOpen);
const search = useSearchStore();
const symbolEditor = useSymbolEditorStore();
const controller = reactive(new EditorController(store)) as EditorController;
// リアクティブな側で受ける (シートを切り替えて戻したツールと表示位置がリボンとステータスバーへ伝わる)
const detachController = controller.attach();
provide("controller", controller);
const files = useFileActions();

/** ショートカットの種類から実際のファイル操作へ。 */
const fileActionOf: Record<FileShortcut, () => Promise<boolean>> = {
  new: () => files.newProject(),
  open: () => files.openProject(),
  save: () => files.saveProject(),
  saveAs: () => files.saveProjectAs(),
};

function isEditableTarget(ev: KeyboardEvent) {
  const t = ev.target as HTMLElement | null;
  return !!t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable);
}

function isActivatableTarget(ev: KeyboardEvent) {
  const t = ev.target as HTMLElement | null;
  return !!t?.closest?.('button, a[href], summary, [role="button"], [role="tab"], [role="menuitem"]');
}

async function onKeyDown(ev: KeyboardEvent) {
  // ⌘F: 浮き検索バー。入力欄に居ても効かせる (検索バー自身の入力欄から開き直せるように)
  if ((ev.metaKey || ev.ctrlKey) && ev.key.toLowerCase() === "f") {
    ev.preventDefault();
    search.openBar();
    return;
  }
  // ファイル操作 (⌘N/⌘O/⌘S/⇧⌘S)。入力欄に居ても効かせる (保存はどこからでも) が、
  // モーダル中は効かせない (開いたままのモーダルの下で図面が差し替わるのを防ぐ)
  const shortcut = fileShortcutOf(ev, anyModalOpen());
  if (shortcut) {
    ev.preventDefault();
    void fileActionOf[shortcut]();
    return;
  }
  // Esc は最前面のダイアログを閉じる (閉じ方は各ダイアログが`useModal`で登録したもの)
  if (ev.key === "Escape" && closeTopModal()) {
    ev.preventDefault();
    return;
  }
  // シンボルエディタ: Deleteで選択中の図形を消す
  if (symbolEditor.open && (ev.key === "Delete" || ev.key === "Backspace") && !isEditableTarget(ev)) {
    symbolEditor.deleteSelection();
    ev.preventDefault();
    return;
  }
  if (isEditableTarget(ev)) return;
  // 端子台エディタは図面を編集するダイアログなので、開いたまま⌘Z/⇧⌘Zで戻せる
  // (ダイアログは revision を見てチャートを読み直す)
  const history = topModalAllowsHistory() ? historyShortcutOf(ev) : null;
  if (history) {
    ev.preventDefault();
    await (history === "undo" ? store.undo() : store.redo());
    return;
  }
  // モーダル表示中はキャンバスのショートカットを走らせない
  if (anyModalOpen()) return;
  // F2: 選んでいる配線の線番の欄へ移る
  if (ev.key === "F2") {
    ev.preventDefault();
    ui.propertiesOpen = true;
    useWireNumbersStore().focusRequest++;
    return;
  }
  // ブラウザ既定の動作 (Spaceのスクロール、Tabのフォーカス移動、Backspaceの「戻る」) は、
  // 動作を待つ前に止める (待ってからでは間に合わない)
  // フォーカスのあるボタンやリンクの Space / Enter は、そのボタンの操作として通す
  if ((ev.key === " " || ev.key === "Enter") && isActivatableTarget(ev)) return;
  const action = controller.keyAction(ev);
  if (!action) return;
  ev.preventDefault();
  await action();
}
function onKeyUp(ev: KeyboardEvent) {
  if (isEditableTarget(ev)) return;
  controller.onKeyUp(ev);
}

// 下部のパネルが並んで収まらないときは、いま開いた (実行した) パネルを見える位置へ動かす
const bottomPanels = ref<HTMLElement | null>(null);
const panels: (ComponentPublicInstance | null)[] = [];
const panelRef = (i: number) => (c: unknown) => {
  panels[i] = c as ComponentPublicInstance | null;
};
const simulation = useSimulationStore();
const verification = useVerificationStore();
const variants = useVariantsStore();
const messages = useMessagesStore();
const potentials = usePotentialsStore();
watch(
  () => [
    revealKey(simulation.panelOpen, simulation.runNo, simulation.running),
    revealKey(verification.panelOpen, verification.runNo, verification.running),
    revealKey(variants.panelOpen),
    revealKey(search.panelOpen),
    revealKey(messages.panelOpen),
    revealKey(potentials.panelOpen),
  ],
  (after, before) => {
    const i = panelToReveal(before, after);
    const area = bottomPanels.value;
    const panel = i === null ? null : panels[i]?.$el;
    if (area && panel instanceof HTMLElement) area.scrollTop += panel.getBoundingClientRect().top - area.getBoundingClientRect().top;
  },
  { flush: "post" },
);

onMounted(() => {
  window.addEventListener("keydown", onKeyDown);
  window.addEventListener("keyup", onKeyUp);
});
onBeforeUnmount(() => {
  detachController();
  window.removeEventListener("keydown", onKeyDown);
  window.removeEventListener("keyup", onKeyUp);
});
</script>

<template>
  <div class="editor">
    <TitleBar @new="files.newProject()" @open="files.openProject()" @save="files.saveProject()" />
    <RibbonBar />
    <div class="main-row">
      <LeftPanel />
      <!-- 図面タブはキャンバスの切り替え用なので、キャンバス直上に置く -->
      <div class="center-col">
        <FileTabs />
        <CanvasView />
        <ToastHost />
        <!-- 下部のパネルは同時に開ける。合計の高さを抑えて、図面の表示を半分以上残す (各パネルが縮む。検証結果とシミュレーションは縮めずに全体をスクロールする) -->
        <div ref="bottomPanels" class="bottom-panels">
          <SimulationPanel :ref="panelRef(0)" />
          <VerificationPanel :ref="panelRef(1)" />
          <VariantsPanel :ref="panelRef(2)" />
          <SearchResultsPanel :ref="panelRef(3)" />
          <MessagesPanel :ref="panelRef(4)" />
          <PotentialPanel :ref="panelRef(5)" />
        </div>
      </div>
      <PropertiesPanel v-show="ui.propertiesOpen" />
    </div>
    <StatusBar />
    <SymbolPickerDialog />
    <SettingsDialog />
    <!-- 改訂欄を上に重ねて開くので、シートのプロパティは改訂欄より前に置く -->
    <SheetPropertiesDialog />
    <RevisionsDialog />
    <WirePartsDialog />
    <TerminationRulesDialog />
    <TerminalCapacityDialog />
    <ElectricalSettingsDialog />
    <ProjectInfoDialog />
    <TagStyleDialog />
    <SheetPaperDialog />
    <RerouteDialog />
    <ArrangeDialog />
    <DraftSheetDialog />
    <PartModelDialog />
    <WireNumberDialog />
    <ConnectionDialog />
    <ConnectionOrphanDialog />
    <RenumberDialog />
    <WireNumberStateDialog />
    <WireNumberFormatDialog />
    <TerminalEditorDialog />
    <PlcIoDialog />
    <PlcGenerateDialog />
    <ReportDialog />
    <PdfBookDialog />
    <TemplateDialog />
    <FrameTemplateDialog />
    <MacroSaveDialog />
    <NameplateDialog />
    <SymbolEditorDialog />
    <FrameEditorDialog />
    <BlockEditorDialog />
    <RecoveryDialog />
    <BackupRestoreDialog />
    <ConversionDialog />
    <UnsavedChangesDialog />
  </div>
</template>

<style scoped>
.editor {
  display: flex;
  flex-direction: column;
  height: 100vh;
  overflow: hidden;
}
.main-row {
  display: flex;
  flex: 1;
  min-height: 0;
}
.center-col {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
  min-height: 0;
}
.bottom-panels {
  display: flex;
  flex-direction: column;
  flex: none;
  max-height: 45%;
  overflow-y: auto;
}
/* 各パネルは自分の高さの上限まで広がり、足りないときは縮んで中の一覧がスクロールする (見出しは隠れない) */
.bottom-panels > .panel {
  flex: 0 1 auto;
  min-height: 72px;
}
/* 検証結果とシミュレーションは他のパネルと並ぶときは縮めない。指摘の行を残し、収まらない分は下部の領域がスクロールする */
.bottom-panels > .panel.verification:not(:only-child),
.bottom-panels > .panel.simulation:not(:only-child) {
  flex-shrink: 0;
}
</style>
