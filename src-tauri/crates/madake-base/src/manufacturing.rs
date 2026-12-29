//! 製造用の帳票 (接続モデルの段階7): ハーネス表、マークチューブデータ、電線切断リスト。
//!
//! 端、線番、線色、線径、長さ、端末処理はすべて接続の表 ([`crate::connection`]) から読む。行は実際の電線
//! (配線と芯の接続) で、端子台の渡り、重ねた端子、コネクタのかみ合わせには電線が無いので出さない。
//! 同じ2つの端子をつなぐ2本目以降の配線・芯は、接続の表では余りになるが、電線はあるので行にする。
//! 図面に無い値は空欄にし、足りない件数を `notes` で知らせる。

use crate::lang::Lang;
use crate::connection::{Conductor, ConnectionTable, Open, WireData};
use crate::model::{Project, Sheet};
use crate::natural::natural_cmp;
use crate::reports::{color_text, connection_part, csv_row, fmt_num};

pub const HARNESS_COLUMNS: [&str; 12] = [
    "ハーネス", "シート", "From", "To", "線番", "線色", "線径sq", "長さm", "電線品番", "ケーブル芯", "From端末処理", "To端末処理",
];

/// [`HARNESS_COLUMNS`] の英語。
const HARNESS_COLUMNS_EN: [&str; 12] = ["Harness", "Sheet", "From", "To", "Wire number", "Wire color", "Wire size (sq)", "Length (m)", "Wire part number", "Cable core", "From end treatment", "To end treatment"];

/// `lang` の列見出し ([`HARNESS_COLUMNS`] と同じ並び)。
pub fn harness_columns(lang: Lang) -> &'static [&'static str; 12] {
    match lang {
        Lang::Ja => &HARNESS_COLUMNS,
        Lang::En => &HARNESS_COLUMNS_EN,
    }
}
/// 文字の向きの列は無い (図面に持たないため)。
pub const MARK_TUBE_COLUMNS: [&str; 8] = ["線番", "端子", "行き先", "シート", "線色", "線径sq", "ケーブル芯", "個数"];

/// [`MARK_TUBE_COLUMNS`] の英語。
const MARK_TUBE_COLUMNS_EN: [&str; 8] = ["Wire number", "Terminal", "Destination", "Sheet", "Wire color", "Wire size (sq)", "Cable core", "Quantity"];

/// `lang` の列見出し ([`MARK_TUBE_COLUMNS`] と同じ並び)。
pub fn mark_tube_columns(lang: Lang) -> &'static [&'static str; 8] {
    match lang {
        Lang::Ja => &MARK_TUBE_COLUMNS,
        Lang::En => &MARK_TUBE_COLUMNS_EN,
    }
}
pub const WIRE_CUT_COLUMNS: [&str; 10] =
    ["線番", "From", "To", "電線品番", "線色", "線径sq", "長さm", "From端末処理", "To端末処理", "シート"];

/// [`WIRE_CUT_COLUMNS`] の英語。
const WIRE_CUT_COLUMNS_EN: [&str; 10] = ["Wire number", "From", "To", "Wire part number", "Wire color", "Wire size (sq)", "Length (m)", "From end treatment", "To end treatment", "Sheet"];

/// `lang` の列見出し ([`WIRE_CUT_COLUMNS`] と同じ並び)。
pub fn wire_cut_columns(lang: Lang) -> &'static [&'static str; 10] {
    match lang {
        Lang::Ja => &WIRE_CUT_COLUMNS,
        Lang::En => &WIRE_CUT_COLUMNS_EN,
    }
}

/// 名前のないハーネスの「ハーネス」欄。
pub const HARNESS_UNNAMED: &str = "(名前なし)";

/// 製造用の帳票1種。
pub struct ManufacturingTable {
    pub columns: &'static [&'static str],
    pub rows: Vec<Vec<String>>,
    /// 足りない値と、表に含めなかったものの件数。
    pub notes: Vec<String>,
}

impl ManufacturingTable {
    /// CSV本文。注記は行の後ろに、1件を1行 (1列目) で足す。
    pub fn csv(&self) -> String {
        let mut out = self.columns.join(",");
        out.push('\n');
        for row in &self.rows {
            out.push_str(&csv_row(row));
            out.push('\n');
        }
        for note in &self.notes {
            let mut row = vec![String::new(); self.columns.len()];
            row[0].clone_from(note);
            out.push_str(&csv_row(&row));
            out.push('\n');
        }
        out
    }
}

/// 帳票が読むもの。
struct Source<'a> {
    project: &'a Project,
    table: ConnectionTable,
    sheets: Vec<&'a Sheet>,
}

/// 両端が端子の電線1本。
struct Strand<'a> {
    ends: [usize; 2],
    conductor: Conductor,
    data: &'a WireData,
    treatments: [String; 2],
}

impl Source<'_> {
    fn with<T>(project: &Project, read: impl FnOnce(&Source) -> T) -> T {
        let (shown, table) = crate::connection::shown_with_table(project);
        read(&Source { project: &shown, table, sheets: shown.real_sheets().collect() })
    }

    /// 電線のある接続と、同じ端子間の2本目以降の配線・芯 (接続の記録は1本目のものなので、端末処理はルールだけ)。
    fn strands(&self) -> Vec<Strand<'_>> {
        let mut treatments = crate::connection_data::treatment_texts(self.project, &self.table);
        treatments.resize(self.table.connections.len(), Default::default());
        let connections = self.table.connections.iter().zip(treatments).filter(|(c, _)| is_wire(c.conductor));
        let parallel = self.table.open.iter().filter(|o| is_wire(o.conductor)).filter_map(|o| {
            let ends = o.parallel(&self.table.ends)?;
            let text = |end| crate::connection_data::ruled_treatment_text(self.project, &self.table, &o.data, end);
            Some(Strand { ends, conductor: o.conductor, data: &o.data, treatments: ends.map(text) })
        });
        connections
            .map(|(c, treatments)| Strand { ends: c.ends, conductor: c.conductor, data: &c.data, treatments })
            .chain(parallel)
            .collect()
    }

    fn sheet(&self, index: usize) -> String {
        self.sheets.get(index).map(|s| s.name.clone()).unwrap_or_default()
    }

    fn text(&self, end: usize) -> String {
        self.table.ends[end].text.clone()
    }

    fn part(&self, s: &Strand) -> String {
        connection_part(self.project, &self.sheets, s.data, s.conductor == Conductor::Core)
    }

    /// 行にしない配線・芯の本数。
    fn open(&self, keep: impl Fn(&Open) -> bool) -> usize {
        self.table.open.iter().filter(|o| is_wire(o.conductor) && o.parallel(&self.table.ends).is_none() && keep(o)).count()
    }
}

fn is_wire(conductor: Conductor) -> bool {
    matches!(conductor, Conductor::Wire | Conductor::Core)
}

/// 線番。無ければ同じネットの線番、それも無ければネットの名前 (ラベル・印)。
fn number(data: &WireData) -> String {
    match (&data.net_number, data.numbers.is_empty()) {
        (Some(number), true) => number.clone(),
        _ => crate::reports::number_text(data),
    }
}

fn sqs(data: &WireData) -> String {
    data.sqs.iter().map(|q| fmt_num(*q)).collect::<Vec<_>>().join(" / ")
}

fn length(data: &WireData) -> String {
    data.length_m.map(fmt_num).unwrap_or_default()
}

/// 件数があるときだけ注記を足す。
fn note(notes: &mut Vec<String>, count: usize, text: impl FnOnce(usize) -> String) {
    if count > 0 {
        notes.push(text(count));
    }
}

fn missing(rows: &[Vec<String>], column: usize) -> usize {
    rows.iter().filter(|r| r[column].is_empty()).count()
}

/// `columns`の順の番号順に並べる。`last_if_blank`が空の行は後ろ。
fn sort(rows: &mut [Vec<String>], columns: &[usize], last_if_blank: usize) {
    rows.sort_by(|a, b| {
        a[last_if_blank].is_empty().cmp(&b[last_if_blank].is_empty()).then_with(|| {
            columns.iter().map(|&i| natural_cmp(&a[i], &b[i])).find(|o| o.is_ne()).unwrap_or(std::cmp::Ordering::Equal)
        })
    });
}

fn unused_wires(lang: Lang, count: usize) -> String {
    match lang {
        Lang::Ja => format!("接続になっていない配線: {count}本 (この表に含みません)"),
        Lang::En => format!("Wires that are not connections: {count} (not included in this table)"),
    }
}

/// 長さの入っていない行の注記。
fn no_length(lang: Lang, count: usize) -> String {
    match lang {
        Lang::Ja => format!("長さ未入力: {count}件"),
        Lang::En => format!("Rows without a length: {count}"),
    }
}

/// ハーネス表: ハーネスの囲みに入る接続の、両端、長さ、端末処理。同じ名前の囲みは1つのハーネス。
/// 名前のない囲みの接続は [`HARNESS_UNNAMED`] として最後に出す。1つの接続が2つのハーネスを通るときは、名前を並べた1行にする (長さを2回数えない)。
pub fn harness_table(project: &Project) -> ManufacturingTable {
    let lang = project.lang;
    Source::with(project, |s| {
        let mut rows = Vec::new();
        let mut outside = 0;
        for c in s.strands() {
            if c.data.boundaries.is_empty() {
                outside += 1;
                continue;
            }
            let mut names: Vec<&str> = c.data.boundaries.iter().map(String::as_str).filter(|n| !n.is_empty()).collect();
            names.sort_by(|a, b| natural_cmp(a, b));
            let [from_end, to_end] = c.treatments.clone();
            rows.push(vec![
                names.join(", "),
                s.sheet(c.data.sheet),
                s.text(c.ends[0]),
                s.text(c.ends[1]),
                number(c.data),
                color_text(c.data, lang),
                sqs(c.data),
                length(c.data),
                s.part(&c),
                c.data.cores.join(", "),
                from_end,
                to_end,
            ]);
        }
        sort(&mut rows, &[0, 2, 3], 0);
        for row in rows.iter_mut().filter(|r| r[0].is_empty()) {
            row[0] = lang.pick(HARNESS_UNNAMED, "(unnamed)").into();
        }
        let mut notes = Vec::new();
        note(&mut notes, missing(&rows, 7), |n| no_length(lang, n));
        note(&mut notes, outside, |n| match lang {
            Lang::Ja => format!("ハーネスに入っていない接続: {n}件 (この表に含みません)"),
            Lang::En => format!("Connections outside a harness: {n} (not included in this table)"),
        });
        note(&mut notes, s.open(|o| !o.data.boundaries.is_empty()), |n| {
            match lang {
                Lang::Ja => format!("ハーネス内の接続になっていない配線: {n}本 (この表に含みません)"),
                Lang::En => format!("Wires in a harness that are not connections: {n} (not included in this table)"),
            }
        });
        ManufacturingTable { columns: harness_columns(lang), rows, notes }
    })
}

/// マークチューブデータ: 接続の端1つにつき1行 (個数1)。
pub fn mark_tube_data(project: &Project) -> ManufacturingTable {
    let lang = project.lang;
    Source::with(project, |s| {
        let mut rows = Vec::new();
        for c in s.strands() {
            for side in 0..2 {
                let end = c.ends[side];
                rows.push(vec![
                    number(c.data),
                    s.text(end),
                    s.text(c.ends[1 - side]),
                    s.sheet(s.table.ends[end].sheet),
                    color_text(c.data, lang),
                    sqs(c.data),
                    c.data.cores.join(", "),
                    "1".to_string(),
                ]);
            }
        }
        sort(&mut rows, &[0, 1, 2], 0);
        let mut notes = Vec::new();
        note(&mut notes, missing(&rows, 0), |n| match lang {
            Lang::Ja => format!("線番なし: {n}件"),
            Lang::En => format!("Rows without a wire number: {n}"),
        });
        note(&mut notes, s.open(|_| true), |n| unused_wires(lang, n));
        ManufacturingTable { columns: mark_tube_columns(lang), rows, notes }
    })
}

/// 電線切断リスト: 配線の接続1件につき1行。ケーブルの芯は、描いた配線に割り当てたものも含めて、
/// 単独の電線として切断しないので出さない。
pub fn wire_cut_list(project: &Project) -> ManufacturingTable {
    let lang = project.lang;
    Source::with(project, |s| {
        let mut rows: Vec<Vec<String>> = s
            .strands()
            .into_iter()
            .filter(|c| c.conductor == Conductor::Wire && c.data.cores.is_empty())
            .map(|c| {
                let part = s.part(&c);
                let [from_end, to_end] = c.treatments;
                vec![
                    number(c.data),
                    s.text(c.ends[0]),
                    s.text(c.ends[1]),
                    part,
                    color_text(c.data, lang),
                    sqs(c.data),
                    length(c.data),
                    from_end,
                    to_end,
                    s.sheet(c.data.sheet),
                ]
            })
            .collect();
        sort(&mut rows, &[0, 1, 2], 0);
        let mut notes = Vec::new();
        note(&mut notes, missing(&rows, 6), |n| no_length(lang, n));
        note(&mut notes, s.open(|o| o.conductor == Conductor::Wire), |n| unused_wires(lang, n));
        ManufacturingTable { columns: wire_cut_columns(lang), rows, notes }
    })
}

#[cfg(test)]
#[path = "manufacturing_tests.rs"]
mod tests;
