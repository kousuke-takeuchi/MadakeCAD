//! 会話・ターン管理と、チャット履歴の永続化。
//!
//! ターン中にエージェントがMCP経由で実行した編集はCommandエンジンのundo履歴に積まれ、それぞれが
//! 「誰が」「どのrevisionで」行ったかを覚える。ターンはrevisionの範囲
//! ([`ChatMessage::applied_revisions`]) を持ち、その間に行った**エージェント由来の編集だけ**が
//! このターンの編集になる。「元に戻す」は、そのうち図面に残っているものを逆Commandとして戻す
//! ([`crate::DocBridge::revert_agent_edits`])。
//!
//! **いくつ残っているかはターンに書かず、エンジンに数えさせる** ([`crate::DocBridge::live_agent_edits`])。
//! 通常の「元に戻す」「やり直し」や、別の会話のターンの取り消しでも変わるため。画面へ渡す会話には、
//! 渡す時点の数を[`ChatMessage::live_edits`]に入れる。
//!
//! undoスタックの深さ ([`ChatMessage::applied_undo_depth`]) は、以前の版で開いたときのために残してある。
//! 対象は決められない: 深さは、元に戻したあとの新しい編集にも同じ値が付き、ターンの途中で図面を
//! 読み込んだり元に戻したりすると、ターンの始めより浅くなる。
//!
//! 履歴はプロジェクトファイルの隣に`<stem>.chat.json`(整形JSON)として保存する。

use crate::{AgentError, AgentEvent, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// チャット履歴ファイルのフォーマット版(構造変更時に上げる)。
///
/// - `1`: 初版
/// - `2`: [`ChatMessage::turn_id`](ターン安定ID)を追加。旧版は読み込み時に
///   ターン境界からIDを採番して移行する([`assign_missing_turn_ids`])
pub const CHAT_FORMAT_VERSION: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    User,
    Assistant,
}

/// ターンの前後で挟んだEngineのrevision範囲。「元に戻す」は、この間に行った編集を対象にする。
///
/// undo/redoでもrevisionは進むため、`end - start`は「残っている編集の数」ではない。
/// 数は [`crate::DocBridge::live_agent_edits`] で数える。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AppliedRevisions {
    /// ターン開始時のrevision
    pub start: u64,
    /// ターン終了時のrevision
    pub end: u64,
}

impl AppliedRevisions {
    pub fn at(revision: u64) -> Self {
        Self {
            start: revision,
            end: revision,
        }
    }

    pub fn count(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }
}

/// ターンの前後で挟んだundoスタックの深さ。
///
/// 以前の版が巻き戻しの対象に使っていた値。いまは [`AppliedRevisions`] を使い、これは記録だけする。
/// ターンの途中で元に戻したり図面を読み込んだりすると、`end`が`start`より小さいこともある。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AppliedUndoDepth {
    /// ターン開始時のundoスタック深さ
    pub start: u64,
    /// ターン終了時のundoスタック深さ
    pub end: u64,
}

impl AppliedUndoDepth {
    pub fn at(depth: u64) -> Self {
        Self {
            start: depth,
            end: depth,
        }
    }

    pub fn count(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }
}

/// ある時点のドキュメント状態(revisionとundoスタック深さ)。
///
/// 両方を1回のロックで取れるよう、[`crate::DocBridge`]がまとめて返す。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DocState {
    pub revision: u64,
    pub undo_depth: u64,
}

impl DocState {
    pub fn new(revision: u64, undo_depth: u64) -> Self {
        Self {
            revision,
            undo_depth,
        }
    }
}

/// ツールの結果を会話に残す上限 (バイト)。超えた分は[`truncate_output`]で省く。
pub const MAX_TOOL_OUTPUT_BYTES: usize = 8 * 1024;

/// 1回のツール呼び出し(UIのツールチップ表示に使う)。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    /// CLIのtool_use_id
    pub id: String,
    pub tool: String,
    pub input: Value,
    pub finished: bool,
    pub is_error: bool,
    /// ツールが返した結果の先頭 ([`MAX_TOOL_OUTPUT_BYTES`]まで)。結果を返さないプロバイダ・旧履歴では`None`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    /// 結果全体の大きさ (バイト)。`output`より大きければ切り詰めてある
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_size: Option<u64>,
}

/// 応答を起きた順に並べたときの1区切り (画面はこの順に描く)。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MessageBlock {
    Text { text: String },
    /// 思考。`duration_ms`は最初の差分から最後の差分までの時間 (アプリが測る)
    Thinking {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        duration_ms: Option<u64>,
    },
    /// ツール呼び出し ([`ChatMessage::tool_calls`]の`id`を指す)
    Tool { id: String },
    /// このビルドが知らない種類のブロック (後の版で足された種類)。読み込みで会話ファイル全体を
    /// 捨てないために受け止めるだけで、画面には出さない
    #[serde(other)]
    Unknown,
}

/// 結果の先頭を[`MAX_TOOL_OUTPUT_BYTES`]以内で、UTF-8の文字の切れ目に合わせて返す。
pub fn truncate_output(output: &str) -> String {
    if output.len() <= MAX_TOOL_OUTPUT_BYTES {
        return output.to_string();
    }
    let mut end = MAX_TOOL_OUTPUT_BYTES;
    while !output.is_char_boundary(end) {
        end -= 1;
    }
    output[..end].to_string()
}

/// 会話中の1メッセージ。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatMessage {
    /// このメッセージが属するターンのID。
    ///
    /// 1ターン(ユーザー発話 + エージェント応答 + そのターンで入った編集)で共通。
    /// 巻き戻し([`crate::AgentManager::undo_turn`])はこのIDで対象を指す。
    /// メッセージ添字と違い、後続ターンの追記や履歴移行でズレない。
    ///
    /// `format_version`が1のチャット履歴には無いため、読み込み時に
    /// [`assign_missing_turn_ids`]がターン境界から採番する(nilのまま残らない)。
    #[serde(default)]
    pub turn_id: Uuid,
    pub role: Role,
    pub text: String,
    #[serde(default)]
    pub tool_calls: Vec<ToolCall>,
    /// ターン開始/終了時のEngine revision(「元に戻す」の対象の範囲)
    pub applied_revisions: AppliedRevisions,
    /// ターン開始/終了時のundoスタック深さ(以前の版のための記録)
    #[serde(default)]
    pub applied_undo_depth: AppliedUndoDepth,
    /// このターンのエージェント編集のうち、図面に残っている数。[`crate::AgentManager::conversations`]が
    /// 渡す時点の値を入れる。`None`はまだ数えていない。図面の側の状態なので、履歴ファイルには書かない
    /// ([`save_chat`])
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_edits: Option<u64>,
    #[serde(default)]
    pub error: Option<String>,
    /// ユーザー発言に付いた添付の名前・種類・大きさ (中身は保存しない)。
    /// 添付の無い発言では書き出さないので、添付以前のチャット履歴と同じ形のまま。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<crate::attachments::AttachmentMeta>,
    /// 起きた順の応答 (本文・思考・ツール)。この変更より前の履歴には無い (画面は旧表示にする)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<MessageBlock>,
    /// いま伸ばしている思考ブロックの開始時刻 (時間を測るためだけ。保存しない)
    #[serde(skip)]
    thinking_started_ms: Option<u64>,
}

impl ChatMessage {
    fn new(turn_id: Uuid, role: Role, text: String, state: DocState) -> Self {
        Self {
            turn_id,
            role,
            text,
            tool_calls: Vec::new(),
            applied_revisions: AppliedRevisions::at(state.revision),
            applied_undo_depth: AppliedUndoDepth::at(state.undo_depth),
            live_edits: None,
            error: None,
            attachments: Vec::new(),
            blocks: Vec::new(),
            thinking_started_ms: None,
        }
    }

    /// 本文の差分を最後の本文ブロックへ足す (最後が本文でなければ新しく作る)。
    fn push_text(&mut self, text: &str) {
        self.end_thinking();
        if let Some(MessageBlock::Text { text: last }) = self.blocks.last_mut() {
            last.push_str(text);
        } else {
            self.blocks.push(MessageBlock::Text { text: text.to_string() });
        }
    }

    /// 思考の差分を最後の思考ブロックへ足し、時間を測り直す (空の差分は無視)。
    fn push_thinking(&mut self, text: &str, now_ms: u64) {
        if text.is_empty() {
            return;
        }
        let started = *self.thinking_started_ms.get_or_insert(now_ms);
        let duration = Some(now_ms.saturating_sub(started));
        if let Some(MessageBlock::Thinking { text: last, duration_ms }) = self.blocks.last_mut() {
            last.push_str(text);
            *duration_ms = duration;
        } else {
            self.blocks.push(MessageBlock::Thinking { text: text.to_string(), duration_ms: duration });
        }
    }

    /// 思考ブロックを閉じる (次の思考は新しいブロックになり、時間も測り直す)。
    fn end_thinking(&mut self) {
        self.thinking_started_ms = None;
    }

    /// このターンの編集のうち、図面に残っている数。元に戻したターンは`0`。
    ///
    /// まだ数えていないターン ([`Self::live_edits`]が`None`) は、undo履歴の深さの増分で答える。
    pub fn applied_command_count(&self) -> u64 {
        self.live_edits.unwrap_or_else(|| self.applied_undo_depth.count())
    }

    pub fn has_edits(&self) -> bool {
        self.applied_command_count() > 0
    }

    /// ターン終了時点のドキュメント状態を記録する。
    pub fn finish_turn(&mut self, state: DocState) {
        self.applied_revisions.end = state.revision;
        self.applied_undo_depth.end = state.undo_depth;
        self.live_edits = None;
    }

    /// このターンの範囲を空にする。どの編集も指さなくなり、「元に戻す」の対象に戻ることもない。
    pub fn record_reverted(&mut self) {
        self.applied_undo_depth.end = self.applied_undo_depth.start;
        self.applied_revisions = AppliedRevisions::at(self.applied_revisions.start);
        self.live_edits = None;
    }
}

/// UNIXエポックからのミリ秒。システム時計が1970より前を指す異常時は`0`(=不明)。
fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// 1本の会話(CLIセッションと1:1)。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Conversation {
    pub id: Uuid,
    /// claude CLIのsession_id(`--resume`で継続する)
    pub session_id: Option<String>,
    pub messages: Vec<ChatMessage>,
    pub model: Option<String>,
    /// 最終更新時刻(unixミリ秒)。会話履歴の相対時刻表示に使う。
    ///
    /// この項目が無い旧`chat.json`は`0`になる。UI側は`0`を「時刻不明」として
    /// 扱い、相対時刻の表示を省く(1970年と表示させない)。
    #[serde(default)]
    pub updated_at: u64,
}

impl Default for Conversation {
    fn default() -> Self {
        Self::new()
    }
}

impl Conversation {
    pub fn new() -> Self {
        Self {
            id: Uuid::new_v4(),
            session_id: None,
            messages: Vec::new(),
            model: None,
            updated_at: now_millis(),
        }
    }

    /// 終わったターンの編集を「適用済み」ではなくする。図面を開き直したか置き換えたときに使う。
    /// アプリを再起動するとrevisionは数え直しになるので、残すと「元に戻す」が、開いたあとの別の編集を戻す。
    pub fn forget_edits(&mut self) {
        self.messages.iter_mut().for_each(ChatMessage::record_reverted);
    }

    /// 最終更新時刻を現在時刻にする。会話の内容が変わる操作は必ずこれを通す。
    pub fn touch(&mut self) {
        self.updated_at = now_millis();
    }

    /// ターンを開始する。ユーザー発話と、これから埋めるアシスタント応答を積む。
    ///
    /// `state`は送信直前のドキュメント状態。戻り値はこのターンの安定ID
    /// (巻き戻しの対象指定に使う)。2つのメッセージは同じIDを共有する。
    pub fn begin_turn(&mut self, prompt: &str, state: DocState) -> Uuid {
        self.begin_turn_with_attachments(prompt, Vec::new(), state)
    }

    /// [`Self::begin_turn`]の添付つき版 (ユーザー発言に添付の情報を残す)。
    pub fn begin_turn_with_attachments(
        &mut self,
        prompt: &str,
        attachments: Vec<crate::attachments::AttachmentMeta>,
        state: DocState,
    ) -> Uuid {
        self.touch();
        let turn_id = Uuid::new_v4();
        let mut user = ChatMessage::new(turn_id, Role::User, prompt.to_string(), state);
        user.attachments = attachments;
        self.messages.push(user);
        self.messages.push(ChatMessage::new(
            turn_id,
            Role::Assistant,
            String::new(),
            state,
        ));
        turn_id
    }

    /// ストリーム中のイベントを現在のターンへ反映する。
    ///
    /// `state`はイベント受信時点のドキュメント状態(ターン終了時の記録に使う)。
    pub fn apply_event(&mut self, event: &AgentEvent, state: DocState) {
        self.apply_event_at(event, state, now_millis());
    }

    /// [`Self::apply_event`]の時刻指定版 (思考の時間を測る時刻。テストで時刻を決めるため)。
    pub fn apply_event_at(&mut self, event: &AgentEvent, state: DocState, now_ms: u64) {
        self.touch();
        if let AgentEvent::SessionStarted { session_id } = event {
            self.session_id = Some(session_id.clone());
            return;
        }
        let Some(message) = self.current_turn_mut() else {
            return;
        };
        match event {
            AgentEvent::SessionStarted { .. } => {}
            AgentEvent::TextDelta { text } => {
                message.text.push_str(text);
                message.push_text(text);
            }
            AgentEvent::ThinkingDelta { text } => message.push_thinking(text, now_ms),
            AgentEvent::ToolUseStarted { id, tool, input } => {
                message.tool_calls.push(ToolCall {
                    id: id.clone(),
                    tool: tool.clone(),
                    input: input.clone(),
                    finished: false,
                    is_error: false,
                    output: None,
                    output_size: None,
                });
                message.end_thinking();
                message.blocks.push(MessageBlock::Tool { id: id.clone() });
            }
            AgentEvent::ToolUseFinished { id, tool, is_error, output } => {
                if let Some(call) = message
                    .tool_calls
                    .iter_mut()
                    .find(|c| c.id == *id || (id.is_empty() && c.tool == *tool && !c.finished))
                {
                    call.finished = true;
                    call.is_error = *is_error;
                    if let Some(output) = output {
                        call.output = Some(truncate_output(output));
                        call.output_size = Some(output.len() as u64);
                    }
                }
            }
            AgentEvent::TurnCompleted { result, .. } => {
                // デルタが来ない構成(--include-partial-messages無し)でも本文を埋める
                if message.text.is_empty() {
                    message.text = result.clone();
                    if !result.is_empty() {
                        message.push_text(result);
                    }
                }
                message.end_thinking();
                message.finish_turn(state);
            }
            // マネージャがターン確定後に合成するだけの通知。会話状態は既に更新済み
            AgentEvent::TurnApplied { .. } => {}
            AgentEvent::Error { message: err } => {
                message.error = Some(err.clone());
                message.end_thinking();
                message.finish_turn(state);
            }
        }
    }

    /// 進行中(または直近)のアシスタントメッセージ。
    pub fn current_turn_mut(&mut self) -> Option<&mut ChatMessage> {
        self.messages
            .iter_mut()
            .rev()
            .find(|m| m.role == Role::Assistant)
    }

    pub fn last_turn(&self) -> Option<&ChatMessage> {
        self.messages
            .iter()
            .rev()
            .find(|m| m.role == Role::Assistant)
    }

    /// ターンIDに対応するアシスタント応答の位置(無ければ`None`)。
    ///
    /// ユーザー発話も同じ`turn_id`を持つが、編集の記録はアシスタント応答側にある。
    pub fn turn_index(&self, turn_id: Uuid) -> Option<usize> {
        self.messages
            .iter()
            .position(|m| m.turn_id == turn_id && m.role == Role::Assistant)
    }

    /// ターンIDに対応するアシスタント応答。
    pub fn turn(&self, turn_id: Uuid) -> Option<&ChatMessage> {
        self.turn_index(turn_id).map(|i| &self.messages[i])
    }
}

/// チャット履歴ファイルの中身。
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ChatFile {
    format_version: u32,
    conversations: Vec<Conversation>,
}

/// プロジェクトファイルに対応するチャット履歴のパス(`<stem>.chat.json`)。
pub fn chat_path_for(project_path: &Path) -> PathBuf {
    project_path.with_extension("chat.json")
}

/// チャット履歴を整形JSONで保存する(同ディレクトリの一時ファイル→renameでアトミックに)。
///
/// 残っている編集の数は書かず、編集が残っていないターンは範囲を空にして書く (以前の版は、範囲だけを
/// 見て「元に戻す」を出すため)。
pub fn save_chat(path: &Path, conversations: &[Conversation]) -> Result<()> {
    let mut conversations = conversations.to_vec();
    for message in conversations.iter_mut().flat_map(|c| &mut c.messages) {
        if message.live_edits.take() == Some(0) {
            message.record_reverted();
        }
    }
    let file = ChatFile {
        format_version: CHAT_FORMAT_VERSION,
        conversations,
    };
    crate::write_atomic(path, &serde_json::to_string_pretty(&file)?)
}

/// チャット履歴を読み込む。ファイルが無ければ空(新規プロジェクト)。
///
/// このビルドより新しい`format_version`のファイルは、黙って読み違えるより
/// 明示エラーにする(未知フィールドを落として上書き保存する事故を防ぐ)。
pub fn load_chat(path: &Path) -> Result<Vec<Conversation>> {
    let json = match std::fs::read_to_string(path) {
        Ok(json) => json,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let file: ChatFile = serde_json::from_str(&json)?;
    if file.format_version > CHAT_FORMAT_VERSION {
        return Err(AgentError::UnsupportedChatFormat {
            found: file.format_version,
            supported: CHAT_FORMAT_VERSION,
        });
    }
    let mut conversations = file.conversations;
    // format_version 1にはturn_idが無い(移行)。版が新しくても手編集等で欠けていれば同様に補う
    assign_missing_turn_ids(&mut conversations);
    Ok(conversations)
}

/// 履歴ファイルから`ids`の会話を除いて書き直す。
///
/// ファイルに書いてある内容から引くだけなので、まだ保存していない会話は書き足さない。
/// 除くものが無ければ何も書かない (無いファイルを作らない)。読めないファイル (新しい版を含む) は
/// 上書きしない。
pub fn remove_from_chat(path: &Path, ids: &[Uuid]) -> Result<()> {
    let mut conversations =
        load_chat(path).map_err(|e| AgentError::ChatHistoryRead(e.to_string()))?;
    let before = conversations.len();
    conversations.retain(|c| !ids.contains(&c.id));
    if conversations.len() == before {
        return Ok(());
    }
    save_chat(path, &conversations).map_err(|e| AgentError::ChatHistoryWrite(e.to_string()))
}

/// `turn_id`を持たないメッセージへ、ターン境界からIDを採番する(旧フォーマットの移行)。
///
/// ターンの切れ目は「アシスタント応答(または会話の先頭)の次に来るユーザー発話」。
/// 同じターンのメッセージには同じIDを与えるので、移行後の履歴でもターン単位の
/// 巻き戻しがそのまま効く。既にIDを持つメッセージには触れない。
fn assign_missing_turn_ids(conversations: &mut [Conversation]) {
    for conversation in conversations {
        let mut current: Option<Uuid> = None;
        let mut previous_role: Option<Role> = None;
        for message in &mut conversation.messages {
            if message.turn_id.is_nil() {
                let starts_turn = message.role == Role::User && previous_role != Some(Role::User);
                message.turn_id = match current {
                    Some(id) if !starts_turn => id,
                    _ => Uuid::new_v4(),
                };
            }
            current = Some(message.turn_id);
            previous_role = Some(message.role);
        }
    }
}
