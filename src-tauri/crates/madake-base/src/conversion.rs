//! 古い形式のファイルを開いたときの知らせ (デザイン: 画面37)。変換の段 ([`crate::io`]) が出し、
//! 開いた操作の結果 ([`crate::command::Patch`]) が運ぶ。図面には保存しない。

use serde::{Deserialize, Serialize};

use crate::lang::Text;

/// 知らせの種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NoteKind {
    /// 利用者の確認や入力が必要。
    NeedsCheck,
    /// 変換で変わったこと。操作は不要。
    Changed,
}

/// 変換の段が出す知らせ1件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub kind: NoteKind,
    pub message: Text,
}

impl Note {
    pub fn check(message: impl Into<Text>) -> Self {
        Note { kind: NoteKind::NeedsCheck, message: message.into() }
    }

    pub fn changed(message: impl Into<Text>) -> Self {
        Note { kind: NoteKind::Changed, message: message.into() }
    }
}

/// 開いたファイルを新しい形式に変換したこと。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Conversion {
    /// [`crate::command::Patch::notes`]の各行の種類 (同じ順)。
    pub note_kinds: Vec<NoteKind>,
    /// 最初の保存で古いファイルを残す名前。写しを作らないときはNone。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_copy: Option<String>,
}
