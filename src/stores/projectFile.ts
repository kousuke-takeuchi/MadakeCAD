// プロジェクトファイルの状態: いま開いている`.mdkproj`のパス、未保存の編集の有無、
// 最近使ったファイル。図面そのものはdocument storeのミラーで、ここは「どのファイルと
// 対応しているか」だけを持つ。ファイルの読み書きはRust側(IPC)で行う。
//
// 保存先と未保存はアプリ側 (Rustのセッション) が正で、ここはその写し (`doc:file`と`file_state`)。
// 画面の操作の直後と、知らせが届くまでの編集は、安全な側 (未保存) に見せる。

import { defineStore } from "pinia";
import { ipc, type FileState, type KicadImportResult, type Patch } from "../ipc";
import { dropPendingHistory, useDocumentStore } from "./document";

/** 最近使ったファイルの上限 (リボンのホームタブに3件ずつの縦列で並ぶ)。 */
export const RECENT_LIMIT = 8;
/** 最近使ったファイルの保存キー (localStorage)。 */
export const RECENT_STORAGE_KEY = "madakecad.recentProjects";

/** 最近使ったファイル一覧の保管先。既定はlocalStorage、テストはメモリ実装を差し込む。 */
export interface RecentStorage {
  get(): string[];
  set(list: string[]): void;
}

/**
 * 既定の保管先 (localStorage)。壊れたJSON・配列でない値・文字列以外の要素は落とし、
 * 保管できない環境 (プライベートモード・quota超過) では一覧をセッション内だけに留める。
 */
export function localRecentStorage(): RecentStorage {
  return {
    get() {
      try {
        const raw = globalThis.localStorage?.getItem(RECENT_STORAGE_KEY);
        const parsed: unknown = raw ? JSON.parse(raw) : [];
        return Array.isArray(parsed) ? parsed.filter((p): p is string => typeof p === "string") : [];
      } catch {
        return [];
      }
    },
    set(list) {
      try {
        globalThis.localStorage?.setItem(RECENT_STORAGE_KEY, JSON.stringify(list));
      } catch {
        // 保管できない環境(プライベートモード等)では一覧はセッション内だけ生きる
      }
    },
  };
}

/** パスの末尾のファイル名 (区切りは`/`と`\`の両方を見る)。 */
export function fileNameOf(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

/** `.kicad_sch`ならKiCadの回路図として読み込む (プロジェクトファイルではない)。 */
export function isKicadPath(path: string): boolean {
  return path.toLowerCase().endsWith(".kicad_sch");
}

/** `.dxf`ならAutoCAD Electrical / EPLAN の中間形式として読み込む (プロジェクトファイルではない)。 */
export function isDxfPath(path: string): boolean {
  return path.toLowerCase().endsWith(".dxf");
}

/** 直前に読み込んだDXFと、その読み込みが挙げた配線レイヤの候補。 */
export interface LastDxfImport {
  path: string;
  /** 線分があったレイヤ名。配線レイヤが決まらなかったときだけ入る。 */
  layers: string[];
}

interface ProjectFileState {
  /** いま開いている`.mdkproj`のパス。新規・KiCad読込直後はnull (保存先未定)。 */
  path: string | null;
  /** `unsaved`を調べたrevision。画面の図面がこれより先なら未保存として扱う。 */
  stateRevision: number;
  /** `stateRevision`の内容が保存した内容と違うか。 */
  unsaved: boolean;
  /** 適用した知らせの番号と、図面のid (アプリ側とつながっていなければnull)。 */
  serial: number;
  document: string | null;
  /** 画面で図面が入れ替わった回数 (保存の間の入れ替えを見分ける)。 */
  replacements: number;
  /** 最近使ったファイル (新しい順)。 */
  recent: string[];
  storage: RecentStorage;
  /**
   * 直前のDXF読み込みで配線レイヤが決まらなかったときの、ファイルとレイヤ候補。
   * 「このレイヤで読み直す」の導線 (リボン) がこれを使う。決まっていればnull。
   */
  lastDxf: LastDxfImport | null;
}

export const useProjectFileStore = defineStore("projectFile", {
  state: (): ProjectFileState => ({
    path: null,
    stateRevision: 0,
    unsaved: false,
    serial: 0,
    document: null,
    replacements: 0,
    recent: [],
    storage: localRecentStorage(),
    lastDxf: null,
  }),

  getters: {
    /** 保存した内容と違うか (未保存の印・閉じる前の確認・自動保存が使う)。 */
    dirty(state): boolean {
      return useDocumentStore().revision !== state.stateRevision || state.unsaved;
    },
    /** 開いているファイルの名前 (パス無しならnull)。 */
    fileName(state): string | null {
      return state.path ? fileNameOf(state.path) : null;
    },
  },

  actions: {
    /**
     * 起動直後に呼ぶ: 読み込み済みのドキュメントを「保存済み」の基準にし、
     * 最近使ったファイルを保管先から読む。
     * 保管データが重複・上限超えでも一覧は重複なし・上限以内にそろえる。
     */
    attach(storage?: RecentStorage) {
      if (storage) this.storage = storage;
      this.stateRevision = useDocumentStore().revision;
      this.unsaved = false;
      this.recent = [...new Set(this.storage.get())].slice(0, RECENT_LIMIT);
    },

    /**
     * 起動時に[`attach`]の後で呼ぶ: アプリ側のファイル状態の知らせを受け始め、いまの状態を読む。
     * ここでつながるまで (`document`がnullの間) は、各操作は状態を読み直さない。
     */
    async connect(): Promise<void> {
      await ipc.onFile((state) => this.apply(state));
      await this.refresh();
    },

    /** アプリ側の知らせを写す。適用済みより古いものは捨てる。適用したらtrue。 */
    apply(state: FileState | null | undefined): boolean {
      if (!state || state.revision < this.stateRevision) return false;
      if (state.revision === this.stateRevision && state.serial < this.serial) return false;
      this.path = state.path;
      this.unsaved = state.unsaved;
      this.stateRevision = state.revision;
      this.serial = state.serial;
      this.document = state.recovery_id;
      return true;
    },

    /** いまのファイル状態を読み直す。読めなければ手元の状態 (編集があれば未保存) のまま。 */
    async refresh(): Promise<void> {
      try {
        this.apply(await ipc.fileState());
      } catch (e) {
        console.warn("file state is not available", e);
      }
    },

    /** 読み込んだプロジェクトをミラーへ入れる。置換なのでundo/redo履歴は空になる。 */
    applyReplacement(patch: Patch) {
      this.replacements += 1;
      const doc = useDocumentStore();
      doc.applyPatch(patch);
      dropPendingHistory();
      doc.canUndo = false;
      doc.canRedo = false;
    },

    /** 画面の操作で図面を入れ替えた直後の状態を置き、アプリ側の状態で確かめる。 */
    async replacedBy(patch: Patch, path: string | null, unsaved: boolean) {
      this.path = path;
      this.unsaved = unsaved;
      this.stateRevision = patch.revision;
      if (this.document !== null) await this.refresh();
    },

    /**
     * 画面の外 (madake open・MCP・Link API・AI) が図面をまるごと入れ替えたときに呼ぶ。
     * その図面の知らせがまだ届いていなければ、前のファイルの保存先を忘れる: 覚えたままだと、
     * 次の上書き保存が前のファイルを別の図面で上書きする。知らせが届けば、その保存先になる。
     */
    replacedFromOutside(revision?: number) {
      this.replacements += 1;
      this.lastDxf = null;
      if (revision !== undefined && this.stateRevision >= revision) return;
      this.path = null;
      this.unsaved = true;
    },

    /** 空の新規プロジェクトを始める。保存先は無く、未保存の編集も無い状態から始まる。 */
    async create(name: string): Promise<Patch> {
      const patch = await ipc.newProject(name);
      this.applyReplacement(patch);
      await this.replacedBy(patch, null, false);
      return patch;
    },

    /** `.mdkproj`を開く。成功したら保存先として覚え、最近使ったファイルの先頭に置く。 */
    async open(path: string): Promise<Patch> {
      const patch = await ipc.loadProject(path);
      this.applyReplacement(patch);
      await this.replacedBy(patch, path, false);
      this.addRecent(path);
      return patch;
    },

    /**
     * KiCad回路図を読み込む。プロジェクトファイルではないので保存先は無く、
     * 読み込んだ内容は未保存の編集として扱う (閉じる前に保存を促す)。
     */
    async importKicad(path: string): Promise<KicadImportResult> {
      const result = await ipc.importKicad(path);
      this.applyReplacement(result.patch);
      await this.replacedBy(result.patch, null, true);
      this.addRecent(path);
      return result;
    },

    /**
     * DXF (AutoCAD Electrical / EPLAN の中間形式) を読み込む。KiCadと同じく保存先は無く、
     * 読み込んだ内容は未保存の編集として扱う。
     *
     * `wireLayers`を渡すと、そのレイヤの線分だけを配線として読む (空なら自動判定)。
     * 自動判定で配線レイヤが決まらなかったときは、報告されたレイヤ候補を`lastDxf`に
     * 覚えておく (「このレイヤで読み直す」の導線が使う)。
     */
    async importDxf(path: string, wireLayers?: string[]): Promise<KicadImportResult> {
      const result = await ipc.importDxf(path, wireLayers);
      this.applyReplacement(result.patch);
      await this.replacedBy(result.patch, null, true);
      this.addRecent(path);
      const layers = result.report.layers ?? [];
      this.lastDxf = layers.length ? { path, layers } : null;
      return result;
    },

    /**
     * 開いているファイルへ上書き保存する。保存先が無ければ何もせずnullを返す
     * (呼び出し側が「名前を付けて保存」へ回す)。
     */
    async save(): Promise<string | null> {
      // 保存先はアプリ側が正 (画面の外で図面が入れ替わっていることがある)
      if (this.document !== null) await this.refresh();
      const path = this.path;
      if (!path) return null;
      await this.saveAs(path);
      return path;
    },

    /**
     * 指定パスへ保存し、そのパスを保存先として覚える。保存中に届いた編集
     * (エージェント等) はディスクに無いので、保存開始時のrevisionを基準にする。
     * 保存の間に図面が入れ替わったら、入れ替わった図面の保存先は変えない。
     *
     * `startedFor`は保存する図面のid (省略時はいまの図面)。保存先を選んでいる間に図面が入れ替わることがあるので、
     * 選び始めたときのidを渡す (入れ替わっていればアプリ側が断る)。
     */
    async saveAs(path: string, startedFor?: string | null): Promise<void> {
      const document = startedFor === undefined ? this.document : startedFor;
      const revisionAtSave = useDocumentStore().revision;
      const replacements = this.replacements;
      try {
        await (document ? ipc.saveProject(path, document) : ipc.saveProject(path));
      } catch (e) {
        // 図面が入れ替わっていて断られたときは、もう一度保存できるように状態を合わせる
        if (this.document !== null) await this.refresh();
        throw e;
      }
      if (replacements === this.replacements) {
        this.path = path;
        this.unsaved = false;
        this.stateRevision = revisionAtSave;
      }
      this.addRecent(path);
      if (this.document !== null) await this.refresh();
    },

    /** 最近使ったファイルの先頭へ置く (重複は先頭へ移動、上限を超えた分は落とす)。 */
    addRecent(path: string) {
      this.recent = [path, ...this.recent.filter((p) => p !== path)].slice(0, RECENT_LIMIT);
      this.storage.set(this.recent);
    },

    /** 開けなくなったファイルなどを一覧から外す。 */
    removeRecent(path: string) {
      this.recent = this.recent.filter((p) => p !== path);
      this.storage.set(this.recent);
    },
  },
});
