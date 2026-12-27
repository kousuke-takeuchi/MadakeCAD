//! 電源・接地の名前を持つネットの見分け。採番はこのネットに線番を付けず、図面と帳票は番号の代わりに
//! 名前を書く (電位と線番の設計、決定8)。
//!
//! ネットラベルは名前の文字しか持たないので、次のどちらかに当てはまる名前を電源・接地とする。
//!
//! 1. ネット名の印 (接地・保護接地・フレーム接地・電源レールなど) が付ける名前。
//! 2. 名前の形 (大文字と小文字、全角と半角は区別しない):
//!    - 接地と保護接地: `PE` `FG` `E` `SG` `GND` `AGND` `DGND` `PGND`
//!    - 電源端子: `VCC` `VDD` `VSS` `VEE` `L` `N` `L1` `L2` `L3`
//!    - 電圧: `24V` `0V` `+24V` `-15V` `DC24V` `AC200V` `DC24` `24VDC`
//!    - 母線の符号: `P` `N` `V` に2桁以上の数字 (`P24` `N24` `V24`。後ろの `V` はあってもよい)

use std::collections::BTreeSet;

use crate::model::{Entity, Sheet};
use crate::symbol::{DefIndex, SymbolDef};

const EXACT: [&str; 17] =
    ["PE", "FG", "E", "SG", "GND", "AGND", "DGND", "PGND", "VCC", "VDD", "VSS", "VEE", "L", "N", "L1", "L2", "L3"];

/// 名前の形が電源・接地か。
pub fn is_supply_name(name: &str) -> bool {
    // 全角の英数字と記号は半角と同じに読む
    let narrow = |c: char| match c {
        '！'..='～' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
        _ => c,
    };
    let name: String = name.trim().chars().map(narrow).collect::<String>().to_ascii_uppercase();
    if EXACT.contains(&name.as_str()) {
        return true;
    }
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    // 母線の符号: P24, N24V, V24
    if let Some(rest) = name.strip_prefix(['P', 'N', 'V']) {
        let rest = rest.strip_suffix('V').unwrap_or(rest);
        return rest.len() >= 2 && digits(rest);
    }
    // 電圧: DC24V, +24V, 24VDC
    let (rest, before) = match name.strip_prefix("DC").or_else(|| name.strip_prefix("AC")) {
        Some(rest) => (rest, true),
        None => (name.as_str(), false),
    };
    let (rest, after) = match rest.strip_suffix("DC").or_else(|| rest.strip_suffix("AC")) {
        Some(rest) => (rest, true),
        None => (rest, false),
    };
    let rest = rest.strip_prefix(['+', '-']).unwrap_or(rest);
    let (rest, volt) = match rest.strip_suffix('V') {
        Some(rest) => (rest, true),
        None => (rest, false),
    };
    (volt || before || after) && rest.split('.').count() <= 2 && rest.split('.').all(digits)
}

/// シートに置いたネット名の印が付ける名前。
pub(crate) fn mark_names(sheet: &Sheet, symbols: &[SymbolDef]) -> BTreeSet<String> {
    let index = DefIndex::new(symbols);
    sheet
        .entities
        .values()
        .filter_map(|e| match e {
            Entity::Symbol(s) => index.get(s).and_then(|d| d.net_name().map(|n| n.trim().to_string())),
            _ => None,
        })
        .collect()
}

/// `names` のどれかが、電源・接地の名前か (`marks` は印が付ける名前)。
pub(crate) fn supply_name<'a>(names: impl IntoIterator<Item = &'a String>, marks: &BTreeSet<String>) -> Option<&'a String> {
    names.into_iter().find(|n| marks.contains(n.as_str()) || is_supply_name(n))
}
