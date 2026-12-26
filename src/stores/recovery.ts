// 自動保存と復元。未保存の変更を一定の間隔で復元用のファイルへ書き、保存・新規・開く・終了で
// 消す (残るのは異常終了のときだけ)。ファイルの読み書きはRust側で行う。
//
// 消すのはこの起動で書いたものだけ。前回の起動で残ったものは、「自動保存した内容を破棄」か、
// 復元して保存したときにだけ消す。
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

/** 自動保存の書き直しまでの待ち時間 (画面が図面の変化に追いつくのを待つ)。 */
const RETRY_MS = 1000;

/** この回数の編集がたまると、間隔を待たずに自動保存する。 */
const EDITS_PER_AUTOSAVE = 50;

/**
 * 書き込み中の自動保存。書いている間に図面が入れ替わったり保存されたりすると、`fate`が
 * `current` (いまの図面のもの) から`keep` (残す) か`remove` (書き終わったら消す) に変わる。
 */
interface PendingWrite {
  fate: "current" | "keep" | "remove";
  /** 書き終わったときのid。 */
  id: string | null;
  done: Promise<void>;
}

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
  /** 起動時の確認として開いたか (リボンから開いたときはfalse)。 */
  const atStartup = ref(false);
  const selectedId = ref<string | null>(null);
  const checked = ref<string[]>([]);
  /** 「バックアップから復元」ダイアログ。nullなら閉じている。 */
  const backup = ref<BackupDialog | null>(null);
  const busy = ref(false);

  /** この起動で書いた、いま開いている図面の自動保存のid。 */
  let owned = new Set<string>();
  /** いまの図面の復元に使った、前回の起動の自動保存のid。保存できたときだけ消す。 */
  let restored = new Set<string>();
  /** `owned`と`restored`の図面のid。その図面が画面の外で保存されたら、自動保存を削除する。 */
  let ownedDocument: string | null = null;
  /** 編集の回数を数え始めたrevision。 */
  let countedFrom = 0;
  let pending: PendingWrite | null = null;
  let retry: ReturnType<typeof setTimeout> | null = null;
  let failureShown = false;
  let startupChecked = false;
  let timer: ReturnType<typeof setInterval> | null = null;
  let stops: (() => void)[] = [];
  /** 途中の削除。同じ図面の自動保存は同じidになるので、終わるまで次を書かない。 */
  let removing: Promise<unknown> | null = null;

  function toastError(title: string, e: unknown, operation: "read" | "write") {
    toasts.push({ kind: "err", title: t(title), body: errorText(e, operation), detail: String(e) });
  }

  /** 消せなくても操作は続ける (残った自動保存は次の起動で確認される)。 */
  async function remove(ids: Iterable<string>) {
    const own = removeEach(ids);
    const all = Promise.all([removing, own]).finally(() => {
      if (removing === all) removing = null;
    });
    removing = all;
    await own;
  }

  async function removeEach(ids: Iterable<string>) {
    for (const id of ids) {
      try {
        await ipc.discardAutosave(id);
        entries.value = entries.value.filter((e) => e.id !== id);
        restored.delete(id);
        // 置き換わった古いものは`owned`に無いので、ここで状態は変わらない
        if (owned.delete(id)) autosaved.value = null;
      } catch (e) {
        toastError("discardFailed", e, "write");
      }
    }
  }

  /**
   * いまの図面の自動保存を手放し、この起動で書いたもののidを返す (ファイルはまだ残っている)。
   * 書き込み中のものは、書き終わったときに`fate`のとおりにする。
   */
  function forget(fate: "keep" | "remove"): Set<string> {
    const previous = owned;
    owned = new Set();
    restored = new Set();
    countedFrom = doc.revision;
    if (pending?.fate === "current") pending.fate = fate;
    if (retry !== null) clearTimeout(retry);
    retry = null;
    autosaved.value = null;
    saveFailed.value = false;
    return previous;
  }

  /**
   * 入れ替えの前に、いまの図面の自動保存を控える。返した関数を入れ替えの後で呼ぶと、控えたものを
   * 手放してidを返す。この画面からの入れ替えでも、知らせが先に届くと外からの入れ替えとして
   * 手放されるので、後から調べても分からない。
   */
  function capture(): () => Set<string> {
    const before = [...owned];
    const write = pending?.fate === "current" ? pending : null;
    return () => {
      const ids = new Set([...before, ...forget("remove")]);
      if (write) write.fate = "remove";
      if (write?.id) ids.add(write.id);
      return ids;
    };
  }

  function released(write: PendingWrite): boolean {
    return write.fate !== "current";
  }

  async function write(own: PendingWrite) {
    if (removing) {
      await removing;
      // 待っている間に図面が入れ替わったか、保存された
      if (own !== pending || released(own)) return;
    }
    const revision = doc.revision;
    try {
      const meta = await ipc.writeAutosave(file.path, revision);
      if (meta === "stale") {
        // 図面がこの画面より先に進んでいる。追いついたころにもう一度書く
        if (own.fate === "current") retry ??= setTimeout(retryWrite, RETRY_MS);
        return;
      }
      if (!meta) return;
      own.id = meta.id;
      if (own.fate === "remove") return await remove([meta.id]);
      if (own.fate === "keep") return;
      // 同じ図面の、この起動で書いた古い自動保存 (保存先が無かった頃のものなど) は置き換わった
      const replaced = [...owned].filter((id) => id !== meta.id);
      owned = new Set([meta.id]);
      autosaved.value = { revision, time: meta.saved_at };
      failureShown = false;
      await remove(replaced);
    } catch (e) {
      // 間隔ごとに同じ失敗を重ねて出さない
      if (!failureShown) toastError("autosaveFailed", e, "write");
      failureShown = true;
    }
  }

  /** 未保存の変更があり、前回の自動保存から変わっていれば書く。 */
  async function writeNow() {
    if (pending || !settings.settings.autosave_enabled || !file.dirty) return;
    if (autosaved.value?.revision === doc.revision) return;
    const own: PendingWrite = { fate: "current", id: null, done: Promise.resolve() };
    ownedDocument = file.document;
    countedFrom = doc.revision;
    pending = own;
    own.done = write(own).finally(() => (pending = null));
    await own.done;
  }

  function retryWrite() {
    retry = null;
    void writeNow();
  }

  function restartTimer() {
    if (timer !== null) clearInterval(timer);
    timer = null;
    const { autosave_enabled, autosave_interval_min } = settings.settings;
    if (!autosave_enabled) return;
    const minutes = Math.min(60, Math.max(1, autosave_interval_min || 1));
    timer = setInterval(() => void writeNow(), minutes * 60_000);
  }

  /** いまの図面が保存された: この図面の自動保存と、復元元を削除する。 */
  function removeSaved() {
    const used = [...restored];
    void remove(new Set([...used, ...forget("remove")]));
  }

  /** 画面に、調べ終わったファイル状態より新しい編集があるか。 */
  function hasNewerEdits(): boolean {
    return doc.revision > file.stateRevision;
  }

  /**
   * 画面から保存できた。保存の間に届いた編集はファイルに無いので、あれば自動保存を消さずに
   * 書き直す (古い自動保存は、書き直したときに置き換わる)。
   */
  function afterSave() {
    if (!hasNewerEdits()) return removeSaved();
    saveFailed.value = false;
    void remove([...restored]);
    void writeNow();
  }

  /** アプリの起動時に1回呼ぶ。 */
  function start() {
    stop();
    countedFrom = doc.revision;
    const unsubscribe = file.$onAction(({ name, after, onError }) => {
      if (name === "replacedFromOutside") {
        // 画面の外からの入れ替え: 確認を経ていないので、前の図面の自動保存は残す
        after(() => {
          forget("keep");
          void refreshEntries();
        });
      } else if (name === "apply") {
        // 画面の外の保存や、保存時と同じ内容に戻した場合
        after((applied) => {
          if (!applied || file.unsaved || hasNewerEdits()) return;
          if (ownedDocument === null || file.document !== ownedDocument) return;
          if (owned.size || restored.size || pending) removeSaved();
        });
      } else if (name === "saveAs") {
        after(afterSave);
        onError(() => (saveFailed.value = true));
      } else if (REPLACING.includes(name)) {
        const release = capture();
        after(() => void remove(release()));
      }
    }, true);
    const unwatch = watch(
      [() => settings.settings.autosave_enabled, () => settings.settings.autosave_interval_min],
      restartTimer,
      { immediate: true },
    );
    const unwatchEdits = watch(
      () => doc.revision,
      (revision) => {
        if (revision - countedFrom >= EDITS_PER_AUTOSAVE) void writeNow();
      },
    );
    stops = [unsubscribe, unwatch, unwatchEdits];
  }

  function stop() {
    for (const s of stops) s();
    stops = [];
    if (timer !== null) clearInterval(timer);
    timer = null;
    if (retry !== null) clearTimeout(retry);
    retry = null;
  }

  /**
   * アプリを終えることが決まった (保存したか「保存しない」を選んだ)。書き込み中のものは
   * 書き終わるのを待つ (待たずに終えると、消すつもりの内容が残る)。
   */
  async function closing() {
    const written = pending?.done;
    const ids = forget("remove");
    await written;
    await remove(ids);
    await removing;
  }

  function showEntries(found: AutosaveEntry[], startup: boolean) {
    atStartup.value = startup;
    entries.value = found;
    checked.value = found.filter((e) => e.readable).map((e) => e.id);
    selectedId.value = (found.find((e) => e.readable) ?? found[0])?.id ?? null;
    dialogOpen.value = found.length > 0;
  }

  /** 残っている自動保存。いま開いている図面自身のものは含めない。 */
  async function listEntries(): Promise<AutosaveEntry[]> {
    // 書き込み中のものは、書き終わるまでどの図面のものか決まらない
    await pending?.done;
    try {
      return (await ipc.listAutosaves()).filter((e) => !owned.has(e.id));
    } catch (e) {
      useUiStore().log(String(e), "error");
      return [];
    }
  }

  /** 一覧を読み直す (リボンのボタンを使えるかどうかに反映する)。表示中のダイアログは変えない。 */
  async function refreshEntries() {
    const found = await listEntries();
    if (!dialogOpen.value) entries.value = found;
  }

  /** 起動時の確認 (1回だけ)。 */
  async function checkStartup() {
    if (startupChecked) return;
    startupChecked = true;
    const found = await listEntries();
    if (found.length) showEntries(found, true);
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
      // 未保存かどうかの判断は確認側が行う (アプリ側の最新の状態を読む)
      if (!(await confirm())) return false;
      const release = capture();
      const { patch, original_path } = await ipc.restoreStaged();
      file.applyReplacement(patch);
      file.lastDxf = null;
      // ファイルに書くまで未保存として扱う
      await file.replacedBy(patch, original_path, true);
      return { previous: release() };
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
    dialogOpen.value = false;
    await keepRestored(id, done.previous);
    return true;
  }

  /** 自動保存から復元したあと: 復元元を残したまま、入れ替わる前の図面のものを消す。 */
  async function keepRestored(id: string, previous: Set<string>) {
    // この起動で書いたものから復元したなら、書き直したときに置き換えてよい
    if (previous.delete(id)) owned = new Set([id]);
    else restored = new Set([id]);
    ownedDocument = file.document;
    await remove(previous);
    // 確認の「保存」で消えていても、復元した内容がすぐに残るようにする
    await pending?.done;
    await writeNow();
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
    const id = current.candidates.find((c) => c.kind === kind)?.id ?? null;
    const done = await replaceWith(
      () => (id === null ? ipc.stageBackup(current.path, kind) : ipc.stageAutosave(id)),
      confirm,
    );
    if (!done) return false;
    backup.value = null;
    if (id === null) await remove(done.previous);
    else await keepRestored(id, done.previous);
    return true;
  }

  /** リボンの「バックアップから復元」。保存先が無ければ、残っている自動保存を見せる。 */
  async function openFromRibbon() {
    const path = file.path;
    if (!path) {
      const found = await listEntries();
      entries.value = found;
      if (found.length) showEntries(found, false);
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
    useUiStore().hint(t("backupTitle", { name: fileNameOf(path) }));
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
    atStartup,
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
