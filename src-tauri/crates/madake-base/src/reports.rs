//! 帳票生成: BOM(部品表)とFrom-To電線リストのCSV出力。

use crate::lang::Lang;
use std::collections::{BTreeMap, BTreeSet};

use crate::connection::{Conductor, ConnectionTable, End, WireData};
use crate::natural::natural_cmp;
use crate::device::DeviceKind;
use crate::model::{Entity, Project, Sheet};

/// 電線リスト・From-To帳票の備考欄に立てる、端の端子に別の端子が直接重なっていて、行き先が**複数**ある
/// ときの印。i18n中立な記号 (言語非依存): 表示側で好きな文言に訳し替えられるよう、
/// 固定の英字にする。
pub const REMARK_MULTI_ENDED: &str = "multi";

/// 同じく備考欄の印で、相手の端子が**1つも**無く、ラベル名しか書けないとき。
pub const REMARK_NO_DEVICE: &str = "none";

/// 同じく備考欄の印で、その配線は、すでにつながっている所どうしを結ぶ余分な配線 (輪や二重の配線)。
/// どの接続にも載らないので、端子の一覧の行とは別に出す。
pub const REMARK_LOOP: &str = "loop";

/// CSVフィールドのエスケープ。[`csv_escape_raw`] に加えて、表計算ソフトが数式として実行する
/// 文字列は先頭に`'`を付ける (OWASPの推奨する無効化)。読み込み直すCSVには使わない ([`csv_row_raw`])。
///
/// - `=` `@` 全角の`＝` `＠` タブ 改行 復帰文字で始まるものは、必ず`'`を付ける
///   (全角の記号を数式の始まりとして読む言語設定がある)
/// - `+` `-` 全角の`＋` `－` で始まるものは、符号の後が空か、「ASCII数字で始まり、Unicodeの英数字と`.`だけ」の
///   ときは付けない (`-` `+24V` `-0.3sq` `-12.5` `+24Ｖ`)。表計算ソフトはこの形を数値か文字列としか
///   読めない。セル参照 (英字で始まる。`+A1` `+P24`)、関数呼び出しやDDE (演算子や `(` `|` `!` が要る)
///   を作れないので、何も計算されない
/// - それ以外の`+` `-` 始まりには付ける (`+P24` `-A1` `+SUM(1)` `-1+1` `--1` `+ 24V`)。
///   符号の後が全角数字のもの (`＋２４Ｖ`) にも付ける
pub(crate) fn csv_escape(s: &str) -> String {
    let mut chars = s.chars();
    let formula = match chars.next() {
        Some('=' | '@' | '＝' | '＠' | '\t' | '\n' | '\r') => true,
        Some('+' | '-' | '＋' | '－') => {
            let rest = chars.as_str();
            let plain = rest.is_empty()
                || (rest.starts_with(|c: char| c.is_ascii_digit())
                    && rest.chars().all(|c| c.is_alphanumeric() || c == '.'));
            !plain
        }
        _ => false,
    };
    if formula {
        csv_escape_raw(&format!("'{s}"))
    } else {
        csv_escape_raw(s)
    }
}

/// 文字を変えないCSVフィールドのエスケープ(カンマ・引用符・改行を含む場合はクォート)。
pub(crate) fn csv_escape_raw(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

#[doc(hidden)]
pub fn csv_row(fields: &[String]) -> String {
    fields
        .iter()
        .map(|f| csv_escape(f))
        .collect::<Vec<_>>()
        .join(",")
}

/// [`csv_row`] の文字を変えない版。書き出したものを読み込み直すCSVに使う。
pub(crate) fn csv_row_raw(fields: &[String]) -> String {
    fields
        .iter()
        .map(|f| csv_escape_raw(f))
        .collect::<Vec<_>>()
        .join(",")
}

/// CSVの文字列をファイルに書くときのバイト列。先頭にUTF-8のBOMを付ける (日本語版の
/// Excelは、BOMの無いUTF-8のCSVをShift_JISとして開いて文字化けする)。文字列を返す
/// `*_csv` の関数はBOMを付けない。
pub fn csv_file_bytes(csv: &str) -> Vec<u8> {
    let body = csv.strip_prefix('\u{feff}').unwrap_or(csv);
    [b"\xEF\xBB\xBF".as_slice(), body.as_bytes()].concat()
}

/// 数値をCSV向けに整形(整数なら小数点なし)。
pub(crate) fn fmt_num(v: f64) -> String {
    if v == 0.0 {
        String::new()
    } else if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v}")
    }
}

/// 部品表の「参照記号」欄。空の参照記号は書かない (数量には数える)。
pub(crate) fn join_references(refs: &[String]) -> String {
    refs.iter().map(String::as_str).filter(|r| !r.trim().is_empty()).collect::<Vec<_>>().join(", ")
}

/// 部品表の列見出し。
///
/// 先頭の「アイテム番号」は**盤レイアウトのバルーンと同じ番号** (M4仕様 §8)。
/// 盤へ置いた部品だけが埋まり、まだ置いていない部品は空欄になる。
/// この列が入ったぶん、盤レイアウト以前 (4列) のCSVとは列の並びが変わっている。
///
/// 「メーカ」以降の6列は部品カタログ ([`BomCatalog`]。部品DBから引いた表) で「型番/値」を
/// 引き当てた結果 (M4 §5 BOM拡張)。引けない行は空欄になる。この6列が入ったぶん、
/// 5列だった頃のCSVとも非互換。
pub const BOM_COLUMNS: [&str; 11] = [
    "アイテム番号",
    "参照記号",
    "型番/値",
    "シンボル",
    "数量",
    "メーカ",
    "品名",
    "単価",
    "通貨",
    "金額",
    "購入先",
];

/// [`BOM_COLUMNS`] の英語。
const BOM_COLUMNS_EN: [&str; 11] = ["Item number", "Reference designation", "Part number/value", "Symbol", "Quantity", "Manufacturer", "Product name", "Unit price", "Currency", "Amount", "Supplier"];

/// `lang` の列見出し ([`BOM_COLUMNS`] と同じ並び)。
pub fn bom_columns(lang: Lang) -> &'static [&'static str; 11] {
    match lang {
        Lang::Ja => &BOM_COLUMNS,
        Lang::En => &BOM_COLUMNS_EN,
    }
}

/// 部品表の末尾に足す通貨ごとの合計行で、「型番/値」欄に立てる印。
pub const BOM_TOTAL: &str = "合計";

/// 部品カタログの1件 (部品DBの1行のうち部品表が使う欄)。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CatalogEntry {
    pub maker: String,
    /// 品名。
    pub name: String,
    /// 単価 (部品DBの参考価格)。電線は1mあたりとして扱う。
    pub unit_price: Option<f64>,
    pub currency: String,
    pub purchase_url: String,
}

impl From<&crate::parts::Part> for CatalogEntry {
    fn from(part: &crate::parts::Part) -> Self {
        CatalogEntry {
            maker: part.maker.clone(),
            name: part.name.clone(),
            unit_price: part.price,
            currency: part.currency.clone(),
            purchase_url: part.purchase_url.clone(),
        }
    }
}

/// 型番→部品カタログの1件。帳票は部品DBを直接開かず、出力する層 (Tauri・MCP・Link API) が
/// [`crate::parts::PartsDb::bom_catalog`] で作ったこの表を受け取る。空の表なら
/// カタログ由来の欄が空欄になるだけで、部品表はそのまま作れる。
pub type BomCatalog = BTreeMap<String, CatalogEntry>;

/// 部品表で部品カタログを引き当てる型番の一覧 (「型番/値」欄の空でない値。電線集約の
/// `(未割当)`は除く)。[`crate::parts::PartsDb::bom_catalog`] へ渡す。
pub fn bom_part_numbers(project: &Project) -> Vec<String> {
    let mut out: Vec<String> = base_bom_rows(project)
        .into_iter()
        .map(|r| r[2].trim().to_string())
        .filter(|p| !p.is_empty() && p != bom_wire_unassigned(project.lang))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// 部品表の行。部品カタログ無し ([`bom_rows_with`] に空の表を渡したのと同じ)。
pub fn bom_rows(project: &Project) -> Vec<Vec<String>> {
    bom_rows_with(project, &BomCatalog::new())
}

/// 部品表の行 ([`BOM_COLUMNS`] と同じ並び)。図面シート化からも使う。
///
/// 先頭5列は図面から: 全シート横断で (型番/値, シンボル) ごとに集計し、参照記号を昇順で
/// 列挙する。「シンボル」欄はシンボルの日本語名 (無ければ英語名、定義が無ければid)。集計はidで行う。部品の行は、行の中で一番小さい参照記号の順 (英字、次に番号) に並ぶ。参照記号の
/// 無い行は部品の行の最後。同じ参照記号なら型番、シンボルの順。アイテム番号は参照記号ごとに [`crate::panel::item_numbers`] から引き、
/// 1行に複数の部品がまとまっているときは番号を小さい順に並べる。電線集約行・端子台付属品行が
/// この順で後ろに続く。
///
/// 後ろ6列は「型番/値」を`catalog`で引き当てる。金額=数量×単価 (電線集約行の数量はmなので
/// 1mあたりの単価として掛ける)。単価が1つでも引けたときだけ、末尾に**通貨ごとの合計行**
/// ([`BOM_TOTAL`]) を足し、単価の無い行があればその数を合計行の品名欄に書く。
pub fn bom_rows_with(project: &Project, catalog: &BomCatalog) -> Vec<Vec<String>> {
    let mut totals: BTreeMap<String, f64> = BTreeMap::new();
    let mut unpriced = 0usize;
    let mut rows: Vec<Vec<String>> = base_bom_rows(project)
        .into_iter()
        .map(|mut row| {
            let hit = catalog.get(row[2].trim()).filter(|_| row[2] != bom_wire_unassigned(project.lang));
            let qty = row[4].split_whitespace().next().and_then(|q| q.parse::<f64>().ok());
            let price = hit.and_then(|e| e.unit_price);
            let amount = price.zip(qty).map(|(p, q)| p * q);
            match (amount, hit) {
                (Some(a), Some(e)) => *totals.entry(e.currency.clone()).or_insert(0.0) += a,
                _ => unpriced += 1,
            }
            let e = hit.cloned().unwrap_or_default();
            row.extend([
                e.maker,
                e.name,
                price.map(fmt_money).unwrap_or_default(),
                if hit.is_some() { e.currency } else { String::new() },
                amount.map(fmt_money).unwrap_or_default(),
                e.purchase_url,
            ]);
            row
        })
        .collect();
    let note = if unpriced > 0 {
        match project.lang {
            Lang::Ja => format!("単価未登録 {unpriced} 行を除く"),
            Lang::En => format!("Excludes {} without a unit price", crate::lang::counted(unpriced, "row", "rows")),
        }
    } else {
        String::new()
    };
    for (currency, sum) in totals {
        let mut total = vec![String::new(); BOM_COLUMNS.len()];
        total[2] = project.lang.pick(BOM_TOTAL, "Total").into();
        total[6] = note.clone();
        total[8] = currency;
        total[9] = fmt_money(sum);
        rows.push(total);
    }
    rows
}

/// 金額・単価の表記: 小数第2位で丸め、末尾の0と小数点は書かない (`12.50`→`12.5`、`25.00`→`25`)。
fn fmt_money(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// 図面から数えた部品表の先頭5列 (カタログを引く前)。
fn base_bom_rows(project: &Project) -> Vec<Vec<String>> {
    let project = &*crate::device_view::distinct_view(project);
    base_bom_rows_with(project, crate::symbol::sheet_symbol_defs)
}

/// 複数のシンボルで描くリレー1台ぶん。型番はコイルのもの、無ければ最初の空でないもの。
#[derive(Default)]
struct Device {
    value: String,
    coil_value: String,
    /// 最初に見つかったシンボル。
    symbol_id: String,
    has_coil: bool,
    /// 本体のシンボル (電磁接触器の主接点、遮断器)。
    main_symbol_id: String,
    /// 接点でないシンボル (コイル、主接点、遮断器、押しボタンなど) を持つ。
    body: bool,
    coil_symbol_id: String,
}

/// 部品の行の、参照記号と数量。
#[derive(Default)]
struct Counted {
    refs: Vec<String>,
    quantity: usize,
}

impl Counted {
    fn add(&mut self, reference: String) {
        self.refs.push(reference);
        self.quantity += 1;
    }
}

impl Device {
    fn add(&mut self, s: &crate::model::SymbolInstance) {
        let relay = crate::relay_xref::relay_role(&s.symbol_id);
        let coil = relay == Some(crate::relay_xref::RelayRole::Coil);
        if self.symbol_id.is_empty() {
            self.symbol_id = s.symbol_id.clone();
        }
        self.has_coil |= coil;
        if coil && self.coil_symbol_id.is_empty() {
            self.coil_symbol_id = s.symbol_id.clone();
        }
        let main = s.symbol_id == "contactor_3p" || crate::device_table::has_aux_contacts(&s.symbol_id);
        if main && self.main_symbol_id.is_empty() {
            self.main_symbol_id = s.symbol_id.clone();
        }
        self.body |= coil || relay.is_none();
        if !s.value.trim().is_empty() {
            if self.value.is_empty() {
                self.value = s.value.clone();
            }
            if coil && self.coil_value.is_empty() {
                self.coil_value = s.value.clone();
            }
        }
    }

    /// 部品表の行の (型番, シンボル)。
    fn row(&self) -> (String, String) {
        let symbol_id = if !self.main_symbol_id.is_empty() {
            self.main_symbol_id.clone()
        } else if self.has_coil {
            // タイマはタイマのコイルの記号
            self.coil_symbol_id.clone()
        } else {
            self.symbol_id.clone()
        };
        let value = if self.coil_value.is_empty() { &self.value } else { &self.coil_value };
        (value.clone(), symbol_id)
    }
}

/// [`base_bom_rows`] の本体。シートのシンボル定義の引き方を渡せる (テストでユーザーシンボルを足すため)。
/// ネット名を持つシンボル (接地の印・電源の印) は部品ではないので載せない。
/// 貫通のシンボル (コネクタの接点) は、同じ参照記号を1つのコネクタとして数える。
/// 部分表示のブロックも同じ参照記号を1つの部品として数える (型番は最初に空でないもの)。
/// リレー (コイルと接点) も、参照記号があれば1台にまとめる ([`Device`])。1極のプラグ・ソケットも
/// 同じ参照記号なら1つのコネクタだが、空でない型番が2種類以上あれば型番ごとに1行にする。
fn base_bom_rows_with(
    project: &Project,
    defs_for: impl Fn(&crate::model::Sheet) -> Vec<crate::symbol::SymbolDef>,
) -> Vec<Vec<String>> {
    let item_numbers = crate::panel::item_numbers(project);
    // シンボルの列に印字する名前 (id → 名前)。集計と並び順はidのままで、印字だけを置き換える
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    let mut groups: BTreeMap<(String, String), Counted> = BTreeMap::new();
    // 部分表示 (1つの機器を複数の図に分けて描くブロック) は、同じ参照記号なら1つの部品。
    // 型番は、シート順→シート内の並び順で最初の「空でない型番」を取る
    let mut views: BTreeMap<String, String> = BTreeMap::new();
    // 複数のシンボルで描くデバイス (リレー、電磁接触器、遮断器、スイッチ): 参照記号 → シンボル
    let mut relays: BTreeMap<String, Vec<&crate::model::SymbolInstance>> = BTreeMap::new();
    // 部品を2つ以上持つデバイス → (参照記号, シンボル)
    let mut assemblies: BTreeMap<crate::device::DeviceId, (String, String)> = BTreeMap::new();
    // 1極のプラグ・ソケット: 参照記号 → (型番, シンボル) の集まり
    let mut halves: BTreeMap<String, BTreeSet<(String, String)>> = BTreeMap::new();
    // 配置比較用の複製シートは数えない (この下の集計もすべて同じ)
    for sheet in project.real_sheets() {
        let defs = defs_for(sheet);
        for d in &defs {
            if let Some(name) = match project.lang { Lang::Ja => [&d.name_ja, &d.name], Lang::En => [&d.name, &d.name_ja] }.into_iter().find(|n| !n.trim().is_empty()) {
                names.entry(d.id.clone()).or_insert_with(|| name.clone());
            }
        }
        let marks: std::collections::BTreeSet<&str> =
            defs.iter().filter(|d| d.is_net_mark()).map(|d| d.id.as_str()).collect();
        let throughs: std::collections::BTreeSet<&str> =
            defs.iter().filter(|d| d.through).map(|d| d.id.as_str()).collect();
        for entity in sheet.entities.values() {
            if let Entity::Symbol(s) = entity {
                if marks.contains(s.symbol_id.as_str()) {
                    continue;
                }
                let assembly = s.device.filter(|d| {
                    project.devices.get(d).is_some_and(|d| d.parts.len() > 1 || d.parts.iter().any(|p| p.quantity > 1))
                });
                if let Some(id) = assembly {
                    assemblies
                        .entry(id)
                        .or_insert_with(|| (s.reference.trim().to_string(), s.symbol_id.clone()));
                }
                if (crate::block::is_view(s) || crate::block::is_unit(s)) && !s.reference.trim().is_empty() {
                    let part = views.entry(s.reference.clone()).or_default();
                    if part.trim().is_empty() {
                        *part = s.value.clone();
                    }
                    continue;
                }
                let reference = s.reference.trim();
                if !reference.is_empty() {
                    let relay = crate::relay_xref::relay_role(&s.symbol_id);
                    // サーマルリレーは、ヒータと接点で1台
                    let shared = relay.is_some()
                        || crate::device_table::is_overload_contact(&s.symbol_id)
                        || s.symbol_id == crate::device_table::OVERLOAD_HEATER_ID
                        || s.device.is_some_and(|d| {
                            project.devices.get(&d).is_some_and(|d| {
                                matches!(d.kind, DeviceKind::Contactor | DeviceKind::Breaker | DeviceKind::Switch)
                            })
                        });
                    if shared {
                        relays.entry(reference.to_string()).or_default().push(s);
                        continue;
                    }
                    if crate::mate::is_mate_half(&s.symbol_id) {
                        let half = (s.value.trim().to_string(), s.symbol_id.clone());
                        halves.entry(reference.to_string()).or_default().insert(half);
                        continue;
                    }
                }
                // 貫通のシンボル (コネクタの接点) は、同じ参照記号を1つのコネクタとして数える (値は極の番号なので行を分けない)
                if throughs.contains(s.symbol_id.as_str()) {
                    let row = groups.entry((String::new(), s.symbol_id.clone())).or_default();
                    if !row.refs.contains(&s.reference) {
                        row.add(s.reference.clone());
                    }
                    continue;
                }
                groups
                    .entry((s.value.clone(), s.symbol_id.clone()))
                    .or_default()
                    .add(s.reference.clone());
            }
        }
    }
    for (reference, symbols) in relays {
        let mut whole = Device::default();
        let mut devices: BTreeMap<Option<crate::device::DeviceId>, Device> = BTreeMap::new();
        for s in symbols {
            whole.add(s);
            devices.entry(s.device).or_default().add(s);
        }
        let row = whole.row();
        for device in devices.keys().flatten() {
            if let Some(assembly) = assemblies.get_mut(device) {
                assembly.1.clone_from(&row.1);
            }
        }
        // 旧形式の図面で重複する参照記号は、接点だけのものを除いて、それぞれの型番で1台ずつ数える
        let bodies: Vec<&Device> = devices.values().filter(|d| d.body).collect();
        let units = if bodies.len() > 1 { bodies.into_iter().map(Device::row).collect() } else { vec![row] };
        for unit in units {
            groups.entry(unit).or_default().add(reference.clone());
        }
    }
    for (reference, parts) in halves {
        // 型番ごとに1行 (シンボルは名前順で最初のもの)。型番の無い片側は、型番のある行に含める
        let mut by_value: BTreeMap<String, String> = BTreeMap::new();
        for (value, symbol_id) in parts {
            by_value.entry(value).or_insert(symbol_id);
        }
        if by_value.len() > 1 {
            by_value.remove("");
        }
        for key in by_value {
            groups.entry(key).or_default().add(reference.clone());
        }
    }
    for (reference, value) in views {
        groups
            .entry((value, crate::block::BLOCK_SYMBOL_ID.to_string()))
            .or_default()
            .add(reference);
    }
    // デバイスの2つ目以降の部品と、2個以上の数量。同じ型番とシンボルの行があれば、その行に足す
    let mut extra: BTreeMap<(String, String), Counted> = BTreeMap::new();
    for (id, (reference, symbol_id)) in assemblies {
        for (i, part) in project.devices[&id].parts.iter().enumerate() {
            // 主な部品の1個は、シンボルの行で数えている
            let quantity = part.quantity.saturating_sub(u32::from(i == 0)) as usize;
            if quantity == 0 {
                continue;
            }
            let key = (part.part_no.clone(), symbol_id.clone());
            let row = match groups.get_mut(&key) {
                Some(row) => row,
                None => extra.entry(key).or_default(),
            };
            if !row.refs.contains(&reference) {
                row.refs.push(reference.clone());
            }
            row.quantity += quantity;
        }
    }
    // 部品の行は参照記号の順。BTreeMapの(型番, シンボル)順を安定ソートで保つので、同順はその順になる
    // 追加の部品の行は、同じ参照記号の行の後ろに並べる
    let mut all: Vec<((String, String), Counted)> = groups.into_iter().chain(extra).collect();
    for (_, row) in &mut all {
        row.refs.sort_by(|a, b| natural_cmp(a, b));
    }
    fn first_reference(row: &Counted) -> Option<&str> {
        row.refs.iter().map(|r| r.trim()).find(|r| !r.is_empty())
    }
    all.sort_by(|(_, a), (_, b)| match (first_reference(a), first_reference(b)) {
        (Some(a), Some(b)) => natural_cmp(a, b),
        (a, b) => a.is_none().cmp(&b.is_none()),
    });
    let mut rows: Vec<Vec<String>> = all
        .into_iter()
        .map(|((value, symbol_id), Counted { refs, quantity })| {
            let mut items: Vec<u32> = refs
                .iter()
                .filter_map(|r| item_numbers.get(r.trim()).copied())
                .collect();
            items.sort_unstable();
            items.dedup();
            vec![
                items
                    .iter()
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
                join_references(&refs),
                value,
                names.get(&symbol_id).cloned().unwrap_or(symbol_id),
                quantity.to_string(),
            ]
        })
        .collect();
    rows.extend(wire_rollup_rows(project));
    rows.extend(accessory_rows(project));
    // 多芯ケーブル (型番ごと。長さが分かれば合計m、分からなければ本数)
    rows.extend(crate::cable::cable_bom_rows(project));
    // 盤の銘板 (型番ごとの枚数)
    rows.extend(crate::panel::nameplate_bom_rows(project));
    rows
}

/// 付属品行の「シンボル」欄に立てる印 (回路のシンボルではなく端子台付属品の行であることを表す)。
pub const BOM_ACCESSORY_KIND: &str = "端子台付属品";

/// 部品表末尾に足す端子台付属品の行 (M4 §1.1)。全端子台の`attrs["accessories"]`を
/// 型番ごとに数え、「数量」欄へ個数、「参照記号」欄へ使っている端子台を書く。
/// **型番が空の付属品は載せない** (部品表に空行を作らない)。端子台チャートと同じ解析
/// ([`crate::terminal_chart::parse_accessories`]) を通るので、読めない項も数えない。
/// 電線集約行の**後ろ**に付く。
fn accessory_rows(project: &Project) -> Vec<Vec<String>> {
    let mut groups: BTreeMap<String, (usize, Vec<String>)> = BTreeMap::new();
    for sheet in project.real_sheets() {
        for (id, entity) in &sheet.entities {
            let Entity::Symbol(s) = entity else { continue };
            if !crate::terminal_chart::is_terminal_block(&s.symbol_id) {
                continue;
            }
            let Some(chart) = crate::terminal_chart::terminal_chart(sheet, *id) else {
                continue;
            };
            for a in chart.accessories.iter().filter(|a| !a.part_no.is_empty()) {
                let entry = groups.entry(a.part_no.clone()).or_default();
                entry.0 += 1;
                if !entry.1.contains(&s.reference) {
                    entry.1.push(s.reference.clone());
                }
            }
        }
    }
    groups
        .into_iter()
        .map(|(part_no, (count, mut refs))| {
            refs.sort_by(|a, b| natural_cmp(a, b));
            vec![
                String::new(),
                join_references(&refs),
                part_no,
                project.lang.pick(BOM_ACCESSORY_KIND, "Terminal block accessory").into(),
                count.to_string(),
            ]
        })
        .collect()
}

/// 電線集約行のうち、電線品番が引けなかった配線をまとめる行の「型番/値」欄。
pub const BOM_WIRE_UNASSIGNED: &str = "(未割当)";

/// `lang` の部品表で、品番のない電線の行に書く語。部品表を作った言語の語だけを特別に扱う。
fn bom_wire_unassigned(lang: Lang) -> &'static str {
    match lang {
        Lang::Ja => BOM_WIRE_UNASSIGNED,
        Lang::En => "(unassigned)",
    }
}

/// 電線集約行の「シンボル」欄に立てる印。回路のシンボルではなく配線の集約行であることを表す。
pub const BOM_WIRE_KIND: &str = "電線";

/// 部品表末尾に足す電線集約行 (G9残)。プロジェクト全体の配線を電線品番ごとに合算し、
/// 総使用長を「数量」欄へ m 単位・小数第2位までで書く (電線品番凡例ブロック
/// [`crate::wire_legend`] の使用長と同じ書式)。品番が引けない配線は
/// [`BOM_WIRE_UNASSIGNED`]の1行にまとめる (勝手に品番を作らない。合計が0mなら行を出さない)。
/// 数量欄は部品行と違い**単位付き** (`"3.75 m"`)。個数ではなく長さであることを一目で示すため。
/// 部品行の**後ろ**に付く (呼び出し元の[`bom_rows`])。列数は部品行と同じ5列のまま。
fn wire_rollup_rows(project: &Project) -> Vec<Vec<String>> {
    // 接続に記録した長さは、その接続の配線の長さとして数える
    let project = &*crate::connection_data::with_connection_lengths(project);
    let mut totals: BTreeMap<String, f64> = BTreeMap::new();
    let mut unassigned = 0.0_f64;
    let mut has_unassigned = false;
    for sheet in project.real_sheets() {
        // ケーブルの芯の配線はケーブル行が数えるので、電線として重ねて足さない
        let cores = crate::cable::core_wire_ids(sheet);
        for entity in sheet.entities.values() {
            let Entity::Wire(w) = entity else { continue };
            if cores.contains(&w.id) {
                continue;
            }
            let len = w.length_m.unwrap_or(0.0);
            match crate::wire_parts::wire_part_number(project, w) {
                Some(no) => *totals.entry(no).or_insert(0.0) += len,
                None => {
                    has_unassigned = true;
                    unassigned += len;
                }
            }
        }
    }
    let mut rows: Vec<Vec<String>> = totals
        .into_iter()
        .map(|(part_no, total)| {
            vec![String::new(), String::new(), part_no, project.lang.pick(BOM_WIRE_KIND, "Wire").into(), format!("{total:.2} m")]
        })
        .collect();
    // 使用長の入っていない配線しか無いとき「(未割当) 0.00 m」は何も伝えないので出さない
    if has_unassigned && unassigned > 0.0 {
        rows.push(vec![
            String::new(),
            String::new(),
            bom_wire_unassigned(project.lang).into(),
            project.lang.pick(BOM_WIRE_KIND, "Wire").into(),
            format!("{unassigned:.2} m"),
        ]);
    }
    rows
}

/// 部品表CSV (部品カタログ無し)。見出しは [`BOM_COLUMNS`]。
pub fn bom_csv(project: &Project) -> String {
    bom_csv_with(project, &BomCatalog::new())
}

/// 部品表CSV。見出しは [`BOM_COLUMNS`]、行は [`bom_rows_with`]。
pub fn bom_csv_with(project: &Project, catalog: &BomCatalog) -> String {
    let mut out = bom_columns(project.lang).join(",");
    out.push('\n');
    for row in bom_rows_with(project, catalog) {
        out.push_str(&csv_row(&row));
        out.push('\n');
    }
    out
}

/// From-To電線リストの列見出し。
///
/// **嵌合相手・備考は新設でTo列の直後に入るため、CSVは従来の9列とは非互換**
/// (旧: シート,From,To,線番,線色,線径sq,長さm,電線品番,ハーネス。列位置で読んでいる
/// スクリプトは直す必要がある。`docs/05-wire-management.md`参照)。
/// 「線番」は線番の無い電線ではネットのラベル名 (電位の名前) になる。
/// 末尾の「ケーブル芯」(v17) はケーブルの芯の配線・区間ケーブルの芯の行で "W45/D-" になる。
pub const WIRE_LIST_COLUMNS: [&str; 12] = [
    "シート",
    "From",
    "To",
    "嵌合相手",
    "備考",
    "線番",
    "線色",
    "線径sq",
    "長さm",
    "電線品番",
    "ハーネス",
    "ケーブル芯",
];

/// [`WIRE_LIST_COLUMNS`] の英語。
const WIRE_LIST_COLUMNS_EN: [&str; 12] = ["Sheet", "From", "To", "Mate", "Note", "Wire number", "Wire color", "Wire size (sq)", "Length (m)", "Wire part number", "Harness", "Cable core"];

/// `lang` の列見出し ([`WIRE_LIST_COLUMNS`] と同じ並び)。
pub fn wire_list_columns_of(lang: Lang) -> &'static [&'static str; 12] {
    match lang {
        Lang::Ja => &WIRE_LIST_COLUMNS,
        Lang::En => &WIRE_LIST_COLUMNS_EN,
    }
}

/// 端末処理がある図面の電線リストで、[`WIRE_LIST_COLUMNS`] の後ろに足す列。
pub const WIRE_LIST_TREATMENT_COLUMNS: [&str; 2] = ["From端末処理", "To端末処理"];

/// [`WIRE_LIST_TREATMENT_COLUMNS`] の英語。
const WIRE_LIST_TREATMENT_COLUMNS_EN: [&str; 2] = ["From end treatment", "To end treatment"];

/// `lang` の列見出し ([`WIRE_LIST_TREATMENT_COLUMNS`] と同じ並び)。
pub fn wire_list_treatment_columns(lang: Lang) -> &'static [&'static str; 2] {
    match lang {
        Lang::Ja => &WIRE_LIST_TREATMENT_COLUMNS,
        Lang::En => &WIRE_LIST_TREATMENT_COLUMNS_EN,
    }
}

/// `rows` ([`wire_list_rows`]) の列見出し。端末処理が無ければ [`WIRE_LIST_COLUMNS`] のまま。
pub fn wire_list_columns(rows: &[Vec<String>], lang: Lang) -> Vec<&'static str> {
    let mut columns = wire_list_columns_of(lang).to_vec();
    if rows.first().is_some_and(|r| r.len() > columns.len()) {
        columns.extend(wire_list_treatment_columns(lang));
    }
    columns
}

/// From-To電線リストの行 ([`wire_list_columns`] と同じ並び)。図面シート化からも使う。
///
/// 端子から端子への接続1件が1行 ([`crate::connection`] の表の配線と芯の接続。渡りと重ねた端子は配線では
/// ないので出さない)。どの接続にも載らない配線と芯も1行ずつ出し、備考で知らせる:
///
/// - From/Toは表記の辞書順 (空は To)。配線が端子1つにしか届かないときは、端のラベル名も行き先にする
/// - 備考は、端の端子に別の端子が直接重なっていれば [`REMARK_MULTI_ENDED`]、相手の端子が無くラベル名だけ
///   なら [`REMARK_NO_DEVICE`]、すでにつながっている所を結ぶ2本目の配線なら [`REMARK_LOOP`]
/// - 嵌合相手はFrom/Toの機器のコネクタが宣言する `mates_with` (From側→To側の順。重複は1つ)
///
/// 行はシート順、シート内はFrom→To→線番の順。
pub fn wire_list_rows(project: &Project) -> Vec<Vec<String>> {
    // 線番の無い配線には、同じまとまりの線番を出す
    let (project, table) = crate::connection::shown_with_table(project);
    let sheets: Vec<&Sheet> = project.real_sheets().collect();
    rows_from(&project, &sheets, &table)
}

/// 接続の電線品番の表記。芯はケーブルの品番。配線は、書いた品番が無ければ線色+線径で電線品番表を引く。
pub(crate) fn connection_part(project: &Project, sheets: &[&Sheet], data: &WireData, core: bool) -> String {
    if core {
        return data.part_nos.join(" / ");
    }
    let mut parts: Vec<String> = Vec::new();
    for (sheet, wire) in &data.spec_wires {
        let wire = sheets.iter().find(|s| s.id == *sheet).and_then(|s| s.entities.get(wire));
        if let Some(Entity::Wire(w)) = wire {
            let part = crate::wire_parts::wire_part_number(project, w).unwrap_or_default();
            if !part.is_empty() && !parts.contains(&part) {
                parts.push(part);
            }
        }
    }
    parts.join(" / ")
}

/// 接続の線色の表記 (帳票の日本語名)。
pub(crate) fn color_text(data: &WireData, lang: Lang) -> String {
    let mut colors: Vec<String> = Vec::new();
    for c in data.colors.iter().map(|c| crate::wire_note::color_report_in(c, lang)) {
        if !colors.contains(&c) {
            colors.push(c);
        }
    }
    colors.join(" / ")
}

/// 接続の線番の表記。線番が無ければネットの名前 (ラベル・印)。
pub(crate) fn number_text(data: &WireData) -> String {
    if data.numbers.is_empty() { data.net_name.clone() } else { data.numbers.join("/") }
}

/// [`wire_list_rows`] の本体。`table`は`sheets`から作った接続の表。
fn rows_from(project: &Project, sheets: &[&Sheet], table: &ConnectionTable) -> Vec<Vec<String>> {
    // (シート, 行)
    let mut rows: Vec<(usize, Vec<String>)> = Vec::new();
    // 端末処理 (接続ごとの [From, To]、無ければ空)
    let treatments = crate::connection_data::treatment_texts(project, table);
    // `sequenced`の行は、指定した接続順の向きのまま出す
    let mut push = |data: &WireData, core: bool, sequenced: bool, ends: &[usize], mut texts: Vec<String>, remark: &str, treatment: Option<[String; 2]>| {
        if !sequenced {
            texts.sort_by(|x, y| (x.is_empty(), x.as_str()).cmp(&(y.is_empty(), y.as_str())));
        }
        texts.resize(texts.len().max(2), String::new());
        let from = texts.remove(0);
        let to = texts.into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ");
        // 嵌合相手は From の端から順に。このシートを先に、次に端のあるシートを探す
        let mut ends: Vec<&End> = ends.iter().map(|&e| &table.ends[e]).collect();
        ends.sort_by_key(|e| (e.text != from, e.text.clone()));
        let mut mates: Vec<String> = Vec::new();
        for end in &ends {
            let found = std::iter::once(data.sheet)
                .chain(ends.iter().map(|e| e.sheet))
                .filter_map(|i| sheets.get(i))
                .map(|s| crate::mate::declared_mate(s, &end.reference))
                .find(|m| !m.is_empty());
            if let Some(m) = found.filter(|m| !mates.contains(m)) {
                mates.push(m);
            }
        }
        let part = connection_part(project, sheets, data, core);
        let color = color_text(data, project.lang);
        let number = number_text(data);
        let sheet = data.sheet.min(sheets.len().saturating_sub(1));
        let extra = match treatments.is_empty() {
            true => Vec::new(),
            false => treatment.unwrap_or_default().to_vec(),
        };
        rows.push((
            sheet,
            vec![
                sheets.get(sheet).map(|s| s.name.clone()).unwrap_or_default(),
                from,
                to,
                mates.join(", "),
                remark.to_string(),
                number,
                color,
                data.sqs.iter().map(|q| fmt_num(*q)).collect::<Vec<_>>().join(" / "),
                data.length_m.map(fmt_num).unwrap_or_default(),
                part,
                data.harnesses.join(", "),
                data.cores.join(", "),
            ]
            .into_iter()
            .chain(extra)
            .collect(),
        ));
    };
    for (i, c) in table.connections.iter().enumerate() {
        if !matches!(c.conductor, Conductor::Wire | Conductor::Core) {
            continue;
        }
        let stacked = c.ends.iter().any(|&e| table.ends[e].stacked);
        let texts = c.ends.iter().map(|&e| table.ends[e].text.clone()).collect();
        let remark = if stacked { REMARK_MULTI_ENDED } else { "" };
        // 行のFromは表記の順なので、接続の端と同じ
        push(&c.data, c.conductor == Conductor::Core, c.sequenced, &c.ends, texts, remark, treatments.get(i).cloned());
    }
    for o in &table.open {
        // 印に重ねただけで配線の無い端子は、電線リストには出さない
        if o.conductor == Conductor::Direct {
            continue;
        }
        let mut texts: Vec<String> = o.ends.iter().map(|&e| table.ends[e].text.clone()).collect();
        let lone = o.ends.len() < 2;
        if lone {
            // 端子が無い配線は、両端の名前が同じでも2つ書く
            let mut names = o.names.clone();
            names.sort();
            if !o.ends.is_empty() {
                names.dedup();
            }
            names.truncate(2 - o.ends.len().min(1));
            texts.extend(names);
        }
        let remark = if o.redundant {
            REMARK_LOOP
        } else if o.ends.iter().any(|&e| table.ends[e].stacked) {
            REMARK_MULTI_ENDED
        } else if lone && !o.names.is_empty() {
            REMARK_NO_DEVICE
        } else {
            ""
        };
        push(&o.data, o.conductor == Conductor::Core, false, &o.ends, texts, remark, None);
    }
    rows.sort_by(|a, b| (a.0, &a.1[1], &a.1[2], &a.1[5]).cmp(&(b.0, &b.1[1], &b.1[2], &b.1[5])));
    rows.into_iter().map(|r| r.1).collect()
}

/// From-To電線リストCSV。Wireごとに1行で、両端の接続先 (From/To)・嵌合相手・備考・
/// 線番・電線属性・ハーネスを並べる。
/// 長さ列は測長済みのワイヤだけ埋まる (3D配線からの書き戻しはM5)。
/// 電線品番の列は、ワイヤに書かれた品番か、無ければ線色+線径で電線品番表
/// ([`crate::wire_parts`]) を引いた品番で埋まる。
pub fn wire_list_csv(project: &Project) -> String {
    let rows = wire_list_rows(project);
    let mut out = wire_list_columns(&rows, project.lang).join(",");
    out.push('\n');
    for row in rows {
        out.push_str(&csv_row(&row));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cable::endpoint_label;
    use crate::netlist::pin_positions;
    use crate::geometry::Point;
    use crate::model::*;
    use uuid::Uuid;

    fn sym(reference: &str, value: &str) -> Entity {
        Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "resistor".into(),
            at: Point::new(0.0, 0.0),
            rotation: 0,
            mirror: false,
            reference: reference.into(),
            value: value.into(),
            attrs: Default::default(),
        })
    }

    /// ピン1が(x-7.5, y)、ピン2が(x+7.5, y)にある抵抗。
    fn resistor(reference: &str, x: f64, y: f64) -> Entity {
        let mut e = sym(reference, "");
        if let Entity::Symbol(s) = &mut e {
            s.at = Point::new(x, y);
        }
        e
    }

    fn wire_between(a: (f64, f64), b: (f64, f64)) -> Entity {
        Entity::Wire(Wire {
            id: Uuid::new_v4(),
            points: vec![Point::new(a.0, a.1), Point::new(b.0, b.1)],
            color: "black".into(),
            sq: 0.3,
            length_m: None,
            length_source: Default::default(),
            part_no: None,
            net: None,
            dashed: false, weight_mm: None,
            net_fixed: false,
            number: None,
            net_name: None,
        })
    }

    /// 未接続のワイヤ1本だけのプロジェクト。属性はクロージャで調整する。
    fn one_wire_project(f: impl FnOnce(&mut Wire)) -> Project {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        let mut e = wire_between((0.0, 0.0), (10.0, 0.0));
        if let Entity::Wire(w) = &mut e {
            f(w);
        }
        sheet.entities.insert(e.id(), e);
        project
    }

    /// CSVの見出し行を除く各行を、カンマ区切りのセル列へ分解する (テストの想定にクォートは出てこない)。
    fn data_rows(csv: &str) -> Vec<Vec<String>> {
        csv.lines()
            .skip(1)
            .map(|l| l.split(',').map(|c| c.to_string()).collect())
            .collect()
    }

    /// The BOM groups symbols by part number and counts quantities per group.
    /// 部品表はシンボルを型番でまとめ、数量を集計する。
    #[test]
    fn bom_groups_by_value_and_counts() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        for (r, v) in [("R1", "10k"), ("R2", "10k"), ("K1", "RLY-24V")] {
            let e = sym(r, v);
            sheet.entities.insert(e.id(), e);
        }
        let csv = bom_csv(&project);
        let lines: Vec<_> = csv.lines().collect();
        assert_eq!(lines[0], "アイテム番号,参照記号,型番/値,シンボル,数量,メーカ,品名,単価,通貨,金額,購入先");
        assert!(
            lines.iter().any(|l| l.contains("R1, R2") && l.contains("10k") && l.ends_with(",2,,,,,,")),
            "10kが2個に集計される (カタログの無い6列は空欄): {csv}"
        );
        assert!(lines.iter().any(|l| l.contains("RLY-24V") && l.ends_with(",1,,,,,,")));
    }

    /// Ground marks (symbols whose definition carries a net name) are not parts, so the parts list leaves them out; ordinary symbols stay.
    /// 接地の印 (定義にネット名を持つシンボル) は部品ではないので、部品表に載せない。普通のシンボルは載ったまま。
    #[test]
    fn bom_leaves_out_ground_marks() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        let r = sym("R1", "10k");
        sheet.entities.insert(r.id(), r);
        for _ in 0..2 {
            let mut g = sym("", "");
            if let Entity::Symbol(s) = &mut g {
                s.symbol_id = "test_gnd_mark".into();
            }
            sheet.entities.insert(g.id(), g);
        }
        let rows = base_bom_rows_with(&project, |sheet| {
            let mut defs = crate::symbol::sheet_symbol_defs(sheet);
            defs.push(crate::symbol::test_net_mark("test_gnd_mark", "GND"));
            defs
        });
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0][1], "R1");
    }

    /// A symbol whose net name is only blanks is an ordinary part, so the parts list still counts it.
    /// ネット名が空白だけのシンボルは普通の部品なので、部品表に載る。
    #[test]
    fn bom_keeps_a_symbol_whose_net_name_is_blank() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        let mut g = sym("X1", "");
        if let Entity::Symbol(s) = &mut g {
            s.symbol_id = "test_blank_mark".into();
        }
        sheet.entities.insert(g.id(), g);
        let rows = base_bom_rows_with(&project, |sheet| {
            let mut defs = crate::symbol::sheet_symbol_defs(sheet);
            defs.push(crate::symbol::test_net_mark("test_blank_mark", "  "));
            defs
        });
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0][3], "ネットの印");
    }

    /// The parts list leaves out power rails, and counts the contacts of one connector designator as one connector (several designators, several rows' worth).
    /// 部品表は電源の印を載せず、同じ参照記号のコネクタ接点を1つのコネクタとして数える (別の参照記号は別に数える)。
    #[test]
    fn bom_counts_contacts_of_one_designator_as_one_connector() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        let mut put = |symbol_id: &str, reference: &str, value: &str| {
            let mut e = sym(reference, value);
            if let Entity::Symbol(s) = &mut e {
                s.symbol_id = symbol_id.into();
            }
            sheet.entities.insert(e.id(), e);
        };
        for pole in ["1", "2", "3"] {
            put("connector_contact", "J7", pole);
        }
        put("connector_contact", "J8", "1");
        put("power_rail", "", "V24");
        put("power_rail", "", "V5");
        let rows = base_bom_rows(&project);
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!((rows[0][1].as_str(), rows[0][3].as_str(), rows[0][4].as_str()), ("J7, J8", "コネクタ接点(配線の途中)", "2"));
    }

    fn mark_at(x: f64, y: f64) -> Entity {
        let mut g = sym("", "");
        if let Entity::Symbol(s) = &mut g {
            s.symbol_id = "test_gnd_mark".into();
            s.at = Point::new(x, y);
        }
        g
    }

    /// From-to of every wire on a sheet, with a ground mark definition added to the bundled symbols.
    fn from_to_rows(sheet: &Sheet) -> Vec<(String, String, String)> {
        let mut defs = crate::symbol::sheet_symbol_defs(sheet);
        defs.push(crate::symbol::test_net_mark("test_gnd_mark", "GND"));
        let table = crate::connection::table_of(&Default::default(), &[sheet], Default::default(), |_| defs.clone());
        let mut rows: Vec<(String, String, String)> = rows_from(&Project::new("t"), &[sheet], &table)
            .into_iter()
            .map(|r| (r[1].clone(), r[2].clone(), r[4].clone()))
            .collect();
        rows.sort();
        rows
    }

    /// In the wire list, a wire end on a ground mark is written as the mark's net name, not as an empty reference with a pin number.
    /// 電線リストでは、接地の印に届いた電線の端を、空の参照記号とピン番号ではなく印のネット名で書く。
    #[test]
    fn a_wire_end_on_a_ground_mark_is_written_as_its_net_name() {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        for e in [resistor("R1", 20.0, 0.0), wire_between((0.0, 0.0), (12.5, 0.0)), mark_at(0.0, 0.0)] {
            sheet.entities.insert(e.id(), e);
        }
        let rows = from_to_rows(&sheet);
        assert_eq!(rows.len(), 1, "{rows:?}");
        let (from, to, _) = &rows[0];
        assert!([from.as_str(), to.as_str()].contains(&"GND"), "{rows:?}");
        assert!([from.as_str(), to.as_str()].contains(&"R1:1"), "{rows:?}");
    }

    /// In the wire list, a wire end on a power rail is written as the rail's value (its net name).
    /// 電線リストでは、電源の印に届いた電線の端を、印の値 (ネット名) で書く。
    #[test]
    fn a_wire_end_on_a_power_rail_is_written_as_its_value() {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        let mut rail = mark_at(0.0, 0.0);
        if let Entity::Symbol(s) = &mut rail {
            s.symbol_id = "power_rail".into();
            s.value = "V24".into();
        }
        for e in [resistor("R1", 20.0, 0.0), wire_between((0.0, 0.0), (12.5, 0.0)), rail] {
            sheet.entities.insert(e.id(), e);
        }
        let rows = from_to_rows(&sheet);
        assert_eq!(rows.len(), 1, "{rows:?}");
        let (from, to, _) = &rows[0];
        assert!([from.as_str(), to.as_str()].contains(&"V24"), "{rows:?}");
        assert!([from.as_str(), to.as_str()].contains(&"R1:1"), "{rows:?}");
    }

    /// A wire that ends on a ground mark follows the net to the one device on another mark of the same name, and the marks themselves are not counted as devices.
    /// 接地の印に届いた電線は、同じ名前の別の印の先にあるデバイスが1つならそこまで辿る。印そのものはデバイスに数えない。
    #[test]
    fn a_ground_mark_end_follows_the_net_to_the_one_device_beyond_the_other_mark() {
        let mut sheet = Sheet::new("t", PaperSize::A4, Orientation::Landscape);
        for e in [
            resistor("R1", 20.0, 0.0),
            wire_between((0.0, 0.0), (12.5, 0.0)),
            mark_at(0.0, 0.0),
            resistor("R2", 100.0, 0.0),
            wire_between((80.0, 0.0), (92.5, 0.0)),
            mark_at(80.0, 0.0),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let rows = from_to_rows(&sheet);
        assert!(rows.iter().any(|(f, t, _)| (f == "R1:1" && t == "R2:1") || (f == "R2:1" && t == "R1:1")), "{rows:?}");
    }

    /// The parts list carries the panel item number as its first column, so the balloons on the panel drawing and the parts list line up.
    /// 部品表の先頭列は盤のアイテム番号なので、盤図面のバルーンと部品表が突き合わせられる。
    #[test]
    fn bom_starts_with_the_panel_item_number() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        for (r, v) in [("K1", "RLY-24V"), ("K9", "RLY-24V")] {
            let e = sym(r, v);
            project.sheet_mut(sid).unwrap().entities.insert(e.id(), e);
        }
        let mut panel = Sheet::new_kind("盤", PaperSize::A3, Orientation::Landscape, SheetKind::Panel);
        let fp = Entity::Footprint(Footprint {
            device: None,
            id: Uuid::new_v4(),
            at: Point::new(100.0, 100.0),
            w: 20.0,
            h: 40.0,
            rotation: 0,
            reference: "K1".into(),
            part_no: "RLY-24V".into(),
            item_no: Some(3),
        });
        panel.entities.insert(fp.id(), fp);
        project.sheets.push(panel);

        assert_eq!(BOM_COLUMNS[0], "アイテム番号");
        assert_eq!(BOM_COLUMNS.len(), 11, "アイテム番号とカタログ6列のぶん旧4列・旧5列のCSVとは非互換");
        let row = bom_rows(&project)
            .into_iter()
            .find(|r| r[1].contains("K1"))
            .expect("K1の行");
        assert_eq!(row[0], "3", "盤に置いた部品はバルーンの番号が入る");
        assert_eq!(row[1], "K1, K9");
    }

    /// Parts that are not on a panel yet leave the item number column empty; the rest of the parts list is unaffected.
    /// まだ盤に置いていない部品はアイテム番号の欄が空欄になり、部品表の他の欄はそのまま出る。
    #[test]
    fn bom_leaves_the_item_number_empty_for_unplaced_parts() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let e = sym("R1", "10k");
        project.sheet_mut(sid).unwrap().entities.insert(e.id(), e);
        let row = bom_rows(&project).into_iter().next().expect("1行");
        assert_eq!(row[0], "");
        assert_eq!(&row[1..5], ["R1", "10k", "抵抗器", "1"]);
    }

    /// The BOM has no wire roll-up rows at all when the project has no wires (a project with only components is unaffected).
    /// 配線の無いプロジェクトには電線集約行が1行も付かない (部品だけの部品表はそのまま)。
    #[test]
    fn bom_has_no_wire_rollup_rows_without_any_wires() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let e = sym("R1", "10k");
        project.sheet_mut(sid).unwrap().entities.insert(e.id(), e);
        assert_eq!(bom_rows(&project).len(), 1, "電線集約行は付かない");
    }

    /// After the component rows, the BOM adds one row per wire part number with the project-wide total length (in metres, 2 decimals) in the quantity column.
    /// 部品行の後ろに、電線品番ごとの集約行が付き、数量欄にプロジェクト全体の使用長合計 (m単位・小数第2位まで) が入る。
    #[test]
    fn bom_rolls_up_wires_by_part_number_after_the_component_rows() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        for (len, part_no) in [(1.5, "SAMPLE0001"), (2.25, "SAMPLE0001")] {
            let mut e = wire_between((0.0, 0.0), (10.0, 0.0));
            if let Entity::Wire(w) = &mut e {
                w.length_m = Some(len);
                w.part_no = Some(part_no.into());
            }
            sheet.entities.insert(e.id(), e);
        }
        let rows = bom_rows(&project);
        let roll_up = rows.last().expect("集約行がある");
        assert_eq!(roll_up[2], "SAMPLE0001");
        assert_eq!(roll_up[3], BOM_WIRE_KIND);
        assert_eq!(roll_up[4], "3.75 m", "1.5+2.25の合計を小数第2位まで");
    }

    /// Wires whose part number cannot be resolved roll up under a single "(unassigned)" row, instead of being invented or dropped.
    /// 品番を引けない配線は「(未割当)」の1行にまとまり、勝手に品番を作ったり黙って消えたりしない。
    #[test]
    fn bom_rolls_up_unresolved_wires_under_one_unassigned_row() {
        let project = one_wire_project(|w| w.length_m = Some(4.0));
        let rows = bom_rows(&project);
        let roll_up = rows.last().expect("集約行がある");
        assert_eq!(roll_up[2], BOM_WIRE_UNASSIGNED);
        assert_eq!(roll_up[4], "4.00 m");
    }

    /// 端子台TB(n極)に付属品の指定を付けた記号。
    fn entry(maker: &str, name: &str, price: Option<f64>, currency: &str) -> CatalogEntry {
        CatalogEntry {
            maker: maker.into(),
            name: name.into(),
            unit_price: price,
            currency: currency.into(),
            purchase_url: format!("https://example.com/{name}"),
        }
    }

    fn priced_wire(part: &str, length_m: f64) -> Entity {
        Entity::Wire(Wire {
            id: Uuid::new_v4(),
            points: vec![Point::new(0.0, 0.0), Point::new(10.0, 0.0)],
            color: "red".into(),
            sq: 0.75,
            length_m: Some(length_m),
            length_source: Default::default(),
            part_no: Some(part.into()),
            net: None,
            dashed: false, weight_mm: None,
            net_fixed: false,
            number: None,
            net_name: None,
        })
    }

    /// 型番SAMPLE-Aの抵抗2本 (R1, R2)・型番SAMPLE-Bの抵抗1本 (R3)・電線SAMPLE-W 12.3m を置いたプロジェクト。
    fn priced_project() -> Project {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        for e in [sym("R1", "SAMPLE-A"), sym("R2", "SAMPLE-A"), sym("R3", "SAMPLE-B"), priced_wire("SAMPLE-W", 12.3)] {
            sheet.entities.insert(e.id(), e);
        }
        project
    }

    fn row_of<'a>(rows: &'a [Vec<String>], part: &str) -> &'a Vec<String> {
        rows.iter().find(|r| r[2] == part).unwrap_or_else(|| panic!("{part}の行: {rows:?}"))
    }

    /// Each BOM row looks its part number up in the parts catalog and shows the maker, name, unit price, currency, amount (quantity times unit price) and where to buy it.
    /// 部品表の各行は型番を部品カタログで引き当て、メーカ・品名・単価・通貨・金額 (数量×単価)・購入先を表示する。
    #[test]
    fn bom_fills_maker_name_price_and_amount_from_the_catalog() {
        let catalog: BomCatalog = [("SAMPLE-A".to_string(), entry("MakerA", "Resistor A", Some(12.5), "JPY"))].into();
        let rows = bom_rows_with(&priced_project(), &catalog);
        assert_eq!(BOM_COLUMNS.len(), 11);
        let a = row_of(&rows, "SAMPLE-A");
        assert_eq!(
            &a[4..],
            ["2", "MakerA", "Resistor A", "12.5", "JPY", "25", "https://example.com/Resistor A"]
        );
    }

    /// A part number the catalog does not know keeps its BOM row; only the catalog columns stay empty.
    /// 部品カタログに無い型番も部品表の行は残り、カタログ由来の欄だけが空欄になる。
    #[test]
    fn a_part_missing_from_the_catalog_keeps_its_row_with_empty_catalog_columns() {
        let rows = bom_rows_with(&priced_project(), &BomCatalog::new());
        let b = row_of(&rows, "SAMPLE-B");
        assert_eq!(b.len(), BOM_COLUMNS.len());
        assert_eq!(&b[1..5], ["R3", "SAMPLE-B", "抵抗器", "1"]);
        assert!(b[5..].iter().all(String::is_empty), "{b:?}");
        assert!(rows.iter().all(|r| r[2] != BOM_TOTAL), "単価が無ければ合計行は出ない");
    }

    /// A wire's unit price is per metre: the amount of a wire roll-up row is its total length in metres times the unit price.
    /// 電線の単価は1mあたりとして扱い、電線集約行の金額は合計の長さ (m) × 単価になる。
    #[test]
    fn a_wire_roll_up_row_is_priced_per_metre() {
        let catalog: BomCatalog = [("SAMPLE-W".to_string(), entry("MakerW", "Wire", Some(50.0), "JPY"))].into();
        let rows = bom_rows_with(&priced_project(), &catalog);
        let w = row_of(&rows, "SAMPLE-W");
        assert_eq!(w[4], "12.30 m");
        assert_eq!(w[7], "50");
        assert_eq!(w[9], "615");
    }

    /// When at least one row has a price, the BOM ends with one total row per currency, and says how many rows were left out for having no price.
    /// 単価のある行が1つでもあれば、部品表の末尾に通貨ごとの合計行が付き、単価が無くて合計から除いた行の数も書かれる。
    #[test]
    fn the_bom_ends_with_a_total_per_currency_noting_rows_without_a_price() {
        let catalog: BomCatalog = [
            ("SAMPLE-A".to_string(), entry("MakerA", "Resistor A", Some(12.5), "JPY")),
            ("SAMPLE-B".to_string(), entry("MakerB", "Resistor B", Some(1.25), "USD")),
            ("SAMPLE-W".to_string(), entry("MakerW", "Wire", None, "JPY")),
        ]
        .into();
        let rows = bom_rows_with(&priced_project(), &catalog);
        let totals: Vec<&Vec<String>> = rows.iter().filter(|r| r[2] == BOM_TOTAL).collect();
        assert_eq!(totals.len(), 2, "{rows:?}");
        assert_eq!((totals[0][8].as_str(), totals[0][9].as_str()), ("JPY", "25"));
        assert_eq!((totals[1][8].as_str(), totals[1][9].as_str()), ("USD", "1.25"));
        assert_eq!(totals[0][6], "単価未登録 1 行を除く");
        assert!(rows.len() >= 2 && rows[rows.len() - 2..].iter().all(|r| r[2] == BOM_TOTAL), "合計行は末尾");
    }

    /// The English total row counts unpriced rows with the right singular and plural.
    /// 英語の合計行は、単価のない行の数を、1行なら単数形、2行以上なら複数形で書く。
    #[test]
    fn the_english_total_note_uses_singular_and_plural() {
        let project = priced_project();
        let note = |priced: &[&str]| {
            let catalog: BomCatalog = priced.iter().map(|p| (p.to_string(), entry("M", "N", Some(1.0), "JPY"))).collect();
            bom_rows_with(&project.shown_in(Lang::En), &catalog).last().unwrap()[6].clone()
        };
        assert_eq!(note(&["SAMPLE-A", "SAMPLE-B"]), "Excludes 1 row without a unit price");
        assert_eq!(note(&["SAMPLE-A"]), "Excludes 2 rows without a unit price");
    }

    /// A part number typed as the English word for "unassigned" is an ordinary part number in Japanese reports.
    /// 日本語の部品表では、型番に (unassigned) と入力した部品も普通の型番として扱う。
    #[test]
    fn the_english_unassigned_word_is_an_ordinary_part_number_in_japanese() {
        let project = one_wire_project(|w| {
            w.length_m = Some(4.0);
            w.part_no = Some("(unassigned)".into());
        });
        assert_eq!(bom_part_numbers(&project), ["(unassigned)"]);
        assert!(bom_part_numbers(&project.shown_in(Lang::En)).is_empty());
    }

    /// The part numbers looked up in the parts catalog are every non-empty part number in the BOM, once each, without the "(unassigned)" wire row.
    /// 部品カタログで引き当てる型番は、部品表に出る空でない型番を1回ずつで、電線の「(未割当)」行は含まない。
    #[test]
    fn the_part_numbers_to_look_up_skip_blanks_and_the_unassigned_wire_row() {
        let mut project = priced_project();
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        let mut loose = priced_wire("x", 2.0);
        if let Entity::Wire(w) = &mut loose {
            w.part_no = None;
            w.color = String::new();
        }
        for e in [sym("R9", ""), loose] {
            sheet.entities.insert(e.id(), e);
        }
        assert_eq!(bom_part_numbers(&project), ["SAMPLE-A", "SAMPLE-B", "SAMPLE-W"]);
    }

    /// The BOM CSV has the same eleven columns as the BOM drawing sheet, with the catalog columns filled in.
    /// 部品表CSVは部品表の図面シートと同じ11列で、カタログ由来の欄が埋まる。
    #[test]
    fn the_bom_csv_carries_the_catalog_columns() {
        let catalog: BomCatalog = [("SAMPLE-A".to_string(), entry("MakerA", "Resistor A", Some(12.5), "JPY"))].into();
        let csv = bom_csv_with(&priced_project(), &catalog);
        let mut lines = csv.lines();
        assert_eq!(lines.next().unwrap(), BOM_COLUMNS.join(","));
        assert!(
            csv.contains(",\"R1, R2\",SAMPLE-A,抵抗器,2,MakerA,Resistor A,12.5,JPY,25,https://example.com/Resistor A\n"),
            "{csv}"
        );
    }

    fn tb_with_accessories(reference: &str, poles: usize, spec: &str) -> Entity {
        let mut attrs = std::collections::BTreeMap::new();
        attrs.insert("accessories".to_string(), spec.to_string());
        Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: format!("terminal_block_{poles}p"),
            at: Point::new(100.0, 100.0),
            rotation: 0,
            mirror: false,
            reference: reference.into(),
            value: "SAMPLE0001".into(),
            attrs,
        })
    }

    /// Terminal block accessories appear in the BOM as one row per part number with how many are used, listing the terminal blocks that use them, after the wire roll-up rows.
    /// 端子台の付属品は部品表に型番ごとの1行として載り、数量欄に使用個数、参照記号欄に使っている端子台が入り、電線集約行の後ろに来る。
    #[test]
    fn bom_counts_terminal_accessories_by_part_number() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        for e in [
            tb_with_accessories("TB1", 4, "1:end_bracket:SAMPLE-EB,end:end_bracket:SAMPLE-EB,3:partition:SAMPLE-PT"),
            tb_with_accessories("TB2", 2, "end:end_bracket:SAMPLE-EB"),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let rows = bom_rows(&project);
        let acc: Vec<&Vec<String>> = rows.iter().filter(|r| r[3] == BOM_ACCESSORY_KIND).collect();
        assert_eq!(acc.len(), 2);
        assert_eq!(&acc[0][1..5], ["TB1, TB2", "SAMPLE-EB", BOM_ACCESSORY_KIND, "3"]);
        assert_eq!(&acc[1][1..5], ["TB1", "SAMPLE-PT", BOM_ACCESSORY_KIND, "1"]);
    }

    /// An accessory without a part number, or one the terminal check cannot read, adds no row to the BOM.
    /// 型番の無い付属品や、端子台チェックが読めない付属品の項は、部品表に行を作らない。
    #[test]
    fn bom_skips_accessories_without_a_part_number_or_that_cannot_be_read() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let e = tb_with_accessories("TB1", 2, "1:end_bracket,9:end_plate:SAMPLE-EP,2:clip:SAMPLE-X");
        project.sheet_mut(sid).unwrap().entities.insert(e.id(), e);
        let rows = bom_rows(&project);
        assert!(rows.iter().all(|r| r[3] != BOM_ACCESSORY_KIND), "{rows:?}");
    }

    /// When the only wires whose part number cannot be resolved have no length, the BOM adds no "(unassigned) 0.00 m" row.
    /// 品番を引けない配線に使用長が1本も入っていないときは、「(未割当) 0.00 m」の行を出さない。
    #[test]
    fn bom_adds_no_unassigned_row_when_those_wires_have_no_length() {
        let project = one_wire_project(|w| w.length_m = None);
        let rows = bom_rows(&project);
        assert!(rows.iter().all(|r| r[2] != BOM_WIRE_UNASSIGNED), "{rows:?}");
    }

    /// BOM fields containing commas are quoted so the CSV stays valid.
    /// カンマを含む項目は引用符で囲まれ、CSVが壊れない。
    #[test]
    fn bom_escapes_fields_with_commas() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        let e = sym("K1", "RLY-24V, 24VDC");
        sheet.entities.insert(e.id(), e);
        let csv = bom_csv(&project);
        assert!(csv.contains("\"RLY-24V, 24VDC\""), "カンマ入りはクォート: {csv}");
    }

    /// A wire end that lands on a connector contact is written with the connector and the pole (for example J7:5), not always J7:1.
    /// コネクタの接点に届いているワイヤの端は、いつも J7:1 ではなく、コネクタと極の番号 (例 J7:5) で書かれる。
    #[test]
    fn the_wire_list_names_a_contact_by_its_pole() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        let mut contact = sym("J7", "5");
        if let Entity::Symbol(s) = &mut contact {
            s.symbol_id = "connector_contact".into();
            s.at = Point::new(120.0, 50.0);
        }
        // R1のピン2 (107.5) から接点の左のピン (117.5) まで
        for e in [resistor("R1", 100.0, 50.0), contact, wire_between((107.5, 50.0), (117.5, 50.0))] {
            sheet.entities.insert(e.id(), e);
        }
        let row = data_rows(&wire_list_csv(&project))[0].clone();
        assert_eq!(&row[1..3], ["J7:5", "R1:2"]);
    }

    /// The wire list is a From-To list: every row starts with the sheet name and the two ends of the wire, followed by the mate and remark columns (G14/G18), and the older column order (sheet, wire number, harness, ...) is no longer produced.
    /// 電線リストはFrom-To形式で、各行はシート名とワイヤ両端の接続先、続いて嵌合相手・備考列 (G14/G18) が並ぶ。旧来の列順 (シート・線番・ハーネス…) はもう出力されない。
    #[test]
    fn wire_list_is_a_from_to_list() {
        let project = one_wire_project(|_| {});
        let csv = wire_list_csv(&project);
        assert_eq!(
            csv.lines().next().unwrap(),
            "シート,From,To,嵌合相手,備考,線番,線色,線径sq,長さm,電線品番,ハーネス,ケーブル芯"
        );
        assert_eq!(WIRE_LIST_COLUMNS.len(), 12);
    }

    /// An end of a wire that lands on a symbol pin is written as "reference:pin number" (for example K1:A1).
    /// シンボルのピンに届いているワイヤの端は「参照記号:ピン番号」(例 K1:A1) と書かれる。
    #[test]
    fn a_wire_end_on_a_pin_is_written_as_reference_and_pin_number() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        // R1のピン2 (x=107.5) とR2のピン1 (x=142.5) を1本のワイヤで結ぶ
        for e in [
            resistor("R1", 100.0, 50.0),
            resistor("R2", 150.0, 50.0),
            wire_between((107.5, 50.0), (142.5, 50.0)),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let row = data_rows(&wire_list_csv(&project))[0].clone();
        assert_eq!(&row[1..3], ["R1:2", "R2:1"]);
    }

    /// A wire end on a block pin is written with the pin's name (for example CTRL1:OUT1), and the block itself is counted in the parts list.
    /// ブロックのピンに届いたワイヤの端はピン名つき(例 CTRL1:OUT1)で書かれ、ブロック自体も部品表に数えられる。
    #[test]
    fn a_wire_end_on_a_block_pin_uses_the_pin_name_and_the_block_is_in_the_parts_list() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        // 幅20mmのブロック: 右ピンOUT1は (112.5, 50)。R1のピン1 (142.5, 50) へ配線
        for e in [
            crate::block::test_block(
                "CTRL1",
                "MainController",
                100.0,
                50.0,
                r#"{"left":[{"no":"IN1","name":"入力1"}],"right":[{"no":"OUT1","name":"出力1"}]}"#,
            ),
            resistor("R1", 150.0, 50.0),
            wire_between((112.5, 50.0), (142.5, 50.0)),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let row = data_rows(&wire_list_csv(&project))[0].clone();
        assert_eq!(&row[1..3], ["CTRL1:OUT1", "R1:1"]);
        let bom = bom_rows(&project);
        assert!(
            bom.iter()
                .any(|r| r[1] == "CTRL1" && r[2] == "MainController" && r[3] == "ブロック(汎用機器)" && r[4] == "1"),
            "部品表にブロックが無い: {bom:?}"
        );
    }

    /// An end of a wire that carries a net label is written as the label name.
    /// ネットラベルが付いているワイヤの端は、そのラベル名で書かれる。
    #[test]
    fn a_wire_end_with_a_net_label_is_written_as_the_label_name() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        let label = Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(0.0, 0.0),
            name: "24V".into(),
            rotation: 0,
            attrs: Default::default(),
        });
        for e in [
            resistor("R1", 20.0, 0.0),
            wire_between((0.0, 0.0), (12.5, 0.0)),
            label,
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let row = data_rows(&wire_list_csv(&project))[0].clone();
        assert_eq!(&row[1..3], ["24V", "R1:1"]);
    }

    fn net_label(name: &str, x: f64, y: f64) -> Entity {
        Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(x, y),
            name: name.into(),
            rotation: 0,
            attrs: Default::default(),
        })
    }

    /// A wire end on a net label resolves through the net to the single device pin on the other side (G18), when exactly one other pin belongs to that net.
    /// ネットラベルに届いたワイヤの端は、そのネットに他のピンがちょうど1つだけあれば、そのデバイスのピンまで辿って解決される (G18)。
    #[test]
    fn a_label_end_resolves_to_the_one_to_one_device() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        for e in [
            resistor("R1", 20.0, 0.0),
            wire_between((0.0, 0.0), (12.5, 0.0)),
            net_label("N1", 0.0, 0.0),
            resistor("R2", 100.0, 0.0),
            wire_between((92.5, 0.0), (80.0, 0.0)),
            net_label("N1", 80.0, 0.0),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let rows = data_rows(&wire_list_csv(&project));
        let ends: Vec<(String, String)> = rows.iter().map(|r| (r[1].clone(), r[2].clone())).collect();
        assert!(ends.contains(&("R1:1".to_string(), "R2:1".to_string())), "{ends:?}");
        for row in &rows {
            assert_eq!(row[4], "", "1対1で解決できたので備考は空欄: {row:?}");
        }
    }

    /// The net still resolves correctly when it is stitched together purely by two same-named net label instances with no direct wire between them (a chain through two labels), and both wires in the chain independently resolve to the device across the chain.
    /// 直接の配線が無くても同名のネットラベル2つだけで繋がったネット (2つのラベルを介した鎖) でも正しく解決され、鎖の両側のワイヤがそれぞれ反対側のデバイスへ解決される。
    #[test]
    fn the_net_chains_through_two_same_named_labels() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        for e in [
            resistor("R1", 20.0, 0.0),
            wire_between((0.0, 0.0), (12.5, 0.0)),
            net_label("CHAIN", 0.0, 0.0),
            resistor("R2", 500.0, 500.0),
            wire_between((492.5, 500.0), (480.0, 500.0)),
            net_label("CHAIN", 480.0, 500.0),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let rows = data_rows(&wire_list_csv(&project));
        let ends: Vec<(String, String)> = rows.iter().map(|r| (r[1].clone(), r[2].clone())).collect();
        assert_eq!(rows.len(), 1, "2本の配線で1つの接続: {rows:?}");
        assert!(ends.contains(&("R1:1".to_string(), "R2:1".to_string())), "R1側の鎖: {ends:?}");
    }

    /// Three devices on one label give two rows from terminal to terminal, so no row ends on the label name.
    /// 同じラベルに3つの機器があるときは、端子から端子への2行になり、ラベル名で終わる行は無い。
    #[test]
    fn three_devices_on_a_label_give_two_rows_between_terminals() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        for e in [
            resistor("R1", 20.0, 0.0),
            wire_between((0.0, 0.0), (12.5, 0.0)),
            net_label("N2", 0.0, 0.0),
            resistor("R2", 100.0, 0.0),
            wire_between((92.5, 0.0), (80.0, 0.0)),
            net_label("N2", 80.0, 0.0),
            resistor("R3", 200.0, 0.0),
            wire_between((192.5, 0.0), (180.0, 0.0)),
            net_label("N2", 180.0, 0.0),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let rows = data_rows(&wire_list_csv(&project));
        let ends: Vec<(&str, &str, &str)> = rows.iter().map(|r| (r[1].as_str(), r[2].as_str(), r[4].as_str())).collect();
        assert_eq!(ends, [("R1:1", "R2:1", ""), ("R2:1", "R3:1", "")], "{rows:?}");
    }

    /// A net that is entirely label-to-label with no device pin anywhere leaves the label name in place on both ends and remarks `none` (nothing to reach), which is a different reason from the multi-ended one.
    /// どこにもデバイスのピンが無い、ラベル同士だけのネットは両端ともラベル名のまま残り、備考は多端点とは別の「none」(辿る先が無い) になる。
    #[test]
    fn a_label_to_label_net_with_no_device_keeps_the_label_name() {
        let project = one_wire_project(|_| {});
        let sid = project.sheets[0].id;
        let mut project = project;
        let sheet = project.sheet_mut(sid).unwrap();
        for e in [net_label("N3", 0.0, 0.0), net_label("N3", 10.0, 0.0)] {
            sheet.entities.insert(e.id(), e);
        }
        let row = data_rows(&wire_list_csv(&project))[0].clone();
        assert_eq!(&row[1..3], ["N3", "N3"], "{row:?}");
        assert_eq!(row[4], REMARK_NO_DEVICE, "{row:?}");
    }

    fn connector(reference: &str, mate: Option<&str>, x: f64, y: f64) -> Entity {
        let mut attrs = std::collections::BTreeMap::new();
        if let Some(m) = mate {
            attrs.insert(crate::mate::MATES_WITH_ATTR.to_string(), m.to_string());
        }
        Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "connector_plug".into(),
            at: Point::new(x, y),
            rotation: 0,
            mirror: false,
            reference: reference.into(),
            value: String::new(),
            attrs,
        })
    }

    /// A wire ending on a connector that declares a mate carries the mate's reference designator in the wire list's mate column (G14).
    /// 嵌合相手を宣言したコネクタに届くワイヤは、電線リストの嵌合相手列にその参照記号を載せる (G14)。
    #[test]
    fn wire_list_carries_the_declared_mate() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        for e in [
            connector("J1", Some("J12"), 20.0, 0.0),
            resistor("R1", 0.0, 0.0),
            wire_between((7.5, 0.0), (12.5, 0.0)),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let row = data_rows(&wire_list_csv(&project))[0].clone();
        assert_eq!(row[3], "J12");
    }

    /// A wire whose two ends are both connectors with their own declared mates lists both mates in the same order however the wire was drawn (G14).
    /// 両端とも嵌合相手を宣言したコネクタに届くワイヤは、どちら向きに描いても嵌合相手列に同じ並びで両方が載る (G14)。
    #[test]
    fn the_mate_column_does_not_depend_on_the_direction_the_wire_was_drawn() {
        let mate_column = |a: (f64, f64), b: (f64, f64)| {
            let mut project = Project::new("t");
            let sid = project.sheets[0].id;
            let sheet = project.sheet_mut(sid).unwrap();
            for e in [
                connector("J1", Some("J11"), 20.0, 0.0),
                connector("J2", Some("J22"), 60.0, 0.0),
                wire_between(a, b),
            ] {
                sheet.entities.insert(e.id(), e);
            }
            // 嵌合相手列はカンマ区切りの値を持つので、CSVの引用を挟まない行データで見る
            wire_list_rows(&project)[0][3].clone()
        };
        let forward = mate_column((12.5, 0.0), (52.5, 0.0));
        let backward = mate_column((52.5, 0.0), (12.5, 0.0));
        assert_eq!(forward, backward, "描いた向きで並びが変わらない");
        assert_eq!(forward, "J11, J22", "From側→To側の順");
    }

    /// A wire between two devices that neither is a connector with a declared mate leaves the mate column empty.
    /// どちらも嵌合相手を宣言したコネクタではない2つのデバイス間のワイヤは、嵌合相手列が空欄のままになる。
    #[test]
    fn wire_list_mate_column_is_empty_without_a_declaration() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        for e in [resistor("R1", 0.0, 0.0), resistor("R2", 50.0, 0.0), wire_between((7.5, 0.0), (42.5, 0.0))] {
            sheet.entities.insert(e.id(), e);
        }
        let row = data_rows(&wire_list_csv(&project))[0].clone();
        assert_eq!(row[3], "");
    }

    /// An end of a wire that touches nothing is left empty in the list.
    /// 何にも接続していないワイヤの端は、リストでは空欄になる。
    #[test]
    fn an_unconnected_wire_end_is_empty() {
        let project = one_wire_project(|_| {});
        let row = data_rows(&wire_list_csv(&project))[0].clone();
        assert_eq!(&row[1..3], ["", ""], "両端とも未接続なら From/To とも空欄");
    }

    /// Of the two ends, the one whose text sorts first alphabetically becomes From, so the same wire always yields the same From and To no matter which end was drawn first.
    /// 両端のうち表記の辞書順で小さい方がFromになるので、どちら向きに描いたワイヤでもFrom/Toは常に同じになる。
    #[test]
    fn from_is_the_alphabetically_smaller_of_the_two_ends() {
        for (a, b) in [((107.5, 50.0), (142.5, 50.0)), ((142.5, 50.0), (107.5, 50.0))] {
            let mut project = Project::new("t");
            let sid = project.sheets[0].id;
            let sheet = project.sheet_mut(sid).unwrap();
            for e in [
                resistor("R1", 100.0, 50.0),
                resistor("R2", 150.0, 50.0),
                wire_between(a, b),
            ] {
                sheet.entities.insert(e.id(), e);
            }
            let row = data_rows(&wire_list_csv(&project))[0].clone();
            assert_eq!(&row[1..3], ["R1:2", "R2:1"], "描いた向きで結果が変わらない");
        }
    }

    /// When only one end is connected, that end is always From and the empty one is always To.
    /// 片側だけ接続しているワイヤでは、接続している方が必ずFrom、空欄の方が必ずToになる。
    #[test]
    fn a_connected_end_becomes_from_and_the_unconnected_end_becomes_to() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        for e in [
            resistor("R1", 100.0, 50.0),
            wire_between((107.5, 50.0), (140.0, 50.0)),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let row = data_rows(&wire_list_csv(&project))[0].clone();
        assert_eq!(&row[1..3], ["R1:2", ""]);
    }

    /// Both sides of a feed-through terminal share one terminal number, so wires on the inside and the outside of the same terminal are both written as "TB1:1".
    /// 貫通端子の左右は同じ端子番号なので、同じ端子の内側・外側につながる電線はどちらも「TB1:1」と書かれる。
    #[test]
    fn both_sides_of_a_feed_through_terminal_use_the_same_terminal_number() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        // 2極端子台TB1を(100,50)へ。端子1は y=47.5、左右の接続点は x=97.5 / 102.5
        let tb = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "terminal_block_2p".into(),
            at: Point::new(100.0, 50.0),
            rotation: 0,
            mirror: false,
            reference: "TB1".into(),
            value: String::new(),
            attrs: Default::default(),
        });
        for e in [
            tb,
            resistor("R1", 80.0, 47.5),
            wire_between((87.5, 47.5), (97.5, 47.5)),
            wire_between((102.5, 47.5), (120.0, 47.5)),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let rows = data_rows(&wire_list_csv(&project));
        let ends: Vec<_> = rows.iter().map(|r| (r[1].clone(), r[2].clone())).collect();
        assert!(ends.contains(&("R1:2".to_string(), "TB1:1".to_string())), "内側: {ends:?}");
        assert!(ends.contains(&("TB1:1".to_string(), String::new())), "外側: {ends:?}");
    }

    /// The wire list keeps the wire-number column introduced with wire numbering: it holds the number written on the wire, or is empty when the wire is not numbered yet.
    /// 電線リストには線番採番で入った線番の列があり、そのワイヤに書かれた線番が入る (未採番なら空欄)。
    #[test]
    fn wire_list_has_a_wire_number_column() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        for (net, y) in [(Some("12".to_string()), 0.0), (None, 20.0)] {
            let mut e = wire_between((0.0, y), (10.0, y));
            if let Entity::Wire(w) = &mut e {
                w.net = net;
            }
            sheet.entities.insert(e.id(), e);
        }
        let numbers: Vec<String> = data_rows(&wire_list_csv(&project))
            .iter()
            .map(|r| r[5].clone())
            .collect();
        assert!(numbers.contains(&"12".to_string()), "線番12の行: {numbers:?}");
        assert!(numbers.contains(&String::new()), "未採番は空欄: {numbers:?}");
    }

    /// The wire list keeps the harness column: it carries the name of the harness boundary that fully encloses the wire, and stays empty for wires outside every harness.
    /// 電線リストにはハーネス列があり、そのワイヤを完全に囲んでいるハーネス境界の名前が入る (どの囲みにも入らない線は空欄)。
    #[test]
    fn wire_list_has_a_harness_column() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        let mut inside = wire_between((60.0, 60.0), (140.0, 60.0));
        if let Entity::Wire(w) = &mut inside {
            w.net = Some("1".into());
        }
        let mut outside = wire_between((200.0, 200.0), (250.0, 200.0));
        if let Entity::Wire(w) = &mut outside {
            w.net = Some("2".into());
        }
        let h = Entity::Harness(Harness {
            id: Uuid::new_v4(),
            points: crate::harness::rect_points(Point::new(50.0, 50.0), Point::new(150.0, 100.0)),
            name: "W1".into(),
            note: String::new(),
        });
        for e in [inside, outside, h] {
            sheet.entities.insert(e.id(), e);
        }
        let rows = data_rows(&wire_list_csv(&project));
        let by_no = |no: &str| {
            rows.iter().find(|r| r[5] == no).unwrap_or_else(|| panic!("線番{no}の行: {rows:?}")).clone()
        };
        assert_eq!(by_no("1")[10], "W1", "囲まれた線");
        assert_eq!(by_no("2")[10], "", "囲みの外は空欄");
    }

    /// The symbol column of the parts list prints each symbol's Japanese name, not its library key.
    /// 部品表のシンボルの列には、ライブラリのキーではなくシンボルの日本語名が出る。
    #[test]
    fn bom_prints_the_japanese_symbol_name() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let e = sym("R1", "10k");
        project.sheet_mut(sid).unwrap().entities.insert(e.id(), e);
        let name = crate::symbol::resolve_symbol("resistor").unwrap().name_ja;
        assert_eq!(data_rows(&bom_csv(&project))[0][3], name);
    }

    /// A symbol without a Japanese name is printed with its English name, without any name with its key, and an unknown symbol with its key.
    /// 日本語名の無いシンボルは英語名、名前がどちらも無いシンボルと定義の見つからないシンボルはキーで出る。
    #[test]
    fn bom_symbol_cell_falls_back_to_the_name_and_then_the_key() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        for (r, id) in [("R1", "test_english"), ("R2", "test_nameless"), ("R3", "test_unknown")] {
            let mut e = sym(r, "");
            if let Entity::Symbol(s) = &mut e {
                s.symbol_id = id.into();
            }
            sheet.entities.insert(e.id(), e);
        }
        let rows = base_bom_rows_with(&project, |_| {
            let mut english = crate::symbol::test_net_mark("test_english", "");
            english.name_ja = " ".into();
            let mut nameless = crate::symbol::test_net_mark("test_nameless", "");
            nameless.name_ja = String::new();
            nameless.name = String::new();
            vec![english, nameless]
        });
        let cells: Vec<&str> = rows.iter().map(|r| r[3].as_str()).collect();
        assert_eq!(cells, ["Net mark", "test_nameless", "test_unknown"]);
    }

    /// Two different symbols that happen to share a name stay on separate rows of the parts list.
    /// 名前が同じでも別のシンボルは、部品表で別の行のままになる。
    #[test]
    fn bom_keeps_two_symbols_with_the_same_name_on_separate_rows() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        for (r, id) in [("X1", "test_a"), ("X2", "test_b")] {
            let mut e = sym(r, "SAME");
            if let Entity::Symbol(s) = &mut e {
                s.symbol_id = id.into();
            }
            sheet.entities.insert(e.id(), e);
        }
        let rows = base_bom_rows_with(&project, |_| {
            ["test_a", "test_b"].map(|id| crate::symbol::test_net_mark(id, "")).to_vec()
        });
        assert_eq!(rows.len(), 2, "{rows:?}");
        assert_eq!((rows[0][3].as_str(), rows[1][3].as_str()), ("ネットの印", "ネットの印"));
    }

    /// The colour column of the wire list prints the Japanese name of a standard colour and leaves any other text as typed.
    /// 電線リストの線色の列は、標準の色を日本語名で出し、それ以外の文字は入力のまま出す。
    #[test]
    fn wire_list_prints_japanese_colour_names() {
        for (stored, printed) in [("red", "赤"), ("light_blue", "水色"), ("水色", "水色"), ("TB-Rd", "TB-Rd"), ("", "")] {
            let project = one_wire_project(|w| w.color = stored.into());
            assert_eq!(data_rows(&wire_list_csv(&project))[0][6], printed, "{stored:?}");
        }
    }

    /// A wire stored as light_blue still finds its part number in a table row written as 水色.
    /// light_blueで保存した配線も、「水色」と書いた電線品番表の行から品番を引ける。
    #[test]
    fn wire_list_finds_the_part_number_from_a_japanese_table_row() {
        let mut project = one_wire_project(|w| {
            w.color = "light_blue".into();
            w.sq = 0.3;
        });
        project.wire_parts = vec![WirePart {
            part_no: "SAMPLE0001".into(),
            color: "水色".into(),
            sq: 0.3,
            note: String::new(),
        }];
        let row = data_rows(&wire_list_csv(&project))[0].clone();
        assert_eq!((row[6].as_str(), row[9].as_str()), ("水色", "SAMPLE0001"));
    }

    /// The wire list contains each wire's color, gauge, length and part number.
    /// 電線リストには各ワイヤの線色・線径・長さ・品番が載る。
    #[test]
    fn wire_list_contains_attributes() {
        let project = one_wire_project(|w| {
            w.color = "red".into();
            w.sq = 0.75;
            w.length_m = Some(0.4);
            w.part_no = Some("SAMPLE0001".into());
        });
        let row = data_rows(&wire_list_csv(&project))[0].clone();
        assert_eq!(&row[6..11], ["赤", "0.75", "0.4", "SAMPLE0001", ""]);
    }

    /// The part-number column of the wire list is filled from the project's wire-part table (colour + gauge), so wires never have to be given a part number one by one.
    /// 電線リストの品番列はプロジェクトの電線品番表 (線色+線径) から埋まるので、ワイヤ1本ずつ品番を書く必要はない。
    #[test]
    fn wire_list_part_number_comes_from_the_wire_part_table() {
        let mut project = one_wire_project(|w| {
            w.color = "水色".into();
            w.sq = 0.3;
        });
        project.wire_parts = vec![WirePart {
            part_no: "SAMPLE0001".into(),
            color: "水色".into(),
            sq: 0.3,
            note: String::new(),
        }];
        assert_eq!(data_rows(&wire_list_csv(&project))[0][9], "SAMPLE0001");
    }

    /// A combination that is not in the wire-part table leaves the part-number column empty.
    /// 電線品番表に無い線色+線径の組み合わせは、品番の列が空欄のままになる。
    #[test]
    fn wire_list_part_number_is_empty_when_the_table_has_no_match() {
        let mut project = one_wire_project(|w| {
            w.color = "橙".into();
            w.sq = 2.0;
        });
        project.wire_parts = vec![WirePart {
            part_no: "SAMPLE0001".into(),
            color: "水色".into(),
            sq: 0.3,
            note: String::new(),
        }];
        assert_eq!(data_rows(&wire_list_csv(&project))[0][9], "");
    }

    /// A part number written on the wire itself is kept in the list even when the table says otherwise.
    /// ワイヤ自身に書かれた品番は、表に別の品番があってもそのまま電線リストに載る。
    #[test]
    fn wire_list_keeps_a_part_number_written_on_the_wire() {
        let mut project = one_wire_project(|w| {
            w.color = "水色".into();
            w.sq = 0.3;
            w.part_no = Some("MY-WIRE-9".into());
        });
        project.wire_parts = vec![WirePart {
            part_no: "SAMPLE0001".into(),
            color: "水色".into(),
            sq: 0.3,
            note: String::new(),
        }];
        assert_eq!(data_rows(&wire_list_csv(&project))[0][9], "MY-WIRE-9");
    }

    /// A wire with no measured length leaves the length column empty (lengths come back from the 3D routing later).
    /// 長さが決まっていないワイヤの長さ列は空欄になる (長さは後で3D配線から書き戻される)。
    #[test]
    fn wire_list_length_is_empty_until_it_is_known() {
        let project = one_wire_project(|w| w.length_m = None);
        assert_eq!(data_rows(&wire_list_csv(&project))[0][8], "");
    }

    /// Rows are sorted by From then To within each sheet, so exporting the same drawing twice gives byte-identical files.
    /// 行はシートごとにFrom→Toの順に並ぶので、同じ図面を2回出力すると全く同じファイルになる。
    #[test]
    fn rows_are_sorted_by_from_then_to() {
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        for e in [
            resistor("R1", 100.0, 50.0),
            resistor("R2", 150.0, 50.0),
            resistor("R3", 200.0, 50.0),
            wire_between((157.5, 50.0), (192.5, 50.0)),
            wire_between((107.5, 50.0), (142.5, 50.0)),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let froms: Vec<String> = data_rows(&wire_list_csv(&project))
            .iter()
            .map(|r| r[1].clone())
            .collect();
        assert_eq!(froms, vec!["R1:2", "R2:2"]);
    }

    /// A single-line cable gives one From-To row per core, end to end: the board pin reached through the breakout wire, the plug pin the core lands on, the core colour, the cable gauge, length and part, the cable as harness and the "cable/core" column; its breakout wires get no rows of their own.
    /// 1本線のケーブルは芯ごとに端から端まで1行になる: 分岐の配線の先の基板のピン、芯が着くプラグのピン、芯の色、ケーブルの線径・長さ・型番、ハーネス列にケーブル、「ケーブル/芯」の列。分岐の配線だけの行は出ない。
    #[test]
    fn a_run_cable_gives_one_wire_list_row_per_core() {
        let lte = crate::cable::test_support::lte_sheet();
        let project = crate::cable::test_support::project_with(lte.sheet);
        let rows = wire_list_rows(&project);
        assert_eq!(rows.len(), 4, "{rows:?}");
        assert_eq!(
            rows[0],
            ["Sheet1", "J45:1", "USB1:1", "", "", "", "赤", "0.2", "0.3", "", "W45", "W45/VBUS"]
                .map(String::from)
                .to_vec()
        );
        assert_eq!(rows[3][11], "W45/GND");
    }

    /// When a breakout wire ends on a net label and nothing else on the sheet carries that label (the continuation is on another sheet), the core's row shows the label name and the "none" remark.
    /// 分岐の配線の先がネットラベルで、シート上にそのラベルを持つ他の相手が無いとき (続きは別シート)、芯の行はラベル名と備考「none」を出す。
    #[test]
    fn a_breakout_wire_ending_on_a_label_shows_the_label() {
        let mut lte = crate::cable::test_support::lte_sheet();
        // VBUS の分岐の配線を J45 から外し、上へ (77.5, 60) まで延ばしてネットラベルで終える
        // (水平のままだと線分が J45 のピン1 (57.5, 92.5) の上を通り、ピンに繋がってしまう)
        if let Some(Entity::Wire(w)) = lte.sheet.entities.get_mut(&lte.wires[0]) {
            w.points = vec![Point::new(77.5, 92.5), Point::new(77.5, 60.0)];
        }
        let label = Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(77.5, 60.0),
            name: "LTE_VBUS".into(),
            rotation: 0,
            attrs: Default::default(),
        });
        crate::cable::test_support::insert(&mut lte.sheet, label);
        let project = crate::cable::test_support::project_with(lte.sheet);
        let rows = wire_list_rows(&project);
        let vbus = rows.iter().find(|r| r[11] == "W45/VBUS").expect("VBUS の行");
        assert_eq!(
            (vbus[1].as_str(), vbus[2].as_str(), vbus[4].as_str()),
            ("LTE_VBUS", "USB1:1", REMARK_NO_DEVICE)
        );
    }

    /// Wires that are cores of a cable (breakout wires of a single-line cable, and wires crossed by a definition line) are not added again to the BOM wire roll-up, since the cable row already counts them.
    /// ケーブルの芯になっている配線 (1本線のケーブルの分岐の配線と、定義線が横切った配線) は、ケーブル行が数えているので部品表の電線集約に重ねて足さない。
    #[test]
    fn cable_core_wires_are_not_counted_as_loose_wire() {
        let mut lte = crate::cable::test_support::lte_sheet();
        for id in &lte.wires {
            if let Some(Entity::Wire(w)) = lte.sheet.entities.get_mut(id) {
                w.part_no = Some("WIRE-A".into());
                w.length_m = Some(0.5);
            }
        }
        let mut loose = crate::cable::test_support::wire(&[(10.0, 200.0), (30.0, 200.0)]);
        loose.part_no = Some("WIRE-A".into());
        loose.length_m = Some(1.0);
        let loose_id = crate::cable::test_support::insert(&mut lte.sheet, Entity::Wire(loose));
        let mut project = crate::cable::test_support::project_with(lte.sheet);
        let wire_rows = |p: &Project| {
            bom_rows(p)
                .into_iter()
                .filter(|r| r[3] == BOM_WIRE_KIND)
                .map(|r| r[..5].to_vec())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            wire_rows(&project),
            vec![vec![String::new(), String::new(), "WIRE-A".into(), BOM_WIRE_KIND.into(), "1.00 m".into()]]
        );
        // 定義線ケーブルで遊びの配線を芯1にすると、その配線も数えない
        let defline = Cable {
            device: None,
            id: Uuid::new_v4(),
            reference: "W1".into(),
            part_no: String::new(),
            core_count: 1,
            sq: 0.0,
            points: vec![Point::new(20.0, 195.0), Point::new(20.0, 205.0)],
            cores: vec![CableCore { core: "1".into(), wire: Some(loose_id), ..Default::default() }],
            shield: None,
            length_m: None,
            run: Vec::new(),
        };
        crate::cable::test_support::insert(&mut project.sheets[0], Entity::Cable(defline));
        assert!(wire_rows(&project).is_empty(), "{:?}", wire_rows(&project));
    }

    /// A static plug or socket carrying a pole number shows it in the wire list (X44A:2) instead of its only pin 1; one without a pole is unchanged.
    /// 極番号 (pole) を持つ静的なプラグ・ソケットは、電線リストで唯一のピン1の代わりにその極番号 (X44A:2) で表記される。極番号の無いものは従来どおり。
    #[test]
    fn wire_list_shows_the_pole_of_a_mate_half() {
        let from = |pole: Option<&str>| {
            let mut project = Project::new("t");
            let sid = project.sheets[0].id;
            let sheet = project.sheet_mut(sid).unwrap();
            let mut plug = connector("X44A", None, 20.0, 0.0);
            if let (Some(p), Entity::Symbol(s)) = (pole, &mut plug) {
                s.attrs.insert(crate::mate::POLE_ATTR.to_string(), p.to_string());
            }
            for e in [plug, resistor("R1", 0.0, 0.0), wire_between((7.5, 0.0), (12.5, 0.0))] {
                sheet.entities.insert(e.id(), e);
            }
            let row = wire_list_rows(&project)[0].clone();
            (row[1].clone(), row[2].clone())
        };
        assert_eq!(from(Some("2")), ("R1:2".to_string(), "X44A:2".to_string()));
        assert_eq!(from(None), ("R1:2".to_string(), "X44A:1".to_string()));
    }

    /// A run-cable core that lands on a port pin shows its contact in the From-To row (39:U3/VBUS).
    /// ポートのピンに着く区間ケーブルの芯は、From-To の行に接点を書く (39:U3/VBUS)。
    #[test]
    fn a_core_on_a_port_pin_shows_its_contact() {
        use crate::block::port_fixtures::{port_block, USB};
        let mut lte = crate::cable::test_support::lte_sheet();
        let mut hub = port_block("39", 200.0, 100.0, "left", "U3", &USB);
        hub.id = lte.usb;
        lte.sheet.entities.insert(lte.usb, Entity::Symbol(hub));
        let Entity::Cable(c) = lte.sheet.entities.get_mut(&lte.cable).unwrap() else { panic!() };
        for core in &mut c.cores {
            core.end_b = Some(CoreEnd::Pin { part: lte.usb, pin: "U3".into(), index: None, contact: Some(core.core.clone()) });
        }
        let project = crate::cable::test_support::project_with(lte.sheet);
        let rows = wire_list_rows(&project);
        let ends: Vec<String> = rows.iter().map(|r| format!("{} {}", r[1], r[2])).collect();
        assert!(ends.contains(&"39:U3/VBUS J45:1".to_string()) || ends.contains(&"J45:1 39:U3/VBUS".to_string()), "{ends:?}");
    }

    /// The wire list keeps one row for a wire between two USB ports, from port pin to port pin, with no contact in the text.
    /// 電線リストでは、2つの USB ポートの間の配線はポートのピンからポートのピンへの1行のまま (接点は書かない)。
    #[test]
    fn a_usb_wire_is_one_wire_list_row() {
        use crate::block::port_fixtures::{pin_at, port_block, USB};
        let mut project = Project::new("t");
        let sid = project.sheets[0].id;
        let sheet = project.sheet_mut(sid).unwrap();
        let hub = Entity::Symbol(port_block("39", 100.0, 100.0, "right", "U3", &USB));
        let dongle = Entity::Symbol(port_block("LTE1", 200.0, 100.0, "left", "P1", &USB));
        let (h, d) = (hub.id(), dongle.id());
        sheet.entities.insert(h, hub);
        sheet.entities.insert(d, dongle);
        let (a, b) = (pin_at(sheet, h, "U3"), pin_at(sheet, d, "P1"));
        let w = wire_between((a.x, a.y), (b.x, b.y));
        sheet.entities.insert(w.id(), w);
        let rows = wire_list_rows(&project);
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0][1].as_str(), rows[0][2].as_str()), ("39:U3", "LTE1:P1"));
    }

    /// A project with the given views of a unit: (sheet index, reference, value, pins json).
    fn project_of_views(views: &[(usize, &str, &str, &str)]) -> Project {
        let mut project = Project::new("t");
        for _ in 1..=views.iter().map(|v| v.0).max().unwrap_or(0) {
            project.sheets.push(Sheet::new("Sheet", PaperSize::A3, Orientation::Landscape));
        }
        for (i, (sheet, reference, value, pins)) in views.iter().enumerate() {
            let e = crate::block::test_view(reference, value, 40.0 + 100.0 * i as f64, 40.0, pins);
            project.sheets[*sheet].entities.insert(e.id(), e);
        }
        project
    }

    /// Views of one reference on several sheets are one part in the parts list: the reference is listed once and the quantity is 1, while a view of another reference with the same part number adds one more.
    /// 同じ参照記号の部分表示は、いくつのシートにあっても部品表では1つの部品: 参照記号は1回だけ載り数量は1。同じ型番の別の参照記号の部分表示は1つ増える。
    #[test]
    fn views_on_two_sheets_count_once_in_the_bom() {
        let project = project_of_views(&[
            (0, "U7", "P24X", r#"{"left":[{"no":"1"}]}"#),
            (1, "U7", "P24X", r#"{"left":[{"no":"2"}]}"#),
            (1, "U8", "P24X", r#"{"left":[{"no":"1"}]}"#),
        ]);
        let rows = base_bom_rows(&project);
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!((rows[0][1].as_str(), rows[0][2].as_str(), rows[0][4].as_str()), ("U7, U8", "P24X", "2"));
        let only_u7 = base_bom_rows(&project_of_views(&[
            (0, "U7", "P24X", r#"{"left":[{"no":"1"}]}"#),
            (1, "U7", "P24X", r#"{"left":[{"no":"2"}]}"#),
        ]));
        assert_eq!((only_u7[0][1].as_str(), only_u7[0][4].as_str()), ("U7", "1"));
    }

    /// The parts list takes the part number of a unit from the first view, in sheet order, that has a non-blank one.
    /// 部品表の型番は、シートの並び順で最初の「型番が空でない」部分表示から取る。
    #[test]
    fn the_bom_takes_the_part_number_from_the_first_view_that_has_one() {
        let project = project_of_views(&[
            (0, "U7", "  ", r#"{"left":[{"no":"1"}]}"#),
            (1, "U7", "P24X", r#"{"left":[{"no":"2"}]}"#),
            (2, "U7", "P24Y", r#"{"left":[{"no":"3"}]}"#),
        ]);
        let rows = base_bom_rows(&project);
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!((rows[0][1].as_str(), rows[0][2].as_str(), rows[0][4].as_str()), ("U7", "P24X", "1"));
    }

    /// Blocks that are not views still count one each, even with the same reference and part number.
    /// 部分表示の印が無い普通のブロックは、参照記号と型番が同じでも今までどおり1個ずつ数える。
    #[test]
    fn plain_blocks_still_count_one_each_in_the_bom() {
        let mut project = Project::new("t");
        for x in [40.0, 140.0] {
            let e = crate::block::test_block("U7", "P24X", x, 40.0, r#"{"left":[{"no":"1"}]}"#);
            project.sheets[0].entities.insert(e.id(), e);
        }
        assert_eq!(base_bom_rows(&project)[0][4], "2");
    }

    fn put(project: &mut Project, sheet: usize, entities: impl IntoIterator<Item = Entity>) {
        for e in entities {
            project.sheets[sheet].entities.insert(e.id(), e);
        }
    }

    fn label(name: &str, x: f64, y: f64) -> Entity {
        Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(x, y),
            name: name.into(),
            rotation: 0,
            attrs: Default::default(),
        })
    }

    /// 指定のシンボルを置いたもの。
    fn part(symbol_id: &str, reference: &str, value: &str) -> Entity {
        let mut e = sym(reference, value);
        if let Entity::Symbol(s) = &mut e {
            s.symbol_id = symbol_id.into();
        }
        e
    }

    /// A wire on a renumbered terminal is written with the terminal's new number.
    /// 端子番号を振り直した端子台に届く電線は、新しい端子番号で表記される。
    #[test]
    fn wire_ends_on_a_renumbered_terminal_use_the_new_number() {
        let mut project = Project::new("t");
        let mut tb = part("terminal_block_3p", "TB1", "");
        let Entity::Symbol(s) = &mut tb else { unreachable!() };
        s.attrs.insert("terminal_numbers".into(), "11,12,13".into());
        let def = crate::symbol::resolve_symbol("terminal_block_3p").unwrap();
        let at = pin_positions(s, &def).into_iter().find(|(no, _)| no == "2").unwrap().1;
        put(&mut project, 0, [tb, resistor("R1", 100.0, at.y), wire_between((at.x, at.y), (92.5, at.y))]);
        let defs = crate::symbol::sheet_symbol_defs(&project.sheets[0]);
        assert_eq!(endpoint_label(&project.devices, &project.sheets[0], &defs, &at), "TB1:12");
        let row = wire_list_rows(&project).remove(0);
        assert_eq!(&row[1..3], ["R1:1", "TB1:12"], "{row:?}");
    }

    /// Blanks around a net label name are not written in the wire list.
    /// ネットラベル名の前後の空白は、電線リストに書かれない。
    #[test]
    fn blanks_around_a_label_name_are_not_listed() {
        let mut project = Project::new("t");
        put(&mut project, 0, [resistor("R1", 0.0, 0.0), wire_between((7.5, 0.0), (30.0, 0.0)), label("P24 ", 30.0, 0.0)]);
        let row = wire_list_rows(&project).remove(0);
        assert_eq!(&row[1..3], ["P24", "R1:2"], "{row:?}");
    }

    /// 電線リストの行を (From, To, 備考) にしたもの。
    fn ends(project: &Project) -> Vec<(String, String, String)> {
        let mut rows: Vec<(String, String, String)> =
            wire_list_rows(project).into_iter().map(|r| (r[1].clone(), r[2].clone(), r[4].clone())).collect();
        rows.sort();
        rows
    }

    fn end(from: &str, to: &str, remark: &str) -> (String, String, String) {
        (from.into(), to.into(), remark.into())
    }

    fn vertical_resistor(reference: &str, x: f64, y: f64) -> Entity {
        let mut e = resistor(reference, x, y);
        if let Entity::Symbol(s) = &mut e {
            s.rotation = 90;
        }
        e
    }

    fn junction(x: f64, y: f64) -> Entity {
        Entity::Junction(Junction { id: Uuid::new_v4(), at: Point::new(x, y) })
    }

    /// R2:1 (0,0) と R3:1 (100,0) を結ぶ電線の (30,0) へ、R1:2 (20,40) から電線を下ろした図。
    fn t_branch_project() -> Project {
        let mut project = Project::new("t");
        let mut branch = wire_between((20.0, 40.0), (30.0, 0.0));
        if let Entity::Wire(w) = &mut branch {
            w.points.insert(1, Point::new(30.0, 40.0));
        }
        put(&mut project, 0, [
            resistor("R1", 12.5, 40.0),
            vertical_resistor("R2", 0.0, 7.5),
            vertical_resistor("R3", 100.0, 7.5),
            wire_between((0.0, 0.0), (100.0, 0.0)),
            branch,
        ]);
        project
    }

    /// A T of three devices is the trunk first and then the branch, from the last device of the trunk.
    /// 3つの機器のT字は、幹の接続が先で、分岐の機器は幹の最後の機器からつなぐ。
    #[test]
    fn a_branch_on_a_junction_is_chained_after_the_trunk() {
        let mut project = t_branch_project();
        put(&mut project, 0, [junction(30.0, 0.0)]);
        let rows = ends(&project);
        assert_eq!(rows, vec![end("R1:2", "R3:1", ""), end("R2:1", "R3:1", "")]);
    }

    /// Without a junction dot, a wire ending in the middle of another wire is not connected, so that end stays blank.
    /// 接続点が無ければ、別の電線の途中で終わる端はつながっていないので空欄のままになる。
    #[test]
    fn an_end_on_the_middle_of_a_wire_without_a_junction_stays_empty() {
        let rows = ends(&t_branch_project());
        assert!(rows.contains(&end("R1:2", "", "")), "{rows:?}");
    }

    /// When one connection is drawn as two wires, it is one row from terminal to terminal.
    /// 1本の接続を2本の電線に分けて描いたときは、端子から端子への1行になる。
    #[test]
    fn a_wire_drawn_in_two_pieces_is_one_row() {
        let mut project = Project::new("t");
        put(&mut project, 0, [
            resistor("R1", 12.5, 0.0),
            resistor("R2", 87.5, 0.0),
            wire_between((20.0, 0.0), (50.0, 0.0)),
            wire_between((50.0, 0.0), (80.0, 0.0)),
        ]);
        assert_eq!(ends(&project), vec![end("R1:2", "R2:1", "")]);
    }

    /// A joined end with no other device on the connection is written as the connection's label name.
    /// つながった先に他の機器が無い端は、その接続のラベル名が書かれる。
    #[test]
    fn a_joined_end_without_a_device_lists_the_label_name() {
        let mut project = Project::new("t");
        put(&mut project, 0, [
            resistor("R1", 12.5, 0.0),
            wire_between((20.0, 0.0), (50.0, 0.0)),
            wire_between((50.0, 0.0), (80.0, 0.0)),
            label("P24", 80.0, 0.0),
        ]);
        let rows = ends(&project);
        assert_eq!(rows, vec![end("P24", "R1:2", REMARK_NO_DEVICE); 2]);
    }

    /// A wire end that is joined to nothing stays blank and has no remark.
    /// どこにもつながっていない電線の端は空欄で、備考も付かない。
    #[test]
    fn a_dangling_end_stays_empty_without_a_remark() {
        let mut project = Project::new("t");
        put(&mut project, 0, [resistor("R1", 12.5, 0.0), wire_between((20.0, 0.0), (50.0, 0.0))]);
        assert_eq!(ends(&project), vec![end("R1:2", "", "")]);
    }

    /// K1:A1 と R1:1 が、それぞれ別のシートで同じラベル P24 につながる図。
    fn two_sheet_label_project() -> Project {
        let mut project = Project::new("t");
        project.sheets.push(Sheet::new("2", PaperSize::A3, Orientation::Landscape));
        let mut coil = part("relay_coil", "K1", "");
        let Entity::Symbol(s) = &mut coil else { unreachable!() };
        s.at = Point::new(100.0, 100.0);
        let def = crate::symbol::resolve_symbol("relay_coil").unwrap();
        let a1 = pin_positions(s, &def).into_iter().find(|(no, _)| no == "A1").unwrap().1;
        put(&mut project, 0, [coil, wire_between((a1.x, a1.y), (a1.x, 20.0)), label("P24", a1.x, 20.0)]);
        put(&mut project, 1, [resistor("R1", 100.0, 0.0), wire_between((92.5, 0.0), (50.0, 0.0)), label("P24", 50.0, 0.0)]);
        project
    }

    /// A wire ending on a label lists the only device on the same label even when that device is on another sheet.
    /// ラベルで終わる電線は、同じラベルの機器が別のシートに1つだけあるときも、その機器が行き先に書かれる。
    #[test]
    fn a_label_end_reaches_the_only_device_on_another_sheet() {
        let rows = wire_list_rows(&two_sheet_label_project());
        assert_eq!(&rows[0][1..3], ["K1:A1", "R1:1"], "{rows:?}");
        assert_eq!(rows[0][4], "", "{rows:?}");
    }

    /// When several devices on other sheets share the label, they are chained terminal to terminal in reading order.
    /// 同じラベルの機器が別のシートに複数あるときは、読み順に端子から端子へつないだ行になる。
    #[test]
    fn devices_sharing_a_label_on_other_sheets_are_chained() {
        let mut project = two_sheet_label_project();
        put(&mut project, 1, [resistor("R2", 100.0, 50.0), wire_between((92.5, 50.0), (50.0, 50.0)), label("P24", 50.0, 50.0)]);
        let rows = wire_list_rows(&project);
        let ends: Vec<(&str, &str, &str)> = rows.iter().map(|r| (r[1].as_str(), r[2].as_str(), r[4].as_str())).collect();
        assert_eq!(ends, [("K1:A1", "R1:1", ""), ("R1:1", "R2:1", "")], "{rows:?}");
    }

    /// The mate column also shows the mate declared by a connector that is reached through a label on another sheet.
    /// 別のシートのコネクタへラベル越しに届くときも、そのコネクタの嵌合相手が嵌合相手列に書かれる。
    #[test]
    fn the_mate_of_a_connector_on_another_sheet_is_listed() {
        let mut project = Project::new("t");
        project.sheets.push(Sheet::new("2", PaperSize::A3, Orientation::Landscape));
        put(&mut project, 0, [resistor("R1", 12.5, 0.0), wire_between((20.0, 0.0), (50.0, 0.0)), label("S1", 50.0, 0.0)]);
        let mut plug = connector("J1", Some("J12"), 100.0, 0.0);
        let Entity::Symbol(s) = &mut plug else { unreachable!() };
        let def = crate::symbol::resolve_symbol("connector_plug").unwrap();
        let pin = pin_positions(s, &def)[0].1;
        put(&mut project, 1, [plug, label("S1", pin.x, pin.y), wire_between((pin.x, pin.y), (pin.x, 40.0))]);
        let rows = wire_list_rows(&project);
        let row = rows.iter().find(|r| r[0] == project.sheets[0].name && r[2] == "R1:2").expect("1枚目の行");
        assert_eq!((row[1].as_str(), row[3].as_str()), ("J1:1", "J12"), "{rows:?}");
    }

    /// A wire without a wire number shows the label name of its connection in the wire number column.
    /// 線番の無い電線は、線番の欄にその接続のラベル名が書かれる。
    #[test]
    fn a_wire_without_a_number_shows_the_label_name_as_its_number() {
        let mut project = Project::new("t");
        put(&mut project, 0, [resistor("R1", 0.0, 0.0), wire_between((7.5, 0.0), (30.0, 0.0)), label("P24", 30.0, 0.0)]);
        assert_eq!(wire_list_rows(&project)[0][5], "P24");
    }

    /// 抵抗1本と1.5mの電線1本のシートに、その配置比較用の複製シートを足した図。
    fn project_with_a_layout_copy() -> Project {
        let mut project = Project::new("t");
        let original = project.sheets[0].id;
        let mut copy = Sheet::new("案1", PaperSize::A3, Orientation::Landscape);
        copy.variant_of = Some(original);
        project.sheets.push(copy);
        for i in 0..2 {
            let mut wire = wire_between((7.5, 0.0), (30.0, 0.0));
            if let Entity::Wire(w) = &mut wire {
                w.length_m = Some(1.5);
            }
            put(&mut project, i, [resistor("R1", 0.0, 0.0), wire]);
        }
        project
    }

    /// Layout-comparison copies of a sheet do not add to the parts quantities.
    /// 配置比較用の複製シートは、部品表の数量に数えない。
    #[test]
    fn the_bom_quantity_ignores_layout_comparison_copies() {
        let rows = base_bom_rows(&project_with_a_layout_copy());
        assert_eq!((rows[0][1].as_str(), rows[0][4].as_str()), ("R1", "1"), "{rows:?}");
    }

    /// Layout-comparison copies of a sheet do not add to the total wire length.
    /// 配置比較用の複製シートは、部品表の電線の合計長さに数えない。
    #[test]
    fn the_wire_total_length_ignores_layout_comparison_copies() {
        let rows = bom_rows(&project_with_a_layout_copy());
        assert_eq!(rows.last().unwrap()[4], "1.50 m", "{rows:?}");
    }

    /// Layout-comparison copies of a sheet do not add rows to the wire list.
    /// 配置比較用の複製シートの電線は、電線リストに載せない。
    #[test]
    fn the_wire_list_ignores_layout_comparison_copies() {
        assert_eq!(wire_list_rows(&project_with_a_layout_copy()).len(), 1);
    }

    /// Layout-comparison copies of a sheet do not add to the terminal block accessory count.
    /// 配置比較用の複製シートは、端子台付属品の数量に数えない。
    #[test]
    fn the_accessory_count_ignores_layout_comparison_copies() {
        let mut project = project_with_a_layout_copy();
        for i in 0..2 {
            put(&mut project, i, [tb_with_accessories("TB1", 2, "end:end_bracket:SAMPLE-EB")]);
        }
        let rows = bom_rows(&project);
        let row = rows.iter().find(|r| r[2] == "SAMPLE-EB").expect("付属品の行");
        assert_eq!(row[4], "1", "{rows:?}");
    }

    /// (参照記号, 型番/値, シンボル, 数量)。
    fn bom_brief(project: &Project) -> Vec<(String, String, String, String)> {
        base_bom_rows(project).into_iter().map(|r| (r[1].clone(), r[2].clone(), r[3].clone(), r[4].clone())).collect()
    }

    fn brief(a: &str, b: &str, c: &str, d: &str) -> (String, String, String, String) {
        (a.into(), b.into(), c.into(), d.into())
    }

    /// A relay drawn as a coil and several contacts is one part in the parts list, with the coil's part number.
    /// コイルと複数の接点に分けて描いたリレーは、部品表ではコイルの型番の1台になる。
    #[test]
    fn a_relay_coil_and_its_contacts_count_as_one_part() {
        let mut project = Project::new("t");
        put(&mut project, 0, [
            part("relay_contact_no", "K1", ""),
            part("relay_coil", "K1", "MY2N"),
            part("relay_contact_no", "K1", ""),
            part("relay_contact_nc", "K1", ""),
        ]);
        assert_eq!(bom_brief(&project), vec![brief("K1", "MY2N", "リレーコイル", "1")]);
    }

    /// Two relays with the same part number share one parts list row with quantity 2.
    /// 型番が同じリレー2台は、部品表の1行にまとまって数量が2になる。
    #[test]
    fn two_relays_of_the_same_part_number_share_a_row() {
        let mut project = Project::new("t");
        for k in ["K1", "K2"] {
            put(&mut project, 0, [part("relay_coil", k, "MY2N"), part("relay_contact_no", k, "")]);
        }
        assert_eq!(bom_brief(&project), vec![brief("K1, K2", "MY2N", "リレーコイル", "2")]);
    }

    /// Contacts of one relay without a drawn coil still count as one part.
    /// コイルを描いていないリレーの接点だけでも、1台として数える。
    #[test]
    fn contacts_without_a_coil_count_as_one_part() {
        let mut project = Project::new("t");
        put(&mut project, 0, [part("relay_contact_no", "K1", ""), part("relay_contact_no", "K1", "")]);
        assert_eq!(bom_brief(&project), vec![brief("K1", "", "リレー接点(a接点)", "1")]);
    }

    /// A coil and contacts drawn on different sheets count as one relay.
    /// コイルと接点が別のシートにあっても、リレー1台として数える。
    #[test]
    fn a_coil_and_contacts_on_different_sheets_count_as_one_part() {
        let mut project = Project::new("t");
        project.sheets.push(Sheet::new("2", PaperSize::A3, Orientation::Landscape));
        put(&mut project, 0, [part("relay_coil", "K1", "MY2N")]);
        put(&mut project, 1, [part("relay_contact_no", "K1", "")]);
        assert_eq!(bom_brief(&project), vec![brief("K1", "MY2N", "リレーコイル", "1")]);
    }

    /// Single-pole plugs and sockets that share one reference designator count as one connector.
    /// 参照記号が同じ1極のプラグとソケットは、まとめて1個のコネクタとして数える。
    #[test]
    fn connector_halves_of_one_reference_count_as_one_part() {
        let mut project = Project::new("t");
        put(&mut project, 0, [
            part("connector_plug", "J5", "SAMPLE-CN"),
            part("connector_plug", "J5", ""),
            part("connector_socket", "J5", ""),
        ]);
        let rows = bom_brief(&project);
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!((rows[0].0.as_str(), rows[0].1.as_str(), rows[0].3.as_str()), ("J5", "SAMPLE-CN", "1"));
    }

    /// Reference designators in a parts list row are listed in number order (K2 before K10).
    /// 部品表の1行の参照記号は、番号の順に並ぶ (K2はK10より前)。
    #[test]
    fn bom_references_are_listed_in_number_order() {
        let mut project = Project::new("t");
        put(&mut project, 0, [sym("K10", "A"), sym("K2", "A"), sym("K1", "A")]);
        assert_eq!(base_bom_rows(&project)[0][1], "K1, K2, K10");
    }

    /// Terminal blocks in an accessory row are listed in number order.
    /// 端子台付属品の行の端子台は、番号の順に並ぶ。
    #[test]
    fn accessory_references_are_listed_in_number_order() {
        let mut project = Project::new("t");
        let tbs = ["TB10", "TB2", "TB1"].map(|r| tb_with_accessories(r, 2, "end:end_bracket:SAMPLE-EB"));
        put(&mut project, 0, tbs);
        let rows = bom_rows(&project);
        let row = rows.iter().find(|r| r[2] == "SAMPLE-EB").expect("付属品の行");
        assert_eq!(row[1], "TB1, TB2, TB10");
    }

    /// A CSV field containing a carriage return is wrapped in quotes.
    /// 復帰文字を含むCSVの欄は、引用符で囲まれる。
    #[test]
    fn a_field_with_a_carriage_return_is_quoted() {
        assert_eq!(csv_escape("a\rb"), "\"a\rb\"");
    }

    /// Text that a spreadsheet would run as a formula is written with a leading single quote.
    /// 表計算ソフトが数式として実行する文字列は、先頭に一重引用符を付けて書き出す。
    #[test]
    fn a_field_that_looks_like_a_formula_is_neutralised() {
        assert_eq!(csv_escape("=A1+K1"), "'=A1+K1");
        assert_eq!(csv_escape("-K1"), "'-K1");
        assert_eq!(csv_escape("+K1"), "'+K1");
        assert_eq!(csv_escape("@K1"), "'@K1");
    }

    /// Plain numbers and ordinary text are written unchanged.
    /// 数値と普通の文字列は、そのまま書き出す。
    #[test]
    fn numbers_and_ordinary_text_are_not_changed() {
        for s in ["-12.5", "+5", "K1", ""] {
            assert_eq!(csv_escape(s), s);
        }
    }

    /// A neutralised field that contains a comma is still wrapped in quotes.
    /// 一重引用符を付けた欄にカンマがあれば、引用符でも囲む。
    #[test]
    fn a_neutralised_field_with_a_comma_is_still_quoted() {
        assert_eq!(csv_escape("=A1,B1"), "\"'=A1,B1\"");
    }

    /// Files meant to be imported again keep their text exactly, without the added quote.
    /// 読み込み直すためのCSVは、一重引用符を付けずに元の文字列のまま書き出す。
    #[test]
    fn the_raw_row_keeps_the_text_as_it_is() {
        assert_eq!(csv_row_raw(&["-K1".to_string(), "=a,b".to_string()]), "-K1,\"=a,b\"");
    }

    /// A CSV file starts with the UTF-8 byte order mark so that Excel reads Japanese text correctly.
    /// CSVファイルは先頭にUTF-8のBOMが付くので、Excelで日本語が文字化けしない。
    #[test]
    fn a_csv_file_starts_with_a_byte_order_mark() {
        assert_eq!(csv_file_bytes("a,b\n"), b"\xEF\xBB\xBFa,b\n");
    }

    /// Text that already starts with the byte order mark does not get a second one.
    /// すでにBOMがある文字列には、BOMを重ねて付けない。
    #[test]
    fn the_byte_order_mark_is_not_doubled() {
        assert_eq!(csv_file_bytes("\u{feff}a\n"), b"\xEF\xBB\xBFa\n");
    }

    /// A plug and a socket that share a reference but have different part numbers are listed as two rows.
    /// 参照記号が同じプラグとソケットでも、型番が違えば部品表では別々の行になる。
    #[test]
    fn connector_halves_with_different_part_numbers_keep_both_rows() {
        let mut project = Project::new("t");
        put(&mut project, 0, [
            part("connector_plug", "J5", "XHP-2"),
            part("connector_socket", "J5", "B2B-XH"),
            part("connector_socket", "J5", ""),
        ]);
        assert_eq!(
            bom_brief(&project),
            vec![brief("J5", "B2B-XH", "差込接続器 ソケット(雌)", "1"), brief("J5", "XHP-2", "差込接続器 プラグ(雄)", "1")]
        );
    }

    /// Connector halves of one reference whose part numbers agree are counted as one connector.
    /// 参照記号が同じプラグとソケットは、型番も同じなら1個のコネクタとして数える。
    #[test]
    fn connector_halves_with_the_same_part_number_count_as_one() {
        let mut project = Project::new("t");
        put(&mut project, 0, [part("connector_socket", "J5", "SAMPLE-CN"), part("connector_plug", "J5", " SAMPLE-CN ")]);
        assert_eq!(bom_brief(&project), vec![brief("J5", "SAMPLE-CN", "差込接続器 プラグ(雄)", "1")]);
    }

    /// A wire between a label and a joint keeps the label name when the only device is the one already written at the joint end.
    /// ラベルと継ぎ目の間の電線は、機器が継ぎ目側に書かれた1つだけなら、ラベル側はラベル名のまま書かれる。
    #[test]
    fn a_label_end_does_not_repeat_the_device_of_the_joined_end() {
        let mut project = Project::new("t");
        put(&mut project, 0, [
            label("P24", 0.0, 0.0),
            wire_between((0.0, 0.0), (30.0, 0.0)),
            wire_between((30.0, 0.0), (60.0, 0.0)),
            resistor("R1", 67.5, 0.0),
        ]);
        let rows = ends(&project);
        assert_eq!(rows, vec![end("P24", "R1:1", REMARK_NO_DEVICE); 2]);
    }

    /// Three wires joined end to end between two devices are one row.
    /// 2つの機器の間で3本つないだ電線は、1行になる。
    #[test]
    fn a_wire_between_two_joints_lists_the_device_on_each_side() {
        let mut project = Project::new("t");
        put(&mut project, 0, [
            resistor("R1", 12.5, 0.0),
            wire_between((20.0, 0.0), (50.0, 0.0)),
            wire_between((50.0, 0.0), (60.0, 0.0)),
            wire_between((60.0, 0.0), (150.0, 0.0)),
            resistor("R9", 157.5, 0.0),
        ]);
        assert_eq!(ends(&project), vec![end("R1:2", "R9:1", "")]);
    }

    /// When both ends of a wire lead only to the same terminal, it is written once and the other end stays blank.
    /// 電線の両端がどちらも同じ端子にしか届かないときは、その端子は片側にだけ書かれ、もう片側は空欄になる。
    #[test]
    fn a_wire_whose_both_ends_lead_to_one_pin_lists_it_once() {
        let mut project = Project::new("t");
        let mut back = wire_between((60.0, 0.0), (20.0, 0.0));
        if let Entity::Wire(w) = &mut back {
            w.points.splice(1..1, [Point::new(60.0, 20.0), Point::new(20.0, 20.0)]);
        }
        put(&mut project, 0, [
            resistor("R1", 12.5, 0.0),
            wire_between((20.0, 0.0), (50.0, 0.0)),
            wire_between((50.0, 0.0), (60.0, 0.0)),
            back,
        ]);
        let rows = ends(&project);
        assert!(rows.contains(&end("R1:2", "", "")), "{rows:?}");
        assert!(rows.iter().all(|r| r.0 != r.1), "{rows:?}");
    }

    /// A wire between two labels that touches no terminal is listed with the label names, not with a device it does not reach.
    /// どの端子にも触れないラベル間の電線は、届かない機器ではなくラベル名で出る。
    #[test]
    fn a_wire_between_two_labels_is_listed_with_the_label_names() {
        let mut project = Project::new("t");
        put(&mut project, 0, [
            label("N3", 0.0, 50.0),
            wire_between((0.0, 50.0), (10.0, 50.0)),
            label("N3", 10.0, 50.0),
            label("N3", 0.0, 0.0),
            wire_between((0.0, 0.0), (12.5, 0.0)),
            resistor("R1", 20.0, 0.0),
        ]);
        assert_eq!(ends(&project), vec![end("N3", "N3", REMARK_NO_DEVICE), end("N3", "R1:1", REMARK_NO_DEVICE)]);
    }

    /// 端子1と2に渡りを入れた3極端子台TB1と、その端子1の右の接続点。
    fn jumpered_block() -> (Entity, Point) {
        let mut tb = part("terminal_block_3p", "TB1", "");
        let Entity::Symbol(s) = &mut tb else { unreachable!() };
        s.at = Point::new(100.0, 50.0);
        s.attrs.insert("jumpers".into(), "1-2".into());
        let def = crate::symbol::resolve_symbol("terminal_block_3p").unwrap();
        let at = pin_positions(s, &def)
            .into_iter()
            .filter(|(no, _)| no == "1")
            .map(|(_, p)| p)
            .max_by(|a, b| a.x.total_cmp(&b.x))
            .unwrap();
        (tb, at)
    }

    /// A branch follows the drawn wires to the device they reach, not to a neighbouring terminal joined by a jumper.
    /// 分岐の先は、渡りでつながる隣の端子ではなく、描いた電線をたどって届く機器が書かれる。
    #[test]
    fn a_branch_end_follows_the_wires_and_not_a_terminal_jumper() {
        let mut project = Project::new("t");
        let (tb, at) = jumpered_block();
        put(&mut project, 0, [
            tb,
            wire_between((at.x, at.y), (at.x + 10.0, at.y)),
            junction(at.x + 10.0, at.y),
            wire_between((at.x + 10.0, at.y), (at.x + 30.0, at.y)),
            resistor("R1", at.x + 37.5, at.y),
        ]);
        assert_eq!(ends(&project), vec![end("R1:1", "TB1:1", "")]);
    }

    /// A label end of a wire on a jumpered terminal lists the only other device on the label, not the jumpered neighbour.
    /// 渡りのある端子から出てラベルで終わる電線は、渡りの隣の端子ではなく、同じラベルの唯一の機器が書かれる。
    #[test]
    fn a_label_end_does_not_count_the_terminals_joined_by_a_jumper() {
        let mut project = Project::new("t");
        let (tb, at) = jumpered_block();
        put(&mut project, 0, [
            tb,
            wire_between((at.x, at.y), (at.x + 20.0, at.y)),
            label("L", at.x + 20.0, at.y),
            label("L", 0.0, 0.0),
            wire_between((0.0, 0.0), (12.5, 0.0)),
            resistor("R5", 20.0, 0.0),
        ]);
        let rows = ends(&project);
        assert!(rows.contains(&end("R5:1", "TB1:1", "")), "{rows:?}");
    }

    /// A label with no device other than the jumpered terminal block keeps the label name and is marked "none".
    /// 渡りのある端子台のほかに機器が無いラベルは、ラベル名のまま備考が none になる。
    #[test]
    fn a_label_end_with_only_the_jumpered_block_is_marked_none() {
        let mut project = Project::new("t");
        let (tb, at) = jumpered_block();
        put(&mut project, 0, [tb, wire_between((at.x, at.y), (at.x + 20.0, at.y)), label("L", at.x + 20.0, at.y)]);
        assert_eq!(ends(&project), vec![end("L", "TB1:1", REMARK_NO_DEVICE)]);
    }

    /// When a connection on one sheet carries two labels, another sheet that uses either of them reaches its device.
    /// 1つの接続に2つのラベルが付いているときは、別のシートからどちらのラベルでもその機器に届く。
    #[test]
    fn a_label_end_reaches_a_device_through_any_label_of_the_connection() {
        let mut project = Project::new("t");
        project.sheets.push(Sheet::new("2", PaperSize::A3, Orientation::Landscape));
        put(&mut project, 0, [
            resistor("R1", 20.0, 0.0),
            wire_between((0.0, 0.0), (12.5, 0.0)),
            label("A", 0.0, 0.0),
            label("B", 5.0, 0.0),
        ]);
        put(&mut project, 1, [resistor("R2", 20.0, 0.0), wire_between((0.0, 0.0), (12.5, 0.0)), label("B", 0.0, 0.0)]);
        assert_eq!(ends(&project), vec![end("R1:1", "R2:1", "")]);
    }

    /// PLC1のピン1が、2枚のシートの両方でラベルX0につながる図。
    fn module_drawn_on_two_sheets() -> Project {
        let mut project = Project::new("t");
        project.sheets.push(Sheet::new("2", PaperSize::A3, Orientation::Landscape));
        for i in 0..2 {
            put(&mut project, i, [resistor("PLC1", 20.0, 0.0), wire_between((0.0, 0.0), (12.5, 0.0)), label("X0", 0.0, 0.0)]);
        }
        project
    }

    /// A terminal drawn on two sheets is one terminal, so a wire from it to a label does not lead back to itself.
    /// 2枚のシートに描いた同じ端子は1つの端子なので、そこからラベルへの電線の行き先がその端子自身になることはない。
    #[test]
    fn a_pin_drawn_on_two_sheets_is_not_its_own_destination() {
        assert_eq!(ends(&module_drawn_on_two_sheets()), vec![end("PLC1:1", "X0", REMARK_NO_DEVICE); 2]);
    }

    /// A terminal drawn on two sheets counts once, so the single push button on the label is still found.
    /// 2枚のシートに描いた同じ端子は1つと数えるので、同じラベルの押しボタン1つが行き先に書かれる。
    #[test]
    fn a_pin_drawn_on_two_sheets_counts_once_as_a_destination() {
        let mut project = module_drawn_on_two_sheets();
        put(&mut project, 1, [resistor("S1", 20.0, 50.0), wire_between((0.0, 50.0), (12.5, 50.0)), label("X0", 0.0, 50.0)]);
        // 2枚目に描いたPLC1の配線は、同じ接続の描き直しなので loop の行になる
        assert_eq!(ends(&project), vec![end("PLC1:1", "S1:1", ""), end("PLC1:1", "X0", REMARK_LOOP)]);
    }

    /// Blanks around a wire number are not written in the wire number column.
    /// 線番の前後の空白は、線番の欄に書かれない。
    #[test]
    fn blanks_around_a_wire_number_are_not_listed() {
        let project = one_wire_project(|w| w.net = Some(" 12 ".into()));
        assert_eq!(wire_list_rows(&project)[0][5], "12");
    }

    /// When a cable core continues as a wire that is joined to another wire, the joined wire is part of the core's row.
    /// ケーブルの芯から分かれた配線が別の電線に継がれているときは、継いだ電線も芯の行に含まれる。
    #[test]
    fn a_core_whose_breakout_wire_is_joined_lists_the_device_beyond() {
        let mut lte = crate::cable::test_support::lte_sheet();
        if let Some(Entity::Wire(w)) = lte.sheet.entities.get_mut(&lte.wires[0]) {
            w.points = vec![Point::new(77.5, 92.5), Point::new(77.5, 60.0)];
        }
        let mut project = crate::cable::test_support::project_with(lte.sheet);
        put(&mut project, 0, [wire_between((77.5, 60.0), (100.0, 60.0)), resistor("R1", 107.5, 60.0)]);
        let rows = wire_list_rows(&project);
        let vbus = rows.iter().find(|r| r[11] == "W45/VBUS").expect("VBUS の行");
        assert_eq!((vbus[1].as_str(), vbus[2].as_str(), vbus[4].as_str()), ("R1:1", "USB1:1", ""));
        assert!(rows.iter().all(|r| !r[11].is_empty()), "継いだ電線だけの行は無い: {rows:?}");
    }

    /// (参照記号, 型番/値) の並び。部品の行だけを取り出す。
    fn part_order(project: &Project) -> Vec<(String, String)> {
        bom_rows(project)
            .into_iter()
            .filter(|r| r[3] == "抵抗器")
            .map(|r| (r[1].clone(), r[2].clone()))
            .collect()
    }

    fn parts_of(list: &[(&str, &str)]) -> Project {
        let mut project = Project::new("t");
        put(&mut project, 0, list.iter().map(|(r, v)| sym(r, v)));
        project
    }

    fn order(list: &[(&str, &str)]) -> Vec<String> {
        part_order(&parts_of(list)).into_iter().map(|(r, _)| r).collect()
    }

    /// The part number of a branch row belongs to the branch wire, like its colour, and not to the trunk wire it leaves.
    /// 分岐した接続の行の電線品番は、線色と同じく分岐した配線のもので、分かれる前の幹の配線の品番は混じらない。
    #[test]
    fn a_branch_row_has_the_part_number_of_the_branch_wire() {
        let mut project = t_branch_project();
        put(&mut project, 0, [junction(30.0, 0.0)]);
        for e in project.sheets[0].entities.values_mut() {
            if let Entity::Wire(w) = e {
                // 横1本の配線が幹
                let branch = w.points.first().map(|p| p.y) != w.points.last().map(|p| p.y);
                w.part_no = Some(if branch { "THIN" } else { "THICK" }.into());
            }
        }
        let mut parts: Vec<String> = wire_list_rows(&project).into_iter().map(|r| r[9].clone()).collect();
        parts.sort();
        assert_eq!(parts, ["THICK", "THIN"]);
    }

    /// Parts list rows are ordered by reference designator, letters first and then the number, so K2 comes before K10 whatever the part numbers are.
    /// 部品表の行は参照記号の順 (英字、次に番号) に並び、型番に関係なくK2はK10より前になる。
    #[test]
    fn bom_rows_are_ordered_by_reference_in_number_order() {
        let rows = order(&[("R1", "A"), ("K10", "B"), ("PB1", "C"), ("K2", "D"), ("F2", "E"), ("F1", "F")]);
        assert_eq!(rows, ["F1", "F2", "K2", "K10", "PB1", "R1"]);
    }

    /// A row holding several parts is placed by its smallest reference designator, so the row "R1, R5" comes before the row "R2".
    /// 複数の部品がまとまった行は一番小さい参照記号の位置に並び、「R1, R5」の行は「R2」の行より前になる。
    #[test]
    fn a_grouped_row_is_ordered_by_its_smallest_reference() {
        assert_eq!(order(&[("R2", "A"), ("R5", "B"), ("R1", "B")]), ["R1, R5", "R2"]);
    }

    /// A row without any reference designator comes after the rows that have one.
    /// 参照記号の無い行は、参照記号のある行の後ろに並ぶ。
    #[test]
    fn a_row_without_a_reference_comes_last() {
        let rows = part_order(&parts_of(&[("", "A"), ("Z1", "B")]));
        assert_eq!(rows, [("Z1".to_string(), "B".to_string()), (String::new(), "A".to_string())]);
    }

    /// Rows that start with the same reference designator are ordered by part number.
    /// 先頭の参照記号が同じ行は、型番の順に並ぶ。
    #[test]
    fn rows_with_the_same_reference_are_ordered_by_part_number() {
        let rows = part_order(&parts_of(&[("R1", "B"), ("R1", "A")]));
        assert_eq!(rows.iter().map(|r| r.1.as_str()).collect::<Vec<_>>(), ["A", "B"]);
    }

    /// Rows with the same reference designator and part number are ordered by symbol.
    /// 参照記号も型番も同じ行は、シンボルの順に並ぶ。
    #[test]
    fn rows_with_the_same_reference_and_part_number_are_ordered_by_symbol() {
        let mut project = Project::new("t");
        put(&mut project, 0, [part("resistor", "R1", "A"), part("capacitor", "R1", "A")]);
        let symbols: Vec<String> = bom_rows(&project).into_iter().map(|r| r[3].clone()).collect();
        assert_eq!(symbols, ["コンデンサ", "抵抗器"]);
    }

    /// Wire rows stay after the part rows even though they carry no reference designator.
    /// 電線の行は、部品の行の後ろのままになる。
    #[test]
    fn wire_rows_stay_after_the_part_rows() {
        let mut project = parts_of(&[("", "A"), ("R1", "B")]);
        let mut wire = wire_between((7.5, 0.0), (30.0, 0.0));
        if let Entity::Wire(w) = &mut wire {
            w.length_m = Some(1.0);
        }
        put(&mut project, 0, [wire]);
        let kinds: Vec<String> = bom_rows(&project).into_iter().map(|r| r[3].clone()).collect();
        assert_eq!(kinds, ["抵抗器", "抵抗器", BOM_WIRE_KIND]);
    }

    /// Text starting with an equals sign or an at sign is always written with a leading single quote.
    /// イコールかアットマークで始まる文字列には、必ず一重引用符を付ける。
    #[test]
    fn a_field_starting_with_equals_or_at_is_guarded() {
        for s in ["=1", "=", "@1", "@"] {
            assert_eq!(csv_escape(s), format!("'{s}"));
        }
    }

    /// Text starting with a tab is written with a leading single quote.
    /// タブで始まる文字列には、一重引用符を付ける。
    #[test]
    fn a_field_starting_with_a_tab_is_guarded() {
        assert_eq!(csv_escape("\t=1"), "'\t=1");
    }

    /// Text starting with a carriage return is written with a leading single quote and wrapped in quotes.
    /// 復帰文字で始まる文字列には、一重引用符を付けて引用符で囲む。
    #[test]
    fn a_field_starting_with_a_carriage_return_is_guarded() {
        assert_eq!(csv_escape("\r=1"), "\"'\r=1\"");
    }

    /// A lone plus or minus sign is written unchanged.
    /// プラスやマイナスの記号1文字だけの欄は、そのまま書き出す。
    #[test]
    fn a_lone_sign_is_not_changed() {
        for s in ["-", "+"] {
            assert_eq!(csv_escape(s), s);
        }
    }

    /// Electrical values made of a sign, a digit, and then only letters, digits and dots are written unchanged.
    /// +24Vや-0.3sqのように、符号の後が数字で始まり文字・数字・ピリオドだけの値は、そのまま書き出す。
    #[test]
    fn signed_electrical_values_are_not_changed() {
        for s in ["+24V", "-0.3sq", "+5", "-12.5", "+24Ｖ"] {
            assert_eq!(csv_escape(s), s);
        }
    }

    /// Text with a sign followed by anything else, which a spreadsheet could calculate, is written with a leading single quote.
    /// 符号の後が数字で始まらない文字列や、記号や空白を含む文字列には、一重引用符を付ける。
    #[test]
    fn signed_text_that_could_be_a_formula_is_guarded() {
        for s in ["+P24", "-A1", "+SUM(1)", "-1+1", "--1", "+ 24V", "-2+3+cmd|' /C calc'!A0", "+24V 電源"] {
            assert!(csv_escape(s).starts_with('\''), "{s}: {}", csv_escape(s));
        }
    }

    /// Text starting with a line feed is written with a leading single quote and wrapped in quotes.
    /// 改行で始まる文字列には、一重引用符を付けて引用符で囲む。
    #[test]
    fn a_field_starting_with_a_line_feed_is_guarded() {
        assert_eq!(csv_escape("\n=1"), "\"'\n=1\"");
    }

    /// A line feed inside the text, not at its start, only wraps the field in quotes.
    /// 途中に改行がある文字列は、引用符で囲むだけで、一重引用符は付けない。
    #[test]
    fn a_line_feed_inside_a_field_adds_no_single_quote() {
        assert_eq!(csv_escape("a\n=1"), "\"a\n=1\"");
    }

    /// Text starting with a full-width equals sign or at sign is always written with a leading single quote.
    /// 全角のイコールかアットマークで始まる文字列には、必ず一重引用符を付ける。
    #[test]
    fn a_field_starting_with_full_width_equals_or_at_is_guarded() {
        for s in ["＝1", "＝", "＝A1", "＠1", "＠"] {
            assert_eq!(csv_escape(s), format!("'{s}"));
        }
    }

    /// A lone full-width sign, or a full-width sign followed by a digit and then only letters, digits and dots, is written unchanged.
    /// 全角の符号だけの欄や、符号の後が半角数字で始まり文字・数字・ピリオドだけの値は、そのまま書き出す。
    #[test]
    fn full_width_signed_values_are_not_changed() {
        for s in ["－", "＋", "＋24V", "－0.3sq", "－12.5"] {
            assert_eq!(csv_escape(s), s);
        }
    }

    /// A full-width sign followed by anything else is written with a leading single quote, as with a half-width sign.
    /// 全角の符号の後がそれ以外の文字列には、半角の符号と同じように一重引用符を付ける。
    #[test]
    fn full_width_signed_text_that_could_be_a_formula_is_guarded() {
        for s in ["＋P24", "－A1", "＋SUM(1)", "－1+1", "－1＋1", "－－1", "＋ 24V", "＋２４Ｖ"] {
            assert_eq!(csv_escape(s), format!("'{s}"));
        }
    }

    /// A wire end on two stacked terminals lists the alphabetically first one, and the remark "multi" tells that there is more than one.
    /// 2つの端子を重ねた位置で終わる電線は、名前順で先の端子が行き先に書かれ、行き先が複数あることを示す multi が備考に付く。
    #[test]
    fn a_wire_end_on_stacked_pins_is_marked_multi() {
        let mut project = Project::new("t");
        put(
            &mut project,
            0,
            [
                resistor("R2", 12.5, 0.0),
                resistor("R1", 27.5, 0.0),
                wire_between((20.0, 0.0), (20.0, 50.0)),
                resistor("R3", 27.5, 50.0),
            ],
        );
        assert_eq!(ends(&project), vec![end("R1:1", "R3:1", REMARK_MULTI_ENDED)]);
    }

    /// The same terminal drawn twice on one point counts as one destination, so no remark is added.
    /// 同じ端子を同じ位置に2回描いても行き先は1つと数えるので、備考は付かない。
    #[test]
    fn a_terminal_drawn_twice_on_one_point_is_one_destination() {
        let mut project = Project::new("t");
        put(
            &mut project,
            0,
            [
                resistor("R1", 27.5, 0.0),
                resistor("R1", 27.5, 0.0),
                wire_between((20.0, 0.0), (20.0, 50.0)),
                resistor("R3", 27.5, 50.0),
            ],
        );
        assert_eq!(ends(&project), vec![end("R1:1", "R3:1", "")]);
    }

    /// When a wire runs from two stacked terminals to a label, neither of the two is taken as the device behind the label.
    /// 重ねた2つの端子からラベルへ引いた電線では、その2つのどちらもラベルの先の機器とは数えない。
    #[test]
    fn stacked_pins_are_not_the_destination_of_their_own_label() {
        let mut project = Project::new("t");
        put(
            &mut project,
            0,
            [
                resistor("R1", 12.5, 0.0),
                resistor("R2", 27.5, 0.0),
                wire_between((20.0, 0.0), (20.0, 50.0)),
                label("P24", 20.0, 50.0),
            ],
        );
        assert_eq!(ends(&project), vec![end("P24", "R1:2", REMARK_MULTI_ENDED)]);
    }

    /// Parts, terminal blocks and cables without a reference are counted in the BOM, but leave no gap or comma in the reference column.
    /// 参照記号のない部品、端子台、ケーブルも部品表の数量に数えるが、参照記号の欄に空の項目やカンマは残さない。
    #[test]
    fn blank_references_are_counted_but_not_printed_in_the_bom() {
        use crate::cable::test_support::run_cable;
        let mut project = Project::new("t");
        let sheet = &mut project.sheets[0];
        for reference in ["", "2", " ", "1"] {
            let name = |prefix: &str| if reference.trim().is_empty() { reference.to_string() } else { format!("{prefix}{reference}") };
            let entities = [
                sym(&name("R"), "SAMPLE-R"),
                tb_with_accessories(&name("TB"), 2, "end:end_bracket:SAMPLE-EB"),
                run_cable(&name("W"), 0.5, Vec::new()),
            ];
            for e in entities {
                sheet.entities.insert(e.id(), e);
            }
        }
        let rows = bom_rows(&project);
        let row = |part: &str| rows.iter().find(|r| r[2] == part).unwrap_or_else(|| panic!("{part}: {rows:?}"));
        assert_eq!([&row("SAMPLE-R")[1], &row("SAMPLE-R")[4]], ["R1, R2", "4"]);
        assert_eq!([&row("SAMPLE-EB")[1], &row("SAMPLE-EB")[4]], ["TB1, TB2", "4"]);
        assert_eq!([&row("CAB")[1], &row("CAB")[4]], ["W1, W2", "4"]);
    }
}
