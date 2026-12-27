//! 保護の確認の帳票の図面ページ。内容はCSV ([`madake_base::protection_report`]) と同一。

use madake_base::model::Project;
use madake_base::protection_report::{
    load_table_rows, protection_table_rows, LOAD_TABLE_COLUMNS, PROTECTION_TABLE_COLUMNS,
};

use crate::report_sheet::{report_sheet_svg, ReportKind, ReportMeta};

/// 負荷・電圧降下一覧の図面ページ。
pub fn load_table_sheet_svg(project: &Project) -> Vec<String> {
    let meta = ReportMeta::from_project(project)
        .with_col_ratios(&[7.0, 7.0, 10.0, 6.0, 8.0, 7.0, 7.0, 7.0, 7.0, 6.0, 28.0]);
    report_sheet_svg(ReportKind::LoadTable.title(), &LOAD_TABLE_COLUMNS, &load_table_rows(project), &meta)
}

/// 保護機器一覧の図面ページ。
pub fn protection_table_sheet_svg(project: &Project) -> Vec<String> {
    let meta = ReportMeta::from_project(project)
        .with_col_ratios(&[7.0, 7.0, 9.0, 7.0, 7.0, 7.0, 7.0, 7.0, 8.0, 6.0, 28.0]);
    report_sheet_svg(ReportKind::ProtectionTable.title(), &PROTECTION_TABLE_COLUMNS, &protection_table_rows(project), &meta)
}

#[cfg(test)]
mod tests {
    use madake_base::model::Project;

    use crate::report_sheet::{report_csv, report_pages, ReportKind};

    /// The load table and the protection table are written as CSV and as framed pages, even with nothing to list.
    /// 負荷・電圧降下一覧と保護機器一覧は、載せるものがなくても、見出しだけのCSVと図枠付きのページで書き出せる。
    #[test]
    fn the_protection_reports_have_csv_and_pages() {
        let project = Project::new("サンプル");
        for (kind, column) in [(ReportKind::LoadTable, "電圧降下(%)"), (ReportKind::ProtectionTable, "遮断容量(kA)")] {
            let csv = report_csv(&project, kind, None).unwrap();
            assert!(csv.lines().next().unwrap().contains(column), "{csv}");
            let pages = report_pages(&project, kind, None).unwrap();
            assert!(pages[0].contains(kind.title()), "{}", pages[0]);
        }
    }

    /// The two reports are named load-table and protection-table in requests, after the existing kinds.
    /// 2つの帳票は、依頼では load-table と protection-table と指定し、並びは従来の帳票の後ろになる。
    #[test]
    fn the_protection_reports_are_requested_by_name() {
        let names: Vec<String> = ReportKind::ALL.iter().map(|k| serde_json::to_value(k).unwrap().as_str().unwrap().to_string()).collect();
        assert_eq!(&names[names.len() - 2..], ["load-table", "protection-table"]);
    }
}
