//! 製造用の帳票 (接続モデルの段階7): ハーネス表、マークチューブデータ、電線切断リスト。
//!
//! 端、線番、線色、線径、長さ、端末処理はすべて接続の表 ([`crate::connection`]) から読む。行は実際の電線
//! (配線と芯の接続) で、端子台の渡り、重ねた端子、コネクタのかみ合わせには電線が無いので出さない。
//! 図面に無い値は空欄にし、足りない件数を `notes` で知らせる。

use crate::connection::{Conductor, Connection, ConnectionTable, Open};
use crate::model::{Project, Sheet};
use crate::natural::natural_cmp;
use crate::reports::{color_text, connection_part, csv_row, fmt_num, number_text};

pub const HARNESS_COLUMNS: [&str; 12] = [
    "ハーネス", "シート", "From", "To", "線番", "線色", "線径sq", "長さm", "電線品番", "ケーブル芯", "From端末処理", "To端末処理",
];
/// 文字の向きの列は無い (図面に持たないため)。
pub const MARK_TUBE_COLUMNS: [&str; 8] = ["線番", "端子", "行き先", "シート", "線色", "線径sq", "ケーブル芯", "個数"];
pub const WIRE_CUT_COLUMNS: [&str; 10] =
    ["線番", "From", "To", "電線品番", "線色", "線径sq", "長さm", "From端末処理", "To端末処理", "シート"];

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
    /// 接続ごとの端末処理 (1つも無ければ空)。
    treatments: Vec<[String; 2]>,
}

impl Source<'_> {
    fn with<T>(project: &Project, read: impl FnOnce(&Source) -> T) -> T {
        let (shown, table) = crate::connection::shown_with_table(project);
        let treatments = crate::connection_data::treatment_texts(&shown, &table);
        read(&Source { project: &shown, table, sheets: shown.real_sheets().collect(), treatments })
    }

    /// 電線のある接続 (表の番号と接続)。
    fn wires(&self) -> impl Iterator<Item = (usize, &Connection)> {
        self.table.connections.iter().enumerate().filter(|(_, c)| is_wire(c.conductor))
    }

    fn sheet(&self, index: usize) -> String {
        self.sheets.get(index).map(|s| s.name.clone()).unwrap_or_default()
    }

    fn text(&self, end: usize) -> String {
        self.table.ends[end].text.clone()
    }

    fn treatment(&self, i: usize, side: usize) -> String {
        self.treatments.get(i).map(|t| t[side].clone()).unwrap_or_default()
    }

    fn part(&self, c: &Connection) -> String {
        connection_part(self.project, &self.sheets, &c.data, c.conductor == Conductor::Core)
    }

    fn open(&self, keep: impl Fn(&Open) -> bool) -> usize {
        self.table.open.iter().filter(|o| is_wire(o.conductor) && keep(o)).count()
    }
}

fn is_wire(conductor: Conductor) -> bool {
    matches!(conductor, Conductor::Wire | Conductor::Core)
}

fn sqs(c: &Connection) -> String {
    c.data.sqs.iter().map(|q| fmt_num(*q)).collect::<Vec<_>>().join(" / ")
}

fn length(c: &Connection) -> String {
    c.data.length_m.map(fmt_num).unwrap_or_default()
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

fn unused_wires(count: usize) -> String {
    format!("接続になっていない配線: {count}本 (この表に含みません)")
}

/// ハーネス表: ハーネスの囲みに入る接続の、両端、長さ、端末処理。同じ名前の囲みは1つのハーネス。
/// 1つの接続が2つのハーネスを通るときは、名前を並べた1行にする (長さを2回数えない)。
pub fn harness_table(project: &Project) -> ManufacturingTable {
    Source::with(project, |s| {
        let mut rows = Vec::new();
        let mut outside = 0;
        for (i, c) in s.wires() {
            if c.data.boundaries.is_empty() {
                outside += 1;
                continue;
            }
            let mut names = c.data.boundaries.clone();
            names.sort_by(|a, b| natural_cmp(a, b));
            rows.push(vec![
                names.join(", "),
                s.sheet(c.data.sheet),
                s.text(c.ends[0]),
                s.text(c.ends[1]),
                number_text(&c.data),
                color_text(&c.data),
                sqs(c),
                length(c),
                s.part(c),
                c.data.cores.join(", "),
                s.treatment(i, 0),
                s.treatment(i, 1),
            ]);
        }
        sort(&mut rows, &[0, 2, 3], 0);
        let mut notes = Vec::new();
        note(&mut notes, missing(&rows, 7), |n| format!("長さ未入力: {n}件"));
        note(&mut notes, outside, |n| format!("ハーネスに入っていない接続: {n}件 (この表に含みません)"));
        note(&mut notes, s.open(|o| !o.data.boundaries.is_empty()), |n| {
            format!("ハーネス内の接続になっていない配線: {n}本 (この表に含みません)")
        });
        ManufacturingTable { columns: &HARNESS_COLUMNS, rows, notes }
    })
}

/// マークチューブデータ: 接続の端1つにつき1行 (個数1)。
pub fn mark_tube_data(project: &Project) -> ManufacturingTable {
    Source::with(project, |s| {
        let mut rows = Vec::new();
        for (_, c) in s.wires() {
            for side in 0..2 {
                let end = c.ends[side];
                rows.push(vec![
                    number_text(&c.data),
                    s.text(end),
                    s.text(c.ends[1 - side]),
                    s.sheet(s.table.ends[end].sheet),
                    color_text(&c.data),
                    sqs(c),
                    c.data.cores.join(", "),
                    "1".to_string(),
                ]);
            }
        }
        sort(&mut rows, &[0, 1, 2], 0);
        let mut notes = Vec::new();
        note(&mut notes, missing(&rows, 0), |n| format!("線番なし: {n}件"));
        note(&mut notes, s.open(|_| true), unused_wires);
        ManufacturingTable { columns: &MARK_TUBE_COLUMNS, rows, notes }
    })
}

/// 電線切断リスト: 配線の接続1件につき1行。ケーブルの芯は単独の電線として切断しないので出さない。
pub fn wire_cut_list(project: &Project) -> ManufacturingTable {
    Source::with(project, |s| {
        let mut rows: Vec<Vec<String>> = s
            .wires()
            .filter(|(_, c)| c.conductor == Conductor::Wire)
            .map(|(i, c)| {
                vec![
                    number_text(&c.data),
                    s.text(c.ends[0]),
                    s.text(c.ends[1]),
                    s.part(c),
                    color_text(&c.data),
                    sqs(c),
                    length(c),
                    s.treatment(i, 0),
                    s.treatment(i, 1),
                    s.sheet(c.data.sheet),
                ]
            })
            .collect();
        sort(&mut rows, &[0, 1, 2], 0);
        let mut notes = Vec::new();
        note(&mut notes, missing(&rows, 6), |n| format!("長さ未入力: {n}件"));
        note(&mut notes, s.open(|o| o.conductor == Conductor::Wire), unused_wires);
        ManufacturingTable { columns: &WIRE_CUT_COLUMNS, rows, notes }
    })
}

#[cfg(test)]
#[path = "manufacturing_tests.rs"]
mod tests;
