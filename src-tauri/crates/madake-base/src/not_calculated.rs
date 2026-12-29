//! 直流と交流の計算の結果に載せる、計算していない部品の一覧と理由、状態が安定しない接点。

use serde::Serialize;

use crate::EntityId;

/// 部品を計算していない理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SkipReason {
    /// 電流も消費電力も分からない。
    NoCurrent,
    /// 力率が分からず、消費電力から電流を計算できない (交流)。
    NoPowerFactor,
    /// 計算できる電源につながっていない。
    NotFed,
    /// 電源の値を読み取れない。
    UnreadableSupply,
    /// 交流の電源につながり、交流の計算でも扱っていない。
    Alternating,
    /// 開いている接点か開閉器の先にある (交流)。
    OpenContact,
    /// そのほか (理由は `message`)。
    Other,
}

/// 計算していない部品1つ。
#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct NotCalculated {
    pub entity_id: EntityId,
    pub reference: String,
    pub symbol_id: String,
    pub reason: SkipReason,
    /// 値を読み取れない電源の参照記号 (1つに決まるとき)。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub supply: Option<String>,
    /// `reason` だけでは足りないときの説明の文。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<crate::lang::Text>,
}

/// 接点の状態が安定しなかったこと。
#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct UnstableContacts {
    /// 解いた回数 (表示しているのは最後の解)。
    pub passes: usize,
    /// 状態が変わり続けた機器 (参照記号順)。
    pub devices: Vec<UnstableDevice>,
}

#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct UnstableDevice {
    pub reference: String,
    /// コイルのシンボル。
    pub entity_id: EntityId,
}

/// 参照記号順に並べる。
pub(crate) fn sort(list: &mut [NotCalculated]) {
    list.sort_by(|a, b| crate::natural::natural_cmp(&a.reference, &b.reference).then(a.entity_id.cmp(&b.entity_id)));
}
