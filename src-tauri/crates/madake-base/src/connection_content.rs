//! 図面ファイルに保存する接続のデータの型。振る舞いは [`crate::connection_data`]。

use serde::{Deserialize, Serialize};

use crate::model::{EntityId, LengthSource};

/// 接続のデータを持つ形式の版。コードの中の版番号はここだけに書く。
pub const CONNECTION_DATA_FORMAT: u32 = 41;

/// 端子。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, schemars::JsonSchema)]
pub struct EndRef {
    /// 端子を描くシンボル。
    pub entity: EntityId,
    /// シンボルのピン番号 (端子番号を振り直しても変わらない)。
    pub pin: String,
    /// 接続点が2つある端子の、シンボル定義の順で何番目か。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<u8>,
    /// ポートの接点。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact: Option<String>,
}

/// 接続1件の鍵 (両端の端子)。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, schemars::JsonSchema)]
pub struct ConnectionKey {
    pub a: EndRef,
    pub b: EndRef,
}

/// 端末処理の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EndKind {
    #[default]
    None,
    Ferrule,
    TwinFerrule,
    Ring,
    Fork,
    Pin,
    Other,
}

/// 電線の端の処理。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, schemars::JsonSchema)]
pub struct EndTreatment {
    pub kind: EndKind,
    /// 端子の型番。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub part_no: String,
    /// ストリップ長 (mm)。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strip_mm: Option<f64>,
}

/// 接続1件に記録する内容。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, schemars::JsonSchema)]
pub struct ConnectionData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length_m: Option<f64>,
    #[serde(default, skip_serializing_if = "is_manual")]
    pub length_source: LengthSource,
    /// 鍵の`a`の端の処理。無ければルールの提案。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub a_end: Option<EndTreatment>,
    /// 鍵の`b`の端の処理。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b_end: Option<EndTreatment>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// 接続ごとに採番する書式の線番 (線番の表のid)。線番のコマンドだけが書き換える。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<crate::wire_number::WireNumberId>,
}

fn is_manual(source: &LengthSource) -> bool {
    *source == LengthSource::Manual
}

impl ConnectionData {
    pub fn is_empty(&self) -> bool {
        self.length_m.is_none()
            && self.a_end.is_none()
            && self.b_end.is_none()
            && self.note.trim().is_empty()
            && self.number.is_none()
    }
}

/// 保存する1件。[`Project::connection_data`] は鍵の順に並ぶ。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct ConnectionDataEntry {
    pub key: ConnectionKey,
    pub data: ConnectionData,
}

/// 端末処理のルール。上から順に、線径の範囲と端子の種類が合う最初のものを使う。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, schemars::JsonSchema)]
pub struct TerminationRule {
    /// 線径 (sq) の下限。無ければ制限なし。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sq_min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sq_max: Option<f64>,
    /// 端子台の端子の種類 (部品DBの`terminal_kind`)。空ならすべての端子。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub terminal_kind: String,
    pub treatment: EndTreatment,
}

/// 接続順を持つ形式の版。コードの中の版番号はここだけに書く。
pub const NET_SEQUENCE_FORMAT: u32 = 42;

/// 1つのネットの接続順 (接続の順に並べた端子)。[`Project::net_sequences`](crate::model::Project::net_sequences)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct NetSequence {
    pub ends: Vec<EndRef>,
}
