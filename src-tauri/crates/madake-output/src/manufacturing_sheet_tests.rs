use super::*;
use madake_base::model::*;
use uuid::Uuid;

/// 端子につながらない配線1本だけの図面 (どの帳票も行がなく、注記が1件出る)。
fn loose_wire() -> Project {
    let mut p = Project::new("t");
    let w: Wire = serde_json::from_value(serde_json::json!({
        "id": Uuid::new_v4(),
        "points": [{"x": 10.0, "y": 10.0}, {"x": 30.0, "y": 10.0}],
        "color": "red", "sq": 0.75
    }))
    .expect("配線");
    p.sheets[0].entities.insert(w.id, Entity::Wire(w));
    p
}

const KINDS: [(ReportKind, &str, &str); 3] = [
    (ReportKind::Harness, "harness", "ハーネス表"),
    (ReportKind::MarkTubes, "mark-tubes", "マークチューブデータ"),
    (ReportKind::WireCut, "wire-cut", "電線切断リスト"),
];

/// The harness table, mark tube data and wire cut list are reports named harness, mark-tubes and wire-cut.
/// ハーネス表、マークチューブデータ、電線切断リストは、harness、mark-tubes、wire-cutという名前の帳票。
#[test]
fn the_manufacturing_outputs_are_report_kinds() {
    for (kind, name, title) in KINDS {
        assert_eq!(serde_json::to_string(&kind).expect("JSON"), format!("\"{name}\""));
        assert_eq!(kind.title(), title);
    }
}

/// The drawing page of each manufacturing output shows its title and, at the top right, the notes about what is missing or left out.
/// 製造用の各帳票の図面ページは、帳票名と、右上に足りないものと含めていないものの注記を出す。
#[test]
fn every_sheet_page_shows_the_notes() {
    let project = loose_wire();
    for (kind, _, title) in KINDS {
        let pages = report_pages(&project, kind, None).expect("ページ");
        assert_eq!(pages.len(), 1);
        assert!(pages[0].contains(title), "{title}");
        assert!(pages[0].contains("接続になっていない配線") == (kind != ReportKind::Harness), "{title}");
    }
}

/// The CSV carries the notes after the rows, and the reported count is the number of data rows.
/// CSVは行の後ろに注記を持ち、件数はデータの行数になる。
#[test]
fn the_count_leaves_out_the_notes() {
    let (bytes, count) = report_bytes(&loose_wire(), ReportKind::WireCut, ReportFormat::Csv, None).expect("CSV");
    assert_eq!(count, 0);
    assert!(String::from_utf8(bytes).expect("UTF-8").contains("接続になっていない配線: 1本"));
}

/// The manufacturing outputs are bound into a PDF book when selected, and are not part of the default set.
/// 製造用の帳票は選んだときにPDF一括出力へ綴じる。何も指定しないときの帳票には含まれない。
#[test]
fn the_manufacturing_outputs_are_bound_only_when_selected() {
    assert_eq!(ReportKind::ALL.len(), 9);
    let project = loose_wire();
    for (kind, _, title) in KINDS {
        assert!(!ReportKind::ALL.contains(&kind));
        let options = crate::pdf::PdfBookOptions { include_reports: vec![kind], cover: false };
        let pages = crate::pdf::project_pdf_pages(&project, &options);
        assert!(pages.last().expect("帳票のページ").contains(title));
    }
}
