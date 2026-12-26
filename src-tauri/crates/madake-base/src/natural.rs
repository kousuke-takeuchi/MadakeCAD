//! 参照記号やピン番号の自然順の比較 (帳票・端子台・下書きが共有する)。

use std::cmp::Ordering;

/// 自然順の比較: 数字の並びは数の大きさで比べる (`U2.9` は `U2.10` の前、`U2` は `U10` の前)。
#[doc(hidden)]
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    fn chunks(s: &str) -> Vec<(bool, &str)> {
        let mut out = Vec::new();
        let mut start = 0;
        let mut kind: Option<bool> = None;
        for (i, c) in s.char_indices() {
            let digit = c.is_ascii_digit();
            if kind.is_some_and(|k| k != digit) {
                out.push((kind.unwrap(), &s[start..i]));
                start = i;
            }
            kind = Some(digit);
        }
        if let Some(k) = kind {
            out.push((k, &s[start..]));
        }
        out
    }
    fn number_cmp(a: &str, b: &str) -> Ordering {
        let (a, b) = (a.trim_start_matches('0'), b.trim_start_matches('0'));
        a.len().cmp(&b.len()).then_with(|| a.cmp(b))
    }
    let (ca, cb) = (chunks(a), chunks(b));
    for (x, y) in ca.iter().zip(cb.iter()) {
        let o = match (x.0, y.0) {
            (true, true) => number_cmp(x.1, y.1),
            (false, false) => x.1.cmp(y.1),
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
        };
        if o != Ordering::Equal {
            return o;
        }
    }
    ca.len().cmp(&cb.len()).then_with(|| a.cmp(b))
}
