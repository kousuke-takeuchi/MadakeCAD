//! 印刷品質のPDFエクスポート。[`madake_base::svg::sheet_to_svg`]の出力を
//! svg2pdfでベクタのままPDF化する(SVGが単一の描画ソース)。
//!
//! 複数のSVGページ (回路図シート・帳票ページ) を1つのPDF文書へ束ねる
//! [`export_project_pdf`] が図面一式の配布物になる。

use std::collections::HashMap;
use std::sync::OnceLock;

use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref};
use svg2pdf::usvg;

use madake_base::model::{Project, Sheet};
use crate::report_sheet::ReportKind;
use madake_base::symbol::{sheet_symbol_defs, SymbolDef};

/// SVGのユーザー単位が前提とするDPI ([`usvg::Options::dpi`] の既定)。
/// PDFの単位は1/72インチなので、この比で縮めるとmm 1:1の用紙寸法になる。
const SVG_USER_UNIT_DPI: f32 = 96.0;
/// 1インチあたりのPDFポイント数。
const PDF_POINTS_PER_INCH: f32 = 72.0;
/// ページ内容として置くSVG XObjectの名前。
const PAGE_XOBJECT: Name<'static> = Name(b"S1");

#[derive(Debug, thiserror::Error)]
pub enum PdfError {
    #[error("svg parse error: {0}")]
    Svg(String),
    #[error("pdf conversion error: {0}")]
    Convert(String),
}

/// PDF一括出力の内容。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct PdfBookOptions {
    /// 回路図の後ろに付ける帳票 (指定した順に並ぶ)。空なら帳票ページを付けない。
    #[serde(default)]
    pub include_reports: Vec<ReportKind>,
    /// 先頭に表紙を付けるか (既定: 付ける)。
    #[serde(default = "default_cover")]
    pub cover: bool,
}

fn default_cover() -> bool {
    true
}

impl Default for PdfBookOptions {
    fn default() -> Self {
        Self {
            include_reports: Vec::new(),
            cover: true,
        }
    }
}

/// 実行中のOSで日本語グリフを持つ標準書体 (sans-serif, monospace)。
///
/// SVGは`font-family="sans-serif"`(本文)と`"monospace"`(線番)で描くので、PDF化の
/// ときにOSごとの実在書体へ割り当てる。無ければ [`pick_family`] が入っている書体から選ぶ
/// (Linuxは`fonts-noto-cjk`の導入を推奨。`docs/02-getting-started.md`)。
pub fn preferred_families() -> (&'static str, &'static str) {
    if cfg!(target_os = "macos") {
        ("Hiragino Sans", "Menlo")
    } else if cfg!(target_os = "windows") {
        ("Yu Gothic UI", "Consolas")
    } else {
        ("Noto Sans CJK JP", "DejaVu Sans Mono")
    }
}

/// フォントDB。システムフォント走査は高コストなのでプロセスで1回だけ行う。
pub(crate) fn fontdb() -> &'static usvg::fontdb::Database {
    static DB: OnceLock<usvg::fontdb::Database> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        let installed: Vec<(String, bool)> = db
            .faces()
            .flat_map(|face| face.families.iter().map(|(name, _)| (name.clone(), face.monospaced)))
            .collect();
        let (sans, mono) = preferred_families();
        let sans = pick_family(sans, &installed, false);
        let mono = pick_family(mono, &installed, true);
        db.set_sans_serif_family(sans);
        db.set_monospace_family(mono);
        db
    })
}

/// 描画に使う書体名を、入っている書体 (名前, 等幅か) から選ぶ。
///
/// `preferred` があればそれを使う。fontdbは無い書体名を別の書体に読み替えないので、名前だけを渡すと
/// 文字がすべて消える。無いときは、日本語の書体、一般的な欧文の書体、残りの書体の順に選ぶ。
/// 選んだ書体に無い文字は、usvgが1文字ずつほかの書体で補う。
fn pick_family(preferred: &str, installed: &[(String, bool)], monospaced: bool) -> String {
    const COMMON: [&str; 9] = [
        "Noto Sans CJK JP",
        "Noto Sans JP",
        "IPAexGothic",
        "IPAGothic",
        "TakaoGothic",
        "VL Gothic",
        "DejaVu Sans",
        "Liberation Sans",
        "Noto Sans",
    ];
    let has = |name: &str| installed.iter().any(|(family, _)| family == name);
    if has(preferred) {
        return preferred.to_string();
    }
    // 名前順で選び、書体の並び順が変わっても同じ結果にする
    let first = |mono: bool| installed.iter().filter(|(_, m)| *m == mono).map(|(name, _)| name).min();
    let common = || COMMON.into_iter().find(|name| has(name)).map(str::to_string);
    let picked = if monospaced {
        first(true).cloned().or_else(common).or_else(|| first(false).cloned())
    } else {
        common().or_else(|| first(false).cloned()).or_else(|| first(true).cloned())
    };
    picked.unwrap_or_else(|| preferred.to_string())
}

/// シート1枚をPDF文書(バイト列)として書き出す。用紙寸法はmm 1:1。
/// シート単体の出力なのでシート間クロスリファレンスは描かない
/// (描くには [`project_sheet_to_pdf`] を使う)。
/// `wire_parts`は[`madake_base::svg::sheet_to_svg`]と同じ (電線品番凡例の品番欄の引き当て元)。
pub fn sheet_to_pdf(
    sheet: &Sheet,
    symbols: &[SymbolDef],
    wire_parts: &[madake_base::model::WirePart],
) -> Result<Vec<u8>, PdfError> {
    svg_to_pdf(madake_base::svg::sheet_to_svg(sheet, symbols, wire_parts))
}

/// プロジェクト内の1シートをPDFとして書き出す。ネットラベルの脇に他シートの同名ラベルの
/// 住所「/シート.ゾーン」が入る。シートが見つからなければNone。
pub fn project_sheet_to_pdf(
    project: &madake_base::model::Project,
    sheet_id: madake_base::model::SheetId,
    symbols: &[SymbolDef],
) -> Option<Result<Vec<u8>, PdfError>> {
    madake_base::svg::project_sheet_to_svg(project, sheet_id, symbols).map(svg_to_pdf)
}

/// PDF一括出力のページ順を組み立てる (1要素=1ページのSVG)。
/// **表紙 → 回路図の全シート → 選択した帳票**の順。表紙・帳票は [`PdfBookOptions`] で選ぶ。
/// 配置比較用の複製シートは配る図面一式に含めない (1枚だけ書き出すのは [`project_sheet_to_pdf`])。
pub fn project_pdf_pages(project: &Project, options: &PdfBookOptions) -> Vec<String> {
    project_pdf_pages_with(project, options, &madake_base::reports::BomCatalog::new())
}

/// [`project_pdf_pages`] と同じだが、部品表のページは`catalog`で型番を引き当てた列を埋める
/// ([`crate::report_sheet::report_bytes_with`] と同じ規則)。
pub fn project_pdf_pages_with(
    project: &Project,
    options: &PdfBookOptions,
    catalog: &madake_base::reports::BomCatalog,
) -> Vec<String> {
    // 表紙・帳票のページもプロジェクトの書体で描く
    let _font = madake_base::svg::text_font_scope(project.text_font.as_ref());
    // 全シートと帳票で、接続の表を1回だけ作る
    madake_base::derived::shared(project, || {
        let mut pages = Vec::new();
        if options.cover {
            pages.push(crate::report_sheet::cover_sheet_svg(project));
        }
        for sheet in project.real_sheets() {
            if let Some(svg) = madake_base::svg::project_sheet_to_svg(project, sheet.id, &sheet_symbol_defs(sheet))
            {
                pages.push(svg);
            }
        }
        for kind in &options.include_reports {
            pages.extend(kind.pages_with(project, catalog));
        }
        pages
    })
}

/// プロジェクト一式を1つのPDF文書として書き出す (表紙+回路図全シート+選択帳票)。
/// ページの用紙寸法はそれぞれの元シートのまま (回路図A3・帳票A4の混在も可)。
pub fn export_project_pdf(
    project: &Project,
    options: &PdfBookOptions,
) -> Result<Vec<u8>, PdfError> {
    svgs_to_pdf(&project_pdf_pages(project, options))
}

/// [`export_project_pdf`] の部品カタログ付き版 ([`project_pdf_pages_with`])。
pub fn export_project_pdf_with(
    project: &Project,
    options: &PdfBookOptions,
    catalog: &madake_base::reports::BomCatalog,
) -> Result<Vec<u8>, PdfError> {
    svgs_to_pdf(&project_pdf_pages_with(project, options, catalog))
}

/// SVG文字列を1枚1ページとして1つのPDF文書に束ねる。
/// ページ寸法はSVGの`width`/`height` (mm) をそのままptへ換算した値になる。
pub fn svgs_to_pdf(svgs: &[String]) -> Result<Vec<u8>, PdfError> {
    let mut alloc = Ref::new(1);
    let catalog_id = alloc.bump();
    let page_tree_id = alloc.bump();
    let mut pdf = Pdf::new();
    let mut page_ids: Vec<Ref> = Vec::with_capacity(svgs.len());

    for svg in svgs {
        let tree = parse_svg(svg)?;
        let (chunk, svg_ref) = svg2pdf::to_chunk(&tree, svg2pdf::ConversionOptions::default())
            .map_err(|e| PdfError::Convert(e.to_string()))?;
        // 各SVGは独立に1から採番されているので、文書全体の採番へ振り直す
        let mut map: HashMap<Ref, Ref> = HashMap::new();
        let chunk = chunk.renumber(|old| *map.entry(old).or_insert_with(|| alloc.bump()));
        let svg_ref = *map
            .get(&svg_ref)
            .ok_or_else(|| PdfError::Convert("svg xobject not found in chunk".into()))?;

        let (w, h) = page_size_pt(&tree);
        let page_id = alloc.bump();
        let content_id = alloc.bump();
        let mut page = pdf.page(page_id);
        page.media_box(Rect::new(0.0, 0.0, w, h));
        page.parent(page_tree_id);
        page.contents(content_id);
        let mut resources = page.resources();
        resources.x_objects().pair(PAGE_XOBJECT, svg_ref);
        resources.finish();
        page.finish();

        // XObjectは1pt角なので、用紙いっぱいへ伸ばして置く
        let mut content = Content::new();
        content.transform([w, 0.0, 0.0, h, 0.0, 0.0]);
        content.x_object(PAGE_XOBJECT);
        pdf.stream(content_id, &content.finish());
        pdf.extend(&chunk);
        page_ids.push(page_id);
    }

    pdf.catalog(catalog_id).pages(page_tree_id);
    pdf.pages(page_tree_id)
        .count(page_ids.len() as i32)
        .kids(page_ids);
    Ok(pdf.finish())
}

fn parse_svg(svg: &str) -> Result<usvg::Tree, PdfError> {
    let mut options = usvg::Options::default();
    *options.fontdb_mut() = fontdb().clone();
    usvg::Tree::from_str(svg, &options).map_err(|e| PdfError::Svg(e.to_string()))
}

/// SVGの寸法 (96dpiのユーザー単位) からPDFのページ寸法 (pt) を求める。
fn page_size_pt(tree: &usvg::Tree) -> (f32, f32) {
    let scale = PDF_POINTS_PER_INCH / SVG_USER_UNIT_DPI;
    (tree.size().width() * scale, tree.size().height() * scale)
}

fn svg_to_pdf(svg: String) -> Result<Vec<u8>, PdfError> {
    svgs_to_pdf(std::slice::from_ref(&svg))
}

#[cfg(test)]
mod tests {
    /// PDF text is mapped to a Japanese-capable system font per OS: Hiragino Sans/Menlo on macOS, Yu Gothic UI/Consolas on Windows, Noto Sans CJK JP/DejaVu Sans Mono elsewhere.
    /// PDFの文字はOSごとに日本語グリフを持つ標準書体へ割り当てる: macOS=Hiragino Sans/Menlo、Windows=Yu Gothic UI/Consolas、その他(Linux)=Noto Sans CJK JP/DejaVu Sans Mono。
    #[test]
    fn preferred_families_follow_the_operating_system() {
        let (sans, mono) = preferred_families();
        let expected = if cfg!(target_os = "macos") {
            ("Hiragino Sans", "Menlo")
        } else if cfg!(target_os = "windows") {
            ("Yu Gothic UI", "Consolas")
        } else {
            ("Noto Sans CJK JP", "DejaVu Sans Mono")
        };
        assert_eq!((sans, mono), expected);
    }

    /// When the preferred font is not installed, another installed font is chosen: a Japanese font first, then a common Latin font, then any other.
    /// 標準書体が入っていないときは、入っている書体から選ぶ。日本語の書体、一般的な欧文の書体、その他の順に選ぶ。
    #[test]
    fn another_installed_font_is_chosen_when_the_preferred_one_is_missing() {
        let fonts = |list: &[(&str, bool)]| list.iter().map(|(n, m)| (n.to_string(), *m)).collect::<Vec<_>>();
        let all = fonts(&[("Zed Mono", true), ("DejaVu Sans", false), ("IPAexGothic", false), ("Any", false)]);
        assert_eq!(pick_family("Any", &all, false), "Any");
        assert_eq!(pick_family("Missing", &all, false), "IPAexGothic");
        assert_eq!(pick_family("Missing", &all, true), "Zed Mono");
        let latin = fonts(&[("Any", false), ("DejaVu Sans", false)]);
        assert_eq!(pick_family("Missing", &latin, false), "DejaVu Sans");
        assert_eq!(pick_family("Missing", &latin, true), "DejaVu Sans");
        assert_eq!(pick_family("Missing", &fonts(&[("B", false), ("A", false)]), false), "A");
        assert_eq!(pick_family("Missing", &[], false), "Missing");
    }

    /// Text is still drawn on a computer without the preferred fonts; giving the missing font name as it is would drop all text.
    /// 標準書体が無いパソコンでも文字を描く。無い書体名をそのまま渡すと、文字がすべて消える。
    #[test]
    fn text_is_drawn_without_the_preferred_font() {
        let drawn = |family: &str| {
            let mut options = usvg::Options::default();
            let mut db = fontdb().clone();
            db.set_sans_serif_family(family);
            db.set_serif_family("no such font");
            *options.fontdb_mut() = db;
            let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="50" height="20"><text x="1" y="15" font-family="sans-serif">Wire</text></svg>"#;
            usvg::Tree::from_str(svg, &options).unwrap().root().has_children()
        };
        let installed: Vec<(String, bool)> = fontdb()
            .faces()
            .flat_map(|f| f.families.iter().map(|(n, _)| (n.clone(), f.monospaced)))
            .collect();
        assert!(!drawn("no such font"));
        assert!(drawn(&pick_family("no such font", &installed, false)));
    }

    use super::*;
    use madake_base::geometry::Point;
    use madake_base::model::*;
    use crate::report_sheet::ReportKind;
    use madake_base::symbol::sheet_symbol_defs;
    use uuid::Uuid;

    /// PDF内の全ページの /MediaBox [0 0 w h] を (幅, 高さ) ptで取り出す。
    fn media_boxes(pdf: &[u8]) -> Vec<(f64, f64)> {
        let needle = b"/MediaBox [0 0 ";
        let mut out = Vec::new();
        let mut from = 0;
        while let Some(i) = pdf[from..]
            .windows(needle.len())
            .position(|w| w == needle)
            .map(|p| from + p)
        {
            let rest = &pdf[i + needle.len()..];
            let end = rest.iter().position(|b| *b == b']').expect("MediaBoxの終端");
            let text = std::str::from_utf8(&rest[..end]).expect("MediaBox");
            let nums: Vec<f64> = text
                .split_whitespace()
                .map(|s| s.parse().expect("数値"))
                .collect();
            out.push((nums[0], nums[1]));
            from = i + needle.len();
        }
        out
    }

    /// PDFのページ数 (/Count)。
    fn page_count(pdf: &[u8]) -> usize {
        let needle = b"/Count ";
        let i = pdf
            .windows(needle.len())
            .position(|w| w == needle)
            .expect("/Count");
        let rest = &pdf[i + needle.len()..];
        let end = rest.iter().position(|b| !b.is_ascii_digit()).expect("終端");
        std::str::from_utf8(&rest[..end]).expect("数値").parse().expect("数値")
    }

    /// 2シート (A3横) + 端子台TB1 + 改訂を持つデモプロジェクト。
    fn book_project() -> Project {
        let mut project = Project::new("PDF一括デモ");
        project.sheets[0].title_block.drawing_no = "MDK-001".into();
        project.sheets[0].revisions = vec![Revision {
            mark: "A".into(),
            date: "2026-02-01".into(),
            description: "初版".into(),
            by: "山田".into(),
            ..Default::default()
        }];
        let tb = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "terminal_block_4p".into(),
            at: Point::new(100.0, 100.0),
            rotation: 0,
            mirror: false,
            reference: "TB1".into(),
            value: "BN 4P".into(),
            attrs: Default::default(),
        });
        let wire = Entity::Wire(Wire {
            id: Uuid::new_v4(),
            points: vec![Point::new(50.0, 92.5), Point::new(97.5, 92.5)],
            color: "red".into(),
            sq: 0.75,
            length_m: None,
            length_source: Default::default(),
            part_no: None,
            net: None,
            dashed: false, weight_mm: None,
            net_fixed: false,
            number: None,
            net_name: None,
        });
        for e in [tb, wire] {
            project.sheets[0].entities.insert(e.id(), e);
        }
        let mut s2 = Sheet::new("2 現場配線", PaperSize::A3, Orientation::Landscape);
        s2.title_block.drawing_no = "MDK-002".into();
        project.sheets.push(s2);
        project
    }

    /// PDF export produces a valid PDF document (%PDF- header) of non-trivial size, including Japanese text.
    /// PDF出力は日本語を含む正しいPDF文書(%PDF-ヘッダ)を非自明なサイズで生成する。
    #[test]
    fn sheet_to_pdf_produces_pdf_bytes() {
        let mut sheet = Sheet::new("TB1", PaperSize::A3, Orientation::Landscape);
        sheet.title_block.drawing_no = "MDK-001".into();
        sheet.title_block.title = "動力系統図".into();
        let s = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "terminal_block_4p".into(),
            at: Point::new(100.0, 100.0),
            rotation: 0,
            mirror: false,
            reference: "TB1".into(),
            value: String::new(),
            attrs: Default::default(),
        });
        let w = Entity::Wire(Wire {
            id: Uuid::new_v4(),
            points: vec![Point::new(50.0, 92.5), Point::new(97.5, 92.5)],
            color: "red".into(),
            sq: 0.75,
            length_m: None,
            length_source: Default::default(),
            part_no: None,
            net: None,
            dashed: false, weight_mm: None,
            net_fixed: false,
            number: None,
            net_name: None,
        });
        for e in [s, w] {
            sheet.entities.insert(e.id(), e);
        }
        let pdf = sheet_to_pdf(&sheet, &sheet_symbol_defs(&sheet), &[]).expect("pdf");
        assert!(pdf.starts_with(b"%PDF-"), "PDFヘッダ");
        assert!(pdf.len() > 1000, "非自明なサイズ: {}", pdf.len());
    }

    /// The PDF page is exactly the size of the paper (A3 landscape = 420x297mm), so printing at 100% is 1:1.
    /// PDFのページ寸法は用紙そのもの (A3横=420×297mm) になり、100%で印刷すると原寸になる。
    #[test]
    fn pdf_page_is_the_size_of_the_paper() {
        let sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        let pdf = sheet_to_pdf(&sheet, &sheet_symbol_defs(&sheet), &[]).expect("pdf");
        let (w, h) = media_boxes(&pdf)[0];
        // 1mm = 72/25.4 pt
        assert!((w - 420.0 * 72.0 / 25.4).abs() < 0.1, "幅 {w}pt");
        assert!((h - 297.0 * 72.0 / 25.4).abs() < 0.1, "高さ {h}pt");
    }

    /// A PDF book is ordered cover page, then every circuit sheet, then the selected report pages.
    /// PDF一括出力のページは 表紙 → 回路図の全シート → 選択した帳票 の順に並ぶ。
    #[test]
    fn pdf_book_is_cover_then_sheets_then_reports() {
        let project = book_project();
        let options = PdfBookOptions {
            include_reports: vec![ReportKind::WireList, ReportKind::TerminalChart],
            cover: true,
        };
        let pages = project_pdf_pages(&project, &options);
        // 表紙1 + 回路2 + From-To 1 + 端子台チャート 1
        assert_eq!(pages.len(), 5, "ページ数");
        assert!(pages[0].contains("図面一覧"), "1枚目は表紙");
        assert!(pages[1].contains("MDK-001"), "2枚目は1シート目の回路図");
        assert!(pages[2].contains("MDK-002"), "3枚目は2シート目の回路図");
        assert!(pages[3].contains("From-To"), "4枚目はFrom-Toリスト");
        assert!(pages[4].contains("TB1"), "5枚目は端子台チャート");
    }

    /// A PDF book can also carry the graphical terminal diagram, which lands among the report pages in the order it was listed.
    /// PDF一括出力には端子接続図も入れられ、指定した順で帳票ページとして並ぶ。
    #[test]
    fn pdf_book_can_include_the_terminal_diagram() {
        let project = book_project();
        let options = PdfBookOptions {
            include_reports: vec![ReportKind::TerminalDiagram, ReportKind::WireList],
            cover: true,
        };
        let pages = project_pdf_pages(&project, &options);
        assert_eq!(pages.len(), 5, "表紙1+回路2+端子接続図1+From-To1");
        assert!(pages[3].contains("端子接続図 TB1"), "4枚目は端子接続図");
        assert!(
            pages[3].contains(crate::terminal_diagram::OUTSIDE_CAPTION),
            "外部側の見出しが入る"
        );
        assert!(pages[4].contains("From-To"), "5枚目はFrom-Toリスト");
    }

    /// With no reports selected a PDF book holds just the cover and the circuit sheets.
    /// 帳票を選ばなければPDF一括出力は表紙と回路図シートだけになる。
    #[test]
    fn pdf_book_without_reports_is_cover_and_sheets_only() {
        let project = book_project();
        let pages = project_pdf_pages(&project, &PdfBookOptions::default());
        assert_eq!(pages.len(), 3);
    }

    /// The cover page can be turned off, leaving the circuit sheets first.
    /// 表紙は外すことができ、その場合は回路図シートが先頭になる。
    #[test]
    fn pdf_book_can_omit_the_cover() {
        let project = book_project();
        let options = PdfBookOptions { include_reports: Vec::new(), cover: false };
        let pages = project_pdf_pages(&project, &options);
        assert_eq!(pages.len(), 2);
        assert!(pages[0].contains("MDK-001"), "1枚目から回路図");
    }

    /// Exporting the book writes one PDF document holding every page, with report pages on A4 even when the circuit is A3.
    /// 一括出力は全ページを1つのPDF文書にまとめ、回路図がA3でも帳票ページはA4になる。
    #[test]
    fn pdf_book_merges_every_page_into_one_document() {
        let project = book_project();
        let options = PdfBookOptions {
            include_reports: vec![ReportKind::Bom],
            cover: true,
        };
        let pdf = export_project_pdf(&project, &options).expect("PDF");
        assert!(pdf.starts_with(b"%PDF-"), "PDFヘッダ");
        let boxes = media_boxes(&pdf);
        assert_eq!(boxes.len(), 4, "表紙+回路2+BOM");
        assert_eq!(page_count(&pdf), 4, "/Count");
        let a4 = (297.0 * 72.0 / 25.4, 210.0 * 72.0 / 25.4);
        let a3 = (420.0 * 72.0 / 25.4, 297.0 * 72.0 / 25.4);
        for (i, expected) in [a4, a3, a3, a4].iter().enumerate() {
            assert!(
                (boxes[i].0 - expected.0).abs() < 0.1 && (boxes[i].1 - expected.1).abs() < 0.1,
                "{}ページ目 {:?} != {:?}",
                i + 1,
                boxes[i],
                expected
            );
        }
    }

    /// A book of a project with no sheet at all still produces a valid one-page PDF (the cover).
    /// シートが1枚も無いプロジェクトでも、表紙だけの正しい1ページPDFになる。
    #[test]
    fn pdf_book_of_an_empty_project_is_just_the_cover() {
        let mut project = Project::new("空");
        project.sheets.clear();
        let pdf = export_project_pdf(&project, &PdfBookOptions::default()).expect("PDF");
        assert!(pdf.starts_with(b"%PDF-"));
        assert_eq!(page_count(&pdf), 1);
    }
    /// A panel-layout sheet is part of the book: exporting the project puts it in the PDF right after the schematic sheets.
    /// 盤レイアウトシートも一括出力に含まれ、回路図シートに続けてPDFへ入る。
    #[test]
    fn the_pdf_book_includes_the_panel_sheet() {
        let mut project = Project::new("盤入りブック");
        let mut panel =
            Sheet::new_kind("盤", PaperSize::A3, Orientation::Landscape, SheetKind::Panel);
        let outline = Entity::PanelOutline(PanelOutline {
            id: Uuid::new_v4(),
            at: Point::new(40.0, 40.0),
            w: 200.0,
            h: 150.0,
            name: "制御盤".into(),
        });
        panel.entities.insert(outline.id(), outline);
        project.sheets.push(panel);
        let pages = project_pdf_pages(&project, &PdfBookOptions::default());
        assert_eq!(pages.len(), 3, "表紙 + 回路図1枚 + 盤1枚");
        assert!(pages[2].contains("制御盤"), "盤シートのページ: {}", pages[2]);
        let pdf = export_project_pdf(&project, &PdfBookOptions::default()).expect("PDF");
        assert_eq!(page_count(&pdf), 3);
    }

    /// The panel placement table can be bound into the PDF book like any other report.
    /// 盤内部品配置表も他の帳票と同じようにPDF一括出力へ綴じられる。
    #[test]
    fn the_pdf_book_can_include_the_panel_placement_table() {
        let mut project = Project::new("盤入りブック");
        let mut panel =
            Sheet::new_kind("盤", PaperSize::A3, Orientation::Landscape, SheetKind::Panel);
        let fp = Entity::Footprint(Footprint {
            device: None,
            id: Uuid::new_v4(),
            at: Point::new(100.0, 100.0),
            w: 20.0,
            h: 40.0,
            rotation: 0,
            reference: "K1".into(),
            part_no: "MDK-RLY-24V".into(),
            item_no: Some(1),
        });
        panel.entities.insert(fp.id(), fp);
        project.sheets.push(panel);
        let options = PdfBookOptions {
            include_reports: vec![ReportKind::PanelPlacement],
            cover: false,
        };
        let pages = project_pdf_pages(&project, &options);
        assert_eq!(pages.len(), 3, "回路図1枚 + 盤1枚 + 配置表1枚");
        assert!(pages[2].contains("盤内部品配置表"), "{}", pages[2]);
    }

    /// A 1x1 PNG, base64-encoded (red pixel).
    const PNG_1X1: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==";

    fn svg_with_image(href: &str) -> String {
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100mm\" height=\"50mm\" viewBox=\"0 0 100 50\">\
             <image x=\"10\" y=\"10\" width=\"40\" height=\"20\" preserveAspectRatio=\"xMidYMid meet\" href=\"{href}\"/></svg>"
        )
    }

    /// A PNG embedded in the sheet SVG as a data URI is written into the PDF as an image object.
    /// シートのSVGへdata URIで埋め込んだPNGは、PDFに画像オブジェクトとして書き出される。
    #[test]
    fn an_embedded_png_reaches_the_pdf() {
        let svg = svg_with_image(&format!("data:image/png;base64,{PNG_1X1}"));
        let pdf = svgs_to_pdf(&[svg]).expect("pdf");
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Subtype /Image"), "PDFに画像が無い");
    }

    /// An SVG image embedded as a data URI is converted too: the PDF is produced and is larger than the same page without the image.
    /// data URIで埋め込んだSVG画像も変換される。PDFができ、画像の無い同じページより大きい。
    #[test]
    fn an_embedded_svg_image_reaches_the_pdf() {
        use base64::Engine as _;
        let inner = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><rect width=\"10\" height=\"10\" fill=\"#c00\"/></svg>";
        let b64 = base64::engine::general_purpose::STANDARD.encode(inner);
        let with = svgs_to_pdf(&[svg_with_image(&format!("data:image/svg+xml;base64,{b64}"))]).expect("pdf");
        // 比べる相手は、画像の要素そのものが無い同じ大きさのページ
        let blank = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100mm\" height=\"50mm\" viewBox=\"0 0 100 50\"></svg>";
        let without = svgs_to_pdf(&[blank.to_string()]).expect("pdf");
        assert!(with.len() > without.len(), "{} <= {}", with.len(), without.len());
    }

    /// 表紙・回路図2枚・盤シート (外形とフットプリント) と、全種類の帳票を綴じる設定。
    fn full_book() -> (Project, PdfBookOptions) {
        let mut project = book_project();
        let mut panel = Sheet::new_kind("盤", PaperSize::A3, Orientation::Landscape, SheetKind::Panel);
        for e in [
            Entity::PanelOutline(PanelOutline { id: Uuid::new_v4(), at: Point::new(40.0, 40.0), w: 200.0, h: 150.0, name: "制御盤".into() }),
            Entity::Footprint(Footprint {
                device: None,
                id: Uuid::new_v4(),
                at: Point::new(100.0, 100.0),
                w: 20.0,
                h: 40.0,
                rotation: 0,
                reference: "K1".into(),
                part_no: "MDK-RLY-24V".into(),
                item_no: Some(1),
            }),
        ] {
            panel.entities.insert(e.id(), e);
        }
        project.sheets.push(panel);
        let options = PdfBookOptions {
            include_reports: vec![
                ReportKind::WireList,
                ReportKind::TerminalChart,
                ReportKind::TerminalDiagram,
                ReportKind::Bom,
                ReportKind::Xref,
                ReportKind::PlcIo,
                ReportKind::PanelPlacement,
                ReportKind::CableList,
                ReportKind::PanelWiring,
                ReportKind::Harness,
                ReportKind::MarkTubes,
                ReportKind::WireCut,
            ],
            cover: true,
        };
        (project, options)
    }

    /// With a stroke font every page of the PDF book (the cover, every sheet and every kind of report) is lettered with strokes and keeps no text element.
    /// ストロークフォントを選ぶと、PDF一括出力の全ページ (表紙・全シート・全種類の帳票) の文字が線で描かれ、text要素は1つも残らない。
    #[test]
    fn every_page_of_the_pdf_book_uses_the_stroke_font() {
        let (mut project, options) = full_book();
        project.text_font = Some(TextFont { id: "kst32b".into(), latin: Latin::Half, pen_mm: None, spacing: None, stretch: None, });
        let pages = project_pdf_pages(&project, &options);
        // 表紙1 + 回路2 + 盤1 + 帳票9種 (どれも1枚以上)
        assert!(pages.len() >= 13, "{}", pages.len());
        for (i, page) in pages.iter().enumerate() {
            let left: Vec<&str> = page.lines().filter(|l| l.contains("<text")).collect();
            assert!(left.is_empty(), "page {i}: {left:?}");
            assert!(page.contains("stroke-linejoin=\"round\"/>"), "page {i}");
        }
    }

    /// After exporting the book of a project with a stroke font, the book of a project without one is exactly what it would be on its own.
    /// ストロークフォントのプロジェクトを一括出力した後でも、書体の無いプロジェクトの一括出力は単独で書いたときと1バイトも変わらない。
    #[test]
    fn the_stroke_font_of_one_book_does_not_leak_into_the_next() {
        let (plain, options) = full_book();
        let fresh = project_pdf_pages(&plain, &options);
        assert!(fresh.iter().any(|p| p.contains("<text")));
        let mut stroked = plain.clone();
        stroked.text_font = Some(TextFont { id: "kst32b".into(), latin: Latin::Half, pen_mm: None, spacing: None, stretch: None, });
        assert_ne!(project_pdf_pages(&stroked, &options), fresh);
        assert_eq!(project_pdf_pages(&plain, &options), fresh);
    }

    /// A layout-comparison copy of a sheet adds no page to the PDF book and changes nothing on the other pages, including the list and the totals.
    /// 配置比較用の複製シートがあってもPDF一括出力のページは増えず、表紙のシート一覧・帳票の数量・各ページの内容は複製が無いときと同じになる。
    #[test]
    fn the_pdf_book_ignores_layout_comparison_copies() {
        let (plain, options) = full_book();
        let mut copied = plain.clone();
        for i in 0..plain.sheets.len() {
            let (copy, _) = madake_base::variants::duplicate_sheet(&plain.sheets[i], "案A");
            copied.sheets.push(copy);
        }
        assert_eq!(project_pdf_pages(&copied, &options), project_pdf_pages(&plain, &options));
    }
}

#[cfg(test)]
mod frame_logo_tests {
    use super::svgs_to_pdf;
    use madake_base::frame_template::list_from;
    use madake_base::frame_template::test_support::{png_1x1, sheet, user_dir_with_logo};

    /// A sheet drawn with a template whose logo was loaded from a real PNG file is exported to a PDF that contains the image.
    /// 実際のPNGファイルから読み込んだロゴを持つテンプレートで描いた図面は、その画像を含むPDFとして書き出される。
    #[test]
    fn a_loaded_logo_reaches_the_pdf() {
        let dir = user_dir_with_logo("logo.png", &png_1x1());
        let t = list_from(None, Some(&dir)).templates.into_iter().find(|t| t.id == "with-logo").unwrap();
        let svg = madake_base::svg::sheet_to_svg_with_frame(&sheet(), &[], &t, &[]);
        assert!(svg.contains("<image "), "{svg}");
        let pdf = svgs_to_pdf(&[svg]).expect("pdf");
        assert!(String::from_utf8_lossy(&pdf).contains("/Subtype /Image"), "PDFに画像が無い");
    }

    /// A logo file that has an image extension but is not a readable image does not stop the export: the sheet still becomes a PDF.
    /// 画像の拡張子を持つが画像として読めないロゴファイルがあっても、書き出しは止まらない。図面はPDFになる。
    #[test]
    fn a_broken_logo_image_does_not_stop_the_pdf_export() {
        for file in ["logo.png", "logo.jpg", "logo.svg"] {
            let dir = user_dir_with_logo(file, b"not an image");
            let t = list_from(None, Some(&dir)).templates.into_iter().find(|t| t.id == "with-logo").unwrap();
            let svg = madake_base::svg::sheet_to_svg_with_frame(&sheet(), &[], &t, &[]);
            let pdf = svgs_to_pdf(&[svg]);
            assert!(pdf.is_ok(), "{file}: {:?}", pdf.err());
        }
    }
}
