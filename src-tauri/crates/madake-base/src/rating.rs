//! 定格の読み取りと電線の許容電流。回路計算 (spice)・図面の検証 (verify)・シミュレーション (sim) が同じものを使う。

use crate::lang::{Lang, Text};
use crate::t;
use crate::model::{Entity, Sheet};
use crate::symbol::{SimRole, SymbolDef};
use crate::EntityId;

// 塩化ビニル絶縁の銅電線の許容電流 (導体の最高許容温度60℃、周囲温度30℃、気中1条布設)。
// - 0.3 / 0.5 sq: 古河電工メタルケーブル株式会社「コードの許容電流」(周囲温度30℃以下、ビニル混合物の最高許容温度60℃、KVほか)
//   https://www.furukawa-mc.jp/products/cable/clist/clist04.html (2026-12-25 参照)
//   コードの表の値なので、KIVの値より太さに対して低めだが、公表されている安全側の値を使う。
// - 0.75〜325 sq: タツタ電線株式会社 カタログ「ネツタフ115(S)HKIV」許容電流表 (A導体) の KIV (60℃) 列、周囲温度30℃、気中暗渠1条布設
//   https://www.tatsuta.co.jp/uploads/202101120623555ffd6aab03272.pdf (2026-12-25 参照)
//   0.75〜5.5 sq は因幡電機産業「600V 電気機器用ビニル絶縁電線 KIV 仕様書」(JIS C 3316、許容電流 30℃)
//   https://www.inaba.co.jp/jappy/assets/pdf/KIV_f1.pdf と同じ値。
const AMPACITY: &[(f64, f64)] = &[
    (0.3, 3.0),
    (0.5, 5.0),
    (0.75, 12.0),
    (1.25, 16.0),
    (2.0, 22.0),
    (3.5, 33.0),
    (5.5, 45.0),
    (8.0, 57.0),
    (14.0, 83.0),
    (22.0, 115.0),
    (38.0, 165.0),
    (60.0, 225.0),
    (80.0, 275.0),
    (100.0, 320.0),
    (150.0, 405.0),
    (200.0, 490.0),
    (250.0, 560.0),
    (325.0, 660.0),
];

/// 計算の前提として示す、許容電流の条件。
pub const AMPACITY_NOTE: &str = "許容電流は、許容電流表「ビニル絶縁銅電線 60℃」(導体の最高許容温度60℃、周囲温度30℃、気中1条布設) の値です。絶縁体の種類、周囲温度、束ね配線による低減は考慮していません。";

/// [`AMPACITY_NOTE`] の英語。
pub(crate) const AMPACITY_NOTE_EN: &str = "Ampacity values are from the table \"PVC insulated copper wire 60 °C\" (maximum conductor temperature 60 °C, ambient 30 °C, one wire in free air). Derating for insulation type, ambient temperature and bundled wiring is not considered.";

pub(crate) const AMPACITY_SHORT_EN: &str = "values for PVC insulated wire, ambient 30 °C, one wire in free air; derating for insulation type, ambient temperature and bundled wiring is not considered";

/// 許容電流を超えた指摘の末尾に付ける条件。
pub(crate) const AMPACITY_SHORT: &str = "ビニル絶縁電線、周囲温度30℃、気中1条布設の値。絶縁体の種類、周囲温度、束ね配線による低減は考慮していません";

/// 1本のケーブルの芯を1つの値で表すとき、芯 `a` (電流, 許容電流) が `b` より余裕が少ないか。
/// 電流の流れる判定できない芯 (許容電流なし) は、判定できて超えていない芯より先に示す。
pub(crate) fn tighter(a: (f64, Option<f64>), b: (f64, Option<f64>)) -> bool {
    let rank = |(amps, limit): (f64, Option<f64>)| match limit {
        _ if amps <= 1e-6 => (0, 0.0),
        Some(l) if amps > l + 1e-9 => (3, amps / l),
        None => (2, amps),
        Some(l) => (1, amps / l),
    };
    let (a, b) = (rank(a), rank(b));
    a.0 > b.0 || (a.0 == b.0 && a.1 > b.1)
}

/// 許容電流の表の範囲外で判定しなかった電線の指摘。
pub(crate) fn unchecked_message(sq: f64, amps: f64) -> Text {
    let (min, max) = (AMPACITY[0].0, AMPACITY[AMPACITY.len() - 1].0);
    t!("電線 {sq}sq (電流 {amps:.2}A): 許容電流の表 ({min}〜{max}sq) の範囲外のため、判定していません", "Wire {sq} sq (current {amps:.2} A): outside the range of the ampacity table ({min} to {max} sq), so it is not judged")
}

/// 定格電流が未入力のヒューズの指摘。
pub(crate) fn no_fuse_rating_message(label: &str) -> Text {
    t!("{label}: 定格電流が未入力のため、ヒューズの定格は判定していません。「電気特性」の「定格電流」を入力してください", "{label}: the rated current is empty, so the fuse rating is not judged. Enter \"Rated current\" in \"Electrical properties\"")
}

/// 読み取る値の単位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Ampere,
    Volt,
    Watt,
    Ohm,
    Sq,
    /// 単位のない数 (効率など)。
    Ratio,
}

/// 定格として読み取れない理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RatingError {
    NoQuantity,
    Ambiguous,
    WrongUnit,
    /// 負の値 (読み取れるが、定格としては使えない)。
    Negative,
    /// 交流の電源 (直流の回路計算に含めない)。
    Alternating,
}

/// 全角の英数字と記号を半角にし、単位の記号 (Ω、µ、㎟ など)、横線、交流と直流の表記をそろえる。
pub(crate) fn normalize(text: &str) -> Vec<char> {
    let mut out = Vec::new();
    for c in text.trim().replace("交流", "AC").replace("直流", "DC").chars() {
        let unit = match c {
            '㎟' => "mm2",
            '㎜' => "mm",
            '㎃' => "mA",
            '㎄' => "kA",
            '㎷' => "mV",
            '㎸' => "kV",
            '㎽' => "mW",
            '㎾' => "kW",
            '㏀' => "kΩ",
            _ => "",
        };
        if !unit.is_empty() {
            out.extend(unit.chars());
            continue;
        }
        out.push(match c {
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            '\u{3000}' => ' ',
            '\u{2126}' => 'Ω',
            'µ' | 'μ' => 'u',
            '²' => '2',
            // ハイフン、ダッシュ、マイナス
            '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
            _ => c,
        });
    }
    out
}

/// 前後の数量とつながって1つの語になる文字か。かなと漢字は区切りとみなす (「電源DC24V」「5A用」)。
/// 数を表す漢字は、続く数字とまとまって1つの数になる (1万5000V) ので区切りにしない。
fn joins(c: char) -> bool {
    let japanese = matches!(c, '\u{3041}'..='\u{30FF}' | '\u{4E00}'..='\u{9FFF}') && !"十百千万億".contains(c);
    c.is_alphanumeric() && !japanese
}

/// `at` から `word` が続けば、その次の位置 (英字の大小は区別しない)。
fn eat(chars: &[char], at: usize, word: &str) -> Option<usize> {
    let mut i = at;
    for w in word.chars() {
        if !chars.get(i)?.eq_ignore_ascii_case(&w) {
            return None;
        }
        i += 1;
    }
    Some(i)
}

/// 直流・交流の印があれば、その次の位置。
fn eat_dc_ac(chars: &[char], at: usize) -> Option<usize> {
    eat(chars, at, "DC").or_else(|| eat(chars, at, "AC"))
}

fn skip_spaces(chars: &[char], mut at: usize) -> usize {
    while chars.get(at).is_some_and(|c| c.is_whitespace()) {
        at += 1;
    }
    at
}

fn skip_digits(chars: &[char], mut at: usize) -> usize {
    while chars.get(at).is_some_and(char::is_ascii_digit) {
        at += 1;
    }
    at
}

/// 数量を始められる位置か (型番や範囲表記の途中ではない)。
fn starts_token(chars: &[char], at: usize) -> bool {
    let Some(&prev) = at.checked_sub(1).and_then(|i| chars.get(i)) else { return true };
    // "1,000" の桁区切りの後ろは数量の始まりではない
    let grouped = prev == ',' && at >= 2 && chars[at - 2].is_ascii_digit();
    !(joins(prev) || "-_.~〜+±".contains(prev) || grouped)
}

/// 数量がそこで終わっているか。
fn ends_token(chars: &[char], at: usize) -> bool {
    match chars.get(at) {
        None => true,
        Some('.') => !chars.get(at + 1).is_some_and(|c| joins(*c)),
        Some(&c) => !(joins(c) || "-_~〜".contains(c)),
    }
}

fn skip_spaces_back(chars: &[char], mut at: usize) -> usize {
    while at > 0 && chars[at - 1].is_whitespace() {
        at -= 1;
    }
    at
}

/// 個数を掛ける記号か。
fn is_multiplier(c: char) -> bool {
    "×✕xX*".contains(c)
}

/// `at` の直前 (空白を除く) で、単位のない数が終わっているか ("1 500A" の 1)。"3P" や "NV-63" の数字は当たらない。
fn follows_bare_number(chars: &[char], at: usize) -> bool {
    let mut i = at;
    while i > 0 && (chars[i - 1].is_ascii_digit() || ".,".contains(chars[i - 1])) {
        i -= 1;
    }
    if !chars[i..at].iter().any(char::is_ascii_digit) {
        return false;
    }
    match i.checked_sub(1).map(|p| chars[p]) {
        None => true,
        Some('+' | '-') => i == 1 || chars[i - 2].is_whitespace(),
        Some(c) => !(joins(c) || "_~〜".contains(c)),
    }
}

/// `at`〜`end` の数量が、分数・範囲・単位を共有する2つの値・空白で切れた数・個数を掛けた値の一部か。
/// 一部だけを読むと間違った値になるので、数量として使わない。
fn is_fragment(chars: &[char], at: usize, end: usize) -> bool {
    let before = skip_spaces_back(chars, at);
    let digit_before = |i: usize| i > 0 && chars[i - 1].is_ascii_digit();
    if let Some(&c) = before.checked_sub(1).and_then(|i| chars.get(i)) {
        if ("/-~〜".contains(c) || is_multiplier(c)) && digit_before(skip_spaces_back(chars, before - 1)) {
            return true;
        }
    }
    if before < at && follows_bare_number(chars, before) {
        return true;
    }
    let after = skip_spaces(chars, end);
    chars.get(after).is_some_and(|c| is_multiplier(*c))
        && chars.get(skip_spaces(chars, after + 1)).is_some_and(char::is_ascii_digit)
}

/// 読み取った単位。
struct UnitAt {
    unit: Unit,
    /// 接頭語の倍率。None は、m (ミリ) の誤記とみられる大文字の M (MA, MV, MW, MOHM)。
    scale: Option<f64>,
    /// 単位が大文字で終わる (5A は true、接点の数の 2a は false)。
    upper: bool,
    /// 遮断器の定格電流の単位 AT (フレームの大きさ AF は単位として読まない)。
    trip: bool,
    end: usize,
}

/// 数値の直後の単位 (接頭語つき) を読む。
fn unit_at(chars: &[char], at: usize) -> Option<UnitAt> {
    const UNITS: &[(&str, Unit)] = &[
        ("sq", Unit::Sq),
        ("mm2", Unit::Sq),
        ("ohms", Unit::Ohm),
        ("ohm", Unit::Ohm),
        ("Ω", Unit::Ohm),
        ("A", Unit::Ampere),
        ("AT", Unit::Ampere),
        ("V", Unit::Volt),
        ("W", Unit::Watt),
        ("VA", Unit::Watt),
    ];
    // 接頭語の m と M は別のもの
    const PREFIXES: &[(Option<char>, f64)] =
        &[(None, 1.0), (Some('p'), 1e-12), (Some('n'), 1e-9), (Some('G'), 1e9), (Some('m'), 1e-3), (Some('k'), 1e3), (Some('K'), 1e3), (Some('M'), 1e6), (Some('u'), 1e-6)];
    for &(prefix, scale) in PREFIXES {
        let start = match prefix {
            None => at,
            Some(p) if chars.get(at) == Some(&p) => at + 1,
            Some(_) => continue,
        };
        for &(word, unit) in UNITS {
            if prefix.is_some() && unit == Unit::Sq {
                continue;
            }
            let Some(end) = eat(chars, start, word) else { continue };
            let refused = prefix == Some('M')
                && (unit != Unit::Ohm || (word != "Ω" && chars[start..end].iter().all(char::is_ascii_uppercase)));
            let upper = chars[end - 1].is_uppercase();
            let end = eat_dc_ac(chars, end).unwrap_or(end);
            if ends_token(chars, end) {
                return Some(UnitAt { unit, scale: (!refused).then_some(scale), upper, trip: word == "AT", end });
            }
        }
    }
    None
}

/// 文字列の中の数量1つ。
struct Quantity {
    /// 1つの値として読めなければエラー (接頭語を読み取れない、分数や掛け算の一部)。
    value: Result<f64, RatingError>,
    unit: Unit,
    upper: bool,
    trip: bool,
    start: usize,
    end: usize,
}

/// `at` から始まる数量。
fn quantity_at(chars: &[char], at: usize) -> Option<Quantity> {
    let start = eat_dc_ac(chars, at).map_or(at, |i| skip_spaces(chars, i));
    let mut i = start;
    if matches!(chars.get(i), Some('+' | '-')) {
        i += 1;
    }
    let digits = i;
    i = skip_digits(chars, i);
    if i == digits {
        return None;
    }
    if chars.get(i) == Some(&'.') {
        i = skip_digits(chars, i + 1);
    }
    let number: f64 = chars[start..i].iter().collect::<String>().parse().ok()?;
    let UnitAt { unit, scale, upper, trip, end } = unit_at(chars, skip_spaces(chars, i))?;
    let value = if is_fragment(chars, at, end) {
        Err(RatingError::Ambiguous)
    } else {
        scale.map(|scale| number * scale).ok_or(RatingError::NoQuantity)
    };
    Some(Quantity { value, unit, upper, trip, start: at, end })
}

/// 文字列の中の数量すべて (型番の中の数字は除く)。
fn quantities(chars: &[char]) -> Vec<Quantity> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        match quantity_at(chars, i).filter(|_| starts_token(chars, i)) {
            Some(q) => {
                i = q.end;
                found.push(q);
            }
            None => i += 1,
        }
    }
    found
}

/// 電圧の直流・交流の印。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    Dc,
    Ac,
}

/// 電圧の前後に書かれた直流・交流の印 (DC24V, 24VDC, 24V AC)。両用の AC/DC は直流とする。
fn mark_of(chars: &[char], q: &Quantity) -> Option<Mark> {
    let mark_at = |at: usize| {
        let word = |w: &str| eat(chars, at, w).is_some_and(|end| !chars.get(end).is_some_and(|c| c.is_alphabetic() && joins(*c)));
        if word("DC") {
            Some(Mark::Dc)
        } else {
            word("AC").then_some(Mark::Ac)
        }
    };
    let leading = mark_at(q.start);
    let attached = q.end.checked_sub(2).filter(|at| *at > q.start && chars[at - 1].eq_ignore_ascii_case(&'V')).and_then(mark_at);
    // 空白をはさんだ印。次の電圧の印 (24V DC12V) は数えない
    let next = skip_spaces(chars, q.end);
    let spaced = || mark_at(next).filter(|_| !quantity_at(chars, next).is_some_and(|q| q.unit == Unit::Volt));
    let after = if attached.is_some() { q.end } else { next + 2 };
    let mark = attached.or(leading).or_else(spaced)?;
    let both = leading.is_none() && chars.get(after) == Some(&'/') && mark_at(after + 1).is_some_and(|other| other != mark);
    Some(if both { Mark::Dc } else { mark })
}

/// 交流の相数の表記 (三相、3φ など) があるか。
fn names_phases(chars: &[char]) -> bool {
    let text: String = chars.iter().collect();
    if text.contains("三相") || text.contains("単相") {
        return true;
    }
    chars.iter().enumerate().any(|(i, c)| {
        // 直径の φ22 や 22φ は相数ではない
        "φϕΦ".contains(*c) && i > 0 && "13".contains(chars[i - 1]) && (i == 1 || !(chars[i - 2].is_ascii_digit() || chars[i - 2] == '.'))
    })
}

/// 文字に交流の印があり、直流の印がない (AC200V、200VAC など)。
pub(crate) fn is_alternating(text: &str) -> bool {
    let chars = normalize(text);
    let marks: Vec<_> = quantities(&chars).iter().filter(|q| q.unit == Unit::Volt).map(|q| mark_of(&chars, q)).collect();
    !marks.is_empty() && marks.iter().all(|m| *m == Some(Mark::Ac))
}

/// コイルの電圧の文字が交流か。範囲 (AC100-240V) と、V を省いた「AC200」も読む。
pub(crate) fn is_alternating_coil(text: &str) -> bool {
    let chars = normalize(text);
    let found = voltages(&chars);
    if !found.is_empty() {
        return found.iter().all(|(mark, _)| *mark == Some(Mark::Ac));
    }
    // 使用負荷種別 (AC15 など) と区別するため、24 以上の数だけを電圧とみなす
    (0..chars.len()).filter(|&at| starts_token(&chars, at)).any(|at| {
        let Some(digits) = eat(&chars, at, "AC").map(|end| skip_spaces(&chars, end)) else { return false };
        let end = skip_digits(&chars, digits);
        let volts: Option<u32> = chars[digits..end].iter().collect::<String>().parse().ok();
        volts.is_some_and(|v| v >= 24) && ends_token(&chars, end)
    })
}

/// コイルの値の欄が交流か。交流の電圧があり、接点の定格の電流がない。小文字の a は接点の数、
/// 0.1A 未満はコイルの電流とみなす。
pub(crate) fn is_alternating_coil_value(text: &str) -> bool {
    let contact = |q: &Quantity| q.unit == Unit::Ampere && q.upper && !q.value.is_ok_and(|a| a < 0.1);
    is_alternating_coil(text) && !quantities(&normalize(text)).iter().any(contact)
}

/// 値の文字に書かれた、直流の回路で使う電圧。1つだけなら直流か印のないもの、複数なら直流の印があるただ1つ。
pub(crate) fn direct_voltage(text: &str) -> Option<f64> {
    let chars = normalize(text);
    let volts: Vec<_> = quantities(&chars).into_iter().filter(|q| q.unit == Unit::Volt).map(|q| (mark_of(&chars, &q), q.value)).collect();
    let chosen = match volts.as_slice() {
        [(mark, value)] => (*mark != Some(Mark::Ac)).then_some(*value),
        _ => {
            let mut direct = volts.iter().filter(|(mark, _)| *mark == Some(Mark::Dc));
            direct.next().filter(|_| direct.next().is_none()).map(|(_, value)| *value)
        }
    };
    chosen?.ok().filter(|v| *v > 0.0)
}

/// 数が2つ以上並んで1つの単位を共有する電圧 (AC100-240V、100/200V、DC24V/5V)。印と、次の位置を返す。
fn voltage_range(chars: &[char], at: usize) -> Option<(Option<Mark>, usize)> {
    let mark_at = |i: usize| match (eat(chars, i, "DC"), eat(chars, i, "AC")) {
        (Some(end), _) => Some((Mark::Dc, end)),
        (_, Some(end)) => Some((Mark::Ac, end)),
        _ => None,
    };
    let number = |i: usize| {
        let digits = skip_digits(chars, i);
        let end = if chars.get(digits) == Some(&'.') { skip_digits(chars, digits + 1) } else { digits };
        (digits > i).then_some(end)
    };
    let lead = mark_at(at);
    let mut i = number(lead.map_or(at, |(_, end)| skip_spaces(chars, end)))?;
    let mut count = 1;
    loop {
        // 途中の数の V は省かれることも、書かれることもある
        let unit = eat(chars, skip_spaces(chars, i), "V").filter(|end| !chars.get(*end).is_some_and(|c| joins(*c)));
        let separator = skip_spaces(chars, unit.unwrap_or(i));
        let next = chars.get(separator).filter(|c| "-~〜/".contains(**c)).and_then(|_| number(skip_spaces(chars, separator + 1)));
        let Some(next) = next else { break };
        i = next;
        count += 1;
    }
    let end = eat(chars, skip_spaces(chars, i), "V").filter(|_| count > 1)?;
    let trail = mark_at(end).or_else(|| mark_at(skip_spaces(chars, end)).filter(|(_, e)| !chars.get(*e).is_some_and(|c| joins(*c))));
    let end = trail.map_or(end, |(_, e)| e);
    ends_token(chars, end).then_some((lead.or(trail).map(|(mark, _)| mark), end))
}

/// 定格電圧の文字が、回路の電圧 `volts` に当てはまるか。範囲 (AC100-240V) は両端を含む間、並べた値 (200/220V) は
/// そのどれか、1つの値は同じ電圧 (1V未満の端数は同じとみなす)。電圧を読み取れない文字と、直流だけの文字は None。
pub(crate) fn covers_voltage(text: &str, volts: f64) -> Option<bool> {
    let same = |v: f64| v == volts || v == volts.floor() || v == volts.round();
    let chars = normalize(text);
    let mut found = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !starts_token(&chars, i) {
            i += 1;
        } else if let Some((mark, end)) = voltage_range(&chars, i) {
            if mark != Some(Mark::Dc) {
                found.push(listed_voltages(&chars[i..end]).any(|(low, high)| same(low) || same(high) || (low < volts && volts < high)));
            }
            i = end;
        } else if let Some(q) = quantity_at(&chars, i) {
            if q.unit == Unit::Volt && mark_of(&chars, &q) != Some(Mark::Dc) {
                found.push(same(q.value.ok()?));
            }
            i = q.end;
        } else {
            i += 1;
        }
    }
    if found.is_empty() {
        let whole: String = chars.iter().collect();
        return whole.trim().parse::<f64>().ok().filter(|v| *v > 0.0).map(same);
    }
    Some(found.contains(&true))
}

/// [`voltage_range`] の文字の中の電圧。「-」でつないだ2つは範囲、「/」で並べたものは1つずつ。
fn listed_voltages(chars: &[char]) -> impl Iterator<Item = (f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::new();
    let mut joined = false;
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let digits = skip_digits(chars, i);
            let end = if chars.get(digits) == Some(&'.') { skip_digits(chars, digits + 1) } else { digits };
            let value = chars[i..end].iter().collect::<String>().parse().unwrap_or(0.0);
            match out.last_mut().filter(|_| joined) {
                Some(last) => last.1 = value,
                None => out.push((value, value)),
            }
            joined = false;
            i = end;
        } else {
            joined |= "-~〜".contains(chars[i]);
            i += 1;
        }
    }
    out.into_iter()
}

/// 電源の電圧を読むときの、部品の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SupplyKind {
    Source,
    /// 変換器。値の欄の交流の電圧は入力なので、出力とはみなさない。
    Converter,
}

/// 文字の中の電圧すべての、印と値 (範囲は1つと数え、値はエラー)。
fn voltages(chars: &[char]) -> Vec<(Option<Mark>, Result<f64, RatingError>)> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !starts_token(chars, i) {
            i += 1;
        } else if let Some((mark, end)) = voltage_range(chars, i) {
            found.push((mark, Err(RatingError::Ambiguous)));
            i = end;
        } else if let Some(q) = quantity_at(chars, i) {
            if q.unit == Unit::Volt {
                found.push((mark_of(chars, &q), q.value));
            }
            i = q.end;
        } else {
            i += 1;
        }
    }
    found
}

/// 文字に電圧が書かれている。
pub(crate) fn names_voltage(text: &str) -> bool {
    !voltages(&normalize(text)).is_empty()
}

/// 電圧に直流か交流の印が書かれた文字の種類 (true は交流)。印がないもの、両用 (AC/DC)、混在は None。
pub(crate) fn marked_alternating(text: &str) -> Option<bool> {
    let chars = normalize(text);
    let joined: String = chars.iter().collect::<String>().to_ascii_uppercase();
    if joined.contains("AC/DC") || joined.contains("DC/AC") {
        return None;
    }
    let found = voltages(&chars);
    let first = found.first()?.0?;
    found.iter().all(|(mark, _)| *mark == Some(first)).then_some(first == Mark::Ac)
}

/// 値の文字に書かれた、電源か変換器の出力の電圧。
///
/// 電圧が1つだけならその値。複数なら、直流の印があるものが1つだけで、残りがすべて交流の印のある入力のとき
/// (AC100-240V/DC24V) だけ、その直流の値。どちらが出力か分からないものは読み取らない。
pub(crate) fn supply_voltage(text: &str, kind: SupplyKind) -> Result<f64, RatingError> {
    let found = voltages(&normalize(text));
    let of_mark = |wanted: Mark| found.iter().filter(move |(mark, _)| *mark == Some(wanted));
    match found.as_slice() {
        // 数だけの値と、電圧がない文字
        [] => parse_quantity(text, Unit::Volt),
        [(Some(Mark::Ac), _)] if kind == SupplyKind::Converter => Err(RatingError::WrongUnit),
        [(_, value)] => *value,
        all if of_mark(Mark::Dc).count() == 1 && of_mark(Mark::Ac).count() == all.len() - 1 => {
            of_mark(Mark::Dc).next().map_or(Err(RatingError::Ambiguous), |(_, value)| *value)
        }
        _ => Err(RatingError::Ambiguous),
    }
}

/// ヒューズと遮断器の定格電流。AT (引き外しの定格) と書いたものが1つだけなら、ほかの電流 (感度電流など) より優先する。
pub(crate) fn rated_current(text: &str) -> Result<f64, RatingError> {
    let found = quantities(&normalize(text));
    let mut trips = found.iter().filter(|q| q.trip);
    match (trips.next(), trips.next()) {
        (Some(q), None) => q.value,
        _ => parse_quantity(text, Unit::Ampere),
    }
}

/// 値の文字に書かれた負荷の電流。大文字の A で書いた1つだけを読む (2a は接点の数)。
/// 電流が書かれていなければ Ok(None)、電流らしい値が複数あるなど1つに決められなければ Err。
pub(crate) fn written_current(text: &str) -> Result<Option<f64>, RatingError> {
    let amps: Vec<Quantity> = quantities(&normalize(text)).into_iter().filter(|q| q.unit == Unit::Ampere && !q.trip).collect();
    match amps.as_slice() {
        [q] if q.upper => q.value.map(Some),
        all if all.iter().any(|q| q.upper) => Err(RatingError::Ambiguous),
        _ => Ok(None),
    }
}

/// 値の文字に書かれた電力 (W、kW、VA) を、同じ文字の直流の電圧で割った電流。交流の機器と、電圧のないものは None。
pub(crate) fn current_from_power(text: &str) -> Option<f64> {
    if names_phases(&normalize(text)) {
        return None;
    }
    let volts = direct_voltage(text)?;
    parse_quantity(text, Unit::Watt).ok().map(|watts| watts / volts)
}

/// 値の文字の電力から、電流を計算できるか。
pub(crate) fn names_direct_power(text: &str) -> bool {
    current_from_power(text).is_some()
}

/// 文字列を読み、基本単位 (A, V, W, Ω, mm²) の値にする。
///
/// 数値だけの文字はその欄の単位の値。単位つきの数量は文字全体から探し、欲しい単位の値が1つだけならその値。
/// 型番の中の数字 (FA-2015 など) は数量とみなさない。欲しい単位の数量に、分数や掛け算の一部 (1/2A, 2×5A など) や
/// 大文字の M (500MA) があれば、残りの数量からも読み取らない。
pub fn parse_quantity(text: &str, unit: Unit) -> Result<f64, RatingError> {
    let chars = normalize(text);
    let whole: String = chars.iter().collect();
    if whole.chars().all(|c| c.is_ascii_digit() || "+-.eE".contains(c)) {
        if let Some(v) = whole.parse::<f64>().ok().filter(|v| v.is_finite()) {
            return Ok(v);
        }
    }
    let found = quantities(&chars);
    let values: Vec<f64> = found.iter().filter(|q| q.unit == unit).map(|q| q.value).collect::<Result<_, _>>()?;
    match values.split_first() {
        Some((first, rest)) if rest.iter().all(|v| (v - first).abs() <= first.abs() * 1e-9) => Ok(*first),
        Some(_) => Err(RatingError::Ambiguous),
        None if found.is_empty() => Err(RatingError::NoQuantity),
        None => Err(RatingError::WrongUnit),
    }
}

/// 割合の属性 (「0.85」か「85%」)。
pub(crate) fn parse_share(text: &str) -> Result<f64, RatingError> {
    let whole: String = normalize(text).into_iter().collect();
    match whole.strip_suffix('%') {
        Some(percent) => parse_quantity(percent, Unit::Ratio).map(|p| p / 100.0),
        None => parse_quantity(&whole, Unit::Ratio),
    }
}

/// 許容電流の表の行 (線径 sq, 許容電流 A)。画面に表示する値もここから読む。
pub fn ampacity_rows() -> &'static [(f64, f64)] {
    AMPACITY
}

/// 電線の許容電流 (A)。表の間の太さは1つ細い太さの値。None は表の範囲外で、判定しない。
pub fn ampacity(sq: f64) -> Option<f64> {
    let max = AMPACITY[AMPACITY.len() - 1].0;
    if !sq.is_finite() || sq > max + 1e-9 {
        return None;
    }
    AMPACITY.iter().rev().find(|(s, _)| sq + 1e-9 >= *s).map(|(_, amps)| *amps)
}

/// 定格として読み取れない文字。
#[derive(Debug, Clone)]
pub struct RatingIssue {
    pub entity_id: EntityId,
    pub reference: String,
    /// 属性のキー、または "value"。
    pub field: String,
    pub text: String,
    pub error: RatingError,
    pub message: Text,
    /// 回路計算の入力 (電源と変換器の値)。読み取れないと、その部品がある回路を計算しない。
    pub blocks_solve: bool,
}

/// 電気の属性と、その単位。
const ATTRIBUTES: &[(&str, Unit)] = &[
    ("current_a", Unit::Ampere),
    ("rating_a", Unit::Ampere),
    ("pin_rating_a", Unit::Ampere),
    ("i_max_a", Unit::Ampere),
    ("i_out_a", Unit::Ampere),
    ("i_limit_a", Unit::Ampere),
    ("voltage", Unit::Volt),
    ("v_out", Unit::Volt),
    ("v_min", Unit::Volt),
    ("v_in_min", Unit::Volt),
    ("r_int_ohm", Unit::Ohm),
    ("eta", Unit::Ratio),
    ("coil_v", Unit::Volt),
    ("pickup_ratio", Unit::Ratio),
    ("dropout_ratio", Unit::Ratio),
    ("primary_v", Unit::Volt),
    ("secondary_v", Unit::Volt),
];

/// メッセージで示す属性の名前。画面の「電気特性」に項目があればその名前、なければ属性名。
fn shown_name(def: Option<&SymbolDef>, key: &str) -> Text {
    match def.and_then(|d| crate::electrical::attr_label(d, key)) {
        Some(name) => Text::new(format!("「電気特性」の「{}」", name.get(Lang::Ja)), format!("\"{}\" in \"Electrical properties\"", name.get(Lang::En))),
        None => Text::new(format!("属性 {key} "), format!("attribute {key}")),
    }
}

/// `name`は [`shown_name`]。
fn attribute_message(label: &str, name: &Text, text: &str, unit: Unit, error: RatingError) -> Text {
    let name_en = name.get(Lang::En);
    match error {
        RatingError::Ambiguous => {
            return t!("{label}: {name}の値「{text}」に数値が複数あります。1つだけ入力してください", "{label}: the value \"{text}\" of {name_en} has more than one number. Enter only one");
        }
        RatingError::Negative => {
            return t!("{label}: {name}の値「{text}」が負の値です。0 以上の値を入力してください", "{label}: the value \"{text}\" of {name_en} is negative. Enter a value of 0 or more");
        }
        RatingError::NoQuantity | RatingError::WrongUnit | RatingError::Alternating => {}
    }
    let (how, how_en) = match unit {
        Unit::Ampere => ("数値と単位 (例: 5A、500mA)", "a number and unit (e.g. 5A, 500mA)"),
        Unit::Volt => ("数値と単位 (例: 24V)", "a number and unit (e.g. 24V)"),
        Unit::Watt => ("数値と単位 (例: 100W)", "a number and unit (e.g. 100W)"),
        Unit::Ohm => ("数値と単位 (例: 4.7kΩ)", "a number and unit (e.g. 4.7kΩ)"),
        Unit::Sq => ("数値と単位 (例: 0.75sq)", "a number and unit (e.g. 0.75sq)"),
        Unit::Ratio => ("数値 (例: 0.9)", "a number (e.g. 0.9)"),
    };
    Text::new(
        format!("{label}: {name}の値「{text}」を定格として読み取れません。{how} で入力してください"),
        format!("{label}: the value \"{text}\" of {name_en} cannot be read as a rating. Enter it as {how_en}"),
    )
}

fn not_negative(value: f64) -> Result<f64, RatingError> {
    if value < 0.0 { Err(RatingError::Negative) } else { Ok(value) }
}

/// シートの部品の電気の属性と、定格として使う値の文字を確かめる。
pub fn rating_issues(sheet: &Sheet, symbols: &[SymbolDef], opts: &crate::spice::DeckOptions) -> Vec<RatingIssue> {
    let defs = crate::symbol::DefIndex::new(symbols);
    let mut out = Vec::new();
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        let label = if s.reference.is_empty() { s.symbol_id.as_str() } else { s.reference.as_str() };
        let def = defs.get(s);
        let role = def.as_ref().and_then(|d| d.sim.as_ref()).map(|r| r.role);
        let is_source = role == Some(SimRole::Source) || (role.is_none() && def.as_ref().is_some_and(|d| d.id == "battery"));
        let is_converter = role == Some(SimRole::Converter);
        let blocks = |field: &str| match field {
            "voltage" | "r_int_ohm" => is_source,
            "v_out" | "eta" | "i_limit_a" | "v_in_min" => is_converter,
            "value" => true,
            _ => false,
        };
        let mut push = |field: &str, text: &str, error: RatingError, message: Text| {
            out.push(RatingIssue {
                entity_id: s.id,
                reference: s.reference.clone(),
                field: field.into(),
                text: text.into(),
                error,
                message,
                // 値の文字は、電源と変換器の電圧だけが計算の入力
                blocks_solve: blocks(field) && (field != "value" || is_source || is_converter),
            });
        };
        let filled = |key: &str| opts.attr(s, key).filter(|t| !t.trim().is_empty());
        let supply_key = if is_source { "voltage" } else { "v_out" };
        let alternating = (is_source || is_converter) && opts.alternating_supply(s, supply_key);
        if alternating {
            let (field, text) = match filled(supply_key) {
                Some(text) => (supply_key, text),
                None => ("value", s.value.as_str()),
            };
            let message = t!("{label}: 交流の電源は直流の回路計算に含めないため、この部品がある回路は「未評価」です", "{label}: AC supplies are not included in the DC circuit calculation, so the circuits with this part are \"not evaluated\"");
            push(field, text, RatingError::Alternating, message);
        }
        if def.as_ref().is_some_and(|d| d.id == "ac_source" || d.id == "ac3_source") {
            let message = t!("{label}: 交流の電源は直流の回路計算に含めないため、この部品がある回路は「未評価」です", "{label}: AC supplies are not included in the DC circuit calculation, so the circuits with this part are \"not evaluated\"");
            push("value", s.value.as_str(), RatingError::Alternating, message);
        }
        for &(key, unit) in ATTRIBUTES {
            let Some(text) = filled(key) else { continue };
            let name = shown_name(def.as_deref(), key);
            let name_en = name.get(Lang::En);
            let read = match key {
                "rating_a" => rated_current(text),
                "pickup_ratio" | "dropout_ratio" => parse_share(text),
                _ => parse_quantity(text, unit),
            };
            if let Err(error) = read.and_then(not_negative) {
                push(key, text, error, attribute_message(label, &name, text, unit, error));
            } else if key == "eta" && !read.is_ok_and(|v| v > 0.0 && v <= 1.0) {
                let message = t!("{label}: {name}の値「{text}」を効率として使えません。0 より大きく 1 以下の数値 (例: 0.9) を入力してください", "{label}: the value \"{text}\" of {name_en} cannot be used as an efficiency. Enter a number greater than 0 and at most 1 (e.g. 0.9)");
                push(key, text, RatingError::NoQuantity, message);
            } else if matches!(key, "pickup_ratio" | "dropout_ratio") && !read.is_ok_and(|v| v > 0.0 && v <= 1.0) {
                let message = t!("{label}: {name}の値「{text}」を使えません。0% より大きく 100% 以下の値 (例: 85%) を入力してください", "{label}: the value \"{text}\" of {name_en} cannot be used. Enter a value greater than 0% and at most 100% (e.g. 85%)");
                push(key, text, RatingError::NoQuantity, message);
            }
        }

        // 値の文字を定格として使う部品
        let Some(def) = def.as_ref() else { continue };
        let value = s.value.as_str();
        if value.trim().is_empty() {
            if is_converter && filled("v_out").is_none() {
                let message = t!("{label}: 出力電圧が未入力のため、この変換器がある回路を計算していません。「電気特性」の「出力電圧」を入力してください", "{label}: the output voltage is empty, so the circuits with this converter are not calculated. Enter \"Output voltage\" in \"Electrical properties\"");
                push("value", value, RatingError::NoQuantity, message);
            }
            continue;
        }
        let mut check_value = |read: Result<f64, RatingError>, message: Text| {
            if let Err(error) = read.and_then(not_negative) {
                push("value", value, error, message);
            }
        };
        if crate::spice::is_fuse(def) && filled("rating_a").is_none() {
            check_value(
                rated_current(value),
                t!("{label}: 値「{value}」から定格電流を読み取れません。「電気特性」の「定格電流」を入力してください", "{label}: the rated current cannot be read from the value \"{value}\". Enter \"Rated current\" in \"Electrical properties\""),
            );
        }
        let source_message = |what: (&str, &str), key: (&str, &str)| {
            let ((what, what_en), (key, key_en)) = (what, key);
            t!("{label}: 値「{value}」から{what}を読み取れないため、この部品がある回路を計算していません。「電気特性」の「{key}」を入力してください", "{label}: the {what_en} cannot be read from the value \"{value}\", so the circuits with this part are not calculated. Enter \"{key_en}\" in \"Electrical properties\"")
        };
        if is_source && filled("voltage").is_none() && !alternating {
            check_value(supply_voltage(value, SupplyKind::Source), source_message(("電源電圧", "supply voltage"), ("電圧", "Voltage")));
        }
        if is_converter && filled("v_out").is_none() && !alternating {
            check_value(supply_voltage(value, SupplyKind::Converter), source_message(("出力電圧", "output voltage"), ("出力電圧", "Output voltage")));
        }
        // 負荷の値の電流が1つに決まらない (コイルの値の電流は接点の定格なので読まない)
        let coil = crate::relay_xref::relay_role(&s.symbol_id) == Some(crate::relay_xref::RelayRole::Coil);
        if crate::verify::draws_current(def) && !coil && filled("current_a").is_none() {
            if let Err(error) = written_current(value) {
                push(
                    "value",
                    value,
                    error,
                    t!("{label}: 値「{value}」の電流を1つに決められないため、この負荷は電流の計算に含めていません。「電気特性」の「定格電流」を入力してください", "{label}: the current in the value \"{value}\" cannot be narrowed down to one, so this load is not included in the current calculation. Enter \"Rated current\" in \"Electrical properties\""),
                );
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point;
    use crate::model::*;
    use crate::spice::DeckOptions;
    use uuid::Uuid;

    fn amps(text: &str) -> Result<f64, RatingError> {
        parse_quantity(text, Unit::Ampere)
    }

    /// A number without a unit is read in the unit of the field.
    /// 単位のない数は、その欄の単位の値として読み取ります。
    #[test]
    fn a_bare_number_is_in_the_expected_unit() {
        for (text, value) in [("5", 5.0), (" 2.5 ", 2.5), ("-1", -1.0), ("1e-3", 0.001)] {
            assert_eq!(amps(text), Ok(value), "{text}");
        }
    }

    /// 500mA is read as 0.5 A.
    /// 500mA は 0.5A として読み取ります。
    #[test]
    fn milliamperes_are_converted() {
        assert_eq!(amps("500mA"), Ok(0.5));
    }

    /// The number of poles in "3P 20A" is not taken as the rated current.
    /// 「3P 20A」の極数は読まず、定格電流は 20A になります。
    #[test]
    fn a_pole_count_is_not_the_rated_current() {
        assert_eq!(amps("3P 20A"), Ok(20.0));
    }

    /// A text with voltage and current gives the value of the unit that is asked for.
    /// 電圧と電流の両方が書かれた文字からは、必要な単位の値を読み取ります。
    #[test]
    fn each_unit_is_picked_from_a_combined_rating() {
        assert_eq!(amps("250V 5A"), Ok(5.0));
        assert_eq!(parse_quantity("250V 5A", Unit::Volt), Ok(250.0));
    }

    /// DC or AC written before or after the voltage or current does not matter.
    /// 電圧や電流の前後に DC や AC が書かれていても読み取ります。
    #[test]
    fn dc_and_ac_marks_are_accepted() {
        for (text, value) in [("DC24V", 24.0), ("24VDC", 24.0), ("24V DC", 24.0), ("AC200V", 200.0), ("DC 24 V", 24.0)] {
            assert_eq!(parse_quantity(text, Unit::Volt), Ok(value), "{text}");
        }
        assert_eq!(amps("5A DC"), Ok(5.0));
    }

    /// Prefixes such as k and the units V, W, ohm and sq are read.
    /// k などの接頭語と、V、W、Ω、sq の単位を読み取ります。
    #[test]
    fn prefixes_and_other_units_are_read() {
        for (text, unit, value) in [
            ("1kV", Unit::Volt, 1000.0),
            ("1.5kW", Unit::Watt, 1500.0),
            ("4.7kΩ", Unit::Ohm, 4700.0),
            ("4.7K\u{2126}", Unit::Ohm, 4700.0),
            ("10 ohms", Unit::Ohm, 10.0),
            ("0.75sq", Unit::Sq, 0.75),
            ("2mm²", Unit::Sq, 2.0),
            ("10 A", Unit::Ampere, 10.0),
            ("20µA", Unit::Ampere, 20e-6),
        ] {
            let got = parse_quantity(text, unit).unwrap_or(f64::NAN);
            assert!((got - value).abs() < 1e-12, "{text}: {got}");
        }
    }

    /// Volt-amperes are read as power, and are not mistaken for a voltage or a current.
    /// VA は電力として読み取り、電圧や電流とは区別します。
    #[test]
    fn volt_amperes_are_power() {
        assert_eq!(parse_quantity("1.5kVA", Unit::Watt), Ok(1500.0));
        assert_eq!(parse_quantity("100VA", Unit::Volt), Err(RatingError::WrongUnit));
        assert_eq!(amps("100VA"), Err(RatingError::WrongUnit));
    }

    /// The direct voltage is the only voltage unless it is marked AC, or the one marked DC among several.
    /// 直流の電圧として、1つだけの電圧 (交流の印があるものを除く) か、複数の中でDCの印があるただ1つを使います。
    #[test]
    fn the_direct_voltage_is_chosen_by_its_mark() {
        for (text, volts) in [
            ("DC24V", Some(24.0)),
            ("24VDC", Some(24.0)),
            ("24V DC", Some(24.0)),
            ("24V", Some(24.0)),
            ("AC/DC24V", Some(24.0)),
            ("24V AC/DC", Some(24.0)),
            ("24VAC/DC", Some(24.0)),
            ("24VDC 10A 250VAC", Some(24.0)),
            ("250V DC24V", Some(24.0)),
            ("AC100V", None),
            ("100VAC", None),
            ("100V AC", None),
            ("AC 100V", None),
            ("24V 250V", None),
            ("DC12V DC24V", None),
            ("DC12/24V", None),
            ("MY2N", None),
        ] {
            assert_eq!(direct_voltage(text), volts, "{text}");
        }
    }

    /// A diameter such as φ22 is not taken for the number of phases.
    /// φ22 のような直径は、交流の相数とは区別します。
    #[test]
    fn a_diameter_is_not_a_phase_count() {
        for text in ["φ22 24V 6W", "22φ 24V 6W", "φ3 24V 6W"] {
            assert_eq!(current_from_power(text), Some(0.25), "{text}");
        }
        assert_eq!(current_from_power("3φ 24V 6W"), None);
    }

    /// Full-width characters are read like half-width ones.
    /// 全角の数字と英字も半角と同じように読み取ります。
    #[test]
    fn full_width_characters_are_read() {
        assert_eq!(amps("５Ａ"), Ok(5.0));
        assert_eq!(amps("２．５"), Ok(2.5));
    }

    /// Digits inside a part number are not read as a rating.
    /// 型番の中の数字は定格として読み取りません。
    #[test]
    fn part_numbers_are_refused() {
        for text in ["FA-2015", "NV63-CV", "F-5A", "A5", "3P 20", "1,000W", "abc", ""] {
            assert_eq!(amps(text), Err(RatingError::NoQuantity), "{text}");
        }
    }

    /// Two different currents in one text are refused.
    /// 電流の値が2つ書かれた文字は読み取りません。
    #[test]
    fn two_values_are_ambiguous() {
        assert_eq!(amps("5A/10A"), Err(RatingError::Ambiguous));
    }

    /// An upper-case M before A, V or W is refused, because it usually means milli typed in capitals.
    /// A・V・W の前の大文字の M は、m (ミリ) の誤記とみられるため読み取りません。
    #[test]
    fn an_upper_case_m_before_ampere_volt_or_watt_is_refused() {
        for (text, unit) in [("500MA", Unit::Ampere), ("10MV", Unit::Volt), ("5MW", Unit::Watt), ("500MA 5A", Unit::Ampere)] {
            assert_eq!(parse_quantity(text, unit), Err(RatingError::NoQuantity), "{text}");
        }
    }

    /// Mega-ohms are read when written with the ohm sign or as Mohm.
    /// MΩ や Mohm と書いた抵抗は、メガオームとして読み取ります。
    #[test]
    fn mega_ohms_are_read() {
        for text in ["10MΩ", "10Mohm", "10 Mohms"] {
            assert_eq!(parse_quantity(text, Unit::Ohm), Ok(10e6), "{text}");
        }
    }

    /// MOHM in capitals only is refused, because milli and mega cannot be told apart.
    /// すべて大文字の MOHM は、ミリとメガを区別できないため読み取りません。
    #[test]
    fn an_all_capitals_mohm_is_refused() {
        for text in ["10MOHM", "10MOHMS"] {
            assert_eq!(parse_quantity(text, Unit::Ohm), Err(RatingError::NoQuantity), "{text}");
        }
    }

    /// A current written as a fraction is refused.
    /// 分数で書かれた電流は読み取りません。
    #[test]
    fn fractions_are_refused() {
        for text in ["1/2A", "3/4A", "1 1/2A", "1 / 2A", "１／２Ａ"] {
            assert_eq!(amps(text), Err(RatingError::Ambiguous), "{text}");
        }
    }

    /// Two voltages that share one unit, such as AC100/200V, are refused, while the current next to them is still read.
    /// 「AC100/200V」のように2つの電圧が並ぶ文字から電圧は読み取りません。並べて書かれた電流は読み取ります。
    #[test]
    fn two_voltages_sharing_a_unit_are_refused() {
        assert_eq!(parse_quantity("AC100/200V", Unit::Volt), Err(RatingError::Ambiguous));
        assert_eq!(amps("AC100/200V 5A"), Ok(5.0));
    }

    /// A number split by a space, such as 1 500A, is refused.
    /// 「1 500A」のように空白で区切られた数値は読み取りません。
    #[test]
    fn a_number_split_by_a_space_is_refused() {
        for text in ["1 500A", "1 000A", "1.5 2A", "5, 10A"] {
            assert_eq!(amps(text), Err(RatingError::Ambiguous), "{text}");
        }
    }

    /// A rating multiplied by a count is refused, whichever side the count is on.
    /// 「2×5A」や「5A×2」のように個数を掛けた定格は読み取りません。
    #[test]
    fn a_rating_with_a_multiplier_is_refused() {
        for text in ["2×5A", "5A×2", "2x5A", "2*5A", "5A*2", "5Ax2", "2 x 5A", "5A x 2", "２＊５Ａ"] {
            assert!(amps(text).is_err(), "{text}: {:?}", amps(text));
        }
    }

    /// Text beside a rating that is not a number, such as poles or a series name, does not prevent reading it.
    /// 極数やシリーズ名など、数値でない文字が並んでいても定格を読み取ります。
    #[test]
    fn words_beside_a_rating_do_not_matter() {
        for text in ["2P2E 20A", "NV-63 20A", "3P/20A", "20A 3P", "250V, 20A", "1φ 20A"] {
            assert_eq!(amps(text), Ok(20.0), "{text}");
        }
    }

    /// A voltage is not accepted where a current is expected.
    /// 電流の欄に電圧だけが書かれていても読み取りません。
    #[test]
    fn another_unit_is_refused() {
        assert_eq!(amps("24V"), Err(RatingError::WrongUnit));
    }

    /// A ratio such as the efficiency accepts only a number.
    /// 効率などの比率は、数値だけを受け付けます。
    #[test]
    fn a_ratio_is_only_a_bare_number() {
        assert_eq!(parse_quantity("0.9", Unit::Ratio), Ok(0.9));
        assert!(parse_quantity("90%", Unit::Ratio).is_err());
        assert!(parse_quantity("5A", Unit::Ratio).is_err());
    }

    /// Each wire size of the table has its allowable current.
    /// 表にある太さには、それぞれの許容電流があります。
    #[test]
    fn each_size_has_its_allowable_current() {
        for (sq, a) in [
            (0.3, 3.0), (0.5, 5.0), (0.75, 12.0), (1.25, 16.0), (2.0, 22.0), (3.5, 33.0), (5.5, 45.0),
            (8.0, 57.0), (14.0, 83.0), (22.0, 115.0), (38.0, 165.0), (60.0, 225.0), (80.0, 275.0),
            (100.0, 320.0), (150.0, 405.0), (200.0, 490.0), (250.0, 560.0), (325.0, 660.0),
        ] {
            assert_eq!(ampacity(sq), Some(a), "{sq}sq");
        }
    }

    /// A 14 sq wire allows 83 A.
    /// 14sq の電線の許容電流は 83A です。
    #[test]
    fn a_14_sq_wire_allows_83_a() {
        assert_eq!(ampacity(14.0), Some(83.0));
    }

    /// A size between two rows uses the thinner one.
    /// 表の間の太さは、1つ細い太さの値を使います。
    #[test]
    fn a_size_between_rows_uses_the_thinner_row() {
        assert_eq!(ampacity(1.0), Some(12.0));
    }

    /// Wires thinner than 0.3 sq or thicker than 325 sq are not evaluated.
    /// 0.3sq より細い電線と 325sq より太い電線は判定しません。
    #[test]
    fn sizes_outside_the_table_have_no_value() {
        assert_eq!(ampacity(0.2), None);
        assert_eq!(ampacity(400.0), None);
    }

    /// A size of zero or less, or a size that is not a number, is not evaluated.
    /// 0以下の太さや数値でない太さは判定しません。
    #[test]
    fn invalid_sizes_have_no_value() {
        for sq in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(ampacity(sq), None, "{sq}");
        }
    }

    fn role_def(id: &str, role: &str) -> SymbolDef {
        serde_json::from_value(serde_json::json!({
            "id": id, "name": id, "name_ja": id, "category": "user", "ref_prefix": "X",
            "primitives": [], "pins": [], "sim": {"role": role, "pins": []}
        }))
        .unwrap()
    }

    fn issues(symbol_id: &str, value: &str, attrs: &[(&str, &str)]) -> Vec<RatingIssue> {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        let e = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: symbol_id.into(),
            at: Point::new(0.0, 0.0),
            rotation: 0,
            mirror: false,
            reference: "X1".into(),
            value: value.into(),
            attrs: attrs.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect(),
        });
        sheet.entities.insert(e.id(), e);
        let defs = [role_def("u_src", "source"), role_def("u_conv", "converter"), role_def("u_load", "load"), role_def("u_fuse", "fuse")];
        rating_issues(&sheet, &defs, &DeckOptions::default())
    }

    /// An attribute with two values names the device and asks for one value.
    /// 属性に数値が2つあると、機器名を挙げて1つだけの入力を求めます。
    #[test]
    fn an_ambiguous_attribute_is_reported() {
        let found = issues("u_load", "", &[("current_a", "5A/10A")]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].message, "X1: 「電気特性」の「定格電流」の値「5A/10A」に数値が複数あります。1つだけ入力してください");
    }

    /// An empty attribute is not reported.
    /// 空欄の属性は指摘しません。
    #[test]
    fn an_empty_attribute_is_not_reported() {
        assert!(issues("u_load", "", &[("current_a", " "), ("v_min", "")]).is_empty());
    }

    /// A negative current is reported, because a load with it would otherwise be calculated as an unknown load.
    /// 負の電流は指摘します。そのままでは電流が未入力の負荷として計算されるためです。
    #[test]
    fn a_negative_current_is_reported() {
        let found = issues("u_load", "", &[("current_a", "-2")]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].error, RatingError::Negative);
        assert_eq!(found[0].message, "X1: 「電気特性」の「定格電流」の値「-2」が負の値です。0 以上の値を入力してください");
    }

    /// A negative voltage, resistance or efficiency is reported the same way, and zero is accepted.
    /// 電圧・抵抗・効率も負の値なら同じように指摘し、0 は指摘しません。
    #[test]
    fn other_negative_ratings_are_reported() {
        for (key, text) in [("voltage", "-24V"), ("r_int_ohm", "-0.1"), ("eta", "-0.9")] {
            let found = issues("u_load", "", &[(key, text)]);
            assert!(found.len() == 1 && found[0].error == RatingError::Negative, "{key}: {found:?}");
        }
        assert!(issues("u_load", "", &[("current_a", "0")]).is_empty());
    }

    /// A converter whose output voltage cannot be read from its value is not calculated.
    /// 変換器の値から出力電圧を読み取れないときは、その回路を計算しないことを知らせます。
    #[test]
    fn an_unreadable_converter_value_is_reported() {
        let found = issues("u_conv", "SD-25B-12", &[]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].field.as_str(), found[0].blocks_solve), ("value", true));
        assert_eq!(
            found[0].message,
            "X1: 値「SD-25B-12」から出力電圧を読み取れないため、この部品がある回路を計算していません。「電気特性」の「出力電圧」を入力してください"
        );
    }

    /// The value of a power source is not checked when the voltage attribute is set.
    /// 属性 voltage が入力された電源では、値の文字は確かめません。
    #[test]
    fn a_source_with_a_voltage_attribute_ignores_its_value() {
        assert!(issues("u_src", "PSU-100", &[("voltage", "24V")]).is_empty());
        assert_eq!(issues("u_src", "PSU-100", &[]).len(), 1);
    }

    /// Pico, nano and giga prefixes are read.
    /// 接頭語の p、n、G も読み取ります。
    #[test]
    fn pico_nano_and_giga_prefixes_are_converted() {
        for (text, unit, value) in [("5nA", Unit::Ampere, 5e-9), ("2pA", Unit::Ampere, 2e-12), ("1GΩ", Unit::Ohm, 1e9)] {
            let got = parse_quantity(text, unit).unwrap_or(f64::NAN);
            assert!((got - value).abs() < value * 1e-9, "{text}: {got}");
        }
    }

    /// A load whose value holds two currents is reported, because it would otherwise be left out without a reason.
    /// 値の欄に電流が2つある負荷は指摘します。指摘しないと、理由を示さずに計算から外れるためです。
    #[test]
    fn a_load_value_with_two_currents_is_reported() {
        let found = issues("u_load", "0.5A 5A", &[]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].field, "value");
        assert_eq!(
            found[0].message,
            "X1: 値「0.5A 5A」の電流を1つに決められないため、この負荷は電流の計算に含めていません。「電気特性」の「定格電流」を入力してください"
        );
        assert!(issues("u_load", "0.5A 5A", &[("current_a", "1")]).is_empty());
        assert!(issues("u_load", "MY2N", &[]).is_empty());
    }

    /// An unreadable efficiency or internal resistance stops the circuit calculation, and an unreadable limit does not.
    /// 効率や内部抵抗が読み取れないと回路計算を止めます。限度の値が読み取れなくても計算は止めません。
    #[test]
    fn only_values_of_the_calculation_block_it() {
        for (symbol, key) in [("u_src", "voltage"), ("u_src", "r_int_ohm"), ("u_conv", "v_out"), ("u_conv", "eta"), ("u_conv", "i_limit_a"), ("u_conv", "v_in_min")] {
            let found = issues(symbol, "DC24V", &[(key, "abc")]);
            assert!(found.len() == 1 && found[0].blocks_solve, "{key}: {found:?}");
        }
        for (symbol, key) in [("u_src", "i_max_a"), ("u_conv", "i_out_a"), ("u_load", "current_a"), ("u_load", "v_min")] {
            let found = issues(symbol, "DC24V", &[(key, "abc")]);
            assert!(found.len() == 1 && !found[0].blocks_solve, "{key}: {found:?}");
        }
    }

    /// The assumptions name the allowable current table that is used.
    /// 計算の前提に、使っている許容電流表の名前を示します。
    #[test]
    fn the_ampacity_table_is_named() {
        assert!(AMPACITY_NOTE.contains("許容電流表「ビニル絶縁銅電線 60℃」"), "{AMPACITY_NOTE}");
    }

    /// 値の欄に `value` だけを書いた部品の、電源の電圧・変換器の出力・ヒューズの定格・負荷の電流。
    fn read_as(value: &str) -> [Option<f64>; 4] {
        let part = |symbol_id: &str| SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: symbol_id.into(),
            at: Point::new(0.0, 0.0),
            rotation: 0,
            mirror: false,
            reference: "X1".into(),
            value: value.into(),
            attrs: Default::default(),
        };
        let opts = DeckOptions::default();
        let current = crate::spice::load_current(&part("u_load"), &opts).map(|a| (a * 1e4).round() / 1e4);
        [opts.source_volts(&part("u_src")), opts.converter_volts(&part("u_conv")), opts.fuse_rating(&part("u_fuse")), current]
    }

    /// AC100V/DC24V on a power supply is read as a 24 V DC output, because it names one DC voltage beside an AC input.
    /// 電源や変換器の「AC100V/DC24V」は、交流の入力と並ぶ直流の電圧が1つだけなので、出力 24V と読み取ります。
    #[test]
    fn an_ac_input_and_one_dc_output_give_the_output() {
        for text in ["AC100V/DC24V", "AC100V DC24V", "DC24V/AC100V", "AC100V→DC24V", "100VAC/24VDC", "ＡＣ１００Ｖ／ＤＣ２４Ｖ"] {
            assert_eq!(read_as(text), [Some(24.0), Some(24.0), None, None], "{text}");
        }
    }

    /// AC100-240V/DC24V 5A is read as a 24 V output, and the input range is not taken for a voltage.
    /// 「AC100-240V/DC24V 5A」は出力 24V と読み取り、入力の範囲は電圧として使いません。
    #[test]
    fn an_ac_input_range_does_not_hide_the_dc_output() {
        for text in [
            "AC100-240V/DC24V 5A", "100-240VAC/24VDC 5A", "AC100V-240V/DC24V 5A", "AC85～264V DC24V 5A",
            "AC100–240V/DC24V 5A", "AC100/200V DC24V 5A", "AC100-240V 50/60Hz DC24V 5A",
        ] {
            assert_eq!(read_as(text), [Some(24.0), Some(24.0), Some(5.0), Some(5.0)], "{text}");
        }
    }

    /// DC24V 5A is read as 24 V for a supply and as 5 A for a fuse or a load.
    /// 「DC24V 5A」は、電源では 24V、ヒューズと負荷では 5A と読み取ります。
    #[test]
    fn a_dc_voltage_with_a_current_is_read_for_each_part() {
        assert_eq!(read_as("DC24V 5A"), [Some(24.0), Some(24.0), Some(5.0), Some(5.0)]);
    }

    /// AC200V is not used as a DC voltage, neither for a power source nor as a converter output.
    /// 「AC200V」は、電源の電圧にも変換器の出力にも、直流の電圧としては使いません。
    #[test]
    fn an_ac_voltage_alone_is_not_a_direct_voltage() {
        assert_eq!(read_as("AC200V"), [None, None, None, None]);
    }

    /// 24V 5W is read as a 24 V supply, and as about 0.21 A for a load.
    /// 「24V 5W」は、電源では 24V、負荷では約 0.21A と読み取ります。
    #[test]
    fn a_voltage_with_a_power_is_read_for_each_part() {
        assert_eq!(read_as("24V 5W"), [Some(24.0), Some(24.0), None, Some(0.2083)]);
    }

    /// Part numbers such as RLY-24V give no voltage and no current.
    /// 「RLY-24V」のような型番からは、電圧も電流も読み取りません。
    #[test]
    fn a_part_number_gives_no_value_for_any_part() {
        for text in ["RLY-24V", "S8VK-G12024", "MY2N-D2", "NV63-CV", "LRS-100-24", "30AF"] {
            assert_eq!(read_as(text), [None; 4], "{text}");
        }
    }

    /// Two voltages of which the output cannot be told are not read.
    /// どちらが出力か分からない2つの電圧は、読み取りません。
    #[test]
    fn an_unclear_pair_of_voltages_is_not_read() {
        for text in [
            "DC24V/DC5V", "DC24V/5V", "24V/DC5V", "100V/24V", "AC100V/24V", "AC100-240V/24V", "DC12-24V", "DC24V/5-12V",
            "AC100V/AC24V", "±15V", "AC100V/DC24V/DC5V",
        ] {
            assert_eq!(read_as(text)[..2], [None, None], "{text}");
        }
    }

    /// 3P 20A and 2P1E 30AF/20AT give 20 A as a breaker rating, and the frame size (AF) is never used.
    /// 遮断器の「3P 20A」「2P1E 30AF/20AT」は定格 20A と読み取り、フレームの大きさ (AF) は使いません。
    #[test]
    fn a_breaker_rating_is_the_trip_and_not_the_frame() {
        for text in ["3P 20A", "2P1E 30AF/20AT", "30AF 20A", "3P 30AF/20AT 30mA", "20AT/30AF"] {
            assert_eq!(read_as(text)[2], Some(20.0), "{text}");
        }
        for text in ["30AF", "2P1E 30AF", "30/20AT", "15AT/20AT"] {
            assert_eq!(read_as(text)[2], None, "{text}");
        }
        assert_eq!(read_as("30AF/20AT")[3], None);
    }

    /// Japanese words directly beside a value do not prevent reading it.
    /// 値の前後に続けて日本語が書かれていても、値を読み取ります。
    #[test]
    fn japanese_words_beside_a_value_do_not_matter() {
        assert_eq!(read_as("制御電源DC24V")[0], Some(24.0));
        assert_eq!(read_as("入力AC100V出力DC24V")[1], Some(24.0));
        assert_eq!(read_as("5Aヒューズ")[2], Some(5.0));
        assert_eq!(parse_quantity("1万5000V", Unit::Volt), Err(RatingError::NoQuantity));
        assert!(amps("定格1 500A").is_err());
    }

    /// Unit characters such as ㎟ and ㎃ are read like mm2 and mA.
    /// ㎟ や ㎃ のような1文字の単位は、mm2 や mA と同じように読み取ります。
    #[test]
    fn single_character_units_are_read() {
        assert_eq!(parse_quantity("0.75㎟", Unit::Sq), Ok(0.75));
        assert_eq!(parse_quantity("２ｓｑ", Unit::Sq), Ok(2.0));
        assert_eq!(parse_quantity("3.5mm2", Unit::Sq), Ok(3.5));
        assert_eq!(amps("500㎃"), Ok(0.5));
        assert_eq!(parse_quantity("1.5㎾", Unit::Watt), Ok(1500.0));
    }

    /// A minus sign or a range written with a dash of another shape is treated like a hyphen.
    /// 形の違う横線で書いた負の符号や範囲も、半角のハイフンと同じに扱います。
    #[test]
    fn other_dashes_are_hyphens() {
        assert_eq!(amps("\u{2212}5A"), Ok(-5.0));
        for text in ["2.5\u{2013}4A", "2.5 - 4A", "2.5 ～ 4A", "2.5-4A"] {
            assert!(amps(text).is_err(), "{text}: {:?}", amps(text));
        }
    }

    /// A converter without any output voltage is reported and not calculated with an assumed voltage.
    /// 出力電圧が未入力の変換器は指摘し、仮の電圧では計算しません。
    #[test]
    fn a_converter_without_an_output_voltage_is_reported() {
        let found = issues("u_conv", "", &[]);
        assert!(found.len() == 1 && found[0].blocks_solve, "{found:?}");
        assert_eq!(
            found[0].message,
            "X1: 出力電圧が未入力のため、この変換器がある回路を計算していません。「電気特性」の「出力電圧」を入力してください"
        );
    }

    /// An efficiency that is not above 0 and at most 1 is reported and stops the calculation.
    /// 0 より大きく 1 以下でない効率は指摘し、回路計算をしません。
    #[test]
    fn an_impossible_efficiency_is_reported() {
        for eta in ["85", "0"] {
            let found = issues("u_conv", "DC24V", &[("eta", eta)]);
            assert!(found.len() == 1 && found[0].blocks_solve, "{found:?}");
            assert!(found[0].message.contains("0 より大きく 1 以下"), "{found:?}");
        }
        assert!(issues("u_conv", "DC24V", &[("eta", "1")]).is_empty());
    }

    /// A fuse with two currents or a negative current in its value is reported.
    /// 値の欄に電流が2つあるヒューズと、負の電流のヒューズは指摘します。
    #[test]
    fn a_fuse_value_with_two_or_negative_currents_is_reported() {
        for text in ["5A/10A", "-5A"] {
            let found = issues("u_fuse", text, &[]);
            assert!(found.len() == 1 && !found[0].blocks_solve, "{text}: {found:?}");
        }
        assert!(issues("u_fuse", "2P1E 30AF/20AT", &[]).is_empty());
        assert!(issues("u_fuse", "", &[("rating_a", "30AF/20AT")]).is_empty());
    }

    /// A coil value is AC when all its voltages are marked AC, also as a range, in full-width letters or as 交流, and a lower-case a counts contacts. With a contact current, or with any DC voltage, it is not AC.
    /// コイルの値は、電圧がすべて交流なら交流です。範囲、全角、「交流」の表記も読み、小文字のaは接点の数とみなします。接点の電流か直流の電圧があれば、交流とはしません。
    #[test]
    fn an_ac_coil_is_read_from_ordinary_value_texts() {
        for text in [
            "AC200V", "24VAC", "24V AC", "ac100v", "ＡＣ１００Ｖ", "交流100V", "AC100-240V", "AC200/220V", "100-110VAC",
            "MY2N AC100/110V 50Hz", "AC100V 2a", "AC200V 2a2b", "AC200V 10mA", "AC200",
        ] {
            assert!(is_alternating_coil_value(text), "{text}");
        }
        for text in [
            "", "200V", "DC24V", "24VDC", "AC/DC24V", "AC/DC100-240V", "DC24V / AC250V 5A", "10A 250VAC", "0.5A 125VAC",
            "5A 250VAC/30VDC", "AC24V/DC24V", "RAC24 DC24V", "RAC200", "AC15 DC24V", "AC15",
        ] {
            assert!(!is_alternating_coil_value(text), "{text}");
        }
    }

    /// A supply written as 交流100V is an AC supply and is never calculated as 100 V DC.
    /// 「交流100V」と書いた電源は交流の電源で、直流の100Vとしては計算しません。
    #[test]
    fn a_supply_written_in_japanese_as_ac_is_ac() {
        assert!(is_alternating("交流100V") && !is_alternating("直流24V"));
        assert_eq!(supply_voltage("直流24V", SupplyKind::Source), Ok(24.0));
    }
}
