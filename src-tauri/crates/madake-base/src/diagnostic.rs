//! 検証結果の型。どの層のモジュールも指摘を返せるように、モデル層に置く (判定は [`crate::verify`])。

use serde::{Deserialize, Serialize};

use crate::model::{EntityId, SheetId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// 検証結果の1件。UIは`entity_ids`で該当エンティティを選択・ズームする。
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Diagnostic {
    pub severity: Severity,
    /// 安定ID (例: "erc.unconnected_pin")。
    pub code: String,
    pub message: crate::lang::Text,
    pub sheet_id: SheetId,
    pub entity_ids: Vec<EntityId>,
}

impl crate::lang::Localize for Diagnostic {
    fn localize(&mut self, lang: crate::lang::Lang) {
        self.message.localize(lang);
    }
}
