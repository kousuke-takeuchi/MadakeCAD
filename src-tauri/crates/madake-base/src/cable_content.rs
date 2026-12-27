//! ケーブルのデバイスが持つ内容の型 (保存するデータ)。内容の扱いは[`crate::cable_device`]。

use serde::{Deserialize, Serialize};

use crate::model::CableShield;

/// ケーブルをデバイスとして持つ形式の版。コードの中の版番号はここだけに書く。
pub const CABLE_DEVICE_FORMAT: u32 = 43;

/// ケーブルの内容。型番はデバイスの先頭の部品が持つ。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, schemars::JsonSchema)]
pub struct CableContent {
    /// 芯数 (シールドのドレインは数えない)。
    pub core_count: usize,
    /// ケーブル全体の線径 sq (0 = 未設定)。
    #[serde(default)]
    pub sq: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length_m: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shield: Option<CableShield>,
    /// 芯の表。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cores: Vec<CoreDef>,
    /// 芯の表を部品か利用者が定めたか。定めていない表は、図面の芯を集めたもの。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub defined: bool,
}

/// 芯の表の1本。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, schemars::JsonSchema)]
pub struct CoreDef {
    /// 芯の呼び (例 "1"、"SH")。
    pub key: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub color: String,
    /// 芯の線径 sq (未指定はケーブルの線径)。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sq: Option<f64>,
}
