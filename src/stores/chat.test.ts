import { setActivePinia, createPinia } from "pinia";
import { nextTick, watch } from "vue";
import { describe, it, expect, vi, beforeEach } from "vitest";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
import {
  useChatStore,
  agentApi,
  summarizeToolUse,
  shortToolName,
  appliedCommandCount,
  normalizeConversation,
  conversationTitle,
  conversationMeta,
  formatRelativeTime,
  sortedConversations,
  emptyConversationTitle,
  type AgentEvent,
  type ChatConversation,
  type ChatMessage,
  type WireConversation,
  conversationColor,
  undoableTurnIndex,
} from "./chat";
import { useDocumentStore } from "./document";
import { usePartsStore } from "./parts";
import { useToastsStore } from "./toasts";
import { i18n } from "../i18n";
import { agentColorAt } from "../canvas/theme";

const CONV = "11111111-1111-4111-8111-111111111111";
const TURN = "33333333-3333-4333-8333-333333333333";
const CONV2 = "22222222-2222-4222-8222-222222222222";

type Store = ReturnType<typeof useChatStore>;

function feed(store: Store, events: AgentEvent[], id = CONV) {
  for (const event of events) store.applyAgentEvent({ conversation_id: id, event });
}

/** ターン通し番号つきでイベントを流す(キャンセル後の遅延イベント判定に使う)。 */
function feedSeq(store: Store, turnSeq: number, events: AgentEvent[], id = CONV) {
  for (const event of events) {
    store.applyAgentEvent({ conversation_id: id, turn_seq: turnSeq, event });
  }
}

/** イベントの宛先となる既知の会話をストアへ用意する(未知idのイベントは無視されるため)。 */
function seed(store: Store, id = CONV) {
  store.conversations.push({ id, session_id: null, messages: [], model: null, updated_at: 0 });
  if (!store.activeId) store.activeId = id;
}

/** 保留中のマイクロタスクを吐き出す(fire-and-forgetの再取得の完了を待つ)。 */
async function flush() {
  await new Promise((resolve) => setTimeout(resolve, 0));
}

describe("chat store: applyAgentEvent", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    setActivePinia(createPinia());
  });

  // ja: 既知の会話ではtext_deltaが進行中メッセージへ連結される
  it("text deltas append to the in-progress message of a known conversation", () => {
    const store = useChatStore();
    seed(store);
    feed(store, [
      { type: "session_started", session_id: "sess-1" },
      { type: "text_delta", text: "ヒューズ" },
      { type: "text_delta", text: "を追加します" },
    ]);

    expect(store.conversations).toHaveLength(1);
    expect(store.activeId).toBe(CONV);
    expect(store.conversations[0].session_id).toBe("sess-1");
    expect(store.messages).toHaveLength(1);
    expect(store.messages[0].role).toBe("assistant");
    expect(store.messages[0].text).toBe("ヒューズを追加します");
    expect(store.messages[0].streaming).toBe(true);
    expect(store.streaming).toBe(true);
    expect(store.streamingMessage).toBe(store.messages[0]);
  });

  // ja: turn_completedでストリーミングを解除し、トークン使用量を確定する
  it("turn_completed stops streaming and finalizes the token usage", () => {
    const store = useChatStore();
    seed(store);
    feed(store, [
      { type: "text_delta", text: "done" },
      {
        type: "turn_completed",
        result: "done",
        usage: {
          input_tokens: 10,
          output_tokens: 20,
          cache_creation_input_tokens: 0,
          cache_read_input_tokens: 5,
          total_cost_usd: 0.01,
        },
      },
    ]);

    expect(store.streaming).toBe(false);
    expect(store.messages[0].streaming).toBe(false);
    expect(store.messages[0].usage?.output_tokens).toBe(20);
    expect(store.streamingMessage).toBeNull();
  });

  // ja: デルタが来なかった場合はturn_completedのresultで本文を埋める
  it("when no deltas arrived, the body is filled from turn_completed's result", async () => {
    // 送信時に積まれる空のアシスタントターンを再現する
    vi.spyOn(agentApi, "send").mockResolvedValue(CONV);
    const store = useChatStore();
    await store.send("配置して");

    feed(store, [{ type: "turn_completed", result: "配置しました", usage: null }]);

    expect(store.messages.map((m) => m.text)).toEqual(["配置して", "配置しました"]);
    expect(store.messages[1].streaming).toBe(false);
    expect(store.streaming).toBe(false);
  });

  // ja: ツール呼び出しはチップになり、idで成功/失敗が確定する
  it("tool calls become chips, resolved to success/failure by id", () => {
    const store = useChatStore();
    seed(store);
    feed(store, [
      {
        type: "tool_use_started",
        id: "t1",
        tool: "mcp__madakecad__place_symbol",
        input: { symbol_id: "fuse", reference: "F2", value: "5A", x: 140, y: 90 },
      },
      {
        type: "tool_use_started",
        id: "t2",
        tool: "mcp__madakecad__export_svg",
        input: { path: "/tmp/a.svg" },
      },
      { type: "tool_use_finished", id: "t1", tool: "mcp__madakecad__place_symbol", is_error: false },
      { type: "tool_use_finished", id: "t2", tool: "mcp__madakecad__export_svg", is_error: true },
    ]);

    const calls = store.messages[0].tool_calls;
    expect(calls).toHaveLength(2);
    expect(calls[0].status).toBe("ok");
    expect(calls[0].summary).toBe("Placed fuse F2 5A at (140,90)");
    expect(calls[1].status).toBe("error");
  });

  // ja: 応答は起きた順のブロックとして組み立てられ、同じ種類が続く間は1つにまとまり、思考には最初から最後の差分までの時間が付く
  it("builds the reply as blocks in the order they happened, joining runs of one kind and timing the thinking", () => {
    const store = useChatStore();
    seed(store);
    const now = vi.spyOn(Date, "now");
    now.mockReturnValue(1_000);
    feed(store, [{ type: "thinking_delta", text: "24V系を" }]);
    now.mockReturnValue(1_400);
    feed(store, [
      { type: "thinking_delta", text: "確かめる" },
      { type: "text_delta", text: "確認します。" },
      { type: "tool_use_started", id: "t1", tool: "mcp__madakecad__get_netlist", input: {} },
      { type: "tool_use_finished", id: "t1", tool: "mcp__madakecad__get_netlist", is_error: false, output: '{"nets":3}' },
      { type: "text_delta", text: "完了" },
    ]);
    now.mockRestore();
    const m = store.messages[store.messages.length - 1];
    expect(m.blocks).toEqual([
      { type: "thinking", text: "24V系を確かめる", duration_ms: 400 },
      { type: "text", text: "確認します。" },
      { type: "tool", id: "t1" },
      { type: "text", text: "完了" },
    ]);
    expect(m.text).toBe("確認します。完了");
    expect(m.tool_calls[0].output).toBe('{"nets":3}');
  });

  // ja: 会話一覧から読み込んだメッセージはブロックとツールの結果を持ち、知らない種類のブロックは捨てる
  it("messages loaded from the conversation list keep their blocks and tool results, dropping block kinds it does not know", () => {
    const conv = normalizeConversation({
      id: CONV,
      session_id: null,
      model: null,
      updated_at: 0,
      messages: [
        {
          turn_id: TURN,
          role: "assistant",
          text: "済み",
          tool_calls: [
            { id: "t1", tool: "mcp__madakecad__get_project", input: {}, finished: true, is_error: false, output: "{}", output_size: 9000 },
          ],
          blocks: [
            { type: "thinking", text: "考え", duration_ms: 1500 },
            { type: "unknown" },
            { type: "tool", id: "t1" },
            { type: "text", text: "済み" },
          ],
          applied_revisions: { start: 0, end: 0 },
          applied_undo_depth: { start: 0, end: 0 },
          error: null,
        },
      ],
    } as never);
    const m = conv.messages[0];
    expect(m.blocks.map((b) => b.type)).toEqual(["thinking", "tool", "text"]);
    expect(m.tool_calls[0]).toMatchObject({ output: "{}", output_size: 9000 });
  });

  // ja: 同じtool_use_idの重複開始は無視される
  it("duplicate tool starts with the same id are ignored", () => {
    const store = useChatStore();
    seed(store);
    const started: AgentEvent = {
      type: "tool_use_started",
      id: "t1",
      tool: "mcp__madakecad__get_project",
      input: {},
    };
    feed(store, [started, started]);

    expect(store.messages[0].tool_calls).toHaveLength(1);
  });

  // ja: エージェントが部品DBの部品を登録・削除すると、部品DBの変更を画面に知らせる。検索や失敗では知らせない
  it("signals a change of the parts database when the agent registers or deletes a part", () => {
    const store = useChatStore();
    seed(store);
    const parts = usePartsStore();
    const finish = (tool: string, is_error = false): AgentEvent => ({ type: "tool_use_finished", id: "", tool, is_error });
    feed(store, [finish("mcp__madakecad__search_parts"), finish("mcp__madakecad__upsert_part", true)]);
    expect(parts.changes).toBe(0);
    feed(store, [finish("mcp__madakecad__upsert_part"), finish("madakecad-delete_part")]);
    expect(parts.changes).toBe(2);
  });

  // ja: id無しのtool_use_finishedは同名の実行中チップへ対応付けられる
  it("tool completions without an id match the running chip of the same name", () => {
    const store = useChatStore();
    seed(store);
    feed(store, [
      { type: "tool_use_started", id: "", tool: "mcp__madakecad__undo", input: {} },
      { type: "tool_use_finished", id: "", tool: "mcp__madakecad__undo", is_error: false },
    ]);

    expect(store.messages[0].tool_calls[0].status).toBe("ok");
  });

  // ja: errorイベントはメッセージにエラーを付与し、ストリーミングを解除する
  it("an error event marks the message and stops streaming", () => {
    const store = useChatStore();
    seed(store);
    feed(store, [
      { type: "text_delta", text: "途中" },
      { type: "error", message: "claude が異常終了しました" },
    ]);

    expect(store.messages[0].error).toBe("claude が異常終了しました");
    expect(store.messages[0].streaming).toBe(false);
    expect(store.streaming).toBe(false);
  });

  // ja: turn_appliedでrevision範囲を記録し、適用済みとして扱う
  it("turn_applied records the revision range and marks the turn applied", () => {
    const store = useChatStore();
    seed(store);
    feed(store, [
      { type: "text_delta", text: "追加しました" },
      { type: "turn_completed", result: "追加しました", usage: null },
      { type: "turn_applied", start_revision: 7, end_revision: 10 },
    ]);

    // revision範囲は表示専用。件数はイベントに含まれないので「1件以上」として記録する
    expect(store.messages[0].applied_revisions).toEqual({ start: 7, end: 10 });
    expect(appliedCommandCount(store.messages[0])).toBeGreaterThan(0);
    expect(store.messages[0].undone).toBe(false);
  });

  // ja: turn_appliedはターンの安定IDを載せ、「元に戻す」の対象指定に使える
  it("turn_applied carries the stable turn id used to address the undo", () => {
    const store = useChatStore();
    seed(store);
    feed(store, [
      { type: "text_delta", text: "追加しました" },
      { type: "turn_completed", result: "追加しました", usage: null },
      { type: "turn_applied", turn_id: TURN, start_revision: 4, end_revision: 6 },
    ]);

    expect(store.messages[0].turn_id).toBe(TURN);
  });

  // ja: turn_appliedにundo深さがあれば正確な編集件数を記録する
  it("an undo depth on turn_applied records the exact edit count", () => {
    const store = useChatStore();
    seed(store);
    feed(store, [
      { type: "text_delta", text: "追加しました" },
      { type: "turn_completed", result: "追加しました", usage: null },
      {
        type: "turn_applied",
        start_revision: 7,
        end_revision: 12,
        start_undo_depth: 3,
        end_undo_depth: 6,
      },
    ]);

    // revision差(5)ではなくundo深さの増分(3)が件数
    expect(appliedCommandCount(store.messages[0])).toBe(3);
    expect(store.messages[0].applied_undo_depth).toEqual({ start: 3, end: 6 });
  });

  // ja: イベントを畳み込んだ会話はupdated_atが進む(履歴の最新順に反映)
  it("folding events advances the conversation's updated_at (newest-first history)", () => {
    const store = useChatStore();
    seed(store);
    expect(store.conversations[0].updated_at).toBe(0);
    const before = Date.now();
    feed(store, [{ type: "text_delta", text: "作業中" }]);
    expect(store.conversations[0].updated_at).toBeGreaterThanOrEqual(before);
  });

  // ja: 完了後の新しいデルタは新しいターンを開始する
  it("a delta after completion starts a new turn", () => {
    const store = useChatStore();
    seed(store);
    feed(store, [
      { type: "text_delta", text: "1回目" },
      { type: "turn_completed", result: "1回目", usage: null },
      { type: "text_delta", text: "2回目" },
    ]);

    expect(store.messages.map((m) => m.text)).toEqual(["1回目", "2回目"]);
    expect(store.streaming).toBe(true);
  });

  // ja: 複数会話は独立に畳み込まれ、streamingは開いている会話だけを表す
  it("multiple conversations fold independently; streaming reflects only the open conversation", () => {
    const store = useChatStore();
    seed(store, CONV);
    seed(store, CONV2);
    feed(store, [{ type: "text_delta", text: "A" }], CONV);
    feed(store, [{ type: "text_delta", text: "B" }], CONV2);
    feed(store, [{ type: "turn_completed", result: "A", usage: null }], CONV);

    expect(store.conversations.map((c) => c.id)).toEqual([CONV, CONV2]);
    expect(store.activeId).toBe(CONV);
    expect(store.conversations[0].messages[0].text).toBe("A");
    expect(store.conversations[1].messages[0].text).toBe("B");
    // 開いている会話(CONV)は答え終わった。別会話(CONV2)はまだ答えている
    expect(store.streaming).toBe(false);
    expect(store.anyStreaming).toBe(true);
    expect(store.runningIds).toEqual([CONV2]);

    feed(store, [{ type: "turn_completed", result: "B", usage: null }], CONV2);
    expect(store.anyStreaming).toBe(false);
    expect(store.runningIds).toEqual([]);
  });

  // ja: 未知のconversation_idでは幽霊会話を作らず一覧を取り直す
  it("an unknown conversation id refetches the list instead of creating a ghost", async () => {
    const list = vi.spyOn(agentApi, "listConversations").mockResolvedValue([]);
    const store = useChatStore();

    feed(store, [{ type: "text_delta", text: "別クライアントのターン" }], CONV2);

    expect(store.conversations).toEqual([]);
    expect(store.messages).toEqual([]);
    expect(store.activeId).toBeNull();
    expect(list).toHaveBeenCalledTimes(1);

    // 再取得の最中に続けて届いても多重には走らせない
    feed(store, [{ type: "text_delta", text: "続き" }], CONV2);
    expect(list).toHaveBeenCalledTimes(1);

    // 再取得が終われば次の未知イベントで改めて取り直す
    await flush();
    feed(store, [{ type: "text_delta", text: "また" }], CONV2);
    expect(list).toHaveBeenCalledTimes(2);
  });

  // ja: 自分のターンが進行中の間は、未知会話のイベントで一覧を取り直さない
  it("while our own turn is running, unknown-conversation events do not trigger a refetch", () => {
    const list = vi.spyOn(agentApi, "listConversations").mockResolvedValue([]);
    const store = useChatStore();
    seed(store);
    feed(store, [{ type: "text_delta", text: "進行中" }], CONV);

    feed(store, [{ type: "text_delta", text: "別クライアント" }], CONV2);

    // 再取得は会話を丸ごと差し替えるので、進行中メッセージを壊さないよう見送る
    expect(list).not.toHaveBeenCalled();
    expect(store.conversations).toHaveLength(1);
    expect(store.messages[0].streaming).toBe(true);
  });

  // ja: 進行中ターンの無い会話へのturn_completed/errorは捨てられる
  it("turn_completed/error for a conversation with no running turn is dropped", () => {
    const store = useChatStore();
    seed(store);

    // キャンセル後に遅れて届いた前ターンのイベントを想定
    feed(store, [
      { type: "error", message: "キャンセルされました" },
      { type: "turn_completed", result: "遅れて届いた結果", usage: null },
    ]);

    expect(store.messages).toEqual([]);
    expect(store.streaming).toBe(false);
  });
});

describe("chat store: アクション", () => {
  beforeEach(() => {
    // agentApiはモジュールレベルの共有オブジェクト。テスト間でスパイを戻す
    vi.restoreAllMocks();
    setActivePinia(createPinia());
  });

  // ja: 送信に失敗したら、その理由が最初の1通目からチャットに表示される
  it("a failed first send shows the reason in the chat right away", async () => {
    vi.spyOn(agentApi, "send").mockRejectedValue(
      new Error("Anthropic APIキーが設定されていません(設定 > エージェント で入力してください)"),
    );
    const store = useChatStore();

    // 画面が更新されるか (= 変更がリアクティブに届くか) を監視する
    let shown: string | null | undefined;
    watch(
      () => store.conversations[0]?.messages[1]?.error,
      (error) => {
        shown = error;
      },
    );

    const id = await store.send("こんにちは");
    await nextTick();

    expect(id).toBeNull();
    expect(shown).toContain("APIキー");
    expect(store.messages[1].streaming).toBe(false);
    expect(store.streaming).toBe(false);
  });

  // ja: 添付つきの送信は添付の指定をバックエンドへ渡し、発言には添付の名前・種類・大きさを残す
  it("passes attachments to the backend and shows their names on the message", async () => {
    const send = vi.spyOn(agentApi, "send").mockResolvedValue(CONV);
    const store = useChatStore();
    const inputs = [{ name: "sheet.pdf", mime: "application/pdf", path: "/tmp/sheet.pdf" }];
    const metas = [{ name: "sheet.pdf", mime: "application/pdf", size: 2048 }];

    await store.send("要約して", { inputs, metas });

    expect(send).toHaveBeenCalledWith(null, "要約して", store.model, inputs);
    expect(store.messages[0].attachments).toEqual(metas);
    expect(store.messages[1].attachments).toEqual([]);
  });

  // ja: 保存された会話の発言にも添付の情報が載り、添付の無い発言は空になる
  it("reads attachment information back from saved conversations", () => {
    const conversation = normalizeConversation({
      id: CONV,
      session_id: null,
      model: null,
      updated_at: 0,
      messages: [
        { role: "user", text: "見て", attachments: [{ name: "a.png", mime: "image/png", size: 3 }] },
        { role: "assistant", text: "ok" },
      ],
    } as never);
    expect(conversation.messages[0].attachments).toEqual([{ name: "a.png", mime: "image/png", size: 3 }]);
    expect(conversation.messages[1].attachments).toEqual([]);
  });

  // ja: 送信すると、画面に表示しているシートがエージェントの作業対象として渡る
  it("send passes the sheet on screen to the backend as the sheet the agent works on", async () => {
    const send = vi.spyOn(agentApi, "send").mockResolvedValue(CONV);
    useDocumentStore().activeSheetId = "sheet-on-screen";
    const store = useChatStore();

    await store.send("F2を追加して");

    expect(send).toHaveBeenCalledWith(null, "F2を追加して", store.model, [], "sheet-on-screen");
  });

  // ja: sendは会話を新規作成し、サーバー採番のidを引き取る
  it("send creates a conversation and adopts the server-assigned id", async () => {
    const send = vi.spyOn(agentApi, "send").mockResolvedValue(CONV);
    const store = useChatStore();
    store.setModel("claude-opus-4");

    const id = await store.send("  F2を追加して  ");

    expect(id).toBe(CONV);
    expect(send).toHaveBeenCalledWith(null, "F2を追加して", "claude-opus-4", []);
    expect(store.conversations).toHaveLength(1);
    expect(store.activeId).toBe(CONV);
    expect(store.messages.map((m) => m.role)).toEqual(["user", "assistant"]);
    expect(store.messages[0].text).toBe("F2を追加して");
    expect(store.streaming).toBe(true);

    // 2通目は既存の会話idで送る
    send.mockResolvedValue(CONV);
    feed(store, [{ type: "turn_completed", result: "ok", usage: null }]);
    await store.send("次の指示");
    expect(send).toHaveBeenLastCalledWith(CONV, "次の指示", "claude-opus-4", []);
    expect(store.conversations).toHaveLength(1);
  });

  // ja: send解決前に届いたイベントも同じ会話へ入る
  it("events arriving before send resolves still land in the same conversation", async () => {
    let resolveSend: (id: string) => void = () => {};
    vi.spyOn(agentApi, "send").mockImplementation(
      () => new Promise<string>((r) => (resolveSend = r)),
    );
    const store = useChatStore();

    const pending = store.send("配線して");
    feed(store, [{ type: "text_delta", text: "はい" }]);
    resolveSend(CONV);
    await pending;

    expect(store.conversations).toHaveLength(1);
    expect(store.conversations[0].id).toBe(CONV);
    expect(store.activeId).toBe(CONV);
    expect(store.messages.map((m) => m.text)).toEqual(["配線して", "はい"]);
  });

  // ja: 空プロンプトとストリーミング中の送信は無視される
  it("empty prompts and sends during streaming are ignored", async () => {
    const send = vi.spyOn(agentApi, "send").mockResolvedValue(CONV);
    const store = useChatStore();

    expect(await store.send("   ")).toBeNull();
    expect(send).not.toHaveBeenCalled();

    await store.send("1通目");
    expect(await store.send("2通目")).toBeNull();
    expect(send).toHaveBeenCalledTimes(1);
  });

  // ja: 答えている最中の割り込み送信は、進行中のターンを中断してから同じ会話へ新しい指示を送る
  it("an interrupting send cancels the running turn and then sends the new prompt to the same conversation", async () => {
    const order: string[] = [];
    const send = vi.spyOn(agentApi, "send").mockImplementation(async () => {
      order.push("send");
      return CONV;
    });
    const cancel = vi.spyOn(agentApi, "cancel").mockImplementation(async () => {
      order.push("cancel");
    });
    const store = useChatStore();
    await store.send("1通目");
    order.length = 0;

    expect(await store.sendInterrupting("やっぱりこっち")).toBe(CONV);

    expect(order).toEqual(["cancel", "send"]);
    expect(cancel).toHaveBeenCalledWith(CONV);
    expect(send).toHaveBeenLastCalledWith(CONV, "やっぱりこっち", store.model, []);
    const messages = store.messages;
    expect(messages.map((m) => m.role)).toEqual(["user", "assistant", "user", "assistant"]);
    expect(messages[1].error).toBe("キャンセルされました");
    expect(messages[1].streaming).toBe(false);
    expect(messages[3].streaming).toBe(true);
    expect(store.streaming).toBe(true);
  });

  // ja: 答えていないときの割り込み送信は普通の送信と同じで、中断APIは呼ばない
  it("an interrupting send behaves like a normal send when nothing is running", async () => {
    const send = vi.spyOn(agentApi, "send").mockResolvedValue(CONV);
    const cancel = vi.spyOn(agentApi, "cancel").mockResolvedValue();
    const store = useChatStore();

    expect(await store.sendInterrupting("最初の指示")).toBe(CONV);

    expect(cancel).not.toHaveBeenCalled();
    expect(send).toHaveBeenCalledTimes(1);
  });

  // ja: 会話idの採番を待っている間 (最初の送信が返る前) は割り込めず、何も送らない
  it("an interrupting send is refused while the first send is still waiting for its conversation id", async () => {
    let resolveSend: (id: string) => void = () => undefined;
    const send = vi.spyOn(agentApi, "send").mockImplementation(
      () => new Promise<string>((resolve) => (resolveSend = resolve)),
    );
    const cancel = vi.spyOn(agentApi, "cancel").mockResolvedValue();
    const store = useChatStore();
    const first = store.send("1通目");

    expect(store.canInterrupt).toBe(false);
    expect(await store.sendInterrupting("割り込み")).toBeNull();
    expect(send).toHaveBeenCalledTimes(1);
    expect(cancel).not.toHaveBeenCalled();

    resolveSend(CONV);
    await first;
    expect(store.canInterrupt).toBe(true);
  });

  // ja: 空の割り込み送信は無視され、進行中のターンも中断しない
  it("an empty interrupting send is ignored and leaves the running turn alone", async () => {
    vi.spyOn(agentApi, "send").mockResolvedValue(CONV);
    const cancel = vi.spyOn(agentApi, "cancel").mockResolvedValue();
    const store = useChatStore();
    await store.send("1通目");

    expect(await store.sendInterrupting("   ")).toBeNull();
    expect(cancel).not.toHaveBeenCalled();
    expect(store.streaming).toBe(true);
  });

  // ja: send失敗時はメッセージにエラーを載せてストリーミングを解除する
  it("a failed send marks the message with the error and stops streaming", async () => {
    vi.spyOn(agentApi, "send").mockRejectedValue(new Error("claude が見つかりません"));
    const store = useChatStore();

    expect(await store.send("やって")).toBeNull();
    expect(store.messages[1].error).toBe("claude が見つかりません");
    expect(store.streaming).toBe(false);
  });

  // ja: 初回送信に失敗した会話でも、再送はローカルidを渡さず新規として送れる
  it("after a failed first send, retrying sends as new without leaking the local id", async () => {
    const send = vi
      .spyOn(agentApi, "send")
      .mockRejectedValueOnce(new Error("claude が見つかりません"));
    const store = useChatStore();

    expect(await store.send("やって")).toBeNull();
    // ローカル会話はpendingのまま残り、idはまだ採番前
    expect(store.conversations).toHaveLength(1);
    expect(store.activeId).toBe(store.pendingLocalId);
    expect(store.activeId?.startsWith("local-")).toBe(true);

    send.mockResolvedValueOnce(CONV);
    const id = await store.send("やっぱりやって");

    // 2回目もconversation_id=null(local-idは絶対にAPIへ渡さない)
    expect(send).toHaveBeenNthCalledWith(2, null, "やっぱりやって", null, []);
    expect(id).toBe(CONV);
    expect(store.conversations).toHaveLength(1);
    expect(store.activeId).toBe(CONV);
    expect(store.pendingLocalId).toBeNull();
  });

  // ja: cancelは対象の会話だけを止め、他会話のストリーミングは残す
  it("cancel stops only the target conversation, leaving others streaming", async () => {
    const cancel = vi.spyOn(agentApi, "cancel").mockResolvedValue();
    const store = useChatStore();
    seed(store, CONV);
    seed(store, CONV2);
    feed(store, [{ type: "text_delta", text: "途中" }], CONV);
    feed(store, [{ type: "text_delta", text: "別会話" }], CONV2);

    await store.cancel();

    expect(cancel).toHaveBeenCalledWith(CONV);
    expect(store.conversations[0].messages[0].streaming).toBe(false);
    expect(store.conversations[0].messages[0].error).toBe("キャンセルされました");
    expect(store.conversations[1].messages[0].streaming).toBe(true);
    // 開いている会話は止まったが、別会話はまだ答えている
    expect(store.streaming).toBe(false);
    expect(store.anyStreaming).toBe(true);
    expect(store.runningIds).toEqual([CONV2]);
  });

  // ja: 採番前(local-)の会話ではcancel APIを呼ばずローカル整理だけ行う
  it("cancel on a not-yet-assigned (local-) conversation skips the API and cleans up locally", async () => {
    const cancel = vi.spyOn(agentApi, "cancel").mockResolvedValue();
    vi.spyOn(agentApi, "send").mockImplementation(() => new Promise<string>(() => {}));
    const store = useChatStore();

    void store.send("配線して");
    expect(store.streaming).toBe(true);

    await expect(store.cancel()).resolves.toBeUndefined();

    expect(cancel).not.toHaveBeenCalled();
    expect(store.streaming).toBe(false);
    expect(store.messages[1].streaming).toBe(false);
  });

  // ja: 採番前のcancelは採番後にサーバーへ中断を送る
  it("a cancel issued before id assignment is sent to the server once the id arrives", async () => {
    const cancel = vi.spyOn(agentApi, "cancel").mockResolvedValue();
    let resolveSend: (id: string) => void = () => undefined;
    vi.spyOn(agentApi, "send").mockImplementation(
      () => new Promise<string>((resolve) => (resolveSend = resolve)),
    );
    const store = useChatStore();

    const sending = store.send("配線して");
    await store.cancel();
    expect(cancel).not.toHaveBeenCalled();

    // send解決(採番) → 走り続けているサーバー側ターンへ中断が飛ぶ
    resolveSend(CONV);
    await sending;
    expect(cancel).toHaveBeenCalledWith(CONV);
    expect(store.cancelRequested).toBe(false);
  });

  // ja: キャンセル後に遅れて届いた同じターンのイベントは捨てられる
  it("events that arrive late from a cancelled turn are discarded", async () => {
    vi.spyOn(agentApi, "cancel").mockResolvedValue();
    const store = useChatStore();
    seed(store);
    feedSeq(store, 7, [{ type: "text_delta", text: "途中まで" }]);

    await store.cancel();

    // CLIの停止が間に合わず、中断したターンの出力が遅れて届く
    feedSeq(store, 7, [
      { type: "text_delta", text: "遅れて届いた続き" },
      { type: "turn_completed", result: "完了しました", usage: null },
      { type: "turn_applied", turn_id: TURN, start_revision: 4, end_revision: 6 },
    ]);

    expect(store.messages).toHaveLength(1);
    expect(store.messages[0].text).toBe("途中まで");
    expect(store.messages[0].error).toBe("キャンセルされました");
    expect(store.messages[0].streaming).toBe(false);
    expect(appliedCommandCount(store.messages[0])).toBe(0);
    expect(store.streaming).toBe(false);
  });

  // ja: キャンセル後に始めた新しいターン(より大きい通し番号)のイベントは通る
  it("events of a new turn started after a cancel (higher sequence number) still apply", async () => {
    vi.spyOn(agentApi, "cancel").mockResolvedValue();
    const store = useChatStore();
    seed(store);
    feedSeq(store, 7, [{ type: "text_delta", text: "途中まで" }]);
    await store.cancel();

    feedSeq(store, 8, [
      { type: "text_delta", text: "やり直しました" },
      { type: "turn_completed", result: "やり直しました", usage: null },
    ]);

    expect(store.messages).toHaveLength(2);
    expect(store.messages[1].text).toBe("やり直しました");
    expect(store.messages[1].streaming).toBe(false);
  });

  // ja: 通し番号の無いイベント(旧サーバー)はキャンセル後でも捨てない
  it("events without a sequence number (older server) are kept even after a cancel", async () => {
    vi.spyOn(agentApi, "cancel").mockResolvedValue();
    const store = useChatStore();
    seed(store);
    feedSeq(store, 7, [{ type: "text_delta", text: "途中まで" }]);
    await store.cancel();

    feed(store, [{ type: "text_delta", text: "旧サーバーの続き" }]);

    expect(store.messages[store.messages.length - 1].text).toContain("旧サーバーの続き");
  });

  // ja: cancel APIが失敗してもストリーミング解除は完了する
  it("streaming stops even if the cancel API fails", async () => {
    vi.spyOn(agentApi, "cancel").mockRejectedValue(new Error("Link API 400"));
    const store = useChatStore();
    seed(store);
    feed(store, [{ type: "text_delta", text: "途中" }]);

    await expect(store.cancel()).resolves.toBeUndefined();

    expect(store.streaming).toBe(false);
    expect(store.messages[0].streaming).toBe(false);
  });

  // ja: 会話が無い状態のcancelは何もせず落ちない
  it("cancel with no conversation does nothing and never crashes", async () => {
    const cancel = vi.spyOn(agentApi, "cancel").mockResolvedValue();
    const store = useChatStore();

    await expect(store.cancel()).resolves.toBeUndefined();

    expect(cancel).not.toHaveBeenCalled();
    expect(store.streaming).toBe(false);
  });

  // ja: undoTurnはターン安定IDでAPIを呼び、適用済み表示を取り下げる
  it("undoTurn calls the API with the stable turn id and withdraws the applied badge", async () => {
    const undoTurn = vi.spyOn(agentApi, "undoTurn").mockResolvedValue();
    const store = useChatStore();
    seed(store);
    feed(store, [
      { type: "text_delta", text: "追加しました" },
      { type: "turn_completed", result: "追加しました", usage: null },
      { type: "turn_applied", turn_id: TURN, start_revision: 4, end_revision: 6 },
    ]);

    await store.undoTurn(CONV, TURN);

    expect(undoTurn).toHaveBeenCalledWith(CONV, TURN);
    expect(store.messages[0].undone).toBe(true);
    expect(appliedCommandCount(store.messages[0])).toBe(0);
    // 範囲は残す (取り消しを図面で元に戻すと、また適用済みになる)
    expect(store.messages[0].applied_revisions).toEqual({ start: 4, end: 6 });

    // 巻き戻し済み(編集の残っていない)ターンではAPIを呼ばない
    await store.undoTurn(CONV, TURN);
    expect(undoTurn).toHaveBeenCalledTimes(1);
  });

  // ja: 会話に無いターンIDのundoTurnはAPIを呼ばない
  it("undoTurn never calls the API for a turn id the conversation does not have", async () => {
    const undoTurn = vi.spyOn(agentApi, "undoTurn").mockResolvedValue();
    const store = useChatStore();
    seed(store);
    feed(store, [
      { type: "text_delta", text: "追加しました" },
      { type: "turn_completed", result: "追加しました", usage: null },
      { type: "turn_applied", turn_id: TURN, start_revision: 4, end_revision: 6 },
    ]);

    await store.undoTurn(CONV, "44444444-4444-4444-8444-444444444444");
    await store.undoTurn(CONV, "");

    expect(undoTurn).not.toHaveBeenCalled();
    expect(store.messages[0].undone).toBe(false);
  });

  // ja: undoTurnのサーバー拒否は呼び出し元へ投げられ、適用済み表示は変わらない
  it("a server-rejected undoTurn propagates the error and keeps the applied badge", async () => {
    // 手編集との衝突・送信中などのガードは400で返る
    vi.spyOn(agentApi, "undoTurn").mockRejectedValue(
      new Error("Link API 400: このターンの編集は現在の図面と衝突するため巻き戻せません"),
    );
    const store = useChatStore();
    seed(store);
    feed(store, [
      { type: "text_delta", text: "追加しました" },
      { type: "turn_completed", result: "追加しました", usage: null },
      { type: "turn_applied", turn_id: TURN, start_revision: 4, end_revision: 6 },
    ]);

    await expect(store.undoTurn(CONV, TURN)).rejects.toThrow("衝突するため巻き戻せません");

    expect(store.messages[0].undone).toBe(false);
    expect(appliedCommandCount(store.messages[0])).toBeGreaterThan(0);
    expect(store.messages[0].applied_revisions).toEqual({ start: 4, end: 6 });
  });

  // ja: 採番前(local-)の会話ではundoTurn APIを呼ばない
  it("undoTurn never calls the API for a not-yet-assigned (local-) conversation", async () => {
    const undoTurn = vi.spyOn(agentApi, "undoTurn").mockResolvedValue();
    vi.spyOn(agentApi, "send").mockImplementation(() => new Promise<string>(() => {}));
    const store = useChatStore();

    void store.send("配線して");
    const localId = store.activeId as string;
    store.messages[1].applied_undo_depth = { start: 0, end: 2 };
    store.messages[1].turn_id = TURN;

    await store.undoTurn(localId, TURN);

    expect(undoTurn).not.toHaveBeenCalled();
    expect(store.messages[1].undone).toBe(false);
  });

  // ja: loadConversationsはRust表現を表示用モデルへ正規化する
  it("loadConversations normalizes the Rust representation into the display model", async () => {
    vi.spyOn(agentApi, "listConversations").mockResolvedValue([
      {
        id: CONV,
        session_id: "sess-1",
        model: null,
        messages: [
          {
            turn_id: TURN,
            role: "user",
            text: "F2を追加",
            applied_revisions: { start: 3, end: 3 },
            applied_undo_depth: { start: 1, end: 1 },
          },
          {
            turn_id: TURN,
            role: "assistant",
            text: "追加しました",
            // ターン中にエージェントがundoを挟むとrevision差(4)は積まれた数と一致しない
            applied_revisions: { start: 3, end: 7 },
            applied_undo_depth: { start: 1, end: 3 },
            tool_calls: [
              {
                id: "t1",
                tool: "mcp__madakecad__place_symbol",
                input: { symbol_id: "fuse", reference: "F2", x: 140, y: 90 },
                finished: true,
                is_error: false,
              },
            ],
            error: null,
          },
        ],
      },
    ]);
    const store = useChatStore();

    await store.loadConversations();

    expect(store.activeId).toBe(CONV);
    expect(store.messages).toHaveLength(2);
    expect(store.messages[1].tool_calls[0].status).toBe("ok");
    expect(store.messages[1].tool_calls[0].summary).toBe("Placed fuse F2 at (140,90)");
    // 1ターンの2メッセージは同じターンIDを持ち、巻き戻しの対象指定に使える
    expect(store.messages.map((m) => m.turn_id)).toEqual([TURN, TURN]);
    // 巻き戻し回数はrevision差(4)ではなくundo深さの増分(2)
    expect(appliedCommandCount(store.messages[1])).toBe(2);
    expect(store.messages[1].applied_revisions).toEqual({ start: 3, end: 7 });
    expect(store.streaming).toBe(false);
  });

  // ja: normalizeConversationは未完了ツールをrunningとして扱う
  it("normalizeConversation treats unfinished tools as running", () => {
    const conv = normalizeConversation({
      id: CONV,
      session_id: null,
      model: null,
      messages: [
        {
          role: "assistant",
          text: "",
          tool_calls: [
            { id: "t1", tool: "draw_wire", input: {}, finished: false, is_error: false },
          ],
        },
      ],
    });

    expect(conv.messages[0].tool_calls[0].status).toBe("running");
    // 旧`chat.json`にはどちらのフィールドも無い(Rust側はserde defaultで{0,0})
    expect(conv.messages[0].applied_revisions).toEqual({ start: 0, end: 0 });
    expect(conv.messages[0].applied_undo_depth).toEqual({ start: 0, end: 0 });
    expect(appliedCommandCount(conv.messages[0])).toBe(0);
    // updated_atも旧`chat.json`には無い。0は「時刻不明」で相対時刻を出さない印
    expect(conv.updated_at).toBe(0);
  });

  // ja: normalizeConversationはupdated_atをそのまま引き継ぐ
  it("normalizeConversation carries updated_at through unchanged", () => {
    const conv = normalizeConversation({
      id: CONV,
      session_id: null,
      model: null,
      messages: [],
      updated_at: 1_700_000_000_000,
    });

    expect(conv.updated_at).toBe(1_700_000_000_000);
  });

  // ja: subscribeを同時に呼んでも購読は1本だけになる
  it("concurrent subscribe calls result in a single subscription", async () => {
    const unlisten = vi.fn();
    let resolveOn: (fn: () => void) => void = () => {};
    const onEvent = vi
      .spyOn(agentApi, "onEvent")
      .mockImplementation(() => new Promise<() => void>((r) => (resolveOn = r)));
    const store = useChatStore();

    const first = store.subscribe();
    const second = store.subscribe();
    resolveOn(unlisten);
    await Promise.all([first, second]);

    expect(onEvent).toHaveBeenCalledTimes(1);

    store.unsubscribe();
    expect(unlisten).toHaveBeenCalledTimes(1);
    expect(store.unlisten).toBeNull();
    expect(store.subscription).toBeNull();
  });

  // ja: 購読の解決前にunsubscribeしても取りこぼさず閉じられる
  it("unsubscribing before the subscription resolves still closes it cleanly", async () => {
    const unlisten = vi.fn();
    let resolveOn: (fn: () => void) => void = () => {};
    vi.spyOn(agentApi, "onEvent").mockImplementation(
      () => new Promise<() => void>((r) => (resolveOn = r)),
    );
    const store = useChatStore();

    const pending = store.subscribe();
    store.unsubscribe();
    resolveOn(unlisten);
    await pending;

    expect(unlisten).toHaveBeenCalledTimes(1);
    expect(store.unlisten).toBeNull();
    expect(store.subscription).toBeNull();
  });

  // ja: 購読に失敗しても次のsubscribeで張り直せる
  it("after a failed subscription, the next subscribe re-establishes it", async () => {
    const onEvent = vi
      .spyOn(agentApi, "onEvent")
      .mockRejectedValueOnce(new Error("SSE接続失敗"))
      .mockResolvedValueOnce(vi.fn());
    const store = useChatStore();

    await expect(store.subscribe()).rejects.toThrow("SSE接続失敗");
    expect(store.subscription).toBeNull();

    await store.subscribe();
    expect(onEvent).toHaveBeenCalledTimes(2);
    expect(store.unlisten).not.toBeNull();
  });

  // ja: newConversationは採番待ち(pendingLocalId)を巻き込まない
  it("newConversation does not disturb a pending local id", async () => {
    let resolveSend: (id: string) => void = () => undefined;
    vi.spyOn(agentApi, "send").mockImplementation(
      () => new Promise<string>((resolve) => (resolveSend = resolve)),
    );
    const store = useChatStore();
    const sending = store.send("配線して");
    const localId = store.pendingLocalId;
    expect(localId).not.toBeNull();

    // 採番前に新規会話を押しても、進行中のsendの採番引き取りは生きている
    store.newConversation();
    expect(store.activeId).toBeNull();
    expect(store.pendingLocalId).toBe(localId);

    resolveSend(CONV);
    await sending;
    expect(store.conversations.some((c) => c.id === CONV)).toBe(true);
  });

  // ja: setModel / setPanel / newConversationがそれぞれの状態を更新する
  it("setModel / setPanel / newConversation update their state", async () => {
    vi.spyOn(agentApi, "send").mockResolvedValue(CONV);
    const store = useChatStore();

    expect(store.panelOpen).toBe("collapsed");
    store.setPanel("expanded");
    expect(store.panelOpen).toBe("expanded");
    store.setPanel("collapsed");
    expect(store.panelOpen).toBe("collapsed");

    await store.send("こんにちは");
    store.setModel("claude-sonnet-4");
    expect(store.activeConversation?.model).toBe("claude-sonnet-4");

    store.newConversation();
    expect(store.activeId).toBeNull();
    expect(store.messages).toEqual([]);
  });
});

describe("summarizeToolUse", () => {
  // ja: 表示時にMCPツール名のプレフィックスを外す
  it("the MCP tool-name prefix is stripped for display", () => {
    expect(shortToolName("mcp__madakecad__place_symbol")).toBe("place_symbol");
    expect(shortToolName("place_symbol")).toBe("place_symbol");
  });

  // ja: GitHub Copilotが付ける「サーバー名-」の接頭辞も外して同じ名前で表示する
  it("the same tool shows the same name whichever provider called it", () => {
    expect(shortToolName("madakecad-place_symbol")).toBe("place_symbol");
    expect(summarizeToolUse("madakecad-place_symbol", { symbol_id: "fuse", x: 10, y: 20 })).toBe(
      summarizeToolUse("mcp__madakecad__place_symbol", { symbol_id: "fuse", x: 10, y: 20 }),
    );
  });

  // ja: place_symbolはシンボル・参照記号・位置で要約される
  it("place_symbol calls summarize as symbol, reference and position", () => {
    expect(
      summarizeToolUse("mcp__madakecad__place_symbol", {
        symbol_id: "fuse",
        reference: "F2",
        value: "5A",
        x: 140,
        y: 90,
      }),
    ).toBe("Placed fuse F2 5A at (140,90)");
    expect(summarizeToolUse("place_symbol", { x: 12.5, y: 7.25 })).toBe(
      "Placed a symbol at (12.5,7.25)",
    );
  });

  // ja: draw_wireは線色・線径・頂点数で要約される
  it("draw_wire calls summarize as color, gauge and point count", () => {
    expect(
      summarizeToolUse("mcp__madakecad__draw_wire", {
        points: [
          { x: 0, y: 0 },
          { x: 10, y: 0 },
          { x: 10, y: 20 },
        ],
        color: "red",
        sq: 0.75,
      }),
      // pointsは頂点列なので数えるのは本数ではなく区間数
    ).toBe("0.75sq red: connected 2 segment(s)");
    expect(
      summarizeToolUse("draw_wire", {
        points: [
          { x: 0, y: 0 },
          { x: 5, y: 0 },
        ],
      }),
    ).toBe("Connected 1 segment(s)");
  });

  // ja: update_entity / execute_commandsはコマンド内容で要約される
  it("update_entity and execute_commands summarize by command content", () => {
    expect(
      summarizeToolUse("update_entity", { entity: { kind: "symbol", reference: "K1" } }),
    ).toBe("Updated symbol K1");
    expect(
      summarizeToolUse("mcp__madakecad__execute_commands", {
        commands: [{ type: "move_entities" }],
      }),
    ).toBe("Ran move entities");
    expect(
      summarizeToolUse("execute_commands", { commands: [{ type: "add_entity" }, { type: "undo" }] }),
    ).toBe("Ran 2 edit commands");
  });

  // ja: 読み取り系・書き出し系ツールも適切に要約される
  it("read and export tools get appropriate summaries", () => {
    expect(summarizeToolUse("mcp__madakecad__get_netlist", {})).toBe("Read the netlist");
    expect(summarizeToolUse("mcp__madakecad__get_project", {})).toBe("Read the whole drawing");
    expect(summarizeToolUse("export_svg", { path: "/tmp/out/a.svg" })).toBe(
      "Exported SVG (a.svg)",
    );
    expect(summarizeToolUse("export_bom", { path: "/tmp/bom.csv" })).toBe(
      "Exported BOM CSV (bom.csv)",
    );
    expect(summarizeToolUse("export_wire_list", { path: "/tmp/w.csv" })).toBe(
      "Exported wire list CSV (w.csv)",
    );
  });

  // チップはツール名を別途描くので、要約側は空を返す(両方返すと
  // 「ToolSearch ToolSearch」のような二重表示になる)。
  // ja: 要約を作れないツールは空文字になり、表示はツール名のみ
  it("tools without a summary show the tool name only", () => {
    expect(summarizeToolUse("mcp__madakecad__future_tool", { a: 1 })).toBe("");
    expect(summarizeToolUse("Bash", null)).toBe("");
    expect(summarizeToolUse("ToolSearch", { query: "select:Read" })).toBe("");
    // ツール名そのものは shortToolName が出す
    expect(shortToolName("mcp__madakecad__future_tool")).toBe("future_tool");
  });
});

describe("会話履歴ポップアップの表示ヘルパー", () => {
  /** 表示ヘルパーの入力に使う最小の会話。 */
  function conv(
    id: string,
    updatedAt: number,
    messages: Partial<ChatMessage>[] = [],
  ): ChatConversation {
    return {
      id,
      session_id: null,
      model: null,
      updated_at: updatedAt,
      messages: messages.map((m) => ({
        role: "user",
        text: "",
        tool_calls: [],
        applied_revisions: { start: 0, end: 0 },
        applied_undo_depth: { start: 0, end: 0 },
        error: null,
        usage: null,
        streaming: false,
        undone: false,
        ...m,
      })) as ChatMessage[],
    };
  }

  // ja: 会話タイトルは最初のユーザー発話の先頭40字
  it("the conversation title is the first 40 chars of the first user message", () => {
    expect(conversationTitle(conv("a", 0, [{ role: "user", text: "リレーK2のb接点を追加" }]))).toBe(
      "リレーK2のb接点を追加",
    );
    // アシスタントの発話しか無くてもユーザー発話を探す
    expect(
      conversationTitle(
        conv("a", 0, [
          { role: "assistant", text: "配置しました" },
          { role: "user", text: "ありがとう" },
        ]),
      ),
    ).toBe("ありがとう");
    // 改行は空白へ畳む
    expect(conversationTitle(conv("a", 0, [{ role: "user", text: "24V系に\nF2を追加" }]))).toBe(
      "24V系に F2を追加",
    );
    const long = "あ".repeat(50);
    expect(conversationTitle(conv("a", 0, [{ role: "user", text: long }]))).toBe(
      `${"あ".repeat(40)}…`,
    );
  });

  // ja: ユーザー発話が無ければ「(空の会話)」になる
  it("without any user message the title is '(empty conversation)'", () => {
    expect(conversationTitle(conv("a", 0))).toBe(emptyConversationTitle());
    expect(conversationTitle(conv("a", 0, [{ role: "user", text: "   " }]))).toBe(
      emptyConversationTitle(),
    );
  });

  // ja: 相対時刻は たった今/N分前/N時間前/昨日/M-D で表示される
  it("relative time renders as just now / N min / N h / yesterday / M-D", () => {
    const now = new Date(2026, 7, 21, 14, 0, 0).getTime();
    expect(formatRelativeTime(now - 30_000, now)).toBe("just now");
    expect(formatRelativeTime(now - 8 * 60_000, now)).toBe("8 min ago");
    expect(formatRelativeTime(now - 3 * 3_600_000, now)).toBe("3 h ago");
    expect(formatRelativeTime(new Date(2026, 7, 20, 22, 0, 0).getTime(), now)).toBe("yesterday");
    expect(formatRelativeTime(new Date(2026, 7, 19, 9, 0, 0).getTime(), now)).toBe("8/19");
  });

  // ja: 時刻不明(旧履歴のupdated_at=0)は相対時刻を出さない
  it("unknown timestamps (legacy updated_at=0) show no relative time", () => {
    const now = Date.now();
    expect(formatRelativeTime(0, now)).toBe("");
    expect(conversationMeta(conv("a", 0, [{ role: "user", text: "x" }]), now)).toBe("1 message");
  });

  // ja: メタ行は時刻・件数・適用済みrevを中黒で連ねる
  it("the meta line joins time, message count and applied rev with a middle dot", () => {
    const now = new Date(2026, 7, 21, 14, 0, 0).getTime();
    const applied = conv("a", now - 8 * 60_000, [
      { role: "user", text: "F2を追加" },
      {
        role: "assistant",
        text: "追加しました",
        applied_revisions: { start: 22, end: 24 },
        applied_undo_depth: { start: 0, end: 2 },
      },
    ]);
    expect(conversationMeta(applied, now)).toBe("8 min ago · 2 messages · applied rev 24");

    // 巻き戻し済みのターンは「適用済み」に数えない
    applied.messages[1].undone = true;
    expect(conversationMeta(applied, now)).toBe("8 min ago · 2 messages");
  });

  // ja: 会話は更新の新しい順に並ぶ(時刻不明は後ろに登録順)
  it("conversations sort newest-first (unknown times last, in insertion order)", () => {
    const list = [conv("old", 100), conv("legacy", 0), conv("new", 300), conv("legacy2", 0)];
    expect(sortedConversations(list).map((c) => c.id)).toEqual([
      "new",
      "old",
      "legacy2",
      "legacy",
    ]);
    // 元の配列は破壊しない
    expect(list.map((c) => c.id)).toEqual(["old", "legacy", "new", "legacy2"]);
  });
});

describe("chat store: 並列エージェント", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    setActivePinia(createPinia());
  });

  // ja: 会話には開始順で編集オーバーレイ色が割り当てられ、表示順を変えても揺れない
  it("gives each conversation a stable overlay color in the order the conversations started", () => {
    const store = useChatStore();
    seed(store, CONV);
    seed(store, CONV2);

    expect(store.conversationColors[CONV]).toBe(agentColorAt(0));
    expect(store.conversationColors[CONV2]).toBe(agentColorAt(1));
    expect(conversationColor(store.conversations, CONV2)).toBe(agentColorAt(1));

    // 新しい会話が上に来る並べ替え(履歴ポップアップの表示順)でも色は変わらない
    store.conversations[1].updated_at = Date.now();
    expect(sortedConversations(store.conversations)[0].id).toBe(CONV2);
    expect(store.conversationColors[CONV2]).toBe(agentColorAt(1));
    // 知らない会話は既定色
    expect(conversationColor(store.conversations, "unknown")).toBe(agentColorAt(0));
  });

  // ja: 別の会話が答えている最中でも、開いている会話からは送信できる
  it("allows sending in the open conversation while another conversation is still answering", async () => {
    const send = vi.spyOn(agentApi, "send").mockResolvedValue(CONV2);
    const store = useChatStore();
    seed(store, CONV);
    seed(store, CONV2);
    // CONVが答えている最中にCONV2へ切り替える
    feed(store, [{ type: "text_delta", text: "作図中" }], CONV);
    store.setActive(CONV2);

    expect(store.streaming).toBe(false);
    expect(await store.send("端子台を1個足して")).toBe(CONV2);

    expect(send).toHaveBeenCalledWith(CONV2, "端子台を1個足して", null, []);
    expect(store.runningIds).toEqual([CONV, CONV2]);
    expect(store.runningCount).toBe(2);
    // 先に走っている会話のターンは中断されない
    expect(store.conversations[0].messages[0].streaming).toBe(true);
  });

  // ja: 開いている会話が答えている間は、その会話への追加送信をしない
  it("does not send again while the open conversation is still answering", async () => {
    const send = vi.spyOn(agentApi, "send").mockResolvedValue(CONV);
    const store = useChatStore();
    seed(store, CONV);
    feed(store, [{ type: "text_delta", text: "作図中" }], CONV);

    expect(store.streaming).toBe(true);
    expect(await store.send("もう1件")).toBeNull();
    expect(send).not.toHaveBeenCalled();
  });

  // ja: 会話一覧を取り直しても、実行中の会話は実行中のまま表示できる
  it("keeps conversations that are still answering marked as running across a history reload", async () => {
    vi.spyOn(agentApi, "listConversations").mockResolvedValue([
      { id: CONV, session_id: null, model: null, messages: [] },
      {
        id: CONV2,
        session_id: null,
        model: null,
        messages: [{ role: "assistant", text: "途中まで", tool_calls: [] }],
      },
    ]);
    const store = useChatStore();
    seed(store, CONV);
    seed(store, CONV2);
    feed(store, [{ type: "text_delta", text: "途中まで" }], CONV2);
    expect(store.runningIds).toEqual([CONV2]);

    await store.loadConversations();

    expect(store.runningIds).toEqual([CONV2]);
    const running = store.conversations.find((c) => c.id === CONV2)!;
    expect(running.messages[0].streaming).toBe(true);
  });

  // ja: ターンが終わった会話は実行中の一覧から外れる
  it("drops a conversation from the running list once its turn ends", () => {
    const store = useChatStore();
    seed(store, CONV);
    seed(store, CONV2);
    feed(store, [{ type: "text_delta", text: "A" }], CONV);
    feed(store, [{ type: "text_delta", text: "B" }], CONV2);
    expect(store.runningCount).toBe(2);

    feed(store, [{ type: "turn_completed", result: "A", usage: null }], CONV);
    expect(store.runningIds).toEqual([CONV2]);
    feed(store, [{ type: "error", message: "失敗" }], CONV2);
    expect(store.runningIds).toEqual([]);
  });
});

describe("chat store: deleting conversations", () => {
  const CONV3 = "44444444-4444-4444-8444-444444444444";

  beforeEach(() => {
    vi.restoreAllMocks();
    setActivePinia(createPinia());
  });

  /** 更新が新しい順に CONV3, CONV2, CONV になる3会話。 */
  function three(): Store {
    const store = useChatStore();
    [CONV, CONV2, CONV3].forEach((id, i) => {
      seed(store, id);
      store.conversations[i].updated_at = i + 1;
    });
    return store;
  }
  const ids = (store: Store) => store.conversations.map((c) => c.id);

  // ja: 会話を削除するとサーバーへ依頼し、成功したら一覧から消える
  it("removes a conversation from the list after the server deleted it", async () => {
    const del = vi.spyOn(agentApi, "deleteConversation").mockResolvedValue(undefined);
    const store = three();
    await store.deleteConversation(CONV);
    expect(del).toHaveBeenCalledWith(CONV);
    expect(ids(store)).toEqual([CONV2, CONV3]);
  });

  // ja: 表示中の会話を削除すると、一覧で次に新しい会話を表示する
  it("shows the next newest conversation after deleting the shown one", async () => {
    vi.spyOn(agentApi, "deleteConversation").mockResolvedValue(undefined);
    const store = three();
    store.setActive(CONV2);
    await store.deleteConversation(CONV2);
    expect(store.activeId).toBe(CONV);
    await store.deleteConversation(CONV);
    expect(store.activeId).toBe(CONV3);
    await store.deleteConversation(CONV3);
    expect(store.activeId).toBeNull();
  });

  // ja: 表示していない会話を削除しても、表示中の会話は切り替わらない
  it("keeps the shown conversation when another one is deleted", async () => {
    vi.spyOn(agentApi, "deleteConversation").mockResolvedValue(undefined);
    const store = three();
    store.setActive(CONV2);
    await store.deleteConversation(CONV3);
    expect(store.activeId).toBe(CONV2);
  });

  // ja: 削除したあとも、残った会話の色は変わらない
  it("keeps the colours of the remaining conversations", async () => {
    vi.spyOn(agentApi, "deleteConversation").mockResolvedValue(undefined);
    const store = three();
    await store.deleteConversation(CONV);
    await store.deleteConversation(CONV2);
    expect(store.conversationColors[CONV3]).toBe(agentColorAt(2));
  });

  // ja: 応答中の会話は削除を依頼しない
  it("does not delete a conversation that is answering", async () => {
    const del = vi.spyOn(agentApi, "deleteConversation").mockResolvedValue(undefined);
    const store = three();
    store.setRunning(CONV, true);
    await store.deleteConversation(CONV);
    expect(del).not.toHaveBeenCalled();
    expect(ids(store)).toHaveLength(3);
  });

  // ja: すべて削除では、サーバーが削除した会話だけを一覧から消し、応答中の会話は残す
  it("removes what the server deleted when deleting all, keeping the answering one", async () => {
    vi.spyOn(agentApi, "deleteAllConversations").mockResolvedValue([CONV, CONV3]);
    const store = three();
    store.setActive(CONV);
    store.setRunning(CONV2, true);
    await store.deleteAllConversations();
    expect(ids(store)).toEqual([CONV2]);
    expect(store.activeId).toBe(CONV2);
  });

  // ja: 送信に失敗してアプリ内だけにある会話は、サーバーへ依頼せずに削除する
  it("deletes a conversation that only exists in the app without asking the server", async () => {
    const del = vi.spyOn(agentApi, "deleteConversation").mockResolvedValue(undefined);
    const store = useChatStore();
    seed(store, "local-9");
    await store.deleteConversation("local-9");
    expect(del).not.toHaveBeenCalled();
    expect(store.conversations).toEqual([]);
  });

  // ja: 削除した会話に遅れて届いたイベントは捨て、会話を作り直さない
  it("drops late events of a deleted conversation without recreating it", async () => {
    vi.spyOn(agentApi, "deleteConversation").mockResolvedValue(undefined);
    const list = vi.spyOn(agentApi, "listConversations").mockResolvedValue([]);
    const store = three();
    await store.deleteConversation(CONV);
    store.pendingLocalId = "local-1";
    seed(store, "local-1");
    feed(store, [{ type: "text_delta", text: "late" }], CONV);
    expect(ids(store)).toEqual([CONV2, CONV3, "local-1"]);
    expect(list).not.toHaveBeenCalled();
  });

  // ja: 削除と行き違いで届いた古い一覧に削除した会話があっても、戻さない
  it("does not bring a conversation back from a list requested before the delete", async () => {
    vi.spyOn(agentApi, "deleteConversation").mockResolvedValue(undefined);
    let answer: (list: never[]) => void = () => {};
    vi.spyOn(agentApi, "listConversations").mockReturnValue(new Promise((r) => (answer = r)));
    const store = three();
    const loading = store.loadConversations();
    await store.deleteConversation(CONV);
    answer([{ id: CONV, session_id: null, messages: [], model: null }] as never[]);
    await loading;
    expect(ids(store)).toEqual([]);
  });

  // ja: 削除に失敗すると会話は一覧に残り、「会話を削除できませんでした」と理由をトーストで表示する
  it("keeps the conversation and shows an error toast when the delete fails", async () => {
    i18n.global.locale.value = "ja";
    vi.spyOn(agentApi, "deleteConversation").mockRejectedValue("会話の履歴ファイルに書き込めません: denied");
    const store = three();
    store.requestDelete({ kind: "one", id: CONV });
    await store.confirmDelete();
    expect(ids(store)).toHaveLength(3);
    expect(store.deleteRequest).toBeNull();
    expect(useToastsStore().items[0]).toMatchObject({
      kind: "err",
      title: "会話を削除できませんでした",
      body: "会話の履歴ファイルに書き込めません。",
    });
  });

  // ja: 理由の分からない失敗でも、元のエラーをメッセージの一覧で確認できる
  it("keeps the original text of an unknown delete failure for the message list", async () => {
    vi.spyOn(agentApi, "deleteConversation").mockRejectedValue(new Error("connection refused"));
    const store = three();
    store.requestDelete({ kind: "one", id: CONV });
    await store.confirmDelete();
    expect(useToastsStore().items[0]).toMatchObject({ kind: "err", detail: "Error: connection refused" });
  });

  // ja: 確認を表示している間に会話が応答を始めたら、削除せずに「応答中の会話は削除できません」と知らせる
  it("says that an answering conversation cannot be deleted when it starts answering during the confirmation", async () => {
    i18n.global.locale.value = "ja";
    const del = vi.spyOn(agentApi, "deleteConversation").mockResolvedValue(undefined);
    const store = three();
    store.requestDelete({ kind: "one", id: CONV });
    store.setRunning(CONV, true);
    await store.confirmDelete();
    expect(del).not.toHaveBeenCalled();
    expect(ids(store)).toHaveLength(3);
    expect(useToastsStore().items[0]).toMatchObject({
      kind: "err",
      title: "会話を削除できませんでした",
      body: "応答中の会話は削除できません。",
    });
  });

  // ja: 確認を閉じると、何も削除しない
  it("deletes nothing when the confirmation is closed", async () => {
    const del = vi.spyOn(agentApi, "deleteConversation").mockResolvedValue(undefined);
    const store = three();
    store.requestDelete({ kind: "one", id: CONV });
    store.cancelDelete();
    await store.confirmDelete();
    expect(del).not.toHaveBeenCalled();
    expect(ids(store)).toHaveLength(3);
  });
});

describe("chat store: turns whose edits are in the drawing", () => {
  const TURN2 = "55555555-5555-4555-8555-555555555555";

  beforeEach(() => {
    vi.restoreAllMocks();
    setActivePinia(createPinia());
    vi.spyOn(agentApi, "onEvent").mockResolvedValue(() => {});
  });

  function turns(live: Record<string, number>, id = CONV): WireConversation {
    const messages = [TURN, TURN2].flatMap((turn_id) => [
      { turn_id, role: "user" as const, text: "お願い" },
      { turn_id, role: "assistant" as const, text: "しました", live_edits: live[turn_id] ?? 0 },
    ]);
    return { id, session_id: null, model: null, messages };
  }

  /** 会話を読み込み、図面の変更を見張っているストア。`server`はサーバーが数えている編集の数。 */
  async function connected(server: { live: Record<string, number> }) {
    vi.spyOn(agentApi, "listConversations").mockImplementation(async () => [turns(server.live)]);
    const liveTurns = vi.spyOn(agentApi, "liveTurns").mockImplementation(async () => ({ ...server.live }));
    const store = useChatStore();
    await store.subscribe();
    await store.loadConversations();
    return { store, liveTurns };
  }

  /** 図面が変わったときと同じように、版の番号を進める。 */
  async function drawingChanged() {
    useDocumentStore().revision++;
    await flush();
  }

  // ja: 最新のターンを図面の［元に戻す］で戻すと、「元に戻す」は1つ前のターンに移り、やり直すと最新のターンに戻る
  it("moves the undo button to the previous turn after a normal undo, and back after a redo", async () => {
    const server = { live: { [TURN]: 1, [TURN2]: 2 } as Record<string, number> };
    const { store } = await connected(server);
    expect(undoableTurnIndex(store.messages)).toBe(3);

    server.live = { [TURN]: 1 };
    await drawingChanged();
    expect(undoableTurnIndex(store.messages)).toBe(1);
    expect(store.messages[3].undone).toBe(false);

    server.live = {};
    await drawingChanged();
    expect(undoableTurnIndex(store.messages)).toBe(-1);

    server.live = { [TURN]: 1, [TURN2]: 2 };
    await drawingChanged();
    expect(undoableTurnIndex(store.messages)).toBe(3);
  });

  // ja: 別の画面から始めたターンが終わると会話を読み直し、前のターンに結果を書き込まない
  it("reloads the conversation when a turn started elsewhere finishes, instead of marking the previous turn", async () => {
    const TURN3 = "66666666-6666-4666-8666-666666666666";
    const server = { live: { [TURN]: 1 } as Record<string, number> };
    const { store } = await connected(server);

    server.live = { [TURN]: 1, [TURN3]: 1 };
    const grown = turns(server.live);
    grown.messages.push({ turn_id: TURN3, role: "assistant", text: "追加しました", live_edits: 1 });
    vi.mocked(agentApi.listConversations).mockResolvedValue([grown]);
    store.applyAgentEvent({
      conversation_id: CONV,
      event: { type: "turn_applied", turn_id: TURN3, start_revision: 4, end_revision: 5, live_edits: 1 },
    });
    expect(store.messages[3].turn_id).toBe(TURN2);
    await flush();

    expect(store.messages.map((m) => m.turn_id)).toEqual([TURN, TURN, TURN2, TURN2, TURN3]);
    expect(undoableTurnIndex(store.messages)).toBe(4);
  });

  // ja: やり直しだけをしたターンは飛ばし、「元に戻す」は取り消せるターンに表示する
  it("skips a turn that has no edits of its own even if it changed the undo depth", () => {
    const conversation = normalizeConversation(turns({ [TURN]: 1 }));
    conversation.messages[3].applied_undo_depth = { start: 1, end: 2 };

    expect(undoableTurnIndex(conversation.messages)).toBe(1);
  });

  // ja: 残っている編集の数を返さない旧サーバーでは、undo深さの増分で判断する
  it("falls back to the undo depth when the server does not send the count", () => {
    const conversation = normalizeConversation(turns({}));
    for (const m of conversation.messages) m.live_edits = null;
    conversation.messages[1].applied_undo_depth = { start: 0, end: 2 };

    expect(undoableTurnIndex(conversation.messages)).toBe(1);
  });

  // ja: チャットから取り消したターンは、その取り消しを図面で元に戻すと、また「元に戻す」を表示する
  it("offers a turn again when its undo is taken back in the drawing", async () => {
    const server = { live: { [TURN2]: 2 } as Record<string, number> };
    const { store } = await connected(server);
    vi.spyOn(agentApi, "undoTurn").mockImplementation(async () => {
      server.live = {};
    });
    await store.undoTurn(CONV, TURN2);
    await flush();
    expect(store.messages[3].undone).toBe(true);
    expect(undoableTurnIndex(store.messages)).toBe(-1);

    server.live = { [TURN2]: 2 };
    await drawingChanged();

    expect(store.messages[3].undone).toBe(false);
    expect(undoableTurnIndex(store.messages)).toBe(3);
  });

  // ja: 図面が続けて変わっても、問い合わせは1つずつ行い、最後の状態を表示する。会話の一覧は読み直さない
  it("asks one at a time while the drawing keeps changing, ends on the last state, and never reloads the conversations", async () => {
    const server = { live: { [TURN]: 1, [TURN2]: 1 } as Record<string, number> };
    const { store, liveTurns } = await connected(server);
    const lists = vi.mocked(agentApi.listConversations).mock.calls.length;
    let answer: (live: Record<string, number>) => void = () => {};
    liveTurns.mockImplementationOnce(() => new Promise((resolve) => (answer = resolve)));

    for (let i = 0; i < 5; i++) await drawingChanged();
    expect(liveTurns).toHaveBeenCalledTimes(1);
    server.live = { [TURN]: 1 };
    answer({ [TURN]: 1, [TURN2]: 1 });
    await flush();

    expect(liveTurns).toHaveBeenCalledTimes(2);
    expect(undoableTurnIndex(store.messages)).toBe(1);
    expect(agentApi.listConversations).toHaveBeenCalledTimes(lists);
  });

  // ja: 取り消しの前に頼んだ古い答えが遅れて届いても、取り消したターンは適用済みに戻らない
  it("ignores an answer that was asked for before the turn was undone", async () => {
    const server = { live: { [TURN2]: 1 } as Record<string, number> };
    const { store, liveTurns } = await connected(server);
    let answer: (live: Record<string, number>) => void = () => {};
    liveTurns.mockImplementationOnce(() => new Promise((resolve) => (answer = resolve)));
    await drawingChanged();
    vi.spyOn(agentApi, "undoTurn").mockImplementation(async () => {
      server.live = {};
    });

    await store.undoTurn(CONV, TURN2);
    answer({ [TURN2]: 1 });
    await flush();

    expect(store.messages[3].undone).toBe(true);
    expect(undoableTurnIndex(store.messages)).toBe(-1);
  });

  // ja: ターンが終わる前に頼んだ答えが遅れて届いても、終わったターンの「元に戻す」は消えない
  it("keeps the button of a finished turn when an older answer arrives late", async () => {
    const { store, liveTurns } = await connected({ live: {} });
    let answer: (live: Record<string, number>) => void = () => {};
    liveTurns
      .mockImplementationOnce(() => new Promise((resolve) => (answer = resolve)))
      // 読み直しの答えはまだ届かない
      .mockImplementationOnce(() => new Promise(() => {}));
    await drawingChanged();

    feed(store, [{ type: "turn_applied", turn_id: TURN2, start_revision: 1, end_revision: 2, live_edits: 1 }]);
    answer({});
    await flush();

    expect(undoableTurnIndex(store.messages)).toBe(3);
  });

  // ja: 会話の一覧を読んでいる間に図面が変わったら、残っている編集の数を読み直す
  it("reads the counts again when the drawing changed while the conversations were loading", async () => {
    const server = { live: { [TURN]: 1, [TURN2]: 1 } as Record<string, number> };
    const { store } = await connected(server);
    vi.mocked(agentApi.listConversations).mockImplementationOnce(async () => {
      const old = [turns(server.live)];
      server.live = { [TURN]: 1 };
      await drawingChanged();
      return old;
    });

    await store.loadConversations();
    await flush();

    expect(undoableTurnIndex(store.messages)).toBe(1);
  });

  // ja: 会話が無い間と、チャットを閉じたあとは、図面が変わっても問い合わせない
  it("asks nothing without conversations or after the chat was closed", async () => {
    const server = { live: { [TURN]: 1 } as Record<string, number> };
    const { store, liveTurns } = await connected(server);
    store.unsubscribe();
    await drawingChanged();
    expect(liveTurns).not.toHaveBeenCalled();

    vi.mocked(agentApi.listConversations).mockResolvedValue([]);
    await store.subscribe();
    await store.loadConversations();
    liveTurns.mockClear();
    await drawingChanged();
    expect(liveTurns).not.toHaveBeenCalled();
  });

  // ja: 残っている編集の数を読めなくても表示は変えず、次に図面が変わったときに読み直す
  it("keeps the current state when the counts cannot be read, and tries again on the next change", async () => {
    const server = { live: { [TURN]: 1, [TURN2]: 1 } as Record<string, number> };
    const { store, liveTurns } = await connected(server);
    server.live = { [TURN]: 1 };
    liveTurns.mockRejectedValueOnce(new Error("Link API 500"));
    await drawingChanged();
    expect(undoableTurnIndex(store.messages)).toBe(3);

    await drawingChanged();
    expect(undoableTurnIndex(store.messages)).toBe(1);
  });

  // ja: 「元に戻す」は、表示しているターンを取り消す
  it("undoes the turn that shows the button", async () => {
    const { store } = await connected({ live: { [TURN]: 1, [TURN2]: 1 } });
    const undoTurn = vi.spyOn(agentApi, "undoTurn").mockResolvedValue();

    await store.undoShownTurn();

    expect(undoTurn).toHaveBeenCalledExactlyOnceWith(CONV, TURN2);
  });

  // ja: クリックした直後に対象が別のターンへ移っていたら、利用者が選んでいないターンは取り消さない
  it("does not undo another turn when the button moved right after the click", async () => {
    const server = { live: { [TURN]: 1, [TURN2]: 1 } as Record<string, number> };
    const { store } = await connected(server);
    const undoTurn = vi.spyOn(agentApi, "undoTurn").mockResolvedValue();
    server.live = { [TURN]: 1 };

    await store.undoShownTurn();

    expect(undoTurn).not.toHaveBeenCalled();
    expect(undoableTurnIndex(store.messages)).toBe(1);
  });
});
