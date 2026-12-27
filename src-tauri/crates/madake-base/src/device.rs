//! 機器表の型 (設計 `2026-12-25-device-model-design.md`)。モデル層なので、ほかの層に依存しない。
//! 機器表を保つ処理は [`crate::device_table`] にある。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// 機器のid。
pub type DeviceId = Uuid;

/// 機器表を持つ形式の版。コードの中の版番号はここだけに書く ([`crate::model::FORMAT_VERSION`] と変換の表が参照する)。
/// 変えるときは、変換の表と`FORMAT_VERSION`の説明の並び、`docs/internal/data-model.md`、
/// `docs/10-automation-api(.ja).md`も合わせる (計画書 `2026-12-27-device-table.md` の一覧)。
pub const DEVICE_TABLE_FORMAT: u32 = 36;
/// 接点が端子番号を持つ形式の版 ([`crate::device_function`])。コードの中の版番号はここだけに書く。
pub const DEVICE_FUNCTION_FORMAT: u32 = 37;

/// かみ合わせの組の、差し込む側の機能の鍵。
pub const PLUG_FUNCTION: &str = "plug";
/// かみ合わせの組の、受ける側の機能の鍵。
pub const SOCKET_FUNCTION: &str = "socket";

/// 機器の参照の書き方 (プロジェクト単位)。段階1は`Plain`だけ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TagStyle {
    /// `product`だけを書く (`K1`)。
    #[default]
    Plain,
    /// `=function+location-product`を書く。
    Aspects,
}

/// 機器の参照記号 (IEC 81346の3つの側面)。同じ機器かどうかは3つの組で決まる。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema)]
pub struct DeviceTag {
    /// "=" (機能)。空でもよい。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub function: String,
    /// "+" (場所)。空でもよい。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub location: String,
    /// "-" (製品)。図面の参照記号にあたる。
    pub product: String,
}

/// 機器の部品1つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct DevicePart {
    /// 型番、または値 (抵抗値など)。
    pub part_no: String,
    pub quantity: u32,
}

/// 機器の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DeviceKind {
    #[default]
    General,
    Relay,
    Contactor,
    Breaker,
    Switch,
    TerminalStrip,
    Connector,
    Cable,
    PlcModule,
    Block,
}

/// 機能の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FunctionKind {
    Coil,
    ContactNo,
    ContactNc,
    ContactCo,
    MainPole,
    Terminal,
    Pin,
    Whole,
}

/// 機能がどこから来たか。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FunctionOrigin {
    Part,
    Manual,
    #[default]
    Generated,
}

/// 機器の機能1つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Function {
    /// 機器の中で一意の鍵。
    pub key: String,
    pub kind: FunctionKind,
    /// 実際の端子番号 (シンボルのピン順)。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terminals: Vec<String>,
    #[serde(default)]
    pub origin: FunctionOrigin,
}

/// 機器。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Device {
    pub id: DeviceId,
    pub tag: DeviceTag,
    /// trueなら自動の採番し直しで参照記号を変えない。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tag_fixed: bool,
    #[serde(default)]
    pub kind: DeviceKind,
    /// 先頭が主な部品。無いこともある。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<DevicePart>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attrs: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub functions: Vec<Function>,
    /// この図面で入力した電気特性 (v38、[`crate::electrical`])。部品DBの値はシンボルの属性が持つ。
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub electrical: crate::electrical_data::Ratings,
    /// 種類ごとの内容 (v40、端子台は[`crate::strip`])。
    #[serde(default, skip_serializing_if = "crate::strip_content::DeviceContent::is_none")]
    pub content: crate::strip_content::DeviceContent,
}

/// シンボル1個の機器の指し先 (元に戻すときに使う)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct DeviceLink {
    pub sheet_id: Uuid,
    pub entity_id: Uuid,
    #[serde(default)]
    pub device: Option<DeviceId>,
    #[serde(default)]
    pub function: Option<String>,
}
