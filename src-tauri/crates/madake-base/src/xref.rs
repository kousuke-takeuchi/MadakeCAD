//! シート間クロスリファレンス (IEC 61082-1)。
//!
//! 複数シートの図面では、同じネットラベル名を別のシートにも置くことで回路が続く。
//! このモジュールはその「続き先」を図面上の住所「/シート.ゾーン」(例 `/2.B3`) として
//! 求め、ラベルの脇に描くための位置も決める。
//!
//! - 統合キー = **ネットラベル名**。同名ラベルは所属シートを問わず1つのネットになる
//! - 相手先 = 同名ラベルの**他シート**での所在。自シート内の所在は相手ではないので除外する
//! - ゾーン = [`Sheet::zone_cols`]/[`Sheet::zone_rows`] の分割をラベル座標に当てたもの
//!   (行=英字を上から、列=数字を左から)

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::conn::pin_ref;
use crate::natural::natural_cmp;
use crate::geometry::Point;
use crate::model::{Entity, EntityId, NetLabel, Project, Sheet, SheetId, XrefStyle};
use crate::netlist::{extract_netlist, on_wire, Net};
use crate::symbol::SymbolDef;

/// XRefテキストの文字高さ (mm)。ネットラベル本文より一回り小さい。
pub const XREF_FONT: f64 = 2.0;
/// ネットラベル本文の文字高さ (mm)。svg.rsのネットラベル描画と一致させること。
pub const NET_LABEL_FONT: f64 = 2.5;
/// ネットラベル本文とXRefテキストの間隔 (mm)。
pub const XREF_GAP: f64 = 1.0;
/// ネットラベル本文のベースラインを座標から持ち上げる量 (mm)。svg.rsと一致させること。
pub const NET_LABEL_RISE: f64 = 1.0;
/// 文字幅の見積り係数 (文字高さに対する1文字の平均幅)。等幅でない書体の概算。
const CHAR_WIDTH_RATIO: f64 = 0.6;
/// 複数の相手先を1行に並べるときの区切り。
pub const XREF_SEPARATOR: &str = " ";

/// ネットラベルが置かれている場所 (どのシートのどのゾーンか)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct NetSite {
    pub sheet_id: SheetId,
    /// 1始まりのシート表示順 (`Project::sheets` の並び)。
    pub sheet_no: usize,
    pub sheet_name: String,
    /// ゾーンアドレス (例 "B3")。行=英字、列=数字。
    pub zone: String,
    /// この所在を作っているネットラベルのentity id。
    pub label_id: EntityId,
    /// ネットラベル名。
    pub name: String,
}

impl NetSite {
    /// 図面上の住所表記 (IEC 61082-1)。「/シート.ゾーン」= 例 `/2.B3`。
    pub fn address(&self) -> String {
        format!("/{}.{}", self.sheet_no, self.zone)
    }
}

/// プロジェクト全体で見た1ネット。同名ネットラベルでシートを跨いで統合されている。
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct ProjectNet {
    /// 表示名。ラベル名 (辞書順最小) > 線番 > シート単位ネットの自動名。
    pub name: String,
    /// このネットに付いている全ラベル名 (2つ以上なら異電位の直結を疑う)。
    pub label_names: Vec<String>,
    /// このネットが現れるシート・ゾーンの一覧 (シート順→ゾーン順)。
    pub sites: Vec<NetSite>,
    /// 統合元のシート単位ネット。
    pub members: Vec<NetMember>,
}

/// 統合元となったシート1枚分のネット。
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct NetMember {
    pub sheet_id: SheetId,
    pub sheet_no: usize,
    pub net: Net,
    /// このシート内でネットに載っているネットラベルのentity id (ネット名を持つシンボルのidも含む)。
    pub label_ids: Vec<EntityId>,
}

/// プロジェクト全体のネットリスト。
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct ProjectNetlist {
    pub nets: Vec<ProjectNet>,
}

/// 用紙座標のゾーンアドレス (例 "B3")。行=英字を上から、列=数字を左から数える。
/// 図枠の外の点は最も近いゾーンに丸める。
pub fn zone_at(sheet: &Sheet, p: Point) -> String {
    let (pw, ph) = sheet.paper_mm();
    let m = crate::svg::FRAME_MARGIN;
    // ゾーンは図枠の住所なので、盤レイアウトの尺度では用紙上の位置で数える
    let p = sheet.to_paper(p);
    let cols = sheet.zone_cols.max(1) as f64;
    let rows = sheet.zone_rows.max(1) as f64;
    let zw = (pw - 2.0 * m) / cols;
    let zh = (ph - 2.0 * m) / rows;
    let col = (((p.x - m) / zw).floor() as i64).clamp(0, cols as i64 - 1);
    let row = (((p.y - m) / zh).floor() as i64).clamp(0, rows as i64 - 1);
    let letter = char::from(b'A' + (row % 26) as u8);
    format!("{letter}{}", col + 1)
}

/// ゾーンアドレスを並べ替える鍵 (行の英字, 列の数)。文字列のまま比べると "A10" が "A2" より前になる。
pub(crate) fn zone_key(zone: &str) -> (Option<char>, u32) {
    let mut chars = zone.chars();
    let row = chars.next();
    (row, chars.as_str().parse().unwrap_or(0))
}

/// 所在の並び: シート→ゾーン→上から下→左から右→id。引数は (シート番号, ゾーン, id)。
/// entity idは乱数なので、位置より先に使うとファイルごとに順が変わる。
fn site_order(a: (usize, &str, EntityId), b: (usize, &str, EntityId), placed: &BTreeMap<EntityId, Point>) -> std::cmp::Ordering {
    let (pa, pb) = (placed[&a.2], placed[&b.2]);
    a.0.cmp(&b.0)
        .then_with(|| zone_key(a.1).cmp(&zone_key(b.1)))
        .then_with(|| pa.y.total_cmp(&pb.y))
        .then_with(|| pa.x.total_cmp(&pb.x))
        .then_with(|| a.2.cmp(&b.2))
}

/// 実シートの全ネットラベルの位置。
fn label_points(project: &Project) -> BTreeMap<EntityId, Point> {
    project
        .real_sheets()
        .flat_map(|s| s.entities.values())
        .filter_map(|e| if let Entity::NetLabel(l) = e { Some((l.id, l.at)) } else { None })
        .collect()
}

/// プロジェクト内の全ネットラベルの所在を、ラベル名ごとにまとめて返す。
/// 並びはシート順→ゾーン順→位置 (上から下、左から右) →ラベルid順で決定的。配置比較用の複製シートは数えない。
pub fn label_sites(project: &Project) -> BTreeMap<String, Vec<NetSite>> {
    let mut out: BTreeMap<String, Vec<NetSite>> = BTreeMap::new();
    let placed = label_points(project);
    for (sheet_no, sheet) in project.real_sheets_numbered() {
        for entity in sheet.entities.values() {
            let Entity::NetLabel(l) = entity else { continue };
            let name = l.name.trim();
            if name.is_empty() {
                continue;
            }
            out.entry(name.to_string()).or_default().push(NetSite {
                sheet_id: sheet.id,
                sheet_no,
                sheet_name: sheet.name.clone(),
                zone: zone_at(sheet, l.at),
                label_id: l.id,
                name: name.to_string(),
            });
        }
    }
    for sites in out.values_mut() {
        sites.sort_by(|a, b| {
            site_order((a.sheet_no, &a.zone, a.label_id), (b.sheet_no, &b.zone, b.label_id), &placed)
        });
    }
    out
}

/// あるネットラベルの相手先 (同名ラベルが置かれている**他シート**の所在)。
/// 自分のシート内の所在は相手ではないので除外する。相手が無ければ空。
pub fn xref_sites(project: &Project, sheet_id: SheetId, label_name: &str) -> Vec<NetSite> {
    let name = label_name.trim();
    if name.is_empty() {
        return Vec::new();
    }
    let home = home_sheet_of(project, sheet_id);
    label_sites(project)
        .remove(name)
        .unwrap_or_default()
        .into_iter()
        .filter(|s| s.sheet_id != home)
        .collect()
}

/// 相手先の住所一覧 (例 ["/2.B3", "/3.A1"])。同じ住所は1つにまとめる。
pub fn xref_addresses(project: &Project, sheet_id: SheetId, label_name: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    xref_sites(project, sheet_id, label_name)
        .into_iter()
        .map(|s| s.address())
        .filter(|a| seen.insert(a.clone()))
        .collect()
}

/// ラベル脇に描くXRefテキスト (例 "/2.B3 /3.A1")。相手がいなければNone(=何も描かない)。
pub fn xref_text(project: &Project, sheet_id: SheetId, label_name: &str) -> Option<String> {
    let addresses = xref_addresses(project, sheet_id, label_name);
    if addresses.is_empty() {
        None
    } else {
        Some(addresses.join(XREF_SEPARATOR))
    }
}

/// シート1枚分のXRefテキスト表 (ネットラベルのentity id → 表示テキスト)。
/// 相手のいないラベルは含まれない。SVG・キャンバスの描画はこれを引く。
///
/// タグ付きラベル ([`crate::net_tag`]) は、`attrs["tag_dest"]` に文字があればそれ (自動より優先)、
/// 無くてシートの書き方が [`XrefStyle::SheetName`] なら行き先のシート名 ([`tag_dest_names`])、
/// それ以外はゾーン住所。タグ無しのラベルは書き方によらずゾーン住所。
/// シートの書き方がシート名のとき、タグ付きの文字は旗の中に、それ以外は旗やラベルの脇に描かれる。
pub fn sheet_xrefs(project: &Project, sheet_id: SheetId) -> BTreeMap<EntityId, String> {
    let Some(sheet) = project.sheet(sheet_id) else {
        return BTreeMap::new();
    };
    let sites = label_sites(project);
    let home = home_sheet_of(project, sheet_id);
    let mut out = BTreeMap::new();
    for entity in sheet.entities.values() {
        let Entity::NetLabel(l) = entity else { continue };
        let name = l.name.trim();
        if name.is_empty() {
            continue;
        }
        let tagged = crate::net_tag::tag_dir(l).is_some();
        if tagged {
            if let Some(own) = crate::net_tag::tag_dest(l) {
                out.insert(l.id, own.to_string());
                continue;
            }
        }
        if sheet.xref_style == XrefStyle::None {
            continue;
        }
        if tagged {
            if sheet.xref_style == XrefStyle::SheetName {
                if let Some(names) = dest_names_from(&sites, home, name) {
                    out.insert(l.id, names);
                }
                continue;
            }
        }
        let mut seen = BTreeSet::new();
        let addresses: Vec<String> = sites
            .get(name)
            .map(|v| v.as_slice())
            .unwrap_or_default()
            .iter()
            .filter(|s| s.sheet_id != home)
            .map(|s| s.address())
            .filter(|a| seen.insert(a.clone()))
            .collect();
        if !addresses.is_empty() {
            out.insert(l.id, addresses.join(XREF_SEPARATOR));
        }
    }
    out
}

/// 行き先のシート名を並べる区切り。
pub const DEST_SEPARATOR: &str = "・";
/// 行き先のシートが3枚以上のとき、先頭2枚のあとに付ける文字。
pub const DEST_MORE: &str = "他";

/// ラベル名 `label_name` と同名のラベルを持つ**他のシート**の名前を、シート順に並べた行き先の文字。
/// 同じシートは1回だけ数える。3枚以上なら先頭2枚のあとに「他」。シート名が空ならシート番号を使う。
/// 相手が無ければ `None` (旗の中には名前だけを書く)。
pub fn tag_dest_names(project: &Project, sheet_id: SheetId, label_name: &str) -> Option<String> {
    let name = label_name.trim();
    if name.is_empty() {
        return None;
    }
    dest_names_from(&label_sites(project), home_sheet_of(project, sheet_id), name)
}

/// ラベル名の所在 (`sites`) のうち、`sheet_id` 以外のシートの名前を、シート順に1回ずつ。シート名が空ならシート番号。
fn dest_sheet_names_from(sites: &BTreeMap<String, Vec<NetSite>>, sheet_id: SheetId, name: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let Some(list) = sites.get(name) else { return Vec::new() };
    list.iter()
        .filter(|s| s.sheet_id != sheet_id && seen.insert(s.sheet_id))
        .map(|s| if s.sheet_name.trim().is_empty() { s.sheet_no.to_string() } else { s.sheet_name.trim().to_string() })
        .collect()
}

/// ラベル名 `label_name` と同名のラベルを持つ**他のシート**の名前 ([`tag_dest_names`] がつなぐ前の一覧)。
pub fn dest_sheet_names(project: &Project, sheet_id: SheetId, label_name: &str) -> Vec<String> {
    let name = label_name.trim();
    if name.is_empty() {
        return Vec::new();
    }
    dest_sheet_names_from(&label_sites(project), home_sheet_of(project, sheet_id), name)
}

/// 行き先の名前の一覧を、旗に書くとおり (2枚までと、3枚以上なら「他」) につなぐ。空なら `None`。
pub fn join_dest_names(names: &[String]) -> Option<String> {
    match names {
        [] => None,
        [a] => Some(a.clone()),
        [a, b] => Some(format!("{a}{DEST_SEPARATOR}{b}")),
        [a, b, ..] => Some(format!("{a}{DEST_SEPARATOR}{b}{DEST_MORE}")),
    }
}

fn dest_names_from(sites: &BTreeMap<String, Vec<NetSite>>, sheet_id: SheetId, name: &str) -> Option<String> {
    join_dest_names(&dest_sheet_names_from(sites, sheet_id, name))
}

/// シート1枚の、ラベル名 → 旗の中に書く自動の行き先 ([`tag_dest_names`])。シートの書き方がシート名のときだけ中身がある。
/// シート単体では他シートが分からない寸法の計算 (文字の重なり・並べ直しの置き場) へ渡す。
pub fn sheet_tag_dests(project: &Project, sheet_id: SheetId) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Some(sheet) = project.sheet(sheet_id) else { return out };
    if sheet.xref_style != XrefStyle::SheetName {
        return out;
    }
    let sites = label_sites(project);
    for entity in sheet.entities.values() {
        let Entity::NetLabel(l) = entity else { continue };
        let name = l.name.trim();
        if let Some(text) = dest_names_from(&sites, home_sheet_of(project, sheet_id), name) {
            out.insert(name.to_string(), text);
        }
    }
    out
}

/// デバイス (参照記号) が置かれている場所 (どのシートのどのゾーンか)。G13:
/// ネットラベルのシート間クロスリファレンス ([`NetSite`]) を、参照記号を持つシンボル
/// インスタンス一般へ広げたもの。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct DeviceSite {
    pub sheet_id: SheetId,
    /// 1始まりのシート表示順。
    pub sheet_no: usize,
    pub sheet_name: String,
    /// ゾーンアドレス (例 "B3")。
    pub zone: String,
    /// この所在を作っているシンボルインスタンスのentity id。
    pub entity_id: EntityId,
    pub reference: String,
}

impl DeviceSite {
    /// 図面上の住所表記 (IEC 61082-1)。「/シート.ゾーン」= 例 `/2.B3`。
    pub fn address(&self) -> String {
        format!("/{}.{}", self.sheet_no, self.zone)
    }
}

/// プロジェクト内の全シンボルインスタンスの所在を、参照記号ごとにまとめて返す。
/// 参照記号が空のインスタンスと、部分表示のブロック ([`crate::block::is_view`]) は含まない。コイル⇔接点クロスリファレンス
/// ([`crate::relay_xref::annotated_instances`]) が既に自動で所在を注記するインスタンス
/// **だけ**を対象から外す (二重に描かないため)。接点を1つも持たないコイルのように、
/// コイル⇔接点クロスリファレンスが何も描かないリレーシンボルはここで拾う。
/// 並びは[`label_sites`]と同じ (シート順→ゾーン順→位置→id順) で決定的。
///
/// **整えバリアントの複製シート ([`crate::model::Sheet::variant_of`]) は数えない。**
/// 数えると元シートの全シンボルが「複数シートに跨る参照記号」になり、比較している間だけ
/// 元シートにも各案にも存在しない住所注記 (`/2.B3`) が生えてしまう。シート番号は複製を
/// 飛ばしても変わらない (複製は末尾に並ぶ)。
pub fn device_sites(project: &Project) -> BTreeMap<String, Vec<DeviceSite>> {
    let mut out: BTreeMap<String, Vec<DeviceSite>> = BTreeMap::new();
    let mut placed: BTreeMap<EntityId, Point> = BTreeMap::new();
    let annotated = crate::relay_xref::annotated_instances(project);
    for (i, sheet) in project.sheets.iter().enumerate() {
        if sheet.is_variant() {
            continue;
        }
        for entity in sheet.entities.values() {
            let Entity::Symbol(s) = entity else { continue };
            // 部分表示は1つの部品を分けて描いたものなので、場所の表記 (/2.B3) を出さない
            if annotated.contains(&s.id) || crate::block::is_view(s) {
                continue;
            }
            let reference = s.reference.trim();
            if reference.is_empty() {
                continue;
            }
            placed.insert(s.id, s.at);
            out.entry(reference.to_string()).or_default().push(DeviceSite {
                sheet_id: sheet.id,
                sheet_no: i + 1,
                sheet_name: sheet.name.clone(),
                zone: zone_at(sheet, s.at),
                entity_id: s.id,
                reference: reference.to_string(),
            });
        }
    }
    for sites in out.values_mut() {
        sites.sort_by(|a, b| {
            site_order((a.sheet_no, &a.zone, a.entity_id), (b.sheet_no, &b.zone, b.entity_id), &placed)
        });
    }
    out
}

/// あるデバイス (参照記号) の相手先 (同じ参照記号を持つインスタンスが置かれている
/// **他シート**での所在)。自分のシート内の所在は相手ではないので除外する。相手がいなければ空。
pub fn device_xref_sites(project: &Project, sheet_id: SheetId, reference: &str) -> Vec<DeviceSite> {
    let reference = reference.trim();
    if reference.is_empty() {
        return Vec::new();
    }
    let home = home_sheet_of(project, sheet_id);
    device_sites(project)
        .remove(reference)
        .unwrap_or_default()
        .into_iter()
        .filter(|s| s.sheet_id != home)
        .collect()
}

/// このシートが「自分の所在」として数えるシートのid。整えバリアントの複製
/// ([`crate::model::Sheet::variant_of`]) では**元シート**。複製は元シートの写しなので、
/// 元シートの所在を相手先として扱うと、案を開いた瞬間に全シンボルへ住所注記が生える。
fn home_sheet_of(project: &Project, sheet_id: SheetId) -> SheetId {
    project
        .sheet(sheet_id)
        .and_then(|s| s.variant_of)
        .unwrap_or(sheet_id)
}

/// 相手先の住所一覧 (例 ["/2.B3", "/3.A1"])。同じ住所は1つにまとめる。
pub fn device_xref_addresses(project: &Project, sheet_id: SheetId, reference: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    device_xref_sites(project, sheet_id, reference)
        .into_iter()
        .map(|s| s.address())
        .filter(|a| seen.insert(a.clone()))
        .collect()
}

/// シート1枚分のデバイス単位XRefテキスト表 (シンボルのentity id → 表示テキスト、G13)。
/// 複数シートに跨る参照記号を持つインスタンスだけが入る。コイル⇔接点クロスリファレンスが
/// 所在を注記するコイル・接点は含まない ([`crate::relay_xref::annotated_instances`])。
/// SVG・キャンバスの描画はこれを引く。
pub fn sheet_device_xrefs(project: &Project, sheet_id: SheetId) -> BTreeMap<EntityId, String> {
    let Some(sheet) = project.sheet(sheet_id) else {
        return BTreeMap::new();
    };
    if sheet.xref_style == XrefStyle::None {
        return BTreeMap::new();
    }
    let sites = device_sites(project);
    let annotated = crate::relay_xref::annotated_instances(project);
    let home = sheet.variant_of.unwrap_or(sheet_id);
    let mut out = BTreeMap::new();
    for entity in sheet.entities.values() {
        let Entity::Symbol(s) = entity else { continue };
        if annotated.contains(&s.id) || crate::block::is_view(s) {
            continue;
        }
        let reference = s.reference.trim();
        if reference.is_empty() {
            continue;
        }
        let mut seen = BTreeSet::new();
        let addresses: Vec<String> = sites
            .get(reference)
            .map(|v| v.as_slice())
            .unwrap_or_default()
            .iter()
            .filter(|site| site.sheet_id != home)
            .map(|site| site.address())
            .filter(|a| seen.insert(a.clone()))
            .collect();
        if !addresses.is_empty() {
            out.insert(s.id, addresses.join(XREF_SEPARATOR));
        }
    }
    out
}

/// 参照記号の脇に置くデバイスXRefテキストの基準点 (テキストは左揃え、G13)。
/// シンボル外形と**参照記号ラベル**の右端 (長いほう) から [`XREF_GAP`] だけ空け、
/// 高さは参照記号のラベルと同じ行に揃える (ネットラベル側の [`xref_text_at`] が
/// ラベル本文の幅を測って逃がすのと同じ考え方)
/// (コイル所在が接点の中央高さに出るのと違い、参照記号は常に外形の上に出るため)。
pub fn device_xref_at(
    inst: &crate::model::SymbolInstance,
    def: &crate::symbol::SymbolDef,
) -> Point {
    let (_, max) = crate::svg::symbol_bounds(inst, def);
    let caption = crate::svg::caption_anchor(inst, def);
    // 参照記号は基準X (中央揃えなら配置基準点) に置かれる: 中央揃えの右端は中心+幅の半分、
    // 外形の左上の角に右揃えで置くときの右端は基準Xそのもの
    let label_right = if caption.end {
        caption.x
    } else {
        caption.x
            + crate::svg::LABEL_FONT * CHAR_WIDTH_RATIO * inst.reference.chars().count() as f64 / 2.0
    };
    Point::new(
        max.x.max(label_right) + XREF_GAP,
        caption.top - crate::svg::REF_LABEL_DY,
    )
}

/// ネットラベル本文の右脇に置くXRefテキストの基準点 (テキストは左揃え)。
/// ラベル本文の幅を文字数から見積り、その右に [`XREF_GAP`] だけ空ける。
///
/// `font`はネットラベル本文の文字高さ (mm)。シートの注記文字高 (G20) で変わるので、
/// 逃がし量とベースラインの持ち上げも同じ比率で伸縮する。
pub fn xref_text_at(label: &NetLabel, font: f64) -> Point {
    let scale = font / NET_LABEL_FONT;
    let width = font * CHAR_WIDTH_RATIO * label.name.chars().count() as f64;
    Point::new(
        label.at.x + width + XREF_GAP * scale,
        label.at.y - NET_LABEL_RISE * scale,
    )
}

/// プロジェクト全体のネットリスト。シートごとのネットリストを取り、**同名ネットラベル**を
/// 共有するネット同士をシートを跨いで1つに統合する。統合されたネットは帳票・検証で
/// 1ネットとして数える。配置比較用の複製シートは含まない。
pub fn extract_netlist_project(project: &Project) -> ProjectNetlist {
    extract_netlist_project_with(project, crate::symbol::sheet_symbol_defs)
}

/// [`extract_netlist_project`] の本体。シートごとのシンボル定義を `defs_for` で引く (テストで定義を足すため)。
pub(crate) fn extract_netlist_project_with(
    project: &Project,
    defs_for: impl Fn(&Sheet) -> Vec<SymbolDef>,
) -> ProjectNetlist {
    // シート単位ネットを平坦に並べ、載っているラベルを添える
    let mut members: Vec<NetMember> = Vec::new();
    let mut member_names: Vec<BTreeSet<String>> = Vec::new();
    for (sheet_no, sheet) in project.real_sheets_numbered() {
        let defs = defs_for(sheet);
        for net in extract_netlist(sheet, &defs) {
            let (label_ids, names) = labels_on_net(sheet, &defs, &net);
            // ポートから分けたネットは「L.接点」の名前で統合する (配線を共有するので、位置で探すと全接点が1つになる)
            let names = if net.contact_labels.is_empty() { names } else { net.contact_labels.iter().cloned().collect() };
            members.push(NetMember {
                sheet_id: sheet.id,
                sheet_no,
                net,
                label_ids,
            });
            member_names.push(names);
        }
    }

    // ラベル名を共有するネット同士を統合
    let roots = merge_by_name(&member_names);

    // グループ化 (代表→メンバ番号)。並びは最初に現れた順で決定的
    let mut order: Vec<usize> = Vec::new();
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, &root) in roots.iter().enumerate() {
        if !groups.contains_key(&root) {
            order.push(root);
        }
        groups.entry(root).or_default().push(i);
    }

    let sites_by_name = label_sites(project);
    let placed = label_points(project);
    let mut nets = Vec::new();
    for root in order {
        let idx = &groups[&root];
        let mut label_names: BTreeSet<String> = BTreeSet::new();
        for &i in idx {
            label_names.extend(member_names[i].iter().cloned());
        }
        let mut sites: Vec<NetSite> = Vec::new();
        for name in &label_names {
            if let Some(v) = sites_by_name.get(name) {
                sites.extend(v.iter().cloned());
            }
        }
        sites.sort_by(|a, b| {
            site_order((a.sheet_no, &a.zone, a.label_id), (b.sheet_no, &b.zone, b.label_id), &placed)
        });
        let group: Vec<NetMember> = idx.iter().map(|&i| members[i].clone()).collect();
        let name = label_names
            .iter()
            .next()
            .cloned()
            .or_else(|| group.iter().find_map(|m| m.net.wire_no.clone()))
            .unwrap_or_else(|| group[0].net.name.clone());
        nets.push(ProjectNet {
            name,
            label_names: label_names.into_iter().collect(),
            sites,
            members: group,
        });
    }
    ProjectNetlist { nets }
}

/// ラベル名を1つでも共有するネット同士をまとめ、ネットごとに代表の番号を返す
/// (`names[i]` はi番目のネットに付いている全ラベル名)。
pub(crate) fn merge_by_name(names: &[BTreeSet<String>]) -> Vec<usize> {
    fn find(parent: &mut Vec<usize>, i: usize) -> usize {
        if parent[i] != i {
            let r = find(parent, parent[i]);
            parent[i] = r;
        }
        parent[i]
    }
    let mut parent: Vec<usize> = (0..names.len()).collect();
    let mut first_by_name: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, own) in names.iter().enumerate() {
        for name in own {
            // 同じ名前を持つ最初のネットへ寄せる
            let j = *first_by_name.entry(name.as_str()).or_insert(i);
            let (a, b) = (find(&mut parent, i), find(&mut parent, j));
            if a != b {
                parent[a] = b;
            }
        }
    }
    (0..names.len()).map(|i| find(&mut parent, i)).collect()
}

/// クロスリファレンス表 (ネット所在一覧) の列見出し。
pub const XREF_TABLE_COLUMNS: [&str; 5] = ["ネット", "線番", "接続先", "シート", "所在"];

/// クロスリファレンス表の行 ([`XREF_TABLE_COLUMNS`] と同じ並び)。
///
/// プロジェクト全体の統合ネット ([`extract_netlist_project`]) 1本が1行。
/// 「接続先」はネットに繋がる全ピンの `参照記号:端子` ([`crate::conn::pin_ref`]。接点を運ぶピンは `/接点` も) で、
/// 線番と接続先は番号の順 (K2はK10より前)。「シート」はネットが現れるシート番号、
/// 「所在」はネットラベルの図面上の住所 (`/シート.ゾーン`)。行はネット名の昇順で決定的に並ぶ。
pub fn xref_table_rows(project: &Project) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = extract_netlist_project(project)
        .nets
        .into_iter()
        .map(|net| {
            let mut wire_nos: BTreeSet<String> = BTreeSet::new();
            let mut pins: BTreeSet<String> = BTreeSet::new();
            let mut sheet_nos: BTreeSet<usize> = BTreeSet::new();
            for m in &net.members {
                if let Some(no) = &m.net.wire_no {
                    wire_nos.insert(no.clone());
                }
                let sheet = project.sheet(m.sheet_id);
                for p in &m.net.pins {
                    pins.insert(match (sheet, &p.contact) {
                        (Some(s), None) => pin_ref(s, p.entity_id, &p.reference, &p.pin),
                        (Some(s), Some(c)) => format!("{}/{c}", pin_ref(s, p.entity_id, &p.reference, &p.pin)),
                        (None, _) => p.to_string(),
                    });
                }
                sheet_nos.insert(m.sheet_no);
            }
            vec![
                net.name,
                join_natural(wire_nos),
                join_natural(pins),
                sheet_nos
                    .into_iter()
                    .map(|s| s.to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
                net.sites
                    .iter()
                    .map(NetSite::address)
                    .collect::<Vec<_>>()
                    .join(XREF_SEPARATOR),
            ]
        })
        .collect();
    rows.sort_by(|a, b| (&a[0], &a[2]).cmp(&(&b[0], &b[2])));
    rows
}

/// 重複の無い文字の集まりを、番号の順 ([`natural_cmp`]) に並べて `, ` でつなぐ。
fn join_natural(values: BTreeSet<String>) -> String {
    let mut values: Vec<String> = values.into_iter().collect();
    values.sort_by(|a, b| natural_cmp(a, b));
    values.join(", ")
}

/// クロスリファレンス表のCSV。見出しは [`XREF_TABLE_COLUMNS`]、行は [`xref_table_rows`]。
pub fn xref_table_csv(project: &Project) -> String {
    let mut out = XREF_TABLE_COLUMNS.join(",");
    out.push('\n');
    for row in xref_table_rows(project) {
        out.push_str(&crate::reports::csv_row(&row));
        out.push('\n');
    }
    out
}

/// シート内でそのネットの配線に載っているネットラベル (entity id, 名前)。
/// ネット名を持つシンボル (接地の印など) のピンがネットにあれば、そのシンボルのidとネット名も含める。
pub(crate) fn labels_on_net(sheet: &Sheet, symbols: &[SymbolDef], net: &Net) -> (Vec<EntityId>, BTreeSet<String>) {
    let wires: Vec<&crate::model::Wire> = net
        .wire_ids
        .iter()
        .filter_map(|id| match sheet.entities.get(id) {
            Some(Entity::Wire(w)) => Some(w),
            _ => None,
        })
        .collect();
    let mut ids = Vec::new();
    let mut names = BTreeSet::new();
    for entity in sheet.entities.values() {
        let Entity::NetLabel(l) = entity else { continue };
        let name = l.name.trim();
        if name.is_empty() {
            continue;
        }
        if wires.iter().any(|w| on_wire(w, &l.at)) {
            ids.push(l.id);
            names.insert(name.to_string());
        }
    }
    for (id, name) in crate::netlist::symbol_net_names(sheet, symbols, net) {
        if !ids.contains(&id) {
            ids.push(id);
        }
        names.insert(name);
    }
    ids.sort();
    (ids, names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;
    use uuid::Uuid;

    fn wire(points: &[(f64, f64)]) -> Entity {
        Entity::Wire(Wire {
            id: Uuid::new_v4(),
            points: points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            color: "black".into(),
            sq: 0.75,
            length_m: None,
            length_source: Default::default(),
            part_no: None,
            net: None,
            dashed: false, weight_mm: None,
            net_fixed: false,
        })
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

    fn symbol(symbol_id: &str, reference: &str, x: f64, y: f64) -> Entity {
        Entity::Symbol(SymbolInstance {
            id: Uuid::new_v4(),
            symbol_id: symbol_id.into(),
            at: Point::new(x, y),
            rotation: 0,
            mirror: false,
            reference: reference.into(),
            value: String::new(),
            attrs: Default::default(),
        })
    }

    /// 2枚のA3シートを持ち、それぞれに同名ラベル付きの配線を1本置いたプロジェクト。
    /// シート1のラベルはゾーンA1、シート2のラベルはゾーンB3に来る。
    fn two_sheet_project() -> Project {
        let mut project = Project::new("t");
        project
            .sheets
            .push(Sheet::new("Sheet2", PaperSize::A3, Orientation::Landscape));
        let s1 = project.sheets[0].id;
        let s2 = project.sheets[1].id;
        for e in [wire(&[(20.0, 20.0), (60.0, 20.0)]), label("24V_1", 20.0, 20.0)] {
            project.sheet_mut(s1).unwrap().entities.insert(e.id(), e);
        }
        for e in [
            wire(&[(250.0, 70.0), (290.0, 70.0)]),
            label("24V_1", 250.0, 70.0),
        ] {
            project.sheet_mut(s2).unwrap().entities.insert(e.id(), e);
        }
        project
    }

    /// A zone address combines the row letter (top to bottom) with the column number (left to right), e.g. "B3".
    /// ゾーンアドレスは行の英字(上から)と列の数字(左から)を組み合わせた「B3」形式になる。
    #[test]
    fn zone_address_combines_row_letter_and_column_number() {
        let sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        // A3横: 図枠は10..410 × 10..287。4列 × 6行
        assert_eq!(zone_at(&sheet, Point::new(20.0, 20.0)), "A1");
        assert_eq!(zone_at(&sheet, Point::new(250.0, 70.0)), "B3");
        assert_eq!(zone_at(&sheet, Point::new(400.0, 280.0)), "F4");
    }

    /// Points outside the drawing frame are rounded to the nearest zone instead of producing an invalid address.
    /// 図枠の外にある点は、無効なアドレスにはならず最も近いゾーンに丸められる。
    #[test]
    fn zone_address_clamps_points_outside_the_frame() {
        let sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        assert_eq!(zone_at(&sheet, Point::new(-50.0, -50.0)), "A1");
        assert_eq!(zone_at(&sheet, Point::new(9999.0, 9999.0)), "F4");
    }

    /// Net labels with the same name on different sheets are merged into a single project-wide net.
    /// 別々のシートに置かれた同名のネットラベルは、プロジェクト全体では1つのネットに統合される。
    #[test]
    fn same_named_labels_merge_into_one_project_net() {
        let project = two_sheet_project();
        let netlist = extract_netlist_project(&project);
        assert_eq!(netlist.nets.len(), 1, "跨ぎネットは1ネット: {netlist:?}");
        let net = &netlist.nets[0];
        assert_eq!(net.name, "24V_1");
        assert_eq!(net.members.len(), 2, "2枚のシートのネットが統合される");
        assert_eq!(net.sites.len(), 2);
        assert_eq!(net.sites[0].sheet_no, 1);
        assert_eq!(net.sites[1].sheet_no, 2);
        assert_eq!(net.sites[1].zone, "B3");
    }

    /// Nets with different label names stay separate across sheets.
    /// ラベル名が違うネットは、シートを跨いでも統合されず別のネットのままになる。
    #[test]
    fn differently_named_labels_stay_separate_nets() {
        let mut project = two_sheet_project();
        let s2 = project.sheets[1].id;
        for e in project.sheet_mut(s2).unwrap().entities.values_mut() {
            if let Entity::NetLabel(l) = e {
                l.name = "0V".into();
            }
        }
        let netlist = extract_netlist_project(&project);
        assert_eq!(netlist.nets.len(), 2, "{netlist:?}");
    }

    /// 2枚のシートそれぞれで、抵抗のピン2から配線を下ろす。シート1の先は接地の印、
    /// シート2の先は `mark_on_sheet2` なら接地の印、そうでなければ名前 GND のネットラベル。
    fn ground_mark_project(mark_on_sheet2: bool) -> Project {
        let mut project = Project::new("t");
        project.sheets.push(Sheet::new("Sheet2", PaperSize::A3, Orientation::Landscape));
        let (s1, s2) = (project.sheets[0].id, project.sheets[1].id);
        for e in [
            symbol("resistor", "R1", 100.0, 50.0),
            wire(&[(107.5, 50.0), (120.0, 50.0), (120.0, 60.0)]),
            symbol("test_ground_mark", "", 120.0, 60.0),
        ] {
            project.sheet_mut(s1).unwrap().entities.insert(e.id(), e);
        }
        let end = if mark_on_sheet2 { symbol("test_ground_mark", "", 120.0, 60.0) } else { label("GND", 120.0, 60.0) };
        for e in [symbol("resistor", "R2", 100.0, 50.0), wire(&[(107.5, 50.0), (120.0, 50.0), (120.0, 60.0)]), end] {
            project.sheet_mut(s2).unwrap().entities.insert(e.id(), e);
        }
        project
    }

    fn with_ground_mark(_sheet: &Sheet) -> Vec<SymbolDef> {
        let mut defs = crate::symbol::builtin_symbols();
        defs.push(crate::symbol::test_net_mark("test_ground_mark", "GND"));
        defs
    }

    fn project_net_with_pin<'a>(netlist: &'a ProjectNetlist, reference: &str) -> &'a ProjectNet {
        netlist
            .nets
            .iter()
            .find(|n| n.members.iter().any(|m| m.net.pins.iter().any(|p| p.reference == reference && p.pin == "2")))
            .expect("project net with the pin")
    }

    /// Ground marks (symbols carrying a net name) on two different sheets join into one project-wide net of that name.
    /// 別々のシートにある接地の印 (ネット名を持つシンボル) は、プロジェクト全体でその名前の1つのネットになる。
    #[test]
    fn ground_marks_on_two_sheets_merge_into_one_project_net() {
        let netlist = extract_netlist_project_with(&ground_mark_project(true), with_ground_mark);
        let net = project_net_with_pin(&netlist, "R1");
        assert_eq!(net.name, "GND", "{net:?}");
        assert!(net.members.iter().any(|m| m.net.pins.iter().any(|p| p.reference == "R2")), "{net:?}");
    }

    /// A ground mark on one sheet joins a plain net label of the same name on another sheet.
    /// あるシートの接地の印は、別のシートにある同じ名前の普通のネットラベルとつながる。
    #[test]
    fn a_ground_mark_joins_a_same_named_label_on_another_sheet() {
        let netlist = extract_netlist_project_with(&ground_mark_project(false), with_ground_mark);
        let net = project_net_with_pin(&netlist, "R1");
        assert_eq!(net.label_names, vec!["GND".to_string()], "{net:?}");
        assert!(net.members.iter().any(|m| m.net.pins.iter().any(|p| p.reference == "R2")), "{net:?}");
    }

    /// 2枚のシートの抵抗のピン2を、値 `v1` / `v2` の電源の印へ下ろす。シート2の印の代わりに `label` があればそのネットラベルを置く。
    fn rail_project(v1: &str, v2: &str, label_name: Option<&str>) -> Project {
        let mut project = Project::new("t");
        project.sheets.push(Sheet::new("Sheet2", PaperSize::A3, Orientation::Landscape));
        let (s1, s2) = (project.sheets[0].id, project.sheets[1].id);
        let rail = |v: &str| {
            let mut e = symbol("power_rail", "", 120.0, 60.0);
            if let Entity::Symbol(s) = &mut e {
                s.value = v.into();
            }
            e
        };
        for e in [symbol("resistor", "R1", 100.0, 50.0), wire(&[(107.5, 50.0), (120.0, 50.0), (120.0, 60.0)]), rail(v1)] {
            project.sheet_mut(s1).unwrap().entities.insert(e.id(), e);
        }
        let end = match label_name {
            Some(n) => label(n, 120.0, 60.0),
            None => rail(v2),
        };
        for e in [symbol("resistor", "R2", 100.0, 50.0), wire(&[(107.5, 50.0), (120.0, 50.0), (120.0, 60.0)]), end] {
            project.sheet_mut(s2).unwrap().entities.insert(e.id(), e);
        }
        project
    }

    /// Power rail marks with the same value on two sheets join into one project net named by the value, and a rail also joins a same-named label on another sheet; a different value stays apart.
    /// 別々のシートにある同じ値の電源の印は、その値の名前のプロジェクト全体の1つのネットになり、別のシートの同名のネットラベルともつながる。値が違えばつながらない。
    #[test]
    fn power_rails_join_across_sheets_by_value() {
        let defs = |_: &Sheet| crate::symbol::builtin_symbols();
        let net = extract_netlist_project_with(&rail_project("V24", "V24", None), defs);
        let n = project_net_with_pin(&net, "R1");
        assert_eq!(n.name, "V24", "{n:?}");
        assert!(n.members.iter().any(|m| m.net.pins.iter().any(|p| p.reference == "R2")), "{n:?}");
        let net = extract_netlist_project_with(&rail_project("V24", "", Some("V24")), defs);
        let n = project_net_with_pin(&net, "R1");
        assert!(n.members.iter().any(|m| m.net.pins.iter().any(|p| p.reference == "R2")), "{n:?}");
        let net = extract_netlist_project_with(&rail_project("V24", "V5", None), defs);
        let n = project_net_with_pin(&net, "R1");
        assert!(!n.members.iter().any(|m| m.net.pins.iter().any(|p| p.reference == "R2")), "{n:?}");
    }

    /// The cross-reference of a label is the address "/sheet.zone" of the same-named label on another sheet.
    /// ラベルの相手先は、他のシートにある同名ラベルの住所「/シート.ゾーン」になる。
    #[test]
    fn cross_reference_address_uses_slash_sheet_dot_zone() {
        let project = two_sheet_project();
        let s1 = project.sheets[0].id;
        assert_eq!(xref_addresses(&project, s1, "24V_1"), vec!["/2.B3"]);
        assert_eq!(xref_text(&project, s1, "24V_1").as_deref(), Some("/2.B3"));
    }

    /// A label on the destination sheet points back to the source sheet, so both sides show the counterpart.
    /// 相手側のシートのラベルからも元のシートが見えるので、双方に相手先が表示される。
    #[test]
    fn cross_reference_is_shown_on_both_sides() {
        let project = two_sheet_project();
        let s2 = project.sheets[1].id;
        assert_eq!(xref_text(&project, s2, "24V_1").as_deref(), Some("/1.A1"));
    }

    /// When the same net continues onto several sheets, every counterpart address is listed.
    /// 同じネットが複数のシートに続くときは、相手先の住所が全て列挙される。
    #[test]
    fn multiple_counterparts_are_all_listed() {
        let mut project = two_sheet_project();
        let mut s3 = Sheet::new("Sheet3", PaperSize::A3, Orientation::Landscape);
        for e in [wire(&[(20.0, 20.0), (60.0, 20.0)]), label("24V_1", 20.0, 20.0)] {
            s3.entities.insert(e.id(), e);
        }
        project.sheets.push(s3);
        let s1 = project.sheets[0].id;
        assert_eq!(xref_text(&project, s1, "24V_1").as_deref(), Some("/2.B3 /3.A1"));
    }

    /// The label's own sheet is never listed as a counterpart, even when the same name appears twice on it.
    /// 自分のシート内の所在は、同名ラベルが2つあっても相手先には出ない。
    #[test]
    fn own_sheet_is_excluded_from_counterparts() {
        let mut project = two_sheet_project();
        let s1 = project.sheets[0].id;
        let e = label("24V_1", 250.0, 70.0);
        project.sheet_mut(s1).unwrap().entities.insert(e.id(), e);
        let text = xref_text(&project, s1, "24V_1");
        assert_eq!(text.as_deref(), Some("/2.B3"), "自シートのB3は出ない");
    }

    /// A label with no counterpart on another sheet shows no cross-reference at all.
    /// 他のシートに相手がいないラベルには、クロスリファレンスが一切表示されない。
    #[test]
    fn label_without_counterpart_shows_nothing() {
        let mut project = two_sheet_project();
        let s1 = project.sheets[0].id;
        let e = label("ONLY_HERE", 100.0, 100.0);
        let only_id = e.id();
        project.sheet_mut(s1).unwrap().entities.insert(e.id(), e);
        assert_eq!(xref_text(&project, s1, "ONLY_HERE"), None);
        assert!(!sheet_xrefs(&project, s1).contains_key(&only_id));
    }

    /// The per-sheet cross-reference table maps each label entity to the text drawn beside it.
    /// シートごとのクロスリファレンス表は、各ラベルのentity idを脇に描くテキストへ対応付ける。
    #[test]
    fn sheet_cross_reference_table_maps_labels_to_text() {
        let project = two_sheet_project();
        let s1 = project.sheets[0].id;
        let label_id = project.sheets[0]
            .entities
            .values()
            .find_map(|e| match e {
                Entity::NetLabel(l) => Some(l.id),
                _ => None,
            })
            .unwrap();
        let table = sheet_xrefs(&project, s1);
        assert_eq!(table.get(&label_id).map(String::as_str), Some("/2.B3"));
    }

    /// The cross-reference text sits to the right of the label text, on the same baseline.
    /// クロスリファレンスのテキストは、ラベル本文の右側に同じベースラインで並ぶ。
    #[test]
    fn cross_reference_text_sits_right_of_the_label() {
        let l = NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(100.0, 50.0),
            name: "24V_1".into(),
            rotation: 0,
            attrs: Default::default(),
        };
        let at = xref_text_at(&l, NET_LABEL_FONT);
        assert!(at.x > 100.0, "ラベルの右に置く: {at:?}");
        assert!((at.y - (50.0 - NET_LABEL_RISE)).abs() < 1e-9, "ベースラインは同じ");
        // 5文字分の幅 + 間隔
        assert!((at.x - (100.0 + 2.5 * 0.6 * 5.0 + 1.0)).abs() < 1e-9);
    }

    /// A smaller annotation text height moves the cross-reference closer to the label, keeping the gap in proportion.
    /// 注記文字高を小さくすると、クロスリファレンスも同じ比率でラベルに寄る。
    #[test]
    fn cross_reference_follows_the_annotation_text_height() {
        let l = NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(100.0, 50.0),
            name: "24V_1".into(),
            rotation: 0,
            attrs: Default::default(),
        };
        let small = xref_text_at(&l, NET_LABEL_FONT * 0.6);
        assert!((small.x - (100.0 + (2.5 * 0.6 * 5.0 + 1.0) * 0.6)).abs() < 1e-9, "{small:?}");
        assert!((small.y - (50.0 - NET_LABEL_RISE * 0.6)).abs() < 1e-9);
    }

    /// The cross-reference table has one row per project-wide net, listing the sheets it spans and the drawing addresses of its labels.
    /// クロスリファレンス表はプロジェクト全体のネット1本につき1行で、跨るシートとラベルの図面上の住所を並べる。
    #[test]
    fn cross_reference_table_lists_one_row_per_net_with_its_sites() {
        let project = two_sheet_project();
        let rows = xref_table_rows(&project);
        assert_eq!(rows.len(), 1, "同名ラベルで1本に統合される: {rows:?}");
        assert_eq!(rows[0][0], "24V_1");
        assert_eq!(rows[0][3], "1, 2", "現れるシート番号");
        assert_eq!(rows[0][4], "/1.A1 /2.B3", "ラベルの住所");
    }

    /// The columns of the cross-reference table are net / wire number / connected pins / sheets / sites.
    /// クロスリファレンス表の列は ネット・線番・接続先・シート・所在 の5列。
    #[test]
    fn cross_reference_table_columns_are_net_wire_pins_sheets_sites() {
        assert_eq!(
            XREF_TABLE_COLUMNS,
            ["ネット", "線番", "接続先", "シート", "所在"]
        );
        assert_eq!(xref_table_rows(&two_sheet_project())[0].len(), XREF_TABLE_COLUMNS.len());
    }

    // ---- G13: デバイス単位シート間参照 ----

    /// 2枚のA3シートを持ち、それぞれに同じ参照記号のシンボルを1個ずつ置いたプロジェクト。
    fn two_sheet_device_project(symbol_id: &str, reference: &str) -> Project {
        let mut project = Project::new("t");
        project
            .sheets
            .push(Sheet::new("Sheet2", PaperSize::A3, Orientation::Landscape));
        let s1 = project.sheets[0].id;
        let s2 = project.sheets[1].id;
        let e1 = symbol(symbol_id, reference, 20.0, 20.0);
        project.sheet_mut(s1).unwrap().entities.insert(e1.id(), e1);
        let e2 = symbol(symbol_id, reference, 250.0, 70.0);
        project.sheet_mut(s2).unwrap().entities.insert(e2.id(), e2);
        project
    }

    /// A designator drawn on two different sheets gets a mutual cross-reference: each instance shows the other sheet's address.
    /// 2枚の違うシートに描かれた参照記号は相互に参照し合う: それぞれのインスタンスにもう一方のシートの住所が出る。
    #[test]
    fn a_designator_on_two_sheets_cross_references_each_other() {
        let project = two_sheet_device_project("motor", "M1");
        let s1 = project.sheets[0].id;
        let s2 = project.sheets[1].id;
        assert_eq!(device_xref_addresses(&project, s1, "M1"), vec!["/2.B3"]);
        assert_eq!(device_xref_addresses(&project, s2, "M1"), vec!["/1.A1"]);
    }

    /// A designator drawn on a single sheet only has no cross-reference at all.
    /// 1枚のシートにしか描かれていない参照記号には、クロスリファレンスが一切付かない。
    #[test]
    fn a_designator_on_a_single_sheet_has_no_cross_reference() {
        let mut project = Project::new("t");
        let s1 = project.sheets[0].id;
        let e = symbol("motor", "M1", 20.0, 20.0);
        project.sheet_mut(s1).unwrap().entities.insert(e.id(), e);
        assert!(device_xref_addresses(&project, s1, "M1").is_empty());
        assert!(sheet_device_xrefs(&project, s1).is_empty());
    }

    /// A relay coil and the contact it drives are skipped by the device cross-reference, because the coil⇔contact cross-reference already writes where each of them is.
    /// 接点を従えたリレーのコイルと、その接点は、デバイス単位のクロスリファレンスの対象から外れる(コイル⇔接点クロスリファレンスが既に互いの所在を書いているため)。
    #[test]
    fn a_relay_coil_and_its_contact_are_skipped_by_the_device_cross_reference() {
        let mut project = two_sheet_device_project(crate::relay_xref::COIL_SYMBOL_ID, "K1");
        let s2 = project.sheets[1].id;
        // シート2のインスタンスを接点に差し替える (コイル=シート1・接点=シート2の普通のリレー)
        let ids: Vec<_> = project.sheet(s2).unwrap().entities.keys().copied().collect();
        for id in ids {
            if let Some(Entity::Symbol(s)) = project.sheet_mut(s2).unwrap().entities.get_mut(&id) {
                s.symbol_id = crate::relay_xref::CONTACT_NO_SYMBOL_ID.into();
            }
        }
        let s1 = project.sheets[0].id;
        assert_eq!(
            crate::relay_xref::sheet_contact_maps(&project, s1).len(),
            1,
            "コイルには接点マップが付く前提"
        );
        assert_eq!(
            crate::relay_xref::sheet_coil_locations(&project, s2).len(),
            1,
            "接点にはコイル所在が付く前提"
        );
        assert!(device_xref_addresses(&project, s1, "K1").is_empty());
        assert!(sheet_device_xrefs(&project, s1).is_empty(), "コイル側に二重の注記を出さない");
        assert!(sheet_device_xrefs(&project, s2).is_empty(), "接点側に二重の注記を出さない");
    }

    /// A coil with no contacts anywhere gets nothing from the coil⇔contact cross-reference, so a designator carried only by such coils still gets the ordinary device cross-reference.
    /// 接点をどこにも持たないコイルにはコイル⇔接点クロスリファレンスが何も描かないので、そういうコイルだけの参照記号には普通のデバイス単位クロスリファレンスが付く (G13)。
    #[test]
    fn a_contactless_coil_on_two_sheets_still_gets_a_device_cross_reference() {
        let project = two_sheet_device_project(crate::relay_xref::COIL_SYMBOL_ID, "K1");
        let (s1, s2) = (project.sheets[0].id, project.sheets[1].id);
        assert!(
            crate::relay_xref::sheet_contact_maps(&project, s1).is_empty(),
            "接点が無いので接点マップは描かれない前提"
        );
        assert_eq!(device_xref_addresses(&project, s1, "K1"), vec!["/2.B3"]);
        assert_eq!(sheet_device_xrefs(&project, s1).len(), 1);
        assert_eq!(sheet_device_xrefs(&project, s2).len(), 1);
    }

    /// The per-sheet device cross-reference table maps each symbol entity to the text drawn beside it.
    /// シートごとのデバイスXRef表は、各シンボルのentity idを脇に描くテキストへ対応付ける。
    #[test]
    fn sheet_device_cross_reference_table_maps_symbols_to_text() {
        let project = two_sheet_device_project("motor", "M1");
        let s1 = project.sheets[0].id;
        let entity_id = project.sheets[0]
            .entities
            .values()
            .find_map(|e| match e {
                Entity::Symbol(s) => Some(s.id),
                _ => None,
            })
            .unwrap();
        let table = sheet_device_xrefs(&project, s1);
        assert_eq!(table.get(&entity_id).map(String::as_str), Some("/2.B3"));
    }

    /// A designator on three sheets lists every other sheet's address, in sheet order, on one line.
    /// 3枚のシートに跨る参照記号は、シート順で並んだ他シート全部の住所を1行に並べる。
    #[test]
    fn a_designator_on_three_sheets_lists_every_other_sheet() {
        let mut project = Project::new("t");
        project
            .sheets
            .push(Sheet::new("Sheet2", PaperSize::A3, Orientation::Landscape));
        project
            .sheets
            .push(Sheet::new("Sheet3", PaperSize::A3, Orientation::Landscape));
        for i in 0..3 {
            let sid = project.sheets[i].id;
            let e = symbol("motor", "M1", 20.0, 20.0);
            project.sheet_mut(sid).unwrap().entities.insert(e.id(), e);
        }
        let s1 = project.sheets[0].id;
        assert_eq!(device_xref_addresses(&project, s1, "M1"), vec!["/2.A1", "/3.A1"]);
    }

    /// The device cross-reference text sits to the right of the symbol outline, on the same row as the designator label.
    /// デバイスXRefのテキストはシンボル外形の右側、参照記号のラベルと同じ高さに置かれる。
    #[test]
    fn device_cross_reference_text_sits_right_of_the_outline() {
        let inst = SymbolInstance {
            id: Uuid::new_v4(),
            symbol_id: "motor".into(),
            at: Point::new(100.0, 50.0),
            rotation: 0,
            mirror: false,
            reference: "M1".into(),
            value: String::new(),
            attrs: Default::default(),
        };
        let def = crate::symbol::resolve_symbol("motor").unwrap();
        let (_, max) = crate::svg::symbol_bounds(&inst, &def);
        let at = device_xref_at(&inst, &def);
        assert!(at.x > max.x, "外形の右に置く: {at:?}");
        assert!(
            (at.y - (crate::svg::symbol_top_y(&inst, &def) - crate::svg::REF_LABEL_DY)).abs() < 1e-9,
            "参照記号ラベルと同じ高さ: {at:?}"
        );
    }

    /// A designator label wider than its symbol pushes the device cross-reference further right, so the two never overlap.
    /// 参照記号のラベルがシンボルの外形より横に長いときは、デバイスXRefはその右まで下がるので、ラベルと重ならない。
    #[test]
    fn device_cross_reference_clears_a_designator_label_wider_than_the_symbol() {
        let inst = SymbolInstance {
            id: Uuid::new_v4(),
            symbol_id: "motor".into(),
            at: Point::new(100.0, 50.0),
            rotation: 0,
            mirror: false,
            reference: "M1-CONVEYOR-DRIVE".into(),
            value: String::new(),
            attrs: Default::default(),
        };
        let def = crate::symbol::resolve_symbol("motor").unwrap();
        let (_, max) = crate::svg::symbol_bounds(&inst, &def);
        // 参照記号は配置基準点を中心に描かれるので、右端は中心+幅の半分
        let label_right = inst.at.x
            + crate::svg::LABEL_FONT * CHAR_WIDTH_RATIO * inst.reference.chars().count() as f64 / 2.0;
        assert!(label_right > max.x, "ラベルが外形より長い前提: {label_right} vs {}", max.x);
        let at = device_xref_at(&inst, &def);
        assert!(at.x >= label_right + XREF_GAP - 1e-9, "ラベルの右に逃げる: {at:?}");
    }

    /// A port net labelled USB_MIC on two sheets merges contact by contact across the sheets, never across contacts, and a dotted label USB_MIC.D+ on a third wire joins only D+.
    /// 2枚のシートでラベル USB_MIC が付いたポートのネットは、シートを跨いで接点ごとに統合され、別の接点とは統合されない。3本目の配線の点付きラベル USB_MIC.D+ は D+ にだけ繋がる。
    #[test]
    fn port_nets_merge_contact_by_contact_across_sheets() {
        use crate::block::port_fixtures::{pin_at, port_block, USB};
        let mut project = Project::new("t");
        project.sheets.push(Sheet::new("Sheet2", PaperSize::A3, Orientation::Landscape));
        let (s1, s2) = (project.sheets[0].id, project.sheets[1].id);
        for (sid, reference, side, no) in [(s1, "39", "right", "U3"), (s2, "LTE1", "left", "P1")] {
            let sheet = project.sheet_mut(sid).unwrap();
            let port = Entity::Symbol(port_block(reference, 100.0, 100.0, side, no, &USB));
            let id = port.id();
            sheet.entities.insert(id, port);
            let p = pin_at(sheet, id, no);
            let end = if side == "right" { p.x + 20.0 } else { p.x - 20.0 };
            for e in [wire(&[(p.x, p.y), (end, p.y)]), label("USB_MIC", end, p.y)] {
                sheet.entities.insert(e.id(), e);
            }
        }
        let sheet2 = project.sheet_mut(s2).unwrap();
        for e in [symbol("resistor", "R9", 150.0, 150.0), wire(&[(157.5, 150.0), (170.0, 150.0)]), label("USB_MIC.D+", 170.0, 150.0)] {
            sheet2.entities.insert(e.id(), e);
        }
        let nets = extract_netlist_project(&project).nets;
        let names: Vec<&str> = nets.iter().map(|n| n.name.as_str()).collect();
        for c in USB {
            let n = nets.iter().find(|n| n.name == format!("USB_MIC.{c}")).unwrap_or_else(|| panic!("{names:?}"));
            assert_eq!(n.members.len(), 2, "{c}");
        }
        let dplus = nets.iter().find(|n| n.name == "USB_MIC.D+").unwrap();
        assert!(dplus.members.iter().any(|m| m.net.pins.iter().any(|p| p.reference == "R9")));
        let vbus = nets.iter().find(|n| n.name == "USB_MIC.VBUS").unwrap();
        assert!(!vbus.members.iter().any(|m| m.net.pins.iter().any(|p| p.reference == "R9")));
        let rows = xref_table_rows(&project);
        assert!(rows.iter().any(|r| r[2].contains("39:U3/VBUS")), "{rows:?}");
    }

    /// Two plain wires labelled J7.2 on two sheets join into one project net, also when a third sheet has a port labelled J7 that has no contact 2.
    /// 別々のシートの普通の配線に付けた J7.2 は1つのネットにまとまる。J7 というラベルのポートを持つ3枚目のシートがあり、その接点に2が無くても同じ。
    #[test]
    fn a_dotted_label_joins_across_sheets_when_the_prefix_port_has_no_such_contact() {
        use crate::block::port_fixtures::{pin_at, port_block, USB};
        let mut project = Project::new("t");
        for name in ["B", "C"] {
            project.sheets.push(Sheet::new(name, PaperSize::A3, Orientation::Landscape));
        }
        let ports = project.sheets[0].id;
        let hub = port_block("39", 100.0, 100.0, "right", "U3", &USB);
        let hub_id = hub.id;
        project.sheet_mut(ports).unwrap().entities.insert(hub_id, Entity::Symbol(hub));
        let h = pin_at(project.sheet(ports).unwrap(), hub_id, "U3");
        for e in [wire(&[(h.x, h.y), (h.x + 20.0, h.y)]), label("J7", h.x + 20.0, h.y)] {
            project.sheet_mut(ports).unwrap().entities.insert(e.id(), e);
        }
        for i in [1, 2] {
            let id = project.sheets[i].id;
            let r = format!("R{i}");
            for e in [
                symbol("resistor", &r, 100.0, 50.0),
                wire(&[(107.5, 50.0), (130.0, 50.0)]),
                label("J7.2", 130.0, 50.0),
                wire(&[(92.5, 50.0), (80.0, 50.0)]),
                label("X", 80.0, 50.0),
            ] {
                project.sheet_mut(id).unwrap().entities.insert(e.id(), e);
            }
        }
        let nets = extract_netlist_project(&project).nets;
        let joined = nets.iter().find(|n| n.name == "J7.2").expect("J7.2");
        assert_eq!(joined.members.len(), 2, "{:?}", nets.iter().map(|n| (&n.name, n.members.len())).collect::<Vec<_>>());
        assert!(crate::verify::verify_project(&project).iter().all(|d| d.code != "erc.dangling_wire" && d.code != "erc.unconnected_pin"));
    }

    /// A project with the label PUMP on sheets named Power (the label's own), Motor, Panel, Aux; returns it with the label ids per sheet.
    fn dest_project(others: &[&str], style: XrefStyle) -> (Project, EntityId) {
        let mut project = Project::new("t");
        project.sheets[0].name = "Power".into();
        project.sheets[0].xref_style = style;
        let own = label("PUMP", 20.0, 20.0);
        let own_id = own.id();
        project.sheets[0].entities.insert(own_id, own);
        for name in others {
            let mut s = Sheet::new(name, PaperSize::A3, Orientation::Landscape);
            let l = label("PUMP", 250.0, 70.0);
            s.entities.insert(l.id(), l);
            project.sheets.push(s);
        }
        (project, own_id)
    }

    fn tag_it(project: &mut Project, id: EntityId, extra: &[(&str, &str)]) {
        let sid = project.sheets[0].id;
        let Some(Entity::NetLabel(l)) = project.sheet_mut(sid).unwrap().entities.get_mut(&id) else { panic!() };
        l.attrs.insert("tag".into(), "right".into());
        for (k, v) in extra {
            l.attrs.insert((*k).to_string(), (*v).to_string());
        }
    }

    /// In the sheet-name style a tagged label's text is the names of the other sheets with the same label: one name, two joined by a middle dot, three or more as the first two plus the "other" mark.
    /// シート名の書き方では、タグ付きラベルの文字は同名ラベルを持つ他のシートの名前になる。1枚ならその名前、2枚なら「・」でつなぎ、3枚以上は先頭2枚のあとに「他」。
    #[test]
    fn sheet_name_destinations_list_up_to_two_then_other() {
        for (others, want) in [
            (vec!["Motor"], "Motor"),
            (vec!["Motor", "Panel"], "Motor・Panel"),
            (vec!["Motor", "Panel", "Aux"], "Motor・Panel他"),
            (vec!["Motor", "Panel", "Aux", "Extra"], "Motor・Panel他"),
        ] {
            let (mut p, id) = dest_project(&others, XrefStyle::SheetName);
            tag_it(&mut p, id, &[]);
            let sid = p.sheets[0].id;
            assert_eq!(sheet_xrefs(&p, sid).get(&id).map(String::as_str), Some(want));
        }
    }

    /// A tagged label whose name is on no other sheet has no destination at all, so the flag shows the name only.
    /// 他のシートに同名ラベルが無いタグ付きラベルには行き先が無く、旗には名前だけが出る。
    #[test]
    fn a_tag_with_no_other_sheet_has_no_destination() {
        let (mut p, id) = dest_project(&[], XrefStyle::SheetName);
        tag_it(&mut p, id, &[]);
        let sid = p.sheets[0].id;
        assert!(sheet_xrefs(&p, sid).is_empty());
        assert_eq!(tag_dest_names(&p, sid, "PUMP"), None);
    }

    /// A sheet carrying the label twice is named once, and a blank sheet name falls back to its number.
    /// 同名ラベルを2つ持つシートの名前は1回だけ並び、シート名が空ならシート番号を使う。
    #[test]
    fn a_sheet_is_named_once_and_a_blank_name_uses_its_number() {
        let (mut p, _) = dest_project(&["Motor", ""], XrefStyle::SheetName);
        let extra = label("PUMP", 300.0, 100.0);
        p.sheets[1].entities.insert(extra.id(), extra);
        let sid = p.sheets[0].id;
        assert_eq!(tag_dest_names(&p, sid, "PUMP").as_deref(), Some("Motor・3"));
    }

    /// The label's own tag_dest replaces the automatic destination in both styles, even when no other sheet has the name; a blank one means automatic.
    /// ラベル自身の tag_dest は、どちらの書き方でも自動の行き先に代わって使われ (他のシートに同名が無くても)、空白なら自動になる。
    #[test]
    fn tag_dest_replaces_the_automatic_destination() {
        for style in [XrefStyle::Zone, XrefStyle::SheetName] {
            let (mut p, id) = dest_project(&["Motor"], style);
            tag_it(&mut p, id, &[("tag_dest", "External panel")]);
            let sid = p.sheets[0].id;
            assert_eq!(sheet_xrefs(&p, sid).get(&id).map(String::as_str), Some("External panel"));
            let (mut alone, id) = dest_project(&[], style);
            tag_it(&mut alone, id, &[("tag_dest", "Field")]);
            let sid = alone.sheets[0].id;
            assert_eq!(sheet_xrefs(&alone, sid).get(&id).map(String::as_str), Some("Field"));
            let (mut blank, id) = dest_project(&["Motor"], style);
            tag_it(&mut blank, id, &[("tag_dest", "  ")]);
            let sid = blank.sheets[0].id;
            let auto = if style == XrefStyle::Zone { "/2.B3" } else { "Motor" };
            assert_eq!(sheet_xrefs(&blank, sid).get(&id).map(String::as_str), Some(auto));
        }
    }

    /// Untagged labels keep the zone address in both styles, and a tag_dest on an untagged label is ignored.
    /// タグの無いラベルは、どちらの書き方でもゾーン住所のままで、タグの無いラベルの tag_dest は無視される。
    #[test]
    fn untagged_labels_keep_the_zone_address() {
        for style in [XrefStyle::Zone, XrefStyle::SheetName] {
            let (mut p, id) = dest_project(&["Motor"], style);
            let sid = p.sheets[0].id;
            let Some(Entity::NetLabel(l)) = p.sheet_mut(sid).unwrap().entities.get_mut(&id) else { panic!() };
            l.attrs.insert("tag_dest".into(), "Ignored".into());
            assert_eq!(sheet_xrefs(&p, sid).get(&id).map(String::as_str), Some("/2.B3"));
        }
    }

    /// The zone style never lists sheet names and gives measuring code no automatic destinations; the sheet-name style gives them by label name.
    /// ゾーン住所の書き方は寸法計算へ自動の行き先を渡さず、シート名の書き方はラベル名ごとに渡す。
    #[test]
    fn automatic_destinations_for_measuring_follow_the_style() {
        let (p, _) = dest_project(&["Motor"], XrefStyle::Zone);
        assert!(sheet_tag_dests(&p, p.sheets[0].id).is_empty());
        let (p, _) = dest_project(&["Motor"], XrefStyle::SheetName);
        assert_eq!(sheet_tag_dests(&p, p.sheets[0].id).get("PUMP").map(String::as_str), Some("Motor"));
    }

    /// A sheet set to no cross-references shows no address beside any of its labels, even when other sheets carry the same label name.
    /// 相互参照を出さない設定のシートでは、他のシートに同名のラベルがあっても、どのラベルの脇にも住所が出ない。
    #[test]
    fn a_sheet_without_cross_references_shows_no_label_address() {
        let (p, _) = dest_project(&["Motor", "Panel"], XrefStyle::None);
        assert!(sheet_xrefs(&p, p.sheets[0].id).is_empty());
    }

    /// On a sheet without cross-references a tagged label still shows the destination written in its own tag_dest, but never an automatic one.
    /// 相互参照を出さないシートでも、タグ付きラベルが自分の tag_dest に書いた行き先は出る。自動の行き先は出ない。
    #[test]
    fn no_cross_references_keeps_only_a_labels_own_destination() {
        let (mut p, id) = dest_project(&["Motor"], XrefStyle::None);
        tag_it(&mut p, id, &[("tag_dest", "External panel")]);
        let sid = p.sheets[0].id;
        assert_eq!(sheet_xrefs(&p, sid).get(&id).map(String::as_str), Some("External panel"));
        let (mut auto, id) = dest_project(&["Motor"], XrefStyle::None);
        tag_it(&mut auto, id, &[]);
        let sid = auto.sheets[0].id;
        assert!(sheet_xrefs(&auto, sid).is_empty());
        assert!(sheet_tag_dests(&auto, sid).is_empty());
    }

    /// Hiding cross-references on one sheet leaves the other sheets as they were: they still list that sheet's labels as destinations.
    /// あるシートで相互参照を出さなくしても、他のシートはそのまま。他のシートからは、そのシートのラベルを行き先として数える。
    #[test]
    fn hiding_cross_references_on_one_sheet_leaves_the_others_alone() {
        let (p, _) = dest_project(&["Motor"], XrefStyle::None);
        let other = p.sheets[1].id;
        assert_eq!(sheet_xrefs(&p, other).values().cloned().collect::<Vec<_>>(), vec!["/1.A1".to_string()]);
    }

    /// A sheet without cross-references gives no address to a designator that also sits on another sheet, while the other sheet still shows its address.
    /// 相互参照を出さないシートでは、別のシートにもある参照記号に住所が付かない。もう一方のシートには従来どおり付く。
    #[test]
    fn a_sheet_without_cross_references_shows_no_device_address() {
        let mut project = two_sheet_device_project("motor", "M1");
        project.sheets[0].xref_style = XrefStyle::None;
        let (s1, s2) = (project.sheets[0].id, project.sheets[1].id);
        assert!(sheet_device_xrefs(&project, s1).is_empty());
        assert_eq!(sheet_device_xrefs(&project, s2).len(), 1);
    }

    /// One view of U7 on each of two sheets, each with one wired pin leading to a label `SIG`.
    fn two_view_project(labels: [&str; 2]) -> Project {
        let mut project = Project::new("t");
        project.sheets.push(Sheet::new("Sheet2", PaperSize::A3, Orientation::Landscape));
        for (i, pins) in [r#"{"left":[{"no":"1","name":"A"}]}"#, r#"{"left":[{"no":"3","name":"C"}]}"#].into_iter().enumerate() {
            let view = crate::block::test_view("U7", "P24X", 100.0, 60.0, pins);
            let Entity::Symbol(inst) = &view else { unreachable!() };
            let def = crate::block::block_symbol(&inst.attrs).unwrap();
            let (_, pin_at) = crate::netlist::pin_positions(inst, &def).remove(0);
            let w = wire(&[(pin_at.x - 20.0, pin_at.y), (pin_at.x, pin_at.y)]);
            let l = label(labels[i], pin_at.x - 20.0, pin_at.y);
            for e in [view, w, l] {
                project.sheets[i].entities.insert(e.id(), e);
            }
        }
        project
    }

    /// Views of one reference on two sheets print no location text for each other, because they are one part drawn in pieces, not a repeated designator.
    /// 同じ参照記号の部分表示は、1つの部品を分けて描いたものであって参照記号の繰り返しではないので、お互いの場所の表記 (/2.B3 など) を出さない。
    #[test]
    fn views_show_no_location_text() {
        let project = two_view_project(["SIG", "SIG"]);
        let (s1, s2) = (project.sheets[0].id, project.sheets[1].id);
        assert!(sheet_device_xrefs(&project, s1).is_empty());
        assert!(sheet_device_xrefs(&project, s2).is_empty());
        assert!(device_xref_sites(&project, s1, "U7").is_empty());
    }

    /// The project netlist lists the pins of all views under the one shared reference, and nets joined by a label across sheets stay one net.
    /// プロジェクトのネットリストは、すべての部分表示のピンを共通の1つの参照記号の下に並べ、ラベルでシートをまたいでつながるネットは1つのままになる。
    #[test]
    fn the_project_netlist_joins_the_pins_of_all_views_under_one_reference() {
        let netlist = extract_netlist_project(&two_view_project(["SIG", "SIG"]));
        assert_eq!(netlist.nets.len(), 1, "{:?}", netlist.nets);
        let mut pins: Vec<String> = netlist.nets[0]
            .members
            .iter()
            .flat_map(|m| m.net.pins.iter().map(|p| format!("{}:{}", p.reference, p.pin)))
            .collect();
        pins.sort();
        assert_eq!(pins, vec!["U7:1", "U7:3"]);
        let apart = extract_netlist_project(&two_view_project(["SIG", "OTHER"]));
        assert_eq!(apart.nets.len(), 2);
    }

    /// [`two_sheet_project`] に、シート1の配置比較用の複製シートを足す。戻り値は複製の (プロジェクト, シートid, ラベルid)。
    fn two_sheet_project_with_copy() -> (Project, SheetId, EntityId) {
        let mut project = two_sheet_project();
        let mut copy = Sheet::new("案1", PaperSize::A3, Orientation::Landscape);
        copy.variant_of = Some(project.sheets[0].id);
        let name = label("24V_1", 20.0, 20.0);
        let label_id = name.id();
        for e in [wire(&[(20.0, 20.0), (60.0, 20.0)]), name] {
            copy.entities.insert(e.id(), e);
        }
        let copy_id = copy.id;
        project.sheets.push(copy);
        (project, copy_id, label_id)
    }

    /// The netlist of the whole project does not include a layout-comparison copy sheet.
    /// プロジェクト全体のネットリストには、配置比較用の複製シートは含まれない。
    #[test]
    fn the_project_netlist_skips_layout_comparison_copies() {
        let (project, ..) = two_sheet_project_with_copy();
        let nets = extract_netlist_project(&project).nets;
        assert_eq!(nets.len(), 1);
        assert_eq!(nets[0].members.len(), 2);
    }

    /// A label on a copy sheet is not listed as a second place of the same label.
    /// 複製シートのラベルは、同じラベルの所在として重ねて数えない。
    #[test]
    fn label_places_skip_layout_comparison_copies() {
        let (project, ..) = two_sheet_project_with_copy();
        assert_eq!(label_sites(&project)["24V_1"].len(), 2);
    }

    /// A copy sheet shows the same cross-references as its original, and never points back to the original.
    /// 複製シートには元のシートと同じ相手先が表示され、元のシートは相手先にならない。
    #[test]
    fn a_copy_sheet_shows_the_cross_references_of_its_original() {
        let (project, copy_id, label_id) = two_sheet_project_with_copy();
        let original = project.sheets[0].id;
        let expected = xref_addresses(&project, original, "24V_1");
        assert_eq!(expected.len(), 1);
        assert_eq!(xref_addresses(&project, copy_id, "24V_1"), expected);
        assert_eq!(sheet_xrefs(&project, copy_id)[&label_id], expected[0]);
        assert_eq!(dest_sheet_names(&project, copy_id, "24V_1"), vec!["Sheet2".to_string()]);
    }

    /// The cross-reference table writes a renumbered terminal with its new number.
    /// クロスリファレンス表では、端子番号を振り直した端子が新しい端子番号で書かれる。
    #[test]
    fn the_cross_reference_table_uses_renumbered_terminal_numbers() {
        let mut project = Project::new("t");
        let mut tb = symbol("terminal_block_3p", "TB1", 100.0, 50.0);
        let Entity::Symbol(s) = &mut tb else { unreachable!() };
        s.attrs.insert("terminal_numbers".into(), "11,12,13".into());
        let def = crate::symbol::resolve_symbol("terminal_block_3p").unwrap();
        let at = crate::netlist::pin_positions(s, &def).into_iter().find(|(no, _)| no == "1").unwrap().1;
        for e in [tb, wire(&[(at.x - 20.0, at.y), (at.x, at.y)])] {
            project.sheets[0].entities.insert(e.id(), e);
        }
        assert_eq!(xref_table_rows(&project)[0][2], "TB1:11");
    }

    /// Pins and wire numbers in the cross-reference table are listed in number order (R2 before R10, 2 before 10).
    /// クロスリファレンス表の接続先と線番は、番号の順に並ぶ (R2はR10より前、2は10より前)。
    #[test]
    fn the_cross_reference_table_lists_pins_and_numbers_in_number_order() {
        let mut project = Project::new("t");
        project.sheets.push(Sheet::new("2", PaperSize::A3, Orientation::Landscape));
        for (i, (reference, no)) in [("R10", "10"), ("R2", "2")].into_iter().enumerate() {
            let mut w = wire(&[(107.5, 50.0), (130.0, 50.0)]);
            if let Entity::Wire(w) = &mut w {
                w.net = Some(no.into());
            }
            for e in [symbol("resistor", reference, 100.0, 50.0), w, label("P24", 130.0, 50.0)] {
                project.sheets[i].entities.insert(e.id(), e);
            }
        }
        let rows = xref_table_rows(&project);
        assert_eq!((rows[0][1].as_str(), rows[0][2].as_str()), ("2, 10", "R2:2, R10:2"), "{rows:?}");
    }

    /// Places of one label are listed by zone column number, so column 2 comes before column 10.
    /// 同じラベルの所在は、ゾーンの列を数の大きさで比べて並ぶので、2列目は10列目より前になる。
    #[test]
    fn label_places_are_ordered_by_zone_number() {
        let mut project = two_sheet_project();
        project.sheets[1].zone_cols = 12;
        project.sheets[1].entities.clear();
        for x in [320.0, 50.0] {
            let l = label("24V_1", x, 20.0);
            project.sheets[1].entities.insert(l.id(), l);
        }
        assert_eq!(xref_text(&project, project.sheets[0].id, "24V_1").as_deref(), Some("/2.A2 /2.A10"));
    }

    /// Places of one label inside the same zone are listed from top to bottom, then from left to right, whatever internal ids they have.
    /// 同じゾーンにある同じラベルの所在は、内部のidに関係なく、上から下、同じ高さなら左から右の順に並ぶ。
    #[test]
    fn label_places_in_one_zone_are_ordered_by_position() {
        let mut project = Project::new("t");
        for (id, x, y) in [(1, 20.0, 30.0), (2, 40.0, 20.0), (3, 20.0, 20.0)] {
            let Entity::NetLabel(mut l) = label("P24", x, y) else { unreachable!() };
            l.id = Uuid::from_u128(id);
            project.sheets[0].entities.insert(l.id, Entity::NetLabel(l));
        }
        let ids: Vec<u128> = label_sites(&project)["P24"].iter().map(|s| s.label_id.as_u128()).collect();
        assert_eq!(ids, [3, 2, 1]);
    }

    /// Places of one device are ordered in the same way: by zone column number, then by position.
    /// 同じ参照記号の機器の所在も同じ順に並ぶ。ゾーンの列は数の大きさで、同じゾーンの中では位置で比べる。
    #[test]
    fn device_places_are_ordered_by_zone_number_and_position() {
        let mut project = Project::new("t");
        project.sheets[0].zone_cols = 12;
        for (id, x, y) in [(1, 320.0, 20.0), (2, 50.0, 30.0), (3, 50.0, 20.0)] {
            let Entity::Symbol(mut s) = symbol("motor", "M1", x, y) else { unreachable!() };
            s.id = Uuid::from_u128(id);
            project.sheets[0].entities.insert(s.id, Entity::Symbol(s));
        }
        let ids: Vec<u128> = device_sites(&project)["M1"].iter().map(|s| s.entity_id.as_u128()).collect();
        assert_eq!(ids, [3, 2, 1]);
    }

    /// In the project netlist, the label places of one net are also listed by zone column number, even when the net carries several label names.
    /// プロジェクト全体のネットリストでも、1つのネットのラベルの所在はゾーンの列を数の大きさで比べて並ぶ。ラベル名が複数あるネットでも同じ。
    #[test]
    fn net_places_are_ordered_by_zone_number_across_label_names() {
        let mut project = Project::new("t");
        project.sheets[0].zone_cols = 12;
        for e in [wire(&[(50.0, 20.0), (320.0, 20.0)]), label("B", 50.0, 20.0), label("A", 320.0, 20.0)] {
            project.sheets[0].entities.insert(e.id(), e);
        }
        let nets = extract_netlist_project(&project).nets;
        assert_eq!(nets.len(), 1);
        assert_eq!(nets[0].sites.iter().map(|s| s.zone.as_str()).collect::<Vec<_>>(), ["A2", "A10"]);
    }

    /// On a panel sheet at 1:5 the zone of a point is taken on the paper, not in real millimetres.
    /// 尺度1:5の盤レイアウトシートでは、点のゾーンは実寸ではなく用紙上の位置で決まる。
    #[test]
    fn zones_follow_the_scale_of_a_panel_sheet() {
        let mut sheet = Sheet::new_kind("P", crate::model::PaperSize::A3, crate::model::Orientation::Landscape, crate::model::SheetKind::Panel);
        let p = Point::new(150.0, 100.0);
        let at_one = zone_at(&sheet, p);
        sheet.scale = 5;
        assert_eq!(zone_at(&sheet, Point::new(750.0, 500.0)), at_one);
        assert_eq!(zone_at(&sheet, p), "A1");
    }
}
