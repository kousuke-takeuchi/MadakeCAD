//! 言語を指定しない帳票と図面の出力が、これまでの日本語の出力と1バイトも変わらないことの仕様テスト。
//! 見本図面 (manual/samples) の出力の指紋を tests/golden/japanese_output.txt と比べる。
//! 出力を意図して変えたときは `UPDATE_GOLDEN=1 cargo test -p madake-core --test japanese_output_golden` で作り直す。

use std::fmt::Write as _;
use std::path::PathBuf;

use madake_core::report_sheet::{cover_sheet_svg, report_csv, report_pages, ReportKind};
use madake_core::Project;

#[path = "support/decorated.rs"]
mod decorated;

/// 回路計算の値を使う帳票は、計算プログラムの有無と版で変わるので比べない。
const ELECTRICAL: [ReportKind; 1] = [ReportKind::LoadTable];

const KINDS: [ReportKind; 15] = [
    ReportKind::WireList,
    ReportKind::TerminalChart,
    ReportKind::TerminalDiagram,
    ReportKind::Bom,
    ReportKind::Xref,
    ReportKind::PlcIo,
    ReportKind::PanelPlacement,
    ReportKind::CableList,
    ReportKind::PanelWiring,
    ReportKind::LoadTable,
    ReportKind::ProtectionTable,
    ReportKind::PlcAssignments,
    ReportKind::Harness,
    ReportKind::MarkTubes,
    ReportKind::WireCut,
];

fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3))
}

fn fingerprints(name: &str, project: &Project) -> String {
    let mut out = String::new();
    for kind in KINDS.iter().filter(|k| !ELECTRICAL.contains(k)) {
        let csv = format!("{:?}", report_csv(project, *kind, None));
        let pages = format!("{:?}", report_pages(project, *kind, None));
        writeln!(out, "{name} {kind:?} csv {:016x} pages {:016x}", fnv(&csv), fnv(&pages)).unwrap();
    }
    writeln!(out, "{name} cover {:016x}", fnv(&cover_sheet_svg(project))).unwrap();
    for (i, sheet) in project.sheets.iter().enumerate() {
        let symbols = madake_core::symbol::sheet_symbol_defs(sheet);
        let svg = format!("{:?}", madake_core::svg::project_sheet_to_svg(project, sheet.id, &symbols));
        let dxf = format!("{:?}", madake_core::dxf::project_sheet_to_dxf(project, sheet.id, &symbols).map(|d| d.0));
        writeln!(out, "{name} sheet{i} svg {:016x} dxf {:016x}", fnv(&svg), fnv(&dxf)).unwrap();
    }
    out
}

/// Reports and drawings of the sample files, produced without choosing a language, stay byte for byte the same Japanese output.
/// 言語を指定せずに出力した見本図面の帳票と図面は、日本語の出力が1バイトも変わりません。
#[test]
fn japanese_output_of_the_samples_does_not_change() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../manual/samples");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "mdkproj"))
        .collect();
    paths.sort();
    let found = std::thread::scope(|scope| {
        let runs: Vec<_> = paths
            .iter()
            .map(|path| {
                scope.spawn(move || {
                    let name = path.file_stem().unwrap().to_string_lossy().into_owned();
                    let project = madake_core::io::load_project(path).unwrap();
                    fingerprints(&name, &project) + &fingerprints(&format!("{name} decorated"), &decorated::decorated(&project))
                })
            })
            .collect();
        runs.into_iter().map(|r| r.join().unwrap()).collect::<String>()
    });
    let golden = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/japanese_output.txt");
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::create_dir_all(golden.parent().unwrap()).unwrap();
        std::fs::write(&golden, &found).unwrap();
    }
    let expected = std::fs::read_to_string(&golden).expect("tests/golden/japanese_output.txt");
    let changed: Vec<&str> = found.lines().filter(|l| !expected.lines().any(|e| e == *l)).collect();
    assert!(changed.is_empty() && found == expected, "changed output: {changed:#?}");
}
