//! 帳票の図面シート化。CSVと同じ内容を**図枠+表題欄付きのA4横ページ**として描き、
//! 回路図と同じ紙にまとめて印刷・PDF化できるようにする。
//!
//! - 汎用テーブルページ [`report_sheet_svg`] が全帳票の土台。行が1ページに収まらなければ
//!   自動でページを分け、各ページに列見出しを再掲する
//! - 各帳票 (From-Toリスト・端子台チャート・部品表・クロスリファレンス表) は行データを
//!   それぞれのモジュール (`reports` / `terminal_chart` / `xref`) から取り、ここでは描画だけを行う
//! - 表紙 [`cover_sheet_svg`] はPDF一括出力 ([`crate::pdf::export_project_pdf`]) の1ページ目

use madake_base::Lang;
use std::fmt::Write as _;

use madake_base::model::{EntityId, PaperSize, Project};
use madake_base::reports::BomCatalog;
use madake_base::svg::{
    line_el, n, rect_el, text_el, CELL_PAD, FRAME_MARGIN, FRAME_STROKE, ROW_H, RULE_STROKE,
    TITLE_FONT, TITLE_W,
};

/// 帳票ページの用紙 (A4横)。回路図がA3でも帳票はA4に統一する。
pub const REPORT_PAPER: PaperSize = PaperSize::A4;
/// 帳票名 (ページ左上) の文字高さ (mm)。
const REPORT_TITLE_FONT: f64 = 5.0;
/// 図枠上端から帳票名ベースラインまで (mm)。
const REPORT_TITLE_BASELINE: f64 = 7.0;
/// 帳票名の下から表の上端までの余白 (mm)。
const TITLE_GAP: f64 = 3.0;
/// 帳票ページの表題欄の行数 (プロジェクト行・日付/ページ行)。
const REPORT_TITLE_ROWS: f64 = 2.0;
/// 表題欄のラベル列の幅 (mm)。
const LABEL_COL_W: f64 = 24.0;
/// 表と表題欄の間の余白 (mm)。
const TABLE_BOTTOM_GAP: f64 = 3.0;
/// 表の本文行の高さ (mm)。
const TABLE_ROW_H: f64 = 6.0;
/// 表の列見出し行の高さ (mm)。
const TABLE_HEADER_H: f64 = 7.0;
/// 表の本文・列見出しの文字高さ (mm)。
const TABLE_FONT: f64 = 2.6;
/// 半角1文字の幅 (文字高さに対する比)。全角はこの2倍として省略位置を見積もる。
const HALF_CHAR_RATIO: f64 = 0.55;
/// 列幅を超えたセルの末尾に付ける記号。
const ELLIPSIS: &str = "…";
/// 表紙のプロジェクト名の文字高さ (mm)。
const COVER_NAME_FONT: f64 = 8.0;
/// 表紙の見出し・注記の文字高さ (mm)。
const COVER_NOTE_FONT: f64 = 3.0;
#[path = "manufacturing_sheet.rs"]
mod manufacturing_sheet;

/// 表紙のシート一覧の列見出し。
pub const COVER_SHEET_COLUMNS: [&str; 5] = ["No", "シート名", "図番", "品名", "Rev"];
const COVER_SHEET_COLUMNS_EN: [&str; 5] = ["No", "Sheet name", "Drawing no.", "Title", "Rev"];

/// 帳票ページの体裁 (表題欄に入れる情報と列幅の相対比)。
#[derive(Debug, Clone, Default)]
pub struct ReportMeta {
    /// 表題欄の「プロジェクト」欄。
    pub project_name: String,
    /// 表題欄の「日付」欄。
    pub date: String,
    /// 列幅の相対比。列数と長さが一致するときだけ採用し、それ以外 (空を含む) は等分にする。
    pub col_ratios: Vec<f64>,
    /// 表題欄の見出しの言語。
    pub lang: Lang,
}

impl ReportMeta {
    /// プロジェクトから既定の体裁を作る (日付は1枚目のシートの表題欄から借りる)。
    pub fn from_project(project: &Project) -> Self {
        Self {
            project_name: project.name.clone(),
            date: project
                .sheets
                .first()
                .map(|s| s.title_block.date.clone())
                .unwrap_or_default(),
            col_ratios: Vec::new(),
            lang: project.lang,
        }
    }

    /// 列幅の相対比を指定した体裁を返す。
    pub fn with_col_ratios(mut self, ratios: &[f64]) -> Self {
        self.col_ratios = ratios.to_vec();
        self
    }
}

/// PDF一括出力に含められる帳票の種類。JSON表記はCLI・Link APIと同じケバブケース
/// (`"wire-list"` / `"terminal-chart"` / `"terminal-diagram"` / `"bom"` / `"xref"`)。
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum ReportKind {
    /// From-To電線リスト。
    WireList,
    /// 端子台チャート (端子台1つにつき1表)。
    TerminalChart,
    /// 端子接続図 (端子台1つにつき1ページのグラフィカル図)。
    TerminalDiagram,
    /// 部品表。
    Bom,
    /// クロスリファレンス表 (ネット所在一覧)。
    Xref,
    /// PLC I/Oレポート (割付表+図面から読んだ接続先・線番)。
    PlcIo,
    /// 盤内部品配置表 (盤レイアウトシートのフットプリント一覧)。
    PanelPlacement,
    /// ケーブル一覧 (多芯ケーブル単位: 型番・芯数・長さ・両端の機器・使用芯/予備芯)。
    CableList,
    /// 盤内配線図 (盤に置いた部品ごとに、端子の線番・行き先・線色/sq)。
    PanelWiring,
    /// 負荷・電圧降下一覧 (負荷ごとの定格電流、計算電流、負荷の電圧、電圧降下)。
    LoadTable,
    /// 保護機器一覧 (保護機器ごとの定格、下流の電線、最小の許容電流)。
    ProtectionTable,
    /// PLC I/O割付表 (モジュール1つぶんのアドレス・信号名・コメント。CSVは読み込み直せる)。
    /// 対象はモジュールのシンボルのentity idで指定する (モジュールが1つなら省略できる)。
    PlcAssignments,
    /// ハーネス表 (ハーネスごとの接続の両端・長さ・端末処理)。
    Harness,
    /// マークチューブデータ (接続の端ごとの線番と個数)。
    MarkTubes,
    /// 電線切断リスト (配線の接続ごとの品番・線色・線径・長さ・端末処理)。
    WireCut,
}

impl ReportKind {
    /// アプリの「PDF一括出力」が最初に選んでいる帳票 (綴じる順)。保護の確認と製造用の帳票は、選んだときだけ付くので含まない。
    pub const ALL: [ReportKind; 9] = [
        ReportKind::WireList,
        ReportKind::TerminalChart,
        ReportKind::TerminalDiagram,
        ReportKind::Bom,
        ReportKind::CableList,
        ReportKind::Xref,
        ReportKind::PlcIo,
        ReportKind::PanelPlacement,
        ReportKind::PanelWiring,
    ];

    /// 帳票名 (ページ左上と表題欄に出る)。
    pub fn title(self) -> &'static str {
        self.title_in(Lang::Ja)
    }

    /// `lang` の帳票名。
    pub fn title_in(self, lang: Lang) -> &'static str {
        if lang == Lang::En {
            return match self {
                ReportKind::WireList => "From-To wire list",
                ReportKind::TerminalChart => "Terminal chart",
                ReportKind::TerminalDiagram => "Terminal connection diagram",
                ReportKind::Bom => "Bill of materials (BOM)",
                ReportKind::Xref => "Cross-reference table",
                ReportKind::PlcIo => "PLC I/O report",
                ReportKind::PanelPlacement => "Panel placement table",
                ReportKind::CableList => "Cable list",
                ReportKind::PanelWiring => "Panel wiring diagram",
                ReportKind::LoadTable => "Load and voltage drop table",
                ReportKind::ProtectionTable => "Protection table",
                ReportKind::PlcAssignments => "PLC I/O assignments",
                ReportKind::Harness => "Harness table",
                ReportKind::MarkTubes => "Mark tube data",
                ReportKind::WireCut => "Wire cut list",
            };
        }
        match self {
            ReportKind::WireList => "From-To 電線リスト",
            ReportKind::TerminalChart => "端子台チャート",
            ReportKind::TerminalDiagram => "端子接続図",
            ReportKind::Bom => "部品表 (BOM)",
            ReportKind::Xref => "クロスリファレンス表",
            ReportKind::PlcIo => "PLC I/Oレポート",
            ReportKind::PanelPlacement => "盤内部品配置表",
            ReportKind::CableList => "ケーブル一覧",
            ReportKind::PanelWiring => "盤内配線図",
            ReportKind::LoadTable => "負荷・電圧降下一覧",
            ReportKind::ProtectionTable => "保護機器一覧",
            ReportKind::PlcAssignments => "PLC I/O割付表",
            ReportKind::Harness => "ハーネス表",
            ReportKind::MarkTubes => "マークチューブデータ",
            ReportKind::WireCut => "電線切断リスト",
        }
    }

    /// この帳票の図面ページ (1要素=1ページのSVG)。データが空でも見出しだけのページを1枚返す。
    /// 部品表のカタログ欄は空欄 ([`ReportKind::pages_with`] に空の表を渡したのと同じ)。
    pub fn pages(self, project: &Project) -> Vec<String> {
        self.pages_with(project, &BomCatalog::new())
    }

    /// [`ReportKind::pages`] と同じだが、部品表は`catalog`で型番を引き当てた列を埋める。
    pub fn pages_with(self, project: &Project, catalog: &BomCatalog) -> Vec<String> {
        match self {
            ReportKind::WireList => wire_list_sheet_svg(project),
            ReportKind::TerminalChart => terminal_charts_sheet_svg(project),
            ReportKind::TerminalDiagram => {
                crate::terminal_diagram::terminal_diagrams_svg(project)
            }
            ReportKind::Bom => bom_sheet_svg_with(project, catalog),
            ReportKind::Xref => xref_table_sheet_svg(project),
            ReportKind::PlcIo => plc_io_sheet_svg(project),
            ReportKind::PanelPlacement => panel_placement_sheet_svg(project),
            ReportKind::CableList => cable_list_sheet_svg(project),
            ReportKind::PanelWiring => crate::panel_wiring::panel_wiring_svg(project),
            ReportKind::LoadTable => crate::protection_sheets::load_table_sheet_svg(project),
            ReportKind::ProtectionTable => crate::protection_sheets::protection_table_sheet_svg(project),
            ReportKind::PlcAssignments => madake_base::plc::assigned_module_refs(project)
                .iter()
                .flat_map(|module_ref| plc_assignments_sheet_svg(project, module_ref))
                .collect(),
            ReportKind::Harness | ReportKind::MarkTubes | ReportKind::WireCut => {
                manufacturing_sheet::pages(project, self)
            }
        }
    }
}

/// 帳票1種の出力形式。JSON表記はケバブケース (`"csv"` / `"pdf"`)。
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum ReportFormat {
    /// 表計算ソフトで開けるCSV (BOM付きUTF-8)。
    Csv,
    /// 図枠+表題欄付きのA4横ページを綴じたPDF。
    Pdf,
}

/// 帳票の書き出しに失敗した理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportError {
    /// この帳票にはその出力形式が無い (端子接続図のCSVなど)。
    UnsupportedFormat(ReportKind, ReportFormat),
    /// 対象に指定されたIDの端子台が見つからない。
    TerminalBlockNotFound,
    /// PLC I/O割付表の対象のモジュールが決まらない (指定が無く複数ある、指定が見つからない)。
    PlcModuleNotFound,
    /// PDFの組み立てに失敗した。
    Pdf(String),
}

impl std::fmt::Display for ReportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReportError::UnsupportedFormat(kind, _) => {
                write!(f, "「{}」はCSVでは出力できません (図面のためPDFを選んでください)", kind.title())
            }
            ReportError::TerminalBlockNotFound => write!(f, "指定された端子台が見つかりません"),
            ReportError::PlcModuleNotFound => write!(f, "PLCモジュールを1つ指定してください"),
            ReportError::Pdf(e) => write!(f, "PDFの生成に失敗しました: {e}"),
        }
    }
}

impl std::error::Error for ReportError {}

/// 帳票1種を1ファイル分のバイト列にする。
///
/// - `entity_id` は端子台チャート・端子接続図の対象を1つの端子台に絞るときだけ渡す
///   (Noneならプロジェクト内の全端子台)。他の帳票では無視される
/// - 戻り値は (中身, 件数)。件数はCSVなら本文の行数、PDFならページ数
/// - 端子接続図はグラフィカルな図面なのでCSVでは出せない ([`ReportError::UnsupportedFormat`])
/// - 部品表のカタログ欄は空欄 (部品DBから引き当てるなら [`report_bytes_with`])
pub fn report_bytes(
    project: &Project,
    kind: ReportKind,
    format: ReportFormat,
    entity_id: Option<EntityId>,
) -> Result<(Vec<u8>, usize), ReportError> {
    report_bytes_with(project, kind, format, entity_id, &BomCatalog::new())
}

/// [`report_bytes`] と同じだが、部品表は`catalog`で型番を引き当てた列 (メーカ・品名・単価・
/// 通貨・金額・購入先) と通貨ごとの合計行を出す。他の帳票は`catalog`を見ない。
pub fn report_bytes_with(
    project: &Project,
    kind: ReportKind,
    format: ReportFormat,
    entity_id: Option<EntityId>,
    catalog: &BomCatalog,
) -> Result<(Vec<u8>, usize), ReportError> {
    match format {
        ReportFormat::Csv => {
            if let Some(table) = manufacturing_sheet::table(project, kind) {
                return Ok((madake_base::reports::csv_file_bytes(&table.csv()), table.rows.len()));
            }
            let csv = report_csv_with(project, kind, entity_id, catalog)?;
            // 見出し行を除いた本文の行数
            let rows = csv.lines().count().saturating_sub(1);
            Ok((madake_base::reports::csv_file_bytes(&csv), rows))
        }
        ReportFormat::Pdf => {
            let pages = report_pages_with(project, kind, entity_id, catalog)?;
            let count = pages.len();
            let pdf = crate::pdf::svgs_to_pdf(&pages)
                .map_err(|e| ReportError::Pdf(e.to_string()))?;
            Ok((pdf, count))
        }
    }
}

/// 帳票1種のCSV本文 (見出し行つき)。対象の絞り込みは [`report_bytes`] と同じ。
pub fn report_csv(
    project: &Project,
    kind: ReportKind,
    entity_id: Option<EntityId>,
) -> Result<String, ReportError> {
    report_csv_with(project, kind, entity_id, &BomCatalog::new())
}

/// [`report_csv`] の部品カタログ付き版 ([`report_bytes_with`] を参照)。
pub fn report_csv_with(
    project: &Project,
    kind: ReportKind,
    entity_id: Option<EntityId>,
    catalog: &BomCatalog,
) -> Result<String, ReportError> {
    match (kind, entity_id) {
        (ReportKind::WireList, _) => Ok(madake_base::reports::wire_list_csv(project)),
        (ReportKind::Harness, _) => Ok(madake_base::manufacturing::harness_table(project).csv()),
        (ReportKind::MarkTubes, _) => Ok(madake_base::manufacturing::mark_tube_data(project).csv()),
        (ReportKind::WireCut, _) => Ok(madake_base::manufacturing::wire_cut_list(project).csv()),
        (ReportKind::Bom, _) => Ok(madake_base::reports::bom_csv_with(project, catalog)),
        (ReportKind::Xref, _) => Ok(madake_base::xref::xref_table_csv(project)),
        (ReportKind::PlcIo, _) => Ok(madake_base::plc::plc_io_csv(project)),
        (ReportKind::PanelPlacement, _) => Ok(panel_placement_csv(project)),
        (ReportKind::CableList, _) => Ok(madake_base::cable::cable_list_csv(project)),
        (ReportKind::PanelWiring, _) => Ok(crate::panel_wiring::panel_wiring_csv(project)),
        (ReportKind::LoadTable, _) => Ok(madake_base::protection_report::load_table_csv(project)),
        (ReportKind::ProtectionTable, _) => Ok(madake_base::protection_report::protection_table_csv(project)),
        (ReportKind::PlcAssignments, id) => Ok(madake_base::plc::assignments_csv(
            project,
            &plc_module_ref(project, id)?,
        )),
        (ReportKind::TerminalChart, None) => {
            Ok(madake_base::terminal_chart::terminal_charts_csv(project))
        }
        (ReportKind::TerminalChart, Some(id)) => Some(madake_base::terminal_chart::terminal_chart_csv_in_project(project, id))
            .filter(|csv| !csv.is_empty())
            .ok_or(ReportError::TerminalBlockNotFound),
        (ReportKind::TerminalDiagram, _) => Err(ReportError::UnsupportedFormat(
            kind,
            ReportFormat::Csv,
        )),
    }
}

/// 帳票1種の図面ページ (1要素=1ページのSVG)。対象の絞り込みは [`report_bytes`] と同じ。
pub fn report_pages(
    project: &Project,
    kind: ReportKind,
    entity_id: Option<EntityId>,
) -> Result<Vec<String>, ReportError> {
    report_pages_with(project, kind, entity_id, &BomCatalog::new())
}

/// [`report_pages`] の部品カタログ付き版 ([`report_bytes_with`] を参照)。
pub fn report_pages_with(
    project: &Project,
    kind: ReportKind,
    entity_id: Option<EntityId>,
    catalog: &BomCatalog,
) -> Result<Vec<String>, ReportError> {
    // 帳票のページ (PDFの元) もプロジェクトの書体で描く
    let _font = madake_base::svg::text_font_scope(project.text_font.as_ref());
    match (kind, entity_id) {
        (ReportKind::PlcAssignments, id) => Ok(plc_assignments_sheet_svg(
            project,
            &plc_module_ref(project, id)?,
        )),
        (ReportKind::TerminalChart, Some(id)) => {
            terminal_chart_sheet_svg(project, id).ok_or(ReportError::TerminalBlockNotFound)
        }
        (ReportKind::TerminalDiagram, Some(id)) => {
            let pages = crate::terminal_diagram::terminal_diagram_svg(project, id);
            if pages.is_empty() {
                Err(ReportError::TerminalBlockNotFound)
            } else {
                Ok(pages)
            }
        }
        _ => Ok(kind.pages_with(project, catalog)),
    }
}

/// 表の1ページに入る本文行数。用紙・行高から決まる固定値。
pub fn rows_per_page() -> usize {
    let body = body_bottom() - table_top() - TABLE_HEADER_H;
    ((body / TABLE_ROW_H).floor() as usize).max(1)
}

/// 帳票ページの本文の上端Y (mm)。帳票名の下。
pub(crate) fn table_top() -> f64 {
    FRAME_MARGIN + REPORT_TITLE_BASELINE + TITLE_GAP
}

/// 帳票ページの本文の下端Y (mm)。表題欄の上。ここより下には描かない。
pub(crate) fn body_bottom() -> f64 {
    let (_, ph) = REPORT_PAPER.dimensions_mm();
    ph - FRAME_MARGIN - ROW_H * REPORT_TITLE_ROWS - TABLE_BOTTOM_GAP
}

/// 文字列の表示幅 (半角=1, 全角=2)。
fn text_units(s: &str) -> f64 {
    s.chars().map(|c| if c.is_ascii() { 1.0 } else { 2.0 }).sum()
}

/// 文字列を描いたときの幅 (mm)。[`fit_text`]が収まるかどうかを判断するのと同じ見積り。
/// レイアウトの側でテキストの分の場所を先に確保するのに使う (端子接続図の段レーンの帯)。
pub(crate) fn text_width(s: &str, font: f64) -> f64 {
    text_units(s) * font * HALF_CHAR_RATIO
}

/// セル内テキストを列幅に収める。溢れる場合は末尾を落として [`ELLIPSIS`] を付ける。
pub(crate) fn fit_text(s: &str, max_w: f64, font: f64) -> String {
    let unit = font * HALF_CHAR_RATIO;
    if max_w <= 0.0 {
        return String::new();
    }
    if text_units(s) * unit <= max_w {
        return s.to_string();
    }
    // 省略記号 (全角1文字) の分を残す
    let budget = max_w / unit - 2.0;
    let mut out = String::new();
    let mut used = 0.0;
    for c in s.chars() {
        let w = if c.is_ascii() { 1.0 } else { 2.0 };
        if used + w > budget {
            break;
        }
        out.push(c);
        used += w;
    }
    out.push_str(ELLIPSIS);
    out
}

/// 英語の語を1文字も切らずに列へ収めるときの、文字高さの下限 (mm)。
const MIN_WRAPPED_FONT: f64 = 1.6;
/// 折り返した行の間隔、ベースラインより上、ベースラインより下の大きさ (文字高さに対する比)。
const WRAP_PITCH: f64 = 1.15;
const WRAP_ASCENT: f64 = 0.85;
const WRAP_DESCENT: f64 = 0.2;

/// 折り返した `lines` 行の高さ (mm)。
fn wrapped_height(lines: usize, font: f64) -> f64 {
    font * (WRAP_ASCENT + WRAP_DESCENT + WRAP_PITCH * lines.saturating_sub(1) as f64)
}

/// `s` を空白で折り返し、幅 `max_w` に収まる行に分ける。1語が幅より長ければNone。
fn wrap_words(s: &str, max_w: f64, font: f64) -> Option<Vec<String>> {
    let mut lines: Vec<String> = Vec::new();
    for word in s.split_whitespace() {
        if text_width(word, font) > max_w {
            return None;
        }
        match lines.last_mut() {
            Some(line) if text_width(line, font) + text_width(" ", font) + text_width(word, font) <= max_w => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    Some(lines)
}

/// 表のセル1つの (文字高さ, 行)。日本語と、1行に収まる英語は従来の1行。英語は日本語より長いので、1行に収まらなければ
/// 高さ `height` の中で空白で折り返し (`max_lines` 行まで)、収まるだけ文字を小さくする。それでも収まらなければ省略する。
fn cell_lines(s: &str, max_w: f64, height: f64, max_lines: usize, lang: Lang) -> (f64, Vec<String>) {
    if lang == Lang::En && text_width(s, TABLE_FONT) > max_w {
        let mut font = TABLE_FONT;
        while font >= MIN_WRAPPED_FONT - 1e-9 {
            // 折り返した行は、右の余白の半分まで使ってよい
            let lines = wrap_words(s, max_w, font).or_else(|| wrap_words(s, max_w + CELL_PAD / 2.0, font));
            if let Some(lines) = lines.filter(|l| l.len() <= max_lines && wrapped_height(l.len(), font) <= height - 0.4) {
                return (font, lines);
            }
            font -= 0.1;
        }
    }
    (TABLE_FONT, vec![fit_text(s, max_w, TABLE_FONT)])
}

/// [`cell_lines`] の行を、上端 `top`・高さ `height` のセルの中央にそろえて書く。
fn draw_cell(out: &mut String, x: f64, top: f64, height: f64, (font, lines): (f64, Vec<String>)) {
    let first = if lines.len() > 1 {
        top + (height - wrapped_height(lines.len(), font)) / 2.0 + font * WRAP_ASCENT
    } else {
        top + height / 2.0 + font / 2.0
    };
    for (i, line) in lines.iter().enumerate() {
        text_el(out, x, first + font * WRAP_PITCH * i as f64, font, "#000", "start", line);
    }
}

/// 最後の列に収まらない文字を、下の行 (ほかの列は空欄) に続ける。`ratios`は[`ReportMeta::with_col_ratios`]と同じ。
pub(crate) fn wrap_last_column(rows: Vec<Vec<String>>, ratios: &[f64], lang: Lang) -> Vec<Vec<String>> {
    let (pw, _) = REPORT_PAPER.dimensions_mm();
    let share = ratios.last().copied().unwrap_or(1.0) / ratios.iter().sum::<f64>().max(1.0);
    let width = (pw - FRAME_MARGIN * 2.0) * share - CELL_PAD * 2.0;
    let mut out = Vec::with_capacity(rows.len());
    for mut row in rows {
        let Some(text) = row.last_mut().map(std::mem::take) else { continue };
        let columns = row.len();
        // 英語は語の途中で折り返さない
        if let Some(lines) = (lang == Lang::En).then(|| wrap_words(&text, width, TABLE_FONT)).flatten().filter(|l| !l.is_empty()) {
            for line in lines {
                row[columns - 1] = line;
                out.push(std::mem::replace(&mut row, vec![String::new(); columns]));
            }
            continue;
        }
        let mut line = String::new();
        for c in text.chars() {
            if !line.is_empty() && text_width(&line, TABLE_FONT) + text_width(&c.to_string(), TABLE_FONT) > width {
                row[columns - 1] = std::mem::take(&mut line);
                out.push(std::mem::replace(&mut row, vec![String::new(); columns]));
            }
            line.push(c);
        }
        row[columns - 1] = line;
        out.push(row);
    }
    out
}

/// 列の左端X (列数+1個。最後の要素は表の右端)。
fn column_lefts(x: f64, width: f64, columns: usize, ratios: &[f64]) -> Vec<f64> {
    let cols = columns.max(1);
    let equal = vec![1.0; cols];
    let ratios = if ratios.len() == cols && ratios.iter().all(|r| *r > 0.0) {
        ratios
    } else {
        &equal
    };
    let total: f64 = ratios.iter().sum();
    let mut lefts = Vec::with_capacity(cols + 1);
    let mut acc = 0.0;
    for r in ratios {
        lefts.push(x + width * acc / total);
        acc += r;
    }
    lefts.push(x + width);
    lefts
}

/// 表 (外枠・列見出し・罫線・セル) を描く。`rows`はこのページに載る分だけ渡す。
fn draw_table(out: &mut String, x: f64, top: f64, width: f64, columns: &[&str], rows: &[Vec<String>], ratios: &[f64], lang: Lang) {
    let lefts = column_lefts(x, width, columns.len(), ratios);
    let h = TABLE_HEADER_H + TABLE_ROW_H * rows.len() as f64;
    rect_el(out, x, top, width, h, "#fff", "#000", FRAME_STROKE);
    // 列見出し
    for (i, label) in columns.iter().enumerate() {
        let w = lefts[i + 1] - lefts[i] - CELL_PAD * 2.0;
        draw_cell(out, lefts[i] + CELL_PAD, top, TABLE_HEADER_H, cell_lines(label, w, TABLE_HEADER_H, 3, lang));
    }
    line_el(out, x, top + TABLE_HEADER_H, x + width, top + TABLE_HEADER_H, FRAME_STROKE, "#000");
    // 本文
    for (r, row) in rows.iter().enumerate() {
        let row_top = top + TABLE_HEADER_H + TABLE_ROW_H * r as f64;
        if r > 0 {
            line_el(out, x, row_top, x + width, row_top, RULE_STROKE, "#000");
        }
        for (i, cell) in row.iter().take(columns.len()).enumerate() {
            if cell.is_empty() {
                continue;
            }
            let w = lefts[i + 1] - lefts[i] - CELL_PAD * 2.0;
            draw_cell(out, lefts[i] + CELL_PAD, row_top, TABLE_ROW_H, cell_lines(cell, w, TABLE_ROW_H, 2, lang));
        }
    }
    // 列の区切り線 (表の上端から下端まで)
    for left in lefts.iter().take(columns.len()).skip(1) {
        line_el(out, *left, top, *left, top + h, RULE_STROKE, "#000");
    }
}

/// ページ共通: SVGの開始タグ+白地+図枠。左上に帳票名を書く。
pub(crate) fn page_open(title: &str) -> String {
    let (pw, ph) = REPORT_PAPER.dimensions_mm();
    let mut out = String::new();
    let _ = write!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}mm\" height=\"{}mm\" viewBox=\"0 0 {} {}\">\n",
        n(pw), n(ph), n(pw), n(ph)
    );
    let _ = write!(
        out,
        "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"#ffffff\"/>\n",
        n(pw), n(ph)
    );
    rect_el(
        &mut out,
        FRAME_MARGIN,
        FRAME_MARGIN,
        pw - 2.0 * FRAME_MARGIN,
        ph - 2.0 * FRAME_MARGIN,
        "none",
        "#000",
        FRAME_STROKE,
    );
    text_el(
        &mut out,
        FRAME_MARGIN + CELL_PAD,
        FRAME_MARGIN + REPORT_TITLE_BASELINE,
        REPORT_TITLE_FONT,
        "#000",
        "start",
        title,
    );
    out
}

/// 帳票ページの表題欄 (右下)。プロジェクト名・帳票名・日付・ページ n/N を入れる。
pub(crate) fn report_title_block(
    out: &mut String,
    title: &str,
    meta: &ReportMeta,
    page: usize,
    total: usize,
) {
    let (pw, ph) = REPORT_PAPER.dimensions_mm();
    let h = ROW_H * REPORT_TITLE_ROWS;
    let tx = pw - FRAME_MARGIN - TITLE_W;
    let ty = ph - FRAME_MARGIN - h;
    rect_el(out, tx, ty, TITLE_W, h, "#fff", "#000", FRAME_STROKE);
    line_el(out, tx, ty + ROW_H, tx + TITLE_W, ty + ROW_H, RULE_STROKE, "#000");
    line_el(out, tx + LABEL_COL_W, ty, tx + LABEL_COL_W, ty + h, RULE_STROKE, "#000");
    let rows: [(&str, String); 2] = [
        (meta.lang.pick("プロジェクト", "Project"), meta.project_name.clone()),
        (meta.lang.pick("帳票", "Report"), format!("{}    {}    {}/{}", title, meta.date, page, total)),
    ];
    let value_w = TITLE_W - LABEL_COL_W - CELL_PAD * 2.0;
    for (i, (label, value)) in rows.iter().enumerate() {
        let base = ty + ROW_H * i as f64 + ROW_H / 2.0 + TITLE_FONT / 2.0;
        text_el(out, tx + CELL_PAD, base, TITLE_FONT, "#000", "start", label);
        text_el(
            out,
            tx + LABEL_COL_W + CELL_PAD,
            base,
            TITLE_FONT,
            "#000",
            "start",
            &fit_text(value, value_w, TITLE_FONT),
        );
    }
}

/// 汎用の帳票ページ。表 (列見出し+行) を図枠・表題欄付きのA4横ページとして描く。
///
/// 戻り値は1要素=1ページのSVG文書。行が1ページに収まらないときは
/// [`rows_per_page`] ごとに分割し、**どのページにも列見出しを再掲**する。
/// 行が0件でも列見出しだけのページを1枚返す。列幅は `meta.col_ratios` の相対比、
/// 指定がなければ等分。列幅に収まらないセルは末尾を省略記号にする。
pub fn report_sheet_svg(
    title: &str,
    columns: &[&str],
    rows: &[Vec<String>],
    meta: &ReportMeta,
) -> Vec<String> {
    let (pw, _) = REPORT_PAPER.dimensions_mm();
    let width = pw - 2.0 * FRAME_MARGIN;
    let per_page = rows_per_page();
    let chunks: Vec<&[Vec<String>]> = if rows.is_empty() {
        vec![&[]]
    } else {
        rows.chunks(per_page).collect()
    };
    let total = chunks.len();
    chunks
        .into_iter()
        .enumerate()
        .map(|(i, chunk)| {
            let mut out = page_open(title);
            draw_table(
                &mut out,
                FRAME_MARGIN,
                table_top(),
                width,
                columns,
                chunk,
                &meta.col_ratios,
                meta.lang,
            );
            report_title_block(&mut out, title, meta, i + 1, total);
            out.push_str("</svg>\n");
            out
        })
        .collect()
}

/// From-To電線リストの図面ページ。内容はCSV ([`madake_base::reports::wire_list_csv`]) と同一。
pub fn wire_list_sheet_svg(project: &Project) -> Vec<String> {
    let rows = madake_base::reports::wire_list_rows(project);
    let columns = madake_base::reports::wire_list_columns(&rows, project.lang);
    // シート・From・To・電線品番を広めに、線色/sq/長さ/備考を狭く
    // (シート,From,To,嵌合相手,備考,線番,線色,線径sq,長さm,電線品番,ハーネス,ケーブル芯,From端末処理,To端末処理)
    let ratios = [8.0, 14.0, 14.0, 10.0, 8.0, 7.0, 6.0, 5.0, 5.0, 12.0, 8.0, 8.0, 14.0, 14.0];
    let meta = ReportMeta::from_project(project).with_col_ratios(&ratios[..columns.len()]);
    report_sheet_svg(
        ReportKind::WireList.title_in(project.lang),
        &columns,
        &rows,
        &meta,
    )
}

/// 端子台1つのチャートの図面ページ。`tb_id`が端子台シンボルでなければNone。
/// ページ左上の帳票名は「端子台チャート TB1」のように参照記号入りになる。
pub fn terminal_chart_sheet_svg(project: &Project, tb_id: EntityId) -> Option<Vec<String>> {
    let chart = madake_base::terminal_chart::terminal_chart_in_project(project, tb_id)?;
    Some(chart_sheet(project, &chart))
}

fn chart_sheet(project: &Project, chart: &madake_base::terminal_chart::TerminalChart) -> Vec<String> {
    let meta = ReportMeta::from_project(project)
        .with_col_ratios(&[6.0, 5.0, 20.0, 10.0, 24.0, 20.0, 8.0]);
    let title = format!("{} {}", ReportKind::TerminalChart.title_in(project.lang), chart.reference);
    report_sheet_svg(
        &title,
        madake_base::terminal_chart::terminal_chart_columns(project.lang),
        &chart.cells(),
        &meta,
    )
}

/// プロジェクト内の全端子台チャートの図面ページ (1端子台=1表、シート順→参照記号順)。
/// 端子台が1つも無ければ空の表を1ページ返す。
pub fn terminal_charts_sheet_svg(project: &Project) -> Vec<String> {
    let ids = madake_base::terminal_chart::terminal_block_ids(project);
    if ids.is_empty() {
        return report_sheet_svg(
            ReportKind::TerminalChart.title_in(project.lang),
            madake_base::terminal_chart::terminal_chart_columns(project.lang),
            &[],
            &ReportMeta::from_project(project),
        );
    }
    let charts = madake_base::terminal_chart::ProjectCharts::new(project);
    ids.into_iter()
        .filter_map(|id| charts.chart(id))
        .flat_map(|chart| chart_sheet(project, &chart))
        .collect()
}

/// 盤内部品配置表のCSV (M4仕様 §8)。見出しは [`madake_base::panel::PANEL_PLACEMENT_COLUMNS`]。
/// 盤レイアウトシートのフットプリント1つにつき1行。
pub fn panel_placement_csv(project: &Project) -> String {
    let mut out = madake_base::panel::panel_placement_columns(project.lang).join(",");
    out.push('\n');
    for row in madake_base::panel::panel_placement_rows(project) {
        out.push_str(&madake_base::reports::csv_row(&row));
        out.push('\n');
    }
    out
}

/// 盤内部品配置表の図面ページ。内容はCSV ([`panel_placement_csv`]) と同一。
pub fn panel_placement_sheet_svg(project: &Project) -> Vec<String> {
    let meta = ReportMeta::from_project(project)
        .with_col_ratios(&[12.0, 14.0, 30.0, 10.0, 10.0, 14.0]);
    report_sheet_svg(
        ReportKind::PanelPlacement.title_in(project.lang),
        madake_base::panel::panel_placement_columns(project.lang),
        &madake_base::panel::panel_placement_rows(project),
        &meta,
    )
}

/// 部品表の図面ページ (部品カタログ無し)。
pub fn bom_sheet_svg(project: &Project) -> Vec<String> {
    bom_sheet_svg_with(project, &BomCatalog::new())
}

/// 部品表の図面ページ。内容はCSV ([`madake_base::reports::bom_csv_with`]) と同一。
pub fn bom_sheet_svg_with(project: &Project, catalog: &BomCatalog) -> Vec<String> {
    let meta = ReportMeta::from_project(project).with_col_ratios(&[
        6.0, 15.0, 15.0, 17.0, 6.0, 10.0, 14.0, 7.0, 5.0, 8.0, 17.0,
    ]);
    report_sheet_svg(
        ReportKind::Bom.title_in(project.lang),
        madake_base::reports::bom_columns(project.lang),
        &madake_base::reports::bom_rows_with(project, catalog),
        &meta,
    )
}

/// ケーブル一覧の図面ページ。内容はCSV ([`madake_base::cable::cable_list_csv`]) と同一。
pub fn cable_list_sheet_svg(project: &Project) -> Vec<String> {
    let meta = ReportMeta::from_project(project)
        .with_col_ratios(&[8.0, 14.0, 6.0, 7.0, 7.0, 14.0, 14.0, 6.0, 6.0, 9.0, 9.0]);
    report_sheet_svg(
        ReportKind::CableList.title_in(project.lang),
        madake_base::cable::cable_list_columns(project.lang),
        &madake_base::cable::cable_list_rows(project),
        &meta,
    )
}

/// クロスリファレンス表 (ネット所在一覧) の図面ページ。
pub fn xref_table_sheet_svg(project: &Project) -> Vec<String> {
    let meta =
        ReportMeta::from_project(project).with_col_ratios(&[16.0, 10.0, 40.0, 10.0, 16.0]);
    report_sheet_svg(
        ReportKind::Xref.title_in(project.lang),
        madake_base::xref::xref_table_columns(project.lang),
        &madake_base::xref::xref_table_rows(project),
        &meta,
    )
}

/// PLC I/Oレポート (モジュール・アドレス・信号名・接続先・線番・コメント) の図面ページ。
pub fn plc_io_sheet_svg(project: &Project) -> Vec<String> {
    let meta =
        ReportMeta::from_project(project).with_col_ratios(&[12.0, 12.0, 26.0, 20.0, 8.0, 22.0]);
    report_sheet_svg(
        ReportKind::PlcIo.title_in(project.lang),
        madake_base::plc::plc_io_project_columns(project.lang),
        &madake_base::plc::plc_io_rows(project),
        &meta,
    )
}

/// PLC I/O割付表の対象モジュールの参照記号。`entity_id`はモジュールのシンボル。
/// 省略できるのは、割付表と図面を合わせてモジュールが1つだけのとき。
fn plc_module_ref(project: &Project, entity_id: Option<EntityId>) -> Result<String, ReportError> {
    let placed = madake_base::plc::plc_modules(project);
    let found = match entity_id {
        Some(id) => placed.into_iter().find(|m| m.entity_id == id).map(|m| m.reference),
        None => {
            let mut refs = madake_base::plc::assigned_module_refs(project);
            refs.extend(placed.into_iter().map(|m| m.reference));
            refs.sort();
            refs.dedup();
            (refs.len() == 1).then(|| refs.remove(0))
        }
    };
    found.ok_or(ReportError::PlcModuleNotFound)
}

/// PLC I/O割付表 (モジュール1つぶん) の図面ページ。
fn plc_assignments_sheet_svg(project: &Project, module_ref: &str) -> Vec<String> {
    let meta = ReportMeta::from_project(project).with_col_ratios(&[18.0, 38.0, 44.0]);
    let rows: Vec<Vec<String>> = project
        .plc_assignments
        .iter()
        .filter(|a| a.module_ref == module_ref)
        .map(|a| vec![a.address.clone(), a.signal_name.clone(), a.comment.clone()])
        .collect();
    report_sheet_svg(
        &format!("{} {module_ref}", ReportKind::PlcAssignments.title_in(project.lang)),
        madake_base::plc::plc_assignment_columns(project.lang),
        &rows,
        &meta,
    )
}

/// 全シートのうち最も新しい改訂 (日付が最大。同日ならシート順で後のもの)。改訂が無ければNone。
/// 配置比較用の複製シートは見ない。
pub fn latest_revision(project: &Project) -> Option<(String, &madake_base::model::Revision)> {
    project
        .real_sheets_numbered()
        .flat_map(|(i, s)| s.revisions.iter().enumerate().map(move |(j, r)| (i, j, s, r)))
        .max_by(|a, b| (&a.3.date, a.0, a.1).cmp(&(&b.3.date, b.0, b.1)))
        .map(|(_, _, s, r)| (s.name.clone(), r))
}

/// PDF一括出力の表紙 (1ページ)。プロジェクト名・シート一覧・最新改訂を載せる。
/// シート一覧が1ページに収まらない場合、末尾の行に残り枚数を記す。
pub fn cover_sheet_svg(project: &Project) -> String {
    let (pw, _) = REPORT_PAPER.dimensions_mm();
    let width = pw - 2.0 * FRAME_MARGIN;
    let mut out = page_open("");
    // プロジェクト名 (大きく) と最新改訂
    let name_y = FRAME_MARGIN + COVER_NAME_FONT * 2.0;
    text_el(
        &mut out,
        FRAME_MARGIN + CELL_PAD,
        name_y,
        COVER_NAME_FONT,
        "#000",
        "start",
        &fit_text(&project.name, width - CELL_PAD * 2.0, COVER_NAME_FONT),
    );
    let rev_line = match latest_revision(project) {
        Some((sheet_name, r)) => format!(
            "{}: {} {} {} ({} / {})",
            project.lang.pick("最新改訂", "Latest revision"),
            r.mark, r.date, r.description, r.by, sheet_name
        ),
        None => project.lang.pick("最新改訂: なし", "Latest revision: none").to_string(),
    };
    let rev_y = name_y + COVER_NOTE_FONT * 2.0;
    text_el(
        &mut out,
        FRAME_MARGIN + CELL_PAD,
        rev_y,
        COVER_NOTE_FONT,
        "#000",
        "start",
        &fit_text(&rev_line, width - CELL_PAD * 2.0, COVER_NOTE_FONT),
    );
    // シート一覧
    let list_top = rev_y + COVER_NOTE_FONT * 2.0;
    text_el(
        &mut out,
        FRAME_MARGIN + CELL_PAD,
        list_top,
        COVER_NOTE_FONT,
        "#000",
        "start",
        project.lang.pick("図面一覧", "Drawing list"),
    );
    // 複製シートは載せない。番号はプロジェクトの並びのまま (図面上の住所と一致させる)
    let mut rows: Vec<Vec<String>> = project
        .real_sheets_numbered()
        .map(|(no, s)| {
            vec![
                no.to_string(),
                s.name.clone(),
                s.title_block.drawing_no.clone(),
                s.title_block.title.clone(),
                madake_base::svg::effective_rev(s),
            ]
        })
        .collect();
    // 表紙は1ページ。溢れる分は最終行にまとめて残数を記す
    let table_top = list_top + COVER_NOTE_FONT;
    let cap = (((body_bottom() - table_top - TABLE_HEADER_H) / TABLE_ROW_H).floor() as usize).max(1);
    if rows.len() > cap {
        let rest = rows.len() - cap + 1;
        rows.truncate(cap - 1);
        rows.push(vec![String::new(), match project.lang {
            Lang::Ja => format!("… 他 {rest} 枚"),
            Lang::En => format!("… {rest} more"),
        }, String::new(), String::new(), String::new()]);
    }
    draw_table(
        &mut out,
        FRAME_MARGIN,
        table_top,
        width,
        match project.lang {
            Lang::Ja => &COVER_SHEET_COLUMNS,
            Lang::En => &COVER_SHEET_COLUMNS_EN,
        },
        &rows,
        &[6.0, 30.0, 24.0, 32.0, 8.0],
        project.lang,
    );
    report_title_block(
        &mut out,
        project.lang.pick("表紙", "Cover"),
        &ReportMeta::from_project(project),
        1,
        1,
    );
    out.push_str("</svg>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use madake_base::command::{Command, Engine};
    use madake_base::geometry::Point;
    use madake_base::model::*;
    use uuid::Uuid;

    /// The chart, its drawing page and the connection diagram of one strip show a terminal on another sheet that is joined only by a label.
    /// 端子台1台の端子台チャート (CSVと図面) と端子接続図は、別のシートとラベルだけでつながる相手の端子を出す。
    #[test]
    fn one_strip_reports_follow_labels_to_other_sheets() {
        let mut project = Project::new("t");
        project.sheets.push(Sheet::new("2", PaperSize::A3, Orientation::Landscape));
        let place = |symbol_id: &str, reference: &str, x: f64| {
            Entity::Symbol(SymbolInstance {
                device: None,
                function: None,
                id: Uuid::new_v4(),
                symbol_id: symbol_id.into(),
                at: Point::new(x, 50.0),
                rotation: 0,
                mirror: false,
                reference: reference.into(),
                value: String::new(),
                attrs: Default::default(),
            })
        };
        let tb = place("terminal_block_1p", "TB1", 100.0);
        let tb_id = tb.id();
        let label = |x: f64| {
            Entity::NetLabel(NetLabel { id: Uuid::new_v4(), at: Point::new(x, 50.0), name: "IN1".into(), rotation: 0, attrs: Default::default() })
        };
        let Entity::Symbol(s) = &tb else { unreachable!() };
        let def = madake_base::symbol::resolve_symbol("terminal_block_1p").unwrap();
        let left = madake_base::netlist::pin_positions(s, &def).into_iter().map(|p| p.1.x).fold(f64::MAX, f64::min);
        for (sheet, e) in [(0, tb), (0, label(left)), (1, place("resistor", "R9", 60.0)), (1, label(67.5))] {
            project.sheets[sheet].entities.insert(e.id(), e);
        }
        let csv = report_csv(&project, ReportKind::TerminalChart, Some(tb_id)).unwrap();
        assert!(csv.contains("R9:2"), "{csv}");
        assert!(terminal_chart_sheet_svg(&project, tb_id).unwrap().concat().contains("R9:2"));
        assert!(crate::terminal_diagram::terminal_diagram_svg(&project, tb_id).concat().contains("R9:2"));
    }

    fn meta() -> ReportMeta {
        ReportMeta {
            project_name: "デモ盤".into(),
            date: "2026-08-22".into(),
            col_ratios: Vec::new(),
            lang: Default::default(),
        }
    }

    fn rows(n: usize) -> Vec<Vec<String>> {
        (0..n)
            .map(|i| vec![format!("R{i}"), format!("V{i}")])
            .collect()
    }

    /// 描画テキスト(`>…<`)を順番に取り出す。
    fn texts(svg: &str) -> Vec<String> {
        svg.split("<text")
            .skip(1)
            .filter_map(|s| {
                let body = s.split_once('>')?.1;
                Some(body.split_once("</text>")?.0.to_string())
            })
            .collect()
    }

    /// A report page is an A4 landscape sheet with the JIS frame, the report title and a title block carrying project name, date and page number.
    /// 帳票ページはA4横で、JIS図枠・帳票名・プロジェクト名/日付/ページ番号入りの表題欄を持つ。
    #[test]
    fn report_page_has_frame_title_and_title_block() {
        let pages = report_sheet_svg("電線リスト", &["A", "B"], &rows(3), &meta());
        assert_eq!(pages.len(), 1);
        let svg = &pages[0];
        assert!(svg.contains("width=\"297mm\" height=\"210mm\""), "{svg}");
        assert!(svg.contains("viewBox=\"0 0 297 210\""), "{svg}");
        // 図枠 (用紙端から10mm)
        assert!(
            svg.contains("<rect x=\"10\" y=\"10\" width=\"277\" height=\"190\""),
            "{svg}"
        );
        let t = texts(svg);
        assert!(t.contains(&"電線リスト".to_string()), "{t:?}");
        assert!(t.contains(&"デモ盤".to_string()), "{t:?}");
        assert!(
            t.iter().any(|s| s.contains("2026-08-22") && s.contains("1/1")),
            "{t:?}"
        );
    }

    /// Every column header and every cell of the data rows is drawn on the page.
    /// 列見出しと全データ行のセルがページに描かれる。
    #[test]
    fn report_page_draws_headers_and_all_cells() {
        let pages = report_sheet_svg("t", &["端子", "線番"], &rows(3), &meta());
        let t = texts(&pages[0]);
        for expected in ["端子", "線番", "R0", "V0", "R2", "V2"] {
            assert!(t.contains(&expected.to_string()), "{expected} が無い: {t:?}");
        }
    }

    /// A table with no rows still produces exactly one page showing the column headers.
    /// 行が0件でも列見出しだけのページを1枚出す。
    #[test]
    fn report_page_with_no_rows_still_shows_headers() {
        let pages = report_sheet_svg("t", &["端子", "線番"], &[], &meta());
        assert_eq!(pages.len(), 1);
        let t = texts(&pages[0]);
        assert!(t.contains(&"端子".to_string()), "{t:?}");
    }

    /// Rows that do not fit on one page continue on further pages, each repeating the column headers and numbering pages n/N.
    /// 1ページに収まらない行は次ページへ続き、各ページに列見出しを再掲してページ番号 n/N を振る。
    #[test]
    fn report_pages_split_and_repeat_headers() {
        let per = rows_per_page();
        let data = rows(per + 3);
        let pages = report_sheet_svg("t", &["A", "B"], &data, &meta());
        assert_eq!(pages.len(), 2, "{}行 / 1ページ{per}行", data.len());
        for (i, page) in pages.iter().enumerate() {
            let t = texts(page);
            assert!(t.contains(&"A".to_string()), "ページ{}に見出し", i + 1);
            assert!(
                t.iter().any(|s| s.contains(&format!("{}/2", i + 1))),
                "ページ番号 {}/2: {t:?}",
                i + 1
            );
        }
        // 全行がどこかのページに1回だけ出る
        let all: Vec<String> = pages.iter().flat_map(|p| texts(p)).collect();
        for i in 0..data.len() {
            assert_eq!(
                all.iter().filter(|s| *s == &format!("R{i}")).count(),
                1,
                "R{i}"
            );
        }
    }

    /// A cell longer than its column is cut off and ends with an ellipsis, so text never overruns the column.
    /// 列幅より長いセルは途中で切られ末尾が省略記号になる(文字が列からはみ出さない)。
    #[test]
    fn report_page_truncates_cells_wider_than_the_column() {
        let long = "あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめも";
        // 1列目を全体の1/10 (約27.7mm) に絞ると、この長さは収まらない
        let m = meta().with_col_ratios(&[1.0, 9.0]);
        let pages = report_sheet_svg("t", &["A", "B"], &[vec![long.into(), "x".into()]], &m);
        let t = texts(&pages[0]);
        assert!(!t.contains(&long.to_string()), "全文が出ている: {t:?}");
        let cell = t.iter().find(|s| s.starts_with("あいうえお")).expect("省略セル");
        assert!(cell.ends_with('…'), "{cell}");
        assert!(cell.chars().count() < long.chars().count(), "{cell}");
    }

    /// Column widths follow the given ratios; without ratios the columns are equal in width.
    /// 列幅は指定した相対比に従い、指定が無ければ等分になる。
    #[test]
    fn report_page_column_widths_follow_ratios() {
        // 等分: 2列なら区切り線は表の中央 (10 + 277/2 = 148.5)
        let equal = report_sheet_svg("t", &["A", "B"], &rows(1), &meta());
        assert!(equal[0].contains("x1=\"148.500\""), "{}", equal[0]);
        // 3:1 なら区切りは 10 + 277*0.75 = 217.75
        let m = meta().with_col_ratios(&[3.0, 1.0]);
        let ratio = report_sheet_svg("t", &["A", "B"], &rows(1), &m);
        assert!(ratio[0].contains("x1=\"217.750\""), "{}", ratio[0]);
    }

    /// Special XML characters in the data are escaped so the page stays valid SVG.
    /// データ中のXML特殊文字はエスケープされ、ページは正しいSVGのままになる。
    #[test]
    fn report_page_escapes_xml_special_characters() {
        let pages = report_sheet_svg("t", &["A"], &[vec!["<K1 & \"R\">".into()]], &meta());
        assert!(pages[0].contains("&lt;K1 &amp;"), "{}", pages[0]);
    }

    /// 4極端子台TB1 (100,50) の端子1の内部側に抵抗R1を繋いだ1シートのプロジェクト。
    /// 全編集はCommandエンジン経由で組み立てる。
    fn tb_project() -> (Project, EntityId) {
        let mut engine = Engine::new(Project::new("端子台デモ"));
        let sheet_id = engine.project().sheets[0].id;
        let tb = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "terminal_block_4p".into(),
            at: Point::new(100.0, 50.0),
            rotation: 0,
            mirror: false,
            reference: "TB1".into(),
            value: "端子台 BN4P".into(),
            attrs: Default::default(),
        });
        let tb_id = tb.id();
        let r1 = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "resistor".into(),
            at: Point::new(85.0, 42.5),
            rotation: 0,
            mirror: false,
            reference: "R1".into(),
            value: "10kΩ".into(),
            attrs: Default::default(),
        });
        let wire = Entity::Wire(Wire {
            id: Uuid::new_v4(),
            points: vec![Point::new(92.5, 42.5), Point::new(97.5, 42.5)],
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
        for entity in [tb, r1, wire] {
            engine
                .execute(Command::AddEntity { sheet_id, entity })
                .expect("追加");
        }
        engine
            .execute(Command::RenumberWires {
                sheet_id: None,
                mode: madake_base::wire_no::RenumberMode::Append,
                start: 1,
                fixed: Vec::new(),
                wires: Vec::new(),
            })
            .expect("線番");
        (engine.project().clone(), tb_id)
    }

    /// The terminal chart sheet carries the reference designator in its title and one table row per terminal, matching the chart data.
    /// 端子台チャートのシートは帳票名に参照記号を含み、チャートのデータと同じ行を端子ごとに並べる。
    #[test]
    fn terminal_chart_sheet_matches_chart_rows() {
        let (project, tb) = tb_project();
        let pages = terminal_chart_sheet_svg(&project, tb).expect("端子台");
        let t = texts(&pages[0]);
        assert!(
            t.iter().any(|s| s.contains("端子台チャート") && s.contains("TB1")),
            "{t:?}"
        );
        for head in madake_base::terminal_chart::TERMINAL_CHART_COLUMNS {
            assert!(t.contains(&head.to_string()), "{head}: {t:?}");
        }
        let chart = madake_base::terminal_chart::terminal_chart(&project.sheets[0], tb).expect("チャート");
        assert_eq!(chart.rows.len(), 4);
        for cell in chart.cells().iter().flatten().filter(|c| !c.is_empty()) {
            assert!(t.contains(cell), "{cell}: {t:?}");
        }
    }

    /// The framed terminal chart sheet draws its rows in the chart's own row order, so changing `row_order` really moves the rows down the drawing sheet instead of only relabelling them.
    /// 図枠付きの端子台チャートシートは、チャートと同じ行順でセルを描く。`row_order`を変えると図面シート上の行の位置そのものが動く (見出しだけ変わるのではない)。
    #[test]
    fn the_terminal_chart_sheet_draws_the_rows_in_the_chart_row_order() {
        // 12極なら英数順("1","10",…)が数値順と、ジャンパ順(2・3が先頭)が両方と食い違う
        let tb12 = |order: &str| {
            let mut project = Project::new("並べ替え");
            let mut attrs: std::collections::BTreeMap<String, String> = Default::default();
            attrs.insert("jumpers".into(), "2-3".into());
            attrs.insert("row_order".into(), order.into());
            let tb = Entity::Symbol(SymbolInstance {
                device: None,
                function: None,
                id: Uuid::new_v4(),
                symbol_id: "terminal_block_12p".into(),
                at: Point::new(150.0, 100.0),
                rotation: 0,
                mirror: false,
                reference: "TB1".into(),
                value: String::new(),
                attrs,
            });
            let tb_id = tb.id();
            project.sheets[0].entities.insert(tb_id, tb);
            (project, tb_id)
        };
        // 見出し行の直後から、空でないセルが行→列の順に並ぶ
        let cell_texts = |svg: &str| -> Vec<String> {
            let all = texts(svg);
            let head = all.iter().position(|s| s == "端子").expect("見出し行");
            all[head + madake_base::terminal_chart::TERMINAL_CHART_COLUMNS.len()..].to_vec()
        };
        let terminal_column = |svg: &str, chart: &madake_base::terminal_chart::TerminalChart| -> Vec<String> {
            let known: Vec<&str> = chart.rows.iter().map(|r| r.terminal.as_str()).collect();
            cell_texts(svg)
                .into_iter()
                .filter(|s| known.contains(&s.as_str()))
                .collect()
        };

        for (order, expected) in [
            ("alnum", ["1", "10", "11", "12", "2", "3", "4", "5", "6", "7", "8", "9"]),
            ("jumper", ["2", "3", "1", "4", "5", "6", "7", "8", "9", "10", "11", "12"]),
        ] {
            let (project, tb) = tb12(order);
            let chart = madake_base::terminal_chart::terminal_chart(&project.sheets[0], tb).expect("チャート");
            let pages = terminal_chart_sheet_svg(&project, tb).expect("端子台");
            assert_eq!(pages.len(), 1, "{order}: 12行は1ページ");
            // 端子列の並びが並べ替え順そのもの (contains ではなく位置で確かめる)
            assert_eq!(terminal_column(&pages[0], &chart), expected, "{order}: 端子列の並び");
            // 全セルも行→列の順でチャートと一致する (行が丸ごと動いている)
            let want: Vec<String> = chart
                .cells()
                .iter()
                .flatten()
                .filter(|c| !c.is_empty())
                .cloned()
                .collect();
            assert_eq!(cell_texts(&pages[0])[..want.len()], want[..], "{order}: 全セルの並び");
        }
    }

    /// Asking for a terminal chart sheet of something that is not a terminal block yields no page at all.
    /// 端子台でないエンティティのチャートシートは1ページも出ない。
    #[test]
    fn terminal_chart_sheet_is_none_for_other_entities() {
        let (project, _) = tb_project();
        assert!(terminal_chart_sheet_svg(&project, Uuid::new_v4()).is_none());
    }

    /// The From-To wire list sheet uses the same columns and rows as the CSV report.
    /// From-To電線リストのシートはCSV帳票と同じ列・同じ行を使う。
    #[test]
    fn wire_list_sheet_matches_report_rows() {
        let (project, _) = tb_project();
        let pages = wire_list_sheet_svg(&project);
        let t = texts(&pages[0]);
        for head in madake_base::reports::WIRE_LIST_COLUMNS {
            assert!(t.contains(&head.to_string()), "{head}: {t:?}");
        }
        let data = madake_base::reports::wire_list_rows(&project);
        assert_eq!(data.len(), 1);
        assert!(t.contains(&"TB1:1".to_string()), "{t:?}");
    }

    /// The BOM sheet lists every part group with its reference designators and quantity.
    /// 部品表のシートは部品グループごとに参照記号と数量を並べる。
    #[test]
    fn bom_sheet_lists_parts_with_quantity() {
        let (project, _) = tb_project();
        let t = texts(&bom_sheet_svg(&project)[0]);
        assert!(t.contains(&"参照記号".to_string()), "{t:?}");
        assert!(t.contains(&"TB1".to_string()), "{t:?}");
        assert!(t.contains(&"端子台 BN4P".to_string()), "{t:?}");
        let name = madake_base::symbol::resolve_symbol("terminal_block_4p").unwrap().name_ja;
        assert!(t.contains(&name), "{t:?}");
    }

    /// Exporting the BOM with a parts catalog fills the catalog columns in both the CSV and the PDF, and the CSV row count includes the total row.
    /// 部品カタログを渡して部品表を書き出すと、CSVでもPDFでもカタログ由来の欄が埋まり、CSVの件数には合計行も含まれる。
    #[test]
    fn exporting_the_bom_with_a_catalog_fills_the_catalog_columns() {
        let (project, _) = tb_project();
        let catalog: BomCatalog = [(
            "端子台 BN4P".to_string(),
            madake_base::reports::CatalogEntry {
                maker: "MakerT".into(),
                name: "Terminal block".into(),
                unit_price: Some(300.0),
                currency: "JPY".into(),
                purchase_url: String::new(),
            },
        )]
        .into();
        let (csv, count) =
            report_bytes_with(&project, ReportKind::Bom, ReportFormat::Csv, None, &catalog).unwrap();
        let csv = String::from_utf8(csv).unwrap();
        assert!(csv.contains("MakerT,Terminal block,300,JPY,300,"), "{csv}");
        let (plain, plain_count) = report_bytes(&project, ReportKind::Bom, ReportFormat::Csv, None).unwrap();
        assert_eq!(count, plain_count + 1, "合計行のぶん1行多い");
        assert!(!String::from_utf8(plain).unwrap().contains("MakerT"));
        let t = texts(&ReportKind::Bom.pages_with(&project, &catalog)[0]);
        assert!(t.contains(&"MakerT".to_string()), "{t:?}");
        assert!(t.contains(&madake_base::reports::BOM_TOTAL.to_string()), "{t:?}");
    }

    /// The cross-reference sheet lists each net with the pins it connects and the sheet it appears on.
    /// クロスリファレンス表のシートはネットごとに接続先ピンと現れるシートを並べる。
    #[test]
    fn xref_table_sheet_lists_nets_and_pins() {
        let (project, _) = tb_project();
        let t = texts(&xref_table_sheet_svg(&project)[0]);
        for head in madake_base::xref::XREF_TABLE_COLUMNS {
            assert!(t.contains(&head.to_string()), "{head}: {t:?}");
        }
        assert!(t.iter().any(|s| s.contains("TB1:1")), "{t:?}");
    }

    /// The cover page shows the project name, every sheet with its drawing number, and the newest revision of the whole project.
    /// 表紙にはプロジェクト名・全シートと図番・プロジェクト全体で最新の改訂が出る。
    #[test]
    fn cover_page_shows_project_sheets_and_latest_revision() {
        let mut project = Project::new("受電盤 制御図");
        project.sheets[0].title_block.drawing_no = "MDK-001".into();
        project.sheets[0].title_block.title = "動力系統図".into();
        project.sheets[0].revisions = vec![Revision {
            mark: "A".into(),
            date: "2026-01-05".into(),
            description: "初版".into(),
            by: "山田".into(),
            ..Default::default()
        }];
        let mut s2 = Sheet::new("2 現場配線", PaperSize::A3, Orientation::Landscape);
        s2.title_block.drawing_no = "MDK-002".into();
        s2.revisions = vec![Revision {
            mark: "B".into(),
            date: "2026-03-10".into(),
            description: "端子台追加".into(),
            by: "佐藤".into(),
            ..Default::default()
        }];
        project.sheets.push(s2);
        let t = texts(&cover_sheet_svg(&project));
        assert!(t.contains(&"受電盤 制御図".to_string()), "{t:?}");
        assert!(t.contains(&"図面一覧".to_string()), "{t:?}");
        assert!(t.contains(&"MDK-001".to_string()), "{t:?}");
        assert!(t.contains(&"MDK-002".to_string()), "{t:?}");
        assert!(t.contains(&"2 現場配線".to_string()), "{t:?}");
        // 最新 = 日付が最大の改訂 (B)
        let rev = t.iter().find(|s| s.starts_with("最新改訂")).expect("改訂行");
        assert!(rev.contains('B') && rev.contains("2026-03-10"), "{rev}");
    }

    /// A project without any revision says so on the cover instead of leaving the line blank.
    /// 改訂が1件も無いプロジェクトの表紙は空欄ではなく「なし」と記す。
    #[test]
    fn cover_page_states_when_there_is_no_revision() {
        let project = Project::new("無改訂");
        let t = texts(&cover_sheet_svg(&project));
        assert!(t.contains(&"最新改訂: なし".to_string()), "{t:?}");
    }

    /// Exporting a report as CSV returns the same table the drawing sheet shows, and reports how many body rows it wrote.
    /// 帳票をCSVで書き出すと図面シートと同じ表が返り、書き出した本文の行数も分かる。
    #[test]
    fn a_csv_export_returns_the_table_and_its_row_count() {
        let (project, tb) = tb_project();
        let (bytes, rows) =
            report_bytes(&project, ReportKind::TerminalChart, ReportFormat::Csv, Some(tb))
                .expect("CSV");
        let csv = String::from_utf8(bytes).expect("UTF-8").replacen('\u{feff}', "", 1);
        assert!(csv.starts_with("端子,Lv,内部側,線番,電線,外部側,ジャンパ\n"), "{csv}");
        assert_eq!(rows, 4, "4極なので本文は4行");
    }

    /// Asking for the terminal chart of the whole project puts the reference designator of each terminal block in the first column.
    /// 対象を絞らずに端子台チャートを出すと、どの端子台の行かが分かるよう先頭列に参照記号が入る。
    #[test]
    fn a_project_wide_terminal_chart_names_the_terminal_block_in_each_row() {
        let (project, _) = tb_project();
        let (bytes, rows) =
            report_bytes(&project, ReportKind::TerminalChart, ReportFormat::Csv, None)
                .expect("CSV");
        let csv = String::from_utf8(bytes).expect("UTF-8").replacen('\u{feff}', "", 1);
        assert!(csv.starts_with("端子台,端子,Lv,内部側,"), "{csv}");
        assert!(csv.lines().nth(1).expect("1行目").starts_with("TB1,1,,"), "{csv}");
        assert_eq!(rows, 4);
    }

    /// Exporting a report as PDF binds the framed drawing pages into one PDF file and reports the page count.
    /// 帳票をPDFで書き出すと図枠付きの図面ページが1つのPDFにまとまり、ページ数が分かる。
    #[test]
    fn a_pdf_export_binds_the_framed_pages_into_one_file() {
        let (project, tb) = tb_project();
        let (bytes, pages) =
            report_bytes(&project, ReportKind::TerminalDiagram, ReportFormat::Pdf, Some(tb))
                .expect("PDF");
        assert!(bytes.starts_with(b"%PDF-"), "PDFのシグネチャ");
        assert_eq!(pages, 1, "4極の端子接続図は1ページ");
    }

    /// The terminal connection diagram is a drawing, so it cannot be exported as CSV and says so.
    /// 端子接続図は図面なのでCSVでは出せず、その旨を返す。
    #[test]
    fn the_terminal_connection_diagram_has_no_csv_form() {
        let (project, tb) = tb_project();
        let err = report_bytes(&project, ReportKind::TerminalDiagram, ReportFormat::Csv, Some(tb))
            .expect_err("CSVは無い");
        assert_eq!(
            err,
            ReportError::UnsupportedFormat(ReportKind::TerminalDiagram, ReportFormat::Csv)
        );
    }

    /// Pointing a terminal report at something that is not a terminal block fails instead of writing an empty file.
    /// 端子台ではないものを対象にすると、空のファイルを書かずにエラーになる。
    #[test]
    fn a_terminal_report_of_an_unknown_block_fails() {
        let (project, _) = tb_project();
        for format in [ReportFormat::Csv, ReportFormat::Pdf] {
            let err = report_bytes(
                &project,
                ReportKind::TerminalChart,
                format,
                Some(Uuid::new_v4()),
            )
            .expect_err("端子台が無い");
            assert_eq!(err, ReportError::TerminalBlockNotFound);
        }
    }

    /// Every other report ignores the terminal selection and always covers the whole project.
    /// 端子台以外の帳票は端子台の指定を無視し、常にプロジェクト全体を対象にする。
    #[test]
    fn other_reports_always_cover_the_whole_project() {
        let (project, tb) = tb_project();
        for kind in [ReportKind::WireList, ReportKind::Bom, ReportKind::Xref] {
            let (with_tb, _) =
                report_bytes(&project, kind, ReportFormat::Csv, Some(tb)).expect("CSV");
            let (whole, _) = report_bytes(&project, kind, ReportFormat::Csv, None).expect("CSV");
            assert_eq!(with_tb, whole, "{kind:?}");
        }
    }

    /// The cross-reference CSV carries the same column headings as its drawing sheet.
    /// クロスリファレンス表のCSVの見出しは、図面シート版の列見出しと同じ。
    #[test]
    fn the_cross_reference_csv_has_the_same_columns_as_its_sheet() {
        let (project, _) = tb_project();
        let (bytes, _) = report_bytes(&project, ReportKind::Xref, ReportFormat::Csv, None)
            .expect("CSV");
        let csv = String::from_utf8(bytes).expect("UTF-8").replacen('\u{feff}', "", 1);
        assert_eq!(
            csv.lines().next().expect("見出し"),
            madake_base::xref::XREF_TABLE_COLUMNS.join(",")
        );
    }

    /// The PLC I/O report is available as CSV and as a framed drawing sheet, with one row per assigned I/O point.
    /// PLC I/Oレポートは割付済みの点ごとに1行で、CSVでも図枠付きの図面シートでも出せる。
    #[test]
    fn the_plc_io_report_has_one_row_per_assigned_point() {
        let mut project = Project::new("t");
        project.plc_assignments = vec![madake_base::model::PlcAssignment {
            device: None,
            id: Uuid::new_v4(),
            module_ref: "PLC1".into(),
            address: "X0".into(),
            signal_name: "起動押釦".into(),
            comment: "PB1".into(),
        }];
        let (bytes, rows) = report_bytes(&project, ReportKind::PlcIo, ReportFormat::Csv, None)
            .expect("CSV");
        let csv = String::from_utf8(bytes).expect("UTF-8").replacen('\u{feff}', "", 1);
        assert_eq!(
            csv.lines().next().expect("見出し"),
            madake_base::plc::PLC_IO_PROJECT_COLUMNS.join(",")
        );
        assert_eq!(rows, 1);
        assert!(csv.contains("PLC1,X0,起動押釦"), "{csv}");
        let pages = report_pages(&project, ReportKind::PlcIo, None).expect("図面ページ");
        assert_eq!(pages.len(), 1);
        let t = texts(&pages[0]);
        assert!(t.contains(&"起動押釦".to_string()), "{t:?}");
        assert!(t.iter().any(|s| s.contains("PLC I/O")), "帳票名: {t:?}");
    }

    /// Report kinds are serialized with the same kebab-case names the CLI and Link API use.
    /// 帳票の種類はCLI・Link APIと同じケバブケース表記でJSONへ入る。
    #[test]
    fn report_kind_json_names_match_cli_spelling() {
        let json = serde_json::to_string(&ReportKind::WireList).expect("JSON");
        assert_eq!(json, "\"wire-list\"");
        assert_eq!(
            serde_json::from_str::<ReportKind>("\"terminal-chart\"").expect("JSON"),
            ReportKind::TerminalChart
        );
        assert_eq!(
            serde_json::to_string(&ReportKind::PanelPlacement).expect("JSON"),
            "\"panel-placement\""
        );
    }

    /// 盤シート1枚 (レール1本+採番済みのフットプリント1つ) だけのプロジェクト。
    fn placement_project() -> Project {
        let mut project = Project::new("盤テスト");
        let mut panel = Sheet::new_kind(
            "盤",
            PaperSize::A3,
            Orientation::Landscape,
            SheetKind::Panel,
        );
        for e in [
            Entity::DinRail(DinRail {
                id: Uuid::new_v4(),
                y: 120.0,
                x1: 50.0,
                x2: 400.0,
            }),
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
        project
    }

    /// The panel placement table can be written as CSV, one row per footprint with its item number, position and rail.
    /// 盤内部品配置表はCSVで出せる。フットプリント1つにつき1行で、アイテム番号・位置・レールが並ぶ。
    #[test]
    fn the_panel_placement_table_is_available_as_csv() {
        let project = placement_project();
        let (bytes, rows) =
            report_bytes(&project, ReportKind::PanelPlacement, ReportFormat::Csv, None)
                .expect("CSV");
        let csv = String::from_utf8(bytes).expect("UTF-8").replacen('\u{feff}', "", 1);
        assert_eq!(
            csv.lines().next().expect("見出し"),
            madake_base::panel::PANEL_PLACEMENT_COLUMNS.join(",")
        );
        assert_eq!(rows, 1);
        assert!(csv.contains("1,K1,MDK-RLY-24V,100,100,レール1"), "{csv}");
    }

    /// The panel placement table also comes as a framed A4 drawing sheet, so it can be bound with the drawings.
    /// 盤内部品配置表は図枠付きのA4図面ページとしても出せるので、図面と一緒に綴じられる。
    #[test]
    fn the_panel_placement_table_is_available_as_a_drawing_sheet() {
        let pages = report_pages(&placement_project(), ReportKind::PanelPlacement, None)
            .expect("図面ページ");
        assert_eq!(pages.len(), 1);
        let t = texts(&pages[0]);
        assert!(t.iter().any(|s| s.contains("盤内部品配置表")), "帳票名: {t:?}");
        assert!(t.contains(&"K1".to_string()), "{t:?}");
        assert!(t.contains(&"レール1".to_string()), "{t:?}");
    }

    /// A project with no panel sheet still produces the placement table, with the column headings and no rows.
    /// 盤シートが1枚も無いプロジェクトでも配置表は出る(列見出しだけで本文が空になる)。
    #[test]
    fn the_panel_placement_table_of_a_project_without_panels_is_empty() {
        let project = Project::new("t");
        let (_, rows) = report_bytes(&project, ReportKind::PanelPlacement, ReportFormat::Csv, None)
            .expect("CSV");
        assert_eq!(rows, 0);
        assert_eq!(
            report_pages(&project, ReportKind::PanelPlacement, None)
                .expect("図面ページ")
                .len(),
            1
        );
    }

    /// Every report kind, in the order the PDF book lists them.
    const ALL_KINDS: [ReportKind; 9] = [
        ReportKind::WireList,
        ReportKind::TerminalChart,
        ReportKind::TerminalDiagram,
        ReportKind::Bom,
        ReportKind::Xref,
        ReportKind::PlcIo,
        ReportKind::PanelPlacement,
        ReportKind::CableList,
        ReportKind::PanelWiring,
    ];

    /// 端子台と抵抗のシートに盤シートを足した、どの帳票にも行が出るプロジェクト。
    fn report_rich_project() -> Project {
        let (mut project, _) = tb_project();
        project.sheets.extend(placement_project().sheets.into_iter().filter(|s| s.kind == SheetKind::Panel));
        project
    }

    fn kst32b() -> TextFont {
        TextFont { id: "kst32b".into(), latin: Latin::Half, pen_mm: None, spacing: None, stretch: None, }
    }

    /// With a stroke font every report page, of every kind, is lettered with strokes and keeps no text element.
    /// ストロークフォントを選ぶと、どの種類の帳票ページも文字が線で描かれ、text要素は1つも残らない。
    #[test]
    fn every_report_page_uses_the_stroke_font() {
        let mut project = report_rich_project();
        project.text_font = Some(kst32b());
        for kind in ALL_KINDS {
            let pages = report_pages_with(&project, kind, None, &BomCatalog::new()).expect("帳票");
            assert!(!pages.is_empty(), "{kind:?}");
            for page in &pages {
                let left: Vec<&str> = page.lines().filter(|l| l.contains("<text")).collect();
                assert!(left.is_empty(), "{kind:?}: {left:?}");
                assert!(page.contains("stroke-linejoin=\"round\"/>"), "{kind:?}");
            }
        }
    }

    /// After writing the reports of a project with a stroke font, the reports of a project without one are exactly what they would be on their own.
    /// ストロークフォントのプロジェクトの帳票を書いた後でも、書体の無いプロジェクトの帳票は単独で書いたときと1バイトも変わらない。
    #[test]
    fn the_stroke_font_of_one_project_does_not_leak_into_the_next_reports() {
        let plain = report_rich_project();
        let all = |p: &Project| -> Vec<Vec<String>> {
            ALL_KINDS.iter().map(|k| report_pages_with(p, *k, None, &BomCatalog::new()).expect("帳票")).collect()
        };
        let fresh = all(&plain);
        let mut stroked = plain.clone();
        stroked.text_font = Some(kst32b());
        assert_ne!(all(&stroked), fresh);
        let (bytes, _) = report_bytes_with(&stroked, ReportKind::WireList, ReportFormat::Pdf, None, &BomCatalog::new()).expect("PDF");
        assert!(bytes.starts_with(b"%PDF-"));
        assert_eq!(all(&plain), fresh);
    }

    /// A report saved as CSV starts with the byte order mark, while the CSV text handed to programs does not.
    /// CSVで保存する帳票は先頭にBOMが付き、プログラムに渡すCSVの文字列には付かない。
    #[test]
    fn only_the_saved_csv_has_a_byte_order_mark() {
        let project = Project::new("t");
        let (bytes, rows) = report_bytes(&project, ReportKind::WireList, ReportFormat::Csv, None).expect("CSV");
        assert!(bytes.starts_with(b"\xEF\xBB\xBF"));
        assert_eq!(rows, 0);
        assert!(!report_csv(&project, ReportKind::WireList, None).expect("CSV").starts_with('\u{feff}'));
    }

    /// The cover page lists no layout-comparison copy, and a revision written only on a copy is not shown as the newest one.
    /// 表紙のシート一覧に配置比較用の複製シートは出ず、複製にだけ書いた改訂は最新改訂にならない。
    #[test]
    fn the_cover_page_ignores_layout_comparison_copies() {
        let plain = Project::new("t");
        let mut copied = plain.clone();
        let (mut copy, _) = madake_base::variants::duplicate_sheet(&plain.sheets[0], "案A");
        copy.revisions = vec![Revision { mark: "Z".into(), date: "2099-01-01".into(), ..Default::default() }];
        copied.sheets.push(copy);
        assert_eq!(cover_sheet_svg(&copied), cover_sheet_svg(&plain));
        assert!(latest_revision(&copied).is_none());
    }

    /// The sheet numbers on the cover follow the order in the project, so they match the sheet numbers in drawing addresses even when a copy sits between sheets.
    /// 表紙のシート番号はプロジェクトの並びの番号で、途中に複製シートがあっても図面上の住所のシート番号と一致する。
    #[test]
    fn the_cover_page_keeps_the_project_sheet_numbers() {
        let mut project = Project::new("t");
        let (copy, _) = madake_base::variants::duplicate_sheet(&project.sheets[0], "案A");
        project.sheets.push(copy);
        project.sheets.push(Sheet::new("後ろ", PaperSize::A3, Orientation::Landscape));
        let t = texts(&cover_sheet_svg(&project));
        assert!(t.contains(&"3".to_string()), "{t:?}");
        assert!(!t.contains(&"2".to_string()), "{t:?}");
    }

    /// PLC1とPLC2の割付表と、PLC1のシンボル1つを持つ図面 (戻り値の2つ目はシンボルのid)。
    fn two_assigned_plc_modules() -> (Project, EntityId) {
        let mut project = Project::new("t");
        let id = uuid::Uuid::new_v4();
        let symbol = madake_base::model::SymbolInstance {
            device: None,
            function: None,
            id,
            symbol_id: "plc_di_8p".into(),
            at: madake_base::geometry::Point::new(200.0, 100.0),
            rotation: 0,
            mirror: false,
            reference: "PLC1".into(),
            value: String::new(),
            attrs: Default::default(),
        };
        project.sheets[0]
            .entities
            .insert(id, madake_base::model::Entity::Symbol(symbol));
        project.plc_assignments = [("PLC1", "X0", "+24V"), ("PLC2", "X10", "=A1")]
            .map(|(module_ref, address, signal)| madake_base::model::PlcAssignment {
                device: None,
                id: uuid::Uuid::new_v4(),
                module_ref: module_ref.into(),
                address: address.into(),
                signal_name: signal.into(),
                comment: "a,b".into(),
            })
            .to_vec();
        (project, id)
    }

    /// The assignment table of the chosen PLC module is exported as a CSV file that imports back with the same values.
    /// 選んだPLCモジュールの割付表はCSVファイルに書き出せて、読み込み直すと同じ値になる。
    #[test]
    fn an_exported_assignment_table_imports_back() {
        let (project, id) = two_assigned_plc_modules();
        let (bytes, rows) =
            report_bytes(&project, ReportKind::PlcAssignments, ReportFormat::Csv, Some(id))
                .expect("CSV");
        assert_eq!(rows, 1);
        let back = madake_base::plc::parse_assignments_csv(&String::from_utf8(bytes).unwrap(), "PLC1")
            .expect("読める");
        assert_eq!(back.len(), 1);
        assert_eq!(
            (back[0].address.as_str(), back[0].signal_name.as_str(), back[0].comment.as_str()),
            ("X0", "+24V", "a,b")
        );
    }

    /// With only one PLC module in the project, the assignment table is exported without choosing a module.
    /// PLCモジュールが1つだけなら、モジュールを指定しなくても割付表を書き出せる。
    #[test]
    fn the_only_plc_module_needs_no_choice() {
        let (mut project, _) = two_assigned_plc_modules();
        project.plc_assignments.truncate(1);
        let csv = report_csv(&project, ReportKind::PlcAssignments, None).expect("CSV");
        assert!(csv.contains("X0,+24V"), "{csv}");
    }

    /// With two or more PLC modules, exporting the assignment table without choosing one is refused.
    /// PLCモジュールが2つ以上あるのに指定せず割付表を書き出そうとすると、エラーになる。
    #[test]
    fn several_plc_modules_need_a_choice() {
        let (project, _) = two_assigned_plc_modules();
        let error = report_csv(&project, ReportKind::PlcAssignments, None).unwrap_err();
        assert_eq!(error, ReportError::PlcModuleNotFound);
    }
}

#[cfg(test)]
mod cable_list_tests {
    use super::*;
    use madake_base::cable::test_support::{cable, three_wires};
    use madake_base::cable::{cable_list_rows, CABLE_LIST_COLUMNS};
    use madake_base::command::Command;
    use madake_base::model::CableShield;

    /// The cable list shows each cable with its part, cores, gauge, length, the devices at both ends of its wires, used and spare cores, shield and sheet.
    /// ケーブル一覧は、ケーブルごとに型番・芯数・線径・長さ・配線両端の機器・使用芯/予備芯・シールド・シートを並べる。
    #[test]
    fn the_cable_list_shows_ends_used_and_spare_cores() {
        let (mut engine, sheet_id, _) = three_wires();
        let mut c = cable(4, (50.0, 5.0), (50.0, 35.0));
        c.shield = Some(CableShield { grounded: true, ..Default::default() });
        engine.execute(Command::AddCable { sheet_id, cable: c }).unwrap();
        let rows = cable_list_rows(engine.project());
        assert_eq!(
            rows,
            vec![vec![
                "W1".to_string(),
                "SAMPLE-CBL".into(),
                "4".into(),
                "1.25".into(),
                "12.5".into(),
                "L1, L2, L3".into(),
                "R1, R2, R3".into(),
                "3".into(),
                "1".into(),
                "あり (接地)".into(),
                "Sheet1".into(),
            ]]
        );
        let (csv, count) =
            report_bytes(engine.project(), ReportKind::CableList, ReportFormat::Csv, None).unwrap();
        let csv = String::from_utf8(csv).unwrap().replacen('\u{feff}', "", 1);
        assert!(csv.starts_with(&CABLE_LIST_COLUMNS.join(",")));
        assert_eq!(count, 1);
    }
}

#[cfg(test)]
#[path = "manufacturing_sheet_tests.rs"]
mod manufacturing_sheet_tests;
