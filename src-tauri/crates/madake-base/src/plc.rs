//! PLC I/O (M4仕様 §3): モジュール定義・I/O割付表・I/O図面の自動生成・I/Oレポート。
//!
//! - **モジュール定義** [`PlcModuleSpec`]: 点数・入出力の種別・メーカ別のアドレス体系。
//!   部品DBの`plc_module`列 (JSON) に入っていて、図面には動的シンボル
//!   `plc_di_{n}p` / `plc_do_{n}p` ([`crate::symbol`]) として置かれる
//! - **割付表** [`crate::model::PlcAssignment`]: アドレス・信号名・コメントを人が決めて
//!   プロジェクトに保存する。編集は`set_plc_assignments`コマンド (undo可)
//! - **接続先・線番**: 図面の結線から読み取って表示するだけ ([`plc_points`])。
//!   図面を直せば表もレポートも変わる (双方向同期の「図面→表」の向き)
//! - **I/O図面の生成** [`generate_plc_sheet`]: 生成設定からラダーページを作り、
//!   [`Engine::execute_batch`]で入れるので**undo一発**でページごと消える

use crate::lang::Lang;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::command::{Command, EditOrigin, Engine, Patch};
use crate::connection::{shown_with_table, ConnectionTable};
use crate::geometry::Point;
use crate::model::{
    Entity, EntityId, Junction, NetLabel, Orientation, PaperSize, PlcAssignment, Project, Sheet,
    SheetId, SymbolInstance, TextEntity, Wire,
};
use crate::netlist::pin_positions;
pub use crate::plc_options::{
    LadderStyle, ModulePlacement, PlcSheetOptions, DEFAULT_RUNG_SPACING_MM, DEFAULT_SPLIT_UNIT, PLC_NEXT_NOTE_ATTR,
    PLC_PREV_NOTE_ATTR,
};
use crate::reports::csv_row;
use crate::symbol::{resolve_symbol, PLC_POINT_MAX, PLC_POINT_PITCH_MM};
use crate::{CoreError, Result};

/// I/O割付表の編集できる列 (CSV入出力の列見出し)。接続先・線番は図面から導くので入らない。
pub const PLC_ASSIGNMENT_COLUMNS: [&str; 3] = ["アドレス", "信号名", "コメント"];

/// [`PLC_ASSIGNMENT_COLUMNS`] の英語。
const PLC_ASSIGNMENT_COLUMNS_EN: [&str; 3] = ["Address", "Signal name", "Comment"];

/// `lang` の列見出し ([`PLC_ASSIGNMENT_COLUMNS`] と同じ並び)。
pub fn plc_assignment_columns(lang: Lang) -> &'static [&'static str; 3] {
    match lang {
        Lang::Ja => &PLC_ASSIGNMENT_COLUMNS,
        Lang::En => &PLC_ASSIGNMENT_COLUMNS_EN,
    }
}

/// I/Oレポート (モジュール1つぶん) の列見出し。
pub const PLC_IO_COLUMNS: [&str; 5] = ["アドレス", "信号名", "接続先", "線番", "コメント"];

/// [`PLC_IO_COLUMNS`] の英語。
const PLC_IO_COLUMNS_EN: [&str; 5] = ["Address", "Signal name", "Target", "Wire number", "Comment"];

/// `lang` の列見出し ([`PLC_IO_COLUMNS`] と同じ並び)。
pub fn plc_io_columns(lang: Lang) -> &'static [&'static str; 5] {
    match lang {
        Lang::Ja => &PLC_IO_COLUMNS,
        Lang::En => &PLC_IO_COLUMNS_EN,
    }
}

/// I/Oレポート (プロジェクト全体) の列見出し。[`PLC_IO_COLUMNS`]の先頭にモジュール列を足したもの。
pub const PLC_IO_PROJECT_COLUMNS: [&str; 6] = [
    "モジュール",
    "アドレス",
    "信号名",
    "接続先",
    "線番",
    "コメント",
];

/// [`PLC_IO_PROJECT_COLUMNS`] の英語。
const PLC_IO_PROJECT_COLUMNS_EN: [&str; 6] = ["Module", "Address", "Signal name", "Target", "Wire number", "Comment"];

/// `lang` の列見出し ([`PLC_IO_PROJECT_COLUMNS`] と同じ並び)。
pub fn plc_io_project_columns(lang: Lang) -> &'static [&'static str; 6] {
    match lang {
        Lang::Ja => &PLC_IO_PROJECT_COLUMNS,
        Lang::En => &PLC_IO_PROJECT_COLUMNS_EN,
    }
}

/// 入力モジュールのシンボルidの接頭辞。
pub const PLC_DI_PREFIX: &str = "plc_di_";
/// 出力モジュールのシンボルidの接頭辞。
pub const PLC_DO_PREFIX: &str = "plc_do_";

/// I/Oの向き。
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "UPPERCASE")]
pub enum PlcIoKind {
    /// 入力 (押釦・センサ → PLC)。
    Di,
    /// 出力 (PLC → 表示灯・リレー)。
    Do,
}

impl PlcIoKind {
    /// シンボルidの接頭辞 (`plc_di_` / `plc_do_`)。
    pub fn symbol_prefix(self) -> &'static str {
        match self {
            PlcIoKind::Di => PLC_DI_PREFIX,
            PlcIoKind::Do => PLC_DO_PREFIX,
        }
    }
}

/// メーカ別のアドレス体系。
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum PlcAddressStyle {
    /// 三菱 (MELSEC FX/iQ-F系): `X0 X1 … X7 X10` と**8進**で数える。
    Mitsubishi,
    /// Siemens (SIMATIC): `%I0.0 … %I0.7 %I1.0` と「バイト.ビット」(1バイト8点)。
    Siemens,
    /// Allen-Bradley (SLC/MicroLogix系): `I:0/0 … I:0/15 I:1/0` と「ワード/ビット」(1ワード16点)。
    Ab,
}

impl PlcAddressStyle {
    /// この体系での0起点の点番号 → アドレスの後半部分。
    fn suffix(self, index: usize) -> String {
        match self {
            PlcAddressStyle::Mitsubishi => format!("{index:o}"),
            PlcAddressStyle::Siemens => format!("{}.{}", index / 8, index % 8),
            PlcAddressStyle::Ab => format!("{}/{}", index / 16, index % 16),
        }
    }
}

/// PLCモジュール1機種の定義 (部品DBの`plc_module`列のJSON)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct PlcModuleSpec {
    /// I/O点数 (1〜[`PLC_POINT_MAX`])。
    pub points: usize,
    /// 入出力の種別。
    pub kind: PlcIoKind,
    /// アドレスの接頭辞 (例 "X" / "Y" / "%I" / "%Q" / "I:" / "O:")。
    #[serde(default)]
    pub address_prefix: String,
    /// アドレスの数え方。
    pub address_style: PlcAddressStyle,
}

impl PlcModuleSpec {
    /// 部品DBの`plc_module`列 (JSON) から読む。空欄・壊れたJSON・点数が範囲外ならNone。
    pub fn parse(json: &str) -> Option<Self> {
        let spec: PlcModuleSpec = serde_json::from_str(json.trim()).ok()?;
        (1..=PLC_POINT_MAX).contains(&spec.points).then_some(spec)
    }

    /// 部品DBの`plc_module`列へ入れるJSON。
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// この機種を図面に置くときの動的シンボルid (例 "plc_di_16p")。
    pub fn symbol_id(&self) -> String {
        format!("{}{}p", self.kind.symbol_prefix(), self.points)
    }

    /// 0起点の点番号に対応するアドレス (例 `X10`)。
    pub fn address_at(&self, index: usize) -> String {
        format!("{}{}", self.address_prefix, self.address_style.suffix(index))
    }

    /// `start`点目から始めて点数ぶんのアドレスを並べる (自動採番)。
    pub fn addresses(&self, start: usize) -> Vec<String> {
        (0..self.points).map(|i| self.address_at(start + i)).collect()
    }
}

/// 図面に置かれているPLCモジュール1つの概要 (割付表エディタの選択肢に使う)。
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct PlcModuleInfo {
    pub entity_id: EntityId,
    pub sheet_id: SheetId,
    pub sheet_name: String,
    /// 参照記号 (例 "PLC1")。割付表の`module_ref`と対応する。
    pub reference: String,
    /// 型番・値。
    pub value: String,
    /// I/O点数。
    pub points: usize,
    pub kind: PlcIoKind,
    /// 同じ参照記号を別々のモジュールが使っている ([`duplicate_module_refs`])。
    pub duplicate: bool,
}

/// 割付表の1行に図面から読み取った接続先・線番を足したもの (エディタのグリッド1行)。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct PlcPoint {
    /// 1起点の点番号 (モジュールシンボルのピン番号と同じ)。
    pub point: usize,
    pub address: String,
    pub signal_name: String,
    pub comment: String,
    /// 図面から読んだ接続先 (`"参照記号:ピン番号"` またはネットラベル名)。未結線なら空。
    pub target: String,
    /// 図面から読んだ線番。未採番・未結線なら空。
    pub wire_no: String,
}

impl PlcPoint {
    /// [`PLC_IO_COLUMNS`]と同じ並びのセル行。
    pub fn cells(&self) -> Vec<String> {
        vec![
            self.address.clone(),
            self.signal_name.clone(),
            self.target.clone(),
            self.wire_no.clone(),
            self.comment.clone(),
        ]
    }
}

/// `symbol_id`がPLCモジュールのシンボルか。
pub fn is_plc_module(symbol_id: &str) -> bool {
    symbol_id.starts_with(PLC_DI_PREFIX) || symbol_id.starts_with(PLC_DO_PREFIX)
}

/// シンボルidから入出力の種別を読む。PLCモジュールでなければNone。
pub fn kind_of_symbol(symbol_id: &str) -> Option<PlcIoKind> {
    if symbol_id.starts_with(PLC_DI_PREFIX) {
        Some(PlcIoKind::Di)
    } else if symbol_id.starts_with(PLC_DO_PREFIX) {
        Some(PlcIoKind::Do)
    } else {
        None
    }
}

/// 図面に置かれている全PLCモジュール (シート順→参照記号順)。
pub fn plc_modules(project: &Project) -> Vec<PlcModuleInfo> {
    let duplicates = duplicate_module_refs(project);
    let mut out = Vec::new();
    for sheet in project.real_sheets() {
        let mut on_sheet: Vec<&SymbolInstance> = sheet
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::Symbol(s) if is_plc_module(&s.symbol_id) => Some(s),
                _ => None,
            })
            .collect();
        on_sheet.sort_by(|a, b| (&a.reference, a.id).cmp(&(&b.reference, b.id)));
        for s in on_sheet {
            let Some(kind) = kind_of_symbol(&s.symbol_id) else {
                continue;
            };
            let points = resolve_symbol(&s.symbol_id).map(|d| d.pins.len()).unwrap_or(0);
            out.push(PlcModuleInfo {
                entity_id: s.id,
                sheet_id: sheet.id,
                sheet_name: sheet.name.clone(),
                reference: s.reference.clone(),
                value: s.value.clone(),
                points,
                kind,
                duplicate: duplicates.contains(&s.reference),
            });
        }
    }
    out
}

/// 別々のモジュールが使っている参照記号 (昇順)。割付表は参照記号ごとに1つなので、
/// この参照記号のモジュールは表と接続先が混ざる。
///
/// 1つのモジュールを複数の場所に描くこと (I/O図面の生成、点の範囲ごとの分割) は重複にしない。
/// 次のどちらかを別々のモジュールと見なす。
/// - 入力と出力が同じ参照記号を使っている
/// - 生成ではなく配置したシンボルどうしで、型番が違うか、同じ点番号を持つ
pub fn duplicate_module_refs(project: &Project) -> Vec<String> {
    duplicate_module_refs_among(project.real_sheets())
}

/// [`duplicate_module_refs`] を、渡したシートの中だけで数える (検証の参照記号の重複で使う)。
pub(crate) fn duplicate_module_refs_among<'a>(sheets: impl IntoIterator<Item = &'a Sheet>) -> Vec<String> {
    let mut placed: std::collections::BTreeMap<&str, Vec<&SymbolInstance>> = Default::default();
    for sheet in sheets {
        for e in sheet.entities.values() {
            if let Entity::Symbol(s) = e {
                if is_plc_module(&s.symbol_id) && !s.reference.is_empty() {
                    placed.entry(&s.reference).or_default().push(s);
                }
            }
        }
    }
    placed
        .into_iter()
        .filter(|(_, list)| {
            list.iter()
                .enumerate()
                .any(|(i, a)| list[i + 1..].iter().any(|b| separate_modules(a, b)))
        })
        .map(|(reference, _)| reference.to_string())
        .collect()
}

/// 同じ参照記号の2つのシンボルが、別々のモジュールか ([`duplicate_module_refs`]の規則)。
pub(crate) fn separate_modules(a: &SymbolInstance, b: &SymbolInstance) -> bool {
    if kind_of_symbol(&a.symbol_id) != kind_of_symbol(&b.symbol_id) {
        return true;
    }
    if a.attrs.contains_key(PLC_LADDER_ATTR) || b.attrs.contains_key(PLC_LADDER_ATTR) {
        return false;
    }
    if !a.value.is_empty() && !b.value.is_empty() && a.value != b.value {
        return true;
    }
    let pins = |s: &SymbolInstance| -> Vec<String> {
        resolve_symbol(&s.symbol_id)
            .map(|d| d.pins.iter().map(|p| p.number.clone()).collect())
            .unwrap_or_default()
    };
    let other = pins(b);
    pins(a).iter().any(|p| other.contains(p))
}

/// 割付表に載っているモジュールの参照記号 (表の並び順・重複なし)。
pub fn assigned_module_refs(project: &Project) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for a in &project.plc_assignments {
        if !out.contains(&a.module_ref) {
            out.push(a.module_ref.clone());
        }
    }
    out
}

/// 1つのモジュールの割付表 (図面から読んだ接続先・線番つき)。
///
/// **行は割付表の順**で、n行目がモジュールの点n番に対応する。図面にそのモジュールが
/// 置かれていなければ接続先・線番は空欄のままになる。
///
/// 同じモジュールが複数のシートに描かれていることがある (I/O図面を生成すると元のシートと
/// 生成したページの両方に置かれる) ので、**すべての置き場所の結線をまとめて**読む。
pub fn plc_points(project: &Project, module_ref: &str) -> Vec<PlcPoint> {
    plc_points_of(project, &[module_ref.to_string()]).remove(0)
}

/// 複数のモジュールの割付表を`module_refs`の順に返す ([`plc_points`])。接続の表は1回だけ作る。
pub fn plc_points_of(project: &Project, module_refs: &[String]) -> Vec<Vec<PlcPoint>> {
    // 線番の無い配線には、同じまとまりの線番を出す
    let (project, table) = shown_with_table(project);
    module_refs.iter().map(|r| points_from(&table, &project, r)).collect()
}

/// [`plc_points`] の本体。`table`は`project` (帳票に出す形) の接続の表。
fn points_from(table: &ConnectionTable, project: &Project, module_ref: &str) -> Vec<PlcPoint> {
    let placed: Vec<(&Sheet, &SymbolInstance)> = project
        .real_sheets()
        .flat_map(|sheet| {
            sheet.entities.values().filter_map(move |e| match e {
                Entity::Symbol(s) if is_plc_module(&s.symbol_id) && s.reference == module_ref => {
                    Some((sheet, s))
                }
                _ => None,
            })
        })
        .collect();
    project
        .plc_assignments
        .iter()
        .filter(|a| a.module_ref == module_ref)
        .enumerate()
        .map(|(i, a)| {
            let point = i + 1;
            let mut targets: Vec<String> = Vec::new();
            let mut numbers: Vec<String> = Vec::new();
            for (sheet, inst) in &placed {
                point_connection(table, sheet, inst, &point.to_string(), &mut targets, &mut numbers);
            }
            targets.sort();
            numbers.sort();
            PlcPoint {
                point,
                address: a.address.clone(),
                signal_name: a.signal_name.clone(),
                comment: a.comment.clone(),
                target: targets.join(", "),
                wire_no: numbers.join("/"),
            }
        })
        .collect()
}

/// モジュールの1点に繋がっている配線・ケーブルの芯から接続先と線番を読み、`targets`/`numbers`へ足す
/// (同じものは重複させない)。
///
/// 接続先は接続の表 ([`crate::connection`]) で、この点の端子とつながる相手の端子 (無ければラベル名)。
///
/// 母線のように、名前のあるネットに同じモジュールの別の点もつながるときは、隣の点の番号の代わりに
/// ネットの名前を出す。接続の表は同じネットの端子を順につなぐだけなので、隣の点の番号は、点どうしを
/// 直接つないだ配線があるように読めてしまう (電線リストには、その接続の行がそのまま出る)。
///
/// 配置比較用の複製シートに置いたモジュールは表に無いので読まない。
fn point_connection(
    table: &ConnectionTable,
    sheet: &Sheet,
    inst: &SymbolInstance,
    pin_no: &str,
    targets: &mut Vec<String>,
    numbers: &mut Vec<String>,
) {
    let Some(def) = resolve_symbol(&inst.symbol_id) else {
        return;
    };
    let Some(at) = pin_positions(inst, &def)
        .into_iter()
        .find(|(no, _)| no == pin_no)
        .map(|(_, p)| p)
    else {
        return;
    };
    if sheet.is_variant() {
        return;
    }
    let rail = table.shared_net_name(inst.id, pin_no);
    if let Some(name) = rail.filter(|n| !targets.iter().any(|t| t == n)) {
        targets.push(name.to_string());
    }
    let own_points = format!("{}:", inst.reference.trim());
    for c in table.at(inst.id, pin_no, Some(&at)) {
        if !c.wire_no.is_empty() && !numbers.contains(&c.wire_no) {
            numbers.push(c.wire_no);
        }
        for dest in c.dests {
            if !targets.contains(&dest) && !(rail.is_some() && dest.starts_with(&own_points)) {
                targets.push(dest);
            }
        }
    }
}

/// I/Oレポートの行 ([`PLC_IO_PROJECT_COLUMNS`]と同じ並び)。図面シート化・CSVから使う。
pub fn plc_io_rows(project: &Project) -> Vec<Vec<String>> {
    let duplicates = duplicate_module_refs(project);
    let refs = assigned_module_refs(project);
    let mut rows = Vec::new();
    for (points, module_ref) in plc_points_of(project, &refs).into_iter().zip(refs) {
        let label = if duplicates.contains(&module_ref) {
            format!("{module_ref} {}", project.lang.pick("(重複)", "(duplicate)"))
        } else {
            module_ref.clone()
        };
        for point in points {
            let mut row = vec![label.clone()];
            row.extend(point.cells());
            rows.push(row);
        }
    }
    rows
}

/// I/OレポートのCSV。見出しは [`PLC_IO_PROJECT_COLUMNS`]。
pub fn plc_io_csv(project: &Project) -> String {
    let mut out = plc_io_project_columns(project.lang).join(",");
    out.push('\n');
    for row in plc_io_rows(project) {
        out.push_str(&csv_row(&row));
        out.push('\n');
    }
    out
}

/// 1つのモジュールの割付表CSV (アドレス・信号名・コメントの3列)。
///
/// 接続先・線番は図面が正なので**入れない**。この形のまま
/// [`parse_assignments_csv`] で読み戻せる (Excelで信号名を一括入力する実務フロー)。
pub fn assignments_csv(project: &Project, module_ref: &str) -> String {
    let mut out = plc_assignment_columns(project.lang).join(",");
    out.push('\n');
    for a in project
        .plc_assignments
        .iter()
        .filter(|a| a.module_ref == module_ref)
    {
        out.push_str(&crate::reports::csv_row_raw(&[
            a.address.clone(),
            a.signal_name.clone(),
            a.comment.clone(),
        ]));
        out.push('\n');
    }
    out
}

/// CSV1行をセルへ分ける (引用符で囲んだセル・セル内のカンマ・`""`によるエスケープに対応)。
pub(crate) fn split_csv_line(line: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted => {
                if chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            }
            '"' if cur.is_empty() && !quoted => quoted = true,
            ',' if !quoted => cells.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    cells.push(cur);
    cells
}

/// CSV全体をレコードへ分ける (レコードの始まりの行番号と、セル)。引用符で囲んだセルは
/// 改行を含められる。空行は入れない。引用符が閉じられていなければエラー。
fn split_csv_records(text: &str) -> Result<Vec<(usize, Vec<String>)>> {
    let mut records = Vec::new();
    let mut pending = String::new();
    let mut quotes = QuoteState::default();
    let mut start = 0;
    for (i, line) in text.split_inclusive('\n').enumerate() {
        if pending.is_empty() {
            start = i + 1;
        }
        pending.push_str(line);
        quotes.read(line);
        if quotes.quoted {
            continue;
        }
        let body = pending.strip_suffix('\n').unwrap_or(&pending);
        let body = body.strip_suffix('\r').unwrap_or(body);
        if !body.trim().is_empty() {
            records.push((start, split_csv_line(body)));
        }
        pending.clear();
        quotes = QuoteState::default();
    }
    if !pending.is_empty() {
        return Err(CoreError::InvalidCommand(format!(
            "{start}行目: 引用符が閉じられていません"
        )));
    }
    Ok(records)
}

/// レコードを1行ずつ読むときの引用符の状態 ([`split_csv_line`]と同じ読み方)。
/// 行ごとに引き継ぐので、閉じていない引用符があっても前の行を読み直さない。
#[derive(Default)]
struct QuoteState {
    /// 引用符で囲んだセルの中か。
    quoted: bool,
    /// いまのセルに文字があるか (引用符は空のセルの先頭でだけ囲みを始める)。
    cell_has_text: bool,
}

impl QuoteState {
    fn read(&mut self, line: &str) {
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '"' if self.quoted => {
                    if chars.peek() == Some(&'"') {
                        chars.next();
                        self.cell_has_text = true;
                    } else {
                        self.quoted = false;
                    }
                }
                '"' if !self.cell_has_text => self.quoted = true,
                ',' if !self.quoted => self.cell_has_text = false,
                _ => self.cell_has_text = true,
            }
        }
    }
}

/// 割付表のCSVを読む。列は [`PLC_ASSIGNMENT_COLUMNS`] の3列で、見出し行はあってもなくてもよい。
///
/// 3列に足りない行・多すぎる行があればエラーにして**1行も採用しない**
/// (半端に取り込まれた表を残さない)。空行は読み飛ばす。
pub fn parse_assignments_csv(text: &str, module_ref: &str) -> Result<Vec<PlcAssignment>> {
    let mut out = Vec::new();
    // Excelが書くUTF-8のBOMは読み飛ばす (見出し行の判定に混ざらないように)
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    for (line, cells) in split_csv_records(text)? {
        if line == 1 && cells.first().map(|c| c.trim()).is_some_and(|c| c == PLC_ASSIGNMENT_COLUMNS[0] || c == PLC_ASSIGNMENT_COLUMNS_EN[0]) {
            continue; // 見出し行
        }
        if cells.len() != PLC_ASSIGNMENT_COLUMNS.len() {
            return Err(CoreError::InvalidCommand(format!(
                "{}行目: 列数が{}です ({}の3列で書いてください)",
                line,
                cells.len(),
                PLC_ASSIGNMENT_COLUMNS.join("・")
            )));
        }
        out.push(PlcAssignment {
            device: None,
            id: Uuid::new_v4(),
            module_ref: module_ref.to_string(),
            address: cells[0].trim().to_string(),
            signal_name: cells[1].trim().to_string(),
            comment: cells[2].trim().to_string(),
        });
    }
    Ok(out)
}

/// あるモジュールの割付を`rows`で**置き換えた**割付表全体を組み立てる。
///
/// 他のモジュールの行は順番も内容もそのまま。置き換え先は元の位置 (そのモジュールの
/// 最初の行があった場所)、元が無ければ末尾。
pub fn replaced_assignments(
    project: &Project,
    module_ref: &str,
    rows: Vec<PlcAssignment>,
) -> Vec<PlcAssignment> {
    let mut out: Vec<PlcAssignment> = Vec::new();
    let mut inserted = false;
    for a in &project.plc_assignments {
        if a.module_ref == module_ref {
            if !inserted {
                out.extend(rows.iter().cloned());
                inserted = true;
            }
            continue;
        }
        out.push(a.clone());
    }
    if !inserted {
        out.extend(rows);
    }
    out
}

/// 割付表のCSVを取り込む (対象モジュールの行だけ置き換え)。**Commandを通す**ので
/// undo一発で元の表に戻る。CSVが読めなければ図面は一切変わらない。
pub fn import_assignments_csv(
    engine: &mut Engine,
    module_ref: &str,
    csv: &str,
    origin: EditOrigin,
) -> Result<Patch> {
    let rows = parse_assignments_csv(csv, module_ref)?;
    let assignments = replaced_assignments(engine.project(), module_ref, rows);
    engine.execute_batch(vec![Command::SetPlcAssignments { assignments }], origin)
}

impl LadderStyle {
    fn key(self) -> &'static str {
        match self {
            LadderStyle::VerticalBus => "vertical-bus",
            LadderStyle::HorizontalBus => "horizontal-bus",
        }
    }
}

/// 生成したラダーの1本目のラングの位置 (mm。縦バスならY、横バスならX。先頭スキップはここから数える)。
pub const LADDER_TOP_MM: f64 = 40.0;
/// 縦バスのX (mm)。
pub const LADDER_BUS_X_MM: f64 = 40.0;
/// モジュールの接続点が並ぶX (mm。縦バス)。
pub const LADDER_POINT_X_MM: f64 = 250.0;
/// 横バスのY (mm)。
pub const LADDER_BUS_Y_MM: f64 = 40.0;
/// モジュールの接続点が並ぶY (mm。横バス)。
pub const LADDER_POINT_Y_MM: f64 = 230.0;
/// ラングを置ける最後の位置 (mm)。A3横の図枠・表題欄に掛からない範囲 (縦バス=Y、横バス=X)。
pub const LADDER_END_VERTICAL_MM: f64 = 255.0;
pub const LADDER_END_HORIZONTAL_MM: f64 = 395.0;
/// ラング用の作図グリッド (mm)。
const GRID_MM: f64 = 2.5;
/// 縦バスに付ける電源のネット名 (直流24V制御電源)。
pub const LADDER_RAIL_NET: &str = "P24";
/// 生成したモジュールシンボルに付ける印: ラダー形式 (`vertical-bus` / `horizontal-bus`)。
/// 次の生成がこのページへ同居できるかの判定に使う。
pub const PLC_LADDER_ATTR: &str = "plc_ladder";
/// 同じく、ラング間隔 (mm。`"10"`)。
pub const PLC_RUNG_SPACING_ATTR: &str = "plc_rung_spacing";
/// 同じく、このモジュール片が使っているラング位置 (`"開始-終了"`。0起点・両端含む)。
pub const PLC_RUNGS_ATTR: &str = "plc_rungs";


fn prev_note(sheet_no: usize) -> String {
    format!("← /{sheet_no} から")
}

fn next_note(sheet_no: usize) -> String {
    format!("続き → /{sheet_no}")
}

/// `text`が`note`の書き方 (番号だけが違ってよい) のままか。
fn is_note(text: &str, note: fn(usize) -> String) -> bool {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    digits.parse().is_ok_and(|n| note(n) == text)
}

/// 分割片の続き参照のうち、シートの番号が現在の並びと合わないもの (シートと、書き直した文字)。
/// シートの並びを変える`Command`の適用の中で使う。利用者が書き換えた文字、指す先のシートや
/// 文字が無いものには触らない。
pub(crate) fn continuation_note_updates(project: &Project) -> Vec<(SheetId, Entity)> {
    let notes: [(&str, fn(usize) -> String); 2] =
        [(PLC_PREV_NOTE_ATTR, prev_note), (PLC_NEXT_NOTE_ATTR, next_note)];
    let mut out = Vec::new();
    for sheet in &project.sheets {
        for e in sheet.entities.values() {
            let Entity::Symbol(s) = e else { continue };
            for (attr, note) in notes {
                let Some((target, text_id)) = s.attrs.get(attr).and_then(|v| v.split_once('/'))
                else {
                    continue;
                };
                let Some(index) = project.sheets.iter().position(|t| t.id.to_string() == target)
                else {
                    continue;
                };
                let Some(Entity::Text(t)) =
                    text_id.parse().ok().and_then(|id: Uuid| sheet.entities.get(&id))
                else {
                    continue;
                };
                let body = note(index + 1);
                if t.text != body && is_note(&t.text, note) {
                    let mut entity = t.clone();
                    entity.text = body;
                    out.push((sheet.id, Entity::Text(entity)));
                }
            }
        }
    }
    out
}

/// 1ページに置けるラング位置の数。
fn page_capacity(options: &PlcSheetOptions) -> usize {
    let end = match options.ladder_style {
        LadderStyle::VerticalBus => LADDER_END_VERTICAL_MM,
        LadderStyle::HorizontalBus => LADDER_END_HORIZONTAL_MM,
    };
    ((end - LADDER_TOP_MM) / options.rung_spacing_mm).floor() as usize + 1
}

/// 生成したモジュール片が置かれた位置 (同居の判定用)。
struct LadderPage {
    sheet_id: SheetId,
    /// 1始まりのシート表示順 (続き参照の表記)。
    sheet_no: usize,
    /// 次に使えるラング位置 (前のモジュールとの間を1つ空ける)。
    next_rung: usize,
}

/// 同居先の候補 = 配置比較用の複製を除いた最後のシートが、同じ形式・同じラング間隔で生成したI/Oページならそのページ。
fn last_ladder_page(project: &Project, options: &PlcSheetOptions) -> Option<LadderPage> {
    let (sheet_no, sheet) = project.real_sheets_numbered().last()?;
    let spacing = fmt_mm(options.rung_spacing_mm);
    let mut end: Option<usize> = None;
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        if s.attrs.get(PLC_LADDER_ATTR).map(String::as_str) != Some(options.ladder_style.key())
            || s.attrs.get(PLC_RUNG_SPACING_ATTR) != Some(&spacing)
        {
            continue;
        }
        let last = s
            .attrs
            .get(PLC_RUNGS_ATTR)
            .and_then(|r| r.split_once('-'))
            .and_then(|(_, b)| b.parse::<usize>().ok())?;
        end = Some(end.map_or(last, |e: usize| e.max(last)));
    }
    end.map(|last| LadderPage {
        sheet_id: sheet.id,
        sheet_no,
        next_rung: last + 2,
    })
}

fn fmt_mm(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// モジュールの点をページへ割り付けた1片。
#[derive(Debug, Clone, PartialEq)]
struct Chunk {
    /// `None` = 新しいページ (何枚目の新ページか)。`Some` = 既存の同居先ページ。
    page: ChunkPage,
    /// そのページでの最初のラング位置。
    first_rung: usize,
    /// モジュールの点の範囲 (0起点・終端を含まない)。
    points: std::ops::Range<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum ChunkPage {
    Existing,
    New(usize),
}

/// 点をページへ割り付ける (配置方針どおり)。純関数。
fn plan_chunks(
    points: usize,
    options: &PlcSheetOptions,
    shared: Option<&LadderPage>,
) -> Result<Vec<Chunk>> {
    let capacity = page_capacity(options);
    let fresh = capacity.saturating_sub(options.start_skip);
    if fresh == 0 {
        return Err(CoreError::InvalidCommand(format!(
            "先頭スキップ ({}) が1ページのラング数 ({capacity}) 以上です",
            options.start_skip
        )));
    }
    let mut chunks = Vec::new();
    let mut done = 0usize;
    let free_on_shared = shared.map_or(0, |p| capacity.saturating_sub(p.next_rung));
    match options.placement {
        ModulePlacement::NewLadder => {}
        ModulePlacement::ShareIfFits => {
            if shared.is_some() && points <= free_on_shared {
                return Ok(vec![Chunk {
                    page: ChunkPage::Existing,
                    first_rung: shared.unwrap().next_rung,
                    points: 0..points,
                }]);
            }
        }
        ModulePlacement::ShareOrSplit => {
            if let Some(page) = shared {
                let take = if points <= free_on_shared {
                    points
                } else {
                    free_on_shared / options.split_unit * options.split_unit
                };
                if take > 0 {
                    chunks.push(Chunk {
                        page: ChunkPage::Existing,
                        first_rung: page.next_rung,
                        points: 0..take,
                    });
                    done = take;
                }
            }
        }
    }
    let mut new_pages = 0;
    while done < points {
        let left = points - done;
        let take = if options.placement == ModulePlacement::ShareOrSplit && left > fresh {
            (fresh / options.split_unit * options.split_unit).max(1).min(fresh)
        } else {
            // 分割しない方針では、ページに収まらなくても1ページに描く (従来どおり)
            left
        };
        chunks.push(Chunk {
            page: ChunkPage::New(new_pages),
            first_rung: options.start_skip,
            points: done..done + take,
        });
        new_pages += 1;
        done += take;
    }
    Ok(chunks)
}

/// PLC I/O図面 (ラダーページ) を生成してプロジェクトへ足す。
///
/// - **1点=1ラング**。バスから各点へラングを引き、モジュールの点ピッチとラング間隔が
///   違っても線が重ならないよう、点ごとに違う列で振り分ける
/// - ラダー形式: 縦バス+横ラング (既定) / 横バス+縦ラング ([`LadderStyle`])
/// - 配置方針: 新しいページ / 前のページに丸ごと入れば同居 / 同居し入らない分を分割
///   ([`ModulePlacement`])。分割したモジュールは片ごとに分割片シンボル
///   (`plc_di_{n}p_s{start}`) で描き、片の切れ目に「続き」の参照を書く
/// - 割付表に足りない行は自動採番したアドレスで補う (信号名・コメントは表が正なので触らない)
/// - 生成物 (シート+同居先への追記+割付表の追記) は**1回の編集**なのでundo一発で元に戻る
pub fn generate_plc_sheet(
    engine: &mut Engine,
    module_ref: &str,
    spec: &PlcModuleSpec,
    options: &PlcSheetOptions,
    origin: EditOrigin,
) -> Result<Patch> {
    let module_ref = module_ref.trim();
    if module_ref.is_empty() {
        return Err(CoreError::InvalidCommand(
            "モジュールの参照記号 (例 PLC1) を指定してください".into(),
        ));
    }
    let spacing = options.rung_spacing_mm;
    if !(spacing > 0.0 && (spacing / GRID_MM - (spacing / GRID_MM).round()).abs() < 1e-9) {
        return Err(CoreError::InvalidCommand(format!(
            "ラング間隔は{GRID_MM}mmグリッドの正の倍数にしてください (指定: {spacing})"
        )));
    }
    if options.split_unit == 0 {
        return Err(CoreError::InvalidCommand("分割の単位は1点以上にしてください".into()));
    }
    if !(1..=PLC_POINT_MAX).contains(&spec.points) {
        return Err(CoreError::InvalidCommand(format!(
            "PLCモジュールの点数は1〜{PLC_POINT_MAX}です (指定: {})",
            spec.points
        )));
    }

    // 割付表: 足りない行を自動採番で補う (既にある信号名・コメントはそのまま)
    let existing: Vec<PlcAssignment> = engine
        .project()
        .plc_assignments
        .iter()
        .filter(|a| a.module_ref == module_ref)
        .cloned()
        .collect();
    let mut rows = existing.clone();
    for i in rows.len()..spec.points {
        rows.push(PlcAssignment {
            device: None,
            id: Uuid::new_v4(),
            module_ref: module_ref.to_string(),
            address: spec.address_at(i),
            signal_name: String::new(),
            comment: String::new(),
        });
    }
    let mut commands = Vec::new();
    if rows.len() != existing.len() {
        commands.push(Command::SetPlcAssignments {
            assignments: replaced_assignments(engine.project(), module_ref, rows.clone()),
        });
    }

    let shared = match options.placement {
        ModulePlacement::NewLadder => None,
        _ => last_ladder_page(engine.project(), options),
    };
    let chunks = plan_chunks(spec.points, options, shared.as_ref())?;
    let first_new_index = engine.project().sheets.len();
    let sheet_no = |page: ChunkPage| match page {
        ChunkPage::Existing => shared.as_ref().map_or(0, |p| p.sheet_no),
        ChunkPage::New(k) => first_new_index + k + 1,
    };
    // 新しいページは先に作る (続き参照が、後ろのページのidを使う)
    let new_count = chunks.iter().filter(|c| matches!(c.page, ChunkPage::New(_))).count();
    // 表題欄の会社名と図番は、プロジェクトのほかのシートに合わせる
    let title_block = crate::command::shared_title_block(&engine.project().sheets);
    let mut new_sheets: Vec<Sheet> = (0..new_count)
        .map(|n| {
            let suffix = if new_count > 1 {
                format!(" ({}/{new_count})", n + 1)
            } else {
                String::new()
            };
            let mut sheet = Sheet::new(
                &crate::sheet_names::free(engine.project(), &format!("PLC {module_ref}{suffix}")),
                PaperSize::A3,
                Orientation::Landscape,
            );
            sheet.title_block = title_block.clone();
            sheet.title_block.title = format!("PLC I/O {module_ref}{suffix}");
            sheet
        })
        .collect();
    let sheet_ids: Vec<SheetId> = chunks
        .iter()
        .map(|c| match c.page {
            ChunkPage::Existing => shared.as_ref().map(|p| p.sheet_id).expect("同居先"),
            ChunkPage::New(n) => new_sheets[n].id,
        })
        .collect();
    // 配置済みの同じ参照記号のモジュールの型番を引き継ぐ (元のシンボルを削除しても部品表に残る)
    let part_no = placed_part_no(engine.project(), module_ref);
    for (k, chunk) in chunks.iter().enumerate() {
        let link = |i: usize| (sheet_no(chunks[i].page), sheet_ids[i]);
        let prev = k.checked_sub(1).map(link);
        let next = (k + 1 < chunks.len()).then(|| link(k + 1));
        let mut entities = ladder_entities(module_ref, spec, options, &rows, chunk, prev, next);
        if let Some(Entity::Symbol(s)) = entities.first_mut() {
            s.value = part_no.clone();
        }
        match chunk.page {
            ChunkPage::Existing => {
                let sheet_id = sheet_ids[k];
                commands.extend(entities.into_iter().map(|entity| Command::AddEntity { sheet_id, entity }));
            }
            ChunkPage::New(n) => {
                for entity in entities {
                    new_sheets[n].entities.insert(entity.id(), entity);
                }
            }
        }
    }
    for (i, sheet) in new_sheets.into_iter().enumerate() {
        commands.push(Command::RestoreSheet {
            index: first_new_index + i,
            sheet: Box::new(sheet),
        });
    }
    engine.execute_batch(commands, origin)
}

/// 図面にある参照記号`module_ref`のPLCモジュールの型番 (シートの順で最初に見つかったもの)。無ければ空。
fn placed_part_no(project: &Project, module_ref: &str) -> String {
    project
        .sheets
        .iter()
        .flat_map(|s| s.entities.values())
        .find_map(|e| match e {
            Entity::Symbol(s)
                if s.reference.trim() == module_ref
                    && !s.value.trim().is_empty()
                    && (s.symbol_id.starts_with(PLC_DI_PREFIX) || s.symbol_id.starts_with(PLC_DO_PREFIX)) =>
            {
                Some(s.value.clone())
            }
            _ => None,
        })
        .unwrap_or_default()
}

/// 段の見出しの文字の下端から配線までの距離 (mm)。
const HEADING_DY_MM: f64 = 2.0;
/// 線番の上へ逃がすときの距離 (mm)。線番は配線から2.5mm上に、高さ2.5mmで描く。
const HEADING_ABOVE_NUMBER_DY_MM: f64 = 5.5;
/// 1段目の見出しを線番の上へ逃がせるラング間隔 (mm)。
const LIFT_FIRST_HEADING_MM: f64 = 10.0;
/// すべての段の見出しを線番の上へ逃がせるラング間隔 (mm)。狭いと上の段の配線の注記に重なる。
const LIFT_ALL_HEADINGS_MM: f64 = 12.5;

/// ラダー形式ごとの座標の向き。`along`=バスに沿う向き (ラングの並び)、`across`=バスから
/// モジュールへ向かう向き。縦バスは (along, across) = (Y, X)、横バスは (X, Y)。
#[derive(Clone, Copy)]
struct Axes {
    style: LadderStyle,
}

impl Axes {
    fn pt(self, along: f64, across: f64) -> Point {
        match self.style {
            LadderStyle::VerticalBus => Point::new(across, along),
            LadderStyle::HorizontalBus => Point::new(along, across),
        }
    }
    fn bus(self) -> f64 {
        match self.style {
            LadderStyle::VerticalBus => LADDER_BUS_X_MM,
            LadderStyle::HorizontalBus => LADDER_BUS_Y_MM,
        }
    }
    fn points(self) -> f64 {
        match self.style {
            LadderStyle::VerticalBus => LADDER_POINT_X_MM,
            LadderStyle::HorizontalBus => LADDER_POINT_Y_MM,
        }
    }
}

/// モジュール1片ぶんのラダー (シンボル・バス・ラング・接続点・見出し・続き参照)。純関数。
fn ladder_entities(
    module_ref: &str,
    spec: &PlcModuleSpec,
    options: &PlcSheetOptions,
    rows: &[PlcAssignment],
    chunk: &Chunk,
    prev_sheet: Option<(usize, SheetId)>,
    next_sheet: Option<(usize, SheetId)>,
) -> Vec<Entity> {
    let axes = Axes { style: options.ladder_style };
    let spacing = options.rung_spacing_mm;
    let m = chunk.points.len();
    let rung = |j: usize| LADDER_TOP_MM + (chunk.first_rung + j) as f64 * spacing;
    let point = |j: usize| rung(0) + j as f64 * PLC_POINT_PITCH_MM;
    let mut out: Vec<Entity> = Vec::new();

    // モジュールのシンボル: 丸ごとなら plc_di_{n}p、分割片なら plc_di_{m}p_s{開始点}
    let whole = m == spec.points;
    let symbol_id = if whole {
        spec.symbol_id()
    } else {
        format!(
            "{}{m}p_s{}",
            match spec.kind {
                PlcIoKind::Di => PLC_DI_PREFIX,
                PlcIoKind::Do => PLC_DO_PREFIX,
            },
            chunk.points.start + 1
        )
    };
    let mut attrs = std::collections::BTreeMap::new();
    attrs.insert(PLC_LADDER_ATTR.to_string(), options.ladder_style.key().to_string());
    attrs.insert(PLC_RUNG_SPACING_ATTR.to_string(), fmt_mm(spacing));
    attrs.insert(
        PLC_RUNGS_ATTR.to_string(),
        format!("{}-{}", chunk.first_rung, chunk.first_rung + m - 1),
    );
    let mut inst = SymbolInstance {
        device: None,
        function: None,
        id: Uuid::new_v4(),
        symbol_id,
        at: Point::new(0.0, 0.0),
        rotation: 0,
        mirror: false,
        reference: module_ref.to_string(),
        value: String::new(),
        attrs,
    };
    if let Some(def) = resolve_symbol(&inst.symbol_id) {
        // 横バスはピンがバス側 (上) を向き、点番号が左→右に並ぶ向きを選ぶ
        if options.ladder_style == LadderStyle::HorizontalBus {
            // 回転だけでは「ピンが上」と「左→右」を両立できない向きがあるので、反転も試す
            'search: for mirror in [false, true] {
                for rotation in [90u16, 270] {
                    inst.rotation = rotation;
                    inst.mirror = mirror;
                    let pins = pin_positions(&inst, &def);
                    let upward = pins.first().is_some_and(|p| p.1.y < 0.0);
                    let rightward = pins.len() < 2 || pins[1].1.x > pins[0].1.x;
                    if upward && rightward {
                        break 'search;
                    }
                }
            }
        }
        // 1点目のピンが1本目のラングの位置へ来るよう平行移動する
        let first = pin_positions(&inst, &def)
            .into_iter()
            .next()
            .map(|(_, p)| p)
            .unwrap_or(Point::new(0.0, 0.0));
        let target = axes.pt(point(0), axes.points());
        inst.at = Point::new(target.x - first.x, target.y - first.y);
    }
    out.push(Entity::Symbol(inst));

    // バス: 1本目のラングの手前から最後のラングまで。始端にネットラベル。
    // 1段目の見出しを線番の上へ逃がすときは、母線の名前がさらに上へ来るようにバスを伸ばす
    let vertical = options.ladder_style == LadderStyle::VerticalBus;
    let lift = |j: usize| {
        vertical && spacing >= if j == 0 { LIFT_FIRST_HEADING_MM } else { LIFT_ALL_HEADINGS_MM }
    };
    let bus_start = rung(0) - if lift(0) { 10.0 } else { 5.0 };
    out.push(wire(vec![axes.pt(bus_start, axes.bus()), axes.pt(rung(m - 1), axes.bus())]));
    out.push(Entity::NetLabel(NetLabel {
        id: Uuid::new_v4(),
        at: axes.pt(bus_start, axes.bus()),
        name: LADDER_RAIL_NET.into(),
        rotation: 0,
        attrs: Default::default(),
    }));

    for j in 0..m {
        let (r, pt) = (rung(j), point(j));
        let row = &rows[chunk.points.start + j];
        // 点ごとに違う列で振り分ける (ラング間隔と点ピッチが違っても線が重ならない)
        let drop = axes.points() - 5.0 - (m - 1 - j) as f64 * GRID_MM;
        let points = if (pt - r).abs() < 1e-9 {
            vec![axes.pt(r, axes.bus()), axes.pt(r, axes.points())]
        } else {
            vec![
                axes.pt(r, axes.bus()),
                axes.pt(r, drop),
                axes.pt(pt, drop),
                axes.pt(pt, axes.points()),
            ]
        };
        out.push(wire(points));
        out.push(Entity::Junction(Junction {
            id: Uuid::new_v4(),
            at: axes.pt(r, axes.bus()),
        }));
        // ラングの見出し: アドレス+信号名。横バスでは隣と重ならないよう2段に互い違いで置く
        let label = [row.address.as_str(), row.signal_name.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if !label.is_empty() {
            let at = match options.ladder_style {
                LadderStyle::VerticalBus => {
                    let dy = if lift(j) { HEADING_ABOVE_NUMBER_DY_MM } else { HEADING_DY_MM };
                    Point::new(LADDER_BUS_X_MM + 5.0, r - dy)
                }
                LadderStyle::HorizontalBus => {
                    Point::new(r + 1.0, LADDER_BUS_Y_MM + 5.0 + (j % 2) as f64 * 4.0)
                }
            };
            out.push(text(at, label));
        }
    }
    // 分割したときの続き参照: 片の前後に「/シート番号」を書き、指す先をシンボルに覚えておく
    let notes = [
        (prev_sheet, PLC_PREV_NOTE_ATTR, prev_note as fn(usize) -> String, axes.pt(bus_start - 5.0, axes.bus() + 5.0)),
        (next_sheet, PLC_NEXT_NOTE_ATTR, next_note, axes.pt(rung(m - 1) + 5.0, axes.bus() + 5.0)),
    ];
    for (link, attr, note, at) in notes {
        let Some((no, sheet_id)) = link else { continue };
        let entity = text(at, note(no));
        if let Some(Entity::Symbol(s)) = out.first_mut() {
            s.attrs.insert(attr.to_string(), format!("{sheet_id}/{}", entity.id()));
        }
        out.push(entity);
    }
    out
}

fn wire(points: Vec<Point>) -> Entity {
    Entity::Wire(Wire {
        dashed: false,
        weight_mm: None,
        id: Uuid::new_v4(),
        points,
        color: String::new(),
        sq: 0.0,
        length_m: None,
        length_source: Default::default(),
        part_no: None,
        net: None,
        net_fixed: false,
        number: None,
        net_name: None,
    })
}

fn text(at: Point, body: String) -> Entity {
    Entity::Text(TextEntity {
        id: Uuid::new_v4(),
        at,
        text: body,
        height: 2.5,
        rotation: 0,
        anchor: crate::model::TextAnchor::Start,
        color: None,
        bold: false,
        leader_to: None,
        spacing: None,
        stretch: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{EditOrigin, Engine, PatchOp};
    use crate::geometry::Point;
    use crate::model::*;
    use crate::netlist::pin_positions;
    use crate::symbol::resolve_symbol;
    use uuid::Uuid;

    fn spec(points: usize, kind: PlcIoKind, prefix: &str, style: PlcAddressStyle) -> PlcModuleSpec {
        PlcModuleSpec {
            points,
            kind,
            address_prefix: prefix.into(),
            address_style: style,
        }
    }

    fn di16() -> PlcModuleSpec {
        spec(16, PlcIoKind::Di, "X", PlcAddressStyle::Mitsubishi)
    }

    /// PLCモジュールを1つ置いただけのプロジェクト (参照記号PLC1)。
    fn project_with_module(points: usize) -> (Project, EntityId) {
        let mut project = Project::new("plc");
        let sid = project.sheets[0].id;
        let inst = SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: format!("plc_di_{points}p"),
            at: Point::new(200.0, 100.0),
            rotation: 0,
            mirror: false,
            reference: "PLC1".into(),
            value: "FX5-16EX".into(),
            attrs: Default::default(),
        };
        let id = inst.id;
        let sheet = project.sheet_mut(sid).unwrap();
        sheet.entities.insert(id, Entity::Symbol(inst));
        (project, id)
    }

    fn assignment(module_ref: &str, address: &str, signal: &str, comment: &str) -> PlcAssignment {
        PlcAssignment {
            device: None,
            id: Uuid::new_v4(),
            module_ref: module_ref.into(),
            address: address.into(),
            signal_name: signal.into(),
            comment: comment.into(),
        }
    }

    /// Mitsubishi-style addresses count up in octal, so the eighth point of an X module is X10 rather than X8.
    /// 三菱式のアドレスは8進で数えるので、Xモジュールの8点目はX8ではなくX10になる。
    #[test]
    fn mitsubishi_addresses_count_up_in_octal() {
        let m = di16();
        let addresses = m.addresses(0);
        assert_eq!(addresses.len(), 16);
        assert_eq!(&addresses[0..9], ["X0", "X1", "X2", "X3", "X4", "X5", "X6", "X7", "X10"]);
        assert_eq!(addresses[15], "X17");
    }

    /// Siemens-style addresses are written as byte.bit with eight bits per byte, so the ninth point is %I1.0.
    /// Siemens式のアドレスは「バイト.ビット」で1バイト8点なので、9点目は%I1.0になる。
    #[test]
    fn siemens_addresses_are_written_as_byte_and_bit() {
        let m = spec(16, PlcIoKind::Di, "%I", PlcAddressStyle::Siemens);
        let addresses = m.addresses(0);
        assert_eq!(addresses[0], "%I0.0");
        assert_eq!(addresses[7], "%I0.7");
        assert_eq!(addresses[8], "%I1.0");
    }

    /// Allen-Bradley-style addresses are written as word/bit with sixteen bits per word, so the seventeenth point is I:1/0.
    /// Allen-Bradley式のアドレスは「ワード/ビット」で1ワード16点なので、17点目はI:1/0になる。
    #[test]
    fn allen_bradley_addresses_are_written_as_word_and_bit() {
        let m = spec(32, PlcIoKind::Di, "I:", PlcAddressStyle::Ab);
        let addresses = m.addresses(0);
        assert_eq!(addresses[0], "I:0/0");
        assert_eq!(addresses[15], "I:0/15");
        assert_eq!(addresses[16], "I:1/0");
    }

    /// Auto-numbering can start from a point offset, so a second module continues where the first one ended.
    /// アドレスの自動採番は開始点をずらせるので、2枚目のモジュールは1枚目の続きから振れる。
    #[test]
    fn auto_addresses_can_start_from_a_point_offset() {
        let m = spec(4, PlcIoKind::Do, "Y", PlcAddressStyle::Mitsubishi);
        assert_eq!(m.addresses(16), ["Y20", "Y21", "Y22", "Y23"]);
    }

    /// A module definition knows which dynamic symbol to place: input modules use plc_di_{n}p and output modules plc_do_{n}p.
    /// モジュール定義は置くべき動的シンボルを知っている (入力=plc_di_{n}p、出力=plc_do_{n}p)。
    #[test]
    fn a_module_definition_names_its_drawing_symbol() {
        assert_eq!(di16().symbol_id(), "plc_di_16p");
        assert_eq!(
            spec(8, PlcIoKind::Do, "Y", PlcAddressStyle::Mitsubishi).symbol_id(),
            "plc_do_8p"
        );
    }

    /// A module definition survives the round trip through the parts-database JSON column.
    /// モジュール定義は部品DBのJSON列を往復しても内容が変わらない。
    #[test]
    fn a_module_definition_round_trips_through_json() {
        let m = spec(8, PlcIoKind::Do, "%Q", PlcAddressStyle::Siemens);
        let back = PlcModuleSpec::parse(&m.to_json()).expect("読み直せる");
        assert_eq!(back, m);
        assert!(PlcModuleSpec::parse("").is_none(), "空欄はモジュールではない");
        assert!(PlcModuleSpec::parse("{ 壊れた").is_none());
    }

    /// The assignment table is written to CSV as address, signal name and comment, and reading it back gives the same rows.
    /// 割付表はアドレス・信号名・コメントの3列でCSVになり、読み直すと同じ行に戻る。
    #[test]
    fn the_assignment_table_round_trips_through_csv() {
        let mut project = Project::new("t");
        project.plc_assignments = vec![
            assignment("PLC1", "X0", "起動押釦", "PB1"),
            assignment("PLC1", "X1", "停止押釦, 非常停止", ""),
        ];
        let csv = assignments_csv(&project, "PLC1");
        assert_eq!(csv.lines().next().unwrap(), "アドレス,信号名,コメント");
        let rows = parse_assignments_csv(&csv, "PLC1").expect("読める");
        let seen: Vec<(String, String, String)> = rows
            .iter()
            .map(|r| (r.address.clone(), r.signal_name.clone(), r.comment.clone()))
            .collect();
        assert_eq!(
            seen,
            vec![
                ("X0".into(), "起動押釦".into(), "PB1".into()),
                ("X1".into(), "停止押釦, 非常停止".into(), String::new()),
            ]
        );
        assert!(rows.iter().all(|r| r.module_ref == "PLC1"));
    }

    /// A signal name or comment that starts with a minus or equals sign comes back unchanged after writing the assignment table to CSV and reading it again.
    /// マイナスや等号で始まる信号名・コメントは、割付表をCSVに書き出して読み直しても変わらない。
    #[test]
    fn names_starting_with_a_sign_survive_the_csv_round_trip() {
        let mut project = Project::new("t");
        project.plc_assignments = vec![assignment("PLC1", "X0", "-K1 運転", "=A1+K1")];
        let rows = parse_assignments_csv(&assignments_csv(&project, "PLC1"), "PLC1").expect("読める");
        assert_eq!(rows[0].signal_name, "-K1 運転");
        assert_eq!(rows[0].comment, "=A1+K1");
    }

    /// A CSV without a header row is read as data, so a spreadsheet exported without titles still loads.
    /// 見出し行の無いCSVもデータとして読めるので、見出しを付けずに書き出した表もそのまま取り込める。
    #[test]
    fn a_csv_without_a_header_row_is_still_read() {
        let rows = parse_assignments_csv("X0,起動,\nX1,停止,\n", "PLC1").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].address, "X0");
    }

    /// Importing a CSV replaces only the target module's rows and leaves other modules untouched; one undo puts the old table back.
    /// CSVの取り込みは対象モジュールの行だけを置き換え、他のモジュールの割付はそのまま残る。undo一発で元の表に戻る。
    #[test]
    fn importing_a_csv_replaces_only_the_target_module() {
        let mut project = Project::new("t");
        project.plc_assignments = vec![
            assignment("PLC1", "X0", "旧", ""),
            assignment("PLC2", "Y0", "他のモジュール", ""),
        ];
        let mut engine = Engine::new(project);
        import_assignments_csv(&mut engine, "PLC1", "X0,新,\nX1,追加,\n", EditOrigin::User).unwrap();
        let table = &engine.project().plc_assignments;
        assert_eq!(table.len(), 3, "PLC1が2行+PLC2が1行: {table:?}");
        assert!(table.iter().any(|a| a.module_ref == "PLC2" && a.signal_name == "他のモジュール"));
        assert!(table.iter().any(|a| a.module_ref == "PLC1" && a.signal_name == "新"));
        assert!(!table.iter().any(|a| a.signal_name == "旧"), "古い行は消える");
        engine.undo().unwrap().unwrap();
        assert_eq!(engine.project().plc_assignments.len(), 2, "undo一発で戻る");
    }

    /// A CSV row without the three columns is refused, and the drawing keeps its old assignment table.
    /// 3列に足りない行があるCSVは拒否され、図面の割付表は元のまま変わらない。
    #[test]
    fn a_malformed_csv_row_is_refused_without_changing_the_table() {
        let mut project = Project::new("t");
        project.plc_assignments = vec![assignment("PLC1", "X0", "元", "")];
        let mut engine = Engine::new(project);
        assert!(parse_assignments_csv("X0\n", "PLC1").is_err());
        assert!(import_assignments_csv(&mut engine, "PLC1", "X0\n", EditOrigin::User).is_err());
        assert_eq!(engine.project().plc_assignments[0].signal_name, "元");
    }

    /// Each point of the assignment table picks up the connected device and the wire number from the drawing.
    /// 割付表の各点は、図面の結線から接続先の機器と線番を拾ってくる。
    #[test]
    fn each_point_picks_up_its_target_and_wire_number_from_the_drawing() {
        let (mut project, _) = project_with_module(4);
        let sid = project.sheets[0].id;
        project.plc_assignments = vec![
            assignment("PLC1", "X0", "起動押釦", "常時開"),
            assignment("PLC1", "X1", "停止押釦", ""),
        ];
        // 1点目のピン位置へ抵抗R1のピン2から電線を引く (線番101)
        let Entity::Symbol(inst) = project.sheets[0]
            .entities
            .values()
            .find(|e| matches!(e, Entity::Symbol(s) if s.reference == "PLC1"))
            .unwrap()
            .clone()
        else {
            panic!()
        };
        let def = resolve_symbol(&inst.symbol_id).unwrap();
        let pin1 = pin_positions(&inst, &def)
            .into_iter()
            .find(|(no, _)| no == "1")
            .unwrap()
            .1;
        let r1 = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "resistor".into(),
            at: Point::new(pin1.x - 20.0, pin1.y),
            rotation: 0,
            mirror: false,
            reference: "R1".into(),
            value: String::new(),
            attrs: Default::default(),
        });
        let wire = Entity::Wire(Wire {
            id: Uuid::new_v4(),
            points: vec![Point::new(pin1.x - 12.5, pin1.y), pin1],
            color: "black".into(),
            sq: 0.3,
            length_m: None,
            length_source: Default::default(),
            part_no: None,
            net: Some("101".into()),
            dashed: false, weight_mm: None,
            net_fixed: false,
            number: None,
            net_name: None,
        });
        let sheet = project.sheet_mut(sid).unwrap();
        for e in [r1, wire] {
            sheet.entities.insert(e.id(), e);
        }
        let points = plc_points(&project, "PLC1");
        assert_eq!(points.len(), 2, "割付表の行数ぶん");
        assert_eq!(points[0].address, "X0");
        assert_eq!(points[0].signal_name, "起動押釦");
        assert_eq!(points[0].comment, "常時開");
        assert_eq!(points[0].target, "R1:2", "結線した相手が接続先になる");
        assert_eq!(points[0].wire_no, "101");
        assert_eq!(points[1].target, "", "未結線の点は接続先が空欄");
        assert_eq!(points[1].wire_no, "");
    }

    /// The modules placed on the drawing are listed with their point count and I/O kind, so the editor can offer them for selection.
    /// 図面に置かれたPLCモジュールは点数と入出力の種別つきで一覧でき、エディタの選択肢にできる。
    #[test]
    fn placed_modules_are_listed_with_their_point_count_and_kind() {
        let (project, entity_id) = project_with_module(8);
        let modules = plc_modules(&project);
        assert_eq!(modules.len(), 1);
        assert_eq!(modules[0].entity_id, entity_id);
        assert_eq!(modules[0].reference, "PLC1");
        assert_eq!(modules[0].points, 8);
        assert_eq!(modules[0].kind, PlcIoKind::Di);
        assert_eq!(modules[0].sheet_id, project.sheets[0].id);
    }

    /// Generating an I/O drawing adds one new sheet whose ladder has one rung per point of the module.
    /// I/O図面の生成はシートを1枚増やし、そのラダーにはモジュールの点数ぶんのラングが並ぶ。
    #[test]
    fn generating_an_io_drawing_makes_one_rung_per_point() {
        let (project, _) = project_with_module(4);
        let mut engine = Engine::new(project);
        let sheets_before = engine.project().sheets.len();
        generate_plc_sheet(
            &mut engine,
            "PLC1",
            &spec(4, PlcIoKind::Di, "X", PlcAddressStyle::Mitsubishi),
            &PlcSheetOptions::default(),
            EditOrigin::User,
        )
        .unwrap();
        assert_eq!(engine.project().sheets.len(), sheets_before + 1);
        let sheet = engine.project().sheets.last().unwrap();
        assert_eq!(rung_ys(sheet).len(), 4, "1点=1ラング");
        // モジュールのシンボルも1つ置かれる
        assert_eq!(
            sheet
                .entities
                .values()
                .filter(|e| matches!(e, Entity::Symbol(s) if s.reference == "PLC1"))
                .count(),
            1
        );
    }

    /// Making the I/O sheet of the same module again gives the new sheet a free name, so no two sheets share a name.
    /// 同じモジュールのI/O図面をもう一度作ると、新しいシートには使われていない名前が付き、シート名は重複しない。
    #[test]
    fn a_second_io_sheet_of_a_module_gets_a_free_name() {
        let (project, _) = project_with_module(4);
        let mut engine = Engine::new(project);
        for _ in 0..2 {
            let spec = spec(4, PlcIoKind::Di, "X", PlcAddressStyle::Mitsubishi);
            generate_plc_sheet(&mut engine, "PLC1", &spec, &PlcSheetOptions::default(), EditOrigin::User).unwrap();
        }
        let names: Vec<&str> = engine.project().sheets.iter().rev().take(2).map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["PLC PLC1 (2)", "PLC PLC1"]);
    }

    /// Wiring a field device onto a generated rung makes that device the target of the matching point in the assignment table.
    /// 生成したラングへ現場機器を結線すると、その機器が割付表の対応する点の接続先になる。
    #[test]
    fn a_device_wired_onto_a_generated_rung_becomes_that_points_target() {
        let (mut project, _) = project_with_module(4);
        project.plc_assignments = vec![
            assignment("PLC1", "X0", "非常停止", ""),
            assignment("PLC1", "X1", "運転指令", ""),
            assignment("PLC1", "X2", "停止指令", ""),
            assignment("PLC1", "X3", "予備", ""),
        ];
        let mut engine = Engine::new(project);
        generate_plc_sheet(
            &mut engine,
            "PLC1",
            &spec(4, PlcIoKind::Di, "X", PlcAddressStyle::Mitsubishi),
            &PlcSheetOptions::default(),
            EditOrigin::User,
        )
        .unwrap();
        // 生成された1点目のラングの、母線側の端へ非常停止押釦を置く
        let sheet = engine.project().sheets.last().unwrap();
        let Entity::Symbol(module) = sheet
            .entities
            .values()
            .find(|e| matches!(e, Entity::Symbol(s) if s.reference == "PLC1"))
            .unwrap()
            .clone()
        else {
            panic!()
        };
        let def = resolve_symbol(&module.symbol_id).unwrap();
        let pin1 = pin_positions(&module, &def)
            .into_iter()
            .find(|(no, _)| no == "1")
            .unwrap()
            .1;
        let bus_end = sheet
            .entities
            .values()
            .find_map(|e| match e {
                Entity::Wire(w) if w.points.last() == Some(&pin1) => w.points.first().copied(),
                _ => None,
            })
            .expect("1点目のラングがある");
        let sid = sheet.id;
        let pb = Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            // ピン1が母線側の端に重なる位置 (ピンは中心から±7.5mm)
            symbol_id: "emergency_stop".into(),
            at: Point::new(bus_end.x + 7.5, bus_end.y),
            rotation: 0,
            mirror: false,
            reference: "PB1".into(),
            value: String::new(),
            attrs: Default::default(),
        });
        engine
            .execute(crate::command::Command::AddEntity {
                sheet_id: sid,
                entity: pb,
            })
            .unwrap();
        let points = plc_points(engine.project(), "PLC1");
        // ラングの配線は、押釦の2番の端子の上を通って1番の端子に着くので、接続の相手は近い方の2番
        // このラングの配線は押釦を素通りして母線にも着いているので、母線の名前も出る
        assert_eq!(points[0].target, "P24, PB1:2", "結線した押釦が1点目の接続先になる");
        // 押釦を置いていない点は、母線に直接つながる。隣の点の番号ではなく母線の名前を出す
        assert_eq!(points[1].target, "P24", "他の点の接続先は母線の名前");
    }

    /// Rungs sit at the requested vertical spacing, and the requested number of leading rung positions is left empty.
    /// ラングは指定したラング間隔で並び、先頭の指定本数ぶんの位置は空けられる。
    #[test]
    fn rungs_follow_the_requested_spacing_and_leading_skip() {
        let (project, _) = project_with_module(3);
        let mut engine = Engine::new(project);
        let options = PlcSheetOptions {
            rung_spacing_mm: 12.5,
            start_skip: 2,
            ..Default::default()
        };
        generate_plc_sheet(
            &mut engine,
            "PLC1",
            &spec(3, PlcIoKind::Di, "X", PlcAddressStyle::Mitsubishi),
            &options,
            EditOrigin::User,
        )
        .unwrap();
        let sheet = engine.project().sheets.last().unwrap();
        let ys = rung_ys(sheet);
        assert_eq!(ys.len(), 3);
        assert!((ys[1] - ys[0] - 12.5).abs() < 1e-9, "ラング間隔: {ys:?}");
        assert!((ys[2] - ys[1] - 12.5).abs() < 1e-9);
        // 先頭スキップ2本ぶん下から始まる
        let top = LADDER_TOP_MM + 2.0 * 12.5;
        assert!((ys[0] - top).abs() < 1e-9, "先頭スキップ: {ys:?}");
    }

    /// The whole generated page is a single edit, so one undo removes the sheet and everything on it.
    /// 生成したページ全体が1回の編集なので、undo一発でシートごと消える。
    #[test]
    fn a_generated_io_page_is_undone_in_one_step() {
        let (project, _) = project_with_module(8);
        let mut engine = Engine::new(project);
        let before = engine.project().sheets.len();
        generate_plc_sheet(
            &mut engine,
            "PLC1",
            &di16(),
            &PlcSheetOptions::default(),
            EditOrigin::User,
        )
        .unwrap();
        assert_eq!(engine.undo_depth(), 1, "コマンドが何本でも履歴は1件");
        engine.undo().unwrap().unwrap();
        assert_eq!(engine.project().sheets.len(), before, "undo一発で元通り");
    }

    /// Generating twice adds a second sheet instead of overwriting the first one.
    /// 2回生成すると1枚目を上書きせず、2枚目のシートが増える。
    #[test]
    fn generating_twice_adds_a_second_sheet() {
        let (project, _) = project_with_module(4);
        let mut engine = Engine::new(project);
        let module = spec(4, PlcIoKind::Di, "X", PlcAddressStyle::Mitsubishi);
        for _ in 0..2 {
            generate_plc_sheet(
                &mut engine,
                "PLC1",
                &module,
                &PlcSheetOptions::default(),
                EditOrigin::User,
            )
            .unwrap();
        }
        assert_eq!(engine.project().sheets.len(), 3, "元の1枚+生成2枚");
    }

    /// A generated I/O page has no ERC complaints: every point is wired and every wire end lands on something.
    /// 生成したI/Oページには ERC の指摘が出ない (全ての点が結線され、電線の端はどこかに繋がっている)。
    #[test]
    fn a_generated_io_page_passes_the_electrical_rule_check() {
        let mut engine = Engine::new(Project::new("t"));
        generate_plc_sheet(
            &mut engine,
            "PLC1",
            &spec(6, PlcIoKind::Di, "X", PlcAddressStyle::Mitsubishi),
            &PlcSheetOptions::default(),
            EditOrigin::User,
        )
        .unwrap();
        let sheet = engine.project().sheets.last().unwrap();
        let diags = crate::verify::verify_sheet(sheet, &crate::symbol::sheet_symbol_defs(sheet));
        let erc: Vec<_> = diags.iter().filter(|d| d.code.starts_with("erc.")).collect();
        assert!(erc.is_empty(), "ERC指摘なし: {erc:?}");
    }

    /// Generating for a module with no assignments fills the table with auto-numbered addresses in the same single edit.
    /// 割付表が空のモジュールを生成すると、同じ1回の編集の中で自動採番したアドレスが表に入る。
    #[test]
    fn generating_fills_an_empty_assignment_table_with_auto_addresses() {
        let (project, _) = project_with_module(4);
        let mut engine = Engine::new(project);
        generate_plc_sheet(
            &mut engine,
            "PLC1",
            &spec(4, PlcIoKind::Di, "X", PlcAddressStyle::Mitsubishi),
            &PlcSheetOptions::default(),
            EditOrigin::User,
        )
        .unwrap();
        let addresses: Vec<&str> = engine
            .project()
            .plc_assignments
            .iter()
            .map(|a| a.address.as_str())
            .collect();
        assert_eq!(addresses, ["X0", "X1", "X2", "X3"]);
        engine.undo().unwrap().unwrap();
        assert!(engine.project().plc_assignments.is_empty(), "undoで表も戻る");
    }

    /// Existing signal names are kept when the page is generated: the assignment table stays the master of names and comments.
    /// 生成しても既存の信号名は保たれる (信号名・コメントは割付表が正)。
    #[test]
    fn generating_keeps_the_signal_names_already_in_the_table() {
        let (mut project, _) = project_with_module(2);
        project.plc_assignments = vec![assignment("PLC1", "X0", "起動押釦", "")];
        let mut engine = Engine::new(project);
        generate_plc_sheet(
            &mut engine,
            "PLC1",
            &spec(2, PlcIoKind::Di, "X", PlcAddressStyle::Mitsubishi),
            &PlcSheetOptions::default(),
            EditOrigin::User,
        )
        .unwrap();
        let sheet = engine.project().sheets.last().unwrap();
        let texts: Vec<String> = sheet
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::Text(t) => Some(t.text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            texts.iter().any(|t| t.contains("起動押釦") && t.contains("X0")),
            "ラングに信号名とアドレスが載る: {texts:?}"
        );
    }

    /// 生成して、最後のシートのERC指摘 (erc.*) を返す。
    fn erc_of(sheet: &Sheet) -> Vec<crate::verify::Diagnostic> {
        crate::verify::verify_sheet(sheet, &crate::symbol::sheet_symbol_defs(sheet))
            .into_iter()
            .filter(|d| d.code.starts_with("erc."))
            .collect()
    }

    fn generate(engine: &mut Engine, module_ref: &str, points: usize, options: &PlcSheetOptions) {
        generate_plc_sheet(
            engine,
            module_ref,
            &spec(points, PlcIoKind::Di, "X", PlcAddressStyle::Mitsubishi),
            options,
            EditOrigin::User,
        )
        .expect("生成");
    }

    /// シート上の参照記号 `reference` のモジュールシンボルの symbol_id。
    fn module_symbols(sheet: &Sheet, reference: &str) -> Vec<String> {
        let mut ids: Vec<String> = sheet
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::Symbol(s) if s.reference == reference => Some(s.symbol_id.clone()),
                _ => None,
            })
            .collect();
        ids.sort();
        ids
    }

    /// The horizontal-bus style lays the bus along the top and drops one vertical rung per point to the module lying below it, points running left to right; the page passes the ERC.
    /// 横バス形式は上にバスを横に引き、点ごとに縦のラングを下のモジュールへ下ろす (点は左から右へ並ぶ)。ページはERCを通る。
    #[test]
    fn the_horizontal_bus_style_drops_vertical_rungs_left_to_right() {
        let mut engine = Engine::new(Project::new("t"));
        let options = PlcSheetOptions { ladder_style: LadderStyle::HorizontalBus, ..Default::default() };
        generate(&mut engine, "PLC1", 6, &options);
        let sheet = engine.project().sheets.last().unwrap();
        let starts: Vec<(f64, f64)> = sheet
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::Wire(w) if (w.points[0].y - LADDER_BUS_Y_MM).abs() < 1e-9
                    && (w.points.last().unwrap().y - LADDER_POINT_Y_MM).abs() < 1e-9 =>
                {
                    Some((w.points[0].x, w.points.last().unwrap().x))
                }
                _ => None,
            })
            .collect();
        assert_eq!(starts.len(), 6, "1点=1本の縦ラング: {starts:?}");
        let mut xs: Vec<f64> = starts.iter().map(|s| s.0).collect();
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(xs[0], LADDER_TOP_MM);
        assert!((xs[1] - xs[0] - DEFAULT_RUNG_SPACING_MM).abs() < 1e-9, "ラング間隔: {xs:?}");
        let erc = erc_of(sheet);
        assert!(erc.is_empty(), "ERC指摘なし: {erc:?}");
        // モジュールはバスの下に横倒しで置かれ、接続点はバス側 (上) を向いて左→右に並ぶ
        let module = sheet.entities.values().find_map(|e| match e {
            Entity::Symbol(s) if s.reference == "PLC1" => Some(s.clone()),
            _ => None,
        }).unwrap();
        let def = resolve_symbol(&module.symbol_id).unwrap();
        let pins = pin_positions(&module, &def);
        assert!(pins.iter().all(|p| p.1.y < module.at.y), "接続点は箱の上: {pins:?}");
        assert!(pins.windows(2).all(|w| w[1].1.x > w[0].1.x), "左→右: {pins:?}");
        assert!(pins.iter().all(|p| (p.1.y - LADDER_POINT_Y_MM).abs() < 1e-9));
    }

    /// With "share if it fits", a module that fits in the rungs left on the last generated page goes onto that page instead of a new one.
    /// 「収まる場合のみ同居」では、最後に生成したページの残りのラングに丸ごと入るモジュールは、新しいページではなくそのページへ入る。
    #[test]
    fn share_if_fits_puts_a_small_module_on_the_last_page() {
        let mut engine = Engine::new(Project::new("t"));
        let options = PlcSheetOptions { placement: ModulePlacement::ShareIfFits, ..Default::default() };
        generate(&mut engine, "PLC1", 8, &options);
        let sheets = engine.project().sheets.len();
        generate(&mut engine, "PLC2", 8, &options);
        assert_eq!(engine.project().sheets.len(), sheets, "ページは増えない");
        let sheet = engine.project().sheets.last().unwrap();
        assert_eq!(module_symbols(sheet, "PLC2"), ["plc_di_8p"]);
        assert!(erc_of(sheet).is_empty(), "{:?}", erc_of(sheet));
        // 2つ目は前のモジュールの1ラング後ろから始まる
        let rungs = |r: &str| {
            sheet.entities.values().find_map(|e| match e {
                Entity::Symbol(s) if s.reference == r => s.attrs.get(PLC_RUNGS_ATTR).cloned(),
                _ => None,
            })
        };
        assert_eq!(rungs("PLC1").as_deref(), Some("0-7"));
        assert_eq!(rungs("PLC2").as_deref(), Some("9-16"));
    }

    /// With "share if it fits", a module too big for the rungs left goes onto a new page whole.
    /// 「収まる場合のみ同居」で残りのラングに入らないモジュールは、丸ごと新しいページへ行く。
    #[test]
    fn share_if_fits_starts_a_new_page_when_the_module_does_not_fit() {
        let mut engine = Engine::new(Project::new("t"));
        let options = PlcSheetOptions { placement: ModulePlacement::ShareIfFits, ..Default::default() };
        generate(&mut engine, "PLC1", 16, &options);
        let sheets = engine.project().sheets.len();
        generate(&mut engine, "PLC2", 8, &options);
        assert_eq!(engine.project().sheets.len(), sheets + 1);
        assert_eq!(module_symbols(engine.project().sheets.last().unwrap(), "PLC2"), ["plc_di_8p"]);
    }

    /// With "share and split", the rungs left on the last page are filled in whole split units and the rest of the module continues on a new page, each piece drawn as a split module with continuation references; one undo removes everything.
    /// 「同居し必要なら分割」では、最後のページの残りのラングを分割の単位ごとに埋め、残りは新しいページへ続ける。各片は分割片のシンボルで描かれ続き参照が付き、undo一発ですべて消える。
    #[test]
    fn share_or_split_fills_the_last_page_and_continues_on_a_new_one() {
        let mut engine = Engine::new(Project::new("t"));
        let options = PlcSheetOptions {
            placement: ModulePlacement::ShareOrSplit,
            split_unit: 4,
            ..Default::default()
        };
        generate(&mut engine, "PLC1", 16, &options);
        let before = engine.project().sheets.len();
        let depth = engine.undo_depth();
        // 1ページ22ラング: PLC1が0〜15を使い、16を空けて17〜21の5ラングが残る → 4点だけ入る
        generate(&mut engine, "PLC2", 16, &options);
        let sheets = &engine.project().sheets;
        assert_eq!(sheets.len(), before + 1, "新しいページは1枚");
        assert_eq!(module_symbols(&sheets[before - 1], "PLC2"), ["plc_di_4p_s1"]);
        assert_eq!(module_symbols(&sheets[before], "PLC2"), ["plc_di_12p_s5"]);
        let texts = |sheet: &Sheet| -> Vec<String> {
            sheet.entities.values().filter_map(|e| match e {
                Entity::Text(t) => Some(t.text.clone()),
                _ => None,
            }).collect()
        };
        assert!(texts(&sheets[before - 1]).contains(&format!("続き → /{}", before + 1)));
        assert!(texts(&sheets[before]).contains(&format!("← /{before} から")));
        for sheet in &sheets[before - 1..] {
            assert!(erc_of(sheet).is_empty(), "{}: {:?}", sheet.name, erc_of(sheet));
        }
        assert_eq!(engine.undo_depth(), depth + 1, "1回の編集");
        engine.undo().unwrap();
        assert_eq!(engine.project().sheets.len(), before);
        assert_eq!(module_symbols(engine.project().sheets.last().unwrap(), "PLC2"), Vec::<String>::new());
    }

    /// With "share and split", a module larger than a whole page is spread over as many pages as it needs, each piece no longer than a page.
    /// 「同居し必要なら分割」では、1ページに入らない大きなモジュールは必要な枚数のページに分かれ、どの片も1ページに収まる。
    #[test]
    fn share_or_split_spreads_a_big_module_over_several_pages() {
        let mut engine = Engine::new(Project::new("t"));
        let options = PlcSheetOptions { placement: ModulePlacement::ShareOrSplit, ..Default::default() };
        let before = engine.project().sheets.len();
        generate(&mut engine, "PLC1", 64, &options);
        let pieces: Vec<String> = engine.project().sheets[before..]
            .iter()
            .flat_map(|s| module_symbols(s, "PLC1"))
            .collect();
        assert_eq!(pieces, ["plc_di_16p_s1", "plc_di_16p_s17", "plc_di_16p_s33", "plc_di_16p_s49"]);
    }

    /// Sheets added by the I/O drawing generator carry the company name and the common drawing number of the project in the title block, and one undo removes them.
    /// I/O図面の生成で追加したシートの表題欄には、プロジェクトの会社名と共通の図番が入る。元に戻す1回で、シートごと消える。
    #[test]
    fn a_generated_sheet_shows_the_company_and_the_common_drawing_number() {
        let mut engine = Engine::new(Project::new("t"));
        engine
            .execute(Command::SetProjectMeta {
                name: None,
                no: None,
                company: Some("サンプル電機".into()),
                drawing_no: Some("SMP-900".into()),
                title: Some("主回路".into()),
            })
            .unwrap();
        let options = PlcSheetOptions { placement: ModulePlacement::ShareOrSplit, ..Default::default() };
        generate(&mut engine, "PLC1", 32, &options);
        let added = &engine.project().sheets[1..];
        assert_eq!(added.len(), 2, "2ページに分かれる");
        for (i, sheet) in added.iter().enumerate() {
            let tb = &sheet.title_block;
            assert_eq!((tb.company.as_str(), tb.drawing_no.as_str()), ("サンプル電機", "SMP-900"));
            assert_eq!(tb.title, format!("PLC I/O PLC1 ({}/2)", i + 1), "表題は生成したシートの内容のまま");
        }
        engine.undo().unwrap();
        assert_eq!(engine.project().sheets.len(), 1);
    }

    /// When every sheet has its own drawing number, a generated sheet leaves the number empty instead of repeating one of them.
    /// シートごとに図番が違うプロジェクトでは、生成したシートの図番は空のままになり、ほかのシートの図番と重複しない。
    #[test]
    fn a_generated_sheet_does_not_repeat_a_sheet_specific_drawing_number() {
        let mut project = Project::new("t");
        project.sheets.push(Sheet::new("2", PaperSize::A3, Orientation::Landscape));
        for (sheet, no) in project.sheets.iter_mut().zip(["SMP-901", "SMP-902"]) {
            sheet.title_block.drawing_no = no.into();
            sheet.title_block.company = "サンプル電機".into();
        }
        let mut engine = Engine::new(project);
        generate(&mut engine, "PLC1", 8, &PlcSheetOptions::default());
        let tb = &engine.project().sheets.last().unwrap().title_block;
        assert_eq!((tb.company.as_str(), tb.drawing_no.as_str()), ("サンプル電機", ""));
    }

    /// The generated module symbol takes over the part number of the module already placed under the same reference, so the parts list keeps it.
    /// 生成したモジュールは、同じ参照記号で配置済みのモジュールの型番を引き継ぐ。部品表の型番が空にならない。
    #[test]
    fn a_generated_module_takes_over_the_part_number_of_the_placed_module() {
        let (project, _) = project_with_module(16);
        let mut engine = Engine::new(project);
        generate(&mut engine, "PLC1", 16, &PlcSheetOptions::default());
        generate(&mut engine, "PLC2", 16, &PlcSheetOptions::default());
        let value = |sheet: &Sheet| {
            sheet.entities.values().find_map(|e| match e {
                Entity::Symbol(s) => Some(s.value.clone()),
                _ => None,
            })
        };
        let sheets = &engine.project().sheets;
        assert_eq!(value(&sheets[1]).as_deref(), Some("FX5-16EX"));
        assert_eq!(value(&sheets[2]).as_deref(), Some(""), "配置済みのモジュールがなければ空のまま");
    }

    /// The heading of a row stays clear of the wire number even when the device is placed close to the bus: always on the first row, and on every row from a 12.5 mm spacing.
    /// 機器を母線の近くに置いても、段の見出しは線番に重ならない。1段目ではいつも、間隔が12.5mm以上のときはどの段でも重ならない。
    #[test]
    fn a_row_heading_stays_clear_of_the_wire_number_near_the_bus() {
        for (spacing, row) in [(10.0, 0), (12.5, 0), (12.5, 2), (15.0, 1)] {
            let mut project = Project::new("t");
            project.plc_assignments =
                (0..3).map(|i| assignment("PLC1", &format!("X{i}"), "コンベヤ起動", "")).collect();
            let mut engine = Engine::new(project);
            let options = PlcSheetOptions { rung_spacing_mm: spacing, ..Default::default() };
            generate(&mut engine, "PLC1", 3, &options);
            let mut sheet = engine.project().sheets.last().unwrap().clone();
            // 母線だけに線番があり、`row`段目の機器までの配線がいちばん長い図面にする
            let y = LADDER_TOP_MM + row as f64 * spacing;
            for e in sheet.entities.values_mut() {
                let Entity::Wire(w) = e else { continue };
                if w.points[0].x == LADDER_BUS_X_MM && w.points[1].x != LADDER_BUS_X_MM {
                    let end = if w.points[0].y == y { 85.0 } else { 75.0 };
                    w.points = vec![w.points[0], Point::new(end, w.points[0].y)];
                }
                w.net = Some("P24".into());
                w.color = "red".into();
                w.sq = 0.75;
            }
            let boxes = crate::tidy::text_boxes(&sheet, &crate::symbol::builtin_symbols());
            let number = boxes.iter().find(|b| b.kind == crate::tidy::TextKind::WireNumber).expect("線番");
            assert!((number.rect.min.x..number.rect.max.x).contains(&62.5), "{:?}", number.rect);
            for b in boxes.iter().filter(|b| b.kind != crate::tidy::TextKind::WireNumber) {
                assert!(!b.rect.overlaps(&number.rect), "間隔{spacing} {row}段目: {} {:?}", b.text, b.rect);
            }
            let label = boxes.iter().find(|b| b.kind == crate::tidy::TextKind::NetLabel).expect("母線の名前");
            for b in boxes.iter().filter(|b| b.kind == crate::tidy::TextKind::Note) {
                assert!(!b.rect.overlaps(&label.rect), "母線の名前と見出し: {}", b.text);
            }
        }
    }

    /// Splitting is refused for a split unit of zero, and a start skip that leaves no rung on a page is refused too; the drawing is not touched.
    /// 分割の単位0や、ページにラングが1つも残らない先頭スキップは断られ、図面は変わらない。
    #[test]
    fn a_zero_split_unit_or_an_oversized_start_skip_is_refused() {
        let mut engine = Engine::new(Project::new("t"));
        let module = spec(4, PlcIoKind::Di, "X", PlcAddressStyle::Mitsubishi);
        for options in [
            PlcSheetOptions { split_unit: 0, ..Default::default() },
            PlcSheetOptions { start_skip: 40, ..Default::default() },
        ] {
            assert!(generate_plc_sheet(&mut engine, "PLC1", &module, &options, EditOrigin::User).is_err());
        }
        assert_eq!(engine.project().sheets.len(), 1);
    }

    /// Only a page generated with the same ladder style and rung spacing can be shared; otherwise the next module starts a new page.
    /// 同居できるのは同じラダー形式・同じラング間隔で生成したページだけで、違えば次のモジュールは新しいページから始まる。
    #[test]
    fn a_page_of_another_style_or_spacing_is_not_shared() {
        let mut engine = Engine::new(Project::new("t"));
        let share = PlcSheetOptions { placement: ModulePlacement::ShareIfFits, ..Default::default() };
        generate(&mut engine, "PLC1", 4, &share);
        let n = engine.project().sheets.len();
        generate(&mut engine, "PLC2", 4, &PlcSheetOptions { rung_spacing_mm: 12.5, ..share.clone() });
        assert_eq!(engine.project().sheets.len(), n + 1, "間隔が違う");
        generate(&mut engine, "PLC3", 4, &PlcSheetOptions { ladder_style: LadderStyle::HorizontalBus, ..share });
        assert_eq!(engine.project().sheets.len(), n + 2, "形式が違う");
    }

    /// A rung spacing that is not a positive multiple of the 2.5 mm grid is refused, so generated pages stay on grid.
    /// 2.5mmグリッドの正の倍数でないラング間隔は断られるので、生成したページは必ずグリッドに乗る。
    #[test]
    fn an_off_grid_rung_spacing_is_refused() {
        let (project, _) = project_with_module(4);
        let mut engine = Engine::new(project);
        let module = spec(4, PlcIoKind::Di, "X", PlcAddressStyle::Mitsubishi);
        for spacing in [0.0, -5.0, 7.0] {
            let options = PlcSheetOptions {
                rung_spacing_mm: spacing,
                ..Default::default()
            };
            assert!(
                generate_plc_sheet(&mut engine, "PLC1", &module, &options, EditOrigin::User)
                    .is_err(),
                "ラング間隔 {spacing} は拒否される"
            );
        }
    }

    /// The I/O report lists every point as address, signal name, target, wire number and comment, with the module reference in front for the whole project.
    /// I/Oレポートは各点をアドレス・信号名・接続先・線番・コメントで並べ、プロジェクト全体版では先頭にモジュールの参照記号が付く。
    #[test]
    fn the_io_report_lists_address_signal_target_wire_number_and_comment() {
        assert_eq!(
            PLC_IO_COLUMNS,
            ["アドレス", "信号名", "接続先", "線番", "コメント"]
        );
        assert_eq!(PLC_IO_PROJECT_COLUMNS[0], "モジュール");
        let mut project = Project::new("t");
        project.plc_assignments = vec![assignment("PLC1", "X0", "起動押釦", "PB1")];
        let rows = plc_io_rows(&project);
        assert_eq!(
            rows,
            vec![vec![
                "PLC1".to_string(),
                "X0".into(),
                "起動押釦".into(),
                String::new(),
                String::new(),
                "PB1".into(),
            ]]
        );
    }

    /// ラダーの横ラング (左バスから点へ伸びる電線) のY座標を上から順に返す。
    fn rung_ys(sheet: &Sheet) -> Vec<f64> {
        let mut ys: Vec<f64> = sheet
            .entities
            .values()
            .filter_map(|e| match e {
                // 縦バス (始点と終点のxが同じ) 以外の電線がラング
                Entity::Wire(w) if w.points[0].x != w.points[w.points.len() - 1].x => {
                    Some(w.points[0].y)
                }
                _ => None,
            })
            .collect();
        ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
        ys
    }

    /// A point wired by a cable core gets the core's other end as its target and the number of the wire the core continues as.
    /// ケーブルの芯でつながる点にも接続先が入り、芯が分かれた配線の線番が入る。
    #[test]
    fn a_point_fed_by_a_cable_core_gets_its_target_and_wire_number() {
        use crate::cable::test_support::{connector, core, insert, pin_end, run_cable, wire};
        let (mut project, plc) = project_with_module(4);
        project.plc_assignments = vec![assignment("PLC1", "X0", "起動押釦", "")];
        let sheet = &mut project.sheets[0];
        insert(sheet, Entity::Symbol(connector(3, "J1", 50.0, 50.0, false)));
        let mut w = wire(&[(57.5, 45.0), (77.5, 45.0)]);
        w.net = Some("101".into());
        let w = insert(sheet, Entity::Wire(w));
        let mut cable = run_cable("W1", 0.2, vec![core("1", "red", CoreEnd::Wire { wire: w }, pin_end(plc, "1"))]);
        if let Entity::Cable(c) = &mut cable {
            c.run = vec![Point::new(80.0, 45.0), Point::new(190.0, 45.0)];
        }
        insert(sheet, cable);
        let points = plc_points(&project, "PLC1");
        assert_eq!((points[0].target.as_str(), points[0].wire_no.as_str()), ("J1:1", "101"));
    }

    /// A module on a layout-comparison copy of a sheet is neither listed again nor read a second time.
    /// 配置比較用の複製シートにあるモジュールは、一覧に重ねて載らず、接続先も二重に読まれない。
    #[test]
    fn a_layout_copy_does_not_double_the_module_or_its_targets() {
        use crate::cable::test_support::{add_layout_copy, connector, core, insert, pin_end, run_cable};
        let (mut project, plc) = project_with_module(4);
        project.plc_assignments = vec![assignment("PLC1", "X0", "起動押釦", "")];
        let sheet = &mut project.sheets[0];
        let j1 = insert(sheet, Entity::Symbol(connector(3, "J1", 50.0, 50.0, false)));
        insert(sheet, run_cable("W1", 0.2, vec![core("1", "red", pin_end(j1, "1"), pin_end(plc, "1"))]));
        add_layout_copy(&mut project, 0);
        // 複製側では接続先の機器の記号を変え、読まれていないことが分かるようにする
        if let Some(Entity::Symbol(s)) = project.sheets[1].entities.get_mut(&j1) {
            s.reference = "J9".into();
        }
        assert_eq!(plc_modules(&project).len(), 1);
        assert_eq!(plc_points(&project, "PLC1")[0].target, "J1:1");
    }

    /// A layout-comparison copy added after the last I/O page does not receive the next module; it still shares the real page.
    /// 最後のI/Oページの後ろに配置比較用の複製シートがあっても、次のモジュールは元のページに同居する。
    #[test]
    fn a_layout_copy_is_not_chosen_as_the_page_to_share() {
        let mut engine = Engine::new(Project::new("plc"));
        let options = PlcSheetOptions { placement: ModulePlacement::ShareIfFits, ..Default::default() };
        generate(&mut engine, "PLC1", 8, &options);
        let mut project = engine.project().clone();
        let page = project.sheets.len() - 1;
        crate::cable::test_support::add_layout_copy(&mut project, page);
        let mut engine = Engine::new(project);
        generate(&mut engine, "PLC2", 8, &options);
        assert_eq!(engine.project().sheets.len(), page + 2, "ページは増えない");
        assert_eq!(module_symbols(&engine.project().sheets[page], "PLC2"), ["plc_di_8p"]);
    }

    /// A CSV saved by Excel with a byte-order mark at the start is read the same as one without it.
    /// 先頭にBOMが付くExcelのCSVも、BOMが無いCSVと同じように読み込まれる。
    #[test]
    fn a_csv_starting_with_a_byte_order_mark_is_read_like_any_other() {
        let plain = format!("{}\nX0,起動押釦,常時開\n", PLC_ASSIGNMENT_COLUMNS.join(","));
        let read = |text: &str| -> Vec<(String, String, String)> {
            parse_assignments_csv(text, "PLC1")
                .expect("読み込み")
                .into_iter()
                .map(|a| (a.address, a.signal_name, a.comment))
                .collect()
        };
        assert_eq!(read(&format!("\u{feff}{plain}")), read(&plain));
    }

    /// A point wired to a cable core's breakout wire gets the part at the other end of the cable as its target.
    /// ケーブルの芯から分かれた配線が着く点には、ケーブルの反対側の機器が接続先として入る。
    #[test]
    fn a_point_on_a_breakout_wire_gets_the_other_end_of_the_cable() {
        use crate::cable::test_support::{connector, core, insert, pin_end, run_cable, wire};
        let (mut project, plc) = project_with_module(4);
        project.plc_assignments = vec![assignment("PLC1", "X0", "起動押釦", "")];
        let sheet = &mut project.sheets[0];
        let Some(Entity::Symbol(inst)) = sheet.entities.get(&plc) else { panic!("モジュール") };
        let def = resolve_symbol(&inst.symbol_id).unwrap();
        let at = pin_positions(inst, &def).into_iter().find(|(no, _)| no == "1").unwrap().1;
        let j1 = insert(sheet, Entity::Symbol(connector(3, "J1", 50.0, 50.0, false)));
        let w = insert(sheet, Entity::Wire(wire(&[(at.x - 20.0, at.y), (at.x, at.y)])));
        let mut cable = run_cable("W1", 0.2, vec![core("1", "red", pin_end(j1, "1"), CoreEnd::Wire { wire: w })]);
        if let Entity::Cable(c) = &mut cable {
            c.run = vec![Point::new(57.5, 45.0), Point::new(at.x - 22.0, at.y)];
        }
        insert(sheet, cable);
        assert_eq!(plc_points(&project, "PLC1")[0].target, "J1:1");
    }

    /// PLC1の割付表を書き出して読み直した値。
    fn csv_values(project: &Project) -> Vec<(String, String, String)> {
        parse_assignments_csv(&assignments_csv(project, "PLC1"), "PLC1")
            .expect("読める")
            .into_iter()
            .map(|a| (a.address, a.signal_name, a.comment))
            .collect()
    }

    /// Values with signs, commas, quotation marks and Japanese come back unchanged after writing the table to CSV and reading it again.
    /// 記号・カンマ・引用符・日本語を含む値は、CSVに書き出して読み直しても変わらない。
    #[test]
    fn special_characters_survive_the_csv_round_trip() {
        let mut project = Project::new("t");
        project.plc_assignments = vec![
            assignment("PLC1", "X0", "+24V", "=A1"),
            assignment("PLC1", "X1", "a,b", "\"非常\"停止"),
            assignment("PLC1", "", "", ""),
        ];
        assert_eq!(
            csv_values(&project),
            vec![
                ("X0".into(), "+24V".into(), "=A1".into()),
                ("X1".into(), "a,b".into(), "\"非常\"停止".into()),
                (String::new(), String::new(), String::new()),
            ]
        );
    }

    /// A comment with a line break is still one row after writing it to CSV and reading it again.
    /// 改行を含むコメントは、CSVに書き出して読み直しても1行のまま変わらない。
    #[test]
    fn a_line_break_inside_a_cell_survives_the_csv_round_trip() {
        let mut project = Project::new("t");
        project.plc_assignments = vec![
            assignment("PLC1", "X0", "起動", "1行目\n2行目"),
            assignment("PLC1", "X1", "停止", ""),
        ];
        assert_eq!(
            csv_values(&project),
            vec![
                ("X0".into(), "起動".into(), "1行目\n2行目".into()),
                ("X1".into(), "停止".into(), String::new()),
            ]
        );
    }

    /// A CSV with a quotation mark that is never closed is refused with the line where it opened.
    /// 引用符が閉じられていないCSVは、引用符が始まった行を示して拒否する。
    #[test]
    fn an_unclosed_quote_is_refused() {
        let error = parse_assignments_csv("X0,a,b\nX1,c,\"d\nX2,e,f\n", "PLC1").unwrap_err();
        assert!(error.to_string().contains("2行目: 引用符が閉じられていません"), "{error}");
    }

    /// 別のシートを足して、そこへモジュールのシンボルを1つ置く。
    fn add_module_on_new_sheet(project: &mut Project, symbol_id: &str, reference: &str) {
        let mut sheet = Sheet::new("2枚目", PaperSize::A3, Orientation::Landscape);
        let (source, id) = project_with_module(16);
        let Some(Entity::Symbol(mut inst)) = source.sheets[0].entities.get(&id).cloned() else {
            panic!("モジュール")
        };
        inst.id = Uuid::new_v4();
        inst.symbol_id = symbol_id.into();
        inst.reference = reference.into();
        inst.value = String::new();
        sheet.entities.insert(inst.id, Entity::Symbol(inst));
        project.sheets.push(sheet);
    }

    /// Two separate modules with the same reference on different sheets are both listed and marked as duplicates.
    /// 別々のシートの2つのモジュールが同じ参照記号なら、両方を一覧に載せて重複の印を付ける。
    #[test]
    fn two_modules_with_one_reference_are_marked_as_duplicates() {
        let (mut project, _) = project_with_module(16);
        add_module_on_new_sheet(&mut project, "plc_di_16p", "PLC1");
        let modules = plc_modules(&project);
        assert_eq!(modules.len(), 2);
        assert!(modules.iter().all(|m| m.duplicate), "{modules:?}");
        assert_eq!(duplicate_module_refs(&project), ["PLC1"]);
    }

    /// An input module and an output module sharing one reference are duplicates even when their point numbers differ.
    /// 入力モジュールと出力モジュールが同じ参照記号なら、点番号が重ならなくても重複にする。
    #[test]
    fn an_input_and_an_output_module_with_one_reference_are_duplicates() {
        let (mut project, _) = project_with_module(8);
        add_module_on_new_sheet(&mut project, "plc_do_8p_s9", "PLC1");
        assert_eq!(duplicate_module_refs(&project), ["PLC1"]);
    }

    /// Pieces of one module that cover different points are not duplicates.
    /// 1つのモジュールを点の範囲ごとに分けて置いた場合は重複にしない。
    #[test]
    fn pieces_of_one_module_are_not_duplicates() {
        let (mut project, _) = project_with_module(8);
        add_module_on_new_sheet(&mut project, "plc_di_8p_s9", "PLC1");
        assert!(duplicate_module_refs(&project).is_empty());
    }

    /// The module on a generated I/O page is the same module as the one already placed, not a duplicate.
    /// 生成したI/Oページのモジュールは、配置済みのモジュールと同じものなので重複にしない。
    #[test]
    fn a_generated_page_is_not_a_duplicate_of_the_placed_module() {
        let (project, _) = project_with_module(16);
        let mut engine = Engine::new(project);
        generate(&mut engine, "PLC1", 16, &PlcSheetOptions::default());
        assert!(duplicate_module_refs(engine.project()).is_empty());
        assert!(plc_modules(engine.project()).iter().all(|m| !m.duplicate));
    }

    /// The I/O report marks the module name of every row whose reference is used by two modules.
    /// 2つのモジュールが同じ参照記号を使っていると、I/Oレポートのモジュール欄に重複と表示する。
    #[test]
    fn the_io_report_marks_a_duplicated_module_reference() {
        let (mut project, _) = project_with_module(16);
        add_module_on_new_sheet(&mut project, "plc_di_16p", "PLC1");
        project.plc_assignments = vec![assignment("PLC1", "X0", "起動押釦", "")];
        assert_eq!(plc_io_rows(&project)[0][0], "PLC1 (重複)");
    }

    /// The mark of a duplicated module reference is written in the language of the report.
    /// 重複の表示は、帳票の言語で書く。
    #[test]
    fn the_duplicate_mark_follows_the_language() {
        let (mut project, _) = project_with_module(16);
        add_module_on_new_sheet(&mut project, "plc_di_16p", "PLC1");
        project.plc_assignments = vec![assignment("PLC1", "X0", "Start", "")];
        assert_eq!(plc_io_rows(&project.shown_in(Lang::En))[0][0], "PLC1 (duplicate)");
    }

    /// 16点のモジュールを11ラングのページ2枚に分けて生成し、その前に空のシートを1枚挟んだ図面。
    fn split_module_after_a_blank_sheet() -> Engine {
        let mut project = Project::new("t");
        project.sheets.push(Sheet::new("空き", PaperSize::A3, Orientation::Landscape));
        let mut engine = Engine::new(project);
        let options = PlcSheetOptions {
            placement: ModulePlacement::ShareOrSplit,
            rung_spacing_mm: 20.0,
            ..Default::default()
        };
        generate(&mut engine, "PLC1", 16, &options);
        assert_eq!(engine.project().sheets.len(), 4);
        engine
    }

    /// 全シートの「続き」の文字を、シート順に集める。
    fn continuation_texts(engine: &Engine) -> Vec<String> {
        engine
            .project()
            .sheets
            .iter()
            .flat_map(|s| s.entities.values())
            .filter_map(|e| match e {
                Entity::Text(t) if t.text.contains('/') && !t.text.contains("I:") => Some(t.text.clone()),
                _ => None,
            })
            .collect()
    }

    /// Moving a generated page updates the sheet numbers written in the continuation notes of a split module.
    /// 生成したページを並べ替えると、分割したモジュールの「続き」に書かれたシート番号も新しくなる。
    #[test]
    fn moving_a_sheet_updates_the_continuation_numbers() {
        let mut engine = split_module_after_a_blank_sheet();
        assert_eq!(continuation_texts(&engine), ["続き → /4", "← /3 から"]);
        let first_piece = engine.project().sheets[2].id;
        engine
            .execute(Command::MoveSheet { sheet_id: first_piece, index: 0 })
            .unwrap();
        assert_eq!(continuation_texts(&engine), ["続き → /4", "← /1 から"]);
    }

    /// Removing a sheet in front of the generated pages updates the continuation numbers, and undo puts the old numbers back.
    /// 生成したページより前のシートを削除すると「続き」の番号が詰まり、元に戻すと番号も戻る。
    #[test]
    fn removing_a_sheet_updates_the_continuation_numbers_and_undo_restores_them() {
        let mut engine = split_module_after_a_blank_sheet();
        let blank = engine.project().sheets[1].id;
        engine.execute(Command::RemoveSheet { sheet_id: blank }).unwrap();
        assert_eq!(continuation_texts(&engine), ["続き → /3", "← /2 から"]);
        engine.undo().unwrap();
        assert_eq!(continuation_texts(&engine), ["続き → /4", "← /3 から"]);
        engine.redo().unwrap();
        assert_eq!(continuation_texts(&engine), ["続き → /3", "← /2 から"]);
    }

    /// A continuation note that the user rewrote is left as it is when sheets move.
    /// 利用者が書き換えた「続き」の文字は、シートを移動してもそのまま残る。
    #[test]
    fn a_rewritten_continuation_note_is_not_touched() {
        let mut engine = split_module_after_a_blank_sheet();
        let sheet_id = engine.project().sheets[2].id;
        let mut note = engine.project().sheets[2]
            .entities
            .values()
            .find(|e| matches!(e, Entity::Text(t) if t.text.starts_with("続き")))
            .cloned()
            .unwrap();
        if let Entity::Text(t) = &mut note {
            t.text = "次ページ/参照".into();
        }
        engine
            .execute(Command::UpdateEntity { sheet_id, entity: note })
            .unwrap();
        let blank = engine.project().sheets[1].id;
        engine.execute(Command::RemoveSheet { sheet_id: blank }).unwrap();
        assert_eq!(continuation_texts(&engine), ["次ページ/参照", "← /2 から"]);
    }

    /// 編集を1つ実行し、元に戻す・やり直すを2往復して、毎回「続き」の番号が合うことを確認する。
    fn assert_notes_follow(engine: &mut Engine, cmd: Command, before: &[&str], after: &[&str]) {
        assert_eq!(continuation_texts(engine), before);
        engine.execute(cmd).unwrap();
        assert_eq!(continuation_texts(engine), after);
        for _ in 0..2 {
            engine.undo().expect("元に戻せる").expect("履歴がある");
            assert_eq!(continuation_texts(engine), before);
            engine.redo().expect("やり直せる").expect("履歴がある");
            assert_eq!(continuation_texts(engine), after);
        }
    }

    /// Undoing and redoing a sheet move keeps the continuation numbers equal to the current sheet order every time.
    /// シートの移動を元に戻しても、やり直しても、「続き」の番号は毎回いまのシートの並びと合う。
    #[test]
    fn undo_and_redo_of_a_sheet_move_keep_the_continuation_numbers_right() {
        let mut engine = split_module_after_a_blank_sheet();
        let sheet_id = engine.project().sheets[2].id;
        assert_notes_follow(
            &mut engine,
            Command::MoveSheet { sheet_id, index: 0 },
            &["続き → /4", "← /3 から"],
            &["続き → /4", "← /1 から"],
        );
    }

    /// Undoing and redoing a sheet removal keeps the continuation numbers equal to the current sheet order every time.
    /// シートの削除を元に戻しても、やり直しても、「続き」の番号は毎回いまのシートの並びと合う。
    #[test]
    fn undo_and_redo_of_a_sheet_removal_keep_the_continuation_numbers_right() {
        let mut engine = split_module_after_a_blank_sheet();
        let sheet_id = engine.project().sheets[1].id;
        assert_notes_follow(
            &mut engine,
            Command::RemoveSheet { sheet_id },
            &["続き → /4", "← /3 から"],
            &["続き → /3", "← /2 から"],
        );
    }

    /// A copy of a split page continues to the same next page as the original, and undo and redo of the copy keep every number right.
    /// 分割したページを複製すると、複製の「続き」も元のページと同じ次のページを指す。複製を元に戻しても、やり直しても番号は合う。
    #[test]
    fn a_copied_page_continues_to_the_same_next_page_as_the_original() {
        let mut engine = split_module_after_a_blank_sheet();
        let sheet_id = engine.project().sheets[2].id;
        assert_notes_follow(
            &mut engine,
            Command::DuplicateSheet { sheet_id, name: None },
            &["続き → /4", "← /3 から"],
            &["続き → /5", "続き → /5", "← /3 から"],
        );
    }

    /// The note on a copied page keeps following its next page when sheets are removed later.
    /// 複製したページの「続き」の番号も、あとでシートを削除すると新しい番号になる。
    #[test]
    fn the_note_on_a_copied_page_follows_later_sheet_changes() {
        let mut engine = split_module_after_a_blank_sheet();
        let sheet_id = engine.project().sheets[2].id;
        engine.execute(Command::DuplicateSheet { sheet_id, name: None }).unwrap();
        for _ in 0..2 {
            let sheet_id = engine.project().sheets[0].id;
            engine.execute(Command::RemoveSheet { sheet_id }).unwrap();
        }
        assert_eq!(continuation_texts(&engine), ["続き → /3", "続き → /3", "← /1 から"]);
    }

    /// A sheet put back at a different position gets the numbers of its new position, and undo and redo still work.
    /// 削除したシートを別の位置に戻すと、「続き」は新しい位置の番号になる。元に戻す操作と、やり直しもできる。
    #[test]
    fn a_sheet_restored_at_another_position_gets_the_current_numbers() {
        let mut engine = split_module_after_a_blank_sheet();
        let sheet = engine.project().sheets[2].clone();
        let blank = engine.project().sheets[1].id;
        engine.execute(Command::RemoveSheet { sheet_id: sheet.id }).unwrap();
        engine.execute(Command::RemoveSheet { sheet_id: blank }).unwrap();
        engine.execute(Command::RestoreSheet { index: 0, sheet: Box::new(sheet) }).unwrap();
        for _ in 0..3 {
            assert_eq!(continuation_texts(&engine), ["続き → /3", "← /1 から"]);
            engine.undo().expect("元に戻せる").expect("履歴がある");
            assert_eq!(engine.project().sheets.len(), 2);
            engine.redo().expect("やり直せる").expect("履歴がある");
        }
        for _ in 0..3 {
            engine.undo().expect("元に戻せる").expect("履歴がある");
        }
        assert_eq!(continuation_texts(&engine), ["続き → /4", "← /3 から"]);
    }

    /// After a split page and a blank sheet are removed, reverting only the page removal can itself be undone, and the older edits can be undone too.
    /// 分割したページと空のシートを削除し、ページの削除だけを巻き戻したあとでも、その巻き戻しと以前の編集を順に元に戻せる。
    #[test]
    fn reverting_the_removal_of_a_split_page_can_be_undone() {
        let mut engine = split_module_after_a_blank_sheet();
        let (blank, page) = (engine.project().sheets[1].id, engine.project().sheets[2].id);
        let depth = engine.undo_depth();
        engine.execute_as(Command::RemoveSheet { sheet_id: page }, EditOrigin::Agent).unwrap();
        engine.execute(Command::RemoveSheet { sheet_id: blank }).unwrap();
        engine
            .revert_range(depth, depth + 2, EditOrigin::Agent)
            .unwrap()
            .expect("巻き戻す編集がある");
        assert_eq!(continuation_texts(&engine), ["← /3 から", "続き → /2"]);
        for _ in 0..3 {
            engine.undo().expect("元に戻せる").expect("履歴がある");
        }
        assert_eq!(engine.undo_depth(), depth);
        assert_eq!(continuation_texts(&engine), ["続き → /4", "← /3 から"]);
    }

    /// Reverting a sheet move keeps a continuation note that the user rewrote afterwards.
    /// シートの移動だけを巻き戻しても、そのあとに利用者が書き換えた「続き」の文字は残る。
    #[test]
    fn reverting_a_sheet_move_keeps_a_note_the_user_rewrote() {
        let mut engine = split_module_after_a_blank_sheet();
        let (blank, page) = (engine.project().sheets[1].id, engine.project().sheets[2].id);
        let depth = engine.undo_depth();
        engine
            .execute_as(Command::MoveSheet { sheet_id: blank, index: 3 }, EditOrigin::Agent)
            .unwrap();
        rewrite_next_note(&mut engine, page, "次ページ/参照");
        engine
            .revert_range(depth, depth + 2, EditOrigin::Agent)
            .unwrap()
            .expect("巻き戻す編集がある");
        assert_eq!(continuation_texts(&engine), ["次ページ/参照", "← /3 から"]);
    }

    /// Repeating undo and redo sends the same number of changes to the screen every time.
    /// 元に戻す操作とやり直しを繰り返しても、画面へ送る変更の数は増えない。
    #[test]
    fn repeated_undo_and_redo_do_not_grow_the_changes() {
        let mut engine = split_module_after_a_blank_sheet();
        let blank = engine.project().sheets[1].id;
        let first = engine.execute(Command::RemoveSheet { sheet_id: blank }).unwrap().ops.len();
        assert_eq!(first, 3, "シートの削除と、2つの「続き」の書き直し");
        for _ in 0..5 {
            assert_eq!(engine.undo().unwrap().unwrap().ops.len(), first);
            assert_eq!(engine.redo().unwrap().unwrap().ops.len(), first);
        }
    }

    /// Moving a sheet behind the split pages changes no continuation number, so only the move itself is sent to the screen.
    /// 「続き」の番号が変わらないシートの移動では、画面へ送る変更は移動の1件だけになる。
    #[test]
    fn a_move_that_changes_no_number_rewrites_no_note() {
        let mut engine = split_module_after_a_blank_sheet();
        let blank = engine.project().sheets[1].id;
        let patch = engine.execute(Command::MoveSheet { sheet_id: blank, index: 0 }).unwrap();
        assert!(matches!(patch.ops.as_slice(), [PatchOp::SheetMoved { .. }]), "{:?}", patch.ops);
    }

    /// A continuation note pasted onto another sheet through a macro keeps its text when sheet numbers change, and the original still follows.
    /// マクロで別のシートに貼り付けた「続き」の文字は、シート番号が変わってもそのまま残る。元のページの番号は更新される。
    #[test]
    fn a_continuation_note_pasted_by_a_macro_is_left_alone() {
        let mut engine = split_module_after_a_blank_sheet();
        let page = &engine.project().sheets[2];
        let ids: Vec<EntityId> = page.entities.keys().copied().collect();
        let meta = crate::macros::MacroMeta { name: "page".into(), ..Default::default() };
        let m = crate::macros::save_macro(engine.project(), page.id, &ids, &meta).unwrap();
        let (first, blank) = (engine.project().sheets[0].id, engine.project().sheets[1].id);
        let at = Point::new(0.0, 0.0);
        crate::macros::insert_macro(&mut engine, &m, None, None, first, at, 0, EditOrigin::User).unwrap();
        engine.execute(Command::RemoveSheet { sheet_id: blank }).unwrap();
        assert_eq!(continuation_texts(&engine), ["続き → /4", "続き → /3", "← /2 から"]);
    }

    /// 指定したシートの「続き → /N」の文字を、利用者の編集として書き換える。
    fn rewrite_next_note(engine: &mut Engine, sheet_id: SheetId, body: &str) {
        let mut note = engine
            .project()
            .sheet(sheet_id)
            .unwrap()
            .entities
            .values()
            .find(|e| matches!(e, Entity::Text(t) if t.text.starts_with("続き")))
            .cloned()
            .unwrap();
        if let Entity::Text(t) = &mut note {
            t.text = body.into();
        }
        engine.execute(Command::UpdateEntity { sheet_id, entity: note }).unwrap();
    }

    /// A long CSV with a stray quotation mark near the top is refused with the line of that mark, without a long wait.
    /// 先頭付近に閉じていない引用符がある長いCSVも、待たされることなく、その行を示して拒否される。
    #[test]
    fn a_long_csv_with_a_stray_quote_is_refused() {
        let mut csv = String::from("X0,a,b\nX1,\"c,d\n");
        for i in 2..20_000 {
            csv.push_str(&format!("X{i},信号,コメント\n"));
        }
        let error = parse_assignments_csv(&csv, "PLC1").unwrap_err();
        assert!(error.to_string().contains("2行目: 引用符が閉じられていません"), "{error}");
    }

    /// Escaped quotation marks next to a line break inside a cell do not end the cell.
    /// セルの中の改行の前後に二重の引用符があっても、セルはそこで終わらない。
    #[test]
    fn escaped_quotes_around_a_line_break_stay_inside_the_cell() {
        let rows = parse_assignments_csv("X0,a,\"\"\"b\"\"\r\n\"\"c,d\"\r\nX1,e,f\r\n", "PLC1").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].comment, "\"b\"\r\n\"c,d");
        assert_eq!(rows[1].address, "X1");
    }

    /// A PLC point placed directly on a device's pin lists that pin as its target, although there is no wire and so no wire number.
    /// 機器の端子に直接重ねたPLCの点は、配線が無くてもその端子が接続先になる。線番は空欄のまま。
    #[test]
    fn a_point_stacked_on_a_device_pin_gets_that_pin_as_its_target() {
        let (mut project, id) = project_with_module(4);
        project.plc_assignments = vec![assignment("PLC1", "X0", "", ""), assignment("PLC1", "X1", "", "")];
        let Entity::Symbol(module) = project.sheets[0].entities[&id].clone() else { panic!() };
        let def = resolve_symbol(&module.symbol_id).unwrap();
        let pin1 = pin_positions(&module, &def).into_iter().find(|(no, _)| no == "1").unwrap().1;
        let r1 = SymbolInstance {
            id: Uuid::new_v4(),
            symbol_id: "resistor".into(),
            at: Point::new(pin1.x - 7.5, pin1.y),
            reference: "R1".into(),
            value: String::new(),
            ..module
        };
        project.sheets[0].entities.insert(r1.id, Entity::Symbol(r1));
        let points = plc_points(&project, "PLC1");
        assert_eq!((points[0].target.as_str(), points[0].wire_no.as_str()), ("R1:2", ""));
        assert_eq!(points[1].target, "");
    }
}
