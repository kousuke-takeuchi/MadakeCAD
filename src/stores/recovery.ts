// 自動保存と復元。未保存の変更を一定の間隔で復元用のファイルへ書き、保存・新規・開く・終了で
// 消す (残るのは異常終了のときだけ)。ファイルの読み書きはRust側で行う。
//
// 保存や図面の入れ替えは`projectFile`の操作を購読して知る (呼び出し元ごとに手を入れない)。

import { defineStore } from "pinia";
import { ref, watch } from "vue";
import { errorText } from "../composables/errorText";
import { i18n } from "../i18n";
import { ipc, type AutosaveEntry, type BackupCandidate, type BackupKind } from "../ipc";
import { useDocumentStore } from "./document";
import { fileNameOf, useProjectFileStore } from "./projectFile";
import { useSettingsStore } from "./settings";
import { useToastsStore } from "./toasts";
import { useUiStore } from "./ui";

/** 図面をまるごと入れ替える`projectFile`の操作。 */
const REPLACING = ["create", "open", "importKicad", "importDxf"];

export interface BackupDialog {
  path: string;
  candidates: BackupCandidate[];
  selected: BackupKind | null;
}

export const useRecoveryStore = defineStore("recovery", () => {
  const doc = useDocumentStore();
  const file = useProjectFileStore();
  const settings = useSettingsStore();
  const toasts = useToastsStore();
  const t = (key: string, params?: Record<string, unknown>) =>
    i18n.global.t(`recovery.${key}`, params ?? {});

  /** いまの内容を自動保存したときのrevisionと時刻 (UNIX秒)。 */
  const autosaved = ref<{ revision: number; time: number } | null>(null);
  /** 直前の保存に失敗した (次に保存か入れ替えができるまで)。 */
  const saveFailed = ref(false);
  /** 起動時の復元ダイアログ。 */
  const entries = ref<AutosaveEntry[]>([]);
  const dialogOpen = ref(false);
  const selectedId = ref<string | null>(null);
  const checked = ref<string[]>([]);
  /** 「バックアップから復元」ダイアログ。nullなら閉じている。 */
  const backup = ref<BackupDialog | null>(null);
  const busy = ref(false);

  /** いま開いている図面のものである自動保存のid。 */
  let owned = new Set<string>();
  /** 保存や入れ替えのたびに増える。書き込みの途中で増えたら、書いたものは古いので消す。 */
  let generation = 0;
  let writing = false;
  let failureShown = false;
  let startupChecked = false;
  let timer: ReturnType<typeof setInterval> | null = null;
  let stops: (() => void)[] = [];

  function toastError(title: string, e: unknown, operation: "read" | "write") {
    useUiStore().log(`${t(title)}: ${String(e)}`);
    toasts.push({ kind: "err", title: t(title), body: errorText(e, operation) });
  }

  /** 消せなくても操作は続ける (残った自動保存は次の起動で確認される)。 */
  async function remove(ids: Iterable<string>) {
    for (const id of ids) {
      try {
        await ipc.discardAutosave(id);
        entries.value = entries.value.filter((e) => e.id !== id);
        if (owned.delete(id)) autosaved.value = null;
      } catch (e) {
        toastError("discardFailed", e, "write");
      }
    }
  }

  /** いまの図面の自動保存を忘れる (ファイルは残す)。 */
  function forget(): Set<string> {
    const previous = owned;
    owned = new Set();
    generation += 1;
    autosaved.value = null;
    saveFailed.value = false;
    return previous;
  }

  /** 未保存の変更があり、前回の自動保存から変わっていれば書く。 */
  async function writeNow() {
    if (writing || !settings.settings.autosave_enabled || !file.dirty) return;
    const revision = doc.revision;
    if (autosaved.value?.revision === revision) return;
    const started = generation;
    writing = true;
    try {
      const meta = await ipc.writeAutosave(file.path);
      if (!meta) return;
      if (generation !== started) {
        await remove([meta.id]);
        return;
      }
      // 同じ図面の古い自動保存 (復元元や、保存先が無かった頃のもの) は置き換わった
      const stale = [...owned].filter((id) => id !== meta.id);
      owned = new Set([meta.id]);
      autosaved.value = { revision, time: meta.saved_at };
      failureShown = false;
      await remove(stale);
    } catch (e) {
      // 間隔ごとに同じ失敗を重ねて出さない
      if (!failureShown) toastError("autosaveFailed", e, "write");
      failureShown = true;
    } finally {
      writing = false;
    }
  }

  function restartTimer() {
    if (timer !== null) clearInterval(timer);
    timer = null;
    const { autosave_enabled, autosave_interval_min } = settings.settings;
    if (!autosave_enabled) return;
    const minutes = Math.min(60, Math.max(1, autosave_interval_min || 1));
    timer = setInterval(() => void writeNow(), minutes * 60_000);
  }

  /** アプリの起動時に1回呼ぶ。 */
  function start() {
    stop();
    const unsubscribe = file.$onAction(({ name, after, onError }) => {
      if (name === "replacedFromOutside") {
        // 画面の外からの入れ替え: 確認を経ていないので、前の図面の自動保存は残す
        after(() => void forget());
      } else if (name === "saveAs" || REPLACING.includes(name)) {
        const before = [...owned];
        after(async () => {
          await remove(new Set([...before, ...forget()]));
        });
        if (name === "saveAs") onError(() => (saveFailed.value = true));
      }
    }, true);
    const unwatch = watch(
      [() => settings.settings.autosave_enabled, () => settings.settings.autosave_interval_min],
      restartTimer,
      { immediate: true },
    );
    stops = [unsubscribe, unwatch];
  }

  function stop() {
    for (const s of stops) s();
    stops = [];
    if (timer !== null) clearInterval(timer);
    timer = null;
  }

  /** ウィンドウを閉じることが決まった (保存したか「保存しない」を選んだ)。 */
  async function closing() {
    await remove(forget());
  }

  function showEntries(found: AutosaveEntry[]) {
    entries.value = found;
    checked.value = found.filter((e) => e.readable).map((e) => e.id);
    selectedId.value = (found.find((e) => e.readable) ?? found[0])?.id ?? null;
    dialogOpen.value = found.length > 0;
  }

  async function listEntries(): Promise<AutosaveEntry[]> {
    try {
      return await ipc.listAutosaves();
    } catch (e) {
      useUiStore().log(String(e));
      return [];
    }
  }

  /** 起動時の確認 (1回だけ)。 */
  async function checkStartup() {
    if (startupChecked) return;
    startupChecked = true;
    const found = await listEntries();
    if (found.length) showEntries(found);
  }

  function toggle(id: string) {
    if (!entries.value.find((e) => e.id === id)?.readable) return;
    checked.value = checked.value.includes(id)
      ? checked.value.filter((c) => c !== id)
      : [...checked.value, id];
  }

  /** 「破棄」の対象。読めない行はチェックできないので、何もチェックしていなければ選んだ行。 */
  function discardTargets(): string[] {
    if (checked.value.length) return [...checked.value];
    const selected = entries.value.find((e) => e.id === selectedId.value);
    return selected && !selected.readable ? [selected.id] : [];
  }

  async function discard(ids: string[]) {
    await remove(ids);
    checked.value = checked.value.filter((id) => !ids.includes(id));
    if (!entries.value.some((e) => e.id === selectedId.value)) {
      selectedId.value = entries.value[0]?.id ?? null;
    }
    if (!entries.value.length) dialogOpen.value = false;
  }

  function later() {
    dialogOpen.value = false;
  }

  /**
   * 内容を読んで預け、未保存の確認を済ませてから図面を入れ替える。確認で「保存」を選ぶと
   * `.bak`と自動保存が書き換わるので、読むのは必ず確認の前。
   */
  async function replaceWith(stage: () => Promise<void>, confirm: () => Promise<boolean>) {
    if (busy.value) return false;
    busy.value = true;
    try {
      await stage();
      if (file.dirty && !(await confirm())) return false;
      const before = [...owned];
      const { patch, original_path } = await ipc.restoreStaged();
      file.applyReplacement(patch);
      file.path = original_path;
      file.lastDxf = null;
      // どのrevisionとも一致しない値: ファイルに書くまで未保存として扱う
      file.savedRevision = -1;
      return { previous: new Set([...before, ...forget()]) };
    } catch (e) {
      toastError("restoreFailed", e, "read");
      return false;
    } finally {
      busy.value = false;
    }
  }

  /** 自動保存を未保存の状態で開く。 */
  async function restore(id: string, confirm: () => Promise<boolean>): Promise<boolean> {
    if (!entries.value.find((e) => e.id === id)?.readable) return false;
    const done = await replaceWith(() => ipc.stageAutosave(id), confirm);
    if (!done) return false;
    done.previous.delete(id);
    await remove(done.previous);
    owned = new Set([id]);
    dialogOpen.value = false;
    // 確認の「保存」で消えていても、復元した内容がすぐに残るようにする
    await writeNow();
    return true;
  }

  function selectBackup(kind: BackupKind) {
    if (backup.value?.candidates.find((c) => c.kind === kind)?.readable) {
      backup.value.selected = kind;
    }
  }

  async function restoreBackup(confirm: () => Promise<boolean>): Promise<boolean> {
    const current = backup.value;
    const kind = current?.selected;
    if (!current || !kind) return false;
    const done = await replaceWith(() => ipc.stageBackup(current.path, kind), confirm);
    if (!done) return false;
    await remove(kind === "autosave" ? [] : done.previous);
    backup.value = null;
    if (kind === "autosave") {
      // 自動保存がオフで書き直さなくても、次の保存で消せるようにidを覚える
      const same = (await listEntries()).filter((e) => e.original_path === current.path);
      owned = new Set(same.map((e) => e.id));
      await writeNow();
    }
    return true;
  }

  /** リボンの「バックアップから復元」。保存先が無ければ、残っている自動保存を見せる。 */
  async function openFromRibbon() {
    const path = file.path;
    if (!path) {
      const found = await listEntries();
      if (found.length) showEntries(found);
      else toasts.push({ kind: "info", title: t("noBackup"), body: t("noBackupUnsaved") });
      return;
    }
    let candidates: BackupCandidate[];
    try {
      candidates = await ipc.listBackups(path);
    } catch (e) {
      toastError("restoreFailed", e, "read");
      return;
    }
    if (!candidates.length) {
      toasts.push({ kind: "info", title: t("noBackup"), body: t("noBackupFile") });
      return;
    }
    const readable = (kind: BackupKind) => candidates.find((c) => c.kind === kind && c.readable);
    const selected = (["bak", "autosave", "current"] as const).find(readable) ?? null;
    useUiStore().log(t("backupTitle", { name: fileNameOf(path) }));
    backup.value = { path, candidates, selected };
  }

  function closeBackup() {
    backup.value = null;
  }

  return {
    autosaved,
    saveFailed,
    entries,
    dialogOpen,
    selectedId,
    checked,
    backup,
    busy,
    start,
    stop,
    writeNow,
    closing,
    checkStartup,
    toggle,
    discardTargets,
    discard,
    later,
    restore,
    openFromRibbon,
    selectBackup,
    restoreBackup,
    closeBackup,
  };
});
