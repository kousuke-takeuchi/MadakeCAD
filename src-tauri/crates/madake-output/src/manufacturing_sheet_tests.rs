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

/// A long manufacturing output goes over several pages, and every page repeats the headings and the notes, clear of the title.
/// 長い製造用の帳票は複数のページに分かれ、どのページにも列見出しと注記が帳票名と重ならずに出る。
#[test]
fn a_long_output_repeats_headings_and_notes_on_every_page() {
    let mut p = loose_wire();
    for i in 0..rows_per_page() + 1 {
        let y = 100.0 + 10.0 * i as f64;
        for (reference, x) in [("左", 20.0), ("右", 60.0)] {
            let s: SymbolInstance = serde_json::from_value(serde_json::json!({
                "id": Uuid::new_v4(), "symbol_id": "resistor", "at": {"x": x, "y": y}, "reference": format!("{reference}{i}"),
            }))
            .expect("部品");
            p.sheets[0].entities.insert(s.id, Entity::Symbol(s));
        }
        let w: Wire = serde_json::from_value(serde_json::json!({
            "id": Uuid::new_v4(), "points": [{"x": 27.5, "y": y}, {"x": 52.5, "y": y}], "color": "red", "sq": 0.75
        }))
        .expect("配線");
        p.sheets[0].entities.insert(w.id, Entity::Wire(w));
    }
    let pages = report_pages(&p, ReportKind::WireCut, None).expect("ページ");
    assert_eq!(pages.len(), 2);
    for page in &pages {
        assert!(page.contains("電線品番"));
        assert!(page.contains(&format!("長さ未入力: {}件", rows_per_page() + 1)));
    }
    let notes = "長さ未入力: 9999件  ハーネスに入っていない接続: 9999件 (この表に含みません)  \
                 ハーネス内の接続になっていない配線: 9999本 (この表に含みません)";
    let title = text_width(ReportKind::Harness.title(), REPORT_TITLE_FONT);
    let frame = REPORT_PAPER.dimensions_mm().0 - 2.0 * FRAME_MARGIN - 3.0 * CELL_PAD;
    assert!(title + text_width(notes, TABLE_FONT) < frame);
}
