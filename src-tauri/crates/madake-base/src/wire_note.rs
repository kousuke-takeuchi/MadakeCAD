//! 配線注記 (G2): 1本のワイヤが持つ **線径 sq・線色・電線長** を図面へ書き出す注記。
//!
//! 製造用ハーネス図面の主情報で、これが載っていないと現場で電線を作れない。線番 ([`crate::wire_no`]) が
//! **ネット単位**で1回だけ描かれるのに対し、配線注記は **ワイヤ1本ごと**に描く (長さが1本ごとに
//! 違うため)。位置は線番と同じ「最長線分の中点」を使い、線番と重ならないよう**反対側**へ逃がす
//! (横線=下、縦線=右。線番は横線=上、縦線=左)。

use crate::lang::Lang;
use crate::geometry::Point;
use crate::model::{Entity, EntityId, Sheet, Wire};

/// 配線注記の文字高さ (mm)。線番より一回り小さい補助注記 (注記文字高が既定のときの値)。
pub const WIRE_NOTE_FONT: f64 = 2.0;
/// 配線注記と配線の間隔 (mm)。線番と同じグリッドピッチ (注記文字高が既定のときの値)。
pub const WIRE_NOTE_GAP: f64 = 2.5;

/// このシートで配線注記を描く文字高さ (mm)。シートの注記文字高
/// ([`Sheet::annotation_text_mm`]) そのもので、未設定なら [`WIRE_NOTE_FONT`]。
pub fn wire_note_font(sheet: &Sheet) -> f64 {
    WIRE_NOTE_FONT * sheet.annotation_scale()
}

/// 注記テキストの寄せ方。横線の下は中央揃え、縦線の右は左揃え。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteAlign {
    /// 中央揃え (SVGの`middle`)。
    Center,
    /// 左揃え (SVGの`start`)。
    Left,
}

/// 図面へ描く配線注記1件。
#[derive(Debug, Clone, PartialEq)]
pub struct WireNote {
    /// 注記の元になったワイヤ。
    pub wire_id: EntityId,
    /// 描く文字列 (例 `0.75sq 白 0.4m`)。
    pub text: String,
    /// 用紙座標 (mm) のテキスト基準点 (ベースライン)。
    pub at: Point,
    pub align: NoteAlign,
}

/// 図面へ印字する線色名。前後の空白と英字の大小を無視して[`color_ja`]の日本語名へそろえる。
///
/// **図面に色名を書く箇所は全部これを通す**(配線注記・電線品番凡例)。電線品番表の引き当て
/// ([`crate::wire_parts`])も同じ関数を比較キーに使うので、「表と引き当ては同じ色なのに
/// 図面の表記だけ食い違う」「`red`と`赤`が別の行になる」が起きない。
pub fn color_display(color: &str) -> String {
    color_ja(&color.trim().to_lowercase()).to_string()
}

/// 帳票に印字する線色名。[`color_ja`]が知っている色名 (前後の空白と英字の大小は無視) は日本語名、
/// それ以外は利用者が入力した文字のまま (図面の注記と違い、小文字にもそろえない)。
///
/// **帳票に線色を書く箇所は全部これを通す**。保存した値と電線品番表の引き当ては変えない。
///
/// 1つの接続に違う線色の配線が混じるとき (`"red / black"`) は、1色ずつ直す。
pub fn color_report(color: &str) -> String {
    if color.contains(" / ") {
        return color.split(" / ").map(color_report).collect::<Vec<_>>().join(" / ");
    }
    let key = color.trim().to_lowercase();
    let ja = color_ja(&key);
    if ja == key {
        color.to_string()
    } else {
        ja.to_string()
    }
}

/// 線色名 → 図面に書く日本語の色名。未知の色名・`#`始まりの色はそのまま返す。
pub fn color_ja(color: &str) -> &str {
    match color {
        "black" => "黒",
        "white" => "白",
        "red" => "赤",
        "blue" => "青",
        "yellow" => "黄",
        "green" => "緑",
        "light_blue" | "sky" => "水色",
        "orange" => "橙",
        "brown" => "茶",
        "gray" | "grey" => "灰",
        "purple" | "violet" => "紫",
        "pink" => "桃",
        other => other,
    }
}

/// 標準の線色 (画面の色の一覧で選ぶと保存される語) の英語。画面の色の一覧と同じ語で、文の先頭に置けるように
/// 大文字で始める。標準の線色でなければ None: 利用者が「青」と入力した色は、利用者の文字なので訳さない。
fn color_en(color: &str) -> Option<&'static str> {
    Some(match color.trim().to_lowercase().as_str() {
        "black" => "Black",
        "white" => "White",
        "red" => "Red",
        "blue" => "Blue",
        "yellow" => "Yellow",
        "green" => "Green",
        "light_blue" | "sky" => "Light blue",
        "orange" => "Orange",
        "brown" => "Brown",
        "gray" | "grey" => "Gray",
        "purple" | "violet" => "Purple",
        "pink" => "Pink",
        _ => return None,
    })
}

/// [`color_display`] の、表示する言語を指定する版。比較や引き当てには [`color_display`] を使う。
/// `color` には保存した線色をそのまま渡す。
pub fn color_shown(color: &str, lang: Lang) -> String {
    match (lang, color_en(color)) {
        (Lang::En, Some(en)) => en.to_string(),
        _ => color_display(color),
    }
}

/// [`color_report`] の、表示する言語を指定する版。
pub fn color_report_in(color: &str, lang: Lang) -> String {
    if lang == Lang::Ja {
        return color_report(color);
    }
    color.split(" / ").map(|c| color_en(c).unwrap_or(c)).collect::<Vec<_>>().join(" / ")
}

/// 図面用の数値整形。小数の末尾の0を落とす (0.75 → `0.75`、1.0 → `1`)。
fn num(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

/// ワイヤ属性から注記テキストを作る。書式は `{sq}sq {色} {長さ}m`。
/// 欠けている属性はその場ごと省き、全て欠けていれば`None` (注記を描かない)。
/// 線径も長さも無い黒 (既定の色) の配線も`None`。
pub fn wire_note_text(wire: &Wire) -> Option<String> {
    wire_note_text_in(wire, Lang::Ja)
}

/// [`wire_note_text`] の、色名の言語を指定する版。
pub fn wire_note_text_in(wire: &Wire, lang: Lang) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    if wire.sq > 0.0 {
        parts.push(format!("{}sq", num(wire.sq)));
    }
    let color = wire.color.trim();
    if !color.is_empty() {
        parts.push(color_shown(color, lang));
    }
    if let Some(length) = wire.length_m.filter(|l| *l > 0.0) {
        parts.push(format!("{}m", num(length)));
    }
    // 線径も長さも無い黒の配線は注記しない: 黒は既定の色なので、全ての線に「黒」と書くと図面が埋まる
    if parts.len() == 1 && wire.sq <= 0.0 && color_display(color) == color_ja("black") {
        return None;
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" "))
    }
}

/// シートの配線注記を、ワイヤid順 (決定的) に返す。属性の無いワイヤは含まない。
pub fn wire_notes(sheet: &Sheet) -> Vec<WireNote> {
    let mut out = Vec::new();
    if sheet.hide_wire_notes {
        return out;
    }
    // 注記文字高を下げたシートでは、配線からの逃がしも同じ比率で詰める (注記の層ごと小さくする)
    let gap = WIRE_NOTE_GAP * sheet.annotation_scale();
    for (id, entity) in &sheet.entities {
        let Entity::Wire(w) = entity else { continue };
        let Some(text) = wire_note_text_in(w, sheet.lang) else {
            continue;
        };
        let Some((a, b)) = crate::svg::longest_segment(sheet, &[*id]) else {
            continue;
        };
        let mid = crate::svg::midpoint(&a, &b);
        // 線番は横線の上・縦線の左。注記はその反対側 (下・右) に置いて重ねない
        let (at, align) = if (b.x - a.x).abs() >= (b.y - a.y).abs() {
            (Point::new(mid.x, mid.y + gap), NoteAlign::Center)
        } else {
            (Point::new(mid.x + gap, mid.y), NoteAlign::Left)
        };
        out.push(WireNote {
            wire_id: *id,
            text,
            at,
            align,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;
    use uuid::Uuid;

    fn wire(points: &[(f64, f64)], color: &str, sq: f64, length: Option<f64>) -> Wire {
        Wire {
            id: Uuid::new_v4(),
            points: points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            color: color.into(),
            sq,
            length_m: length,
            length_source: crate::model::LengthSource::Manual,
            part_no: None,
            net: None,
            dashed: false, weight_mm: None,
            net_fixed: false,
            number: None,
            net_name: None,
        }
    }

    fn sheet_with(wires: Vec<Wire>) -> Sheet {
        let mut sheet = Sheet::new("S1", PaperSize::A3, Orientation::Landscape);
        for w in wires {
            sheet.entities.insert(w.id, Entity::Wire(w));
        }
        sheet
    }

    /// A wire that has a gauge, a colour and a cut length is annotated "0.75sq 白 0.4m" on the drawing.
    /// 線径・線色・電線長がそろったワイヤには「0.75sq 白 0.4m」という注記が付く。
    #[test]
    fn note_shows_gauge_colour_and_length() {
        let w = wire(&[(0.0, 0.0), (10.0, 0.0)], "white", 0.75, Some(0.4));
        assert_eq!(wire_note_text(&w).as_deref(), Some("0.75sq 白 0.4m"));
    }

    /// A missing attribute is simply left out of the note, so a wire without a length reads "0.75sq 白".
    /// 欠けている属性は注記から省かれ、長さの無いワイヤは「0.75sq 白」と書かれる。
    #[test]
    fn note_omits_missing_attributes() {
        let w = wire(&[(0.0, 0.0), (10.0, 0.0)], "white", 0.75, None);
        assert_eq!(wire_note_text(&w).as_deref(), Some("0.75sq 白"));
        let w = wire(&[(0.0, 0.0), (10.0, 0.0)], "", 0.0, Some(0.4));
        assert_eq!(wire_note_text(&w).as_deref(), Some("0.4m"));
    }

    /// A plain black wire with no gauge and no length gets no note, because black is the default colour and "黒" on every line only clutters the sheet; a black wire with a gauge or length still names its colour.
    /// 線径も長さも無い黒の配線には注記を付けない (黒は既定の色で、全ての線に「黒」と書くと図面が埋まるため)。線径か長さのある黒の配線は色名も書く。
    #[test]
    fn a_plain_black_wire_gets_no_note() {
        for color in ["black", "Black", "黒", " black "] {
            let w = wire(&[(0.0, 0.0), (10.0, 0.0)], color, 0.0, None);
            assert_eq!(wire_note_text(&w), None, "{color:?}");
        }
        let w = wire(&[(0.0, 0.0), (10.0, 0.0)], "black", 0.75, None);
        assert_eq!(wire_note_text(&w).as_deref(), Some("0.75sq 黒"));
        let w = wire(&[(0.0, 0.0), (10.0, 0.0)], "red", 0.0, None);
        assert_eq!(wire_note_text(&w).as_deref(), Some("赤"));
    }

    /// Reports print the twelve standard colours by their Japanese names and every other stored text unchanged.
    /// 帳票は標準の12色を日本語の色名で印字し、それ以外の保存された文字はそのまま印字する。
    #[test]
    fn reports_print_the_standard_colours_in_japanese() {
        for (stored, printed) in [
            ("red", "赤"), ("black", "黒"), ("white", "白"), ("blue", "青"), ("yellow", "黄"), ("green", "緑"),
            ("orange", "橙"), ("purple", "紫"), ("brown", "茶"), ("gray", "灰"), ("pink", "桃"), ("light_blue", "水色"),
            ("水色", "水色"), ("Turquoise", "Turquoise"), ("#FF0000", "#FF0000"), ("", ""),
            ("red / black", "赤 / 黒"), ("red / Turquoise", "赤 / Turquoise"),
        ] {
            assert_eq!(color_report(stored), printed, "{stored:?}");
        }
    }

    /// A wire with no gauge, no colour and no length gets no note at all instead of an empty one.
    /// 線径も色も長さも無いワイヤには、空の注記ではなく注記そのものが付かない。
    #[test]
    fn wire_without_attributes_has_no_note() {
        let w = wire(&[(0.0, 0.0), (10.0, 0.0)], "", 0.0, None);
        assert_eq!(wire_note_text(&w), None);
    }

    /// Colour names are matched ignoring capitals and surrounding space: a known colour prints its display name, and one the drawing does not know prints as typed but lower-cased.
    /// 色名は英字の大小と前後の空白を無視して照合される。知っている色は表示用の名前で、知らない色は入力のまま (ただし小文字にそろえて) 書かれる。
    #[test]
    fn colour_names_are_matched_ignoring_capitals_and_space() {
        let note = |c: &str| {
            wire_note_text(&wire(&[(0.0, 0.0), (10.0, 0.0)], c, 0.3, None)).unwrap_or_default()
        };
        assert_eq!(note("白"), "0.3sq 白", "日本語の色名はそのまま");
        assert_eq!(note("Red"), "0.3sq 赤", "大文字で書いても同じ色として表示名になる");
        assert_eq!(note("  red  "), "0.3sq 赤", "前後の空白は無視する");
        assert_eq!(
            note("Turquoise"),
            "0.3sq turquoise",
            "変換表に無い色名は情報を落とさず、小文字にそろえて書く"
        );
        assert_eq!(note("#FF0000"), "0.3sq #ff0000", "色コードも同じ規則で小文字になる");
    }

    /// The note of a horizontal wire sits below the wire, on the opposite side from its wire number.
    /// 横向きのワイヤの注記は配線の下に置かれ、上に出る線番とは反対側になる。
    #[test]
    fn horizontal_wire_note_sits_below_the_wire() {
        let sheet = sheet_with(vec![wire(&[(0.0, 20.0), (40.0, 20.0)], "red", 0.5, Some(1.2))]);
        let notes = wire_notes(&sheet);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].text, "0.5sq 赤 1.2m");
        assert!((notes[0].at.x - 20.0).abs() < 1e-9, "中点の真下: {:?}", notes[0].at);
        assert!((notes[0].at.y - (20.0 + WIRE_NOTE_GAP)).abs() < 1e-9, "配線の下");
        assert_eq!(notes[0].align, NoteAlign::Center);
    }

    /// The note of a vertical wire sits to the right of the wire, on the opposite side from its wire number.
    /// 縦向きのワイヤの注記は配線の右に置かれ、左に出る線番とは反対側になる。
    #[test]
    fn vertical_wire_note_sits_right_of_the_wire() {
        let sheet = sheet_with(vec![wire(&[(30.0, 0.0), (30.0, 40.0)], "black", 2.0, None)]);
        let notes = wire_notes(&sheet);
        assert_eq!(notes.len(), 1);
        assert!((notes[0].at.x - (30.0 + WIRE_NOTE_GAP)).abs() < 1e-9, "配線の右");
        assert!((notes[0].at.y - 20.0).abs() < 1e-9, "中点の高さ");
        assert_eq!(notes[0].align, NoteAlign::Left);
    }

    /// Every wire gets its own note, unlike the wire number which is drawn once per net.
    /// 注記はワイヤ1本ごとに付く(ネットごとに1回だけ描かれる線番とは違う)。
    #[test]
    fn each_wire_gets_its_own_note() {
        let sheet = sheet_with(vec![
            wire(&[(0.0, 10.0), (20.0, 10.0)], "red", 0.5, Some(0.3)),
            wire(&[(20.0, 10.0), (20.0, 40.0)], "red", 0.5, Some(0.9)),
        ]);
        let notes = wire_notes(&sheet);
        assert_eq!(notes.len(), 2, "同じネットでも1本ずつ注記が付く");
        let texts: Vec<&str> = notes.iter().map(|n| n.text.as_str()).collect();
        assert!(texts.contains(&"0.5sq 赤 0.3m"), "{texts:?}");
        assert!(texts.contains(&"0.5sq 赤 0.9m"), "{texts:?}");
    }

    /// A sheet that has no annotation text height set keeps the 2.0mm notes it has always had.
    /// 注記文字高を設定していないシートは、これまでどおり2.0mmの注記で描かれる。
    #[test]
    fn a_sheet_without_a_setting_keeps_the_default_note_height() {
        let sheet = sheet_with(vec![wire(&[(0.0, 20.0), (40.0, 20.0)], "red", 0.5, None)]);
        assert!((wire_note_font(&sheet) - 2.0).abs() < 1e-9);
        assert!((wire_notes(&sheet)[0].at.y - (20.0 + WIRE_NOTE_GAP)).abs() < 1e-9);
    }

    /// Setting the sheet's annotation text height to 1.4mm draws the wire notes at exactly that height.
    /// シートの注記文字高を1.4mmにすると、配線注記はちょうどその高さで描かれる。
    #[test]
    fn the_sheet_setting_is_the_wire_note_height() {
        let mut sheet = sheet_with(vec![wire(&[(0.0, 20.0), (40.0, 20.0)], "red", 0.5, None)]);
        sheet.annotation_text_mm = Some(1.4);
        assert!((wire_note_font(&sheet) - 1.4).abs() < 1e-9);
    }

    /// Smaller annotation text also moves the note closer to its wire, so a row of wires 5mm apart stays readable.
    /// 注記文字を小さくすると注記が配線に寄るので、5mm間隔で並ぶ配線でも読める余白が残る。
    #[test]
    fn smaller_annotation_text_moves_the_note_closer_to_the_wire() {
        let mut sheet = sheet_with(vec![wire(&[(0.0, 20.0), (40.0, 20.0)], "red", 0.5, None)]);
        sheet.annotation_text_mm = Some(1.4);
        let note = &wire_notes(&sheet)[0];
        assert!((note.at.y - (20.0 + WIRE_NOTE_GAP * 0.7)).abs() < 1e-9, "{note:?}");
        // 5mmピッチの隣の行 (y=25) の配線には届かない
        assert!(note.at.y + 1.4 < 25.0 - 1.4, "隣の行の注記と重ならない: {note:?}");
    }

    /// In English only the standard colours are translated: a colour the user typed as 青 stays as typed, also in joined colours.
    /// 英語で訳す線色は標準の線色だけで、利用者が「青」と入力した色は、つないで書くときも入力のまま表示する。
    #[test]
    fn a_colour_typed_in_japanese_is_not_translated() {
        assert_eq!(color_shown("light_blue", Lang::En), "Light blue");
        assert_eq!(color_shown(" Blue ", Lang::En), "Blue");
        assert_eq!(color_shown("青", Lang::En), "青");
        assert_eq!(color_shown("青", Lang::Ja), color_shown("blue", Lang::Ja));
        assert_eq!(color_report_in("red / 青 / 記号", Lang::En), "Red / 青 / 記号");
        assert_eq!(wire_note_text_in(&wire(&[(0.0, 0.0), (9.0, 0.0)], "青", 0.5, None), Lang::En).unwrap(), "0.5sq 青");
    }

    /// On a bent wire the note is placed on the longest straight run, where there is room to read it.
    /// 折れ曲がったワイヤの注記は、いちばん長い直線部分に置かれて読みやすくなる。
    #[test]
    fn note_is_placed_on_the_longest_straight_run() {
        let sheet = sheet_with(vec![wire(
            &[(0.0, 10.0), (5.0, 10.0), (5.0, 90.0)],
            "blue",
            0.3,
            None,
        )]);
        let notes = wire_notes(&sheet);
        assert_eq!(notes.len(), 1);
        assert!((notes[0].at.y - 50.0).abs() < 1e-9, "縦の長い区間の中点: {:?}", notes[0].at);
        assert_eq!(notes[0].align, NoteAlign::Left);
    }
}
