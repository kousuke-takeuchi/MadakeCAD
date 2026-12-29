//! 保護の確認の帳票の図面ページ。内容はCSV ([`madake_base::protection_report`]) と同一。

use madake_base::model::Project;
use madake_base::protection_report::{
    load_table_columns, load_table_rows, protection_table_columns, protection_table_rows,
};

use crate::report_sheet::{report_sheet_svg, wrap_last_column, ReportKind, ReportMeta};

/// 列幅 (mm)。見出しが省略されない幅にし、残りを「理由」にあてる。
const LOAD_RATIOS: [f64; 11] = [20.0, 16.0, 26.0, 16.0, 17.0, 20.0, 20.0, 23.0, 20.0, 25.0, 74.0];
const PROTECTION_RATIOS: [f64; 12] = [16.0, 16.0, 22.0, 20.0, 22.0, 22.0, 22.0, 25.0, 29.0, 19.0, 25.0, 39.0];

/// 負荷・電圧降下一覧の図面ページ。
pub fn load_table_sheet_svg(project: &Project) -> Vec<String> {
    let meta = ReportMeta::from_project(project)
        .with_col_ratios(&LOAD_RATIOS);
    report_sheet_svg(ReportKind::LoadTable.title_in(project.lang), load_table_columns(project.lang), &wrap_last_column(load_table_rows(project), &LOAD_RATIOS, project.lang), &meta)
}

/// 保護機器一覧の図面ページ。
pub fn protection_table_sheet_svg(project: &Project) -> Vec<String> {
    let meta = ReportMeta::from_project(project)
        .with_col_ratios(&PROTECTION_RATIOS);
    report_sheet_svg(ReportKind::ProtectionTable.title_in(project.lang), protection_table_columns(project.lang), &wrap_last_column(protection_table_rows(project), &PROTECTION_RATIOS, project.lang), &meta)
}

#[cfg(test)]
mod tests {
    use madake_base::model::Project;

    use super::{LOAD_RATIOS, PROTECTION_RATIOS};
    use madake_base::protection_report::{LOAD_TABLE_COLUMNS, PROTECTION_TABLE_COLUMNS};
    use crate::report_sheet::{report_csv, report_pages, report_sheet_svg, wrap_last_column, ReportKind, ReportMeta};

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

    /// The two reports are named load-table and protection-table in requests, and are not part of the default PDF book.
    /// 2つの帳票は、依頼では load-table と protection-table と指定する。PDF一括出力には、選んだときだけ付く。
    #[test]
    fn the_protection_reports_are_requested_by_name() {
        for (kind, name) in [(ReportKind::LoadTable, "load-table"), (ReportKind::ProtectionTable, "protection-table")] {
            assert_eq!(serde_json::to_value(kind).unwrap(), name);
            assert!(!ReportKind::ALL.contains(&kind));
        }
    }

    /// On the framed page a long reason continues on the rows below, so all of it can be read, and no heading is cut.
    /// 図面シートでは、長い理由は下の行に続けて全文を載せる。列の見出しも省略しない。
    #[test]
    fn long_reasons_continue_on_the_rows_below() {
        let reason = "変圧器と電源装置の出力側は短絡電流を入力できないため、遮断容量は判定していません。太さが未入力の電線は判定していません。ほかの保護機器と電流が合流する電線は判定していません";
        for (columns, ratios) in [(&LOAD_TABLE_COLUMNS[..], &LOAD_RATIOS[..]), (&PROTECTION_TABLE_COLUMNS[..], &PROTECTION_RATIOS[..])] {
            let mut row = vec!["F1".to_string(); columns.len()];
            *row.last_mut().unwrap() = reason.into();
            let rows = wrap_last_column(vec![row], ratios, madake_base::Lang::Ja);
            assert_eq!(rows.iter().map(|r| r.last().unwrap().as_str()).collect::<String>(), reason);
            assert!(rows.len() > 1 && rows[1..].iter().all(|r| r[..r.len() - 1].iter().all(String::is_empty)), "{rows:?}");
            let meta = ReportMeta::from_project(&Project::new("サンプル")).with_col_ratios(ratios);
            let page = report_sheet_svg("t", columns, &rows, &meta).concat();
            assert!(!page.contains('…'), "{page}");
        }
    }

    /// In English a long reason is continued between words, and the kind of a protective device is shown in full.
    /// 英語の長い理由は語の区切りで次の行に続け、保護機器の種類は省略せずに表示する。
    #[test]
    fn english_text_breaks_between_words() {
        use madake_base::Lang;
        let reason = "Breaking capacity is not judged because the short-circuit current is unknown; wires without a size are not judged";
        let mut row = vec!["F1".to_string(); PROTECTION_RATIOS.len()];
        row[2] = "Molded case circuit breaker".into();
        *row.last_mut().unwrap() = reason.into();
        let rows = wrap_last_column(vec![row], &PROTECTION_RATIOS, Lang::En);
        assert!(rows.len() > 1);
        assert_eq!(rows.iter().map(|r| r.last().unwrap().as_str()).collect::<Vec<_>>().join(" "), reason);
        let meta = ReportMeta::from_project(&Project::new("Sample").shown_in(Lang::En)).with_col_ratios(&PROTECTION_RATIOS);
        let page = report_sheet_svg("t", madake_base::protection_report::protection_table_columns(Lang::En), &rows, &meta).concat();
        assert!(!page.contains('…'), "{page}");
    }
}
