//! 製造用の帳票 ([`madake_base::manufacturing`]) の図面ページ。内容はCSVと同じで、注記はページの右上に書く。

use madake_base::manufacturing::{harness_table, mark_tube_data, wire_cut_list, ManufacturingTable};
use madake_base::model::Project;
use madake_base::svg::{text_el, CELL_PAD, FRAME_MARGIN};

use super::{report_sheet_svg, ReportKind, ReportMeta, REPORT_PAPER, REPORT_TITLE_BASELINE, TABLE_FONT};

/// 製造用の帳票ならその表。
pub(super) fn table(project: &Project, kind: ReportKind) -> Option<ManufacturingTable> {
    match kind {
        ReportKind::Harness => Some(harness_table(project)),
        ReportKind::MarkTubes => Some(mark_tube_data(project)),
        ReportKind::WireCut => Some(wire_cut_list(project)),
        _ => None,
    }
}

/// 図面ページ (製造用の帳票でなければ空)。
pub(super) fn pages(project: &Project, kind: ReportKind) -> Vec<String> {
    let Some(table) = table(project, kind) else { return Vec::new() };
    let ratios: &[f64] = match kind {
        ReportKind::Harness => &[8.0, 7.0, 10.0, 10.0, 7.0, 5.0, 5.0, 5.0, 10.0, 7.0, 13.0, 13.0],
        ReportKind::MarkTubes => &[12.0, 16.0, 16.0, 16.0, 10.0, 8.0, 14.0, 6.0],
        _ => &[8.0, 12.0, 12.0, 13.0, 7.0, 5.0, 5.0, 15.0, 15.0, 8.0],
    };
    let meta = ReportMeta::from_project(project).with_col_ratios(ratios);
    let mut pages = report_sheet_svg(kind.title_in(project.lang), table.columns, &table.rows, &meta);
    if !table.notes.is_empty() {
        let mut note = String::new();
        let x = REPORT_PAPER.dimensions_mm().0 - FRAME_MARGIN - CELL_PAD;
        let y = FRAME_MARGIN + REPORT_TITLE_BASELINE;
        text_el(&mut note, x, y, TABLE_FONT, "#000", "end", &table.notes.join("  "));
        for page in &mut pages {
            if let Some(end) = page.rfind("</svg>") {
                page.insert_str(end, &note);
            }
        }
    }
    pages
}
