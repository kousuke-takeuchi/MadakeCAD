//! タイマ (時間で接点が切り替わる機器、画面47)。コイルと接点はリレーと同じ扱いで、限時接点だけが
//! 遅延の区分 ([`Delay`]) を持つ。遅延のない接点は、既存のリレー接点を同じ参照記号で置く。

use serde::{Deserialize, Serialize};

/// 機能に遅延の区分を持たせたプロジェクト形式の版。
pub const TIMER_DELAY_FORMAT: u32 = 46;

/// 遅延の区分。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Delay {
    /// 遅延なし (リレー)。
    #[default]
    None,
    /// 限時動作 (オンディレー)。
    On,
    /// 限時復帰 (オフディレー)。
    Off,
}

impl Delay {
    pub fn is_none(&self) -> bool {
        *self == Delay::None
    }
}

/// タイマのコイルと限時接点の遅延の区分。それ以外のシンボルは[`Delay::None`]。
pub fn delay_of(symbol_id: &str) -> Delay {
    if symbol_id.starts_with("timer_on_") {
        Delay::On
    } else if symbol_id.starts_with("timer_off_") {
        Delay::Off
    } else {
        Delay::None
    }
}
