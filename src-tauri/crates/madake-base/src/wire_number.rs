//! 線番の表の型 (保存されるデータ)。表の読み書きは [`crate::number_table`] が行う。
//!
//! 線番は「オブジェクト」で、プロジェクトの表 ([`crate::model::Project::wire_numbers`]) に1件ずつ持ち、
//! 配線 ([`crate::model::Wire::number`]) はその id を指す。文字と状態の正はこの表だけで、
//! 配線の `net` / `net_fixed` は表から写した読み取り用の値 (ファイルには書かない)。

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// 線番の表のid。
pub type WireNumberId = Uuid;

/// 線番の状態。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WireNumberState {
    /// 自動採番が発行した。次の採番で置き換わることがある。
    Auto,
    /// 人が入力した。
    Manual,
    /// 発行済み (確定)。どの採番でも変わらない。
    Issued,
}

impl WireNumberState {
    /// ネットに2つ以上の線番があるときの優先順 (小さいほうが勝つ)。
    pub fn priority(self) -> u8 {
        match self {
            Self::Issued => 0,
            Self::Manual => 1,
            Self::Auto => 2,
        }
    }
}

/// 線番1件。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct WireNumberEntry {
    pub id: WireNumberId,
    /// 図面と電線に印字する文字 (前後の空白なし、空でない)。
    pub text: String,
    pub state: WireNumberState,
    /// 発行順 (プロジェクト内の通し番号)。同じ状態の線番が1つのネットにあるとき、小さいほうが勝つ。
    pub seq: u64,
}

impl WireNumberEntry {
    pub fn rank(&self) -> (u8, u64) {
        (self.state.priority(), self.seq)
    }

    pub fn reference(&self) -> NumberRef {
        NumberRef { id: self.id, rank: Some(self.rank()) }
    }
}

/// 配線が指す線番。JSONではidの文字列だけ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(transparent)]
pub struct NumberRef {
    pub id: WireNumberId,
    /// 表から写した優先順 ([`WireNumberEntry::rank`])。ネットリストが図面だけで勝ちの線番を選ぶのに使う。
    #[serde(skip)]
    pub rank: Option<(u8, u64)>,
}

/// 線番に関する配線の項目の控え (元に戻すため)。
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct WireNumberFields {
    pub sheet_id: Uuid,
    pub wire_id: Uuid,
    #[serde(default)]
    pub net: Option<String>,
    #[serde(default)]
    pub net_fixed: bool,
    #[serde(default)]
    pub number: Option<NumberRef>,
    #[serde(default)]
    pub net_name: Option<String>,
}

/// 線番の表の1件の控え (元に戻すため)。`entry` が無ければ表から消す。
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct WireNumberSlot {
    pub id: WireNumberId,
    #[serde(default)]
    pub entry: Option<WireNumberEntry>,
}
