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

/// 機器の状態。接点を切り替えるかを、シンボルごとに決める。
#[derive(Debug, Clone, Copy, Default)]
pub struct Operation {
    /// 利用者が操作した (タイマでは、設定時間が経過した、または経過前のまま切り替わっている)。
    pub operated: bool,
    /// コイルに電圧がかかって動作した。
    pub energized: bool,
    /// 直流の電圧でコイルを判定するタイマ。遅延のない接点はコイルだけで切り替わる。
    pub instant_by_coil: bool,
}

/// シンボル`symbol_id`の接点を、操作した状態にするか。
///
/// - 限時動作の接点は、コイルに電圧がかかっても切り替えず、操作で切り替える
/// - 限時復帰の接点は、コイルに電圧がかかるか、操作すると切り替わる
/// - タイマの遅延のない接点は、コイルに従う
/// - ほかの部品は、コイルに電圧がかかるか、操作すると切り替わる
pub fn switched(symbol_id: &str, state: Operation) -> bool {
    match delay_of(symbol_id) {
        Delay::On => state.operated,
        Delay::None if state.instant_by_coil && crate::relay_xref::relay_role(symbol_id).is_some() => state.energized,
        _ => state.operated || state.energized,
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
