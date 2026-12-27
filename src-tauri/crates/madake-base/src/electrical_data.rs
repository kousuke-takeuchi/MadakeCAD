//! 型付きの電気特性の保存データ (モデル層)。読み取りと検査は [`crate::electrical`]。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// 型付きの電気データを持つ形式の版。版番号はここだけに書く。
pub const ELECTRICAL_DATA_FORMAT: u32 = 38;


/// 許容電流の表。今は1つだけ。
pub const AMPACITY_TABLE: &str = "pvc_60c";


/// 電圧の指定がない電源の電圧 (V) の既定値。
pub const DEFAULT_SOURCE_VOLTAGE: f64 = 24.0;

/// 電気特性の項目。JSONと属性の名前は snake_case。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Field {
    System,
    RatedV,
    RatedA,
    RatedW,
    PowerFactor,
    VMin,
    Duty,
    CoilV,
    CoilSystem,
    CoilA,
    ContactA,
    PickupRatio,
    DropoutRatio,
    ProtectiveKind,
    Poles,
    BreakingKa,
    Curve,
    NominalV,
    FrequencyHz,
    ShortCircuitKa,
    RIntOhm,
    IMaxA,
    VOut,
    IOutA,
    VInMin,
    VInMax,
    ILimitA,
    Eta,
    PrimaryV,
    SecondaryV,
    RatedVa,
    ImpedancePct,
    ResistanceOhm,
}

/// 項目の値。数は基本単位 (A, V, W, Ω, Hz, VA)。`*_ka`はkA、割合は0〜1。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(untagged)]
pub enum RatingValue {
    Number(f64),
    Text(String),
}

/// 項目ごとの値。
pub type Ratings = BTreeMap<Field, RatingValue>;

/// プロジェクトに保存する電気の設定。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct ElectricalSettings {
    /// 許容電流の表の名前。今は [`AMPACITY_TABLE`] だけ。
    pub ampacity_table: String,
    /// 許容電流に掛ける低減係数 (0 より大きく 1 以下)。
    pub reduction_factor: f64,
    /// 電圧降下の限度 (電源電圧に対する %)。
    pub voltage_drop_percent: f64,
    /// 電圧の指定がない電源の電圧 (V)。
    pub default_source_voltage: f64,
}

impl Default for ElectricalSettings {
    fn default() -> Self {
        Self {
            ampacity_table: AMPACITY_TABLE.into(),
            reduction_factor: 1.0,
            voltage_drop_percent: 3.0,
            default_source_voltage: DEFAULT_SOURCE_VOLTAGE,
        }
    }
}


impl ElectricalSettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
