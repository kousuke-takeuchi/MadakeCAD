// ファイル操作 (新規/開く/保存/名前を付けて保存/エクスポート)。
// OSのダイアログ・確認ダイアログはすべて`nativeDialogs` (Tauriのdialogプラグイン、
// Tauri外のブラウザ検証では`window.*`) を通す。webviewの`window.confirm`/`prompt`は
// 実装が無く無言で既定値を返すので、アプリの導線から直接呼んではならない。
// ファイルの状態(パス・未保存・最近使ったファイル)はprojectFile storeが持ち、ここは
// ダイアログと確認、ログ出力、失敗のトーストだけを担当する。

import { entityKindLabels, type EntityKind } from "../components/entityKindLabels";
import { documentName } from "../components/saveState";
import { i18n } from "../i18n";
import { ipc, type ExportReport, type KicadImportResult } from "../ipc";
import { useDocumentStore } from "../stores/document";
import { fileNameOf, isDxfPath, isKicadPath, useProjectFileStore } from "../stores/projectFile";
import { useConversionStore } from "../stores/conversion";
import { useTextEntryStore } from "../stores/textEntry";
import { useToastsStore, type ToastAction } from "../stores/toasts";
import { useUiStore } from "../stores/ui";
import { useUnsavedConfirmStore, type UnsavedChoice } from "../stores/unsavedConfirm";
import { errorKindOf, errorText, osErrorCode, type FileOperation } from "./errorText";
import { nativeDialogs, type DialogFilter, type NativeDialogs } from "./nativeDialogs";

type Filter = DialogFilter;

/** ファイル操作が使うダイアログ群。テストではメモリ実装を差し込む。 */
export interface FileDialogs {
  pickSave(defaultPath: string, filters: Filter[]): Promise<string | null>;
  pickOpen(filters: Filter[]): Promise<string | null>;
  /** 未保存の変更をどうするかの確認 (保存 / 保存しない / キャンセル)。 */
  confirmUnsaved(name: string): Promise<UnsavedChoice>;
}

/**
 * 保存先をOSの保存ダイアログで選ぶ (Tauri外ではプロンプト入力)。
 * 帳票ダイアログの「参照...」もこれを使う (モーダルの上のモーダルにはならない)。
 */
export async function pickSave(defaultPath: string, filters: Filter[]): Promise<string | null> {
  return nativeDialogs.save(defaultPath, filters, i18n.global.t("file.promptSave"));
}

/**
 * 「開けなかった」が「ファイルが無い」ときだけtrue。
 * 共有ドライブ未マウント・権限の揺れのような一時的な失敗で、有効なエントリを
 * 最近使ったファイルから恒久的に消さないための判定。
 */
export function isMissingFileError(message: string): boolean {
  // 番号3 (Windowsの「パスが見つからない」) はドライブが未接続のときにも返るので含めない
  return errorKindOf(message) === "notFound" && osErrorCode(message) !== 3;
}

/** 読み込める図面形式 (プロジェクト以外)。 */
export type ImportKind = "kicad" | "dxf";
/** 書き出せる図面形式 (シート1枚)。 */
export type SheetExportKind = "svg" | "pdf" | "dxf" | "kicad";

/** 拡張子から保存ダイアログのフィルタを作る (csv / pdf / svg …)。 */
export function filterFor(extension: string): Filter[] {
  return [{ name: extension.toUpperCase(), extensions: [extension] }];
}

/** 既定のダイアログ群 (ネイティブ層をそのまま使う)。 */
export function osFileDialogs(dialogs: NativeDialogs = nativeDialogs): FileDialogs {
  return {
    pickSave: (defaultPath, filters) =>
      dialogs.save(defaultPath, filters, i18n.global.t("file.promptSave")),
    pickOpen: (filters) => dialogs.open(filters, i18n.global.t("file.promptOpen")),
    confirmUnsaved: (name) => useUnsavedConfirmStore().ask(name),
  };
}

const osDialogs: FileDialogs = osFileDialogs();

export function useFileActions(dialogs: FileDialogs = osDialogs) {
  const store = useDocumentStore();
  const file = useProjectFileStore();
  const ui = useUiStore();
  const toasts = useToastsStore();
  const t = (key: string, params?: Record<string, unknown>) =>
    i18n.global.t(`file.${key}`, params ?? {});

  const projectFilter = (): Filter => ({
    name: t("projectFilter"),
    extensions: ["mdkproj"],
  });

  /**
   * 失敗のトースト。本文は「対象: 利用者向けの理由」。対象のパスと元のエラー文字列は
   * トーストに出さず、メッセージの一覧の行 (ツールチップとコピー) に残す。
   */
  function failureToast(
    title: string,
    name: string,
    e: unknown,
    operation: FileOperation,
    detail: string,
    actions?: ToastAction[],
  ) {
    toasts.push({
      kind: "err",
      title: i18n.global.t(`toast.${title}`),
      body: i18n.global.t("toast.body", { name, message: errorText(e, operation) }),
      actions,
      detail,
    });
  }

  /** 先頭の3件を「、」で並べ、残りは件数で示す (トーストに長い一覧を出さない)。 */
  function listed(items: string[]): string {
    const head = items.slice(0, 3).join(i18n.global.locale.value === "ja" || i18n.global.locale.value === "zh" ? "、" : ", ");
    return items.length > 3
      ? i18n.global.t("toast.more", { items: head, count: items.length - 3 })
      : head;
  }

  /**
   * 読み込みの結果のトースト。件数だけなら自動で消える「情報」、読み込まなかった種類や
   * 注意があれば、閉じるまで残る「警告」にする (ステータスバーは直近の1行しか表示しない)。
   */
  function importedToast(path: string, report: KicadImportResult["report"]) {
    const parts = [i18n.global.t("toast.importedCounts", { ...report })];
    if (report.skipped.length) {
      parts.push(
        i18n.global.t("toast.importedSkipped", { count: report.skipped.length, items: listed(report.skipped) }),
      );
    }
    if (report.warnings.length) {
      parts.push(i18n.global.t("toast.importedWarnings", { items: listed(report.warnings) }));
    }
    toasts.push({
      // 一覧には呼び出し側が全件の行を残すので、トーストの行は重ねない
      record: false,
      kind: parts.length > 1 ? "warn" : "info",
      title: i18n.global.t("toast.imported"),
      body: i18n.global.t("toast.body", { name: fileNameOf(path), message: parts.join(" ") }),
    });
  }

  function saveFailed(path: string, e: unknown) {
    failureToast("saveFailed", fileNameOf(path), e, "write", `${path}: ${String(e)}`, [
      { label: t("saveAs"), run: () => void saveProjectAs() },
    ]);
  }

  /**
   * 未保存の編集があればどうするか確認する。続行してよければ、その判断が対象にした
   * revisionを返す (中止ならnull)。「保存」は保存できたときだけ続行し、保存中に
   * エージェントなどの編集が届いて未保存のまま残っていれば、もう一度確認する。
   *
   * `covered`は、すでに判断を済ませたrevision。それから図面が変わっていなければ確認しない。
   */
  async function decideUnsaved(covered: number | null = null): Promise<number | null> {
    // 図面に入力している文字は、ほかの場所をクリックしたときと同じように先に確定する
    const typed = useTextEntryStore().settle();
    if (typed) await typed;
    // アプリ側の編集が画面に届く前でも、判断が済んでいない編集として数える
    const latest = () => Math.max(store.revision, file.stateRevision);
    for (;;) {
      // 判断はアプリ側の最新の状態で行う (元に戻して保存時と同じ内容になっていれば確認しない)
      if (file.document !== null) await file.refresh();
      if (!file.dirty || latest() === covered) break;
      const decided = latest();
      const choice = await dialogs.confirmUnsaved(
        documentName(file.fileName, store.project?.name, t("untitled")),
      );
      if (choice === "cancel") return null;
      if (choice === "discard") covered = decided;
      else if (!(await saveProject())) return null;
    }
    return latest();
  }

  async function confirmDiscard(): Promise<boolean> {
    return (await decideUnsaved()) !== null;
  }

  /**
   * 未保存の編集を確認してから、開くファイルを選んで読み込む。
   * 選んでいるあいだに届いた編集があれば、読み込む前にもう一度確認する。
   */
  async function pickAndOpen(filters: Filter[]): Promise<boolean> {
    const covered = await decideUnsaved();
    if (covered === null) return false;
    const path = await dialogs.pickOpen(filters);
    if (!path || (await decideUnsaved(covered)) === null) return false;
    return openPath(path);
  }

  /** 既定の保存ファイル名 (開いているファイル、無ければプロジェクト名)。 */
  function defaultSavePath(): string {
    return file.path ?? `${store.project?.name || t("untitled")}.mdkproj`;
  }

  const kicadFilter = (): Filter => ({ name: t("kicadFilter"), extensions: ["kicad_sch"] });
  const dxfFilter = (): Filter => ({ name: t("dxfFilter"), extensions: ["dxf"] });

  /** パスを開く (拡張子でKiCad / DXF読み込みとプロジェクト読み込みを振り分ける)。 */
  async function openPath(path: string, wireLayers?: string[]): Promise<boolean> {
    try {
      if (isKicadPath(path) || isDxfPath(path)) {
        const kind: ImportKind = isKicadPath(path) ? "kicad" : "dxf";
        const { report } =
          kind === "kicad" ? await file.importKicad(path) : await file.importDxf(path, wireLayers);
        const skipped = report.skipped.length
          ? t("importSkipped", { count: report.skipped.length })
          : "";
        if (report.skipped.length) {
          ui.log(
            i18n.global.t("toast.importedSkipped", { count: report.skipped.length, items: report.skipped.join(", ") }),
            "warning",
          );
        }
        ui.log(t("importLog", { ...report, what: t(`importKind.${kind}`), skipped }));
        for (const warning of report.warnings) ui.log(t("importWarningLog", { warning }), "warning");
        importedToast(path, report);
        // 配線レイヤが決まらなかったときは、レイヤを選んで読み直せることを知らせる
        if (file.lastDxf) {
          ui.log(t("dxfWireLayerHintLog", { layers: file.lastDxf.layers.join(", ") }), "warning");
        }
      } else {
        const { notes, conversion } = await file.open(path);
        ui.log(t("openLog", { path }));
        if (conversion) useConversionStore().show(fileNameOf(path), notes ?? [], conversion);
      }
      return true;
    } catch (e) {
      const message = String(e);
      // ファイルが無くなっていたときだけ一覧から外す。一時的に開けなかった (共有ドライブが
      // 未マウント・権限の揺れ) だけのエントリは残す
      if (isMissingFileError(message)) file.removeRecent(path);
      const title = isKicadPath(path) || isDxfPath(path) ? "importFailed" : "openFailed";
      failureToast(title, fileNameOf(path), message, "read", `${path}: ${message}`);
      return false;
    }
  }

  async function saveTo(path: string, document: string | null): Promise<boolean> {
    try {
      await file.saveAs(path, document);
      ui.log(t("saveLog", { path }));
      return true;
    } catch (e) {
      saveFailed(path, e);
      return false;
    }
  }

  /** 保存先を選んで保存する。 */
  async function saveProjectAs(): Promise<boolean> {
    // 選んでいる間に図面が入れ替わったら、選んだファイルへ別の図面を書かない
    if (file.document !== null) await file.refresh();
    const document = file.document;
    const path = await dialogs.pickSave(defaultSavePath(), [projectFilter()]);
    if (!path) return false;
    return saveTo(path, document);
  }

  /**
   * 上書き保存。保存先が未定なら「名前を付けて保存」になる。
   * 保存先が決まっているかの判定はstoreの`save()`に任せる (分岐は1か所)。
   */
  async function saveProject(): Promise<boolean> {
    try {
      const saved = await file.save();
      if (saved) {
        ui.log(t("saveLog", { path: saved }));
        return true;
      }
    } catch (e) {
      saveFailed(file.path ?? "", e);
      return false;
    }
    return saveProjectAs();
  }

  /** 帳票CSV (部品表 / 電線リスト) を書き出す。 */
  async function exportCsv(
    defaultName: string,
    what: string,
    write: (path: string) => Promise<unknown>,
  ): Promise<void> {
    const path = await dialogs.pickSave(defaultName, filterFor("csv"));
    if (!path) return;
    try {
      await write(path);
    } catch (e) {
      failureToast("exportFailed", fileNameOf(path), e, "write", `${what} ${path}: ${String(e)}`);
      return;
    }
    ui.log(t("exportLog", { what, path }));
  }

  return {
    /**
     * 閉じる/リロードしてよいか (未保存の編集があれば確認する)。
     * ウィンドウの閉じる要求のガード (`closeGuard`) がこれを使う。
     */
    confirmClose(): Promise<boolean> {
      return confirmDiscard();
    },
    /** 空の新規プロジェクトを始める。未保存の編集があれば先に確認する。 */
    async newProject(): Promise<boolean> {
      if (!(await confirmDiscard())) return false;
      try {
        await file.create(t("untitled"));
      } catch (e) {
        failureToast("newFailed", t("untitled"), e, "write", String(e));
        return false;
      }
      ui.log(t("newLog"));
      return true;
    },
    /** OSのダイアログでファイルを選んで開く。未保存の編集があれば先に確認する。 */
    async openProject(): Promise<boolean> {
      return pickAndOpen([projectFilter(), kicadFilter(), dxfFilter()]);
    },
    /** KiCad回路図 / DXFを選んで読み込む (リボン「読み込み/書き出し」)。未保存の編集があれば先に確認する。 */
    async importFile(kind: ImportKind): Promise<boolean> {
      return pickAndOpen([kind === "kicad" ? kicadFilter() : dxfFilter()]);
    },
    /**
     * 直前に読み込んだDXFを、選んだ配線レイヤで読み直す (リボンの「配線レイヤ」ボタン)。
     * 警告に挙がったレイヤ名がそのままボタンになるので、指定を打ち込まなくても絞れる。
     */
    async reimportDxfWithWireLayer(layer: string): Promise<boolean> {
      const last = file.lastDxf;
      if (!last) return false;
      if (!(await confirmDiscard())) return false;
      ui.log(t("dxfReimportLog", { layer, path: last.path }));
      return openPath(last.path, [layer]);
    },
    /** 表示中のシートをDXF / KiCad回路図 / SVG / PDFで書き出す。 */
    async exportSheet(kind: SheetExportKind): Promise<boolean> {
      const sheet = store.activeSheet;
      if (!sheet) {
        ui.log(t("noSheetLog"), "warning");
        return false;
      }
      const extension = kind === "kicad" ? "kicad_sch" : kind;
      const path = await dialogs.pickSave(`${sheet.name}.${extension}`, [
        kind === "kicad" ? kicadFilter() : kind === "dxf" ? dxfFilter() : filterFor(kind)[0],
      ]);
      if (!path) return false;
      let report: ExportReport | null = null;
      try {
        if (kind === "svg") await ipc.exportSvg(sheet.id, path);
        else if (kind === "pdf") await ipc.exportPdf(sheet.id, path);
        else if (kind === "dxf") report = await ipc.exportDxf(sheet.id, path);
        else report = await ipc.exportKicad(sheet.id, path);
      } catch (e) {
        failureToast("exportFailed", fileNameOf(path), e, "write", `${path}: ${String(e)}`);
        return false;
      }
      ui.log(t("exportLog", { what: t(`exportKind.${kind}`), path }));
      // DXF / KiCadは「何を何件出して、何を出さなかったか」を書き出し側が返す
      if (report) {
        const labels = entityKindLabels(i18n.global.t);
        const counts = Object.entries(report.counts)
          .map(([k, n]) => `${labels[k as EntityKind] ?? k} ${n}`)
          .join(" / ");
        if (counts) ui.log(t("exportCountsLog", { counts }));
        for (const skipped of report.skipped) ui.log(t("exportSkippedLog", { skipped }), "warning");
        if (report.skipped.length) {
          toasts.push({
            record: false,
            kind: "warn",
            title: i18n.global.t("toast.exportedPartly"),
            body: i18n.global.t("toast.body", {
              name: fileNameOf(path),
              message: i18n.global.t("toast.exportedSkipped", { items: listed(report.skipped) }),
            }),
          });
        }
      }
      return true;
    },
    /** 最近使ったファイルを開く。開けなければ一覧から外す。 */
    async openRecent(path: string): Promise<boolean> {
      if (!(await confirmDiscard())) return false;
      return openPath(path);
    },
    saveProject,
    saveProjectAs,
    exportSvg(): Promise<boolean> {
      return this.exportSheet("svg");
    },
    exportPdf(): Promise<boolean> {
      return this.exportSheet("pdf");
    },
    exportBom(): Promise<void> {
      return exportCsv(t("bomFile"), t("exportBom"), (path) => ipc.exportBom(path));
    },
    exportWireList(): Promise<void> {
      return exportCsv(t("wireListFile"), t("exportWireList"), (path) => ipc.exportWireList(path));
    },
  };
}
