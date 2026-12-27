//! 端子台の機器が持つ内容の型 (保存するデータ)。内容の扱いは[`crate::strip`]。

use serde::{Deserialize, Serialize};

/// 端子台の内容を機器が持つ形式の版。コードの中の版番号はここだけに書く。
pub const STRIP_FORMAT: u32 = 40;
/// 機器の種類ごとの内容。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DeviceContent {
    #[default]
    None,
    TerminalStrip(StripContent),
    Cable(crate::cable_content::CableContent),
}

impl DeviceContent {
    pub fn is_none(&self) -> bool {
        matches!(self, DeviceContent::None)
    }

    pub fn strip(&self) -> Option<&StripContent> {
        match self {
            DeviceContent::TerminalStrip(s) => Some(s),
            DeviceContent::None | DeviceContent::Cable(_) => None,
        }
    }

    pub fn cable(&self) -> Option<&crate::cable_content::CableContent> {
        match self {
            DeviceContent::Cable(c) => Some(c),
            _ => None,
        }
    }
}

/// 端子台の内容。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, schemars::JsonSchema)]
pub struct StripContent {
    /// 番号を指定した端子。載っていない端子の番号は鍵と同じ。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terminals: Vec<StripTerminal>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub jumpers: Vec<StripJumper>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accessories: Vec<StripAccessory>,
    #[serde(default)]
    pub sides: StripSides,
}

/// 端子の番号。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct StripTerminal {
    /// 端子の鍵 (極の番号と段記号。例 `"3"`, `"3a"`)。
    pub key: String,
    pub number: String,
}

/// ジャンパの種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum JumperKind {
    #[default]
    Bar,
    Wire,
    Plug,
}

/// ジャンパ1本。`to`が空のものは読めなかった指定で、`from`は指定を書いたシンボルの端子、`text`は指定の文字。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema)]
pub struct StripJumper {
    /// 端子の鍵。
    pub from: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub to: String,
    #[serde(default)]
    pub kind: JumperKind,
    /// 書いたとおりの指定 (端子番号どおりの書き方と違うときだけ)。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// 前の版では無効だった指定 (隣り合わない端子、多段端子台の段記号の無い番号)。つながず、指摘する。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rejected: bool,
}

/// 付属品1個。`kind`が無いものは読めなかった指定で、`before`は指定を書いたシンボルの端子。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema)]
pub struct StripAccessory {
    /// この端子の直前に入る (鍵)。Noneは端子台の末尾。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<AccessoryKind>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub part_no: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// シンボルの左右 (回転・反転する前の向き)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PinSide {
    #[default]
    Left,
    Right,
}

impl PinSide {
    pub fn as_str(self) -> &'static str {
        match self {
            PinSide::Left => "left",
            PinSide::Right => "right",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "left" => Some(PinSide::Left),
            "right" => Some(PinSide::Right),
            _ => None,
        }
    }
}

/// 端子の内部側・外部側の決め方。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema)]
pub struct StripSides {
    /// 内部側にするシンボルの側。まだ決まっていなければ、置いた向きで用紙の左 (上) にある側。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal: Option<PinSide>,
    /// 内外を入れ替える端子の鍵。端子台に無い番号の指定は`?番号`で残す。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub swapped: Vec<String>,
}

/// 端子台の付属品の種別 (spec §1.1 の3種だけ。EPLANの端子台アクセサリと同じ分類)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AccessoryKind {
    /// エンドブラケット (端子台の両端の固定金具)。
    EndBracket,
    /// 仕切り板 (端子の間の絶縁板)。
    Partition,
    /// エンドプレート (端子台の端を覆う板)。
    EndPlate,
}

impl AccessoryKind {
    /// 属性の書式で使う語 (`end_bracket` / `partition` / `end_plate`)。
    pub fn as_str(self) -> &'static str {
        match self {
            AccessoryKind::EndBracket => "end_bracket",
            AccessoryKind::Partition => "partition",
            AccessoryKind::EndPlate => "end_plate",
        }
    }
    /// 帳票に出す名前。
    pub fn label(self) -> &'static str {
        match self {
            AccessoryKind::EndBracket => "エンドブラケット",
            AccessoryKind::Partition => "仕切り板",
            AccessoryKind::EndPlate => "エンドプレート",
        }
    }
    pub(crate) fn parse(s: &str) -> Option<Self> {
        match s {
            "end_bracket" => Some(AccessoryKind::EndBracket),
            "partition" => Some(AccessoryKind::Partition),
            "end_plate" => Some(AccessoryKind::EndPlate),
            _ => None,
        }
    }
}
