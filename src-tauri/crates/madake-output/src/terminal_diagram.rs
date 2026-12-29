//! 端子接続図 (グラフィカル、spec §1.2)。EPLANの端子図様式で端子台1つを1ページに描く。
//!
//! - 中央に**端子ストリップ** (端子番号入りの箱を縦に積む)。予備端子は薄く塗って残す
//! - **外部側 (盤外) は左、内部側 (盤内) は右**。各端子から引出線を伸ばし、その先に接続先
//!   (`参照記号:ピン番号` またはネットラベル名)、引出線の下に電線の仕様 (線色・sq・品番) を書く
//! - 同じハーネスに属する電線は引出線の外端で**ブラケット**にまとめ、ハーネス名を記す
//! - 隣り合う端子のサドルジャンパは端子箱の**内部側の縁**に縦線で描く
//!
//! 行データは [`madake_base::terminal_chart::terminal_chart`] がただ1つの情報源で、ここは描画だけを行う。
//! 用紙・図枠・表題欄は帳票ページ ([`crate::report_sheet`]) と共通。

use madake_base::Lang;
use madake_base::model::{EntityId, Project};
use crate::report_sheet::{
    body_bottom, fit_text, page_open, report_title_block, table_top, text_width, ReportKind,
    ReportMeta, REPORT_PAPER,
};
use madake_base::svg::{line_el, rect_el, text_el, CELL_PAD, FRAME_MARGIN, FRAME_STROKE};
use madake_base::terminal_chart::{terminal_block_ids, terminal_chart_in_project, terminal_sort_key, ProjectCharts, TerminalChart, TerminalRow};

/// 端子箱の幅 (mm)。
const BOX_W: f64 = 24.0;
/// 端子箱の高さ (mm)。
const BOX_H: f64 = 7.0;
/// 端子の縦ピッチ (mm)。箱の高さ+隙間。
const TERM_PITCH: f64 = 10.0;
/// 端子番号の文字高さ (mm)。
const NUMBER_FONT: f64 = 3.0;
/// 引出線の長さ (端子箱の縁から) mm。
const LEAD_LEN: f64 = 34.0;
/// 接続先表記の文字高さ (mm)。
const LABEL_FONT: f64 = 2.6;
/// 電線仕様・注記の文字高さ (mm)。
const NOTE_FONT: f64 = 2.0;
/// 引出線から電線仕様のベースラインまで (mm、線の下)。
const NOTE_DY: f64 = 2.6;
/// 引出線の外端と接続先表記の間に空ける帯 (mm)。ブラケットとハーネス名がここに入る。
const HARNESS_ZONE: f64 = 20.0;
/// ブラケットの腕 (端子箱側へ伸びる短い横線) の長さ (mm)。
const BRACKET_ARM: f64 = 2.5;
/// ジャンパの縦線を端子箱の内部側の縁からどれだけ離すか (mm)。
const JUMPER_OFFSET: f64 = 3.0;
/// 段ごとの配線レーンの間隔 (mm)。
const JUMPER_LANE_GAP: f64 = 3.0;
/// 見出し (外部側/内部側) の文字高さ (mm)。
const CAPTION_FONT: f64 = 2.8;
/// 本文上端から最初の端子の中心まで (mm)。見出しの分を空ける。
const CAPTION_GAP: f64 = 8.0;
/// 予備端子の箱の塗り。
const SPARE_FILL: &str = "#f0f0f0";
/// 結線済みの端子の箱の塗り。
const BOX_FILL: &str = "#ffffff";
/// 補助的な注記 (予備・ジャンパ名・ハーネス名) の文字色。
const NOTE_FILL: &str = "#555555";
/// 外部側 (紙の左) の見出し。
pub const OUTSIDE_CAPTION: &str = "外部側 (盤外)";
/// 内部側 (紙の右) の見出し。
pub const INSIDE_CAPTION: &str = "内部側 (盤内)";
/// 予備端子に添える注記。
pub const SPARE_NOTE: &str = "(予備)";
/// ジャンパに添える注記。
pub const JUMPER_NOTE: &str = "サドルジャンパ";
const OUTSIDE_CAPTION_EN: &str = "External side (outside the panel)";
const INSIDE_CAPTION_EN: &str = "Internal side (inside the panel)";
const SPARE_NOTE_EN: &str = "(spare)";
const JUMPER_NOTE_EN: &str = "Saddle jumper";

/// 端子ストリップの中心X (mm)。
fn center_x() -> f64 {
    REPORT_PAPER.dimensions_mm().0 / 2.0
}

/// 端子箱の左端X / 右端X (mm)。
fn box_left() -> f64 {
    center_x() - BOX_W / 2.0
}
fn box_right() -> f64 {
    center_x() + BOX_W / 2.0
}

/// 本文に使える一番右のX (mm。図枠とセル余白の内側)。段レーンの帯の右端。
fn right_inner() -> f64 {
    REPORT_PAPER.dimensions_mm().0 - FRAME_MARGIN - CELL_PAD
}

/// 段ごとのジャンパレーンのために紙の**右端側**に確保する帯の幅 (mm)。単段なら不要 (0)。
///
/// レーンは`HARNESS_ZONE` (引出線の外端からブラケットとハーネス名が入る20mmの帯) の
/// **外側**に置かなければならない。中に置くと、行を飛び越えるジャンパの縦線・横線・
/// 「サドルジャンパ」の注記がハーネス名の文字の上を走ってしまう (レビューのImportant 4)。
/// 接続先表記の帯の右端をこの幅だけ詰めて ([`Side::label_width`])、レーンと注記の場所を空ける。
fn jumper_lane_band(level_count: usize) -> f64 {
    if level_count <= 1 {
        return 0.0;
    }
    (level_count - 1) as f64 * JUMPER_LANE_GAP
        + CELL_PAD
        + text_width(JUMPER_NOTE, NOTE_FONT)
        + CELL_PAD
}

/// ページ内k番目 (0始まり) の端子の中心Y (mm)。
fn row_y(k: usize) -> f64 {
    table_top() + CAPTION_GAP + k as f64 * TERM_PITCH
}

/// この端子台の段 (レベル) の一覧 (段記号の昇順)。単段の端子台では空になる。
/// 段を**列**で表す (G6) ときの列の並び順の正。
fn levels_of(rows: &[TerminalRow]) -> Vec<String> {
    let mut levels: Vec<String> = rows
        .iter()
        .filter(|r| !r.level.is_empty())
        .map(|r| r.level.clone())
        .collect();
    levels.sort();
    levels.dedup();
    levels
}

/// ある端子の箱の (左端X, 幅) mm。端子ストリップを段の数だけの列に割り、
/// その端子の段の列に置く。単段の端子台ではストリップ全体が1列になる (従来と同じ)。
fn box_cell(levels: &[String], row: &TerminalRow) -> (f64, f64) {
    let cols = levels.len().max(1);
    let w = BOX_W / cols as f64;
    let col = levels.iter().position(|l| *l == row.level).unwrap_or(0);
    (box_left() + col as f64 * w, w)
}

/// 1ページに描ける端子の数。用紙の高さと端子ピッチから決まる固定値。
pub fn terminals_per_page() -> usize {
    let usable = body_bottom() - (row_y(0) - BOX_H / 2.0);
    ((usable / TERM_PITCH).floor() as usize).max(1)
}

/// 図の左右。外部側が左、内部側が右。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    /// 外部側 (盤外)。紙の左。
    Outside,
    /// 内部側 (盤内)。紙の右。
    Inside,
}

impl Side {
    /// 左なら-1、右なら+1。
    fn dir(self) -> f64 {
        match self {
            Side::Outside => -1.0,
            Side::Inside => 1.0,
        }
    }

    /// 端子ストリップ全体のこちら側の縁のX (引出線の外端・ジャンパ線の基準)。
    fn box_edge(self) -> f64 {
        match self {
            Side::Outside => box_left(),
            Side::Inside => box_right(),
        }
    }

    /// ある端子の箱そのもののこちら側の縁のX (段の列に置かれた箱の縁)。
    fn cell_edge(self, cell: (f64, f64)) -> f64 {
        match self {
            Side::Outside => cell.0,
            Side::Inside => cell.0 + cell.1,
        }
    }

    /// 引出線の外端X (ブラケットもここに立つ)。
    fn lead_end(self) -> f64 {
        self.box_edge() + self.dir() * LEAD_LEN
    }

    /// 接続先表記の基準X。
    fn label_x(self) -> f64 {
        self.lead_end() + self.dir() * HARNESS_ZONE
    }

    /// 接続先表記・見出しの揃え。
    fn anchor(self) -> &'static str {
        match self {
            Side::Outside => "end",
            Side::Inside => "start",
        }
    }

    /// 接続先表記に使える幅 (mm)。内部側は段レーンの帯 (`lane_band`。
    /// [`jumper_lane_band`]。単段なら0) の分だけ短くなる — レーンの縦線と注記が
    /// 接続先表記の文字に重ならないようにするため。
    fn label_width(self, lane_band: f64) -> f64 {
        match self {
            Side::Outside => self.label_x() - FRAME_MARGIN - CELL_PAD,
            Side::Inside => right_inner() - self.label_x() - lane_band,
        }
    }

    /// この側の接続先表記。
    fn target(self, row: &TerminalRow) -> &str {
        match self {
            Side::Outside => &row.external,
            Side::Inside => &row.internal,
        }
    }

    /// この側の電線の仕様。
    fn wire(self, row: &TerminalRow) -> &str {
        match self {
            Side::Outside => &row.printed.external,
            Side::Inside => &row.printed.internal,
        }
    }

    /// この側の電線が属するハーネス名。
    fn harness(self, row: &TerminalRow) -> &str {
        match self {
            Side::Outside => &row.external_harness,
            Side::Inside => &row.internal_harness,
        }
    }

    /// この側に電線が繋がっているか (引出線を描くか)。
    fn wired(self, row: &TerminalRow) -> bool {
        !self.wire(row).is_empty() || !self.target(row).is_empty()
    }

    fn caption(self, lang: Lang) -> &'static str {
        match self {
            Side::Outside => lang.pick(OUTSIDE_CAPTION, OUTSIDE_CAPTION_EN),
            Side::Inside => lang.pick(INSIDE_CAPTION, INSIDE_CAPTION_EN),
        }
    }
}

/// 端子台1つの端子接続図。**1端子台=1ページ**で、端子が1ページに収まらないときだけ
/// [`terminals_per_page`] ごとに分け、ページ表題に端子の範囲を書く。
/// `tb_id` が端子台シンボルでなければ1ページも返さない。
pub fn terminal_diagram_svg(project: &Project, tb_id: EntityId) -> Vec<String> {
    terminal_chart_in_project(project, tb_id).map(|chart| diagram_pages(project, chart)).unwrap_or_default()
}

fn diagram_pages(project: &Project, chart: TerminalChart) -> Vec<String> {
    let meta = ReportMeta::from_project(project);
    let base = format!("{} {}", ReportKind::TerminalDiagram.title_in(project.lang), chart.reference);
    let per_page = terminals_per_page();
    let chunks: Vec<&[TerminalRow]> = if chart.rows.is_empty() {
        vec![&[]]
    } else {
        chart.rows.chunks(per_page).collect()
    };
    let total = chunks.len();
    chunks
        .into_iter()
        .enumerate()
        .map(|(i, rows)| {
            // 表題の範囲は「そのページに載る端子の最小〜最大」。行の並べ替え順 (row_order) では
            // 先頭・末尾の行が最小・最大とは限らないので、端子番号で取り直す
            let span = (
                rows.iter().min_by_key(|r| terminal_sort_key(&r.terminal)),
                rows.iter().max_by_key(|r| terminal_sort_key(&r.terminal)),
            );
            let title = match (total, span) {
                (1, _) | (_, (None, _)) | (_, (_, None)) => base.clone(),
                (_, (Some(min), Some(max))) => {
                    match project.lang {
                        Lang::Ja => format!("{base} (端子 {}〜{})", min.terminal, max.terminal),
                        Lang::En => format!("{base} (terminals {} to {})", min.terminal, max.terminal),
                    }
                }
            };
            // 段の列はページをまたいで同じ並びになるよう、チャート全体から決める
            let levels = levels_of(&chart.rows);
            let mut out = page_open(&title);
            draw_captions(&mut out, &levels, project.lang);
            draw_strip(&mut out, rows, &levels, project.lang);
            for side in [Side::Outside, Side::Inside] {
                draw_side(&mut out, rows, side, &levels);
                draw_brackets(&mut out, rows, side);
            }
            draw_jumpers(&mut out, rows, &chart.jumpers, &levels, project.lang);
            report_title_block(&mut out, &title, &meta, i + 1, total);
            out.push_str("</svg>\n");
            out
        })
        .collect()
}

/// プロジェクト内の全端子台の端子接続図 (シート順→参照記号順)。
/// 端子台が1つも無ければ、見出しだけの空のページを1枚返す。
pub fn terminal_diagrams_svg(project: &Project) -> Vec<String> {
    let ids = terminal_block_ids(project);
    if ids.is_empty() {
        let mut out = page_open(ReportKind::TerminalDiagram.title_in(project.lang));
        draw_captions(&mut out, &[], project.lang);
        report_title_block(
            &mut out,
            ReportKind::TerminalDiagram.title_in(project.lang),
            &ReportMeta::from_project(project),
            1,
            1,
        );
        out.push_str("</svg>\n");
        return vec![out];
    }
    let charts = ProjectCharts::new(project);
    ids.into_iter()
        .filter_map(|id| charts.chart(id))
        .flat_map(|chart| diagram_pages(project, chart))
        .collect()
}

/// 左右の見出し (外部側 / 内部側) と、多段端子台なら段の列の見出し (段記号)。
fn draw_captions(out: &mut String, levels: &[String], lang: Lang) {
    for side in [Side::Outside, Side::Inside] {
        text_el(
            out,
            side.label_x(),
            table_top() + CAPTION_FONT,
            CAPTION_FONT,
            "#000",
            side.anchor(),
            side.caption(lang),
        );
    }
    // 段を列で表すので、どの列がどの段かを列の真上に書く (単段の端子台には付けない)
    let w = BOX_W / levels.len().max(1) as f64;
    for (col, level) in levels.iter().enumerate() {
        text_el(
            out,
            box_left() + (col as f64 + 0.5) * w,
            table_top() + CAPTION_FONT,
            CAPTION_FONT,
            "#000",
            "middle",
            level,
        );
    }
}

/// 端子ストリップ (端子番号入りの箱を縦に積む)。多段端子台では段ごとの列に置く。
/// 予備端子は薄塗り+注記。
fn draw_strip(out: &mut String, rows: &[TerminalRow], levels: &[String], lang: Lang) {
    for (k, row) in rows.iter().enumerate() {
        let y = row_y(k);
        let (left, w) = box_cell(levels, row);
        rect_el(
            out,
            left,
            y - BOX_H / 2.0,
            w,
            BOX_H,
            if row.spare { SPARE_FILL } else { BOX_FILL },
            "#000",
            FRAME_STROKE,
        );
        text_el(
            out,
            left + w / 2.0,
            y + NUMBER_FONT * 0.35,
            NUMBER_FONT,
            "#000",
            "middle",
            &row.terminal,
        );
        if row.spare {
            text_el(
                out,
                box_left() - CELL_PAD,
                y + NOTE_FONT * 0.35,
                NOTE_FONT,
                NOTE_FILL,
                "end",
                lang.pick(SPARE_NOTE, SPARE_NOTE_EN),
            );
        }
    }
}

/// 片側の引出線・接続先表記・電線仕様。引出線は**その端子の箱の縁**から伸びるので、
/// 多段端子台では内側の列の端子ほど引出線が長くなる (間の列は別の行なので重ならない)。
fn draw_side(out: &mut String, rows: &[TerminalRow], side: Side, levels: &[String]) {
    for (k, row) in rows.iter().enumerate() {
        if !side.wired(row) {
            continue;
        }
        let y = row_y(k);
        let edge = side.cell_edge(box_cell(levels, row));
        line_el(out, edge, y, side.lead_end(), y, FRAME_STROKE, "#000");
        let target = side.target(row);
        if !target.is_empty() {
            text_el(
                out,
                side.label_x(),
                y + LABEL_FONT * 0.35,
                LABEL_FONT,
                "#000",
                side.anchor(),
                &fit_text(target, side.label_width(jumper_lane_band(levels.len())), LABEL_FONT),
            );
        }
        let wire = side.wire(row);
        if !wire.is_empty() {
            text_el(
                out,
                side.lead_end() + side.dir() * -CELL_PAD,
                y + NOTE_DY,
                NOTE_FONT,
                "#000",
                match side {
                    Side::Outside => "start",
                    Side::Inside => "end",
                },
                &fit_text(wire, LEAD_LEN - CELL_PAD * 2.0, NOTE_FONT),
            );
        }
    }
}

/// 片側のハーネスのブラケット。**同じハーネス名の電線を1つの角括弧にまとめ**、
/// ページ内の最初の端子から最後の端子までを括ってハーネス名を書く。
/// 1本だけのハーネスは括弧を描かず名前だけを添え、ハーネスに属さない電線には何も付けない。
fn draw_brackets(out: &mut String, rows: &[TerminalRow], side: Side) {
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (k, row) in rows.iter().enumerate() {
        let name = side.harness(row);
        if name.is_empty() || !side.wired(row) {
            continue;
        }
        match groups.iter_mut().find(|(n, _)| n == name) {
            Some((_, members)) => members.push(k),
            None => groups.push((name.to_string(), vec![k])),
        }
    }
    let x = side.lead_end();
    for (name, members) in groups {
        let (top, bottom) = (row_y(members[0]), row_y(members[members.len() - 1]));
        if members.len() > 1 {
            line_el(out, x, top, x, bottom, FRAME_STROKE, "#000");
            for y in [top, bottom] {
                line_el(out, x, y, x + side.dir() * -BRACKET_ARM, y, FRAME_STROKE, "#000");
            }
        }
        text_el(
            out,
            x + side.dir() * CELL_PAD,
            (top + bottom) / 2.0 + NOTE_FONT * 0.35,
            NOTE_FONT,
            NOTE_FILL,
            side.anchor(),
            &fit_text(&name, HARNESS_ZONE - CELL_PAD * 2.0, NOTE_FONT),
        );
    }
}

/// あるジャンパを描く縦線のX (mm)。
///
/// **隣り合う行どうし**(同じ極の段違い"1a-1b"のような、必ず隣り合うジャンパ。段は
/// クラスタで必ず隣り合う並びになるので、間に他の段の行は挟まらない) は、箱のすぐ外の
/// 共通レーン (単段の端子台と同じ位置) でよい。**隣り合わない行どうし**(同じ段の隣り合う
/// 極どうし"1a-2a"のような、途中に**別の段**の行を挟むジャンパ) は、段ごとに割り当てた
/// 専用レーンを使う。すべての行の引出線は`Side::Inside.lead_end()`より内側で終わる
/// ([`draw_side`])ので、レーンをそこより外に置けば、途中に挟まる他の段の行の引出線を
/// 一切横切らない (段ごとの配線レーン、Task 4)。
///
/// レーンは紙の**右端側に確保した帯** ([`jumper_lane_band`]) に並べる。
/// `HARNESS_ZONE` (引出線の外端から20mm。ブラケットとハーネス名の帯) の中に置くと
/// ハーネス名の上を走ってしまい、接続先表記の帯にそのまま置くと接続先の文字と重なるため
/// (接続先表記の幅はこの帯の分だけ詰めてある)。
fn jumper_lane(levels: &[String], level: &str, adjacent_rows: bool) -> f64 {
    if adjacent_rows || levels.len() <= 1 {
        return box_right() + JUMPER_OFFSET;
    }
    let idx = levels.iter().position(|l| l == level).unwrap_or(0);
    right_inner() - (levels.len() - 1 - idx) as f64 * JUMPER_LANE_GAP
}

/// サドルジャンパ。端子箱の**内部側の縁**に縦線で描く (両端に短い横線)。
/// このページに両方の端子が載っているジャンパだけを描き、注記はレーンごとに1回だけ添える。
fn draw_jumpers(
    out: &mut String,
    rows: &[TerminalRow],
    jumpers: &[(String, String)],
    levels: &[String], lang: Lang,
) {
    let index = |no: &str| rows.iter().position(|r| r.terminal == no);
    // 段レーンの帯の一番左のレーン。注記はその左に (右揃えで) 添えるので、
    // どのレーンのぶんでも紙からはみ出さず、レーンの縦線の上にも乗らない
    let lane_left = right_inner() - levels.len().saturating_sub(1) as f64 * JUMPER_LANE_GAP;
    let mut noted: Vec<f64> = Vec::new();
    for (a, b) in jumpers {
        let (Some(ka), Some(kb)) = (index(a), index(b)) else {
            continue;
        };
        let adjacent_rows = ka.abs_diff(kb) == 1;
        let x = jumper_lane(levels, &rows[ka].level, adjacent_rows);
        let (ya, yb) = (row_y(ka), row_y(kb));
        line_el(out, x, ya, x, yb, FRAME_STROKE, "#000");
        for k in [ka, kb] {
            let y = row_y(k);
            let edge = Side::Inside.cell_edge(box_cell(levels, &rows[k]));
            line_el(out, edge, y, x, y, FRAME_STROKE, "#000");
        }
        if !noted.iter().any(|n| (n - x).abs() < 1e-9) {
            let (note_x, anchor) = if adjacent_rows || levels.len() <= 1 {
                (x + CELL_PAD, "start")
            } else {
                (lane_left - CELL_PAD, "end")
            };
            text_el(
                out,
                note_x,
                (ya + yb) / 2.0 + NOTE_FONT * 0.35,
                NOTE_FONT,
                NOTE_FILL,
                anchor,
                lang.pick(JUMPER_NOTE, JUMPER_NOTE_EN),
            );
            noted.push(x);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use madake_base::command::{Command, Engine};
    use madake_base::geometry::Point;
    use madake_base::model::*;
    use uuid::Uuid;

    /// タグの属性値。
    fn attr(tag: &str, name: &str) -> String {
        let key = format!("{name}=\"");
        let i = tag.find(&key).unwrap_or_else(|| panic!("{name} in {tag}")) + key.len();
        let rest = &tag[i..];
        rest[..rest.find('"').expect("属性の終端")].to_string()
    }

    fn num(tag: &str, name: &str) -> f64 {
        attr(tag, name).parse().expect("数値")
    }

    /// 描画テキストを (x, y, 内容) で取り出す。
    fn texts(svg: &str) -> Vec<(f64, f64, String)> {
        svg.split("<text")
            .skip(1)
            .filter_map(|s| {
                let (tag, rest) = s.split_once('>')?;
                let body = rest.split_once("</text>")?.0.to_string();
                Some((num(tag, "x"), num(tag, "y"), body))
            })
            .collect()
    }

    /// 直線を (x1, y1, x2, y2) で取り出す。
    fn lines(svg: &str) -> Vec<(f64, f64, f64, f64)> {
        svg.split("<line ")
            .skip(1)
            .filter_map(|s| {
                let tag = s.split_once("/>")?.0;
                Some((num(tag, "x1"), num(tag, "y1"), num(tag, "x2"), num(tag, "y2")))
            })
            .collect()
    }

    /// 矩形を (x, y, 幅, 高さ, 塗り) で取り出す。
    fn rects(svg: &str) -> Vec<(f64, f64, f64, f64, String)> {
        svg.split("<rect ")
            .skip(1)
            .filter_map(|s| {
                let tag = s.split_once("/>")?.0;
                Some((
                    num(tag, "x"),
                    num(tag, "y"),
                    num(tag, "width"),
                    num(tag, "height"),
                    attr(tag, "fill"),
                ))
            })
            .collect()
    }

    /// 端子箱 (高さがBOX_Hの矩形) だけを上から順に。多段端子台では幅が段数ぶん狭くなる。
    fn boxes(svg: &str) -> Vec<(f64, f64, f64, f64, String)> {
        let mut v: Vec<_> = rects(svg)
            .into_iter()
            .filter(|r| (r.3 - BOX_H).abs() < 1e-9)
            .collect();
        v.sort_by(|a, b| a.1.partial_cmp(&b.1).expect("y"));
        v
    }

    /// ストリップの範囲にある縦線 (ブラケット・ジャンパ)。
    fn vertical_lines(svg: &str) -> Vec<(f64, f64, f64, f64)> {
        lines(svg)
            .into_iter()
            .filter(|l| (l.0 - l.2).abs() < 1e-9 && l.1 < body_bottom() && l.3 < body_bottom())
            .collect()
    }

    fn text_at(svg: &str, body: &str) -> (f64, f64) {
        let hit: Vec<_> = texts(svg).into_iter().filter(|t| t.2 == body).collect();
        assert_eq!(hit.len(), 1, "「{body}」が1つだけあるはず: {hit:?}");
        (hit[0].0, hit[0].1)
    }

    fn symbol(symbol_id: &str, reference: &str, x: f64, y: f64) -> Entity {
        Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: symbol_id.into(),
            at: Point::new(x, y),
            rotation: 0,
            mirror: false,
            reference: reference.into(),
            value: String::new(),
            attrs: Default::default(),
        })
    }

    fn wire(a: (f64, f64), b: (f64, f64), color: &str, sq: f64, part: Option<&str>) -> Entity {
        Entity::Wire(Wire {
            id: Uuid::new_v4(),
            points: vec![Point::new(a.0, a.1), Point::new(b.0, b.1)],
            color: color.into(),
            sq,
            length_m: None,
            length_source: Default::default(),
            part_no: part.map(str::to_string),
            net: None,
            dashed: false, weight_mm: None,
            net_fixed: false,
            number: None,
            net_name: None,
        })
    }

    /// 6極端子台TB1 (150,100・ジャンパ1-2) を1枚のシートに置いたプロジェクト。
    ///
    /// 端子1・2・3・5の**外部側 (紙の右)** に RE1/RE2/RE3/RE5、端子1・2・5の
    /// **内部側 (紙の左)** に RI1/RI2/RI5 を繋ぐ。端子4・6は予備。
    /// 外部側の端子1〜3の電線だけをハーネスW10の囲みに入れる。
    fn demo() -> (Project, EntityId) {
        let mut engine = Engine::new(Project::new("端子接続図デモ"));
        let sheet_id = engine.project().sheets[0].id;
        let mut tb = SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "terminal_block_6p".into(),
            at: Point::new(150.0, 100.0),
            rotation: 0,
            mirror: false,
            reference: "TB1".into(),
            value: "BN 6P".into(),
            attrs: Default::default(),
        };
        tb.attrs.insert("jumpers".into(), "1-2".into());
        let tb_id = tb.id;
        let mut entities = vec![Entity::Symbol(tb)];
        // 端子i (1..=6) の中心Y
        let ty = |i: usize| 100.0 + (i as f64 - 1.0 - 2.5) * 5.0;
        for i in [1usize, 2, 3, 5] {
            entities.push(symbol("resistor", &format!("RE{i}"), 177.5, ty(i)));
            let (color, sq, part) = match i {
                1 => ("red", 0.75, Some("KIV0.75R")),
                2 => ("black", 0.75, None),
                3 => ("white", 1.25, None),
                _ => ("blue", 2.0, None),
            };
            entities.push(wire((152.5, ty(i)), (170.0, ty(i)), color, sq, part));
        }
        for i in [1usize, 2, 5] {
            entities.push(symbol("resistor", &format!("RI{i}"), 132.5, ty(i)));
            entities.push(wire((140.0, ty(i)), (147.5, ty(i)), "green", 0.5, None));
        }
        entities.push(Entity::Harness(Harness {
            id: Uuid::new_v4(),
            points: madake_base::harness::rect_points(
                Point::new(151.0, 85.0),
                Point::new(171.0, 99.0),
            ),
            name: "W10".into(),
            note: String::new(),
        }));
        for entity in entities {
            engine
                .execute(Command::AddEntity { sheet_id, entity })
                .expect("追加");
        }
        (engine.project().clone(), tb_id)
    }

    /// The terminal strip is drawn as one numbered box per terminal, stacked from top to bottom in terminal order.
    /// 端子ストリップは端子1個につき1つの番号入りの箱として、端子番号の順に上から下へ縦に積まれる。
    #[test]
    fn the_strip_stacks_one_numbered_box_per_terminal() {
        let (project, tb) = demo();
        let pages = terminal_diagram_svg(&project, tb);
        assert_eq!(pages.len(), 1, "6極は1ページ");
        let boxes = boxes(&pages[0]);
        assert_eq!(boxes.len(), 6, "端子6個");
        for (k, b) in boxes.iter().enumerate() {
            assert_eq!(b.0, box_left(), "箱は同じ左端に揃う");
            assert!((b.1 + BOX_H / 2.0 - row_y(k)).abs() < 1e-9, "{k}番目のY");
        }
        // 番号は箱の中央に、上から 1,2,…,6
        let numbers: Vec<String> = texts(&pages[0])
            .into_iter()
            .filter(|t| (t.0 - center_x()).abs() < 1e-9)
            .map(|t| t.2)
            .collect();
        assert_eq!(numbers, ["1", "2", "3", "4", "5", "6"]);
    }

    /// The terminal diagram follows the same row order as the chart (the editor): when `row_order` groups the jumpered poles first, the strip's boxes stack in that order too, not plain terminal-number order.
    /// 端子接続図はチャート(エディタ)と同じ並び順に従う: `row_order`でジャンパの掛かった極をまとめると、ストリップの箱もその順に積まれ、単純な端子番号順にはならない。
    #[test]
    fn the_strip_follows_the_chart_row_order_not_plain_terminal_order() {
        let mut engine = Engine::new(Project::new("並べ替え"));
        let sheet_id = engine.project().sheets[0].id;
        let mut tb = SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "terminal_block_6p".into(),
            at: Point::new(150.0, 100.0),
            rotation: 0,
            mirror: false,
            reference: "TB1".into(),
            value: String::new(),
            attrs: Default::default(),
        };
        tb.attrs.insert("jumpers".into(), "5-6".into());
        tb.attrs.insert("row_order".into(), "jumper".into());
        let tb_id = tb.id;
        engine
            .execute(Command::AddEntity { sheet_id, entity: Entity::Symbol(tb) })
            .expect("追加");
        let pages = terminal_diagram_svg(engine.project(), tb_id);
        let numbers: Vec<String> = texts(&pages[0])
            .into_iter()
            .filter(|t| (t.0 - center_x()).abs() < 1e-9)
            .map(|t| t.2)
            .collect();
        assert_eq!(
            numbers,
            ["5", "6", "1", "2", "3", "4"],
            "ジャンパの掛かった5・6が先頭に積まれる (端子台チャートと同じ並び)"
        );
    }

    /// The outside of the panel is drawn to the left of the strip and the inside to the right, each under its own caption.
    /// 盤外 (外部側) はストリップの左、盤内 (内部側) は右に描かれ、それぞれ見出しが付く。
    #[test]
    fn the_outside_is_on_the_left_and_the_inside_on_the_right() {
        let (project, tb) = demo();
        let svg = &terminal_diagram_svg(&project, tb)[0];
        let (ext_x, _) = text_at(svg, "RE1:1");
        let (int_x, _) = text_at(svg, "RI1:2");
        assert!(ext_x < box_left(), "外部側の接続先は左: {ext_x}");
        assert!(int_x > box_right(), "内部側の接続先は右: {int_x}");
        assert!(text_at(svg, OUTSIDE_CAPTION).0 < center_x(), "見出しも左");
        assert!(text_at(svg, INSIDE_CAPTION).0 > center_x(), "見出しも右");
        // 引出線は端子箱の縁から外へ伸びる
        let leads = lines(svg);
        assert!(
            leads.iter().any(|l| l.0 == box_left() && l.2 == box_left() - LEAD_LEN),
            "外部側の引出線: {leads:?}"
        );
        assert!(
            leads.iter().any(|l| l.0 == box_right() && l.2 == box_right() + LEAD_LEN),
            "内部側の引出線: {leads:?}"
        );
    }

    /// A terminal with nothing wired to it stays in the strip as a lightly filled box marked as a spare.
    /// 何も繋がっていない端子は、薄く塗った箱に予備の注記を付けてストリップに残る。
    #[test]
    fn a_spare_terminal_stays_in_the_strip_lightly_filled() {
        let (project, tb) = demo();
        let svg = &terminal_diagram_svg(&project, tb)[0];
        let boxes = boxes(svg);
        assert_eq!(boxes[3].4, SPARE_FILL, "端子4は予備");
        assert_eq!(boxes[5].4, SPARE_FILL, "端子6は予備");
        assert_eq!(boxes[0].4, BOX_FILL, "端子1は結線済み");
        let spares: Vec<_> = texts(svg).into_iter().filter(|t| t.2 == SPARE_NOTE).collect();
        assert_eq!(spares.len(), 2, "予備の注記は2つ: {spares:?}");
        assert!(spares.iter().all(|t| t.0 < box_left()));
    }

    /// A terminal fed only by a cable core is drawn as a wired terminal, not as a spare.
    /// ケーブルの芯だけがつながる端子は、予備ではなく結線済みの端子として描かれる。
    #[test]
    fn a_cable_fed_terminal_is_not_drawn_as_a_spare() {
        use madake_base::cable::test_support::{core, pin_end, run_cable};
        let (mut project, tb) = demo();
        let re1 = project.sheets[0]
            .entities
            .values()
            .find_map(|e| match e {
                Entity::Symbol(s) if s.reference == "RE1" => Some(s.id),
                _ => None,
            })
            .expect("RE1");
        let cable = run_cable("W1", 0.2, vec![core("1", "red", pin_end(tb, "4"), pin_end(re1, "2"))]);
        project.sheets[0].entities.insert(cable.id(), cable);
        let svg = &terminal_diagram_svg(&project, tb)[0];
        assert_eq!(boxes(svg)[3].4, BOX_FILL, "端子4は結線済み");
    }

    /// Wires of the same harness are gathered into one bracket at the outer end of their lead lines, labelled with the harness name.
    /// 同じハーネスに属する電線は引出線の外端で1つのブラケットにまとめられ、ハーネス名が添えられる。
    #[test]
    fn wires_of_one_harness_are_gathered_into_a_bracket() {
        let (project, tb) = demo();
        let svg = &terminal_diagram_svg(&project, tb)[0];
        let x = box_left() - LEAD_LEN;
        let bracket: Vec<_> = vertical_lines(svg)
            .into_iter()
            .filter(|l| (l.0 - x).abs() < 1e-9)
            .collect();
        assert_eq!(bracket.len(), 1, "ブラケットは1つ: {bracket:?}");
        assert_eq!((bracket[0].1, bracket[0].3), (row_y(0), row_y(2)), "端子1〜3を括る");
        let (nx, ny) = text_at(svg, "W10");
        assert!(nx < box_left(), "ハーネス名は外部側");
        assert!((ny - (row_y(0) + row_y(2)) / 2.0).abs() < 1.0, "ブラケットの中ほど");
    }

    /// A wire that belongs to no harness gets no bracket at all.
    /// どのハーネスにも属さない電線にはブラケットが付かない。
    #[test]
    fn a_wire_without_a_harness_gets_no_bracket() {
        let (project, tb) = demo();
        let svg = &terminal_diagram_svg(&project, tb)[0];
        // 外部側 (左) の縦線はW10のブラケット1本だけ。端子5の電線には何も付かない
        let left: Vec<_> = vertical_lines(svg)
            .into_iter()
            .filter(|l| l.0 < box_left())
            .collect();
        assert_eq!(left.len(), 1, "左の縦線: {left:?}");
        assert!(left[0].3 < row_y(4), "端子5までは括らない");
        // 内部側 (右) にはハーネスが無いのでブラケットも出ない
        let right_brackets: Vec<_> = vertical_lines(svg)
            .into_iter()
            .filter(|l| (l.0 - (box_right() + LEAD_LEN)).abs() < 1e-9)
            .collect();
        assert!(right_brackets.is_empty(), "内部側: {right_brackets:?}");
    }

    /// A saddle jumper between neighbouring terminals is drawn as a vertical link on the inside edge of the terminal boxes.
    /// 隣り合う端子のサドルジャンパは、端子箱の内部側の縁に縦の連結線として描かれる。
    #[test]
    fn a_jumper_is_drawn_on_the_inside_edge_of_the_boxes() {
        let (project, tb) = demo();
        let svg = &terminal_diagram_svg(&project, tb)[0];
        let x = box_right() + JUMPER_OFFSET;
        let jumper: Vec<_> = vertical_lines(svg)
            .into_iter()
            .filter(|l| (l.0 - x).abs() < 1e-9)
            .collect();
        assert_eq!(jumper.len(), 1, "ジャンパは1本: {jumper:?}");
        assert_eq!((jumper[0].1, jumper[0].3), (row_y(0), row_y(1)), "端子1-2を繋ぐ");
        assert!(x > box_right() && x < box_right() + LEAD_LEN, "内部側の縁に沿う");
        let (nx, ny) = text_at(svg, JUMPER_NOTE);
        assert!(nx > box_right(), "注記も内部側");
        assert!((ny - (row_y(0) + row_y(1)) / 2.0).abs() < 1.0);
    }

    /// Each lead line carries the wire it stands for: colour, gauge in sq and part number, written small under the line.
    /// 各引出線には、その電線の線色・線径sq・品番が線の下に小さく書かれる。
    #[test]
    fn each_lead_line_carries_the_wire_specification() {
        let (project, tb) = demo();
        let svg = &terminal_diagram_svg(&project, tb)[0];
        let (x, y) = text_at(svg, "赤 0.75sq KIV0.75R");
        assert!(x < box_left(), "端子1の外部側の引出線に添う");
        assert!(y > row_y(0) && y < row_y(0) + TERM_PITCH / 2.0, "線の下に書く");
        assert_eq!(text_at(svg, "黒 0.75sq").1, y + TERM_PITCH, "端子2は1つ下");
        // 内部側の電線も同じ書式で、内部側の引出線に添って載る
        let internal: Vec<_> = texts(svg).into_iter().filter(|t| t.2 == "緑 0.5sq").collect();
        assert_eq!(internal.len(), 3, "内部側の3本: {internal:?}");
        assert!(internal.iter().all(|t| t.0 > box_right()), "{internal:?}");
    }

    /// A terminal whose inside and outside are swapped is drawn with its two wires on the opposite sides; the other terminals stay where they were.
    /// 内外をスワップした端子は、2本の電線が反対側に描かれる。ほかの端子は元の側のまま。
    #[test]
    fn a_swapped_terminal_draws_its_wires_on_the_opposite_sides() {
        let (mut project, tb) = demo();
        for sheet in &mut project.sheets {
            if let Some(Entity::Symbol(s)) = sheet.entities.get_mut(&tb) {
                s.attrs
                    .insert(madake_base::terminal_chart::SWAPPED_ATTR.into(), "3,5".into());
            }
        }
        let svg = &terminal_diagram_svg(&project, tb)[0];
        let (x3, _) = text_at(svg, "白 1.25sq");
        assert!(x3 > box_right(), "端子3の外部側の電線が内部側へ移る");
        let (x5, _) = text_at(svg, "青 2sq");
        assert!(x5 > box_right(), "端子5の外部側の電線も内部側へ移る");
        let greens: Vec<_> = texts(svg)
            .into_iter()
            .filter(|t| t.2 == "緑 0.5sq")
            .collect();
        assert_eq!(
            greens.iter().filter(|t| t.0 < box_left()).count(),
            1,
            "端子5の内部側だけが外部側へ: {greens:?}"
        );
        assert!(
            text_at(svg, "赤 0.75sq KIV0.75R").0 < box_left(),
            "端子1はそのまま"
        );
    }

    /// 多段端子台TB1 (`{poles}極{levels}段`) だけを置いたプロジェクトの端子接続図。
    fn multilevel_diagram(poles: usize, levels: usize) -> Vec<String> {
        let mut project = Project::new("多段端子台デモ");
        let tb = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: format!("terminal_block_{poles}p_{levels}l"),
            at: Point::new(150.0, 100.0),
            rotation: 0,
            mirror: false,
            reference: "TB1".into(),
            value: String::new(),
            attrs: Default::default(),
        });
        let tb_id = tb.id();
        project.sheets[0].entities.insert(tb_id, tb);
        terminal_diagram_svg(&project, tb_id)
    }

    /// A multi-level terminal block's diagram labels each box with its full level-letter terminal number (1a, 1b, 2a, 2b, ...), so the two levels are never drawn as if they were the same terminal.
    /// 多段端子台の接続図は、各箱に段記号付きの完全な端子番号(1a,1b,2a,2b,…)を書くので、2つの段が同じ端子として描かれることはない。
    #[test]
    fn a_multilevel_terminal_block_labels_boxes_with_the_level_letter() {
        let pages = multilevel_diagram(2, 2);
        assert_eq!(pages.len(), 1);
        let numbers: Vec<String> = texts(&pages[0])
            .into_iter()
            .filter(|t| t.0 > box_left() && t.0 < box_right() && t.1 > row_y(0) - BOX_H / 2.0)
            .map(|t| t.2)
            .collect();
        assert_eq!(numbers, ["1a", "1b", "2a", "2b"]);
    }

    /// A multi-level terminal block's diagram shows the levels as columns: the terminal strip is split into one column per level, level a on the left, and each terminal's box sits in its own level's column.
    /// 多段端子台の接続図は段を列で表す。端子ストリップが段の数だけの列に分かれ(段aが左)、各端子の箱は自分の段の列に置かれる。
    #[test]
    fn a_multilevel_terminal_diagram_draws_each_level_as_a_column() {
        let pages = multilevel_diagram(2, 2);
        let bs = boxes(&pages[0]);
        assert_eq!(bs.len(), 4, "2極x2段=4端子: {bs:?}");
        let w = BOX_W / 2.0;
        assert!(bs.iter().all(|b| (b.2 - w).abs() < 1e-9), "箱の幅は列の幅: {bs:?}");
        // 上から 1a, 1b, 2a, 2b。段aは左の列、段bは右の列
        let lefts: Vec<f64> = bs.iter().map(|b| b.0).collect();
        assert_eq!(lefts, vec![box_left(), box_left() + w, box_left(), box_left() + w]);
        assert!(
            bs.iter().all(|b| b.0 >= box_left() && b.0 + b.2 <= box_right()),
            "列は端子ストリップの幅に収まる: {bs:?}"
        );
    }

    /// Each level column of a multi-level terminal diagram is headed by its level letter, so a reader can tell which column is which level without reading the box numbers.
    /// 多段端子台の接続図は、段の列それぞれの上に段記号を書くので、箱の番号を読まなくてもどの列がどの段か分かる。
    #[test]
    fn a_multilevel_terminal_diagram_heads_each_level_column_with_its_letter() {
        let pages = multilevel_diagram(2, 2);
        let heads: Vec<(f64, String)> = texts(&pages[0])
            .into_iter()
            .filter(|t| t.0 > box_left() && t.0 < box_right() && t.1 < row_y(0) - BOX_H / 2.0)
            .map(|t| (t.0, t.2))
            .collect();
        let w = BOX_W / 2.0;
        assert_eq!(
            heads,
            vec![
                (box_left() + w / 2.0, "a".to_string()),
                (box_left() + w + w / 2.0, "b".to_string()),
            ]
        );
    }

    /// 多段端子台TB1 (`{poles}極{levels}段`・ジャンパ`jumpers`付き) だけを置いたプロジェクトの端子接続図。
    fn multilevel_diagram_with_jumpers(poles: usize, levels: usize, jumpers: &str) -> Vec<String> {
        let mut project = Project::new("多段端子台デモ");
        let mut attrs: std::collections::BTreeMap<String, String> = Default::default();
        attrs.insert("jumpers".into(), jumpers.to_string());
        let tb = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: format!("terminal_block_{poles}p_{levels}l"),
            at: Point::new(150.0, 100.0),
            rotation: 0,
            mirror: false,
            reference: "TB1".into(),
            value: String::new(),
            attrs,
        });
        let tb_id = tb.id();
        project.sheets[0].entities.insert(tb_id, tb);
        terminal_diagram_svg(&project, tb_id)
    }

    /// A jumper linking two poles of the same level ("1a-2a") skips over the other level's row in between ("1b"), so it is routed through a lane beyond every row's lead line — never through the zone where that in-between row's own lead line runs.
    /// 同じ段の2極を繋ぐジャンパ("1a-2a")は、間に挟まる別の段の行("1b")を飛び越えるので、どの行の引出線よりも外側のレーンを通る — 間に挟まる行自身の引出線が走る帯を横切らない。
    #[test]
    fn a_same_level_jumper_that_skips_a_row_never_crosses_the_skipped_rows_lead_line() {
        let pages = multilevel_diagram_with_jumpers(4, 2, "1a-2a");
        let jumper: Vec<_> = vertical_lines(&pages[0])
            .into_iter()
            .filter(|l| (l.1, l.3) == (row_y(0), row_y(2)) || (l.1, l.3) == (row_y(2), row_y(0)))
            .collect();
        assert_eq!(jumper.len(), 1, "1a-2aのジャンパ線: {jumper:?}");
        let x = jumper[0].0;
        assert!(
            x >= Side::Inside.lead_end(),
            "レーンは全ての行の引出線の外側 (lead_end={}): x={x}",
            Side::Inside.lead_end()
        );
    }

    /// A jumper between the two levels of one pole ("1a-1b") always links physically adjacent rows (levels cluster together), so it still uses the same close lane a single-level block would, right next to the boxes.
    /// 1つの極の2つの段を繋ぐジャンパ("1a-1b")は、必ず物理的に隣り合う行を繋ぐ (段はクラスタでまとまる) ので、単段の端子台と同じ、箱のすぐそばの近いレーンを使う。
    #[test]
    fn a_cross_level_jumper_between_adjacent_rows_uses_the_same_near_lane_as_single_level() {
        let pages = multilevel_diagram_with_jumpers(4, 2, "1a-1b");
        let jumper: Vec<_> = vertical_lines(&pages[0])
            .into_iter()
            .filter(|l| (l.1, l.3) == (row_y(0), row_y(1)))
            .collect();
        assert_eq!(jumper.len(), 1, "{jumper:?}");
        assert_eq!(jumper[0].0, box_right() + JUMPER_OFFSET, "単段と同じ近いレーン");
    }

    /// Two same-level jumpers on different levels ("1a-2a" and "1b-2b") each skip over the other level's row, so each gets its own lane: the lanes are distinct, and neither one falls in the zone where any row's lead line runs.
    /// 段の違う2つの同段ジャンパ("1a-2a"と"1b-2b")はそれぞれ別の段の行を飛び越えるので、それぞれ専用のレーンを使う: 2つのレーンは別のXになり、どちらもどこかの行の引出線が走る帯には入らない。
    #[test]
    fn each_level_gets_its_own_distinct_jumper_lane() {
        let pages = multilevel_diagram_with_jumpers(4, 2, "1a-2a,1b-2b");
        let lane_of = |ya: f64, yb: f64| -> f64 {
            vertical_lines(&pages[0])
                .into_iter()
                .find(|l| (l.1, l.3) == (ya, yb))
                .expect("ジャンパ線")
                .0
        };
        let (lane_a, lane_b) = (lane_of(row_y(0), row_y(2)), lane_of(row_y(1), row_y(3)));
        assert_ne!(lane_a, lane_b, "段ごとに別のレーン");
        for x in [lane_a, lane_b] {
            assert!(x >= Side::Inside.lead_end(), "x={x} lead_end={}", Side::Inside.lead_end());
        }
    }

    /// Every per-level jumper lane sits outside the 20 mm harness zone (where the brackets and harness names are drawn) and still inside the printable page, on a 2-level and on a 3-level block alike, so a lane never runs over a harness name and never falls off the paper.
    /// 段ごとのジャンパレーンはどれも、ブラケットとハーネス名が入る20mmの帯の外側で、かつ印刷できる紙の内側に収まる (2段でも3段でも) ので、レーンがハーネス名の上を走ることも紙からはみ出すこともない。
    #[test]
    fn every_jumper_lane_clears_the_harness_zone_and_stays_inside_the_page() {
        for (levels, jumpers) in [(2usize, "1a-2a,1b-2b"), (3, "1a-2a,1b-2b,1c-2c")] {
            let pages = multilevel_diagram_with_jumpers(4, levels, jumpers);
            let lanes: Vec<f64> = (0..levels)
                .map(|l| {
                    let (ya, yb) = (row_y(l), row_y(l + levels));
                    vertical_lines(&pages[0])
                        .into_iter()
                        .find(|line| (line.1, line.3) == (ya, yb))
                        .unwrap_or_else(|| panic!("{levels}段: 段{l}のジャンパ線が無い"))
                        .0
                })
                .collect();
            assert_eq!(lanes.len(), levels, "段の数だけレーンがある");
            for x in &lanes {
                assert!(
                    *x >= Side::Inside.label_x(),
                    "{levels}段: レーンx={x}がハーネス帯 (lead_end={}〜label_x={}) の中にある",
                    Side::Inside.lead_end(),
                    Side::Inside.label_x()
                );
                assert!(
                    *x <= REPORT_PAPER.dimensions_mm().0 - FRAME_MARGIN,
                    "{levels}段: レーンx={x}が図枠の外へ出ている"
                );
            }
        }
    }

    /// The inside connection labels are shortened by exactly the width of the lane band, so the text can never reach the lanes; on a single-level block the band is zero and the label width is unchanged.
    /// 内部側の接続先表記は段レーンの帯の幅だけ短く収められるので、文字がレーンに届くことはない。単段の端子台では帯は0で、表記の幅は変わらない。
    #[test]
    fn the_inside_label_width_reserves_the_lane_band() {
        assert_eq!(jumper_lane_band(1), 0.0, "単段では帯を取らない");
        assert!(jumper_lane_band(3) > jumper_lane_band(2), "段が増えると帯も広がる");
        for levels in [2usize, 3] {
            let band = jumper_lane_band(levels);
            let text_right = Side::Inside.label_x() + Side::Inside.label_width(band);
            let leftmost_lane = right_inner() - (levels - 1) as f64 * JUMPER_LANE_GAP;
            assert!(
                text_right <= leftmost_lane - text_width(JUMPER_NOTE, NOTE_FONT),
                "{levels}段: 表記の右端{text_right}が注記とレーン{leftmost_lane}に届いている"
            );
        }
        assert_eq!(
            Side::Inside.label_width(0.0),
            right_inner() - Side::Inside.label_x(),
            "単段の表記幅は従来どおり"
        );
    }

    /// Even with same-level jumpers that skip rows, the staggered strip (one box per row, columns by level) keeps its outside-left/inside-right layout: box columns and lead-line directions are unaffected by which lane a jumper's line happens to use.
    /// 行を飛び越える同段ジャンパがあっても、千鳥配置 (行ごとに1箱、段は列) の外部側左・内部側右は崩れない: 箱の列や引出線の向きは、ジャンパ線がどのレーンを使うかに影響されない。
    #[test]
    fn the_staggered_layout_keeps_outside_left_and_inside_right_with_skipping_jumpers() {
        let pages = multilevel_diagram_with_jumpers(4, 2, "1a-2a");
        let bs = boxes(&pages[0]);
        assert_eq!(bs.len(), 8, "4極x2段=8端子: {bs:?}");
        let w = BOX_W / 2.0;
        let lefts: Vec<f64> = bs.iter().map(|b| b.0).collect();
        assert_eq!(
            lefts,
            vec![
                box_left(),
                box_left() + w,
                box_left(),
                box_left() + w,
                box_left(),
                box_left() + w,
                box_left(),
                box_left() + w,
            ],
            "段aは左列・段bは右列のまま"
        );
        assert!(text_at(&pages[0], OUTSIDE_CAPTION).0 < center_x(), "外部側の見出しは左のまま");
        assert!(text_at(&pages[0], INSIDE_CAPTION).0 > center_x(), "内部側の見出しは右のまま");
    }

    /// A single-level terminal diagram gets no level heading, because it has only one column of terminals.
    /// 単段の端子台の接続図には段の見出しが付かない (端子の列が1本しかないため)。
    #[test]
    fn a_single_level_terminal_diagram_has_no_level_heading() {
        let mut project = Project::new("単段端子台");
        let tb = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "terminal_block_2p".into(),
            at: Point::new(150.0, 100.0),
            rotation: 0,
            mirror: false,
            reference: "TB1".into(),
            value: String::new(),
            attrs: Default::default(),
        });
        let tb_id = tb.id();
        project.sheets[0].entities.insert(tb_id, tb);
        let pages = terminal_diagram_svg(&project, tb_id);
        let heads: Vec<String> = texts(&pages[0])
            .into_iter()
            .filter(|t| t.0 > box_left() && t.0 < box_right() && t.1 < row_y(0) - BOX_H / 2.0)
            .map(|t| t.2)
            .collect();
        assert!(heads.is_empty(), "{heads:?}");
    }

    /// Terminals that do not fit on one page continue on the next, and each page title states the range of terminals it holds.
    /// 1ページに収まらない端子は次のページへ続き、各ページの表題にそのページの端子の範囲が入る。
    #[test]
    fn terminals_that_do_not_fit_continue_on_the_next_page() {
        let per = terminals_per_page();
        let mut project = Project::new("大きい端子台");
        let tb = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: format!("terminal_block_{}p", per + 5),
            at: Point::new(150.0, 100.0),
            rotation: 0,
            mirror: false,
            reference: "TB9".into(),
            value: String::new(),
            attrs: Default::default(),
        });
        let tb_id = tb.id();
        project.sheets[0].entities.insert(tb_id, tb);
        let pages = terminal_diagram_svg(&project, tb_id);
        assert_eq!(pages.len(), 2, "{}極 / 1ページ{per}端子", per + 5);
        assert_eq!(boxes(&pages[0]).len(), per, "1ページ目は満杯");
        assert_eq!(boxes(&pages[1]).len(), 5);
        let title = |svg: &str| {
            texts(svg)
                .into_iter()
                .find(|t| t.2.starts_with("端子接続図"))
                .expect("表題")
                .2
        };
        assert_eq!(title(&pages[0]), format!("端子接続図 TB9 (端子 1〜{per})"));
        assert_eq!(
            title(&pages[1]),
            format!("端子接続図 TB9 (端子 {}〜{})", per + 1, per + 5)
        );
        // 端子は全ページ通して1回ずつ描かれる
        let total: usize = pages.iter().map(|p| boxes(p).len()).sum();
        assert_eq!(total, per + 5);
    }

    /// The page title's terminal range names the smallest and largest terminal on that page, so it still reads as a range when a row order such as jumper order puts the rows out of terminal-number sequence.
    /// ページ表題の端子の範囲は、そのページに載る端子の最小と最大を書く。ジャンパ順のように行が端子番号順に並んでいない並べ替えでも、範囲として読める表記のままになる。
    #[test]
    fn the_page_title_range_names_the_smallest_and_largest_terminal_on_the_page() {
        let per = terminals_per_page();
        let n = per + 5;
        let mut project = Project::new("並べ替えた大きい端子台");
        let mut attrs: std::collections::BTreeMap<String, String> = Default::default();
        attrs.insert("jumpers".into(), format!("{}-{}", n - 1, n));
        attrs.insert("row_order".into(), "jumper".into());
        let tb = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: format!("terminal_block_{n}p"),
            at: Point::new(150.0, 100.0),
            rotation: 0,
            mirror: false,
            reference: "TB9".into(),
            value: String::new(),
            attrs,
        });
        let tb_id = tb.id();
        project.sheets[0].entities.insert(tb_id, tb);
        let pages = terminal_diagram_svg(&project, tb_id);
        assert_eq!(pages.len(), 2);
        let title = |svg: &str| {
            texts(svg)
                .into_iter()
                .find(|t| t.2.starts_with("端子接続図"))
                .expect("表題")
                .2
        };
        // ジャンパ順なので1ページ目の先頭は端子{n-1}・{n}、その後ろに端子1から続く
        let first_page_numbers: Vec<String> = texts(&pages[0])
            .into_iter()
            .filter(|t| (t.0 - center_x()).abs() < 1e-9)
            .map(|t| t.2)
            .collect();
        assert_eq!(
            first_page_numbers[0..3],
            [(n - 1).to_string(), n.to_string(), "1".to_string()],
            "ジャンパ順で先頭に出る"
        );
        assert_eq!(
            title(&pages[0]),
            format!("端子接続図 TB9 (端子 1〜{n})"),
            "先頭行が端子{}でも、範囲は最小1〜最大{n}",
            n - 1
        );
        assert_eq!(
            title(&pages[1]),
            format!("端子接続図 TB9 (端子 {}〜{})", n - 6, n - 2)
        );
    }

    /// Every terminal block gets exactly one page; anything that is not a terminal block gets none.
    /// 端子台1つにつき1ページが出て、端子台でないものには1ページも出ない。
    #[test]
    fn one_page_per_terminal_block_and_none_for_anything_else() {
        let (project, _) = demo();
        assert!(terminal_diagram_svg(&project, Uuid::new_v4()).is_empty(), "存在しないID");
        let resistor = project.sheets[0]
            .entities
            .values()
            .find_map(|e| match e {
                Entity::Symbol(s) if s.reference == "RE1" => Some(s.id),
                _ => None,
            })
            .expect("抵抗");
        assert!(terminal_diagram_svg(&project, resistor).is_empty(), "端子台以外");
        assert_eq!(terminal_diagrams_svg(&project).len(), 1, "端子台は1つ");
    }

    /// A terminal diagram page is an A4 landscape sheet with the JIS frame and a title block naming the terminal block.
    /// 端子接続図のページはA4横で、JIS図枠と、端子台の参照記号が入った表題欄を持つ。
    #[test]
    fn the_page_has_the_frame_and_a_title_block() {
        let (project, tb) = demo();
        let svg = &terminal_diagram_svg(&project, tb)[0];
        assert!(svg.contains("width=\"297mm\" height=\"210mm\""), "{svg}");
        assert!(
            svg.contains("<rect x=\"10\" y=\"10\" width=\"277\" height=\"190\""),
            "図枠"
        );
        let t: Vec<String> = texts(svg).into_iter().map(|t| t.2).collect();
        assert!(t.contains(&"端子接続図 TB1".to_string()), "{t:?}");
        assert!(t.contains(&"端子接続図デモ".to_string()), "プロジェクト名: {t:?}");
        assert!(
            t.iter().any(|s| s.contains("端子接続図 TB1") && s.contains("1/1")),
            "表題欄のページ番号: {t:?}"
        );
    }

    /// The terminal diagram is offered as a report named terminal-diagram, spelled the same way in the CLI, Link API and MCP.
    /// 端子接続図はterminal-diagramという名前の帳票として選べ、CLI・Link API・MCPで同じ綴りになる。
    #[test]
    fn the_terminal_diagram_is_a_report_named_terminal_diagram() {
        assert_eq!(
            serde_json::to_string(&ReportKind::TerminalDiagram).expect("JSON"),
            "\"terminal-diagram\""
        );
        let (project, _) = demo();
        let pages = ReportKind::TerminalDiagram.pages(&project);
        assert_eq!(pages.len(), 1);
        assert!(pages[0].contains("TB1"));
    }

    /// A project without any terminal block still yields one page, so the report is never empty.
    /// 端子台が1つも無いプロジェクトでも1ページは出るので、帳票が空になることはない。
    #[test]
    fn a_project_without_terminal_blocks_still_yields_one_page() {
        let project = Project::new("端子台なし");
        let pages = terminal_diagrams_svg(&project);
        assert_eq!(pages.len(), 1);
        let t: Vec<String> = texts(&pages[0]).into_iter().map(|t| t.2).collect();
        assert!(t.contains(&OUTSIDE_CAPTION.to_string()), "{t:?}");
    }
}
