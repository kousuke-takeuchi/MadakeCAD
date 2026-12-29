//! 引数定義とディスパッチ。`run` は出力文字列を返すだけなので、
//! フェイクの [`LinkApi`] 実装でテストできる。

use std::path::PathBuf;

use clap::{Parser, Subcommand};
use serde_json::{json, Value};

use crate::client::{
    base_url, looks_like_uuid, CliError, ExportKind, LinkApi, RenumberMode, ReportChoice,
    ReportFormat, ReportKind, DEFAULT_PORT,
};
use crate::format;
use crate::lang::{tr, Lang};

/// `madake --version` が表示するバージョン。インストーラーに同梱するビルドでは、リリースの
/// ワークフローが環境変数`MADAKE_VERSION`でアプリと同じ版 (リリースのタグ) を渡す。
/// 渡されなければクレートの版。
pub const VERSION: &str = match option_env!("MADAKE_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

#[derive(Debug, Parser)]
#[command(
    name = "madake",
    version = VERSION,
    about = "MadakeCADのターミナルクライアント (起動中のアプリにLink APIで接続する)"
)]
pub struct Cli {
    /// Link APIのポート (アプリ内蔵サーバー)
    #[arg(long, global = true, default_value_t = DEFAULT_PORT)]
    pub port: u16,

    /// 整形せず生のJSONを出力する
    #[arg(long, global = true)]
    pub json: bool,

    /// 出力する言語
    #[arg(long, global = true, value_enum, default_value_t = Lang::Ja)]
    pub lang: Lang,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// 接続確認と図面の概要 (保存先・未保存の変更の有無を含む)
    Status,
    /// プロジェクト全体 (シート一覧・電線品番)
    Project,
    /// ネットリスト
    Netlist {
        /// シートID (省略時は先頭シート)
        #[arg(long, value_name = "ID")]
        sheet: Option<String>,
    },
    /// 接続の一覧 (From-To・長さ・端末処理)
    Connections {
        /// 機器の参照記号
        #[arg(long, value_name = "TAG")]
        device: Option<String>,
        /// 端子台の参照記号
        #[arg(long, value_name = "TAG")]
        strip: Option<String>,
        /// ケーブルの参照記号
        #[arg(long, value_name = "TAG")]
        cable: Option<String>,
        /// ネット名か線番
        #[arg(long, value_name = "NAME")]
        net: Option<String>,
    },
    /// ネットの接続順の表示と指定 (配線1本でネットを指す。指定はundo可)
    NetOrder {
        /// シートID
        sheet: String,
        /// ネットの配線のID
        wire: String,
        /// 表示の番号を新しい順に並べる (例: 1,3,2,4)
        #[arg(long, value_delimiter = ',', value_name = "NUMBERS", conflicts_with = "reset")]
        order: Vec<usize>,
        /// 図面の順に戻す
        #[arg(long)]
        reset: bool,
    },
    /// 部品DBを検索する (グローバル共有マスタ)
    Parts {
        /// 型番・名称・メーカの部分一致 (省略時は全件)
        query: Option<String>,
        /// カテゴリ完全一致 (例: relay, connector)
        #[arg(long)]
        category: Option<String>,
    },
    /// DC動作点シミュレーション (ngspice)
    Sim {
        /// 結果を返すシートID (省略時はプロジェクト全体。計算は常に全シート)
        #[arg(long, value_name = "ID")]
        sheet: Option<String>,
        /// 開路にするスイッチ/接点の参照記号 (カンマ区切り。例: SW1,K1)
        #[arg(long, value_delimiter = ',')]
        open: Vec<String>,
        /// 操作した状態にする機器の参照記号 (カンマ区切り。例: PB1,K1)
        #[arg(long, value_name = "REF", value_delimiter = ',')]
        operate: Vec<String>,
        /// 部品の属性をこの1回だけ置き換える (繰り返し可。例: --set M1.current_a=40)
        #[arg(long = "set", value_name = "REF.ATTR=VALUE")]
        set: Vec<String>,
        /// 接地へ短絡させるネット名 (カンマ区切り・繰り返し可。例: --short P24)
        #[arg(long, value_delimiter = ',')]
        short: Vec<String>,
        /// 計算ケースの名前か id (プロジェクトに保存したケースの条件で計算する)
        #[arg(long, value_name = "NAME|ID")]
        case: Option<String>,
    },
    /// 配線を自動で引き直す (接続は変えない。1回の編集でundo可)
    Reroute {
        /// シートID (省略時は先頭シート)
        #[arg(long, value_name = "ID")]
        sheet: Option<String>,
        /// 引き直すネット名 (繰り返し指定可。省略時は全ネット)
        #[arg(long = "net", value_name = "NAME")]
        net: Vec<String>,
    },
    /// 部品を並べ直す (並び順を保って整列し、通り道をあけて全配線を引き直す。1回の編集でundo可)
    Arrange {
        /// シートID (省略時は先頭シート)
        #[arg(long, value_name = "ID")]
        sheet: Option<String>,
        /// 列と列・行と行の間にあける通り道の幅 (mm。省略時は8)
        #[arg(long, value_name = "MM")]
        channel: Option<f64>,
    },
    /// 機能シートの下書き (元の図のファイルから、開いているプロジェクトへ1シート足す。1回の編集でundo可)
    Draft {
        /// 依頼のJSONファイル (`source_path` と name・columns など。相対の `source_path` はこのファイルの場所から探す)
        file: PathBuf,
    },
    /// 下書きしたシート全部が元の図と同じつながりかを検算する (合っていない・札の旗が図枠からはみ出しているときは終了コード1)
    DraftCheck {
        /// 元の図 (.mdkproj)
        source: PathBuf,
        /// 比べるときに外す参照記号 (繰り返し指定可)
        #[arg(long = "ignore", value_name = "REF")]
        ignore: Vec<String>,
    },
    /// 図面検証 (ERC+電気検証)
    Verify {
        /// シートID (省略時は全シート)
        #[arg(long, value_name = "ID")]
        sheet: Option<String>,
    },
    /// 回路図 (SVG/PDF/図面一式PDF) と帳票の書き出し
    Export {
        /// 種別
        #[arg(value_enum)]
        kind: ExportKind,
        /// 出力先パス
        path: String,
        /// シートID (svg/pdfは対象シート。帳票では--terminalの探索範囲)
        #[arg(long, value_name = "ID")]
        sheet: Option<String>,
        /// 対象を1つの端子台に絞る (terminal-chart/terminal-diagramのみ。参照記号 例:TB1 かentity id)
        #[arg(long, value_name = "REF|ID")]
        terminal: Option<String>,
        /// 帳票の出力形式 (省略時は出力先の拡張子から判定。.pdf以外はcsv)
        #[arg(long, value_enum, value_name = "FORMAT")]
        format: Option<ReportFormat>,
        /// 一括PDFに付ける帳票 (pdf-bookのみ有効。カンマ区切りで並べた順に付く。省略時は負荷・電圧降下一覧、保護機器一覧、製造用の3種を除く9種、noneで帳票なし)
        #[arg(long, value_enum, value_delimiter = ',', value_name = "KIND")]
        reports: Vec<ReportChoice>,
        /// 一括PDFの表紙を付けない (pdf-bookのみ有効)
        #[arg(long)]
        no_cover: bool,
    },
    /// 端子台の一覧 (参照記号・極数・ジャンパ。export --terminal に渡す対象を調べる)
    Terminals {
        /// シートID (省略時はプロジェクト全体)
        #[arg(long, value_name = "ID")]
        sheet: Option<String>,
    },
    /// プロジェクトを保存 (保存したファイルが画面の保存先になる)
    Save {
        /// 保存先 .mdkproj (.kicad_sch / .dxf には保存できない)
        path: String,
    },
    /// プロジェクトを読み込む (.mdkproj / .kicad_sch / .dxf)
    Open {
        /// 読み込むファイル (.kicad_schはKiCadインポート、.dxfはDXFインポート)
        path: String,
        /// DXFで配線とみなすレイヤ名 (カンマ区切り。省略時は名前にWIREを含むレイヤ)
        #[arg(long, value_delimiter = ',', value_name = "LAYER")]
        wire_layer: Vec<String>,
    },
    /// 線番をネット単位で自動採番する (renumber_wiresコマンド。undo可)
    Renumber {
        /// シートID (省略時はプロジェクト全体で一意に採番)
        #[arg(long, value_name = "ID")]
        sheet: Option<String>,
        /// 採番方式: append (new)=未採番のネットだけ追い番 / except-manual=手動を除いて振り直し / renumber (all)=手動も含めて振り直し (確定の線番は保持)
        #[arg(long, value_enum, default_value_t = RenumberMode::Append)]
        mode: RenumberMode,
        /// 開始番号 (省略すると線番の書式の開始番号)
        #[arg(long)]
        start: Option<u32>,
        /// 変えない線番 (空白かカンマで区切って複数指定)
        #[arg(long, num_args = 1.., value_delimiter = ',', value_name = "線番")]
        fixed: Vec<String>,
    },
    /// ネットの電位の一覧 (種類・相・電圧・供給元と、食い違い)
    Potentials,
    /// ネットラベルか電源の印に電位を指定する (set_potentialコマンド。undo可)
    PotentialSet {
        /// シートID
        sheet: String,
        /// ネットラベルか印のID (madake potentials --json の labels)
        id: String,
        /// 電位の種類: dc / ac / pe / signal / unknown
        #[arg(long, required_unless_present = "clear", value_parser = ["dc", "ac", "pe", "signal", "unknown"])]
        kind: Option<String>,
        /// 公称電圧 (V)。三相は線間電圧
        #[arg(long, allow_hyphen_values = true)]
        volts: Option<f64>,
        /// 極と相: plus / minus / l / l1 / l2 / l3 / n
        #[arg(long, value_parser = ["plus", "minus", "l", "l1", "l2", "l3", "n"])]
        pole: Option<String>,
        /// 指定を消す
        #[arg(long, conflicts_with_all = ["kind", "volts", "pole"])]
        clear: bool,
    },
    /// 線番の書式を表示・変更する (set_wire_numberingコマンド。指定が無ければ表示だけ。undo可。付いている線番は変えない)
    WireNumbering {
        /// 書式の型: sequential=連番 / sheet-line=シートと行 / by-potential=電位ごと / per-connection=接続ごと
        #[arg(long, value_parser = ["sequential", "sheet-line", "by-potential", "per-connection"])]
        preset: Option<String>,
        /// 番号を付ける単位: net=ネットごと / connection=接続ごと
        #[arg(long, value_parser = ["net", "connection"])]
        scope: Option<String>,
        /// 端子台の端子: keep=番号を変えない / change=両側を別の番号にする
        #[arg(long, value_parser = ["keep", "change"])]
        through_terminal: Option<String>,
    },
    /// 線番の一覧 (番号・状態・付いている配線の数)
    WireNumbers {
        /// 同じ文字の線番が2つ以上あるものだけ
        #[arg(long)]
        duplicates: bool,
    },
    /// 線番の状態を変える (issued=確定。どの採番でも変わらない。undo可)
    WireNumberState {
        /// auto=自動 / manual=手動 / issued=確定
        state: WireNumberStateArg,
        /// 対象の線番の文字 (空白かカンマで区切って複数指定)
        #[arg(num_args = 1.., value_delimiter = ',', value_name = "線番", required_unless_present = "all", conflicts_with = "all")]
        numbers: Vec<String>,
        /// すべての線番
        #[arg(long)]
        all: bool,
    },
    /// Command配列のJSONファイルを実行する (Commandエンジン経由)
    Exec {
        /// Commandの配列を含むJSONファイル
        file: PathBuf,
    },
    /// 直前の編集を元に戻す
    Undo,
    /// 元に戻した編集をやり直す
    Redo,
}

impl Cli {
    /// アプリに頼む文章の言語。JSONは `--lang` で変えないため、`--json` では既定 (日本語) のまま。
    pub fn request_lang(&self) -> Lang {
        if self.json { Lang::Ja } else { self.lang }
    }
}

/// `madake wire-number-state` の状態。
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum WireNumberStateArg {
    Auto,
    Manual,
    Issued,
}

impl WireNumberStateArg {
    fn as_json(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Manual => "manual",
            Self::Issued => "issued",
        }
    }

    fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Auto => lang.pick("自動", "auto"),
            Self::Manual => lang.pick("手動", "manual"),
            Self::Issued => lang.pick("確定", "issued"),
        }
    }
}

/// `madake wire-numbering --preset` が入れ替える項目。
fn numbering_preset(preset: &str) -> [(&'static str, Value); 3] {
    use serde_json::json;
    let counter = json!({ "type": "counter", "digits": 1 });
    let (scope, format, reset) = match preset {
        "sheet-line" => ("net", json!([{ "type": "sheet", "digits": 2 }, { "type": "zone_row" }, counter]), "sheet"),
        "by-potential" => ("net", json!([{ "type": "potential_name" }, { "type": "text", "text": "-" }, counter]), "potential"),
        "per-connection" => ("connection", json!([counter]), "project"),
        _ => ("net", json!([counter]), "project"),
    };
    [("scope", json!(scope)), ("format", format), ("reset", json!(reset))]
}

/// プロジェクト (`/project` の応答の `project`) の線番の表を、配線の数を添えて番号の順に並べる。
fn wire_number_list(project: &Value, duplicates: bool) -> Value {
    let mut wires: std::collections::HashMap<&str, usize> = Default::default();
    for sheet in project["sheets"].as_array().into_iter().flatten() {
        for entity in sheet["entities"].as_object().into_iter().flatten().map(|(_, e)| e) {
            if let Some(id) = entity["number"].as_str() {
                *wires.entry(id).or_default() += 1;
            }
        }
    }
    let entries: Vec<&Value> = project["wire_numbers"].as_object().into_iter().flatten().map(|(_, e)| e).collect();
    let text = |e: &Value| e["text"].as_str().unwrap_or_default().to_string();
    let mut rows: Vec<Value> = entries
        .iter()
        .filter(|e| !duplicates || entries.iter().filter(|o| o["text"] == e["text"]).count() > 1)
        .map(|e| {
            let mut row = (*e).clone();
            row["wires"] = serde_json::json!(e["id"].as_str().and_then(|id| wires.get(id)).copied().unwrap_or(0));
            // 接続ごとの番号は、配線でなく接続のデータが持つ
            let connections = project["connection_data"].as_array().into_iter().flatten().filter(|d| d["data"]["number"] == e["id"]).count();
            row["connections"] = serde_json::json!(connections);
            row
        })
        .collect();
    rows.sort_by(|a, b| madake_natural(&text(a), &text(b)).then_with(|| a["seq"].as_u64().cmp(&b["seq"].as_u64())));
    Value::Array(rows)
}

/// 数字の線番は数の大きさの順、そのほかは文字の順。
fn madake_natural(a: &str, b: &str) -> std::cmp::Ordering {
    match (a.parse::<u64>(), b.parse::<u64>()) {
        (Ok(x), Ok(y)) => x.cmp(&y).then_with(|| a.cmp(b)),
        (Ok(_), _) => std::cmp::Ordering::Less,
        (_, Ok(_)) => std::cmp::Ordering::Greater,
        _ => a.cmp(b),
    }
}

/// 相対パスを今いる場所からの絶対パスにする (中身は見ない。無いファイルはアプリが断る)。
fn absolute(path: &std::path::Path) -> Result<PathBuf, CliError> {
    if path.is_absolute() {
        return Ok(path.to_path_buf());
    }
    std::env::current_dir()
        .map(|d| d.join(path))
        .map_err(|e| CliError::Io(format!("{}: {e}", path.display())))
}

/// アプリは別のフォルダで動いているため、ファイルの場所は絶対パスにして送る。
fn absolute_string(path: &str) -> Result<String, CliError> {
    Ok(absolute(std::path::Path::new(path))?.display().to_string())
}

/// JSONを整形して文字列化する。
fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_else(|_| v.to_string())
}

/// `--terminal` の値をentity idに解決する。
///
/// UUID表記ならそのまま使い、そうでなければ参照記号 (`TB1`) とみなして
/// `/terminals` の一覧から引く。見つからない・複数該当する場合は候補を添えて中断する。
fn resolve_terminal(
    api: &dyn LinkApi,
    value: &str,
    sheet_id: Option<&str>,
    lang: Lang,
) -> Result<String, CliError> {
    if looks_like_uuid(value) {
        return Ok(value.to_string());
    }
    let list = api.terminals(sheet_id)?;
    let blocks = list.as_array().cloned().unwrap_or_default();
    let hits: Vec<&Value> = blocks
        .iter()
        .filter(|b| {
            b["reference"]
                .as_str()
                .is_some_and(|r| r.eq_ignore_ascii_case(value))
        })
        .collect();
    let label = |b: &Value| {
        format!(
            "{} ({})",
            b["reference"].as_str().unwrap_or("?"),
            b["sheet_name"].as_str().unwrap_or("?")
        )
    };
    match hits.as_slice() {
        [one] => Ok(one["entity_id"].as_str().unwrap_or_default().to_string()),
        [] => {
            let names: Vec<String> = blocks.iter().map(label).collect();
            let names = if names.is_empty() { lang.pick("(なし)", "(none)").to_string() } else { names.join(", ") };
            Err(CliError::Usage(tr!(
                lang,
                "端子台 {value} が見つかりません。図面にある端子台: {names}",
                "Terminal block {value} was not found. Terminal blocks in the drawing: {names}"
            )))
        }
        many => {
            let found = many.iter().map(|b| label(b)).collect::<Vec<_>>().join(", ");
            Err(CliError::Usage(tr!(
                lang,
                "端子台 {value} が複数のシートにあります ({found})。--sheet <ID> でシートを指定してください",
                "Terminal block {value} is on more than one sheet ({found}). Specify the sheet with --sheet <ID>."
            )))
        }
    }
}

/// `--reports` を一括PDFに付ける帳票にする。省略は選んだときだけ付ける帳票を除く全部 (アプリのダイアログの初期状態と同じ)、
/// `none` は帳票なし。
fn pdf_book_reports(chosen: &[ReportChoice], lang: Lang) -> Result<Vec<ReportKind>, CliError> {
    if chosen == [ReportChoice::None] {
        return Ok(Vec::new());
    }
    let chosen = if chosen.is_empty() {
        // `--reports` の選択肢の並びはダイアログと同じ
        <ReportChoice as clap::ValueEnum>::value_variants()
            .iter()
            // 保護の確認と製造用の帳票は指定したときだけ付ける
            .filter(|c| matches!(c, ReportChoice::Kind(kind) if !kind.on_request_only()))
            .copied()
            .collect()
    } else {
        chosen.to_vec()
    };
    chosen
        .into_iter()
        .map(|c| match c {
            ReportChoice::Kind(kind) => Ok(kind),
            ReportChoice::None => Err(CliError::Usage(
                lang.pick("--reports の none は、ほかの帳票と一緒に指定できません", "none in --reports cannot be used together with other reports.").into(),
            )),
        })
        .collect()
}

/// サブコマンドを実行し、標準出力に出す文字列を返す。
pub fn run(cli: &Cli, api: &dyn LinkApi) -> Result<String, CliError> {
    let lang = cli.lang;
    match &cli.command {
        Commands::Status => {
            let health = api.health()?;
            let snapshot = api.project()?;
            if cli.json {
                return Ok(pretty(&serde_json::json!({
                    "endpoint": base_url(cli.port),
                    "api": health,
                    "project": snapshot,
                })));
            }
            Ok(format::status_in(lang, &health, &snapshot, cli.port))
        }
        Commands::Project => {
            let snapshot = api.project()?;
            if cli.json {
                return Ok(pretty(&snapshot));
            }
            Ok(format::project_in(lang, &snapshot))
        }
        Commands::Netlist { sheet } => {
            let nets = api.netlist(sheet.as_deref())?;
            if cli.json {
                return Ok(pretty(&nets));
            }
            Ok(format::netlist_in(lang, &nets))
        }
        Commands::Connections { device, strip, cable, net } => {
            let filter: Vec<(&str, &str)> = [("device", device), ("strip", strip), ("cable", cable), ("net", net)]
                .into_iter()
                .filter_map(|(key, value)| Some((key, value.as_deref()?)))
                .collect();
            let list = api.connections(&filter)?;
            if cli.json {
                return Ok(pretty(&list));
            }
            Ok(format::connections_in(lang, &list))
        }
        Commands::NetOrder { sheet, wire, order, reset } => {
            let request = serde_json::json!({ "sheet_id": sheet, "wire_id": wire });
            let view = api.net_order(request.clone())?;
            if view.is_null() && cli.json {
                return Ok(pretty(&view));
            }
            if view.is_null() {
                return Ok(lang.pick("この配線はどの接続にもつながっていません。", "This wire is not part of any connection.").to_string());
            }
            if order.is_empty() && !reset {
                return Ok(if cli.json { pretty(&view) } else { format::net_order_in(lang, &view) });
            }
            let terminals = view["terminals"].as_array().cloned().unwrap_or_default();
            let command = if *reset {
                let ends: Vec<_> = terminals.iter().map(|t| t["end"].clone()).collect();
                serde_json::json!({ "type": "remove_net_sequence", "ends": ends })
            } else {
                let ends: Option<Vec<_>> =
                    order.iter().map(|n| terminals.get(n.checked_sub(1)?).map(|t| t["end"].clone())).collect();
                let Some(ends) = ends else {
                    let n = terminals.len();
                    return Err(CliError::Usage(tr!(lang, "順の番号は1から{n}の間で指定してください", "Specify order numbers from 1 to {n}.")));
                };
                serde_json::json!({ "type": "set_net_sequence", "ends": ends })
            };
            api.exec(serde_json::json!([command]))?;
            let view = api.net_order(request)?;
            Ok(if cli.json { pretty(&view) } else { format::net_order_in(lang, &view) })
        }
        Commands::Parts { query, category } => {
            let parts = api.parts(query.as_deref(), category.as_deref())?;
            if cli.json {
                return Ok(pretty(&parts));
            }
            Ok(format::parts_in(lang, &parts))
        }
        Commands::Sim { sheet, open, operate, set, short, case } => {
            let mut options = sim_options_in(lang, open, operate, set, short)?;
            if let Some(case) = case {
                let id = resolve_sim_case_in(lang, &api.project()?, case)?;
                options["case_id"] = json!(id);
            }
            let result = api.simulate_op(sheet.as_deref(), options)?;
            if cli.json {
                return Ok(pretty(&result));
            }
            Ok(format::sim_op_in(lang, &result))
        }
        Commands::Reroute { sheet, net } => {
            let result = api.reroute(sheet.as_deref(), net)?;
            if cli.json {
                return Ok(pretty(&result));
            }
            Ok(format::reroute_in(lang, &result))
        }
        Commands::Arrange { sheet, channel } => {
            let result = api.arrange(sheet.as_deref(), *channel)?;
            if cli.json {
                return Ok(pretty(&result));
            }
            Ok(format::arrange_in(lang, &result))
        }
        Commands::Draft { file } => {
            let text = std::fs::read_to_string(file)
                .map_err(|e| CliError::Io(format!("{}: {e}", file.display())))?;
            let mut request: Value = serde_json::from_str(&text)
                .map_err(|e| CliError::Json(format!("{}: {e}", file.display())))?;
            let source = request["source_path"].as_str().ok_or_else(|| {
                let file = file.display();
                CliError::Json(tr!(lang, "{file}: source_path (元の図の場所) が必要です", "{file}: source_path (the location of the source drawing) is required."))
            })?;
            // 相対パスは依頼のファイルの場所から探す (アプリは別の場所で動いているため、絶対パスにして送る)
            let source = PathBuf::from(source);
            let source = if source.is_absolute() {
                source
            } else {
                file.parent().map(|d| d.join(&source)).unwrap_or(source)
            };
            request["source_path"] = json!(absolute(&source)?.display().to_string());
            let result = api.draft(request)?;
            if cli.json {
                return Ok(pretty(&result));
            }
            Ok(format::draft_in(lang, &result))
        }
        Commands::DraftCheck { source, ignore } => {
            let path = absolute(source)?.display().to_string();
            let result = api.draft_check(&path, ignore)?;
            let out = if cli.json { pretty(&result) } else { format::draft_check_in(lang, &result) };
            // 検算の失敗: つながりが違う (ok) か、札の旗が図枠からはみ出している (layout_ok)。layout_ok の無い古い返り値は問題なしとみなす
            if result["ok"].as_bool() == Some(true) && result["layout_ok"].as_bool() != Some(false) {
                Ok(out)
            } else {
                Err(CliError::CheckFailed(out))
            }
        }
        Commands::Verify { sheet } => {
            let report = api.verify(sheet.as_deref())?;
            if cli.json {
                return Ok(pretty(&report));
            }
            Ok(format::verification_in(lang, &report))
        }
        Commands::Export {
            kind,
            path,
            sheet,
            terminal,
            format,
            reports,
            no_cover,
        } => {
            if terminal.is_some() && !kind.takes_terminal() {
                let what = kind.label_in(lang);
                return Err(CliError::Usage(tr!(
                    lang,
                    "--terminal は terminal-chart / terminal-diagram でのみ使えます ({what} には指定できません)",
                    "--terminal works only with terminal-chart and terminal-diagram (not with: {what})."
                )));
            }
            let path = &absolute_string(path)?;
            let Some(report) = kind.report_kind() else {
                // 回路図の出力 (svg / pdf / pdf-book)
                if format.is_some() {
                    let what = kind.label_in(lang);
                    return Err(CliError::Usage(tr!(
                        lang,
                        "--format は帳票の出力形式です ({what} には指定できません)",
                        "--format is the output format of reports (not available for: {what})."
                    )));
                }
                let result = match kind {
                    ExportKind::PdfBook => {
                        api.export_pdf_book(path, &pdf_book_reports(reports, lang)?, !no_cover)?
                    }
                    _ => api.export(*kind, path, sheet.as_deref())?,
                };
                return Ok(if cli.json {
                    pretty(&result)
                } else {
                    format::exported_in(lang, *kind, &result)
                });
            };
            // 帳票はプロジェクト全体が対象。絞り込めるのは端子台単位だけ
            if sheet.is_some() && terminal.is_none() {
                return Err(CliError::Usage(
                    lang.pick(
                        "帳票はプロジェクト全体が対象です。対象を絞るには --terminal <参照記号> を指定してください (--sheet はその探索範囲)",
                        "Reports cover the whole project. To narrow a report, specify --terminal <reference> (--sheet limits where it is searched).",
                    )
                    .into(),
                ));
            }
            let entity_id = match terminal {
                Some(t) => Some(resolve_terminal(api, t, sheet.as_deref(), lang)?),
                None => None,
            };
            let fmt = format.unwrap_or_else(|| ReportFormat::for_path(path));
            let result = api.export_report(report, fmt, path, entity_id.as_deref())?;
            if cli.json {
                return Ok(pretty(&result));
            }
            Ok(format::exported_report_in(lang, *kind, fmt, &result))
        }
        Commands::Terminals { sheet } => {
            let list = api.terminals(sheet.as_deref())?;
            if cli.json {
                return Ok(pretty(&list));
            }
            Ok(format::terminals_in(lang, &list))
        }
        Commands::Save { path } => {
            let path = &absolute_string(path)?;
            let result = api.save(path)?;
            if cli.json {
                return Ok(pretty(&result));
            }
            Ok(format::saved_in(lang, &result))
        }
        Commands::Open { path, wire_layer } => {
            let path = &absolute_string(path)?;
            if path.to_lowercase().ends_with(".kicad_sch") {
                let result = api.import_kicad(path)?;
                if cli.json {
                    return Ok(pretty(&result));
                }
                return Ok(format::imported_in(lang, lang.pick("KiCad回路図", "KiCad schematic"), &result, path));
            }
            if path.to_lowercase().ends_with(".dxf") {
                let result = api.import_dxf(path, wire_layer)?;
                if cli.json {
                    return Ok(pretty(&result));
                }
                return Ok(format::imported_in(lang, "DXF", &result, path));
            }
            if !wire_layer.is_empty() {
                return Err(CliError::Usage(
                    lang.pick("--wire-layer は .dxf の読み込みでのみ使えます", "--wire-layer works only when opening a .dxf file.").into(),
                ));
            }
            let patch = api.open(path)?;
            if cli.json {
                return Ok(pretty(&patch));
            }
            Ok(format::opened_in(lang, &patch, path))
        }
        Commands::Renumber { sheet, mode, start, fixed } => {
            // 薄いクライアント: 採番ロジックはコア側。ここはCommandを組み立てて送るだけ
            let mut cmd = serde_json::json!({
                "type": "renumber_wires",
                "mode": mode.as_json(),
            });
            if let Some(start) = start {
                cmd["start"] = serde_json::json!(start);
            }
            if let Some(id) = sheet {
                cmd["sheet_id"] = Value::String(id.clone());
            }
            if !fixed.is_empty() {
                cmd["fixed"] = serde_json::json!(fixed);
            }
            let patches = api.exec(Value::Array(vec![cmd]))?;
            if cli.json {
                return Ok(pretty(&patches));
            }
            Ok(format::renumbered_in(lang, &patches))
        }
        Commands::Potentials => {
            let potentials = api.potentials()?;
            if cli.json {
                return Ok(pretty(&potentials));
            }
            Ok(format::potentials_in(lang, &potentials))
        }
        Commands::PotentialSet { sheet, id, kind, volts, pole, clear } => {
            let potential = (!clear).then(|| {
                let mut def = serde_json::json!({ "kind": kind });
                if let Some(volts) = volts {
                    def["nominal_v"] = serde_json::json!(volts);
                }
                if let Some(pole) = pole {
                    def["pole"] = serde_json::json!(pole);
                }
                def
            });
            let patches = api.exec(serde_json::json!([
                { "type": "set_potential", "sheet_id": sheet, "id": id, "potential": potential }
            ]))?;
            if cli.json {
                return Ok(pretty(&patches));
            }
            Ok(format::exec_result_in(lang, 1, &patches))
        }
        Commands::WireNumbering { preset, scope, through_terminal } => {
            // 省いた項目は、アプリの側の既定値になる
            let mut rule = match api.project()?["project"]["wire_numbering"].clone() {
                Value::Null => serde_json::json!({}),
                rule => rule,
            };
            if let Some(preset) = preset {
                for (key, value) in numbering_preset(preset) {
                    rule[key] = value;
                }
            }
            if let Some(scope) = scope {
                rule["scope"] = serde_json::json!(scope);
            }
            if let Some(through) = through_terminal {
                rule["through_terminal"] = serde_json::json!(through);
            }
            if preset.is_none() && scope.is_none() && through_terminal.is_none() {
                return Ok(match rule.as_object() {
                    Some(o) if !o.is_empty() || cli.json => pretty(&rule),
                    _ => lang.pick("線番の書式は既定 (連番) です。", "The wire number format is the default (sequential).").into(),
                });
            }
            let patches = api.exec(serde_json::json!([{ "type": "set_wire_numbering", "rule": rule }]))?;
            if cli.json {
                return Ok(pretty(&patches));
            }
            Ok(format::exec_result_in(lang, 1, &patches))
        }
        Commands::WireNumbers { duplicates } => {
            let list = wire_number_list(&api.project()?["project"], *duplicates);
            if cli.json {
                return Ok(pretty(&list));
            }
            Ok(format::wire_numbers_in(lang, &list))
        }
        Commands::WireNumberState { state, numbers, all } => {
            let list = wire_number_list(&api.project()?["project"], false);
            let rows = list.as_array().cloned().unwrap_or_default();
            if let Some(missing) = numbers.iter().find(|n| !rows.iter().any(|r| r["text"] == n.as_str())) {
                return Err(CliError::Usage(tr!(lang, "線番 {missing} はありません (madake wire-numbers で確認できます)", "Wire number {missing} does not exist (check with madake wire-numbers).")));
            }
            let ids: Vec<Value> = rows
                .iter()
                .filter(|r| *all || numbers.iter().any(|n| r["text"] == n.as_str()))
                .map(|r| r["id"].clone())
                .collect();
            if ids.is_empty() {
                return Err(CliError::Usage(lang.pick("線番がありません", "There are no wire numbers.").into()));
            }
            let count = ids.len();
            let patches = api.exec(serde_json::json!([
                { "type": "set_wire_number_state", "ids": ids, "state": state.as_json() }
            ]))?;
            if cli.json {
                return Ok(pretty(&patches));
            }
            Ok(format::wire_number_state_in(lang, &patches, count, state.label(lang)))
        }
        Commands::Exec { file } => {
            let text = std::fs::read_to_string(file)
                .map_err(|e| CliError::Io(format!("{}: {e}", file.display())))?;
            let commands: Value = serde_json::from_str(&text)
                .map_err(|e| CliError::Json(format!("{}: {e}", file.display())))?;
            let count = match commands.as_array() {
                Some(a) => a.len(),
                None => {
                    let file = file.display();
                    return Err(CliError::Json(tr!(
                        lang,
                        "{file}: Commandの配列 (JSON array) である必要があります",
                        "{file}: the file must contain an array of commands (JSON array)."
                    )))
                }
            };
            let patches = api.exec(commands)?;
            if cli.json {
                return Ok(pretty(&patches));
            }
            Ok(format::exec_result_in(lang, count, &patches))
        }
        Commands::Undo => {
            let patch = api.undo()?;
            if cli.json {
                return Ok(pretty(&patch));
            }
            Ok(format::history_result_in(
                lang,
                &patch,
                lang.pick("元に戻しました", "Undid the last edit"),
                lang.pick("元に戻せる操作がありません。", "There is nothing to undo."),
            ))
        }
        Commands::Redo => {
            let patch = api.redo()?;
            if cli.json {
                return Ok(pretty(&patch));
            }
            Ok(format::history_result_in(
                lang,
                &patch,
                lang.pick("やり直しました", "Redid the edit"),
                lang.pick("やり直せる操作がありません。", "There is nothing to redo."),
            ))
        }
    }
}

/// `--case` の名前か id から計算ケースの id を引く (プロジェクトのスナップショットの `sim_cases`)。
pub fn resolve_sim_case(snapshot: &Value, wanted: &str) -> Result<String, CliError> {
    resolve_sim_case_in(Lang::Ja, snapshot, wanted)
}

fn resolve_sim_case_in(lang: Lang, snapshot: &Value, wanted: &str) -> Result<String, CliError> {
    let cases = snapshot["project"]["sim_cases"].as_array().cloned().unwrap_or_default();
    let wanted = wanted.trim();
    for c in &cases {
        if c["id"].as_str() == Some(wanted) || c["name"].as_str().map(str::trim) == Some(wanted) {
            return Ok(c["id"].as_str().unwrap_or_default().to_string());
        }
    }
    let names: Vec<&str> = cases.iter().filter_map(|c| c["name"].as_str()).collect();
    let names = if names.is_empty() { lang.pick("なし", "none").to_string() } else { names.join(", ") };
    Err(CliError::Usage(tr!(
        lang,
        "計算ケース「{wanted}」がありません (あるケース: {names})",
        "Study case \"{wanted}\" does not exist (available cases: {names})."
    )))
}

/// `madake sim` の条件 (Link API の本文): 開路・操作・`--set REF.ATTR=VALUE`・`--short NET`。
pub fn sim_options(open: &[String], operate: &[String], set: &[String], short: &[String]) -> Result<Value, CliError> {
    sim_options_in(Lang::Ja, open, operate, set, short)
}

fn sim_options_in(lang: Lang, open: &[String], operate: &[String], set: &[String], short: &[String]) -> Result<Value, CliError> {
    let mut overrides = serde_json::Map::new();
    for item in set {
        let parsed = item.split_once('=').and_then(|(lhs, value)| {
            let (reference, attr) = lhs.split_once('.')?;
            let (reference, attr) = (reference.trim(), attr.trim());
            (!reference.is_empty() && !attr.is_empty()).then(|| (reference.to_string(), attr.to_string(), value.trim().to_string()))
        });
        let Some((reference, attr, value)) = parsed else {
            return Err(CliError::Usage(tr!(
                lang,
                "--set は 参照記号.属性=値 の形で書いてください (例: --set M1.current_a=40): {item}",
                "Write --set as REF.ATTR=VALUE (example: --set M1.current_a=40): {item}"
            )));
        };
        overrides
            .entry(reference)
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .expect("object")
            .insert(attr, json!(value));
    }
    Ok(json!({ "open_switches": open, "operated": operate, "overrides": overrides, "shorts": short }))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use serde_json::json;

    use super::*;

    /// `madake --version` shows the version of this build (the app's release version in an installer).
    /// `madake --version` は、このビルドのバージョンを表示する(インストーラーに同梱したものはアプリのリリースと同じ版)。
    #[test]
    fn version_flag_shows_the_build_version() {
        let expected = option_env!("MADAKE_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
        assert_eq!(VERSION, expected);
        let err = Cli::try_parse_from(["madake", "--version"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::DisplayVersion);
        assert_eq!(err.to_string().trim(), format!("madake {expected}"));
    }

    #[derive(Default)]
    struct FakeApi {
        calls: RefCell<Vec<String>>,
        netlist: Value,
        project: Value,
        health: Value,
        result: Value,
        terminals: Value,
    }

    impl FakeApi {
        fn calls(&self) -> Vec<String> {
            self.calls.borrow().clone()
        }
        fn record(&self, s: String) {
            self.calls.borrow_mut().push(s);
        }
    }

    impl LinkApi for FakeApi {
        fn health(&self) -> Result<Value, CliError> {
            self.record("health".into());
            Ok(self.health.clone())
        }
        fn project(&self) -> Result<Value, CliError> {
            self.record("project".into());
            Ok(self.project.clone())
        }
        fn verify(&self, sheet_id: Option<&str>) -> Result<Value, CliError> {
            self.record(format!("verify({sheet_id:?})"));
            Ok(json!({"diagnostics": [], "solve": {"state": "solved"}, "assumptions": []}))
        }
        fn parts(&self, query: Option<&str>, category: Option<&str>) -> Result<Value, CliError> {
            self.record(format!("parts({query:?}, {category:?})"));
            Ok(json!([]))
        }
        fn simulate_op(&self, sheet_id: Option<&str>, options: Value) -> Result<Value, CliError> {
            self.record(format!("simulate_op({sheet_id:?}, {options})"));
            Ok(json!({"voltage": 24.0, "nets": [], "components": [], "warnings": []}))
        }
        fn reroute(&self, sheet_id: Option<&str>, nets: &[String]) -> Result<Value, CliError> {
            self.record(format!("reroute({sheet_id:?}, {nets:?})"));
            Ok(self.result.clone())
        }
        fn arrange(&self, sheet_id: Option<&str>, channel_mm: Option<f64>) -> Result<Value, CliError> {
            self.record(format!("arrange({sheet_id:?}, {channel_mm:?})"));
            Ok(self.result.clone())
        }
        fn draft(&self, request: Value) -> Result<Value, CliError> {
            self.record(format!("draft({request})"));
            Ok(self.result.clone())
        }
        fn draft_check(&self, source_path: &str, ignore_references: &[String]) -> Result<Value, CliError> {
            self.record(format!("draft_check({source_path}, {ignore_references:?})"));
            Ok(self.result.clone())
        }
        fn connections(&self, filter: &[(&str, &str)]) -> Result<Value, CliError> {
            self.record(format!("connections({filter:?})"));
            Ok(self.result.clone())
        }
        fn net_order(&self, request: Value) -> Result<Value, CliError> {
            self.record(format!("net_order({request})"));
            Ok(self.result.clone())
        }
        fn netlist(&self, sheet_id: Option<&str>) -> Result<Value, CliError> {
            self.record(format!("netlist({sheet_id:?})"));
            Ok(self.netlist.clone())
        }
        fn potentials(&self) -> Result<Value, CliError> {
            self.record("potentials".into());
            Ok(self.result.clone())
        }
        fn exec(&self, commands: Value) -> Result<Value, CliError> {
            self.record(format!("exec({commands})"));
            Ok(self.result.clone())
        }
        fn undo(&self) -> Result<Value, CliError> {
            self.record("undo".into());
            Ok(self.result.clone())
        }
        fn redo(&self) -> Result<Value, CliError> {
            self.record("redo".into());
            Ok(self.result.clone())
        }
        fn save(&self, path: &str) -> Result<Value, CliError> {
            self.record(format!("save({path})"));
            Ok(json!({ "written": path }))
        }
        fn import_kicad(&self, path: &str) -> Result<Value, CliError> {
            self.record(format!("import_kicad({path})"));
            Ok(json!({"patch": {"revision": 1}, "report": {"symbols": 0, "wires": 0, "skipped": [], "warnings": []}}))
        }
        fn import_dxf(&self, path: &str, wire_layers: &[String]) -> Result<Value, CliError> {
            self.record(format!("import_dxf({path}, {wire_layers:?})"));
            Ok(json!({"patch": {"revision": 1}, "report": {"symbols": 1, "wires": 2, "skipped": ["HCR1 x1"], "warnings": []}}))
        }
        fn open(&self, path: &str) -> Result<Value, CliError> {
            self.record(format!("open({path})"));
            Ok(self.result.clone())
        }
        fn export(
            &self,
            kind: ExportKind,
            path: &str,
            sheet_id: Option<&str>,
        ) -> Result<Value, CliError> {
            self.record(format!("export({kind:?}, {path}, {sheet_id:?})"));
            // DXF / KiCadのエンドポイントは書き出し内訳も返す
            match kind {
                ExportKind::Dxf | ExportKind::Kicad => Ok(json!({
                    "written": path,
                    "report": {
                        "counts": {"wire": 2, "shape": 1},
                        "skipped": ["panel_outline x1: KiCadの回路図に対応するものが無い"],
                    }
                })),
                _ => Ok(json!({ "written": path })),
            }
        }
        fn terminals(&self, sheet_id: Option<&str>) -> Result<Value, CliError> {
            self.record(format!("terminals({sheet_id:?})"));
            Ok(self.terminals.clone())
        }
        fn export_report(
            &self,
            kind: ReportKind,
            format: ReportFormat,
            path: &str,
            entity_id: Option<&str>,
        ) -> Result<Value, CliError> {
            self.record(format!(
                "export_report({}, {}, {path}, {entity_id:?})",
                kind.as_json(),
                format.as_json()
            ));
            Ok(json!({ "written": path, "count": 3 }))
        }
        fn export_pdf_book(
            &self,
            path: &str,
            reports: &[ReportKind],
            cover: bool,
        ) -> Result<Value, CliError> {
            let names: Vec<&str> = reports.iter().map(|r| r.as_json()).collect();
            self.record(format!("export_pdf_book({path}, {names:?}, cover={cover})"));
            Ok(json!({ "written": path, "pages": 4 }))
        }
    }

    /// どのOSでも絶対パスになる、テスト用のファイルの場所。
    fn tmp(name: &str) -> String {
        std::env::temp_dir().join(name).display().to_string()
    }

    /// madake save, open and export send a relative path as the full path from the folder the command runs in.
    /// madake save・open・export は、相対パスをコマンドを実行したフォルダからの絶対パスにして送る。
    #[test]
    fn file_commands_send_relative_paths_as_absolute_paths() {
        let full = |name: &str| std::env::current_dir().unwrap().join(name).display().to_string();
        for (args, expected) in [
            (vec!["save", "a.mdkproj"], format!("save({})", full("a.mdkproj"))),
            (vec!["open", "a.mdkproj"], format!("open({})", full("a.mdkproj"))),
            (vec!["open", "a.kicad_sch"], format!("import_kicad({})", full("a.kicad_sch"))),
            (vec!["open", "a.dxf"], format!("import_dxf({}, [])", full("a.dxf"))),
            (vec!["export", "svg", "a.svg"], format!("export(Svg, {}, None)", full("a.svg"))),
            (vec!["export", "bom", "b.csv"], format!("export_report(bom, csv, {}, None)", full("b.csv"))),
            (
                vec!["export", "pdf-book", "c.pdf", "--reports", "bom"],
                format!("export_pdf_book({}, [\"bom\"], cover=true)", full("c.pdf")),
            ),
        ] {
            let api = FakeApi::default();
            let argv: Vec<&str> = std::iter::once("madake").chain(args).collect();
            run(&parse(&argv), &api).unwrap();
            assert_eq!(api.calls(), vec![expected]);
        }
    }

    fn parse(args: &[&str]) -> Cli {
        Cli::try_parse_from(args).expect("引数の解析")
    }

    fn snapshot() -> Value {
        json!({
            "revision": 3,
            "can_undo": false,
            "can_redo": false,
            "project": {
                "format_version": 1,
                "name": "P",
                "wire_parts": [],
                "sheets": [{
                    "id": "s1", "name": "Sheet1", "size": "A3", "orientation": "Landscape",
                    "entities": {}
                }]
            }
        })
    }

    /// The default port is 9310 and --json is off unless requested.
    /// 既定ポートは9310で、--jsonは指定しない限り無効。
    #[test]
    fn default_port_is_9310_and_json_is_off() {
        let cli = parse(&["madake", "status"]);
        assert_eq!(cli.port, DEFAULT_PORT);
        assert!(!cli.json);
    }

    /// --port and --json are global options and may appear after the subcommand.
    /// --portと--jsonはグローバルオプションで、サブコマンドの後にも書ける。
    #[test]
    fn port_and_json_are_global_options_after_subcommand() {
        let cli = parse(&["madake", "netlist", "--port", "19310", "--json"]);
        assert_eq!(cli.port, 19310);
        assert!(cli.json);
    }

    /// The export kind accepts the 'wire-list' spelling used in documentation.
    /// エクスポート種別はドキュメント表記どおりの'wire-list'を受け付ける。
    #[test]
    fn export_kind_accepts_wire_list_spelling() {
        let cli = parse(&["madake", "export", "wire-list", &tmp("w.csv")]);
        match cli.command {
            Commands::Export { kind, path, sheet, .. } => {
                assert_eq!(kind, ExportKind::WireList);
                assert_eq!(path, tmp("w.csv"));
                assert!(sheet.is_none());
            }
            _ => panic!("exportではない"),
        }
    }

    /// madake export pdf-book sends the reports listed with --reports, in that order, and asks for a cover by default.
    /// madake export pdf-book は --reports に並べた帳票をその順で送り、既定では表紙付きで依頼する。
    #[test]
    fn export_pdf_book_sends_the_requested_reports_in_order() {
        let api = FakeApi::default();
        let out = run(
            &parse(&[
                "madake",
                "export",
                "pdf-book",
                &tmp("book.pdf"),
                "--reports",
                "wire-list,terminal-chart",
            ]),
            &api,
        )
        .unwrap();
        assert_eq!(
            api.calls(),
            vec![
                format!("export_pdf_book({}, [\"wire-list\", \"terminal-chart\"], cover=true)", tmp("book.pdf"))
                    .to_string()
            ]
        );
        assert!(out.contains("図面一式PDF"), "{out}");
        assert!(out.contains("4 ページ"), "{out}");
    }

    /// --no-cover drops the cover page from the PDF book.
    /// --no-cover を付けると一括PDFから表紙が外れる。
    #[test]
    fn export_pdf_book_can_drop_the_cover() {
        let api = FakeApi::default();
        run(
            &parse(&["madake", "export", "pdf-book", &tmp("book.pdf"), "--no-cover", "--reports", "none"]),
            &api,
        )
        .unwrap();
        assert_eq!(
            api.calls(),
            vec![format!("export_pdf_book({}, [], cover=false)", tmp("book.pdf"))]
        );
    }

    /// Without --reports, madake export pdf-book attaches the nine default reports, in the same order as the dialog in the app.
    /// --reports を省くと、madake export pdf-book はアプリのダイアログと同じ順で、最初に選ばれている9種の帳票を付ける。
    #[test]
    fn export_pdf_book_attaches_the_default_reports() {
        let api = FakeApi::default();
        run(&parse(&["madake", "export", "pdf-book", &tmp("book.pdf")]), &api).unwrap();
        let all = [
            "wire-list", "terminal-chart", "terminal-diagram", "bom", "cable-list", "xref",
            "plc-io", "panel-placement", "panel-wiring",
        ];
        assert_eq!(
            api.calls(),
            vec![format!("export_pdf_book({}, {all:?}, cover=true)", tmp("book.pdf"))]
        );
    }

    /// `madake export load-table` and `protection-table` write the two protection reports.
    /// `madake export load-table` と `protection-table` は、保護の確認の2つの帳票を書き出す。
    #[test]
    fn export_writes_the_load_and_protection_tables() {
        let api = FakeApi::default();
        run(&parse(&["madake", "export", "load-table", &tmp("l.csv")]), &api).unwrap();
        run(&parse(&["madake", "export", "protection-table", &tmp("g.pdf")]), &api).unwrap();
        assert_eq!(
            api.calls(),
            vec![
                format!("export_report(load-table, csv, {}, None)", tmp("l.csv")),
                format!("export_report(protection-table, pdf, {}, None)", tmp("g.pdf")),
            ]
        );
    }

    /// --reports none together with a report name is refused before anything is written.
    /// --reports の none を帳票名と一緒に指定すると、何も書き出さずに断る。
    #[test]
    fn export_pdf_book_refuses_none_mixed_with_reports() {
        let api = FakeApi::default();
        let result = run(
            &parse(&["madake", "export", "pdf-book", &tmp("book.pdf"), "--reports", "none,bom"]),
            &api,
        );
        assert!(matches!(result, Err(CliError::Usage(_))));
        assert!(api.calls().is_empty());
    }

    fn terminal_list() -> Value {
        json!([
            {
                "entity_id": "2f4e0b9a-0000-4000-8000-00000000000a",
                "sheet_id": "2f4e0b9a-0000-4000-8000-000000000001",
                "sheet_name": "Sheet1",
                "reference": "TB1",
                "value": "",
                "terminal_count": 4,
                "poles": 4,
                "levels": 1,
                "jumpers": ""
            },
            {
                "entity_id": "2f4e0b9a-0000-4000-8000-00000000000b",
                "sheet_id": "2f4e0b9a-0000-4000-8000-000000000002",
                "sheet_name": "電源系統",
                "reference": "TB2",
                "value": "",
                "terminal_count": 8,
                "poles": 8,
                "levels": 1,
                "jumpers": "1-2"
            }
        ])
    }

    /// madake terminals lists the terminal blocks of the whole project, or of one sheet with --sheet.
    /// madake terminalsは図面全体の端子台を一覧し、--sheetでシートを絞れる。
    #[test]
    fn terminals_lists_blocks_and_forwards_sheet() {
        let api = FakeApi {
            terminals: terminal_list(),
            ..Default::default()
        };
        let out = run(&parse(&["madake", "terminals"]), &api).unwrap();
        assert_eq!(api.calls(), vec!["terminals(None)"]);
        assert!(out.contains("TB1"), "{out}");
        assert!(out.contains("8極"), "{out}");

        let api = FakeApi {
            terminals: terminal_list(),
            ..Default::default()
        };
        run(&parse(&["madake", "terminals", "--sheet", "s1"]), &api).unwrap();
        assert_eq!(api.calls(), vec![r#"terminals(Some("s1"))"#]);
    }

    /// madake export terminal-chart writes the whole project's chart, choosing CSV from the .csv extension.
    /// madake export terminal-chart は図面全体のチャートを、拡張子.csvからCSVと判断して書き出す。
    #[test]
    fn export_terminal_chart_defaults_to_csv_for_the_whole_project() {
        let api = FakeApi::default();
        let out = run(
            &parse(&["madake", "export", "terminal-chart", &tmp("tb.csv")]),
            &api,
        )
        .unwrap();
        assert_eq!(
            api.calls(),
            vec![format!("export_report(terminal-chart, csv, {}, None)", tmp("tb.csv"))]
        );
        assert!(out.contains("端子台チャート"), "{out}");
        assert!(out.contains("3 行"), "{out}");
    }

    /// A .pdf output path selects the PDF (framed drawing sheet) form of a report without asking for --format.
    /// 出力先が.pdfなら--format無しでも帳票のPDF(図枠付き図面シート)形式になる。
    #[test]
    fn export_report_picks_pdf_from_the_extension() {
        let api = FakeApi::default();
        let out = run(
            &parse(&["madake", "export", "xref-table", &tmp("x.pdf")]),
            &api,
        )
        .unwrap();
        assert_eq!(
            api.calls(),
            vec![format!("export_report(xref, pdf, {}, None)", tmp("x.pdf"))]
        );
        assert!(out.contains("3 ページ"), "{out}");
    }

    /// `madake export cable-list` writes the cable list report (CSV by default).
    /// `madake export cable-list` はケーブル一覧の帳票を書き出す (既定はCSV)。
    #[test]
    fn export_cable_list_writes_the_cable_list_report() {
        let api = FakeApi::default();
        run(&parse(&["madake", "export", "cable-list", &tmp("c.csv")]), &api).unwrap();
        assert_eq!(
            api.calls(),
            vec![format!("export_report(cable-list, csv, {}, None)", tmp("c.csv"))]
        );
    }

    /// `madake export harness`, `mark-tubes` and `wire-cut` write the three manufacturing outputs.
    /// `madake export harness`、`mark-tubes`、`wire-cut` は製造用の3帳票を書き出す。
    #[test]
    fn export_writes_the_manufacturing_outputs() {
        for kind in ["harness", "mark-tubes", "wire-cut"] {
            let api = FakeApi::default();
            let path = tmp("m.csv");
            run(&parse(&["madake", "export", kind, &path]), &api).unwrap();
            assert_eq!(api.calls(), vec![format!("export_report({kind}, csv, {path}, None)")]);
        }
    }

    /// --reports of madake export pdf-book accepts the protection reports and the manufacturing outputs.
    /// madake export pdf-book の --reports には、保護の確認の2帳票と製造用の3帳票も指定できる。
    #[test]
    fn export_pdf_book_binds_the_other_reports_on_request() {
        let api = FakeApi::default();
        let path = tmp("book.pdf");
        run(&parse(&["madake", "export", "pdf-book", &path, "--reports", "load-table,protection-table,harness,mark-tubes,wire-cut"]), &api).unwrap();
        let chosen = ["load-table", "protection-table", "harness", "mark-tubes", "wire-cut"];
        assert_eq!(api.calls(), vec![format!("export_pdf_book({path}, {chosen:?}, cover=true)")]);
    }

    /// `madake export panel-wiring` writes the panel wiring diagram report.
    /// `madake export panel-wiring` は盤内配線図の帳票を書き出す。
    #[test]
    fn export_panel_wiring_writes_the_panel_wiring_report() {
        let api = FakeApi::default();
        run(&parse(&["madake", "export", "panel-wiring", &tmp("p.pdf")]), &api).unwrap();
        assert_eq!(
            api.calls(),
            vec![format!("export_report(panel-wiring, pdf, {}, None)", tmp("p.pdf"))]
        );
    }

    /// --format wins over the file extension.
    /// --formatは拡張子より優先される。
    #[test]
    fn export_report_format_option_overrides_the_extension() {
        let api = FakeApi::default();
        run(
            &parse(&[
                "madake",
                "export",
                "wire-list",
                &tmp("w.out"),
                "--format",
                "pdf",
            ]),
            &api,
        )
        .unwrap();
        assert_eq!(
            api.calls(),
            vec![format!("export_report(wire-list, pdf, {}, None)", tmp("w.out"))]
        );
    }

    /// --terminal takes a reference designator (TB1) and looks its entity id up in the terminal list.
    /// --terminalは参照記号(TB1)を受け取り、端子台一覧からentity idを引く。
    #[test]
    fn export_terminal_diagram_resolves_a_reference_designator() {
        let api = FakeApi {
            terminals: terminal_list(),
            ..Default::default()
        };
        run(
            &parse(&[
                "madake",
                "export",
                "terminal-diagram",
                &tmp("d.pdf"),
                "--terminal",
                "tb2",
            ]),
            &api,
        )
        .unwrap();
        assert_eq!(
            api.calls(),
            vec![
                "terminals(None)".to_string(),
                format!("export_report(terminal-diagram, pdf, {}, Some(\"2f4e0b9a-0000-4000-8000-00000000000b\"))", tmp("d.pdf")),
            ]
        );
    }

    /// A --terminal value spelled as an entity id is sent as-is, with no lookup.
    /// --terminalにentity idを渡した場合は一覧を引かずそのまま送る。
    #[test]
    fn export_terminal_chart_accepts_an_entity_id_directly() {
        let api = FakeApi::default();
        run(
            &parse(&[
                "madake",
                "export",
                "terminal-chart",
                &tmp("tb.csv"),
                "--terminal",
                "2f4e0b9a-0000-4000-8000-00000000000a",
            ]),
            &api,
        )
        .unwrap();
        assert_eq!(
            api.calls(),
            vec![format!("export_report(terminal-chart, csv, {}, Some(\"2f4e0b9a-0000-4000-8000-00000000000a\"))", tmp("tb.csv"))]
        );
    }

    /// An unknown terminal reference stops with the list of terminal blocks that do exist.
    /// 存在しない端子台を指定した場合は、図面にある端子台の一覧を添えて中断する。
    #[test]
    fn export_reports_unknown_terminal_with_candidates() {
        let api = FakeApi {
            terminals: terminal_list(),
            ..Default::default()
        };
        let err = run(
            &parse(&[
                "madake",
                "export",
                "terminal-chart",
                &tmp("tb.csv"),
                "--terminal",
                "TB9",
            ]),
            &api,
        )
        .unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("TB9"), "{msg}");
        assert!(msg.contains("TB1"), "{msg}");
        assert!(msg.contains("TB2"), "{msg}");
    }

    /// --terminal is refused for reports that cover the whole project.
    /// 図面全体が対象の帳票に--terminalを付けると拒否する。
    #[test]
    fn export_rejects_terminal_option_on_other_reports() {
        let err = run(
            &parse(&[
                "madake",
                "export",
                "bom",
                &tmp("b.csv"),
                "--terminal",
                "TB1",
            ]),
            &FakeApi::default(),
        )
        .unwrap_err();
        assert!(matches!(err, CliError::Usage(_)), "{err:?}");
    }

    /// Reports always cover the whole project, so --sheet alone is refused and points at --terminal.
    /// 帳票は常に図面全体が対象のため、--sheetだけの指定は--terminalを案内して拒否する。
    #[test]
    fn export_rejects_sheet_only_narrowing_for_reports() {
        let err = run(
            &parse(&[
                "madake",
                "export",
                "terminal-chart",
                &tmp("tb.csv"),
                "--sheet",
                "s1",
            ]),
            &FakeApi::default(),
        )
        .unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("--terminal"), "{msg}");
    }

    /// --format is refused for schematic exports (svg/pdf/pdf-book), which are not reports.
    /// 帳票ではない回路図の出力(svg/pdf/pdf-book)に--formatを付けると拒否する。
    #[test]
    fn export_rejects_format_option_on_schematic_exports() {
        let err = run(
            &parse(&["madake", "export", "svg", &tmp("a.svg"), "--format", "pdf"]),
            &FakeApi::default(),
        )
        .unwrap_err();
        assert!(matches!(err, CliError::Usage(_)), "{err:?}");
    }

    /// madake status calls the health endpoint and the project snapshot.
    /// madake statusはヘルスチェックとプロジェクト概要を取得する。
    #[test]
    fn status_queries_health_and_project() {
        let api = FakeApi {
            health: json!({ "name": "MadakeCAD Link API", "version": 1 }),
            project: snapshot(),
            ..Default::default()
        };
        let out = run(&parse(&["madake", "status"]), &api).unwrap();
        assert_eq!(api.calls(), vec!["health", "project"]);
        assert!(out.contains("Sheet1"));
    }

    /// --json prints raw pretty-printed JSON for piping into jq and similar tools.
    /// --jsonはjq等へ渡せる整形JSONをそのまま出力する。
    #[test]
    fn json_flag_emits_raw_json() {
        let api = FakeApi {
            netlist: json!([{ "name": "N001", "pins": [], "wire_ids": [] }]),
            ..Default::default()
        };
        let out = run(&parse(&["madake", "netlist", "--json"]), &api).unwrap();
        let parsed: Value = serde_json::from_str(&out).expect("生JSON");
        assert_eq!(parsed[0]["name"], "N001");
    }

    /// madake net-order --order turns the shown numbers into terminals and sends one order command.
    /// madake net-orderの--orderは、表示の番号を端子に直して、接続順の指定コマンドを1件送ります。
    #[test]
    fn net_order_sends_the_terminals_in_the_new_order() {
        let api = FakeApi {
            result: json!({"custom": false, "terminals": [
                {"end": {"entity": "a", "pin": "1"}, "text": "R1:1"},
                {"end": {"entity": "b", "pin": "1"}, "text": "R2:1"},
                {"end": {"entity": "c", "pin": "1"}, "text": "R3:1"}], "connections": []}),
            ..Default::default()
        };
        run(&parse(&["madake", "net-order", "s", "w", "--order", "1,3,2"]), &api).unwrap();
        assert_eq!(
            api.calls()[1],
            r#"exec([{"ends":[{"entity":"a","pin":"1"},{"entity":"c","pin":"1"},{"entity":"b","pin":"1"}],"type":"set_net_sequence"}])"#
        );
    }

    /// madake net-order --order with a number that is not in the list fails without editing the drawing.
    /// madake net-orderの--orderに一覧にない番号を指定すると、図面を編集せずにエラーになります。
    #[test]
    fn net_order_refuses_a_number_outside_the_list() {
        let api = FakeApi { result: json!({"terminals": [{"end": {"entity": "a", "pin": "1"}}]}), ..Default::default() };
        for order in ["0", "2"] {
            let result = run(&parse(&["madake", "net-order", "s", "w", "--order", order]), &api);
            assert!(matches!(result, Err(CliError::Usage(_))), "{order}");
        }
        assert!(api.calls().iter().all(|c| !c.starts_with("exec")));
    }

    /// madake connections forwards only the filters given and prints each connection with its length and end treatments.
    /// madake connectionsは指定した絞り込みだけをAPIへ渡し、接続ごとの長さと端末処理を表示する。
    #[test]
    fn connections_forwards_the_filters_and_prints_a_table() {
        let api = FakeApi {
            result: json!({"connections": [
                {"from": "TB1:1", "to": "K1:13", "colors": ["red"], "sqs": [0.75], "cores": [], "length_m": 0.42,
                 "from_end": {"treatment": {"kind": "ferrule", "part_no": "F075"}, "source": "stored"}}
            ], "orphans": [{"from": "K3:13", "to": "X1:5"}]}),
            ..Default::default()
        };
        let out = run(&parse(&["madake", "connections", "--device", "TB1", "--net", "101"]), &api).unwrap();
        assert_eq!(api.calls(), vec![r#"connections([("device", "TB1"), ("net", "101")])"#]);
        for part in ["TB1:1", "K1:13", "0.42", "棒端子 F075", "接続がないデータ: 1 件"] {
            assert!(out.contains(part), "{part}: {out}");
        }
    }

    /// madake netlist forwards the --sheet option to the API.
    /// madake netlistは--sheetオプションをAPIへ引き渡す。
    #[test]
    fn netlist_forwards_sheet_option() {
        let api = FakeApi {
            netlist: json!([]),
            ..Default::default()
        };
        run(&parse(&["madake", "netlist", "--sheet", "abc"]), &api).unwrap();
        assert_eq!(api.calls(), vec![r#"netlist(Some("abc"))"#]);
    }

    /// madake sim --case accepts a study case's name or id and sends its id; an unknown case is refused with the names that exist.
    /// madake sim --case は計算ケースの名前か id を受けて id を送る。無いケースは、あるケースの名前を添えて断る。
    #[test]
    fn sim_resolves_a_case_name_to_its_id() {
        let mut snap = snapshot();
        snap["project"]["sim_cases"] = json!([{ "id": "c1", "name": "Motor max", "open_switches": [], "overrides": {}, "faults": [] }]);
        let api = FakeApi { project: snap, ..Default::default() };
        run(&parse(&["madake", "sim", "--case", "Motor max"]), &api).unwrap();
        let call = api.calls().into_iter().find(|c| c.starts_with("simulate_op")).unwrap();
        assert!(call.contains("\"case_id\":\"c1\""), "{call}");
        let err = run(&parse(&["madake", "sim", "--case", "nope"]), &api).unwrap_err();
        assert!(matches!(&err, CliError::Usage(m) if m.contains("Motor max")), "{err:?}");
    }

    /// madake sim sends the open switches, every --set REF.ATTR=VALUE as an attribute override and every --short as a net to short, in one request.
    /// madake sim は、開路のスイッチ、--set 参照記号.属性=値 の置き換え、--short の短絡ネットを1回の依頼にまとめて送る。
    #[test]
    fn sim_forwards_overrides_and_shorts() {
        let api = FakeApi::default();
        run(
            &parse(&[
                "madake", "sim", "--open", "SW1", "--set", "M1.current_a=40", "--set", "M1.v_min=20",
                "--set", "BT1.r_int_ohm=0.02", "--short", "P24,P12",
            ]),
            &api,
        )
        .unwrap();
        let call = &api.calls()[0];
        let body: Value = serde_json::from_str(call.trim_start_matches("simulate_op(None, ").trim_end_matches(')')).unwrap();
        assert_eq!(body["open_switches"], json!(["SW1"]));
        assert_eq!(body["overrides"]["M1"], json!({"current_a": "40", "v_min": "20"}));
        assert_eq!(body["overrides"]["BT1"]["r_int_ohm"], "0.02");
        assert_eq!(body["shorts"], json!(["P24", "P12"]));
    }

    /// madake sim --operate sends the listed devices as the ones to operate.
    /// madake sim --operate に並べた機器は、操作する機器として送られる。
    #[test]
    fn sim_forwards_operated_devices() {
        let api = FakeApi::default();
        run(&parse(&["madake", "sim", "--operate", "PB1,K1"]), &api).unwrap();
        let call = &api.calls()[0];
        let body: Value = serde_json::from_str(call.trim_start_matches("simulate_op(None, ").trim_end_matches(')')).unwrap();
        assert_eq!(body["operated"], json!(["PB1", "K1"]));
    }

    /// A --set without the REF.ATTR=VALUE shape is refused with an example of the right form, before anything is sent.
    /// 参照記号.属性=値 の形でない --set は、正しい形の例を添えて断られ、何も送られない。
    #[test]
    fn sim_refuses_a_malformed_set() {
        let api = FakeApi::default();
        for bad in ["M1=40", ".current_a=40", "M1.current_a"] {
            let err = run(&parse(&["madake", "sim", "--set", bad]), &api).unwrap_err();
            assert!(matches!(&err, CliError::Usage(m) if m.contains("--set M1.current_a=40")), "{bad}: {err:?}");
        }
        assert!(api.calls().is_empty());
    }

    /// madake export forwards kind, output path and optional sheet to the API.
    /// madake exportは種別・出力パス・シート指定をAPIへ引き渡す。
    #[test]
    fn export_forwards_kind_path_and_sheet() {
        let api = FakeApi::default();
        let out = run(
            &parse(&["madake", "export", "svg", &tmp("a.svg"), "--sheet", "s1"]),
            &api,
        )
        .unwrap();
        assert_eq!(api.calls(), vec![format!(r#"export(Svg, {}, Some("s1"))"#, tmp("a.svg"))]);
        assert!(out.contains(&tmp("a.svg")));
    }

    /// madake export dxf / kicad write one sheet through the DXF and KiCad endpoints (sheet selectable) and print the export breakdown: how many of each kind was written and what could not be written.
    /// madake export dxf / kicadはDXF・KiCadのエンドポイントでシート1枚を書き出し(シート指定可)、書き出した種別の件数と出せなかったものを表示する。
    #[test]
    fn export_dxf_and_kicad_forward_to_their_endpoints() {
        let api = FakeApi::default();
        let out = run(&parse(&["madake", "export", "dxf", &tmp("a.dxf")]), &api).unwrap();
        assert!(out.contains("DXF") && out.contains(&tmp("a.dxf")), "{out}");
        assert!(out.contains("wire 2") && out.contains("shape 1"), "{out}");
        assert!(out.contains("出せなかったもの: panel_outline x1"), "{out}");
        run(
            &parse(&["madake", "export", "kicad", &tmp("a.kicad_sch"), "--sheet", "s1"]),
            &api,
        )
        .unwrap();
        assert_eq!(
            api.calls(),
            vec![
                format!(r#"export(Dxf, {}, None)"#, tmp("a.dxf")),
                format!(r#"export(Kicad, {}, Some("s1"))"#, tmp("a.kicad_sch"))
            ]
        );
        assert_eq!(ExportKind::Dxf.path(), "/export/dxf");
        assert_eq!(ExportKind::Kicad.path(), "/export/kicad");
    }

    /// madake open with a .dxf file imports it through /import/dxf, passing --wire-layer, and prints the import summary; the extension is matched case-insensitively for KiCad too; --wire-layer is rejected for other files.
    /// madake openに.dxfを渡すと/import/dxfで読み込み(--wire-layerを引き渡す)、変換結果の要約を表示する。拡張子の大文字小文字はKiCadでも区別しない。他のファイルで--wire-layerを付けるとエラー。
    #[test]
    fn open_dxf_imports_with_wire_layers() {
        let api = FakeApi::default();
        run(&parse(&["madake", "open", &tmp("a.KICAD_SCH")]), &api).unwrap();
        assert_eq!(api.calls(), vec![format!("import_kicad({})", tmp("a.KICAD_SCH"))]);
        let out = run(
            &parse(&["madake", "open", &tmp("panel.DXF"), "--wire-layer", "WIRES,_MULTI_WIRE_1"]),
            &api,
        )
        .unwrap();
        assert_eq!(
            api.calls(),
            vec![
                format!("import_kicad({})", tmp("a.KICAD_SCH")),
                format!(r#"import_dxf({}, ["WIRES", "_MULTI_WIRE_1"])"#, tmp("panel.DXF"))
            ]
        );
        assert!(out.contains("DXF") && out.contains("HCR1 x1"), "{out}");
        let err = run(
            &parse(&["madake", "open", &tmp("a.mdkproj"), "--wire-layer", "WIRES"]),
            &api,
        )
        .unwrap_err();
        assert!(matches!(err, CliError::Usage(_)));
    }

    /// madake exec reads a JSON file containing a Command array and posts it to /commands.
    /// madake execはCommand配列のJSONファイルを読み、/commandsへ送信する。
    #[test]
    fn exec_posts_command_array_from_file() {
        let dir = std::env::temp_dir().join("madake-cli-test-exec");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("cmds.json");
        std::fs::write(
            &file,
            r#"[{"type":"add_sheet","name":"S2","size":"A3","orientation":"Landscape"}]"#,
        )
        .unwrap();
        let api = FakeApi {
            result: json!([{ "revision": 4, "ops": [{ "op": "sheet_added" }] }]),
            ..Default::default()
        };
        let out = run(&parse(&["madake", "exec", file.to_str().unwrap()]), &api).unwrap();
        let calls = api.calls();
        assert!(calls[0].starts_with("exec(["), "{calls:?}");
        assert!(calls[0].contains("add_sheet"));
        assert!(out.contains("1 件"));
        assert!(out.contains("revision 4"));
    }

    /// madake exec rejects JSON that is not an array, with a clear message.
    /// madake execは配列でないJSONを明確なメッセージで拒否する。
    #[test]
    fn exec_rejects_non_array_json() {
        let dir = std::env::temp_dir().join("madake-cli-test-exec");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("bad.json");
        std::fs::write(&file, r#"{"type":"add_sheet"}"#).unwrap();
        let err = run(
            &parse(&["madake", "exec", file.to_str().unwrap()]),
            &FakeApi::default(),
        )
        .unwrap_err();
        assert!(matches!(err, CliError::Json(_)), "{err:?}");
    }

    /// A missing input file is reported as a file error, not a panic.
    /// 入力ファイルが無い場合はパニックせずファイルエラーとして報告する。
    #[test]
    fn exec_reports_missing_file() {
        let err = run(
            &parse(&["madake", "exec", "/nonexistent/madake-cli/none.json"]),
            &FakeApi::default(),
        )
        .unwrap_err();
        assert!(matches!(err, CliError::Io(_)), "{err:?}");
    }

    /// madake renumber numbers every sheet from 1 in top-up mode unless told otherwise.
    /// madake renumberは既定でプロジェクト全体を1から追い番で採番する。
    #[test]
    fn renumber_defaults_to_whole_project_append_from_one() {
        let api = FakeApi {
            result: json!([{ "revision": 5, "ops": [{ "op": "entity_upserted" }] }]),
            ..Default::default()
        };
        let out = run(&parse(&["madake", "renumber"]), &api).unwrap();
        let calls = api.calls();
        let sent: Value = serde_json::from_str(
            calls[0].trim_start_matches("exec(").trim_end_matches(')'),
        )
        .expect("送信したCommand");
        assert_eq!(
            sent,
            json!([{ "type": "renumber_wires", "mode": "append" }])
        );
        assert!(out.contains("線番を採番しました"), "{out}");
    }

    /// madake renumber passes the target sheet, the numbering mode and the start number through.
    /// madake renumberは対象シート・採番方式・開始番号をそのままコマンドへ載せる。
    #[test]
    fn renumber_forwards_sheet_mode_and_start() {
        let api = FakeApi {
            result: json!([{ "revision": 6, "ops": [] }]),
            ..Default::default()
        };
        run(
            &parse(&[
                "madake",
                "renumber",
                "--sheet",
                "s1",
                "--mode",
                "renumber",
                "--start",
                "100",
            ]),
            &api,
        )
        .unwrap();
        let calls = api.calls();
        let sent: Value = serde_json::from_str(
            calls[0].trim_start_matches("exec(").trim_end_matches(')'),
        )
        .expect("送信したCommand");
        assert_eq!(
            sent,
            json!([{ "type": "renumber_wires", "sheet_id": "s1", "mode": "renumber", "start": 100 }])
        );
    }

    /// madake renumber sends the wire numbers given with --fixed, separated by spaces or commas, so they stay unchanged.
    /// madake renumberは--fixedに空白かカンマで区切って指定した線番を、変えない線番としてコマンドへ載せる。
    #[test]
    fn renumber_forwards_the_fixed_numbers() {
        let api = FakeApi { result: json!([]), ..Default::default() };
        run(&parse(&["madake", "renumber", "--fixed", "100", "101,102"]), &api).unwrap();
        let calls = api.calls();
        let sent: Value = serde_json::from_str(calls[0].trim_start_matches("exec(").trim_end_matches(')'))
            .expect("送信したCommand");
        assert_eq!(
            sent,
            json!([{ "type": "renumber_wires", "mode": "append", "fixed": ["100", "101", "102"] }])
        );
    }

    /// madake renumber says so when every net already had a wire number.
    /// madake renumberは全ネットが採番済みで変更が無かったことを伝える。
    #[test]
    fn renumber_reports_when_nothing_changed() {
        let api = FakeApi {
            result: json!([{ "revision": 7, "ops": [] }]),
            ..Default::default()
        };
        let out = run(&parse(&["madake", "renumber"]), &api).unwrap();
        assert!(out.contains("線番の変更はありません"), "{out}");
    }

    /// madake reroute sends no sheet and no net names unless told, so the app reroutes the first sheet's nets.
    /// madake rerouteは指定が無ければシートもネット名も送らず、アプリが先頭シートの全ネットを引き直す。
    #[test]
    fn reroute_defaults_to_no_sheet_and_no_nets() {
        let api = FakeApi {
            result: json!({"rerouted": ["N1"], "unchanged": [], "before": {"crossings": 2, "label_overlaps": 0, "symbol_overlaps": 0, "off_grid": 0},
                "after": {"crossings": 0, "label_overlaps": 0, "symbol_overlaps": 0, "off_grid": 0}, "wire_length_mm": {"before": 120.0, "after": 80.0}}),
            ..Default::default()
        };
        let out = run(&parse(&["madake", "reroute"]), &api).unwrap();
        assert_eq!(api.calls(), vec!["reroute(None, [])".to_string()]);
        assert!(out.contains("N1") && out.contains("120") && out.contains("80"), "{out}");
    }

    /// madake reroute passes the sheet and every repeated --net through, in order.
    /// madake rerouteは--sheetと、繰り返し指定した--netを順番どおりに送る。
    #[test]
    fn reroute_forwards_the_sheet_and_repeated_nets() {
        let api = FakeApi { result: json!({"rerouted": [], "unchanged": []}), ..Default::default() };
        run(&parse(&["madake", "reroute", "--sheet", "s1", "--net", "N1", "--net", "GND"]), &api).unwrap();
        assert_eq!(api.calls(), vec![r#"reroute(Some("s1"), ["N1", "GND"])"#.to_string()]);
    }

    /// madake reroute --json prints the reply as it came, and the human output lists the nets left unchanged with their reasons.
    /// madake reroute --json は返事をそのまま出し、通常の出力は引き直さなかったネットを理由つきで並べる。
    #[test]
    fn reroute_prints_json_or_a_human_summary() {
        let reply = json!({"rerouted": [], "unchanged": [{"net": "GND", "reason": "no route found; the old wires are kept"}]});
        let api = FakeApi { result: reply.clone(), ..Default::default() };
        let raw = run(&parse(&["madake", "reroute", "--json"]), &api).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&raw).unwrap(), reply);
        let out = run(&parse(&["madake", "reroute"]), &api).unwrap();
        assert!(out.contains("GND") && out.contains("no route found"), "{out}");
    }

    /// madake arrange sends the sheet and the channel width only when given.
    /// madake arrangeは、シートと通り道の幅を指定されたときだけ送る。
    #[test]
    fn arrange_sends_only_what_was_given() {
        let api = FakeApi { result: json!({"moved": 0}), ..Default::default() };
        run(&parse(&["madake", "arrange"]), &api).unwrap();
        run(&parse(&["madake", "arrange", "--sheet", "S", "--channel", "10"]), &api).unwrap();
        assert_eq!(
            api.calls(),
            vec!["arrange(None, None)".to_string(), r#"arrange(Some("S"), Some(10.0))"#.to_string()]
        );
    }

    /// madake draft reads the request file, turns a relative source_path into an absolute one next to the file, and prints a summary or the raw reply.
    /// madake draftは依頼のJSONを読み、相対の元の図の場所を依頼のファイルの隣からの絶対パスにして送り、要約か生の返り値を出す。
    #[test]
    fn draft_sends_the_request_with_an_absolute_source_path() {
        let dir = std::env::temp_dir().join(format!("madake-cli-draft-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("request.json");
        std::fs::write(&file, r#"{"source_path": "src/big.mdkproj", "name": "A", "columns": [["U1"]]}"#).unwrap();
        let reply = json!({"sheet_id": "S1", "units": 1, "pins": 3, "wired": ["N1"], "tagged": [{"net": "J7.2", "pins": 1}],
            "marked": {"power": 1, "ground": 2}, "labelled": [], "skipped_pins": [{"reference": "U1", "pin": "9", "reason": "net has one pin"}],
            "metrics": {"crossings": 0, "label_overlaps": 0, "symbol_overlaps": 0, "off_grid": 0}});
        let api = FakeApi { result: reply.clone(), ..Default::default() };
        let path = file.to_str().unwrap();
        let out = run(&parse(&["madake", "draft", path]), &api).unwrap();
        assert!(out.contains("S1") && out.contains("J7.2") && out.contains("U1.9"), "{out}");
        let raw = run(&parse(&["madake", "draft", path, "--json"]), &api).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&raw).unwrap(), reply);
        let sent = api.calls()[0].clone();
        // 送ったJSONを読み直して比べる (Windowsのパスは区切りの\がJSONの中で\\になるため、文字列のままでは比べられない)
        let body = sent.strip_prefix("draft(").and_then(|s| s.strip_suffix(')')).expect("draft(...)の形");
        let body: Value = serde_json::from_str(body).expect("送った依頼はJSON");
        let expected = dir.join("src/big.mdkproj");
        assert!(expected.is_absolute(), "{}", expected.display());
        assert_eq!(body["source_path"], json!(expected.display().to_string()), "{sent}");
        assert_eq!(body["columns"], json!([["U1"]]), "{sent}");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// madake draft sends the spacers of the request file's columns on to the app unchanged.
    /// madake draftは、依頼のファイルの列にある隙間の項目をそのままアプリへ送る。
    #[test]
    fn draft_sends_the_column_spacers_on() {
        let dir = std::env::temp_dir().join(format!("madake-cli-draft-gap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("request.json");
        std::fs::write(&file, r#"{"source_path": "/abs/s.mdkproj", "name": "A", "columns": [["U1"], [{"gap_mm": 30}, "U2"]]}"#).unwrap();
        let api = FakeApi { result: json!({"sheet_id": "S1", "units": 2, "pins": 1, "wired": [], "tagged": [], "marked": {"power": 0, "ground": 0}, "labelled": [], "skipped_pins": [], "metrics": {}}), ..Default::default() };
        run(&parse(&["madake", "draft", file.to_str().unwrap()]), &api).unwrap();
        let sent = api.calls()[0].clone();
        assert!(sent.contains(r#""columns":[["U1"],[{"gap_mm":30},"U2"]]"#), "{sent}");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// madake draft sends the title_block of the request file on to the app unchanged.
    /// madake draftは、依頼のファイルにある title_block をそのままアプリへ送る。
    #[test]
    fn draft_sends_the_title_block_on() {
        let dir = std::env::temp_dir().join(format!("madake-cli-draft-tb-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("request.json");
        std::fs::write(&file, r#"{"source_path": "/abs/s.mdkproj", "name": "A", "columns": [["U1"]], "title_block": {"company": "Example Works", "drawing_no": "EX-1"}}"#).unwrap();
        let api = FakeApi { result: json!({"sheet_id": "S1", "units": 1, "pins": 1, "wired": [], "tagged": [], "marked": {"power": 0, "ground": 0}, "labelled": [], "skipped_pins": [], "metrics": {}}), ..Default::default() };
        run(&parse(&["madake", "draft", file.to_str().unwrap()]), &api).unwrap();
        let sent = api.calls()[0].clone();
        assert!(sent.contains(r#""title_block":{"company":"Example Works","drawing_no":"EX-1"}"#), "{sent}");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// madake draft refuses a request file that is missing, is not JSON, or has no source_path, without calling the app.
    /// madake draftは、依頼のファイルが無い・JSONでない・元の図の場所が無いときは、アプリを呼ばずに断る。
    #[test]
    fn draft_refuses_a_bad_request_file() {
        let api = FakeApi::default();
        assert!(run(&parse(&["madake", "draft", "/nonexistent/request.json"]), &api).is_err());
        let dir = std::env::temp_dir().join(format!("madake-cli-draft-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("r.json");
        std::fs::write(&file, "not json").unwrap();
        assert!(run(&parse(&["madake", "draft", file.to_str().unwrap()]), &api).is_err());
        std::fs::write(&file, r#"{"name": "A"}"#).unwrap();
        assert!(run(&parse(&["madake", "draft", file.to_str().unwrap()]), &api).is_err());
        assert!(api.calls().is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// madake draft-check sends an absolute path and the repeated --ignore references, and succeeds when the sheets match.
    /// madake draft-checkは絶対パスと繰り返した--ignoreの参照記号を送り、合っていれば成功で終わる。
    #[test]
    fn draft_check_sends_the_path_and_the_ignored_references() {
        let api = FakeApi { result: json!({"ok": true, "source_nets": 6, "matched": 6}), ..Default::default() };
        // どのOSでも絶対パスになる場所 (/tmp/... はWindowsではドライブ名が無く、絶対パスではない)
        let source = std::env::temp_dir().join("src.mdkproj").display().to_string();
        let out = run(&parse(&["madake", "draft-check", &source, "--ignore", "J7", "--ignore", "TB1"]), &api).unwrap();
        assert!(out.contains("合っています") && out.contains('6'), "{out}");
        assert_eq!(api.calls(), vec![format!(r#"draft_check({source}, ["J7", "TB1"])"#)]);
        run(&parse(&["madake", "draft-check", "rel.mdkproj"]), &api).unwrap();
        let sent = api.calls()[1].clone();
        let path = sent.strip_prefix("draft_check(").and_then(|s| s.strip_suffix(", [])")).expect("draft_check(パス, [])の形");
        assert!(std::path::Path::new(path).is_absolute() && path.ends_with("rel.mdkproj"), "{sent}");
    }

    /// madake draft-check fails (non-zero exit) when the sheets do not match, and the error carries the report with the problem pins.
    /// madake draft-checkは、合っていないと失敗 (終了コード0以外) になり、エラーに問題のピンを書いた結果を持つ。
    #[test]
    fn draft_check_fails_when_the_sheets_do_not_match() {
        let reply = json!({"ok": false, "source_nets": 2, "matched": 1,
            "missing_pins": [{"reference": "U3", "pin": "4", "source_net": "P24X"}], "extra_pins": [],
            "split": [{"source_net": "SIG_A", "parts": [["U1:3"], ["U2:3", "U4:1"]]}], "merged": []});
        let api = FakeApi { result: reply.clone(), ..Default::default() };
        match run(&parse(&["madake", "draft-check", "/tmp/src.mdkproj"]), &api) {
            Err(CliError::CheckFailed(report)) => {
                assert!(report.contains("合っていません") && report.contains("U3.4") && report.contains("SIG_A"), "{report}");
            }
            other => panic!("検算の失敗になるはず: {other:?}"),
        }
        match run(&parse(&["madake", "draft-check", "/tmp/src.mdkproj", "--json"]), &api) {
            Err(CliError::CheckFailed(report)) => assert_eq!(serde_json::from_str::<Value>(&report).unwrap(), reply),
            other => panic!("検算の失敗になるはず: {other:?}"),
        }
    }

    /// madake draft-check also fails when the connections match but a tag flag leaves the frame, and the report lists the sheet, the net and the excess.
    /// madake draft-checkは、つながりが合っていても札の旗が図枠からはみ出していると失敗になり、結果にシート・ネット・はみ出し量を書く。
    #[test]
    fn draft_check_fails_when_a_tag_leaves_the_frame() {
        let reply = json!({"ok": true, "layout_ok": false, "source_nets": 2, "matched": 2,
            "missing_pins": [], "extra_pins": [], "split": [], "merged": [],
            "tags_outside": [{"sheet": "Main", "net": "SIG_A", "excess_mm": 12.3}]});
        let api = FakeApi { result: reply.clone(), ..Default::default() };
        match run(&parse(&["madake", "draft-check", "/tmp/src.mdkproj"]), &api) {
            Err(CliError::CheckFailed(report)) => {
                assert!(report.contains("Main") && report.contains("SIG_A") && report.contains("12.3"), "{report}");
            }
            other => panic!("検算の失敗になるはず: {other:?}"),
        }
        match run(&parse(&["madake", "draft-check", "/tmp/src.mdkproj", "--json"]), &api) {
            Err(CliError::CheckFailed(report)) => assert_eq!(serde_json::from_str::<Value>(&report).unwrap(), reply),
            other => panic!("検算の失敗になるはず: {other:?}"),
        }
    }

    /// madake draft sends planned_sheets from the request file unchanged.
    /// madake draftは、依頼のファイルにある planned_sheets をそのまま送る。
    #[test]
    fn draft_sends_planned_sheets() {
        let dir = std::env::temp_dir().join(format!("madake-cli-draft-planned-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("request.json");
        std::fs::write(&file, r#"{"source_path": "/tmp/big.mdkproj", "name": "A", "columns": [["U1"]], "planned_sheets": ["A", "Cabinet B"]}"#).unwrap();
        let api = FakeApi { result: json!({"sheet_id": "S1"}), ..Default::default() };
        run(&parse(&["madake", "draft", file.to_str().unwrap()]), &api).unwrap();
        let sent = api.calls()[0].clone();
        assert!(sent.contains(r#""planned_sheets":["A","Cabinet B"]"#), "{sent}");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// madake draft sends the object form of planned_sheets (name, units, pins) from the request file unchanged, next to plain names.
    /// madake draftは、依頼のファイルにある planned_sheets の機器つきの形 (name・units・pins) を、名前だけの項目と並べたままそのまま送る。
    #[test]
    fn draft_sends_planned_sheet_objects() {
        let dir = std::env::temp_dir().join(format!("madake-cli-draft-planned-obj-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("request.json");
        std::fs::write(
            &file,
            r#"{"source_path": "/tmp/big.mdkproj", "name": "A", "columns": [["U1"]], "planned_sheets": ["Loose", {"name": "B", "units": ["U2"], "pins": {"U2": ["3"]}}]}"#,
        )
        .unwrap();
        let api = FakeApi { result: json!({"sheet_id": "S1"}), ..Default::default() };
        run(&parse(&["madake", "draft", file.to_str().unwrap()]), &api).unwrap();
        let sent = api.calls()[0].clone();
        assert!(sent.contains(r#""planned_sheets":["Loose",{"name":"B","pins":{"U2":["3"]},"units":["U2"]}]"#), "{sent}");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// madake undo tells the user when there is nothing to undo.
    /// madake undoは戻す操作が無いことをユーザーに伝える。
    #[test]
    fn undo_reports_empty_history() {
        let api = FakeApi {
            result: Value::Null,
            ..Default::default()
        };
        let out = run(&parse(&["madake", "undo"]), &api).unwrap();
        assert_eq!(api.calls(), vec!["undo"]);
        assert!(out.contains("元に戻せる操作がありません"));
    }

    /// madake redo reports the new document revision on success.
    /// madake redoは成功時に新しいドキュメントrevisionを報告する。
    #[test]
    fn redo_reports_revision() {
        let api = FakeApi {
            result: json!({ "revision": 9, "ops": [] }),
            ..Default::default()
        };
        let out = run(&parse(&["madake", "redo"]), &api).unwrap();
        assert!(out.contains("revision 9"));
    }

    /// madake save/open report the file path they acted on.
    /// madake save/openは対象のファイルパスを報告する。
    #[test]
    fn save_and_open_report_path() {
        let api = FakeApi {
            result: json!({ "revision": 1, "ops": [] }),
            ..Default::default()
        };
        assert!(run(&parse(&["madake", "save", &tmp("a.mdkproj")]), &api)
            .unwrap()
            .contains(&tmp("a.mdkproj")));
        assert!(run(&parse(&["madake", "open", &tmp("b.mdkproj")]), &api)
            .unwrap()
            .contains(&tmp("b.mdkproj")));
    }

    /// madake renumber --mode except-manual, new and all send the matching numbering mode.
    /// madake renumberの--modeは、except-manual・new・allをそれぞれの採番方式としてコマンドへ載せる。
    #[test]
    fn renumber_accepts_the_new_mode_names() {
        for (written, sent) in [("except-manual", "except_manual"), ("new", "append"), ("all", "renumber")] {
            let api = FakeApi { result: json!([]), ..Default::default() };
            run(&parse(&["madake", "renumber", "--mode", written]), &api).unwrap();
            let call = api.calls()[0].clone();
            assert!(call.contains(&format!("\"mode\":\"{sent}\"")), "{call}");
        }
    }

    fn numbered_project() -> Value {
        json!({ "revision": 1, "project": {
            "sheets": [{ "entities": { "w1": { "number": "a" }, "w2": { "number": "a" }, "w3": { "number": "b" } } }],
            "wire_numbers": {
                "a": { "id": "a", "text": "10", "state": "auto", "seq": 1 },
                "b": { "id": "b", "text": "9", "state": "issued", "seq": 2 },
                "c": { "id": "c", "text": "10", "state": "manual", "seq": 3 }
            }
        } })
    }

    /// madake potentials lists each net with its potential and supply, followed by the potential conflicts.
    /// madake potentialsはネットごとの電位と供給元を並べ、続けて電位の食い違いを出す。
    #[test]
    fn potentials_are_listed_with_conflicts() {
        let result = json!({
            "nets": [{"name": "R", "kind": "ac", "pole": "l1", "nominal_v": 200.0, "system": "ac3", "supplies": ["G1"], "origin": "supply"}],
            "conflicts": [{"message": "ネット「P」の電位が一致しません"}],
        });
        let api = FakeApi { result, ..Default::default() };
        let out = run(&parse(&["madake", "potentials"]), &api).unwrap();
        for word in ["R", "交流", "L1", "200 V", "三相", "G1", "電位が一致しません"] {
            assert!(out.contains(word), "{word}: {out}");
        }
    }

    /// madake potential-set sends one set_potential command, and --clear sends a null potential.
    /// madake potential-setはset_potentialコマンドを1つ送り、--clearは指定を消す内容を送る。
    #[test]
    fn potential_set_sends_the_command() {
        let api = FakeApi { result: json!([]), ..Default::default() };
        run(&parse(&["madake", "potential-set", "s", "e", "--kind", "dc", "--volts", "-15", "--pole", "minus"]), &api).unwrap();
        run(&parse(&["madake", "potential-set", "s", "e", "--clear"]), &api).unwrap();
        let calls = api.calls();
        assert!(calls[0].contains(r#""potential":{"kind":"dc","nominal_v":-15.0,"pole":"minus"}"#), "{calls:?}");
        assert!(calls[1].contains(r#""potential":null"#), "{calls:?}");
    }

    /// madake wire-numbering with a preset sends the saved rule with that preset, and without options it only shows the rule.
    /// madake wire-numberingは、型を指定すると保存済みの書式に型を反映して送り、指定が無ければ表示だけにする。
    #[test]
    fn wire_numbering_sends_the_rule() {
        let project = json!({ "revision": 1, "project": { "sheets": [], "wire_numbering": { "start": 101 } } });
        let api = FakeApi { project: project.clone(), result: json!([]), ..Default::default() };
        let shown = run(&parse(&["madake", "wire-numbering"]), &api).unwrap();
        assert!(shown.contains("101") && !api.calls().iter().any(|c| c.starts_with("exec(")), "{shown}");
        run(&parse(&["madake", "wire-numbering", "--preset", "per-connection", "--through-terminal", "change"]), &api).unwrap();
        let call = api.calls().into_iter().find(|c| c.starts_with("exec(")).unwrap();
        let sent: Value = serde_json::from_str(call.trim_start_matches("exec(").trim_end_matches(')')).unwrap();
        assert_eq!(
            sent,
            json!([{ "type": "set_wire_numbering", "rule": { "start": 101, "scope": "connection",
                "format": [{ "type": "counter", "digits": 1 }], "reset": "project", "through_terminal": "change" } }])
        );
    }

    /// With --json, an answer that has nothing to show is still JSON: null for a wire without a connection, {} for the default wire number format.
    /// --jsonでは、表示する内容がないときもJSONで返す。接続のない配線はnull、既定の線番の書式は{}になる。
    #[test]
    fn json_output_stays_json_when_there_is_nothing_to_show() {
        let api = FakeApi { project: json!({ "project": { "sheets": [] } }), result: Value::Null, ..Default::default() };
        assert_eq!(run(&parse(&["madake", "--json", "net-order", "s", "w"]), &api).unwrap().trim(), "null");
        assert_eq!(run(&parse(&["madake", "--json", "wire-numbering"]), &api).unwrap().trim(), "{}");
        assert!(run(&parse(&["madake", "net-order", "s", "w"]), &api).unwrap().contains("つながっていません"));
    }

    /// madake wire-numbers counts the connections that hold a number of their own.
    /// madake wire-numbersは、接続が持つ番号の接続の件数も表示する。
    #[test]
    fn wire_numbers_count_connections() {
        let mut project = numbered_project();
        project["project"]["connection_data"] = json!([{ "key": {}, "data": { "number": "c" } }]);
        let api = FakeApi { project, ..Default::default() };
        let out = run(&parse(&["madake", "wire-numbers"]), &api).unwrap();
        assert_eq!(out.matches("接続 1 件").count(), 1, "{out}");
    }

    /// madake wire-numbers lists the numbers in numeric order with their state and wire count, and --duplicates keeps only repeated texts.
    /// madake wire-numbersは線番を数の順に状態と配線の本数を添えて並べ、--duplicatesは同じ文字が2つ以上あるものだけにする。
    #[test]
    fn wire_numbers_are_listed_with_states() {
        let api = FakeApi { project: numbered_project(), ..Default::default() };
        let out = run(&parse(&["madake", "wire-numbers"]), &api).unwrap();
        let at = |text: &str| out.find(text).unwrap_or_else(|| panic!("{text}: {out}"));
        assert!(at("確定") < at("自動") && at("自動") < at("手動"), "{out}");
        let out = run(&parse(&["madake", "wire-numbers", "--duplicates"]), &api).unwrap();
        assert!(!out.contains("確定") && out.contains("手動"), "{out}");
    }

    /// madake wire-number-state changes the chosen numbers, or all of them with --all, and refuses a number that does not exist.
    /// madake wire-number-stateは指定した線番 (--allですべて) の状態を変え、無い線番は断る。
    #[test]
    fn wire_number_state_sends_the_chosen_ids() {
        for (args, ids) in [(vec!["10"], json!(["a", "c"])), (vec!["--all"], json!(["b", "a", "c"]))] {
            let api = FakeApi { project: numbered_project(), ..Default::default() };
            let mut line = vec!["madake", "wire-number-state", "issued"];
            line.extend(args);
            run(&parse(&line), &api).unwrap();
            let call = api.calls().into_iter().find(|c| c.starts_with("exec(")).unwrap();
            let sent: Value = serde_json::from_str(call.trim_start_matches("exec(").trim_end_matches(')')).unwrap();
            assert_eq!(sent, json!([{ "type": "set_wire_number_state", "ids": ids, "state": "issued" }]));
        }
        let api = FakeApi { project: numbered_project(), ..Default::default() };
        assert!(run(&parse(&["madake", "wire-number-state", "issued", "99"]), &api).is_err());
    }

    /// madake renumber lists the existing numbers it changed and the other sheets it wrote on, and says nothing about either when it only added numbers.
    /// madake renumberは、付いていた番号のうち変えたものと、番号を書いたほかのシートを表示する。番号を追加しただけなら、どちらも表示しない。
    #[test]
    fn renumber_lists_the_changed_numbers() {
        let patch = |renumbered: Value| json!([{ "revision": 5, "ops": [{ "op": "entity_upserted" }], "renumbered": renumbered }]);
        let api = FakeApi {
            result: patch(json!({"changed": [{"old": "9", "new": "8"}, {"old": "10", "new": "8"}], "other_sheets": ["入出力", "S3"]})),
            ..Default::default()
        };
        let out = run(&parse(&["madake", "renumber"]), &api).unwrap();
        assert!(out.contains("変更した既存の線番 2 件: 9 -> 8, 10 -> 8"), "{out}");
        assert!(out.contains("線番を書いたほかのシート: 入出力, S3"), "{out}");
        let api = FakeApi { result: patch(Value::Null), ..Default::default() };
        let out = run(&parse(&["madake", "renumber"]), &api).unwrap();
        assert!(!out.contains("既存の線番") && !out.contains("ほかのシート"), "{out}");
    }

    /// madake renumber does not claim zero wires when it numbered connections instead of whole nets.
    /// madake renumberは、接続ごとに採番したとき、線番を書いた配線を0本とは表示しない。
    #[test]
    fn renumber_does_not_report_zero_wires_for_connections() {
        let result = json!([{ "revision": 5, "ops": [{ "op": "connection_data_replaced", "entries": [] }] }]);
        let api = FakeApi { result, ..Default::default() };
        let out = run(&parse(&["madake", "renumber"]), &api).unwrap();
        assert_eq!(out.trim(), "線番を採番しました (revision 5)");
    }

    /// madake wire-number-state reports how many numbers changed state, not how many were chosen.
    /// madake wire-number-stateは、選んだ件数ではなく、状態が変わった線番の件数を表示する。
    #[test]
    fn wire_number_state_counts_only_the_changed_numbers() {
        let result = json!([{ "revision": 5, "ops": [{ "op": "wire_number_upserted" }, { "op": "entity_upserted" }] }]);
        let api = FakeApi { project: numbered_project(), result, ..Default::default() };
        let out = run(&parse(&["madake", "wire-number-state", "issued", "--all"]), &api).unwrap();
        assert!(out.contains("線番 1 件の状態を確定にしました"), "{out}");
        let api = FakeApi { project: numbered_project(), result: json!([{ "revision": 5, "ops": [] }]), ..Default::default() };
        let out = run(&parse(&["madake", "wire-number-state", "issued", "--all"]), &api).unwrap();
        assert!(out.contains("線番 3 件の状態はすでに確定です"), "{out}");
    }

    /// Without --lang the output is Japanese, and --lang en is accepted before or after the subcommand.
    /// --lang を省くと日本語で、--lang en はサブコマンドの前にも後にも書ける。
    #[test]
    fn lang_is_a_global_option() {
        assert_eq!(parse(&["madake", "status"]).lang, Lang::Ja);
        assert_eq!(parse(&["madake", "--lang", "en", "status"]).lang, Lang::En);
        assert_eq!(parse(&["madake", "status", "--lang", "en"]).lang, Lang::En);
        assert!(Cli::try_parse_from(["madake", "--lang", "fr", "status"]).is_err());
    }

    /// With --json the app is asked for the same texts in both languages, so --lang does not change the JSON.
    /// --json では、どちらの言語でもアプリへの依頼は同じで、--lang を指定してもJSONは変わらない。
    #[test]
    fn json_output_does_not_depend_on_the_language() {
        assert_eq!(parse(&["madake", "verify", "--lang", "en"]).request_lang(), Lang::En);
        assert_eq!(parse(&["madake", "verify", "--lang", "en", "--json"]).request_lang(), Lang::Ja);
        assert_eq!(parse(&["madake", "verify"]).request_lang(), Lang::Ja);
    }

    /// With --lang en the errors the command raises itself, and its own replies, are in English.
    /// --lang en では、madakeコマンド自身が出すエラーと返事が英語になる。
    #[test]
    fn own_errors_and_replies_are_in_english() {
        let dir = std::env::temp_dir().join(format!("madake-cli-lang-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = |name: &str, body: &str| {
            let path = dir.join(name);
            std::fs::write(&path, body).unwrap();
            path.display().to_string()
        };
        let not_array = file("object.json", "{}");
        let no_source = file("draft.json", "{}");
        let japanese = |s: &str| s.chars().any(|c| matches!(c as u32, 0x3000..=0x30FF | 0x3400..=0x9FFF | 0xFF00..=0xFFEF));
        let cases: Vec<Vec<&str>> = vec![
            vec!["export", "bom", "a.csv", "--terminal", "TB1"],
            vec!["export", "svg", "a.svg", "--format", "csv"],
            vec!["export", "bom", "a.csv", "--sheet", "s"],
            vec!["export", "pdf-book", "a.pdf", "--reports", "none,bom"],
            vec!["export", "terminal-chart", "a.csv", "--terminal", "TB9"],
            vec!["open", "a.mdkproj", "--wire-layer", "W"],
            vec!["sim", "--set", "bad"],
            vec!["sim", "--case", "x"],
            vec!["wire-number-state", "issued", "9"],
            vec!["wire-number-state", "issued", "--all"],
            vec!["exec", &not_array],
            vec!["draft", &no_source],
            vec!["net-order", "s", "w"],
            vec!["wire-numbering"],
            vec!["undo"],
            vec!["redo"],
        ];
        for args in cases {
            let api = FakeApi { project: json!({"project": {}}), ..Default::default() };
            let argv: Vec<&str> = ["madake", "--lang", "en"].into_iter().chain(args.clone()).collect();
            let out = match run(&parse(&argv), &api) {
                Ok(out) => out,
                Err(e) => e.message(Lang::En),
            };
            assert!(!japanese(&out), "{args:?}: {out}");
        }
        for error in [
            CliError::NotRunning { port: 9310 },
            CliError::Transport("x".into()),
            CliError::Api { status: 400, body: "x".into() },
            CliError::Io("x".into()),
            CliError::Json("x".into()),
        ] {
            assert!(!japanese(&error.message(Lang::En)), "{error:?}");
            assert!(japanese(&error.message(Lang::Ja)), "{error:?}");
        }
    }
}
