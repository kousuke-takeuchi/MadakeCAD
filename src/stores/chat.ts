// AIチャットストア。
// 信頼できる唯一の情報源はRust側(madake-agent)。ここはエージェントイベント
// (agent:event / SSE)を畳み込むミラーで、図面の編集は一切行わない
// (編集はエージェントがMCP経由でCommandエンジンを通し、document storeへpatchで届く)。

import { defineStore } from "pinia";
import { watch } from "vue";
import { i18n } from "../i18n";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { agentColorAt } from "../canvas/theme";
import { useDocumentStore } from "./document";
import { usePartsStore } from "./parts";
import { useToastsStore } from "./toasts";
import { inTauri, linkApiBase } from "../ipc";

// ---------------------------------------------------------------------------
// ワイヤ型 (madake-agent の serde 表現: 内部タグ`type`, snake_case)
// ---------------------------------------------------------------------------

/** 1ターン分の使用量(CLIの`result`イベントより)。 */
export interface Usage {
  input_tokens: number;
  output_tokens: number;
  cache_creation_input_tokens: number;
  cache_read_input_tokens: number;
  total_cost_usd: number | null;
  /**
   * GitHub Copilotの「プレミアムリクエスト」消費量(小数。Copilot経路のみ)。
   *
   * Copilotはトークンではなくこの単位で残量を数えるため、トークン数とは別枠。
   */
  premium_requests?: number | null;
}

/** Rust側 `AgentEvent` のJSON表現。 */
export type AgentEvent =
  | { type: "session_started"; session_id: string }
  | { type: "text_delta"; text: string }
  /** 思考 (thinking / reasoning) の差分。送ってこないプロバイダもある */
  | { type: "thinking_delta"; text: string }
  | { type: "tool_use_started"; id: string; tool: string; input: unknown }
  /** `output`はツールが返した結果の全文 (会話に残るのはRust側が切り詰めた先頭) */
  | { type: "tool_use_finished"; id: string; tool: string; is_error: boolean; output?: string | null }
  | { type: "turn_completed"; result: string; usage: Usage | null }
  | { type: "error"; message: string }
  /** ターンの編集が図面へ適用された時にマネージャが合成するイベント。 */
  | {
      type: "turn_applied";
      /** 適用されたターンの安定ID(「元に戻す」の対象指定に使う)。 */
      turn_id?: string;
      start_revision: number;
      end_revision: number;
      /** このターンの編集のうち、図面に残っている数。旧サーバーは付けてこない。 */
      live_edits?: number;
      start_undo_depth?: number;
      end_undo_depth?: number;
    };

/** `agent:event` / SSE `agent` のpayload。 */
export interface AgentEventPayload {
  conversation_id: string;
  /**
   * このイベントを生んだターンの通し番号(送信のたびに単調増加。1始まり)。
   *
   * キャンセル済みターンの遅延イベントを捨てるための鍵。旧サーバーは付けてこないため
   * 省略可(その場合は捨てずに畳み込む)。
   */
  turn_seq?: number;
  event: AgentEvent;
}

/** Rust側 `ToolCall` のJSON表現(会話一覧APIの戻り)。 */
export interface WireToolCall {
  id: string;
  tool: string;
  input: unknown;
  finished: boolean;
  is_error: boolean;
  /** ツールの結果の先頭 (8 KBまで)。結果を返さないプロバイダ・旧履歴には無い */
  output?: string | null;
  /** 結果全体の大きさ (バイト)。`output`より大きければ切り詰めてある */
  output_size?: number | null;
}

/** Rust側 `ChatMessage` のJSON表現。 */
export interface WireChatMessage {
  /**
   * このメッセージが属するターンの安定ID(ユーザー発話とアシスタント応答で共通)。
   *
   * Rust側は`chat.json`のformat_version 2で導入。旧履歴も読み込み時に採番されるので、
   * サーバー由来のメッセージには必ず入る。
   */
  turn_id?: string;
  role: ChatRole;
  text: string;
  tool_calls?: WireToolCall[];
  applied_revisions?: AppliedRevisions;
  /** 旧`chat.json`には無いフィールド(Rust側は`serde(default)`で{0,0})。 */
  applied_undo_depth?: AppliedUndoDepth;
  /** このターンの編集のうち、図面に残っている数。旧サーバーは付けてこない。 */
  live_edits?: number | null;
  error?: string | null;
  /** ユーザー発言の添付 (名前・種類・大きさ。中身は持たない)。添付の無い発言には無い。 */
  attachments?: AttachmentMeta[];
  /** 起きた順の応答 (本文・思考・ツール)。この形式より前の履歴には無い */
  blocks?: Array<{ type: string; [key: string]: unknown }>;
}

/** 応答を起きた順に並べたときの1区切り (Rust `MessageBlock`)。 */
export type ChatBlock =
  | { type: "text"; text: string }
  | { type: "thinking"; text: string; duration_ms: number | null }
  | { type: "tool"; id: string };

/** 添付の情報 (Rust `madake_agent::AttachmentMeta`)。 */
export interface AttachmentMeta {
  name: string;
  mime: string;
  size: number;
}

/** 送る添付の指定 (Rust `madake_agent::AttachmentInput`)。ファイルのパスかbase64の中身。 */
export interface AttachmentInput {
  name: string;
  mime: string;
  path?: string | null;
  data?: string | null;
}

/** Rust側 `Conversation` のJSON表現。 */
export interface WireConversation {
  id: string;
  session_id: string | null;
  messages: WireChatMessage[];
  model: string | null;
  /** 最終更新時刻(unixミリ秒)。旧`chat.json`には無い(Rust側は`serde(default)`で0)。 */
  updated_at?: number;
}

/** `claude`実行ファイルの検出結果。 */
export interface AgentDetect {
  path: string;
  version: string;
}

// ---------------------------------------------------------------------------
// ストア内の表示用モデル
// ---------------------------------------------------------------------------

export type ChatRole = "user" | "assistant";
export type ToolStatus = "running" | "ok" | "error";
export type PanelState = "collapsed" | "expanded";

/**
 * ターンの前後で挟んだEngineのrevision範囲(画面では「rev N」の表示に使う)。
 *
 * undo/redoでもrevisionは進むため、`end - start`は図面に残っている編集の数ではない。
 * 巻き戻し可否の正は `live_edits`。
 */
export interface AppliedRevisions {
  start: number;
  end: number;
}

/**
 * ターンの前後で挟んだundoスタックの深さ。`live_edits`を返さない旧サーバーのときだけ、
 * `end - start`を編集の数とみなす。
 */
export interface AppliedUndoDepth {
  start: number;
  end: number;
}

/** ツールチップ1個分。 */
export interface ChatToolCall {
  /** CLIのtool_use_id */
  id: string;
  tool: string;
  input: unknown;
  status: ToolStatus;
  /** 表示用の日本語要約 */
  summary: string;
  /** ツールの結果 (保存された先頭)。まだ無い・返さないプロバイダでは`null` */
  output: string | null;
  /** 結果全体の大きさ (バイト)。`output`より大きければ切り詰めてある */
  output_size: number | null;
}

export interface ChatMessage {
  /**
   * ターンの安定ID(「元に戻す」の対象指定に使う)。
   *
   * サーバー採番前(送信直後のローカル表示・ストリーミング中)は空文字。
   * `turn_applied`イベントか会話一覧の再取得でRust側のIDが入る。
   */
  turn_id: string;
  role: ChatRole;
  text: string;
  tool_calls: ChatToolCall[];
  /** 表示用のrevision範囲 */
  applied_revisions: AppliedRevisions;
  applied_undo_depth: AppliedUndoDepth;
  /**
   * このターンの編集のうち、図面に残っている数。「元に戻す」可否・適用済み表示の判定に使う。
   * 図面の元に戻す・やり直すで変わるので、変更のたびにサーバーから受け取る (`refreshLiveTurns`)。
   */
  live_edits?: number | null;
  error: string | null;
  usage: Usage | null;
  /** ストリーミング進行中(ローダ表示用) */
  streaming: boolean;
  /** 「元に戻す」実行済み。その取り消しを図面で元に戻し、編集が復活したら下ろす */
  undone: boolean;
  /** ユーザー発言の添付 (表示用。中身は持たない) */
  attachments: AttachmentMeta[];
  /** 起きた順の応答。空なら旧表示 (本文のあとにツール) */
  blocks: ChatBlock[];
  /** いま伸ばしている思考ブロックの開始時刻 (時間を測るためだけ。表示しない) */
  thinking_started_at: number | null;
}

export interface ChatConversation {
  id: string;
  session_id: string | null;
  messages: ChatMessage[];
  model: string | null;
  /** 最終更新時刻(unixミリ秒)。`0`は「時刻不明」(旧履歴)で、相対時刻を表示しない。 */
  updated_at: number;
}

// ---------------------------------------------------------------------------
// バックエンド呼び出し(Tauri IPC / ブラウザ検証時はLink API)
// ---------------------------------------------------------------------------

interface AgentApi {
  /** プロンプトを送る。戻り値は会話id(新規会話ならサーバー採番)。 */
  send(
    conversationId: string | null,
    prompt: string,
    model: string | null,
    attachments?: AttachmentInput[],
    /** 画面に表示しているシート (エージェントの作業対象)。 */
    sheetId?: string,
  ): Promise<string>;
  cancel(conversationId: string | null): Promise<void>;
  listConversations(): Promise<WireConversation[]>;
  /** 図面に編集が残っているターン (ターンid → 残っている数)。 */
  liveTurns(): Promise<Record<string, number>>;
  undoTurn(conversationId: string, turnId: string): Promise<void>;
  deleteConversation(conversationId: string): Promise<void>;
  /** 応答中でない会話をすべて削除する。戻り値は削除した会話id。 */
  deleteAllConversations(): Promise<string[]>;
  detect(): Promise<AgentDetect>;
  onEvent(handler: (payload: AgentEventPayload) => void): Promise<UnlistenFn>;
}

const tauriAgentApi: AgentApi = {
  send: (conversationId, prompt, model, attachments, sheetId) =>
    invoke<string>("agent_send", { conversationId, prompt, model, attachments: attachments ?? [], sheetId }),
  cancel: (conversationId) => invoke<void>("agent_cancel", { conversationId }),
  listConversations: () => invoke<WireConversation[]>("agent_list_conversations"),
  liveTurns: () => invoke<Record<string, number>>("agent_live_turns"),
  undoTurn: (conversationId, turnId) =>
    invoke<void>("agent_undo_turn", { conversationId, turnId }),
  deleteConversation: (conversationId) => invoke<void>("agent_delete_conversation", { conversationId }),
  deleteAllConversations: () => invoke<string[]>("agent_delete_all_conversations"),
  detect: () => invoke<AgentDetect>("agent_detect"),
  onEvent: (handler) => listen<AgentEventPayload>("agent:event", (e) => handler(e.payload)),
};

// Tauri外(ブラウザでのUI開発・E2E検証)では、起動中のMadakeCADのLink APIに接続する。
const API_BASE = linkApiBase();

async function http<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(`${API_BASE}${path}`, {
    headers: { "Content-Type": "application/json" },
    ...init,
  });
  if (!res.ok) throw new Error(`Link API ${res.status}: ${await res.text()}`);
  const text = await res.text();
  return (text ? JSON.parse(text) : null) as T;
}

const httpAgentApi: AgentApi = {
  send: async (conversationId, prompt, model, attachments, sheetId) => {
    const out = await http<string | { conversation_id: string }>("/agent/send", {
      method: "POST",
      body: JSON.stringify({ conversation_id: conversationId, prompt, model, attachments: attachments ?? [], sheet_id: sheetId }),
    });
    return typeof out === "string" ? out : out.conversation_id;
  },
  cancel: async (conversationId) => {
    await http("/agent/cancel", {
      method: "POST",
      body: JSON.stringify({ conversation_id: conversationId }),
    });
  },
  listConversations: () => http<WireConversation[]>("/agent/conversations"),
  liveTurns: () => http<Record<string, number>>("/agent/live-turns"),
  undoTurn: async (conversationId, turnId) => {
    await http("/agent/undo-turn", {
      method: "POST",
      body: JSON.stringify({ conversation_id: conversationId, turn_id: turnId }),
    });
  },
  deleteConversation: async (conversationId) => {
    await http(`/agent/conversations/${conversationId}`, { method: "DELETE" });
  },
  deleteAllConversations: async () =>
    (await http<{ deleted: string[] }>("/agent/conversations", { method: "DELETE" })).deleted,
  detect: () => http<AgentDetect>("/agent/detect"),
  onEvent: (handler) => {
    const es = new EventSource(`${API_BASE}/agent/events`);
    es.addEventListener("agent", (e) => {
      try {
        handler(JSON.parse((e as MessageEvent).data) as AgentEventPayload);
      } catch {
        // 不正なイベントは無視
      }
    });
    return Promise.resolve(() => es.close());
  },
};

/** 差し替え可能なバックエンド入口(テストではここをスタブする)。 */
export const agentApi: AgentApi = inTauri ? tauriAgentApi : httpAgentApi;

// ---------------------------------------------------------------------------
// ツール要約
// ---------------------------------------------------------------------------

/** カタログ引き。キーが無ければfallbackを返す (未知の色名・種別・コマンド名をそのまま見せる)。 */
function tr(key: string, fallback: string, params?: Record<string, unknown>): string {
  return i18n.global.te(key) ? i18n.global.t(key, params ?? {}) : fallback;
}

/** 線色の表示名 (未知の色はそのまま)。 */
function wireColorLabel(color: string): string {
  return tr(`chat.color.${color}`, color);
}

/**
 * エンティティ種別の表示名 (未知の種別は「要素」)。既定はUI言語。
 * エージェントへ送るプロンプトは日本語固定なので、そちらは`locale: "ja"`で呼ぶ。
 */
export function entityKindLabel(kind: string, locale?: "ja"): string {
  const opts = locale ? { locale } : {};
  const key = `chat.kind.${kind}`;
  return i18n.global.te(key, locale)
    ? i18n.global.t(key, {}, opts)
    : i18n.global.t("chat.kind.other", {}, opts);
}

/** Command種別の表示名 (未知の種別はそのまま)。 */
function commandLabel(type: string): string {
  return tr(`chat.command.${type}`, type || i18n.global.t("chat.summary.command"));
}

function rec(input: unknown): Record<string, unknown> {
  return input && typeof input === "object" && !Array.isArray(input)
    ? (input as Record<string, unknown>)
    : {};
}

function str(v: unknown): string {
  return typeof v === "string" ? v : "";
}

/** 数値を表示用に整形する(小数の末尾ゼロを落とす)。 */
function num(v: unknown): string {
  if (typeof v !== "number" || !Number.isFinite(v)) return "?";
  return String(Math.round(v * 1000) / 1000);
}

function baseName(path: unknown): string {
  const p = str(path);
  const seg = p.split(/[\\/]/).pop();
  return seg || p;
}

/** Copilot CLIが付けるMCPサーバー名の接頭辞(`<サーバー名>-<ツール名>`)。 */
const MCP_SERVER_PREFIX = "madakecad-";

/**
 * MCPツール名からサーバー名の接頭辞を落とす。
 *
 * 接頭辞の付け方はクライアントごとに違う:
 * `mcp__madakecad__place_symbol`(Claude Code CLI)も
 * `madakecad-place_symbol`(GitHub Copilot CLI)も`place_symbol`になる。
 */
export function shortToolName(tool: string): string {
  const m = /^mcp__[^_]+(?:_[^_]+)*__(.+)$/.exec(tool);
  if (m) return m[1];
  if (tool.startsWith(MCP_SERVER_PREFIX)) return tool.slice(MCP_SERVER_PREFIX.length);
  return tool.startsWith("mcp__") ? tool.slice(5) : tool;
}

/**
 * ツール呼び出しをツールチップ用の日本語1行に要約する。
 *
 * 要約を作れないツール(MCP以外のCLI組み込みツール等)は**空文字**を返す。
 * チップはツール名を別途表示するので、ここでツール名を返すと
 * 「ToolSearch ToolSearch」のような二重表示になる。
 */
export function summarizeToolUse(tool: string, input: unknown): string {
  const name = shortToolName(tool);
  const p = rec(input);
  switch (name) {
    case "place_symbol": {
      const label = [str(p.symbol_id), str(p.reference), str(p.value)].filter(Boolean).join(" ");
      const at = `(${num(p.x)},${num(p.y)})`;
      return label
        ? i18n.global.t("chat.summary.place", { label, at })
        : i18n.global.t("chat.summary.placeUnnamed", { at });
    }
    case "draw_wire": {
      const points = Array.isArray(p.points) ? p.points : [];
      const segments = Math.max(points.length - 1, 1);
      const spec = [
        typeof p.sq === "number" ? `${num(p.sq)}sq` : "",
        p.color ? wireColorLabel(str(p.color)) : "",
      ]
        .filter(Boolean)
        .join(" ");
      // pointsは折れ線の頂点列。数えているのは電線本数ではなく区間数
      return spec
        ? i18n.global.t("chat.summary.connect", { spec, count: segments })
        : i18n.global.t("chat.summary.connectUnnamed", { count: segments });
    }
    case "update_entity": {
      const entity = rec(p.entity);
      const kind = entityKindLabel(str(entity.kind));
      const label = str(entity.reference) || str(entity.name) || str(entity.id);
      return label
        ? i18n.global.t("chat.summary.update", { kind, label })
        : i18n.global.t("chat.summary.updateUnnamed", { kind });
    }
    case "execute_commands": {
      const commands = Array.isArray(p.commands) ? p.commands : [];
      if (commands.length === 1) {
        const type = str(rec(commands[0]).type);
        return i18n.global.t("chat.summary.runCommand", { command: commandLabel(type) });
      }
      return i18n.global.t("chat.summary.runCommands", { count: commands.length });
    }
    case "get_netlist":
      return i18n.global.t("chat.summary.getNetlist");
    case "get_project":
      return i18n.global.t("chat.summary.getProject");
    case "list_symbols":
      return i18n.global.t("chat.summary.listSymbols");
    case "duplicate_symbol":
      return i18n.global.t("chat.summary.duplicateSymbol", { symbol: str(p.source_id) });
    case "save_user_symbol": {
      const id = str(rec(p.symbol).id);
      return id
        ? i18n.global.t("chat.summary.saveUserSymbol", { symbol: id })
        : i18n.global.t("chat.summary.saveUserSymbolUnnamed");
    }
    case "delete_user_symbol":
      return i18n.global.t("chat.summary.deleteUserSymbol", { symbol: str(p.id) });
    case "export_svg":
      return i18n.global.t("chat.summary.exportSvg", { file: baseName(p.path) });
    case "export_bom":
      return i18n.global.t("chat.summary.exportBom", { file: baseName(p.path) });
    case "export_wire_list":
      return i18n.global.t("chat.summary.exportWireList", { file: baseName(p.path) });
    case "undo":
      return i18n.global.t("chat.summary.undo");
    case "redo":
      return i18n.global.t("chat.summary.redo");
    default:
      return "";
  }
}

// ---------------------------------------------------------------------------
// ファクトリ / 正規化
// ---------------------------------------------------------------------------

function emptyRevisions(): AppliedRevisions {
  return { start: 0, end: 0 };
}

function emptyUndoDepth(): AppliedUndoDepth {
  return { start: 0, end: 0 };
}

function newMessage(role: ChatRole, text: string, streaming: boolean): ChatMessage {
  return {
    // ターンIDはRust側が採番する。届くまで(=巻き戻せるようになるまで)は空
    turn_id: "",
    role,
    text,
    tool_calls: [],
    applied_revisions: emptyRevisions(),
    applied_undo_depth: emptyUndoDepth(),
    error: null,
    usage: null,
    streaming,
    undone: false,
    attachments: [],
    blocks: [],
    thinking_started_at: null,
  };
}

function normalizeToolCall(call: WireToolCall): ChatToolCall {
  return {
    id: call.id,
    tool: call.tool,
    input: call.input,
    status: !call.finished ? "running" : call.is_error ? "error" : "ok",
    summary: summarizeToolUse(call.tool, call.input),
    output: call.output ?? null,
    output_size: call.output_size ?? null,
  };
}

/** 保存されたブロックを表示用へ。知らない種類 (`unknown`や後の版で足された種類) は捨てる。 */
function toChatBlock(block: { type: string; [key: string]: unknown }): ChatBlock[] {
  if (block.type === "text" && typeof block.text === "string") return [{ type: "text", text: block.text }];
  if (block.type === "thinking" && typeof block.text === "string") {
    return [{ type: "thinking", text: block.text, duration_ms: typeof block.duration_ms === "number" ? block.duration_ms : null }];
  }
  if (block.type === "tool" && typeof block.id === "string") return [{ type: "tool", id: block.id }];
  return [];
}

/** 送信する添付 (バックエンドへ渡す指定と、発言に表示する情報)。 */
export interface OutgoingAttachments {
  inputs: AttachmentInput[];
  metas: AttachmentMeta[];
}

const NO_ATTACHMENTS: OutgoingAttachments = { inputs: [], metas: [] };

function normalizeMessage(message: WireChatMessage): ChatMessage {
  return {
    turn_id: message.turn_id ?? "",
    role: message.role,
    text: message.text,
    tool_calls: (message.tool_calls ?? []).map(normalizeToolCall),
    applied_revisions: message.applied_revisions ?? emptyRevisions(),
    applied_undo_depth: message.applied_undo_depth ?? emptyUndoDepth(),
    live_edits: message.live_edits ?? null,
    error: message.error ?? null,
    usage: null,
    streaming: false,
    undone: false,
    attachments: message.attachments ?? [],
    blocks: (message.blocks ?? []).flatMap(toChatBlock),
    thinking_started_at: null,
  };
}

/** 会話一覧APIの戻り(Rust表現)を表示用モデルへ変換する。 */
export function normalizeConversation(conversation: WireConversation): ChatConversation {
  return {
    id: conversation.id,
    session_id: conversation.session_id ?? null,
    messages: (conversation.messages ?? []).map(normalizeMessage),
    model: conversation.model ?? null,
    updated_at: conversation.updated_at ?? 0,
  };
}

/**
 * このターンの編集のうち、図面に残っている数。元に戻したターンは0。
 *
 * 数えるのはサーバー (Rust側`ChatMessage::applied_command_count`と同じ定義)。数を返さない
 * 旧サーバーでは、undoスタックの深さの増分で代用する。
 */
export function appliedCommandCount(message: ChatMessage): number {
  return message.live_edits ?? Math.max(message.applied_undo_depth.end - message.applied_undo_depth.start, 0);
}

/**
 * 「元に戻す」を出すターンの位置。最新の適用済みターンだけ (サーバーは古いターンの巻き戻しも
 * 受け付けるが、UIは直前のターンを取り消す1ボタンに絞る)。該当なしは-1。
 */
export function undoableTurnIndex(messages: ChatMessage[]): number {
  for (let i = messages.length - 1; i >= 0; i--) {
    if (appliedCommandCount(messages[i]) > 0 && !messages[i].undone) return i;
  }
  return -1;
}

// ---------------------------------------------------------------------------
// 会話履歴ポップアップの表示ヘルパー(純関数。コンポーネントからも直接使う)
// ---------------------------------------------------------------------------

/** 会話履歴の行タイトルに使う最大文字数。 */
const TITLE_MAX_CHARS = 40;

/** 発話が無い会話のタイトル (現在のUI言語)。 */
export function emptyConversationTitle(): string {
  return i18n.global.t("chat.history.emptyTitle");
}

/**
 * 会話履歴の行タイトル。最初のユーザー発話の先頭40字(改行は空白へ畳む)。
 * ユーザー発話がまだ無い会話は「(空の会話)」。
 */
export function conversationTitle(conversation: ChatConversation): string {
  const first = conversation.messages.find((m) => m.role === "user");
  const text = (first?.text ?? "").replace(/\s+/g, " ").trim();
  if (!text) return emptyConversationTitle();
  return text.length > TITLE_MAX_CHARS ? `${text.slice(0, TITLE_MAX_CHARS)}…` : text;
}

/**
 * 会話の更新時刻を相対表記にする(`0`は時刻不明で空文字)。
 *
 * デザインの例に合わせて「たった今 / N分前 / N時間前 / 昨日 / M/D」の5段階。
 * `now`は暦日の比較にも使うため、テストから固定値を渡せるようにしてある。
 */
export function formatRelativeTime(updatedAt: number, now: number = Date.now()): string {
  if (!updatedAt) return "";
  const diffMin = Math.floor((now - updatedAt) / 60_000);
  if (diffMin < 1) return i18n.global.t("chat.history.justNow");
  if (diffMin < 60) return i18n.global.t("chat.history.minutesAgo", { n: diffMin });

  const at = new Date(updatedAt);
  const today = new Date(now);
  const startOfDay = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const dayDiff = Math.round((startOfDay(today) - startOfDay(at)) / 86_400_000);
  if (dayDiff <= 0) return i18n.global.t("chat.history.hoursAgo", { n: Math.floor(diffMin / 60) });
  if (dayDiff === 1) return i18n.global.t("chat.history.yesterday");
  return `${at.getMonth() + 1}/${at.getDate()}`;
}

/**
 * 会話履歴の行メタ(「8分前 · 4メッセージ · 適用済み rev 24」)。
 *
 * 巻き戻し済み(`undone`)のターンは「適用済み」に数えない。
 */
export function conversationMeta(conversation: ChatConversation, now: number = Date.now()): string {
  const parts: string[] = [];
  const time = formatRelativeTime(conversation.updated_at, now);
  if (time) parts.push(time);
  parts.push(i18n.global.t("chat.history.messages", { count: conversation.messages.length }, conversation.messages.length));
  // findLastはES2023。tsconfigのlibはES2020なので後ろから探す
  for (let i = conversation.messages.length - 1; i >= 0; i--) {
    const message = conversation.messages[i];
    if (appliedCommandCount(message) > 0 && !message.undone) {
      parts.push(i18n.global.t("chat.history.applied", { rev: message.applied_revisions.end }));
      break;
    }
  }
  return parts.join(" · ");
}

/**
 * 会話の編集オーバーレイ色 (並列エージェント。仕様: m3-ai-first.md §4)。
 *
 * 複数の会話が同時に図面を編集するので、会話ごとに色を変えて見分ける。色は
 * **会話の開始順**(= 一覧の並び順。表示の並べ替えとは無関係)で決まるため、
 * 会話が増えても既にある会話の色は動かない。知らない会話は既定色。
 */
export function conversationColor(
  conversations: ChatConversation[],
  id: string | null,
): string {
  const index = conversations.findIndex((c) => c.id === id);
  return agentColorAt(index < 0 ? 0 : index);
}

/** 応答中の会話の削除を断るときの、サーバーのエラーの文。 */
const CONVERSATION_RUNNING = "この会話は送信中です";

/** 削除に失敗した理由の文 (Rust `AgentError`の前置きで見分ける)。分からなければ本文なし。 */
function deleteFailureBody(error: unknown): string | undefined {
  const text = String(error);
  const reason = [
    ["会話の履歴ファイルに書き込めません", "writeFailed"],
    ["会話の履歴ファイルを読み込めません", "readFailed"],
    [CONVERSATION_RUNNING, "running"],
  ].find(([prefix]) => text.includes(prefix));
  return reason && i18n.global.t(`chat.history.delete.${reason[1]}`);
}

/** 会話履歴の表示順(更新が新しい順。時刻不明の旧履歴は後ろの登録順)。 */
export function sortedConversations(conversations: ChatConversation[]): ChatConversation[] {
  return conversations
    .map((conversation, index) => ({ conversation, index }))
    .sort((a, b) => b.conversation.updated_at - a.conversation.updated_at || b.index - a.index)
    .map((entry) => entry.conversation);
}

let localSeq = 0;

/** 部品DBを書き換えるMCPツール。 */
const PART_WRITE_TOOLS: ReadonlySet<string> = new Set(["upsert_part", "delete_part"]);

/** サーバー採番前のローカル会話idの接頭辞。 */
const LOCAL_ID_PREFIX = "local-";

/**
 * サーバー採番前のローカルidか。
 *
 * Rust側の`conversation_id`はUuidなので、この形のidをAPIへ渡すと必ず
 * デシリアライズに失敗する。境界で必ず弾くこと。
 */
function isLocalId(id: string | null): boolean {
  return typeof id === "string" && id.startsWith(LOCAL_ID_PREFIX);
}

/** ユーザーが中断したターンに載せるラベル(Rust側`CANCELLED_MESSAGE`と同文言)。 */
export const CANCELLED_MESSAGE = "キャンセルされました";

// ---------------------------------------------------------------------------
// ストア
// ---------------------------------------------------------------------------

interface ChatState {
  conversations: ChatConversation[];
  activeId: string | null;
  /**
   * 会話id → ターン実行中か (並列エージェント: 複数の会話が同時に走る)。
   *
   * メッセージの`streaming`と違い会話一覧の取り直しで消えないので、
   * 履歴ポップアップの実行中表示・タブ行の「N会話実行中」はこちらを見る。
   */
  running: Record<string, boolean>;
  panelOpen: PanelState;
  model: string | null;
  detect: AgentDetect | null;
  /** サーバー採番待ちのローカル会話id(イベントが先に届いた場合の引き取り用) */
  pendingLocalId: string | null;
  /** 採番前(local-)の会話でキャンセルが押された印。採番後にサーバーへ中断を送る */
  cancelRequested: boolean;
  /** 会話id → 直近に受け取ったイベントのターン通し番号 */
  lastTurnSeq: Record<string, number>;
  /** 会話id → 中断したターンの通し番号(これ以下のseqのイベントは捨てる) */
  cancelledTurnSeq: Record<string, number>;
  unlisten: UnlistenFn | null;
  /** 購読処理そのもの(解決前にunsubscribeされても確実に閉じるため保持する) */
  subscription: Promise<UnlistenFn> | null;
  /** 図面の変更の見張りを止める関数 */
  stopWatchingDrawing: (() => void) | null;
  /** 残っている編集の数を頼んだ回数。読んでいる間に増えたら読み直す */
  liveAsked: number;
  /** 残っている編集の数を読んでいる最中か */
  liveLoading: boolean;
  /** 画面側で数を決めた回数。その前に頼んだ答えは古いので使わない */
  liveSettled: number;
  /** 未知の会話を検知して一覧を取り直している最中か(再取得の多重起動よけ) */
  reloading: boolean;
  /** 削除の確認で聞いている対象 (確認を出していなければ`null`) */
  deleteRequest: { kind: "one"; id: string } | { kind: "all" } | null;
  /** この画面で削除した会話id (遅れて届くイベントや一覧で戻さないため) */
  deletedIds: string[];
  /** 会話id → 色の番号。削除で残りの会話の色が変わらないように固定する */
  colorSlots: Record<string, number>;
}

export const useChatStore = defineStore("chat", {
  state: (): ChatState => ({
    conversations: [],
    activeId: null,
    running: {},
    panelOpen: "collapsed",
    model: null,
    detect: null,
    pendingLocalId: null,
    cancelRequested: false,
    lastTurnSeq: {},
    cancelledTurnSeq: {},
    unlisten: null,
    subscription: null,
    stopWatchingDrawing: null,
    liveAsked: 0,
    liveLoading: false,
    liveSettled: 0,
    reloading: false,
    deleteRequest: null,
    deletedIds: [],
    colorSlots: {},
  }),

  getters: {
    activeConversation(state): ChatConversation | null {
      return state.conversations.find((c) => c.id === state.activeId) ?? null;
    },
    /** ターン実行中の会話id(会話の開始順)。 */
    runningIds(state): string[] {
      return state.conversations.filter((c) => state.running[c.id]).map((c) => c.id);
    },
    /** ターン実行中の会話数(タブ行の「N会話実行中」バッジ)。 */
    runningCount(): number {
      return this.runningIds.length;
    },
    /**
     * **開いている会話**が答えている最中か(送信ガード・停止ボタンの判定)。
     *
     * 別の会話が答えていてもここはfalse: 会話を切り替えれば同時に送信できる。
     */
    streaming(state): boolean {
      return state.activeId ? !!state.running[state.activeId] : false;
    },
    /**
     * 開いている会話へ割り込み送信できるか(答えている最中で、かつサーバーの会話idが
     * 採番済み)。採番前は中断の宛先が無いので割り込めない。
     */
    canInterrupt(state): boolean {
      return !!state.activeId && !!state.running[state.activeId] && !isLocalId(state.activeId);
    },
    /** どれか1つでも会話が答えている最中か。 */
    anyStreaming(): boolean {
      return this.runningIds.length > 0;
    },
    /** 会話id → 色の番号 (開始順。削除で固定した番号があればそれ、後の会話はその次)。 */
    colorIndexes(state): Record<string, number> {
      const out: Record<string, number> = {};
      let next = 0;
      for (const c of state.conversations) {
        out[c.id] = state.colorSlots[c.id] ?? next;
        next = out[c.id] + 1;
      }
      return out;
    },
    /** 会話id → 編集オーバーレイ色。 */
    conversationColors(): Record<string, string> {
      return Object.fromEntries(
        Object.entries(this.colorIndexes).map(([id, index]) => [id, agentColorAt(index)]),
      );
    },
    /** 削除できる (応答中でない) 会話id。 */
    deletableIds(state): string[] {
      return state.conversations.filter((c) => !state.running[c.id]).map((c) => c.id);
    },
    messages(): ChatMessage[] {
      return this.activeConversation?.messages ?? [];
    },
    /** ストリーミング中のアシスタントメッセージ(なければnull)。 */
    streamingMessage(): ChatMessage | null {
      return this.messages.find((m) => m.streaming) ?? null;
    },
  },

  actions: {
    // --- 購読・初期化 -------------------------------------------------------

    /** 会話履歴の読込・CLI検出・イベント購読をまとめて行う。 */
    async bootstrap() {
      await this.subscribe();
      await Promise.all([this.loadConversations(), this.detectCli()]);
    },

    /**
     * エージェントイベントを購読する(多重購読しない)。
     *
     * `unlisten`だけを見張ると、guardと`await`の間に入った2回目の呼び出しが
     * 二重購読を張ってしまう。購読Promise自体を同期的に保持して塞ぐ。
     */
    async subscribe() {
      if (this.subscription) {
        await this.subscription;
        return;
      }
      const subscribing = agentApi.onEvent((payload) => this.applyAgentEvent(payload));
      this.subscription = subscribing;
      let unlisten: UnlistenFn;
      try {
        unlisten = await subscribing;
      } catch (e) {
        // 失敗した購読を残すと以降の再購読が永久に塞がる
        if (this.subscription === subscribing) this.subscription = null;
        throw e;
      }
      if (this.subscription !== subscribing) {
        // 解決までにunsubscribeされていた。張ってしまった購読はここで閉じる
        unlisten();
        return;
      }
      this.unlisten = unlisten;
      // 元に戻す・やり直す・ほかの編集で、どのターンの編集が図面に残っているかが変わる
      const doc = useDocumentStore();
      this.stopWatchingDrawing = watch(
        () => doc.revision,
        () => void this.refreshLiveTurns(),
      );
    },

    unsubscribe() {
      const settled = this.unlisten;
      this.unlisten = null;
      // 解決前ならsubscribe()側がこの取り消しに気づいて閉じる
      this.subscription = null;
      this.stopWatchingDrawing?.();
      this.stopWatchingDrawing = null;
      settled?.();
    },

    /**
     * 図面に編集が残っているターンを読み直す (購読中だけ)。
     *
     * 図面の変更のたびに呼ばれるので、会話は読まず、残っている数だけを読む。読んでいる間に頼まれた分は、
     * 何回でも1回にまとめて読み直す。
     */
    async refreshLiveTurns() {
      this.liveAsked++;
      if (!this.subscription || this.liveLoading || !this.conversations.length) return;
      this.liveLoading = true;
      try {
        for (let asked = -1; asked !== this.liveAsked; ) {
          asked = this.liveAsked;
          const settled = this.liveSettled;
          const live = await agentApi.liveTurns();
          if (settled === this.liveSettled) this.applyLiveTurns(live);
        }
      } catch {
        // 読めなければ今の表示のまま (次の変更でまた読む)
      } finally {
        this.liveLoading = false;
      }
    },

    applyLiveTurns(live: Record<string, number>) {
      for (const conversation of this.conversations) {
        for (const message of conversation.messages) {
          if (message.role !== "assistant" || !message.turn_id) continue;
          const left = live[message.turn_id] ?? 0;
          message.live_edits = left;
          if (left > 0) message.undone = false;
        }
      }
    },

    async detectCli() {
      try {
        this.detect = await agentApi.detect();
      } catch {
        // 未インストール時はnullのまま(UIは「未接続」を表示する)
        this.detect = null;
      }
    },

    async loadConversations() {
      const deletedBefore = this.deletedIds.length;
      const askedBefore = this.liveAsked;
      const list = await agentApi.listConversations();
      // 一覧を頼んだあとに削除した会話は戻さない
      const gone = this.deletedIds.slice(deletedBefore);
      this.conversations = list.map(normalizeConversation).filter((c) => !gone.includes(c.id));
      if (!this.conversations.some((c) => c.id === this.activeId)) {
        this.activeId = this.conversations[this.conversations.length - 1]?.id ?? null;
      }
      // サーバーの会話は「実行中」を持たない(ターンの進行はイベントで追う)。
      // 取り直しで走っている会話の進行表示を落とさないよう、実行中の会話の
      // 最後の応答へstreamingを付け直す
      for (const conversation of this.conversations) {
        if (!this.running[conversation.id]) continue;
        const last = conversation.messages[conversation.messages.length - 1];
        if (last && last.role === "assistant") last.streaming = true;
      }
      // 消えた会話の実行中フラグを残さない
      for (const id of Object.keys(this.running)) {
        if (!this.conversations.some((c) => c.id === id)) delete this.running[id];
      }
      // 一覧を頼んだあとに図面が変わっていたら、一覧の数は古いかもしれない
      if (askedBefore !== this.liveAsked) void this.refreshLiveTurns();
    },

    // --- イベントリデューサ -------------------------------------------------

    /** エージェントイベントを会話へ畳み込む(唯一の状態更新経路)。 */
    applyAgentEvent(payload: AgentEventPayload) {
      const seq = payload.turn_seq ?? 0;
      // 中断したターンの遅延イベントは捨てる。中断後もCLIの出力が数行遅れて届くこと
      // があり、そのまま畳み込むと次のターンの表示へ前のターンの本文が混ざる
      // (次のターンのseqは必ず大きいので取り違えない)。seq無し=旧サーバーは捨てない
      if (seq > 0 && seq <= (this.cancelledTurnSeq[payload.conversation_id] ?? 0)) return;
      // 削除した会話の遅延イベントは捨てる (採番待ちの会話に引き取らせない)。
      // 同じidの会話を持つプロジェクトを開き直した場合は、一覧にあるので畳み込む
      const id = payload.conversation_id;
      if (this.deletedIds.includes(id) && !this.conversations.some((c) => c.id === id)) return;
      const conv = this.ensureConversation(payload.conversation_id);
      // 未知の会話(別クライアントが開始したターン)は捏造せず捨てる
      if (!conv) return;
      if (seq > 0) this.lastTurnSeq[conv.id] = seq;
      // Rust側touch()のミラー: イベントを畳み込んだ会話は「今」更新されたことにする
      // (正確な値はloadConversations()の再取得で上書きされる)
      conv.updated_at = Date.now();
      const event = payload.event;
      switch (event.type) {
        case "session_started":
          conv.session_id = event.session_id;
          break;

        case "text_delta": {
          const turn = this.openTurn(conv);
          turn.text += event.text;
          pushText(turn, event.text);
          break;
        }

        case "thinking_delta":
          pushThinking(this.openTurn(conv), event.text, Date.now());
          break;

        case "tool_use_started": {
          const turn = this.openTurn(conv);
          if (event.id && turn.tool_calls.some((c) => c.id === event.id)) break;
          turn.tool_calls.push({
            id: event.id,
            tool: event.tool,
            input: event.input,
            status: "running",
            summary: summarizeToolUse(event.tool, event.input),
            output: null,
            output_size: null,
          });
          turn.thinking_started_at = null;
          turn.blocks.push({ type: "tool", id: event.id });
          break;
        }

        case "tool_use_finished": {
          if (!event.is_error && PART_WRITE_TOOLS.has(shortToolName(event.tool))) usePartsStore().changed();
          const turn = lastAssistant(conv);
          const call = turn?.tool_calls.find(
            (c) =>
              (event.id && c.id === event.id) ||
              (!event.id && c.status === "running" && c.tool === event.tool),
          );
          if (call) {
            call.status = event.is_error ? "error" : "ok";
            // 画面のミラーなので切り詰めない (正はRust側。会話の再取得で保存された先頭に置き換わる)
            if (event.output != null) {
              call.output = event.output;
              call.output_size = new TextEncoder().encode(event.output).length;
            }
          }
          break;
        }

        case "turn_completed": {
          this.setRunning(conv.id, false);
          const turn = streamingTurn(conv);
          if (!turn) break;
          // デルタが来ない構成でも本文を埋める
          if (!turn.text) {
            turn.text = event.result;
            if (event.result) pushText(turn, event.result);
          }
          turn.thinking_started_at = null;
          turn.usage = event.usage;
          turn.streaming = false;
          break;
        }

        case "turn_applied": {
          const turn = lastAssistant(conv);
          if (turn && event.turn_id && turn.turn_id && turn.turn_id !== event.turn_id) {
            // 別の画面から始めたターン。直前の応答へ書くと取り違えるので、会話ごと読み直す
            void this.loadConversations().catch(() => {});
          } else if (turn) {
            // 「元に戻す」の対象指定はこの安定ID(添字ではない)。旧サーバー(ID無し)では
            // 空のままになり、ChatDockが巻き戻し前に会話を再取得して補う
            if (event.turn_id) turn.turn_id = event.turn_id;
            turn.applied_revisions = {
              start: event.start_revision,
              end: event.end_revision,
            };
            if (event.start_undo_depth != null && event.end_undo_depth != null) {
              turn.applied_undo_depth = {
                start: event.start_undo_depth,
                end: event.end_undo_depth,
              };
            } else if (appliedCommandCount(turn) === 0) {
              // 旧形式イベント(undo深さなし)への後方互換。このイベントは
              // 「編集が入ったターン」にだけ流れるので1件として記録し、
              // 正確な件数はloadConversations()の再取得で上書きする。
              turn.applied_undo_depth = { start: 0, end: 1 };
            }
            turn.live_edits = event.live_edits ?? null;
            turn.undone = false;
            // ターンが終わる前に頼んだ答えには、このターンの編集が入っていない
            this.liveSettled++;
            void this.refreshLiveTurns();
          }
          break;
        }

        case "error": {
          this.setRunning(conv.id, false);
          const turn = streamingTurn(conv);
          if (!turn) break;
          turn.error = event.message;
          turn.streaming = false;
          break;
        }
      }
    },

    /**
     * イベントの宛先会話を解決する。
     *
     * サーバー採番待ちのローカル会話があれば、そのidを差し替えて引き取る
     * (send()の解決より先にイベントが届くケース)。
     * どちらでもない未知のidは**会話を作らずnullを返す**。ここで空の会話を作ると、
     * madake CLIやMCPなど別クライアントが始めたターンのたびに、ユーザー発話を欠いた
     * 幽霊会話がUIへ並んでしまう。Rust側が正なので一覧の再取得だけ促す。
     */
    ensureConversation(id: string): ChatConversation | null {
      const found = this.conversations.find((c) => c.id === id);
      if (found) return found;

      if (this.pendingLocalId) {
        const pending = this.conversations.find((c) => c.id === this.pendingLocalId);
        this.pendingLocalId = null;
        if (pending) {
          if (this.activeId === pending.id) this.activeId = id;
          this.rekeyRunning(pending.id, id);
          pending.id = id;
          return pending;
        }
      }

      this.scheduleReload();
      return null;
    },

    /**
     * 未知の会話を見つけたときに、Rust側の一覧を1回だけ取り直す。
     *
     * 自分のターンが進行中の間は取り直さない(一覧の再取得は会話を丸ごと差し替えるため、
     * 進行中メッセージのstreaming/usageが消える)。次の機会に拾えばよい。
     */
    scheduleReload() {
      if (this.reloading || this.anyStreaming) return;
      this.reloading = true;
      void this.loadConversations()
        .catch(() => {
          // 取得失敗時は次のイベントで再試行する
        })
        .finally(() => {
          this.reloading = false;
        });
    },

    /** 進行中のアシスタントメッセージ(無ければ新しいターンを開始する)。 */
    openTurn(conv: ChatConversation): ChatMessage {
      this.setRunning(conv.id, true);
      const last = conv.messages[conv.messages.length - 1];
      if (last && last.role === "assistant" && last.streaming) return last;
      const created = newMessage("assistant", "", true);
      conv.messages.push(created);
      return created;
    },

    /** ローカルidからサーバー採番idへ実行中フラグを引き継ぐ。 */
    rekeyRunning(from: string, to: string) {
      if (from in this.colorSlots) {
        this.colorSlots[to] = this.colorSlots[from];
        delete this.colorSlots[from];
      }
      if (!this.running[from]) return;
      delete this.running[from];
      this.running[to] = true;
    },

    /** 会話のターン実行中フラグを立てる/下ろす。 */
    setRunning(conversationId: string, running: boolean) {
      if (running) this.running[conversationId] = true;
      else delete this.running[conversationId];
    },

    // --- アクション ---------------------------------------------------------

    /**
     * プロンプトを送信する(必要なら会話を新規作成)。戻り値は会話id。
     * ユーザー発話とアシスタントの空ターンを即座に積み、以降はイベントで埋まる。
     */
    async send(
      prompt: string,
      attachments: OutgoingAttachments = NO_ATTACHMENTS,
      sheetId: string | null = useDocumentStore().activeSheetId,
    ): Promise<string | null> {
      const text = prompt.trim();
      if (!text || this.streaming) return null;

      let conv = this.conversations.find((c) => c.id === this.activeId) ?? null;
      if (!conv) {
        const localId = `${LOCAL_ID_PREFIX}${++localSeq}`;
        conv = {
          id: localId,
          session_id: null,
          messages: [],
          model: this.model,
          updated_at: Date.now(),
        };
        this.conversations.push(conv);
        this.activeId = localId;
      }
      // 採番前のローカル会話は、初回送信が失敗した後の再送でも「新規扱い」で送る。
      // (ローカルidをAPIへ渡すとRust側のUuidデシリアライズで必ず失敗する)
      const pending = isLocalId(conv.id);
      this.pendingLocalId = pending ? conv.id : null;
      this.cancelRequested = false;
      conv.updated_at = Date.now();

      const userMessage = newMessage("user", text, false);
      userMessage.attachments = attachments.metas;
      conv.messages.push(userMessage);
      conv.messages.push(newMessage("assistant", "", true));
      this.setRunning(conv.id, true);
      const localId = pending ? conv.id : null;

      try {
        const id = await agentApi.send(
          pending ? null : conv.id,
          text,
          this.model,
          attachments.inputs,
          ...(sheetId ? [sheetId] : []),
        );
        this.adoptConversationId(id, localId);
        return id;
      } catch (e) {
        // 失敗してもローカル会話はpendingのまま維持する。ここでクリアすると会話idが
        // `local-N`のまま確定し、以降の送信が延々とUuidデシリアライズで落ちる
        this.pendingLocalId = isLocalId(conv.id) ? conv.id : null;
        this.setRunning(conv.id, false);
        // 新規会話の`conv`はストアへ入れる前の生オブジェクト。そのまま書き換えても
        // 画面は更新されない(リアクティブな実体はストア側にある)ので、必ず
        // ストアから引き直してから理由を書き込む
        const turn = lastAssistant(this.conversations.find((c) => c.id === conv.id) ?? conv);
        if (turn) {
          turn.error = e instanceof Error ? e.message : String(e);
          turn.streaming = false;
        }
        return null;
      }
    },

    /**
     * 開いている会話が答えている最中に、新しい指示を**割り込み**で送る。
     *
     * 進行中のターンを中断してから同じ会話へ送り直す(会話の文脈は残る。サーバー側の
     * `cancel`は同期的に「送信中」を外すので、直後の送信は拒否されない)。答えていない
     * ときは普通の送信と同じ。
     *
     * 採番前(`local-`)の会話が答えている間だけは割り込めない: 中断を届ける先のidが
     * まだ無く、ここで送ると別の新規会話が出来てしまう。その短い間は`null`を返す。
     */
    async sendInterrupting(
      prompt: string,
      attachments: OutgoingAttachments = NO_ATTACHMENTS,
    ): Promise<string | null> {
      const text = prompt.trim();
      if (!text) return null;
      if (this.streaming) {
        if (!this.canInterrupt) return null;
        await this.cancel();
      }
      return this.send(text, attachments);
    },

    /**
     * サーバー採番されたidをローカル会話へ反映する。
     *
     * `localId`は採番待ちだった会話のローカルid。並列送信で`pendingLocalId`が
     * 別の会話に取られていても、送信した本人の会話を取り違えない。
     */
    adoptConversationId(id: string, localId?: string | null) {
      const local = localId === undefined ? this.pendingLocalId : localId;
      if (!local) return;
      if (this.pendingLocalId === local) this.pendingLocalId = null;
      const pending = this.conversations.find((c) => c.id === local);
      if (pending && pending.id !== id && !this.conversations.some((c) => c.id === id)) {
        if (this.activeId === pending.id) this.activeId = id;
        this.rekeyRunning(pending.id, id);
        pending.id = id;
      }
      // 採番前にキャンセルが押されていた場合、サーバー側のターンはまだ走っている
      // のでここで中断を送る(失敗は握りつぶす: ターンは自然完了するだけ)
      if (this.cancelRequested) {
        this.cancelRequested = false;
        void agentApi.cancel(id).catch(() => undefined);
      }
    },

    /**
     * 現在の会話のストリーミング中のターンを中断する。
     *
     * 採番前(`local-`)の会話やアクティブな会話が無い場合、Rustへ渡せるidが無いので
     * APIは呼ばずローカルの整理だけ行う。API呼び出しが失敗しても整理は必ず済ませる
     * (UIをストリーミング表示のまま固めない)。
     */
    async cancel() {
      const conv = this.conversations.find((c) => c.id === this.activeId) ?? null;
      const remoteId = conv && !isLocalId(conv.id) ? conv.id : null;
      if (conv && !remoteId && streamingTurn(conv)) {
        // 採番前: サーバー側ターンはsend解決後にadoptConversationIdが中断する
        this.cancelRequested = true;
      }
      if (remoteId) {
        // 中断したターンの通し番号を控える(以降このseq以下のイベントは捨てる)。
        // API呼び出しを待つ前に控えるので、待っている間の遅延イベントも落とせる
        const seq = this.lastTurnSeq[remoteId] ?? 0;
        if (seq > 0) {
          this.cancelledTurnSeq[remoteId] = Math.max(this.cancelledTurnSeq[remoteId] ?? 0, seq);
        }
        try {
          await agentApi.cancel(remoteId);
        } catch {
          // 中断要求の失敗は握りつぶす(ローカル整理は下で必ず行う)
        }
      }
      if (!conv) return;
      // 中断するのは対象の会話だけ。他会話のターンは走り続けている
      this.setRunning(conv.id, false);
      const turn = streamingTurn(conv);
      // Rust側もキャンセル理由をErrorイベントで流すが、下のガード(進行中でない
      // ターンへのerrorは捨てる)で落ちるため、ラベルはここで載せる
      if (turn && !turn.error) turn.error = CANCELLED_MESSAGE;
      for (const m of conv.messages) m.streaming = false;
    },

    /**
     * そのターンの編集を巻き戻す(サーバーがそのターンの**エージェント編集だけ**を
     * 逆Commandで戻す。ユーザーの手編集は残る)。
     *
     * 対象はターンの安定ID(`turn_id`)で指定する。メッセージ添字と違い、後続ターンの
     * 追記や履歴の再読込でズレないため、別ターンを巻き戻す事故が起きない。
     * サーバー側は「送信中でないか」「まだ適用済みか」「逆適用が現在の図面と衝突
     * しないか」を検証し、条件を外れると400を返す(衝突時は図面を一切変更しない)。
     * **エラーはそのまま呼び出し元へ投げる**(ChatDockがui.logへ
     * 「元に戻す失敗: ...」として出す)。失敗時はローカルの適用済み表示も変更しない。
     */
    async undoTurn(conversationId: string, turnId: string) {
      const conv = this.conversations.find((c) => c.id === conversationId);
      const message = conv?.messages.find((m) => m.turn_id === turnId && m.role === "assistant");
      if (!conv || !turnId || !message || isLocalId(conv.id)) return;
      if (appliedCommandCount(message) === 0) return;
      await agentApi.undoTurn(conversationId, turnId);
      message.undone = true;
      // 範囲は残す (取り消しを図面で元に戻すと、このターンはまた適用済みになる)
      message.live_edits = 0;
      this.liveSettled++;
      // 同じ期間に編集した別の会話のターンも、一緒に戻っていることがある
      void this.refreshLiveTurns();
    },

    /**
     * 開いている会話で「元に戻す」を表示しているターンを巻き戻す。実行前にサーバーの会話状態へ
     * 再同期する(再取得でターン安定IDも埋まる)。再同期で対象が別のターンに変わったら、利用者が
     * 選んだターンではないので何もしない。
     */
    async undoShownTurn() {
      const id = this.activeId;
      // ストリーミング中の再同期は進行中ターンの表示を壊すため不可 (サーバー側もBusyで拒否する)
      if (!id || this.streaming) return;
      const shown = this.messages[undoableTurnIndex(this.messages)]?.turn_id;
      await this.loadConversations();
      const turnId = this.messages[undoableTurnIndex(this.messages)]?.turn_id;
      if (this.activeId !== id || !turnId || (shown && turnId !== shown)) return;
      await this.undoTurn(id, turnId);
    },

    setModel(model: string | null) {
      this.model = model;
      const conv = this.conversations.find((c) => c.id === this.activeId);
      if (conv) conv.model = model;
    },

    setActive(conversationId: string | null) {
      this.activeId = conversationId;
    },

    /**
     * 新しい空の会話へ切り替える(送信時にサーバーがidを採番する)。
     *
     * `pendingLocalId`には触らない: 採番待ちの会話をここでクリアすると、
     * 進行中のsend()の採番結果を引き取れず孤立会話がstreamingのまま残り、
     * 以降の送信が永久にブロックされる。
     */
    newConversation() {
      this.activeId = null;
    },

    // --- 削除 ---------------------------------------------------------------

    requestDelete(request: NonNullable<ChatState["deleteRequest"]>) {
      this.deleteRequest = request;
    },

    cancelDelete() {
      this.deleteRequest = null;
    },

    /** 確認した削除を実行する。失敗したら会話は残し、理由をトーストで知らせる。 */
    async confirmDelete() {
      const request = this.deleteRequest;
      this.deleteRequest = null;
      if (!request) return;
      try {
        // 確認を表示している間に応答が始まった
        if (request.kind === "one" && this.running[request.id]) throw new Error(CONVERSATION_RUNNING);
        if (request.kind === "one") await this.deleteConversation(request.id);
        else await this.deleteAllConversations();
      } catch (e) {
        useToastsStore().push({
          kind: "err",
          title: i18n.global.t("chat.history.delete.failed"),
          body: deleteFailureBody(e),
          detail: String(e),
        });
      }
    },

    async deleteConversation(id: string) {
      if (this.running[id] || !this.conversations.some((c) => c.id === id)) return;
      // 採番前の会話はアプリ内にしか無い
      if (!isLocalId(id)) await agentApi.deleteConversation(id);
      this.removeConversations([id]);
    },

    async deleteAllConversations() {
      const local = this.deletableIds.filter(isLocalId);
      const deleted = await agentApi.deleteAllConversations();
      this.removeConversations([...deleted, ...local]);
    },

    /** 削除した会話を画面から除く。表示中なら、一覧で次に新しい会話 (無ければ直前) を表示する。 */
    removeConversations(ids: string[]) {
      const removed = new Set(ids);
      const order = sortedConversations(this.conversations).map((c) => c.id);
      if (this.activeId && removed.has(this.activeId)) {
        const at = order.indexOf(this.activeId);
        const kept = (id: string) => !removed.has(id);
        this.activeId = order.slice(at + 1).find(kept) ?? order.slice(0, at).reverse().find(kept) ?? null;
      }
      this.colorSlots = { ...this.colorIndexes };
      this.conversations = this.conversations.filter((c) => !removed.has(c.id));
      for (const id of removed) {
        delete this.running[id];
        delete this.lastTurnSeq[id];
        delete this.cancelledTurnSeq[id];
        delete this.colorSlots[id];
        if (this.pendingLocalId === id) this.pendingLocalId = null;
        this.deletedIds.push(id);
      }
    },

    // panelOpen="expanded" は「左ドックのエージェントタブ表示」の意味。
    // タブ状態(ui.leftPanelTab)との同期はuiストアのopenAgentTab/closeAgentTabが行うので、
    // UIコンポーネントは直接これを呼ばずそちらを使うこと。
    setPanel(state: PanelState) {
      this.panelOpen = state;
    },
  },
});

/**
 * 進行中のターン(末尾のストリーミング中アシスタントメッセージ)。
 *
 * `turn_completed`/`error`の宛先判定に使う。「進行中のターンが無い会話」への終了系
 * イベントは捨てて、発話の無い空ターンが生えるのを防ぐ(取りこぼしは
 * loadConversations()で回復する)。中断済みターンの遅延イベントは、その手前で
 * ターン通し番号(`turn_seq`)により`applyAgentEvent`が捨てている。
 */
function streamingTurn(conv: ChatConversation): ChatMessage | undefined {
  const last = conv.messages[conv.messages.length - 1];
  return last && last.role === "assistant" && last.streaming ? last : undefined;
}

/** 直近のアシスタントメッセージ(ストリーミング中かどうかは問わない)。 */
/** 本文の差分を最後の本文ブロックへ足す (最後が本文でなければ新しく作る)。Rust `ChatMessage::push_text`と同じ規則。 */
function pushText(turn: ChatMessage, text: string) {
  turn.thinking_started_at = null;
  const last = turn.blocks[turn.blocks.length - 1];
  if (last?.type === "text") last.text += text;
  else turn.blocks.push({ type: "text", text });
}

/** 思考の差分を最後の思考ブロックへ足し、時間を測り直す (空は無視)。Rust `push_thinking`と同じ規則。 */
function pushThinking(turn: ChatMessage, text: string, now: number) {
  if (!text) return;
  if (turn.thinking_started_at === null) turn.thinking_started_at = now;
  const duration = now - turn.thinking_started_at;
  const last = turn.blocks[turn.blocks.length - 1];
  if (last?.type === "thinking") {
    last.text += text;
    last.duration_ms = duration;
  } else {
    turn.blocks.push({ type: "thinking", text, duration_ms: duration });
  }
}

function lastAssistant(conv: ChatConversation): ChatMessage | undefined {
  for (let i = conv.messages.length - 1; i >= 0; i--) {
    if (conv.messages[i].role === "assistant") return conv.messages[i];
  }
  return undefined;
}
