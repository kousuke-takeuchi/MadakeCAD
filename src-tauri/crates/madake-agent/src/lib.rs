//! madake-agent: MadakeCADのAIエージェント基盤。
//!
//! 1ターンの実行は [`backend::AgentBackend`] という共通の形にしてあり、実装は2つ:
//!
//! - [`ClaudeCodeCliBackend`]: ローカルのClaude Code CLIをヘッドレス
//!   (`--output-format stream-json`)で起動する。図面の編集はCLIが内蔵MCPサーバー
//!   (9310)のツールを呼ぶことで行われる
//! - [`AnthropicApiBackend`]: Anthropic Messages APIへ直接つなぐ(APIキーはOSキー
//!   チェーン)。ツールは [`tools::ToolBridge`] 経由で内蔵MCPサーバーを呼ぶ
//! - [`CopilotCliBackend`]: ローカルのGitHub Copilot CLIを起動する(認証はCopilot自身)
//! - [`OpenAiCompatBackend`]: OpenAI互換のChat Completions API(OpenAI/xAI/OpenRouter/
//!   **ローカルのOllama**)。URL+モデル名で切り替える
//! - [`GeminiBackend`]: Google Gemini API(APIキーはOSキーチェーン)。ツールは
//!   [`tools::ToolBridge`] 経由で内蔵MCPサーバーを呼ぶ
//!
//! どちらの経路でも図面の編集はmadake-coreのCommandエンジンを通り、出力は同じ
//! [`events::AgentEvent`] のストリームになる(UIは違いを知らない)。

pub mod anthropic;
pub mod attachments;
pub mod backend;
pub mod conversation;
pub mod copilot_cli;
pub mod copilot_events;
pub mod events;
pub mod gemini;
pub mod knowledge;
pub mod manager;
pub mod openai_compat;
pub mod secrets;
pub mod settings;
pub mod tools;

/// アプリ内エージェントのCLIがMCPへ送る、この起動のインスタンスidのヘッダ名。
///
/// アプリが強制終了・再起動しても子プロセスのCLIは残ることがあり、同じポートの新しい
/// アプリへつなぎ直して編集を書き込んでしまう。idが今の起動と違う接続はMCP側で断る。
pub const INSTANCE_HEADER: &str = "x-madake-instance";

pub use anthropic::{AnthropicApiBackend, ANTHROPIC_API_BASE, DEFAULT_API_MODEL};
pub use attachments::{Attachment, AttachmentInput, AttachmentMeta};
pub use backend::{AgentBackend, ClaudeCodeCliBackend, DetectResult, HistoryMessage, TurnRequest};
pub use conversation::{
    chat_path_for, load_chat, remove_from_chat, save_chat, AppliedRevisions, AppliedUndoDepth, ChatMessage,
    Conversation, DocState, Role, ToolCall,
};
pub use copilot_cli::{CopilotCliBackend, DEFAULT_COPILOT_MODEL};
pub use copilot_events::{parse_copilot_events, CopilotParser};
pub use events::{parse_stream_events, parse_stream_line, AgentEvent, StreamParser, Usage};
pub use gemini::{GeminiBackend, DEFAULT_GEMINI_BASE_URL, DEFAULT_GEMINI_MODEL};
pub use knowledge::{docs_dir, docs_guide, standards_text, system_prompt};
pub use manager::{AgentManager, ConversationEvent, DocBridge, RevertError, RevertReport};
pub use openai_compat::{OpenAiCompatBackend, DEFAULT_OPENAI_BASE_URL, OLLAMA_BASE_URL};
pub use settings::{load_settings, save_settings, settings_path, AgentProvider, AppSettings};
pub use tools::{ToolBridge, ToolDef, ToolOutcome};

/// madake-agentのエラー。
#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error("CLIが見つかりません: {0}")]
    NotFound(String),
    #[error("CLIの起動に失敗しました: {0}")]
    Spawn(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error(
        "このビルドが対応していないチャット履歴フォーマット版です: {found} (対応: {supported}以下)"
    )]
    UnsupportedChatFormat { found: u32, supported: u32 },
    #[error("この会話は送信中です")]
    Busy,
    /// 削除の前に履歴ファイルを読めない (壊れている・新しい版・権限)。画面はこの前置きで見分ける。
    #[error("会話の履歴ファイルを読み込めません: {0}")]
    ChatHistoryRead(String),
    /// 削除を反映した履歴ファイルを書けない。画面はこの前置きで見分ける。
    #[error("会話の履歴ファイルに書き込めません: {0}")]
    ChatHistoryWrite(String),
    /// 添付を送れない (種類・大きさ・件数、またはモデルが読めない種類)。
    #[error("添付を送れません: {0}")]
    Attachment(String),
    #[error("会話が見つかりません: {0}")]
    NoConversation(uuid::Uuid),
    #[error("ターンが見つかりません: {0}")]
    UnknownTurn(uuid::Uuid),
    #[error("このターンには巻き戻せる編集がありません(既に巻き戻し済みです): {0}")]
    TurnNotApplied(uuid::Uuid),
    #[error(
        "このターンの編集は現在の図面と衝突するため巻き戻せません: {turn_id} \
         (図面は変更していません: {detail})"
    )]
    TurnConflict { turn_id: uuid::Uuid, detail: String },
    #[error("ドキュメント操作に失敗しました: {0}")]
    Doc(String),
    #[error("設定ファイルの場所を特定できません(ホームディレクトリが不明です)")]
    NoSettingsPath,
    #[error(
        "Anthropic APIキーが設定されていません(設定 > エージェント でAPIキーを入力してください)"
    )]
    NoApiKey,
    #[error("APIキーが空です")]
    EmptyApiKey,
    #[error(
        "OpenAI互換APIのAPIキーが設定されていません(設定 > エージェント でAPIキーを入力するか、\
         URLをローカルのOllamaへ変えてください)"
    )]
    NoOpenAiKey,
    #[error(
        "OpenAI互換APIのモデル名が設定されていません(設定 > エージェント の「モデル」に、\
         接続先で使えるモデル名を入力してください)"
    )]
    NoOpenAiModel,
    #[error("Gemini APIキーが設定されていません(設定 > エージェント でAPIキーを入力してください)")]
    NoGeminiKey,
    #[error(
        "Geminiのモデル名が設定されていません(設定 > エージェント の「モデル」に、\
         使うGeminiのモデル名を入力してください)"
    )]
    NoGeminiModel,
    #[error("OSのキーチェーンを利用できません: {0}")]
    Keychain(String),
}

pub type Result<T> = std::result::Result<T, AgentError>;

/// 一時ファイル→renameでアトミックに書き出す。
///
/// 途中で失敗しても、書きかけの内容で既存ファイルを壊さない。renameを同一
/// ファイルシステム内に閉じるため、一時ファイルは保存先と同じ親ディレクトリへ置く。
pub(crate) fn write_atomic(path: &std::path::Path, contents: &str) -> Result<()> {
    let dir = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| std::path::Path::new("."));
    let temp = dir.join(format!(".{}.tmp", uuid::Uuid::new_v4()));
    if let Err(e) = std::fs::write(&temp, contents) {
        let _ = std::fs::remove_file(&temp);
        return Err(e.into());
    }
    if let Err(e) = std::fs::rename(&temp, path) {
        let _ = std::fs::remove_file(&temp);
        return Err(e.into());
    }
    Ok(())
}
