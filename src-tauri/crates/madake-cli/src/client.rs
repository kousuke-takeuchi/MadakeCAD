//! Link API クライアント。
//!
//! HTTP呼び出しは [`LinkApi`] トレイト越しに行うため、CLIのロジック
//! (引数解釈・出力整形) は実サーバー無しでテストできる。

use std::fmt;

use serde_json::{json, Value};

use crate::lang::{tr, Lang};

/// Link APIの既定ポート (アプリ内蔵サーバー)。
pub const DEFAULT_PORT: u16 = 9310;

/// `madake export` のエクスポート種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ExportKind {
    /// シート1枚をSVGで出力。
    Svg,
    /// シート1枚をPDFで出力 (印刷品質)。
    Pdf,
    /// シート1枚をDXF (AutoCAD 2000形式) で出力。AutoCAD Electrical / EPLANへの受け渡し用。
    Dxf,
    /// シート1枚をKiCad回路図 (.kicad_sch) で出力。
    Kicad,
    /// 部品表 (帳票)。
    Bom,
    /// From-To電線リスト (帳票)。
    #[value(name = "wire-list", alias = "from-to")]
    WireList,
    /// 端子台チャート (帳票。`--terminal`で1台に絞れる)。
    #[value(name = "terminal-chart")]
    TerminalChart,
    /// 端子接続図 (帳票。グラフィカルなのでPDFのみ。`--terminal`で1台に絞れる)。
    #[value(name = "terminal-diagram")]
    TerminalDiagram,
    /// クロスリファレンス表 (帳票)。
    #[value(name = "xref-table", alias = "xref")]
    XrefTable,
    /// PLC I/Oレポート (帳票)。
    #[value(name = "plc-io", alias = "plc")]
    PlcIo,
    /// 盤内部品配置表 (帳票。アイテム番号・参照記号・型番・位置・レール)。
    #[value(name = "panel-placement", alias = "panel")]
    PanelPlacement,
    /// ケーブル一覧 (帳票。多芯ケーブル単位の型番・芯数・長さ・両端の機器・使用芯/予備芯)。
    #[value(name = "cable-list", alias = "cables")]
    CableList,
    /// 盤内配線図 (帳票。盤に置いた部品ごとの端子の線番・行き先・線色/sq)。
    #[value(name = "panel-wiring")]
    PanelWiring,
    /// 負荷・電圧降下一覧 (帳票。負荷ごとの電流と電圧降下)。
    #[value(name = "load-table")]
    LoadTable,
    /// 保護機器一覧 (帳票。保護機器ごとの定格と判定)。
    #[value(name = "protection-table")]
    ProtectionTable,
    /// ハーネス表 (帳票。ハーネスごとの接続の両端・長さ・端末処理)。
    #[value(name = "harness")]
    Harness,
    /// マークチューブデータ (帳票。接続の端ごとの線番と個数)。
    #[value(name = "mark-tubes")]
    MarkTubes,
    /// 電線切断リスト (帳票。配線の接続ごとの品番・線色・線径・長さ・端末処理)。
    #[value(name = "wire-cut")]
    WireCut,
    /// 図面一式を1つのPDFへ (表紙+回路図全シート+選択帳票)。
    #[value(name = "pdf-book")]
    PdfBook,
}

impl ExportKind {
    /// `/api/v1` からの相対パス。帳票 ([`ExportKind::report_kind`] がSomeのもの) は
    /// 種類と形式をボディに載せる `/export/report` を使うため、ここには現れない。
    pub fn path(self) -> &'static str {
        match self {
            ExportKind::Svg => "/export/svg",
            ExportKind::Pdf => "/export/pdf",
            ExportKind::Dxf => "/export/dxf",
            ExportKind::Kicad => "/export/kicad",
            ExportKind::PdfBook => "/export/pdf-book",
            _ => "/export/report",
        }
    }

    /// 帳票ならその種類。回路図の出力 (svg/pdf/pdf-book) ならNone。
    pub fn report_kind(self) -> Option<ReportKind> {
        match self {
            ExportKind::Bom => Some(ReportKind::Bom),
            ExportKind::WireList => Some(ReportKind::WireList),
            ExportKind::TerminalChart => Some(ReportKind::TerminalChart),
            ExportKind::TerminalDiagram => Some(ReportKind::TerminalDiagram),
            ExportKind::XrefTable => Some(ReportKind::Xref),
            ExportKind::PlcIo => Some(ReportKind::PlcIo),
            ExportKind::PanelPlacement => Some(ReportKind::PanelPlacement),
            ExportKind::CableList => Some(ReportKind::CableList),
            ExportKind::PanelWiring => Some(ReportKind::PanelWiring),
            ExportKind::LoadTable => Some(ReportKind::LoadTable),
            ExportKind::ProtectionTable => Some(ReportKind::ProtectionTable),
            ExportKind::Harness => Some(ReportKind::Harness),
            ExportKind::MarkTubes => Some(ReportKind::MarkTubes),
            ExportKind::WireCut => Some(ReportKind::WireCut),
            ExportKind::Svg
            | ExportKind::Pdf
            | ExportKind::Dxf
            | ExportKind::Kicad
            | ExportKind::PdfBook => None,
        }
    }

    /// `--terminal` で対象を1つの端子台に絞れる帳票か。
    pub fn takes_terminal(self) -> bool {
        matches!(
            self,
            ExportKind::TerminalChart | ExportKind::TerminalDiagram
        )
    }

    /// 人間向けの表示名。
    pub fn label(self) -> &'static str {
        self.label_in(Lang::Ja)
    }

    /// 指定した言語の表示名。
    pub fn label_in(self, lang: Lang) -> &'static str {
        match self {
            ExportKind::Svg => "SVG",
            ExportKind::Pdf => "PDF",
            ExportKind::Dxf => "DXF",
            ExportKind::Kicad => lang.pick("KiCad回路図", "KiCad schematic"),
            ExportKind::Bom => lang.pick("部品表(BOM)", "bill of materials (BOM)"),
            ExportKind::WireList => lang.pick("From-To電線リスト", "From-To wire list"),
            ExportKind::TerminalChart => lang.pick("端子台チャート", "terminal chart"),
            ExportKind::TerminalDiagram => lang.pick("端子接続図", "terminal connection diagram"),
            ExportKind::XrefTable => lang.pick("クロスリファレンス表", "cross-reference table"),
            ExportKind::PlcIo => lang.pick("PLC I/Oレポート", "PLC I/O report"),
            ExportKind::PanelPlacement => lang.pick("盤内部品配置表", "panel placement table"),
            ExportKind::CableList => lang.pick("ケーブル一覧", "cable list"),
            ExportKind::PanelWiring => lang.pick("盤内配線図", "panel wiring diagram"),
            ExportKind::LoadTable => lang.pick("負荷・電圧降下一覧", "load and voltage drop table"),
            ExportKind::ProtectionTable => lang.pick("保護機器一覧", "protection table"),
            ExportKind::Harness => lang.pick("ハーネス表", "harness table"),
            ExportKind::MarkTubes => lang.pick("マークチューブデータ", "mark tube data"),
            ExportKind::WireCut => lang.pick("電線切断リスト", "wire cut list"),
            ExportKind::PdfBook => lang.pick("図面一式PDF", "PDF book"),
        }
    }
}

/// 帳票の出力形式 (`madake export ... --format`)。JSON表記はLink API・MCPと同じ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ReportFormat {
    /// 表計算ソフトで開けるCSV (UTF-8)。
    Csv,
    /// 図枠+表題欄付きのA4横ページを綴じたPDF。
    Pdf,
}

impl ReportFormat {
    /// Link APIへ載せるJSON表記。
    pub fn as_json(self) -> &'static str {
        match self {
            ReportFormat::Csv => "csv",
            ReportFormat::Pdf => "pdf",
        }
    }

    /// `--format` 省略時の既定。出力先の拡張子が `.pdf` ならPDF、それ以外はCSV。
    pub fn for_path(path: &str) -> Self {
        if path.to_ascii_lowercase().ends_with(".pdf") {
            ReportFormat::Pdf
        } else {
            ReportFormat::Csv
        }
    }

    /// 件数と単位 (CSV=行、PDF=ページ)。
    pub fn counted(self, n: u64, lang: Lang) -> String {
        let (ja, one, many) = match self {
            ReportFormat::Csv => ("行", "row", "rows"),
            ReportFormat::Pdf => ("ページ", "page", "pages"),
        };
        match lang {
            Lang::Ja => format!("{n} {ja}"),
            Lang::En => crate::lang::count(n, one, many),
        }
    }
}

/// `madake export pdf-book --reports` で選べる帳票。
/// 値の綴りはLink API・MCPのJSON表記と同じ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ReportKind {
    /// From-To電線リスト。
    #[value(name = "wire-list")]
    WireList,
    /// 端子台チャート。
    #[value(name = "terminal-chart")]
    TerminalChart,
    /// 端子接続図 (グラフィカル)。
    #[value(name = "terminal-diagram")]
    TerminalDiagram,
    /// 部品表。
    Bom,
    /// クロスリファレンス表。
    Xref,
    /// PLC I/Oレポート。
    #[value(name = "plc-io")]
    PlcIo,
    /// 盤内部品配置表 (盤レイアウトシートのフットプリント一覧)。
    #[value(name = "panel-placement")]
    PanelPlacement,
    /// ケーブル一覧。
    #[value(name = "cable-list")]
    CableList,
    /// 盤内配線図。
    #[value(name = "panel-wiring")]
    PanelWiring,
    /// 負荷・電圧降下一覧。
    #[value(name = "load-table")]
    LoadTable,
    /// 保護機器一覧。
    #[value(name = "protection-table")]
    ProtectionTable,
    /// ハーネス表。
    Harness,
    /// マークチューブデータ。
    #[value(name = "mark-tubes")]
    MarkTubes,
    /// 電線切断リスト。
    #[value(name = "wire-cut")]
    WireCut,
}

/// `--reports` の値。帳票の種類か、どれも付けない `none`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportChoice {
    None,
    Kind(ReportKind),
}

impl clap::ValueEnum for ReportChoice {
    fn value_variants<'a>() -> &'a [Self] {
        use ReportKind::*;
        &[
            Self::Kind(WireList),
            Self::Kind(TerminalChart),
            Self::Kind(TerminalDiagram),
            Self::Kind(Bom),
            Self::Kind(CableList),
            Self::Kind(Xref),
            Self::Kind(PlcIo),
            Self::Kind(PanelPlacement),
            Self::Kind(PanelWiring),
            Self::Kind(LoadTable),
            Self::Kind(ProtectionTable),
            Self::Kind(Harness),
            Self::Kind(MarkTubes),
            Self::Kind(WireCut),
            Self::None,
        ]
    }

    fn to_possible_value(&self) -> Option<clap::builder::PossibleValue> {
        match self {
            Self::None => Some(clap::builder::PossibleValue::new("none")),
            Self::Kind(kind) => clap::ValueEnum::to_possible_value(kind),
        }
    }
}

impl ReportKind {
    /// Link APIへ載せるJSON表記。
    pub fn as_json(self) -> &'static str {
        match self {
            ReportKind::WireList => "wire-list",
            ReportKind::TerminalChart => "terminal-chart",
            ReportKind::TerminalDiagram => "terminal-diagram",
            ReportKind::Bom => "bom",
            ReportKind::Xref => "xref",
            ReportKind::PlcIo => "plc-io",
            ReportKind::PanelPlacement => "panel-placement",
            ReportKind::CableList => "cable-list",
            ReportKind::PanelWiring => "panel-wiring",
            ReportKind::LoadTable => "load-table",
            ReportKind::ProtectionTable => "protection-table",
            ReportKind::Harness => "harness",
            ReportKind::MarkTubes => "mark-tubes",
            ReportKind::WireCut => "wire-cut",
        }
    }

    /// 指定したときだけ一括PDFに付ける帳票 (保護の確認と製造用)。
    pub fn on_request_only(self) -> bool {
        matches!(
            self,
            ReportKind::LoadTable
                | ReportKind::ProtectionTable
                | ReportKind::Harness
                | ReportKind::MarkTubes
                | ReportKind::WireCut
        )
    }
}

/// `madake renumber` の採番方式 (madake-coreの `RenumberMode` と同じJSON表記)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum RenumberMode {
    /// 追い番 (newも可): 既存の線番を保持し、未採番のネットにだけ番号を振る。
    #[value(alias = "new")]
    Append,
    /// 手動を除く振り直し: 自動の線番だけを振り直す (手動と確定の線番は保持)。
    ExceptManual,
    /// 振り直し (allも可): 自動と手動の線番を捨てて振り直す (確定の線番は保持)。
    #[value(alias = "all")]
    Renumber,
}

impl RenumberMode {
    /// `renumber_wires` コマンドへ載せるJSON表記。
    pub fn as_json(self) -> &'static str {
        match self {
            RenumberMode::Append => "append",
            RenumberMode::ExceptManual => "except_manual",
            RenumberMode::Renumber => "renumber",
        }
    }
}

#[derive(Debug)]
pub enum CliError {
    /// 接続拒否 = アプリ未起動。
    NotRunning { port: u16 },
    /// その他の通信エラー。
    Transport(String),
    /// Link APIが非2xxを返した。
    Api { status: u16, body: String },
    /// ローカルファイルの読み書き。
    Io(String),
    /// 入力JSONの不正。
    Json(String),
    /// オプションの組み合わせが正しくない (clapでは表せない条件)。
    Usage(String),
    /// 検算が「合っていない」と返した。中身は表示する本文で、`main` は標準出力へ出して失敗の終了コードにする。
    CheckFailed(String),
}

impl CliError {
    /// 指定した言語の文章。`Usage`・`Io`・`Json` の中身は、作るときに言語を選んである。
    pub fn message(&self, lang: Lang) -> String {
        match self {
            CliError::NotRunning { port } => tr!(
                lang,
                "MadakeCADアプリが起動していません (127.0.0.1:{port} に接続できませんでした)。\n\
                 アプリを起動してから再実行してください。別ポートで起動している場合は --port を指定します。",
                "The MadakeCAD app is not running (could not connect to 127.0.0.1:{port}).\n\
                 Start the app and run the command again. If the app uses another port, specify it with --port."
            ),
            CliError::Transport(msg) => tr!(lang, "Link APIとの通信に失敗しました: {msg}", "Communication with the Link API failed: {msg}"),
            CliError::Api { status, body } => tr!(
                lang,
                "Link APIがエラーを返しました (HTTP {status}): {body}",
                "The Link API returned an error (HTTP {status}): {body}"
            ),
            CliError::Io(msg) => tr!(lang, "ファイル入出力エラー: {msg}", "File input/output error: {msg}"),
            CliError::Json(msg) => tr!(lang, "JSONが不正です: {msg}", "Invalid JSON: {msg}"),
            CliError::Usage(msg) => tr!(lang, "オプションの指定が正しくありません: {msg}", "Invalid options: {msg}"),
            CliError::CheckFailed(report) => report.clone(),
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message(Lang::Ja))
    }
}

impl std::error::Error for CliError {}

/// 最小限のURLエンコード (クエリ値用)。
fn urlencoding_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// `http://127.0.0.1:<port>/api/v1`
pub fn base_url(port: u16) -> String {
    format!("http://127.0.0.1:{port}/api/v1")
}

/// `base_url` + 相対パス (`/project` など)。
pub fn endpoint(port: u16, path: &str) -> String {
    format!("{}{}", base_url(port), path)
}

/// `/connections` のURL。指定した絞り込みだけをクエリに付ける。
pub fn connections_url(port: u16, filter: &[(&str, &str)]) -> String {
    let query: Vec<String> = filter.iter().map(|(k, v)| format!("{k}={}", urlencoding_encode(v))).collect();
    let url = endpoint(port, "/connections");
    match query.is_empty() {
        true => url,
        false => format!("{url}?{}", query.join("&")),
    }
}

/// `/netlist` のURL。シート指定時は `?sheet_id=<uuid>` を付ける
/// (Link API側のクエリ名は `sheet_id`)。
pub fn netlist_url(port: u16, sheet_id: Option<&str>) -> String {
    match sheet_id {
        Some(id) => format!("{}?sheet_id={}", endpoint(port, "/netlist"), id),
        None => endpoint(port, "/netlist"),
    }
}

/// `/verify/report` のURL。シート指定時は `?sheet_id=<uuid>` を付ける。
pub fn verify_url(port: u16, sheet_id: Option<&str>) -> String {
    match sheet_id {
        Some(id) => format!("{}?sheet_id={}", endpoint(port, "/verify/report"), id),
        None => endpoint(port, "/verify/report"),
    }
}

/// `/terminals` のURL。シート指定時は `?sheet_id=<uuid>` を付ける。
pub fn terminals_url(port: u16, sheet_id: Option<&str>) -> String {
    match sheet_id {
        Some(id) => format!("{}?sheet_id={}", endpoint(port, "/terminals"), id),
        None => endpoint(port, "/terminals"),
    }
}

/// `POST /api/v1/route/arrange` の本文。通り道の幅があるときだけ設定を送る。空きの上限は通り道の幅以上で
/// なければならないので、既定の20mmと幅の大きい方を送る。
pub fn arrange_body(sheet_id: Option<&str>, channel_mm: Option<f64>) -> Value {
    let mut body = json!({ "sheet_id": sheet_id });
    if let Some(channel) = channel_mm {
        body["options"] = json!({ "channel_mm": channel, "max_gap_mm": channel.max(20.0) });
    }
    body
}

/// 英語のときだけ、クエリに `lang=en` を足す (指定が無ければサーバーは日本語を返す)。
pub fn lang_url(url: String, lang: Lang) -> String {
    match lang {
        Lang::Ja => url,
        Lang::En => {
            let sep = if url.contains('?') { '&' } else { '?' };
            format!("{url}{sep}lang=en")
        }
    }
}

/// 英語のときだけ、本文に `"lang": "en"` を足す。
pub fn lang_body(mut body: Value, lang: Lang) -> Value {
    if lang == Lang::En {
        body["lang"] = json!("en");
    }
    body
}

/// 8-4-4-4-12桁の16進 = UUID表記か。`--terminal` が参照記号かentity idかの判別に使う。
pub fn looks_like_uuid(s: &str) -> bool {
    let groups = [8usize, 4, 4, 4, 12];
    let parts: Vec<&str> = s.split('-').collect();
    parts.len() == groups.len()
        && parts
            .iter()
            .zip(groups)
            .all(|(p, n)| p.len() == n && p.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Link APIの呼び出し口。テストではフェイク実装に差し替える。
pub trait LinkApi {
    /// `GET /api/v1`
    fn health(&self) -> Result<Value, CliError>;
    /// `GET /api/v1/project`
    fn project(&self) -> Result<Value, CliError>;
    /// `GET /api/v1/connections[?device=..&strip=..&cable=..&net=..]`
    fn connections(&self, filter: &[(&str, &str)]) -> Result<Value, CliError>;
    /// `POST /api/v1/net-order` (`{"sheet_id": ..., "wire_id": ..., "order": [..], "reset": ..}`)
    fn net_order(&self, request: Value) -> Result<Value, CliError>;
    /// `GET /api/v1/netlist[?sheet_id=..]`
    fn netlist(&self, sheet_id: Option<&str>) -> Result<Value, CliError>;
    /// `GET /api/v1/verify/report[?sheet_id=..]`
    fn verify(&self, sheet_id: Option<&str>) -> Result<Value, CliError>;
    /// `GET /api/v1/parts[?query=..&category=..]`
    fn parts(&self, query: Option<&str>, category: Option<&str>) -> Result<Value, CliError>;
    /// `POST /api/v1/simulate/op`
    /// `options` は条件 (`open_switches` / `overrides` / `shorts`) のオブジェクト。
    fn simulate_op(&self, sheet_id: Option<&str>, options: Value) -> Result<Value, CliError>;
    /// `POST /api/v1/route/reroute` (`{"sheet_id": ..., "nets": [...]}`)
    fn reroute(&self, sheet_id: Option<&str>, nets: &[String]) -> Result<Value, CliError>;
    /// `POST /api/v1/route/arrange` (`{"sheet_id": ..., "options": {"channel_mm": ...}}`。`options`は幅の指定があるときだけで、`max_gap_mm`は20と幅の大きい方)
    fn arrange(&self, sheet_id: Option<&str>, channel_mm: Option<f64>) -> Result<Value, CliError>;
    /// `POST /api/v1/draft/function-sheet` (本文は `source_path` + 下書きの依頼の項目)
    fn draft(&self, request: Value) -> Result<Value, CliError>;
    /// `POST /api/v1/draft/check` (`{"source_path": ..., "ignore_references": [...]}`)
    fn draft_check(&self, source_path: &str, ignore_references: &[String]) -> Result<Value, CliError>;
    /// `POST /api/v1/commands` (Command配列 → Patch配列)
    fn exec(&self, commands: Value) -> Result<Value, CliError>;
    /// `GET /api/v1/potentials`
    fn potentials(&self) -> Result<Value, CliError>;
    /// `POST /api/v1/undo`
    fn undo(&self) -> Result<Value, CliError>;
    /// `POST /api/v1/redo`
    fn redo(&self) -> Result<Value, CliError>;
    /// `POST /api/v1/save` (`{"path": ...}`)
    fn save(&self, path: &str) -> Result<Value, CliError>;
    /// `POST /api/v1/load` (`{"path": ...}`)
    fn open(&self, path: &str) -> Result<Value, CliError>;
    /// `POST /api/v1/import/kicad` (`{"path": ...}`)
    fn import_kicad(&self, path: &str) -> Result<Value, CliError>;
    /// `POST /api/v1/import/dxf` (`{"path": ..., "wire_layers": [...]}`)
    fn import_dxf(&self, path: &str, wire_layers: &[String]) -> Result<Value, CliError>;
    /// `GET /api/v1/terminals[?sheet_id=..]` (端子台の一覧)
    fn terminals(&self, sheet_id: Option<&str>) -> Result<Value, CliError>;
    /// `POST /api/v1/export/{svg,pdf}`
    fn export(
        &self,
        kind: ExportKind,
        path: &str,
        sheet_id: Option<&str>,
    ) -> Result<Value, CliError>;
    /// `POST /api/v1/export/report` (`{"path":..., "kind":..., "format":..., "entity_id":...}`)
    fn export_report(
        &self,
        kind: ReportKind,
        format: ReportFormat,
        path: &str,
        entity_id: Option<&str>,
    ) -> Result<Value, CliError>;
    /// `POST /api/v1/export/pdf-book` (`{"path":..., "include_reports":[...], "cover":bool}`)
    fn export_pdf_book(
        &self,
        path: &str,
        reports: &[ReportKind],
        cover: bool,
    ) -> Result<Value, CliError>;
}

/// reqwest blocking による実装。
pub struct HttpClient {
    port: u16,
    lang: Lang,
    http: reqwest::blocking::Client,
}

impl HttpClient {
    pub fn new(port: u16) -> Result<Self, CliError> {
        let http = reqwest::blocking::Client::builder()
            .build()
            .map_err(|e| CliError::Transport(e.to_string()))?;
        Ok(Self { port, lang: Lang::Ja, http })
    }

    /// 返る文章の言語を指定する (言語を受け付けるリクエストにだけ送る)。
    pub fn lang(mut self, lang: Lang) -> Self {
        self.lang = lang;
        self
    }

    fn send(&self, req: reqwest::blocking::RequestBuilder) -> Result<Value, CliError> {
        let res = req.send().map_err(|e| self.map_send_error(&e))?;
        let status = res.status();
        let body = res.text().map_err(|e| CliError::Transport(e.to_string()))?;
        if !status.is_success() {
            return Err(CliError::Api {
                status: status.as_u16(),
                body: body.trim().to_string(),
            });
        }
        if body.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(&body).map_err(|e| CliError::Json(e.to_string()))
    }

    /// 接続拒否 (アプリ未起動) を専用エラーに落とす。
    fn map_send_error(&self, err: &reqwest::Error) -> CliError {
        if err.is_connect() {
            CliError::NotRunning { port: self.port }
        } else {
            CliError::Transport(err.to_string())
        }
    }

    fn get(&self, url: String) -> Result<Value, CliError> {
        self.send(self.http.get(url))
    }

    fn post(&self, path: &str, body: Value) -> Result<Value, CliError> {
        self.send(self.http.post(endpoint(self.port, path)).json(&body))
    }
}

impl LinkApi for HttpClient {
    fn health(&self) -> Result<Value, CliError> {
        self.get(base_url(self.port))
    }

    fn project(&self) -> Result<Value, CliError> {
        self.get(endpoint(self.port, "/project"))
    }

    fn connections(&self, filter: &[(&str, &str)]) -> Result<Value, CliError> {
        self.get(connections_url(self.port, filter))
    }

    fn net_order(&self, request: Value) -> Result<Value, CliError> {
        self.post("/net-order", request)
    }

    fn netlist(&self, sheet_id: Option<&str>) -> Result<Value, CliError> {
        self.get(netlist_url(self.port, sheet_id))
    }

    fn verify(&self, sheet_id: Option<&str>) -> Result<Value, CliError> {
        self.get(lang_url(verify_url(self.port, sheet_id), self.lang))
    }

    fn simulate_op(&self, sheet_id: Option<&str>, options: Value) -> Result<Value, CliError> {
        let mut body = options;
        if let Some(obj) = body.as_object_mut() {
            obj.insert("sheet_id".into(), json!(sheet_id));
        }
        self.post("/simulate/op", lang_body(body, self.lang))
    }

    fn reroute(&self, sheet_id: Option<&str>, nets: &[String]) -> Result<Value, CliError> {
        self.post("/route/reroute", json!({ "sheet_id": sheet_id, "nets": nets }))
    }
    fn arrange(&self, sheet_id: Option<&str>, channel_mm: Option<f64>) -> Result<Value, CliError> {
        self.post("/route/arrange", arrange_body(sheet_id, channel_mm))
    }

    fn draft(&self, request: Value) -> Result<Value, CliError> {
        self.post("/draft/function-sheet", request)
    }
    fn draft_check(&self, source_path: &str, ignore_references: &[String]) -> Result<Value, CliError> {
        self.post("/draft/check", json!({ "source_path": source_path, "ignore_references": ignore_references }))
    }

    fn parts(&self, query: Option<&str>, category: Option<&str>) -> Result<Value, CliError> {
        let mut url = format!("{}?", endpoint(self.port, "/parts"));
        if let Some(q) = query {
            url.push_str(&format!("query={}&", urlencoding_encode(q)));
        }
        if let Some(cat) = category {
            url.push_str(&format!("category={}", urlencoding_encode(cat)));
        }
        self.get(url.trim_end_matches(['?', '&']).to_string())
    }

    fn exec(&self, commands: Value) -> Result<Value, CliError> {
        self.post("/commands", commands)
    }

    fn potentials(&self) -> Result<Value, CliError> {
        self.get(endpoint(self.port, "/potentials"))
    }

    fn undo(&self) -> Result<Value, CliError> {
        self.post("/undo", json!({}))
    }

    fn redo(&self) -> Result<Value, CliError> {
        self.post("/redo", json!({}))
    }

    fn save(&self, path: &str) -> Result<Value, CliError> {
        self.post("/save", json!({ "path": path }))
    }

    fn open(&self, path: &str) -> Result<Value, CliError> {
        self.post("/load", lang_body(json!({ "path": path }), self.lang))
    }

    fn import_kicad(&self, path: &str) -> Result<Value, CliError> {
        self.post("/import/kicad", json!({ "path": path }))
    }

    fn import_dxf(&self, path: &str, wire_layers: &[String]) -> Result<Value, CliError> {
        self.post("/import/dxf", json!({ "path": path, "wire_layers": wire_layers }))
    }

    fn terminals(&self, sheet_id: Option<&str>) -> Result<Value, CliError> {
        self.get(terminals_url(self.port, sheet_id))
    }

    fn export(
        &self,
        kind: ExportKind,
        path: &str,
        sheet_id: Option<&str>,
    ) -> Result<Value, CliError> {
        // SVG/PDFのみシート指定を受け付ける (Link API: ExportSvgBody)。
        let body = match kind {
            ExportKind::Svg | ExportKind::Pdf | ExportKind::Dxf | ExportKind::Kicad => {
                json!({ "sheet_id": sheet_id, "path": path })
            }
            _ => json!({ "path": path }),
        };
        self.post(kind.path(), lang_body(body, self.lang))
    }

    fn export_report(
        &self,
        kind: ReportKind,
        format: ReportFormat,
        path: &str,
        entity_id: Option<&str>,
    ) -> Result<Value, CliError> {
        let body = json!({
            "path": path,
            "kind": kind.as_json(),
            "format": format.as_json(),
            "entity_id": entity_id,
        });
        self.post("/export/report", lang_body(body, self.lang))
    }

    fn export_pdf_book(
        &self,
        path: &str,
        reports: &[ReportKind],
        cover: bool,
    ) -> Result<Value, CliError> {
        let include: Vec<&str> = reports.iter().map(|r| r.as_json()).collect();
        self.post(
            ExportKind::PdfBook.path(),
            lang_body(json!({ "path": path, "include_reports": include, "cover": cover }), self.lang),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The arrange body sends options only with a channel width, and widens the maximum gap to the channel when the channel is above the default 20 mm.
    /// 並べ直しの本文は通り道の幅があるときだけ設定を送り、幅が既定の20mmを超えれば空きの上限もその幅に広げる。
    #[test]
    fn arrange_body_widens_the_maximum_gap_for_wide_channels() {
        assert_eq!(arrange_body(None, None), json!({"sheet_id": null}));
        assert_eq!(arrange_body(Some("S"), Some(10.0)), json!({"sheet_id": "S", "options": {"channel_mm": 10.0, "max_gap_mm": 20.0}}));
        assert_eq!(arrange_body(None, Some(30.0)), json!({"sheet_id": null, "options": {"channel_mm": 30.0, "max_gap_mm": 30.0}}));
    }

    /// The CLI talks to http://127.0.0.1:<port>/api/v1 (loopback only).
    /// CLIは http://127.0.0.1:<ポート>/api/v1(ループバックのみ)へ接続する。
    #[test]
    fn base_url_uses_loopback_and_api_v1() {
        assert_eq!(base_url(9310), "http://127.0.0.1:9310/api/v1");
        assert_eq!(base_url(19310), "http://127.0.0.1:19310/api/v1");
    }

    /// Requests carry the language only for English, so a Japanese run sends what it sent before.
    /// 言語は英語のときだけリクエストに付き、日本語ではこれまでと同じ内容を送る。
    #[test]
    fn language_is_sent_only_for_english() {
        assert_eq!(lang_url(verify_url(9310, None), Lang::Ja), verify_url(9310, None));
        assert!(lang_url(verify_url(9310, None), Lang::En).ends_with("/verify/report?lang=en"));
        assert!(lang_url(verify_url(9310, Some("s")), Lang::En).ends_with("?sheet_id=s&lang=en"));
        assert_eq!(lang_body(json!({"path": "a"}), Lang::Ja), json!({"path": "a"}));
        assert_eq!(lang_body(json!({"path": "a"}), Lang::En), json!({"path": "a", "lang": "en"}));
    }

    /// endpoint() joins the base URL with a relative path.
    /// endpoint()はベースURLに相対パスを連結する。
    #[test]
    fn endpoint_appends_path() {
        assert_eq!(
            endpoint(9310, "/project"),
            "http://127.0.0.1:9310/api/v1/project"
        );
        assert_eq!(
            endpoint(9310, "/export/wire-list"),
            "http://127.0.0.1:9310/api/v1/export/wire-list"
        );
    }

    /// The netlist URL has no query string when no sheet is specified.
    /// シート未指定のときnetlist URLにクエリは付かない。
    #[test]
    fn netlist_url_omits_query_without_sheet() {
        assert_eq!(
            netlist_url(9310, None),
            "http://127.0.0.1:9310/api/v1/netlist"
        );
    }

    /// Sheet selection uses the sheet_id query parameter, matching the server.
    /// シート指定はサーバー側と同じsheet_idクエリ名を使う。
    #[test]
    fn netlist_url_uses_sheet_id_query_name() {
        assert_eq!(
            netlist_url(9310, Some("2f4e0b9a-0000-4000-8000-000000000001")),
            "http://127.0.0.1:9310/api/v1/netlist?sheet_id=2f4e0b9a-0000-4000-8000-000000000001"
        );
    }

    /// Schematic exports (svg/pdf/pdf-book) each have their own REST route, while every report goes to the shared /export/report route.
    /// 回路図の出力(svg/pdf/pdf-book)は専用ルートを持ち、帳票は共通の/export/reportへまとまる。
    #[test]
    fn export_kind_paths_match_link_api_routes() {
        assert_eq!(ExportKind::Svg.path(), "/export/svg");
        assert_eq!(ExportKind::Pdf.path(), "/export/pdf");
        assert_eq!(ExportKind::PdfBook.path(), "/export/pdf-book");
        assert_eq!(ExportKind::Bom.path(), "/export/report");
        assert_eq!(ExportKind::TerminalChart.path(), "/export/report");
    }

    /// The five report kinds map to the report names the Link API knows; schematic exports are not reports.
    /// 帳票5種はLink APIの帳票名へ対応付き、回路図の出力は帳票ではない。
    #[test]
    fn export_kinds_map_to_the_five_reports() {
        assert_eq!(ExportKind::WireList.report_kind(), Some(ReportKind::WireList));
        assert_eq!(
            ExportKind::TerminalChart.report_kind(),
            Some(ReportKind::TerminalChart)
        );
        assert_eq!(
            ExportKind::TerminalDiagram.report_kind(),
            Some(ReportKind::TerminalDiagram)
        );
        assert_eq!(ExportKind::Bom.report_kind(), Some(ReportKind::Bom));
        assert_eq!(ExportKind::XrefTable.report_kind(), Some(ReportKind::Xref));
        assert_eq!(ExportKind::Svg.report_kind(), None);
        assert_eq!(ExportKind::PdfBook.report_kind(), None);
    }

    /// Only the two terminal reports can be narrowed to a single terminal block.
    /// 対象を1つの端子台に絞れるのは端子台チャートと端子接続図だけ。
    #[test]
    fn only_terminal_reports_take_a_terminal_option() {
        assert!(ExportKind::TerminalChart.takes_terminal());
        assert!(ExportKind::TerminalDiagram.takes_terminal());
        assert!(!ExportKind::WireList.takes_terminal());
        assert!(!ExportKind::XrefTable.takes_terminal());
    }

    /// Without --format the output format follows the file extension: .pdf writes a PDF, anything else writes CSV.
    /// --format省略時は出力先の拡張子に従い、.pdfならPDF、それ以外はCSVになる。
    #[test]
    fn report_format_defaults_to_the_file_extension() {
        assert_eq!(ReportFormat::for_path("/tmp/chart.pdf"), ReportFormat::Pdf);
        assert_eq!(ReportFormat::for_path("/tmp/CHART.PDF"), ReportFormat::Pdf);
        assert_eq!(ReportFormat::for_path("/tmp/chart.csv"), ReportFormat::Csv);
        assert_eq!(ReportFormat::for_path("/tmp/chart"), ReportFormat::Csv);
    }

    /// The report format names sent to the Link API are "csv" and "pdf".
    /// Link APIへ送る出力形式の綴りは "csv" と "pdf"。
    #[test]
    fn report_format_json_names() {
        assert_eq!(ReportFormat::Csv.as_json(), "csv");
        assert_eq!(ReportFormat::Pdf.as_json(), "pdf");
    }

    /// The terminals URL uses the same sheet_id query name as the other endpoints.
    /// 端子台一覧のURLも他のエンドポイントと同じsheet_idクエリ名を使う。
    #[test]
    fn terminals_url_uses_sheet_id_query_name() {
        assert_eq!(
            terminals_url(9310, None),
            "http://127.0.0.1:9310/api/v1/terminals"
        );
        assert_eq!(
            terminals_url(9310, Some("s1")),
            "http://127.0.0.1:9310/api/v1/terminals?sheet_id=s1"
        );
    }

    /// A --terminal value is treated as an entity id only when it is spelled like a UUID; anything else is a reference designator.
    /// --terminalの値はUUID表記のときだけentity idとして扱い、それ以外は参照記号とみなす。
    #[test]
    fn uuid_shaped_values_are_recognized() {
        assert!(looks_like_uuid("2f4e0b9a-0000-4000-8000-000000000001"));
        assert!(!looks_like_uuid("TB1"));
        assert!(!looks_like_uuid("2f4e0b9a-0000-4000-8000"));
        assert!(!looks_like_uuid("2f4e0b9z-0000-4000-8000-000000000001"));
    }

    /// The report names sent for a PDF book are spelled the same as in the Link API and MCP JSON.
    /// PDF一括出力で送る帳票名の綴りは、Link API・MCPのJSON表記と同じになる。
    #[test]
    fn report_kind_json_names_match_the_link_api() {
        assert_eq!(ReportKind::WireList.as_json(), "wire-list");
        assert_eq!(ReportKind::TerminalChart.as_json(), "terminal-chart");
        assert_eq!(ReportKind::TerminalDiagram.as_json(), "terminal-diagram");
        assert_eq!(ReportKind::Bom.as_json(), "bom");
        assert_eq!(ReportKind::Xref.as_json(), "xref");
    }

    /// When the app is not running, the CLI explains it explicitly (with the port) instead of a cryptic error.
    /// アプリ未起動時は不可解なエラーではなく、ポート付きの明快なメッセージを出す。
    #[test]
    fn not_running_error_is_explicit() {
        let msg = CliError::NotRunning { port: 9310 }.to_string();
        assert!(msg.contains("MadakeCADアプリが起動していません"));
        assert!(msg.contains("9310"));
    }

    /// 1回だけ応答する仮のアプリ。受け取った本文を返す。
    fn posted(call: impl FnOnce(HttpClient)) -> Value {
        use std::io::{BufRead, BufReader, Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let client = HttpClient::new(listener.local_addr().unwrap().port()).unwrap();
        let app = std::thread::spawn(move || {
            let mut reader = BufReader::new(listener.accept().unwrap().0);
            let mut length = 0;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
                if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            reader.get_mut().write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}").unwrap();
            serde_json::from_slice(&body).unwrap()
        });
        call(client);
        app.join().unwrap()
    }

    /// Every export asks for English when --lang en is given, and names no language otherwise.
    /// 書き出しは、--lang en を指定するとどの種類でも英語を頼み、指定しなければ言語を付けない。
    #[test]
    fn exports_send_the_chosen_language() {
        let sheet = |lang| posted(move |c| drop(c.lang(lang).export(ExportKind::Dxf, "a.dxf", None).unwrap()));
        let bom = |lang| posted(move |c| drop(c.lang(lang).export(ExportKind::Bom, "a.csv", None).unwrap()));
        let report = |lang| posted(move |c| drop(c.lang(lang).export_report(ReportKind::Bom, ReportFormat::Csv, "a.csv", None).unwrap()));
        let book = |lang| posted(move |c| drop(c.lang(lang).export_pdf_book("a.pdf", &[], true).unwrap()));
        for body in [sheet(Lang::En), bom(Lang::En), report(Lang::En), book(Lang::En)] {
            assert_eq!(body["lang"], "en", "{body}");
        }
        for body in [sheet(Lang::Ja), bom(Lang::Ja), report(Lang::Ja), book(Lang::Ja)] {
            assert!(body.get("lang").is_none(), "{body}");
        }
    }
}
