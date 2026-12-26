//! プロジェクトに保存するPLC I/O図面の生成設定と属性キー。モデル層に置く (生成は [`crate::plc`])。

use serde::{Deserialize, Serialize};

/// ラダーの形式 (生成設定。ACADE「Spreadsheet to PLC I/O Utility」のSetupと同じ2択)。
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum LadderStyle {
    /// 縦バス+横ラング (既定。JIS慣行)。I/O点は上から下へ並ぶ。
    #[default]
    VerticalBus,
    /// 横バス+縦ラング。I/O点は左から右へ並び、モジュールはバスの下に横倒しで置く。
    HorizontalBus,
}

/// モジュールの配置方針 (生成設定)。同居先は**最後に生成したI/Oページ**
/// (同じラダー形式・同じラング間隔のもの)。
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum ModulePlacement {
    /// モジュールごとに新しいラダー (既定)。必ず新しいページから始める。
    #[default]
    NewLadder,
    /// 前のページの残りのラングにモジュールが丸ごと入るときだけ同居させる。入らなければ新しいページ。
    ShareIfFits,
    /// 前のページの残りのラングに詰め、入らない分は分割の単位 ([`PlcSheetOptions::split_unit`])
    /// で次のページへ送る (1ページに収まらない大きなモジュールも複数ページに分ける)。
    ShareOrSplit,
}

/// 分割の単位の既定 (点)。コモン端子の区切り (8点) に合わせる。
pub const DEFAULT_SPLIT_UNIT: usize = 8;

fn default_split_unit() -> usize {
    DEFAULT_SPLIT_UNIT
}

/// I/O図面の生成設定 (デザイン「生成設定ダイアログ」「M4残りデザイン③」準拠)。
/// 「この設定をプロジェクトに保存」すると [`crate::model::Project::plc_generate`] に入る。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct PlcSheetOptions {
    /// ラング間隔 (mm)。2.5mmグリッドの正の倍数。
    pub rung_spacing_mm: f64,
    /// 新しいページの先頭で空けるラング位置の数 (図枠の上や注記のためのスペース)。
    pub start_skip: usize,
    pub ladder_style: LadderStyle,
    pub placement: ModulePlacement,
    /// [`ModulePlacement::ShareOrSplit`] でモジュールを分けるときの単位 (点)。1以上。
    #[serde(default = "default_split_unit")]
    pub split_unit: usize,
}

impl Default for PlcSheetOptions {
    fn default() -> Self {
        Self {
            rung_spacing_mm: DEFAULT_RUNG_SPACING_MM,
            start_skip: 0,
            ladder_style: LadderStyle::default(),
            placement: ModulePlacement::default(),
            split_unit: DEFAULT_SPLIT_UNIT,
        }
    }
}

/// 既定のラング間隔 (mm)。
pub const DEFAULT_RUNG_SPACING_MM: f64 = 10.0;

/// 分割片の「← /N から」の文字と、その指すシート (`"シートid/文字のid"`)。
/// シートの番号が変わったときに文字を書き直すために使う (`crate::plc::continuation_note_updates`)。
pub const PLC_PREV_NOTE_ATTR: &str = "plc_prev_note";
/// 同じく「続き → /N」の文字とシート。
pub const PLC_NEXT_NOTE_ATTR: &str = "plc_next_note";
