//! KiCadインポート (spec §3.3)。`.kicad_sch`(S式)を本モデルへ変換する。
//!
//! v1の割り切り: ジオメトリ(座標mm・Y下向き)はそのまま、シンボルはlib_idマッピング表で
//! 対応付ける。KiCadと本ライブラリでピン形状が異なるため接続は崩れ得る(ERCで洗い出す運用)。

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum KicadError {
    #[error("S式の構文エラー (位置 {0}): {1}")]
    Syntax(usize, String),
    #[error("kicad_schではありません")]
    NotSchematic,
}

/// S式ノード。
#[derive(Debug, Clone, PartialEq)]
pub enum SExpr {
    /// 裸のアトム (例: kicad_sch, xy)。
    Sym(String),
    /// クォート文字列。
    Str(String),
    /// 数値。
    Num(f64),
    List(Vec<SExpr>),
}

impl SExpr {
    /// リストの先頭シンボル名 (例: `(wire ...)` → "wire")。
    pub fn name(&self) -> Option<&str> {
        match self {
            SExpr::List(items) => match items.first() {
                Some(SExpr::Sym(s)) => Some(s),
                _ => None,
            },
            _ => None,
        }
    }

    /// 子のうち `(name ...)` 形式のリストを全て返す。
    pub fn children<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a SExpr> + 'a {
        let items: &[SExpr] = match self {
            SExpr::List(items) => &items[1..],
            _ => &[],
        };
        items.iter().filter(move |e| e.name() == Some(name))
    }

    /// 子のうち最初の `(name ...)` を返す。
    pub fn child<'a>(&'a self, name: &'a str) -> Option<&'a SExpr> {
        self.children(name).next()
    }

    /// リストのn番目(先頭シンボルを除く)のアトムを文字列として返す。
    pub fn arg_str(&self, n: usize) -> Option<&str> {
        match self {
            SExpr::List(items) => match items.get(n + 1) {
                Some(SExpr::Str(s)) | Some(SExpr::Sym(s)) => Some(s),
                _ => None,
            },
            _ => None,
        }
    }

    /// リストのn番目(先頭シンボルを除く)を数値として返す。
    pub fn arg_num(&self, n: usize) -> Option<f64> {
        match self {
            SExpr::List(items) => match items.get(n + 1) {
                Some(SExpr::Num(v)) => Some(*v),
                _ => None,
            },
            _ => None,
        }
    }
}

/// S式1フォームをパースする (入力全体を消費すること)。
pub fn parse_sexpr(input: &str) -> Result<SExpr, KicadError> {
    let bytes = input.as_bytes();
    let mut pos = 0usize;
    let expr = parse_at(bytes, &mut pos)?;
    skip_ws(bytes, &mut pos);
    if pos != bytes.len() {
        return Err(KicadError::Syntax(pos, "末尾に余分な入力があります".into()));
    }
    Ok(expr)
}

fn skip_ws(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() && (bytes[*pos] as char).is_ascii_whitespace() {
        *pos += 1;
    }
}

fn parse_at(bytes: &[u8], pos: &mut usize) -> Result<SExpr, KicadError> {
    skip_ws(bytes, pos);
    match bytes.get(*pos) {
        None => Err(KicadError::Syntax(*pos, "入力が途中で終わっています".into())),
        Some(b'(') => {
            *pos += 1;
            let mut items = Vec::new();
            loop {
                skip_ws(bytes, pos);
                match bytes.get(*pos) {
                    None => {
                        return Err(KicadError::Syntax(*pos, "')' がありません".into()));
                    }
                    Some(b')') => {
                        *pos += 1;
                        return Ok(SExpr::List(items));
                    }
                    _ => items.push(parse_at(bytes, pos)?),
                }
            }
        }
        Some(b')') => Err(KicadError::Syntax(*pos, "対応しない ')'".into())),
        Some(b'"') => {
            *pos += 1;
            let mut out = String::new();
            loop {
                match bytes.get(*pos) {
                    None => {
                        return Err(KicadError::Syntax(*pos, "文字列が閉じていません".into()));
                    }
                    Some(b'"') => {
                        *pos += 1;
                        return Ok(SExpr::Str(out));
                    }
                    Some(b'\\') => {
                        *pos += 1;
                        match bytes.get(*pos) {
                            Some(b'n') => out.push('\n'),
                            Some(b't') => out.push('\t'),
                            Some(&c) => out.push(c as char),
                            None => {
                                return Err(KicadError::Syntax(
                                    *pos,
                                    "文字列が閉じていません".into(),
                                ));
                            }
                        }
                        *pos += 1;
                    }
                    Some(_) => {
                        // UTF-8マルチバイトをそのまま写す
                        let start = *pos;
                        let s = &bytes[start..];
                        let ch_len = utf8_len(s[0]);
                        let chunk = std::str::from_utf8(&s[..ch_len.min(s.len())])
                            .map_err(|_| KicadError::Syntax(*pos, "不正なUTF-8".into()))?;
                        out.push_str(chunk);
                        *pos += ch_len;
                    }
                }
            }
        }
        Some(_) => {
            let start = *pos;
            while *pos < bytes.len() {
                let c = bytes[*pos];
                if (c as char).is_ascii_whitespace() || c == b'(' || c == b')' || c == b'"' {
                    break;
                }
                *pos += 1;
            }
            let token = std::str::from_utf8(&bytes[start..*pos])
                .map_err(|_| KicadError::Syntax(start, "不正なUTF-8".into()))?;
            match token.parse::<f64>() {
                Ok(v) => Ok(SExpr::Num(v)),
                Err(_) => Ok(SExpr::Sym(token.to_string())),
            }
        }
    }
}

fn utf8_len(first: u8) -> usize {
    match first {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        _ => 4,
    }
}

/// インポート結果の要約。UI/CLIでユーザーへ報告する。
#[derive(Debug, Default, serde::Serialize, schemars::JsonSchema)]
pub struct ImportReport {
    pub symbols: usize,
    pub wires: usize,
    pub junctions: usize,
    pub labels: usize,
    pub texts: usize,
    /// 未対応lib_idでスキップしたシンボル (例: "Device:Q_NPN_BCE x2")。
    pub skipped: Vec<String>,
    pub warnings: Vec<String>,
    /// DXFの読み込みで**配線レイヤを1つも決められなかったとき**の、線分を持つレイヤ名。
    ///
    /// 「このレイヤで読み直す」をUI/CLIから出せるように機械可読で返す (警告文の解析を
    /// させない)。配線レイヤが決まったときとKiCadの読み込みでは空。
    #[serde(default)]
    pub layers: Vec<String>,
    /// KiCadの読み込みで取り込まなかった要素の種類と件数。DXFの読み込みでは空。
    #[serde(default)]
    pub skipped_items: Vec<SkippedItem>,
}

/// 取り込まなかった要素の種類1つ分。
#[derive(Debug, Clone, PartialEq, serde::Serialize, schemars::JsonSchema)]
pub struct SkippedItem {
    /// `.kicad_sch`の要素名 ([`UNSUPPORTED_ITEMS`]の1列目)。変えない。
    pub kind: &'static str,
    pub count: usize,
}

/// 取り込まない`.kicad_sch`の要素名と、利用者に見せる名前。
const UNSUPPORTED_ITEMS: [(&str, &str); 14] = [
    ("sheet", "階層シート"),
    ("bus", "バス"),
    ("bus_entry", "バスの引き込み線"),
    ("no_connect", "未接続マーク"),
    ("polyline", "折れ線"),
    ("rectangle", "矩形"),
    ("circle", "円"),
    ("arc", "円弧"),
    ("bezier", "ベジェ曲線"),
    ("text_box", "テキストボックス"),
    ("image", "画像"),
    ("table", "表"),
    ("netclass_flag", "ネットクラス指示"),
    ("rule_area", "ルールエリア"),
];

/// KiCadのlib_id → 本ライブラリのsymbol_id。動的シンボル(コネクタ・端子台)はNone側で処理。
fn map_lib_id(lib_id: &str) -> Option<&'static str> {
    let name = lib_id.split(':').nth(1).unwrap_or(lib_id);
    match name {
        "R" | "R_Small" | "R_US" | "R_Small_US" => Some("resistor"),
        "C" | "C_Small" | "C_Polarized" | "C_Polarized_Small" => Some("capacitor"),
        "D" | "D_Small" => Some("diode"),
        "LED" | "LED_Small" => Some("led"),
        "Fuse" | "Fuse_Small" | "Polyfuse" | "Polyfuse_Small" => Some("fuse"),
        "Lamp" => Some("lamp"),
        "Battery" | "Battery_Cell" => Some("battery"),
        "SW_SPST" | "SW_DIP_x01" => Some("switch_spst"),
        "SW_Push" => Some("pushbutton_no"),
        _ if lib_id.starts_with("Motor:") => Some("motor"),
        _ if lib_id.starts_with("Relay:") => Some("relay_coil"),
        _ => None,
    }
}

/// `Conn_01x03` / `Screw_Terminal_01x08` 等からピン数を読む。
fn pin_count_of(name: &str) -> Option<usize> {
    let idx = name.rfind("01x")?;
    let digits: String = name[idx + 3..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    let n: usize = digits.parse().ok()?;
    (1..=madake_base::symbol::DYNAMIC_PIN_MAX).contains(&n).then_some(n)
}

/// (at x y angle) を読む。
fn read_at(e: &SExpr) -> Option<(f64, f64, f64)> {
    let at = e.child("at")?;
    Some((at.arg_num(0)?, at.arg_num(1)?, at.arg_num(2).unwrap_or(0.0)))
}

/// 書き出したファイルの`generator`。
const GENERATOR: &str = "madakecad";
/// 書き出した版の後ろに付く目印。KiCadの向きの決まりで書いたファイルを表す。目印の無い
/// MadakeCADのファイルは、角度をMadakeCADの向き (時計回り) のまま書いていた頃のもの。
/// KiCadで保存し直したファイルは`generator`がKiCadの名前になるので、KiCadの決まりで読む。
const ORIENTATION_MARK: &str = "+orientation2";

/// 角度の決まり。
#[derive(Clone, Copy, Debug, PartialEq)]
enum Angles {
    /// KiCadが保存したファイル。
    Kicad,
    /// MadakeCADがKiCadの決まりで書いたファイル。
    Own,
    /// MadakeCADが自分の向きのまま書いていた頃のファイル。
    OwnOld,
}

fn angles_of(root: &SExpr) -> Angles {
    let is = |name: &'static str, test: fn(&str) -> bool| root.child(name).and_then(|g| g.arg_str(0)).is_some_and(test);
    match (is("generator", |g| g == GENERATOR), is("generator_version", |v| v.ends_with(ORIENTATION_MARK))) {
        (false, _) => Angles::Kicad,
        (true, true) => Angles::Own,
        (true, false) => Angles::OwnOld,
    }
}

/// KiCadの向き → 本モデルの (回転, ミラー)。
///
/// KiCadは反時計回りに回してから、`mirror y`で左右を、`mirror x`で上下を入れ替える。本モデルは
/// 左右を入れ替えてから時計回りに回す ([`madake_base::geometry::rotate_local`])。
fn from_kicad_orientation(angle: u16, mirror_x: bool, mirror_y: bool) -> (u16, bool) {
    let mirror = mirror_x != mirror_y;
    let turned = if mirror { angle } else { 360 - angle % 360 };
    ((turned + if mirror_x { 180 } else { 0 }) % 360, mirror)
}

/// 本モデルの向き → KiCadの角度 (ミラーは`mirror y`で書く)。[`from_kicad_orientation`]の逆。
fn kicad_angle(inst: &madake_base::model::SymbolInstance) -> u16 {
    let rotation = inst.rotation % 360;
    if inst.mirror { rotation } else { (360 - rotation) % 360 }
}

/// ファイルに埋め込まれた定義のピン: (番号, 名前, 位置)。定義が無ければNone。
fn library_pins(root: &SExpr, sym: &SExpr, lib_id: &str) -> Option<Vec<(String, String, madake_base::geometry::Point)>> {
    let name = sym.child("lib_name").and_then(|n| n.arg_str(0)).unwrap_or(lib_id);
    let lib = root.child("lib_symbols").and_then(|l| l.children("symbol").find(|s| s.arg_str(0) == Some(name)))?;
    let text = |pin: &SExpr, key: &str| match pin.child(key) {
        Some(SExpr::List(items)) => match items.get(1) {
            Some(SExpr::Num(n)) => n.to_string(),
            Some(SExpr::Str(s) | SExpr::Sym(s)) => s.clone(),
            _ => String::new(),
        },
        _ => String::new(),
    };
    // KiCadのライブラリの座標は上向きが正
    let pins = lib
        .children("symbol")
        .chain([lib])
        .flat_map(|unit| unit.children("pin"))
        .filter_map(|pin| {
            read_at(pin).map(|(x, y, _)| (text(pin, "number"), text(pin, "name"), madake_base::geometry::Point::new(x, -y)))
        })
        .collect();
    Some(pins)
}

/// 自前の書き出しのシンボルのピンに付いている番号: (シンボルのピン番号, ファイルの番号)。
/// KiCadで保存し直すとピンの並びは変わり得るので、埋め込まれた定義のピンの位置で対応付ける。
fn file_numbers(root: &SExpr, sym: &SExpr, lib_id: &str, def: &madake_base::symbol::SymbolDef) -> Vec<(String, String)> {
    let theirs = library_pins(root, sym, lib_id).unwrap_or_default();
    def.pins
        .iter()
        .filter_map(|p| {
            let found = theirs.iter().find(|t| madake_base::netlist::same_point(&t.2, &p.at))?;
            Some((p.number.clone(), found.0.clone()))
        })
        .collect()
}

/// 同じ部品でも、KiCadのライブラリと本ライブラリでは図形の基準の向きが違うことがある (抵抗器はKiCadでは縦、
/// 本ライブラリでは横)。ファイルに埋め込まれた定義のピンの位置に合う (回転, ミラー) を返す。
/// ピンは名前がそろっていれば名前で (ダイオードはピン番号と極の対応が違う)、無ければ番号で対応付ける。
fn library_orientation(root: &SExpr, sym: &SExpr, lib_id: &str, def: &madake_base::symbol::SymbolDef) -> (u16, bool) {
    use madake_base::geometry::{rotate_local, Point};
    let Some(theirs) = library_pins(root, sym, lib_id) else {
        return (0, false);
    };
    let by_name = def.pins.iter().all(|p| !p.name.is_empty() && theirs.iter().any(|t| t.1 == p.name));
    let pairs: Vec<(Point, Point)> = def
        .pins
        .iter()
        .flat_map(|p| theirs.iter().filter(move |t| if by_name { t.1 == p.name } else { t.0 == p.number }).map(|t| (p.at, t.2)))
        .collect();
    let score = |(rotation, mirror): (u16, bool)| -> f64 {
        pairs.iter().map(|(ours, theirs)| { let p = rotate_local(*ours, rotation, mirror); p.x * theirs.x + p.y * theirs.y }).sum()
    };
    let mut best = (0, false);
    for candidate in [(90, false), (180, false), (270, false), (0, true), (90, true), (180, true), (270, true)] {
        if score(candidate) > score(best) + 1e-6 {
            best = candidate;
        }
    }
    best
}

/// ユニット番号の属性は、同じ参照記号に2つ以上のユニットがある部品にだけ残す。
fn keep_shared_units(sheet: &mut madake_base::model::Sheet) {
    use madake_base::model::Entity;
    let mut units: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> = Default::default();
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        if let Some(unit) = s.attrs.get(madake_base::block::UNIT_ATTR) {
            units.entry(s.reference.clone()).or_default().insert(unit.clone());
        }
    }
    for e in sheet.entities.values_mut() {
        let Entity::Symbol(s) = e else { continue };
        if units.get(&s.reference).is_none_or(|u| u.len() < 2) {
            s.attrs.remove(madake_base::block::UNIT_ATTR);
        }
    }
}

/// `.kicad_sch`の中身をProjectへ変換する。
pub fn import_kicad_sch(
    input: &str,
    project_name: &str,
) -> Result<(madake_base::model::Project, ImportReport), KicadError> {
    use madake_base::geometry::Point;
    use madake_base::model::*;
    use uuid::Uuid;

    let root = parse_sexpr(input)?;
    if root.name() != Some("kicad_sch") {
        return Err(KicadError::NotSchematic);
    }
    let mut report = ImportReport::default();
    let angles = angles_of(&root);

    // 用紙: (paper "A3") または (paper "A4" portrait)
    let (size, orientation) = match root.child("paper") {
        Some(paper) => {
            let size = match paper.arg_str(0) {
                Some("A4") => PaperSize::A4,
                Some("A3") => PaperSize::A3,
                Some("A2") => PaperSize::A2,
                Some("A1") => PaperSize::A1,
                Some("A0") => PaperSize::A0,
                other => {
                    report.warnings.push(format!(
                        "未対応の用紙サイズ {:?} のためA3にしました",
                        other.unwrap_or("?")
                    ));
                    PaperSize::A3
                }
            };
            let portrait = matches!(paper.arg_str(1), Some("portrait"));
            (
                size,
                if portrait { Orientation::Portrait } else { Orientation::Landscape },
            )
        }
        None => (PaperSize::A3, Orientation::Landscape),
    };
    let mut sheet = Sheet::new(project_name, size, orientation);

    if let Some(tb) = root.child("title_block") {
        let get = |name: &str| tb.child(name).and_then(|c| c.arg_str(0)).unwrap_or("").to_string();
        sheet.title_block.title = get("title");
        sheet.title_block.date = get("date");
        sheet.title_block.rev = get("rev");
        sheet.title_block.company = get("company");
    }

    let push = |sheet: &mut Sheet, e: Entity| {
        sheet.entities.insert(e.id(), e);
    };

    // ワイヤ
    for wire in root.children("wire") {
        let Some(pts) = wire.child("pts") else { continue };
        let points: Vec<Point> = pts
            .children("xy")
            .filter_map(|xy| Some(Point::new(xy.arg_num(0)?, xy.arg_num(1)?)))
            .collect();
        if points.len() < 2 {
            continue;
        }
        push(
            &mut sheet,
            Entity::Wire(Wire {
                dashed: wire.child("stroke").and_then(|s| s.child("type")).and_then(|t| t.arg_str(0)) == Some("dash"),
                weight_mm: wire
                    .child("stroke")
                    .and_then(|s| s.child("width"))
                    .and_then(|w| w.arg_num(0))
                    .filter(|w| *w >= madake_base::model::MIN_WIRE_WEIGHT_MM && *w <= madake_base::model::MAX_WIRE_OWN_WEIGHT_MM),
                id: Uuid::new_v4(),
                points,
                color: "black".into(),
                sq: 0.0,
                length_m: None,
                length_source: Default::default(),
                part_no: None,
                net: None,
                net_fixed: false,
                number: None,
                net_name: None,
            }),
        );
        report.wires += 1;
    }
    // ジャンクション
    for j in root.children("junction") {
        let Some((x, y, _)) = read_at(j) else { continue };
        push(
            &mut sheet,
            Entity::Junction(Junction {
                id: Uuid::new_v4(),
                at: Point::new(x, y),
            }),
        );
        report.junctions += 1;
    }
    // ラベル (local/global/hierarchical) → NetLabel
    for kind in ["label", "global_label", "hierarchical_label"] {
        for l in root.children(kind) {
            let (Some(name), Some((x, y, angle))) = (l.arg_str(0), read_at(l)) else { continue };
            push(
                &mut sheet,
                Entity::NetLabel(NetLabel {
                    id: Uuid::new_v4(),
                    at: Point::new(x, y),
                    name: name.to_string(),
                    rotation: (angle.rem_euclid(360.0) as u16) % 360,
                    attrs: Default::default(),
                }),
            );
            report.labels += 1;
        }
    }
    // テキスト
    for t in root.children("text") {
        let (Some(text), Some((x, y, angle))) = (t.arg_str(0), read_at(t)) else { continue };
        let angle = (angle.rem_euclid(360.0) as u16) % 360;
        let height = t
            .child("effects")
            .and_then(|e| e.child("font"))
            .and_then(|f| f.child("size"))
            .and_then(|s| s.arg_num(0))
            .unwrap_or(2.5);
        push(
            &mut sheet,
            Entity::Text(TextEntity {
                id: Uuid::new_v4(),
                at: Point::new(x, y),
                text: text.to_string(),
                height,
                rotation: if angles == Angles::OwnOld { angle } else { from_kicad_text_angle(t, angle, angles == Angles::Own) },
                anchor: madake_base::model::TextAnchor::Start,
                color: None,
                bold: false,
            leader_to: None,
            spacing: None,
            stretch: None,
            }),
        );
        report.texts += 1;
    }
    // シンボル
    // 自前の書き出しのシンボルの、ピンに書かれた番号
    let mut file_terminals: std::collections::BTreeMap<Uuid, Vec<(String, String)>> = Default::default();
    let mut skipped: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for sym in root.children("symbol") {
        let Some(lib_id) = sym.child("lib_id").and_then(|l| l.arg_str(0)) else { continue };
        let Some((x, y, angle)) = read_at(sym) else { continue };
        let prop = |name: &str| -> String {
            sym.children("property")
                .find(|p| p.arg_str(0) == Some(name))
                .and_then(|p| p.arg_str(1))
                .unwrap_or("")
                .to_string()
        };
        // 電源シンボル: GND系はNetLabel "GND"、その他はValue名のNetLabel (KiCadの電位定義に相当)
        if lib_id.starts_with("power:") {
            let name = if lib_id["power:".len()..].starts_with("GND") {
                "GND".to_string()
            } else {
                let v = prop("Value");
                if v.is_empty() { lib_id["power:".len()..].to_string() } else { v }
            };
            push(
                &mut sheet,
                Entity::NetLabel(NetLabel {
                    id: Uuid::new_v4(),
                    at: Point::new(x, y),
                    name,
                    rotation: 0,
                    attrs: Default::default(),
                }),
            );
            report.labels += 1;
            continue;
        }
        // lib_id → symbol_id (自前エクスポートの"MadakeCAD:<id>" → 静的マッピング → コネクタ/端子台の動的ID)
        let own_id = lib_id.strip_prefix(EXPORT_LIB).and_then(|id| {
            let id = own_symbol_id(id);
            if madake_base::block::is_block_export_id(id) {
                Some(madake_base::block::BLOCK_SYMBOL_ID.to_string())
            } else {
                madake_base::symbol::resolve_symbol(id).is_some().then(|| id.to_string())
            }
        });
        let symbol_id: Option<String> = match own_id.as_deref().or_else(|| map_lib_id(lib_id)) {
            Some(id) => Some(id.to_string()),
            None => {
                let name = lib_id.split(':').nth(1).unwrap_or(lib_id);
                pin_count_of(name).map(|n| {
                    if name.contains("Screw_Terminal") || name.contains("TerminalBlock") {
                        format!("terminal_block_{n}p")
                    } else {
                        format!("connector_{n}p")
                    }
                })
            }
        };
        let Some(symbol_id) = symbol_id else {
            *skipped.entry(lib_id.to_string()).or_insert(0) += 1;
            continue;
        };
        let rotation = angle.rem_euclid(360.0) as u16;
        let rotation = if rotation % 90 == 0 {
            rotation % 360
        } else {
            report
                .warnings
                .push(format!("{lib_id}: 回転角 {angle} を0度に丸めました"));
            0
        };
        let mirrored = |axis: &str| {
            sym.children("mirror").any(|m| matches!(m, SExpr::List(items) if items.iter().skip(1).any(|a| *a == SExpr::Sym(axis.to_string()))))
        };
        let (rotation, mirror) = if angles == Angles::OwnOld {
            (rotation, sym.child("mirror").is_some())
        } else {
            from_kicad_orientation(rotation, mirrored("x"), mirrored("y"))
        };
        let (rotation, mirror) = match madake_base::symbol::resolve_symbol(&symbol_id).filter(|_| own_id.is_none()) {
            Some(def) => {
                let (base, flip) = library_orientation(&root, sym, lib_id, &def);
                ((rotation + if mirror { 360 - base } else { base }) % 360, mirror != flip)
            }
            None => (rotation, mirror),
        };
        let mut attrs = std::collections::BTreeMap::new();
        if symbol_id == madake_base::block::BLOCK_SYMBOL_ID {
            let opt = |n: &str| Some(prop(n)).filter(|v| !v.is_empty());
            match madake_base::block::imported_block_attrs(
                opt("block_pins").as_deref(),
                opt("block_size").as_deref(),
                opt("block_pitch").as_deref(),
                opt("block_numbers").as_deref(),
                opt("block_caption").as_deref(),
                opt("block_leads").as_deref(),
                opt("block_pin_text").as_deref(),
                opt("block_view").as_deref(),
                opt("block_number_align").as_deref(),
            ) {
                Some(a) => attrs = a,
                None => report
                    .warnings
                    .push(format!("{}: {}", prop("Reference"), madake_base::block::BLOCK_UNREADABLE_WARNING)),
            }
        }
        let (terminals, function) =
            madake_base::device_function::imported_terminals(&symbol_id, |name| Some(prop(name)));
        attrs.extend(terminals);
        // リレーのコイルと接点は、ユニットでなくても1台にまとまる
        let unit = sym.child("unit").and_then(|u| u.arg_num(0));
        if let Some(unit) = unit.filter(|_| madake_base::relay_xref::relay_role(&symbol_id).is_none()) {
            attrs.insert(madake_base::block::UNIT_ATTR.to_string(), unit.to_string());
        }
        let entity_id = Uuid::new_v4();
        if own_id.is_some() && madake_base::device_function::has_terminals(&symbol_id) {
            if let Some(def) = madake_base::symbol::resolve_symbol(&symbol_id) {
                file_terminals.insert(entity_id, file_numbers(&root, sym, lib_id, &def));
            }
        }
        push(
            &mut sheet,
            Entity::Symbol(SymbolInstance {
                device: None,
                function,
                id: entity_id,
                symbol_id,
                at: Point::new(x, y),
                rotation,
                mirror,
                reference: prop("Reference"),
                value: prop("Value"),
                attrs,
            }),
        );
        report.symbols += 1;
    }
    for (lib_id, count) in skipped {
        report.skipped.push(format!("{lib_id} x{count}"));
    }
    if !report.skipped.is_empty() {
        report.warnings.push(
            "未対応シンボルはスキップしました。手動で置き直してください".into(),
        );
    }
    report.warnings.push(
        "KiCadと本ライブラリでピン形状が異なるため、接続は検証(ERC)で確認してください".into(),
    );

    keep_shared_units(&mut sheet);
    let mut project = Project::new(project_name);
    project.sheets = vec![sheet];
    // 読み込んだ後の番号がファイルと違うときだけ、機器表を作ってファイルの番号を残す
    if !file_terminals.is_empty() {
        let mut kept = project.clone();
        madake_base::device_table::normalize(&mut kept);
        let before = kept.clone();
        madake_base::device_function::keep_terminals(&mut kept, &file_terminals);
        if serde_json::to_value(&kept).ok() != serde_json::to_value(&before).ok() {
            project = kept;
        }
    }
    // 取り込まない要素は黙って落とさず、種類と件数を返す (画面とCLIには警告として出る)
    let mut names = Vec::new();
    for (kind, name) in UNSUPPORTED_ITEMS {
        let count = root.children(kind).count();
        if count > 0 {
            report.skipped_items.push(SkippedItem { kind, count });
            names.push(format!("{name} {count}件"));
        }
    }
    if !names.is_empty() {
        report.warnings.push(format!("読み込まなかった要素: {}", names.join("、")));
    }
    Ok((project, report))
}


// ---------------------------------------------------------------------------
// エクスポート (.kicad_sch)
// ---------------------------------------------------------------------------

use madake_base::model::{Entity, Orientation, PaperSize, Sheet, SymbolInstance, TextAnchor};
use madake_base::symbol::SymbolDef;

/// エクスポート時のライブラリ名接頭辞。`MadakeCAD:relay_coil` のようにsymbol_idをそのまま使う。
/// インポーターはこの接頭辞を見て同じsymbol_idへ戻す (往復で図形が変わらない)。
pub const EXPORT_LIB: &str = "MadakeCAD:";

/// KiCadのファイル形式バージョン (KiCad 9)。
const KICAD_VERSION: &str = "20250114";

/// S式の文字列リテラル (引用符・バックスラッシュ・改行をエスケープ)。
fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// 書き出す要素の座標を用紙上の位置にしたシート ([`Sheet::to_paper`])。尺度1:1ではそのまま借りる。
fn on_paper(sheet: &Sheet) -> std::borrow::Cow<'_, Sheet> {
    if sheet.scale_factor() == 1.0 {
        return std::borrow::Cow::Borrowed(sheet);
    }
    let mut moved = sheet.clone();
    for e in moved.entities.values_mut() {
        match e {
            Entity::Symbol(s) => s.at = sheet.to_paper(s.at),
            Entity::Junction(j) => j.at = sheet.to_paper(j.at),
            Entity::NetLabel(l) => l.at = sheet.to_paper(l.at),
            Entity::Text(t) => t.at = sheet.to_paper(t.at),
            Entity::Wire(w) => w.points.iter_mut().for_each(|p| *p = sheet.to_paper(*p)),
            Entity::Harness(h) => h.points.iter_mut().for_each(|p| *p = sheet.to_paper(*p)),
            // 盤レイアウトの要素と図形は書き出さない
            _ => {}
        }
    }
    std::borrow::Cow::Owned(moved)
}

/// 数値 (末尾の0を落とした最大4桁小数)。
fn num(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

fn xy(p: madake_base::geometry::Point) -> String {
    format!("(xy {} {})", num(p.x), num(p.y))
}

/// ライブラリシンボルの座標系 (KiCadはY上向き) へ: yを反転する。
fn lib_pt(p: madake_base::geometry::Point) -> String {
    format!("{} {}", num(p.x), num(-p.y))
}

fn stroke(width: f64, dashed: bool) -> String {
    format!(
        "(stroke (width {}) (type {}))",
        num(width),
        if dashed { "dash" } else { "default" }
    )
}

/// ピンの向き: KiCadの角度はピン線が接続点から本体へ伸びる向き (配線が出る向きの逆)。
fn pin_angle(dir: madake_base::symbol::PinDir) -> u16 {
    use madake_base::symbol::PinDir;
    match dir {
        PinDir::Right => 180,
        PinDir::Left => 0,
        PinDir::Up => 270,
        PinDir::Down => 90,
    }
}

/// ライブラリシンボル定義 (図形+ピン) を書く。
fn write_lib_symbol(out: &mut String, def: &SymbolDef) {
    use madake_base::symbol::Primitive;
    let name = format!("{EXPORT_LIB}{}", def.id);
    out.push_str(&format!(
        "    (symbol {} (pin_numbers hide) (pin_names hide) (exclude_from_sim no) (in_bom yes) (on_board yes)\n",
        esc(&name)
    ));
    out.push_str(&format!(
        "      (property \"Reference\" {} (at 0 0 0) (effects (font (size 1.27 1.27))))\n",
        esc(&def.ref_prefix)
    ));
    out.push_str(&format!(
        "      (property \"Value\" {} (at 0 0 0) (effects (font (size 1.27 1.27))))\n",
        esc(&def.name)
    ));
    // 図形ユニット
    out.push_str(&format!("      (symbol {}\n", esc(&format!("{}_0_1", def.id))));
    for prim in &def.primitives {
        match prim {
            Primitive::Line { pts } => {
                let pts: Vec<String> = pts.iter().map(|p| format!("(xy {})", lib_pt(*p))).collect();
                out.push_str(&format!(
                    "        (polyline (pts {}) {} (fill (type none)))\n",
                    pts.join(" "),
                    stroke(0.254, false)
                ));
            }
            Primitive::Circle { center, r, filled } => out.push_str(&format!(
                "        (circle (center {}) (radius {}) {} (fill (type {})))\n",
                lib_pt(*center),
                num(*r),
                stroke(0.254, false),
                if *filled { "outline" } else { "none" }
            )),
            Primitive::Arc { center, r, start_deg, end_deg } => {
                // 用紙座標(Y下向き)で始点・中点・終点を取り、Y反転してKiCadの3点弧にする
                let mid_deg = start_deg + (end_deg - start_deg) / 2.0;
                let at = |deg: f64| {
                    let (s, c) = deg.to_radians().sin_cos();
                    madake_base::geometry::Point::new(center.x + r * c, center.y + r * s)
                };
                out.push_str(&format!(
                    "        (arc (start {}) (mid {}) (end {}) {} (fill (type none)))\n",
                    lib_pt(at(*start_deg)),
                    lib_pt(at(mid_deg)),
                    lib_pt(at(*end_deg)),
                    stroke(0.254, false)
                ));
            }
            Primitive::Rect { p1, p2, filled } => out.push_str(&format!(
                "        (rectangle (start {}) (end {}) {} (fill (type {})))\n",
                lib_pt(*p1),
                lib_pt(*p2),
                stroke(0.254, false),
                if *filled { "outline" } else { "none" }
            )),
            Primitive::Text { at, text, height, .. } => out.push_str(&format!(
                "        (text {} (at {} 0) (effects (font (size {} {}))))\n",
                esc(text),
                lib_pt(*at),
                num(*height),
                num(*height)
            )),
        }
    }
    out.push_str("      )\n");
    // ピンユニット (長さ0: 接続点=ピン位置)
    out.push_str(&format!("      (symbol {}\n", esc(&format!("{}_1_1", def.id))));
    for pin in &def.pins {
        out.push_str(&format!(
            "        (pin passive line (at {} {}) (length 0) (name {} (effects (font (size 1.27 1.27)))) (number {} (effects (font (size 1.27 1.27)))))\n",
            lib_pt(pin.at),
            pin_angle(pin.dir),
            esc(&pin.name),
            esc(&pin.number)
        ));
    }
    out.push_str("      )\n");
    out.push_str("    )\n");
}

/// シートをKiCad回路図 (`.kicad_sch`、KiCad 9形式) の文字列にする。
///
/// - 尺度のある盤レイアウトシートは、座標を用紙上の位置に直して書く (KiCadのページは用紙の大きさなので)。
///   文字の高さは保存値が用紙上の大きさなので、そのまま書く
/// - 用紙・表題欄・配線 (ポリラインは2点ずつのwireに分割)・ジャンクション・ネットラベル・注記を書く
/// - シンボルは `MadakeCAD:<symbol_id>` として図形とピンをファイル内の`lib_symbols`へ埋め込む
///   (KiCad側にライブラリが無くてもそのまま開ける)。参照記号・型番はReference/Valueプロパティ
/// - 線番はKiCadに無いので、そのネットの最長セグメント上の**ラベル**にする (ネット名として残る)
/// - ハーネス境界は破線の多角形と名前の注記にする (KiCadでは図形扱い)
/// - 回転・ミラーはインポートと同じ規則で書くので、往復で配置が変わらない
///
/// 戻り値は文字列と書き出し内訳 ([`madake_base::io::ExportReport`])。図形・電線品番凡例・盤
/// レイアウトは出さないが、**何を出さなかったかを内訳で返す**のでUI/CLIが黙らない
/// (DXFは同じ型でこれらを出す: [`crate::dxf::sheet_to_dxf`])。
pub fn export_kicad_sch(
    sheet: &Sheet,
    symbols: &[SymbolDef],
) -> (String, madake_base::io::ExportReport) {
    write_kicad_sch(sheet, symbols, &Default::default(), &[], &Default::default())
}

/// プロジェクトの中の1シートを書き出す。接点とコイルのピン番号は、機器の機能の端子番号になる。
/// シートが無ければNone。
pub fn export_project_kicad_sch(
    project: &madake_base::Project,
    sheet_id: madake_base::SheetId,
    symbols: &[SymbolDef],
) -> Option<(String, madake_base::io::ExportReport)> {
    let sheet = madake_base::number_table::printed_sheet(project, project.sheet(sheet_id)?);
    let marks = madake_base::strip_drawing::jumper_marks_with_bars(project, sheet_id);
    let drawn_items = madake_base::label_place::Drawn::of_project(project, sheet_id).to_paper(&sheet);
    Some(write_kicad_sch(&sheet, symbols, &project.devices, &marks, &drawn_items))
}

/// 端子番号を持つシンボルの定義の目印。読み込みでは外して元のシンボルにする。
const TERMINAL_SUFFIX: &str = "__t";

/// 自前の書き出しの定義の名前から、元のシンボルのid。
fn own_symbol_id(id: &str) -> &str {
    match id.rsplit_once(TERMINAL_SUFFIX) {
        Some((base, _)) if madake_base::device_function::has_terminals(base) => base,
        _ => id,
    }
}

/// 端子番号を持つシンボルは、ピン番号を端子番号にした別名の定義を使う。
fn with_terminals<'a>(
    inst: &madake_base::model::SymbolInstance,
    def: std::borrow::Cow<'a, SymbolDef>,
    devices: &madake_base::device_function::Devices,
) -> std::borrow::Cow<'a, SymbolDef> {
    let Some(labels) = madake_base::device_function::pin_labels(devices, inst) else {
        return def;
    };
    if labels.iter().all(|(raw, label)| raw == label) {
        return def;
    }
    let mut own = def.into_owned();
    for pin in &mut own.pins {
        if let Some((_, label)) = labels.iter().find(|(raw, _)| *raw == pin.number) {
            pin.number = label.clone();
        }
    }
    // lib_idに使えない文字は文字コードにする。違う端子番号が同じ名前になると、別の接点のピン番号で書かれる
    let mut suffix = String::new();
    for (i, (_, label)) in labels.iter().enumerate() {
        if i > 0 {
            suffix.push('_');
        }
        for c in label.chars() {
            if c.is_ascii_alphanumeric() {
                suffix.push(c);
            } else {
                suffix.push_str(&format!("-{:x}-", c as u32));
            }
        }
    }
    own.id = format!("{}{TERMINAL_SUFFIX}{suffix}", own.id);
    std::borrow::Cow::Owned(own)
}

/// 注記の角度と寄せ方。KiCadの文字は下から上か左から右へだけ読めるので、90度 (上から下) と180度の注記は、
/// 同じ範囲を占める読める向きで書く。
fn text_angle(rotation: u16) -> (u16, &'static str) {
    match rotation % 360 {
        90 => (90, "right top"),
        180 => (0, "right top"),
        270 => (90, "left bottom"),
        _ => (0, "left bottom"),
    }
}

/// [`text_angle`]の逆。KiCadは270度の文字も90度と同じ向きに、180度の文字も0度と同じ向きに描く。
/// 読めない向きへ戻すのは、自分で書いたファイルだけ。
fn from_kicad_text_angle(text: &SExpr, angle: u16, own_file: bool) -> u16 {
    let justify = text.child("effects").and_then(|e| e.child("justify"));
    let own = own_file && justify.is_some_and(|j| (j.arg_str(0), j.arg_str(1)) == (Some("right"), Some("top")));
    match (matches!(angle, 90 | 270), own) {
        (true, false) => 270,
        (true, true) => 90,
        (false, true) => 180,
        (false, false) => 0,
    }
}

/// シンボルの文字の角度。KiCadは文字をシンボルと一緒に回すので、90度・270度のシンボルでは90度にして横書きにする。
fn property_angle(inst: &SymbolInstance) -> i32 {
    if inst.rotation.rem_euclid(180) == 90 {
        90
    } else {
        0
    }
}

/// シンボルの文字の寄せ方。KiCadは寄せ方もシンボルと一緒に回し、裏返すので、図面で左右が入れ替わる向きでは逆にする。
fn property_justify(inst: &SymbolInstance, anchor: TextAnchor) -> &'static str {
    // KiCadは反時計回りに回してから裏返す。横書きの文字が右から左へ進むことになる向きだけ、左右が入れ替わる
    let flipped = inst.mirror != matches!(kicad_angle(inst), 90 | 180);
    match (anchor, flipped) {
        (TextAnchor::Middle, _) => "",
        (TextAnchor::Start, false) | (TextAnchor::End, true) => " (justify left)",
        (TextAnchor::End, false) | (TextAnchor::Start, true) => " (justify right)",
    }
}

/// 動かした線番のラベルを付ける配線の上の点、角度、寄せ方。文字の並びが図面での向きと範囲にそろうようにする。
/// 縦に沿わせた文字は点から上へ、縦の線の左に置く文字は点から左へ書く。
fn label_on_wire(t: &madake_base::label_place::WireText) -> (madake_base::Point, i32, &'static str) {
    let (a, b) = t.on_segment;
    let at = madake_base::Point::new;
    if t.place.turned {
        let half = (t.rect.max.y - t.rect.min.y) / 2.0;
        return (at(t.on.x, (t.on.y + half).min(a.y.max(b.y))), 90, "left");
    }
    match t.place.anchor {
        madake_base::model::TextAnchor::Start => (t.on, 0, "left"),
        madake_base::model::TextAnchor::End => (t.on, 180, "right"),
        madake_base::model::TextAnchor::Middle => {
            let half = (t.rect.max.x - t.rect.min.x) / 2.0;
            let level = (a.y - b.y).abs() < 1e-9;
            (if level { at((t.on.x - half).max(a.x.min(b.x)), t.on.y) } else { t.on }, 0, "left")
        }
    }
}

fn write_kicad_sch(
    sheet: &Sheet,
    symbols: &[SymbolDef],
    devices: &madake_base::device_function::Devices,
    jumper_marks: &[madake_base::strip_drawing::JumperMark],
    drawn_items: &madake_base::label_place::Drawn,
) -> (String, madake_base::io::ExportReport) {
    use std::collections::BTreeMap;

    // つながりは実寸のシートで調べ、書く位置だけ用紙上に直す
    let real = sheet;
    let placed = on_paper(sheet);
    let sheet: &Sheet = &placed;
    // 配線と重なるので動かした文字の置き場所 (図面と同じ規則)
    let places = madake_base::label_place::label_places(sheet, symbols, drawn_items);
    let mut report = madake_base::io::ExportReport::default();
    let mut out = String::new();
    out.push_str(&format!(
        "(kicad_sch (version {KICAD_VERSION}) (generator \"{GENERATOR}\") (generator_version \"{}{ORIENTATION_MARK}\")\n",
        env!("CARGO_PKG_VERSION")
    ));
    out.push_str(&format!("  (uuid {})\n", esc(&sheet.id.to_string())));
    let size = match sheet.size {
        PaperSize::A4 => "A4",
        PaperSize::A3 => "A3",
        PaperSize::A2 => "A2",
        PaperSize::A1 => "A1",
        PaperSize::A0 => "A0",
    };
    match sheet.orientation {
        Orientation::Landscape => out.push_str(&format!("  (paper {})\n", esc(size))),
        Orientation::Portrait => out.push_str(&format!("  (paper {} portrait)\n", esc(size))),
    }
    let tb = &sheet.title_block;
    out.push_str("  (title_block\n");
    out.push_str(&format!("    (title {})\n", esc(&tb.title)));
    out.push_str(&format!("    (date {})\n", esc(&tb.date)));
    out.push_str(&format!("    (rev {})\n", esc(&madake_base::svg::effective_rev(sheet))));
    out.push_str(&format!("    (company {})\n", esc(&tb.company)));
    out.push_str("  )\n");

    // 出すのは**回路図の電気要素だけ**。盤レイアウトの4種と凡例表は、KiCadの回路図
    // (.kicad_sch) に対応するものが無いので**意図して出さない** (盤レイアウトはKiCadの
    // PCBではなく製造図面なので、変換すると意味が壊れる)。図形 ([`Entity::Shape`]) と
    // 電線品番凡例 ([`Entity::WireLegend`]) も回路図の図形では表しにくいので出さない。
    // **どれも黙って落とさず、種別と件数を`report.skipped`で返す** (汎用の2D形式である
    // DXFはこれらを出す: [`crate::dxf::sheet_to_dxf`])。
    {
        let mut not_exported: BTreeMap<&str, usize> = BTreeMap::new();
        for e in sheet.entities.values() {
            let kind = match e {
                Entity::Shape(_) => "shape",
                Entity::WireLegend(_) => "wire_legend",
                Entity::PanelOutline(_) => "panel_outline",
                Entity::DinRail(_) => "din_rail",
                Entity::Duct(_) => "duct",
                Entity::Footprint(_) => "footprint",
                Entity::PanelLegend(_) => "panel_legend",
                Entity::Cable(_) => "cable",
                Entity::Nameplate(_) => "nameplate",
                Entity::Dimension(_) => "dimension",
                _ => continue,
            };
            *not_exported.entry(kind).or_insert(0) += 1;
        }
        for (kind, count) in not_exported {
            report.skip(
                kind,
                count,
                sheet.lang.pick("KiCadの回路図に対応するものが無い (DXFなら書き出せる)", "KiCad schematics have no equivalent (DXF can export it)"),
            );
        }
    }
    // 使われているシンボル定義だけを埋め込む (id順で決定的)
    // ブロックは形ごとに別名の定義 (見本の箱だけ従来の`block`)。同じ形は1つを共有する
    let index = madake_base::symbol::DefIndex::new(symbols);
    let mut used: BTreeMap<String, std::borrow::Cow<SymbolDef>> = BTreeMap::new();
    for e in sheet.entities.values() {
        if let Entity::Symbol(inst) = e {
            if let Some(def) = madake_base::block::export_def(inst, &index) {
                let def = with_terminals(inst, def, devices);
                used.entry(def.id.clone()).or_insert(def);
            }
        }
    }
    out.push_str("  (lib_symbols\n");
    for def in used.values() {
        write_lib_symbol(&mut out, def);
    }
    out.push_str("  )\n");

    // ジャンクション
    for e in sheet.entities.values() {
        if let Entity::Junction(j) = e {
            out.push_str(&format!(
                "  (junction (at {} {}) (diameter 0) (color 0 0 0 0) (uuid {}))\n",
                num(j.at.x),
                num(j.at.y),
                esc(&j.id.to_string())
            ));
            report.count("junction");
        }
    }
    // 配線 (2点ずつ)
    for e in sheet.entities.values() {
        if let Entity::Wire(w) = e {
            for (i, seg) in w.points.windows(2).enumerate() {
                out.push_str(&format!(
                    "  (wire (pts {} {}) {} (uuid {}))\n",
                    xy(seg[0]),
                    xy(seg[1]),
                    stroke(w.weight_mm.unwrap_or(0.0), w.dashed),
                    esc(&format!("{}-{i}", w.id))
                ));
            }
            report.count("wire");
        }
    }
    // 端子台のジャンパ: 図形と文字だけで書くので、つながりにはならない
    for (i, mark) in jumper_marks.iter().enumerate() {
        use madake_base::strip_drawing::{JumperMark, JUMPER_DOT_R, JUMPER_TEXT_HEIGHT};
        let id = esc(&format!("{}-jumper-{i}", sheet.id));
        out.push_str(&match mark {
            JumperMark::Line { from, to, width } => {
                format!("  (polyline (pts {} {}) {} (uuid {id}))\n", xy(*from), xy(*to), stroke(*width, false))
            }
            JumperMark::Dot { at } => format!(
                "  (circle (center {} {}) (radius {}) {} (fill (type outline)) (uuid {id}))\n",
                num(at.x),
                num(at.y),
                num(JUMPER_DOT_R),
                stroke(0.0, false)
            ),
            JumperMark::Text { at, text, end, vertical } => format!(
                "  (text {} (at {} {} {}) (effects (font (size {} {})) (justify {} bottom)) (uuid {id}))\n",
                esc(text),
                num(at.x),
                num(at.y),
                if *vertical { 90 } else { 0 },
                num(JUMPER_TEXT_HEIGHT),
                num(JUMPER_TEXT_HEIGHT),
                if *end { "right" } else { "left" }
            ),
        });
    }
    // ハーネス境界: 破線の閉多角形+名前
    for e in sheet.entities.values() {
        if let Entity::Harness(h) = e {
            if h.points.len() >= 2 {
                let mut pts: Vec<String> = h.points.iter().map(|p| xy(*p)).collect();
                pts.push(xy(h.points[0]));
                out.push_str(&format!(
                    "  (polyline (pts {}) {} (uuid {}))\n",
                    pts.join(" "),
                    stroke(0.2, true),
                    esc(&h.id.to_string())
                ));
            }
            if !h.name.is_empty() {
                let (minx, miny) = h
                    .points
                    .iter()
                    .fold((f64::MAX, f64::MAX), |(x, y), p| (x.min(p.x), y.min(p.y)));
                out.push_str(&format!(
                    "  (text {} (at {} {} 0) (effects (font (size 2.5 2.5)) (justify left bottom)) (uuid {}))\n",
                    esc(&h.name),
                    num(minx),
                    num(miny - 1.0),
                    esc(&format!("{}-name", h.id))
                ));
            }
            report.count("harness");
        }
    }
    // ネットラベル
    for e in sheet.entities.values() {
        if let Entity::NetLabel(l) = e {
            out.push_str(&format!(
                "  (label {} (at {} {} {}) (effects (font (size 1.27 1.27)) (justify left bottom)) (uuid {}))\n",
                esc(&l.name),
                num(l.at.x),
                num(l.at.y),
                l.rotation,
                esc(&l.id.to_string())
            ));
            report.count("net_label");
        }
    }
    // ネット名を持つシンボル (接地の印など) のピン → その名前のラベル (KiCadでも接続が残る)
    for e in sheet.entities.values() {
        let Entity::Symbol(inst) = e else { continue };
        let Some(def) = index.get(inst) else { continue };
        let Some(name) = def.net_name() else { continue };
        for (no, at) in madake_base::netlist::pin_positions(inst, &def) {
            out.push_str(&format!(
                "  (label {} (at {} {} 0) (effects (font (size 1.27 1.27)) (justify left bottom)) (uuid {}))\n",
                esc(name),
                num(at.x),
                num(at.y),
                esc(&format!("{}-net-{}", inst.id, no))
            ));
        }
    }
    // 線番 → ラベル (最長セグメントの中点)。ラベルのあるネットの配線に書いた番号は出さない
    // (別のネットに書いた同じ番号は出す)。KiCadでは線番がネットの名前、つまりつながりのデータになるので、
    // 線番を描かない設定 (`Sheet::hide_wire_numbers`) のシートでも書き出す。
    // KiCadに渡りは出ないので、ネットは渡りを除いて調べる
    let labelled: std::collections::HashSet<_> =
        madake_base::netlist::extract_netlist_without_jumpers(real, symbols)
            .into_iter()
            .filter(|net| net.label.is_some())
            .flat_map(|net| net.wire_ids)
            .collect();
    // KiCadの線番はネットの名前になるので、1つのネットに複数ある接続ごとの線番は出さない
    if !sheet.connection_numbers.is_empty() {
        report.skip("connection_number", sheet.connection_numbers.len(), sheet.lang.pick("接続ごとの線番は、KiCadではネットの名前になるので書き出さない", "wire numbers per connection are not exported because KiCad uses them as net names"));
    }
    for (no, mut wire_ids) in madake_base::svg::wires_by_number(real, symbols) {
        wire_ids.retain(|id| !labelled.contains(id));
        let Some((a, b)) = madake_base::svg::longest_segment(sheet, &wire_ids) else { continue };
        // ラベルは配線の上に無いとつながらない。動かした線番と縦の線の線番 (いつもの場所は線の左) は、
        // その脇の配線の上の点へ、文字の向きをそろえて付ける
        let beside = |t: &madake_base::label_place::WireText| t.moved || t.place.anchor != TextAnchor::Middle;
        let moved = places.numbers.iter().find(|t| beside(t) && t.text == no && t.segment == (a, b));
        let (mid, angle, justify) = moved.map_or((madake_base::svg::midpoint(&a, &b), 0, "left"), label_on_wire);
        out.push_str(&format!(
            "  (label {} (at {} {} {angle}) (effects (font (size 1.27 1.27)) (justify {justify} bottom)))\n",
            esc(no),
            num(mid.x),
            num(mid.y)
        ));
    }
    // 注記
    for e in sheet.entities.values() {
        if let Entity::Text(t) = e {
            let (angle, justify) = text_angle(t.rotation);
            out.push_str(&format!(
                "  (text {} (at {} {} {angle}) (effects (font (size {} {})) (justify {justify})) (uuid {}))\n",
                esc(&t.text),
                num(t.at.x),
                num(t.at.y),
                num(t.height),
                num(t.height),
                esc(&t.id.to_string())
            ));
            report.count("text");
        }
    }
    // シンボル
    let project_name = sheet.name.as_str();
    let mut unresolved: BTreeMap<&str, usize> = BTreeMap::new();
    for e in sheet.entities.values() {
        let Entity::Symbol(inst) = e else { continue };
        let Some(def) = madake_base::block::export_def(inst, &index) else {
            // 図形を埋め込めないので書けない。黙って落とさず報告する
            *unresolved.entry(inst.symbol_id.as_str()).or_insert(0) += 1;
            continue;
        };
        let def = with_terminals(inst, def, devices);
        out.push_str(&format!(
            "  (symbol (lib_id {}) (at {} {} {})",
            esc(&format!("{EXPORT_LIB}{}", def.id)),
            num(inst.at.x),
            num(inst.at.y),
            kicad_angle(inst)
        ));
        if inst.mirror {
            out.push_str(" (mirror y)");
        }
        out.push_str(&format!(
            " (unit 1) (exclude_from_sim no) (in_bom yes) (on_board yes) (dnp no) (uuid {})\n",
            esc(&inst.id.to_string())
        ));
        // 上辺にピンのあるブロックは外形の左上の角へ右揃え (justify right)
        let caption = madake_base::svg::caption_anchor(inst, &def);
        let home_anchor = if caption.end { TextAnchor::End } else { TextAnchor::Middle };
        // KiCadの基準点は文字の高さの中央
        let property = |to: fn(&madake_base::label_place::MovedCaption) -> Option<madake_base::Point>, home: f64| {
            let moved = places.captions.get(&inst.id).and_then(|m| Some((m.anchor, to(m)?)));
            match moved {
                Some((anchor, at)) => (at.x, at.y - madake_base::svg::LABEL_FONT / 2.0, property_justify(inst, anchor)),
                None => (caption.x, caption.top - home, property_justify(inst, home_anchor)),
            }
        };
        let angle = property_angle(inst);
        let (reference, value) = (property(|m| m.reference, 5.0), property(|m| m.value, 2.5));
        out.push_str(&format!(
            "    (property \"Reference\" {} (at {} {} {angle}) (effects (font (size 1.27 1.27)){}))\n",
            esc(&inst.reference),
            num(reference.0),
            num(reference.1),
            reference.2
        ));
        out.push_str(&format!(
            "    (property \"Value\" {} (at {} {} {angle}) (effects (font (size 1.27 1.27)){}))\n",
            esc(&inst.value),
            num(value.0),
            num(value.1),
            value.2
        ));
        let function = inst.function.iter().filter(|_| madake_base::device_function::has_terminals(&inst.symbol_id));
        let function = function.map(|f| (madake_base::device_function::EXPORTED_FUNCTION, f));
        for (k, v) in inst.attrs.iter().map(|(k, v)| (k.as_str(), v)).chain(function) {
            out.push_str(&format!(
                "    (property {} {} (at {} {} 0) (effects (font (size 1.27 1.27)) hide))\n",
                esc(k),
                esc(v),
                num(inst.at.x),
                num(inst.at.y)
            ));
        }
        for pin in &def.pins {
            out.push_str(&format!(
                "    (pin {} (uuid {}))\n",
                esc(&pin.number),
                esc(&format!("{}-{}", inst.id, pin.number))
            ));
        }
        out.push_str(&format!(
            "    (instances (project {} (path {} (reference {}) (unit 1))))\n",
            esc(project_name),
            esc(&format!("/{}", sheet.id)),
            esc(&inst.reference)
        ));
        out.push_str("  )\n");
        report.count("symbol");
    }
    for (id, count) in unresolved {
        report.skip(
            "symbol",
            count,
            &match sheet.lang {
                madake_base::Lang::Ja => format!("シンボル定義 {id} が見つからないので図形を埋め込めない"),
                madake_base::Lang::En => format!("the graphics cannot be embedded because symbol definition {id} is not found"),
            },
        );
    }
    out.push_str(")\n");
    (out, report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use madake_base::model::*;

    const FIXTURE: &str = r##"(kicad_sch (version 20250114) (generator "eeschema")
  (paper "A3")
  (title_block (title "テスト回路") (date "2026-08-21") (rev "B") (company "サンプル社"))
  (lib_symbols (symbol "Device:R" (pin_numbers hide)))
  (wire (pts (xy 100 50) (xy 150 50)) (stroke (width 0)) (uuid "w1"))
  (wire (pts (xy 150 50) (xy 150 80)))
  (junction (at 150 50) (diameter 0) (uuid "j1"))
  (label "24V" (at 120 50 0) (effects (font (size 1.27 1.27))))
  (global_label "0V" (at 150 80 0))
  (text "注記です" (at 60 90 0) (effects (font (size 2 2))))
  (symbol (lib_id "Device:R") (at 100 50 90) (mirror x)
    (property "Reference" "R1" (at 0 0 0))
    (property "Value" "10k" (at 0 0 0)))
  (symbol (lib_id "Connector_Generic:Conn_01x03") (at 200 60 0)
    (property "Reference" "J3" (at 0 0 0))
    (property "Value" "CN" (at 0 0 0)))
  (symbol (lib_id "power:GND") (at 150 90 0)
    (property "Reference" "#PWR01" (at 0 0 0))
    (property "Value" "GND" (at 0 0 0)))
  (symbol (lib_id "power:+24V") (at 100 30 0)
    (property "Reference" "#PWR02" (at 0 0 0))
    (property "Value" "+24V" (at 0 0 0)))
  (symbol (lib_id "Device:Q_NPN_BCE") (at 60 60 0)
    (property "Reference" "Q1" (at 0 0 0))
    (property "Value" "2N2222" (at 0 0 0)))
)"##;

    /// Units of one KiCad part (same reference, different unit numbers) become one device, without a duplicate reference error.
    /// KiCadの1つの部品のユニット (同じ参照記号でユニット番号が違うもの) は1つのデバイスになり、参照記号の重複にもならない。
    #[test]
    fn units_of_one_part_become_one_device() {
        let symbol = |reference: &str, unit: u32, x: u32| {
            format!(
                r#"(symbol (lib_id "Device:R") (at {x} 50 0) (unit {unit}) (property "Reference" "{reference}" (at 0 0 0)) (property "Value" "DEMO" (at 0 0 0)))"#
            )
        };
        let text = format!(
            r#"(kicad_sch (version 20250114) (generator "eeschema") (paper "A3") {} {} {})"#,
            symbol("U1", 1, 50),
            symbol("U1", 2, 90),
            symbol("R2", 1, 130)
        );
        let (mut project, _) = import_kicad_sch(&text, "units").unwrap();
        madake_base::device_table::normalize(&mut project);
        let devices: Vec<_> = project.sheets[0]
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::Symbol(s) => Some((s.reference.clone(), s.device.unwrap())),
                _ => None,
            })
            .collect();
        let of = |r: &str| -> std::collections::BTreeSet<_> {
            devices.iter().filter(|d| d.0 == r).map(|d| d.1).collect()
        };
        assert_eq!((of("U1").len(), of("R2").len()), (1, 1), "{devices:?}");
        let found = madake_base::verify::verify_project(&project);
        assert!(found.iter().all(|d| d.code != "device.tag_duplicate"), "{found:?}");
        let rows = madake_base::reports::bom_rows(&project);
        assert!(rows.iter().any(|r| r.iter().any(|c| c == "U1") && r.iter().any(|c| c == "1")), "{rows:?}");
    }

    fn entities_of<'a>(sheet: &'a Sheet) -> Vec<&'a Entity> {
        sheet.entities.values().collect()
    }

    /// KiCad import converts paper size, title block, wires, junctions, labels (power symbols become net labels) and text.
    /// KiCadインポートは用紙サイズ・表題欄・配線・ジャンクション・ラベル(電源シンボルはネットラベル化)・テキストを変換する。
    #[test]
    fn imports_paper_title_block_and_geometry() {
        let (project, report) = import_kicad_sch(FIXTURE, "テスト").unwrap();
        assert_eq!(project.name, "テスト");
        let sheet = &project.sheets[0];
        assert_eq!(sheet.size, PaperSize::A3);
        assert_eq!(sheet.title_block.title, "テスト回路");
        assert_eq!(sheet.title_block.rev, "B");
        assert_eq!(sheet.title_block.company, "サンプル社");
        let es = entities_of(sheet);
        assert_eq!(es.iter().filter(|e| matches!(e, Entity::Wire(_))).count(), 2);
        assert_eq!(report.wires, 2);
        assert_eq!(
            es.iter().filter(|e| matches!(e, Entity::Junction(_))).count(),
            1
        );
        // label + global_label + power:GND + power:+24V → NetLabel 4件
        let labels: Vec<&str> = es
            .iter()
            .filter_map(|e| match e {
                Entity::NetLabel(l) => Some(l.name.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(labels.len(), 4, "{labels:?}");
        assert!(labels.contains(&"24V") && labels.contains(&"0V"));
        assert!(labels.contains(&"GND") && labels.contains(&"+24V"));
        assert_eq!(
            es.iter().filter(|e| matches!(e, Entity::Text(_))).count(),
            1
        );
    }

    /// Known lib_ids map to our symbols (Device:R -> resistor, Conn_01x03 -> connector_3p) keeping designator/value/rotation/mirror; unknown symbols are skipped and itemized in the report.
    /// 既知のlib_idは本ライブラリへ対応付けられ(Device:R→抵抗、Conn_01x03→connector_3p)、参照記号・値・回転・ミラーが保たれる。未知のシンボルはスキップされレポートに列挙される。
    #[test]
    fn maps_symbols_and_reports_skipped() {
        let (project, report) = import_kicad_sch(FIXTURE, "t").unwrap();
        let sheet = &project.sheets[0];
        let syms: Vec<&SymbolInstance> = sheet
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::Symbol(s) => Some(s),
                _ => None,
            })
            .collect();
        // R1 (resistor, KiCadで反時計回りに90度回して上下を反転=本モデルでは左右を反転して270度) と J3 (connector_3p)。電源シンボルはNetLabel化
        assert_eq!(syms.len(), 2, "{syms:?}");
        let r1 = syms.iter().find(|s| s.reference == "R1").unwrap();
        assert_eq!(r1.symbol_id, "resistor");
        assert_eq!(r1.value, "10k");
        assert_eq!(r1.rotation, 270);
        assert!(r1.mirror);
        assert!((r1.at.x - 100.0).abs() < 1e-9 && (r1.at.y - 50.0).abs() < 1e-9);
        let j3 = syms.iter().find(|s| s.reference == "J3").unwrap();
        assert_eq!(j3.symbol_id, "connector_3p");
        // 未対応 Device:Q_NPN_BCE はスキップ報告
        assert_eq!(report.symbols, 2);
        assert!(
            report.skipped.iter().any(|s| s.contains("Device:Q_NPN_BCE")),
            "{:?}",
            report.skipped
        );
    }

    /// A file that is not a kicad_sch document is rejected with a clear error.
    /// kicad_sch文書でないファイルは明確なエラーで拒否される。
    #[test]
    fn rejects_non_schematic() {
        assert_eq!(
            import_kicad_sch("(kicad_pcb (version 1))", "t").unwrap_err(),
            KicadError::NotSchematic
        );
    }

    /// The S-expression parser reads atoms, quoted strings, numbers and nested lists with typed accessors.
    /// S式パーサはアトム・クォート文字列・数値・入れ子リストを読み、型付きアクセサで取り出せる。
    #[test]
    fn parses_atoms_strings_numbers_and_nesting() {
        let e = parse_sexpr(r#"(kicad_sch (version 20250114) (paper "A4") (at 12.7 -25.4 90))"#)
            .unwrap();
        assert_eq!(e.name(), Some("kicad_sch"));
        assert_eq!(e.child("version").unwrap().arg_num(0), Some(20250114.0));
        assert_eq!(e.child("paper").unwrap().arg_str(0), Some("A4"));
        let at = e.child("at").unwrap();
        assert_eq!(at.arg_num(0), Some(12.7));
        assert_eq!(at.arg_num(1), Some(-25.4));
        assert_eq!(at.arg_num(2), Some(90.0));
    }

    /// Escaped quotes/newlines and multibyte (Japanese) text inside strings parse correctly.
    /// 文字列内のエスケープ(引用符・改行)と日本語などのマルチバイト文字を正しく解釈する。
    #[test]
    fn parses_escaped_strings_and_multibyte() {
        let e = parse_sexpr(r#"(title_block (title "動力\"系統\"図") (comment 1 "改訂\nA"))"#)
            .unwrap();
        assert_eq!(
            e.child("title").unwrap().arg_str(0),
            Some("動力\"系統\"図")
        );
        assert_eq!(e.child("comment").unwrap().arg_str(1), Some("改訂\nA"));
    }

    /// children(name) iterates every child list with the given head symbol.
    /// children(name)は指定した先頭シンボルを持つ子リストをすべて列挙する。
    #[test]
    fn children_iterates_all_matches() {
        let e = parse_sexpr("(root (wire (a)) (junction) (wire (b)))").unwrap();
        assert_eq!(e.children("wire").count(), 2);
        assert_eq!(e.children("junction").count(), 1);
        assert_eq!(e.children("label").count(), 0);
    }

    /// Unbalanced parentheses and unterminated strings are reported as syntax errors with a position.
    /// 括弧の不整合や閉じていない文字列は、位置付きの構文エラーとして報告される。
    #[test]
    fn syntax_errors_are_reported() {
        assert!(matches!(parse_sexpr("(a (b)"), Err(KicadError::Syntax(_, _))));
        assert!(matches!(parse_sexpr("(a)) "), Err(KicadError::Syntax(_, _))));
        assert!(matches!(parse_sexpr(r#"(a "x"#), Err(KicadError::Syntax(_, _))));
    }

    // ---- エクスポート ----

    fn export_fixture() -> Sheet {
        use madake_base::geometry::Point;
        use uuid::Uuid;
        let mut sheet = Sheet::new("Sheet1", PaperSize::A4, Orientation::Portrait);
        sheet.title_block.title = "動力\"系統\"図".into();
        sheet.title_block.company = "サンプル社".into();
        sheet.title_block.date = "2026-09-27".into();
        let mut push = |e: Entity| {
            sheet.entities.insert(e.id(), e);
        };
        push(Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "relay_coil".into(),
            at: Point::new(100.0, 50.0),
            rotation: 90,
            mirror: true,
            reference: "K1".into(),
            value: "MY2N".into(),
            attrs: [("DESC".to_string(), "主回路".to_string())].into(),
        }));
        push(Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: "terminal_block_3p".into(),
            at: Point::new(50.0, 50.0),
            rotation: 0,
            mirror: false,
            reference: "TB1".into(),
            value: String::new(),
            attrs: Default::default(),
        }));
        push(Entity::Wire(Wire {
            id: Uuid::new_v4(),
            points: vec![Point::new(10.0, 10.0), Point::new(40.0, 10.0), Point::new(40.0, 30.0)],
            color: "red".into(),
            sq: 0.75,
            length_m: None,
            length_source: Default::default(),
            part_no: None,
            net: Some("101".into()),
            dashed: false, weight_mm: None,
            net_fixed: false,
            number: None,
            net_name: None,
        }));
        push(Entity::Junction(Junction { id: Uuid::new_v4(), at: Point::new(40.0, 10.0) }));
        push(Entity::NetLabel(NetLabel {
            id: Uuid::new_v4(),
            at: Point::new(60.0, 80.0),
            name: "24V".into(),
            rotation: 0,
            attrs: Default::default(),
        }));
        push(Entity::Text(TextEntity {
            id: Uuid::new_v4(),
            at: Point::new(20.0, 90.0),
            text: "注記 \"A\"\n2行目".into(),
            height: 3.0,
            rotation: 0,
            anchor: madake_base::model::TextAnchor::Start,
            bold: false,
            color: None,
            leader_to: None,
            spacing: None,
            stretch: None,
        }));
        push(Entity::Harness(Harness {
            id: Uuid::new_v4(),
            points: vec![
                Point::new(5.0, 5.0),
                Point::new(45.0, 5.0),
                Point::new(45.0, 35.0),
                Point::new(5.0, 35.0),
            ],
            name: "W1".into(),
            note: String::new(),
        }));
        sheet
    }

    fn defs(sheet: &Sheet) -> Vec<SymbolDef> {
        madake_base::symbol::sheet_symbol_defs(sheet)
    }

    /// A project with a 1NO relay: a coil and one NO contact.
    fn relay_project() -> madake_base::Project {
        use madake_base::command::{Command, Engine};
        let mut engine = Engine::new(madake_base::Project::new("t"));
        let sheet_id = engine.project().sheets[0].id;
        for (n, symbol_id, config) in [(1u128, "relay_coil", "1NO"), (2, "relay_contact_no", "")] {
            let mut attrs = std::collections::BTreeMap::new();
            if !config.is_empty() {
                attrs.insert("contact_config".to_string(), config.to_string());
            }
            let entity = Entity::Symbol(SymbolInstance {
                device: None,
                function: None,
                id: uuid::Uuid::from_u128(n),
                symbol_id: symbol_id.into(),
                at: madake_base::geometry::Point::new(40.0 * n as f64, 50.0),
                rotation: 0,
                mirror: false,
                reference: "K1".into(),
                value: String::new(),
                attrs,
            });
            engine.execute(Command::AddEntity { sheet_id, entity }).unwrap();
        }
        engine.project().clone()
    }

    /// The KiCad export numbers the contact's pins with its terminals, and reading the file back gives the same symbols.
    /// KiCad書き出しは接点のピン番号を端子番号にし、読み戻すと同じシンボルになる。
    #[test]
    fn the_kicad_pins_are_the_numbers_of_the_contact_pole() {
        let project = relay_project();
        let sheet = &project.sheets[0];
        let (text, _) = export_project_kicad_sch(&project, sheet.id, &defs(sheet)).unwrap();
        assert!(text.contains("(pin \"13\"") && text.contains("(pin \"14\""), "{text}");
        let (read, report) = import_kicad_sch(&text, "p").unwrap();
        assert!(report.skipped.is_empty(), "{:?}", report.skipped);
        let mut ids: Vec<&str> = read.sheets[0]
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::Symbol(s) => Some(s.symbol_id.as_str()),
                _ => None,
            })
            .collect();
        ids.sort();
        assert_eq!(ids, ["relay_coil", "relay_contact_no"]);
    }

    /// シンボルのある図面の、接点のピンに出る番号 (左から)。
    fn contact_numbers(project: &madake_base::Project) -> Vec<Vec<String>> {
        let mut out: Vec<(i64, Vec<String>)> = project.sheets[0]
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::Symbol(s) if s.symbol_id != "relay_coil" => {
                    let labels = madake_base::device_function::pin_labels(&project.devices, s).unwrap_or_default();
                    Some((s.at.x as i64, labels.into_iter().map(|p| p.1).collect()))
                }
                _ => None,
            })
            .collect();
        out.sort();
        out.into_iter().map(|p| p.1).collect()
    }

    fn round_trip(project: &madake_base::Project) -> madake_base::Project {
        let sheet = &project.sheets[0];
        let (text, _) = export_project_kicad_sch(project, sheet.id, &defs(sheet)).unwrap();
        let (read, _) = import_kicad_sch(&text, "p").unwrap();
        madake_base::command::Engine::new(read).project().clone()
    }

    /// Exporting only the sheet of the contacts, with the coil on another sheet, and reading it back keeps the terminal numbers such as 13 and 14.
    /// コイルが別のシートにある接点のシートだけを書き出して読み戻しても、13・14などの端子番号は変わらない。
    #[test]
    fn contact_numbers_survive_a_round_trip_without_the_coil() {
        use madake_base::command::{Command, Engine};
        let mut engine = Engine::new(relay_project());
        let first = engine.project().sheets[0].id;
        let coil = engine.project().sheets[0].entities[&uuid::Uuid::from_u128(1)].clone();
        engine.execute(serde_json::from_value(serde_json::json!({"type": "add_sheet", "name": "2", "size": "A3", "orientation": "Landscape"})).unwrap()).unwrap();
        let second = engine.project().sheets[1].id;
        let mut moved = coil;
        if let Entity::Symbol(s) = &mut moved {
            s.id = uuid::Uuid::from_u128(9);
        }
        engine.execute(Command::DeleteEntities { sheet_id: first, ids: vec![uuid::Uuid::from_u128(1)] }).unwrap();
        engine.execute(Command::AddEntity { sheet_id: second, entity: moved }).unwrap();
        let project = engine.project().clone();
        assert_eq!(contact_numbers(&project), [["13", "14"]]);
        assert_eq!(contact_numbers(&round_trip(&project)), [["13", "14"]]);
    }

    /// Terminal numbers typed by hand for a relay come back unchanged from a KiCad export and import.
    /// 手で指定したリレーの端子番号は、KiCadへ書き出して読み戻しても変わらない。
    #[test]
    fn hand_typed_contact_numbers_survive_a_round_trip() {
        use madake_base::command::{Command, Engine};
        let mut engine = Engine::new(relay_project());
        let id = *engine.project().devices.keys().next().unwrap();
        let mut functions = engine.project().devices[&id].functions.clone();
        for f in &mut functions {
            if f.terminals == ["13", "14"] {
                f.terminals = vec!["43".into(), "44".into()];
            }
        }
        engine.execute(Command::SetDeviceFunctions { id, functions }).unwrap();
        let project = engine.project().clone();
        assert_eq!(contact_numbers(&project), [["43", "44"]]);
        assert_eq!(contact_numbers(&round_trip(&project)), [["43", "44"]]);
    }

    /// A changeover contact keeps which pin is common, NO and NC when the file was saved again by KiCad with the pins listed in another order, and a file without the numbers keeps the numbers of the relay.
    /// KiCadで保存し直してピンの並びが変わったファイルでも、c接点の共通・a接点・b接点の端子番号は入れ替わらない。番号が空のファイルでは、リレーから決まる番号のままになる。
    #[test]
    fn a_changeover_contact_keeps_its_terminals_whatever_the_pin_order() {
        use madake_base::command::{Command, Engine};
        let mut engine = Engine::new(relay_project());
        let sheet_id = engine.project().sheets[0].id;
        engine.execute(Command::DeleteEntities { sheet_id, ids: vec![uuid::Uuid::from_u128(2)] }).unwrap();
        let mut coil = engine.project().sheets[0].entities[&uuid::Uuid::from_u128(1)].clone();
        if let Entity::Symbol(s) = &mut coil {
            s.attrs.insert("contact_config".into(), "1CO".into());
        }
        engine.execute(Command::UpdateEntity { sheet_id, entity: coil }).unwrap();
        let contact = serde_json::json!({"kind": "symbol", "id": uuid::Uuid::from_u128(3), "symbol_id": "relay_contact_co", "at": {"x": 80.0, "y": 50.0}, "reference": "K1"});
        engine.execute(Command::AddEntity { sheet_id, entity: serde_json::from_value(contact).unwrap() }).unwrap();
        let id = *engine.project().devices.keys().next().unwrap();
        let mut functions = engine.project().devices[&id].functions.clone();
        for f in functions.iter_mut().filter(|f| f.terminals.len() == 3) {
            f.terminals = vec!["21".into(), "24".into(), "22".into()];
        }
        engine.execute(Command::SetDeviceFunctions { id, functions }).unwrap();
        let project = engine.project().clone();
        assert_eq!(contact_numbers(&project), [["21", "24", "22"]]);
        let sheet = &project.sheets[0];
        let (text, _) = export_project_kicad_sch(&project, sheet.id, &defs(sheet)).unwrap();
        let read = |text: &str| Engine::new(import_kicad_sch(text, "p").unwrap().0).project().clone();
        // シンボルのピンの行だけを逆の順にする
        let mut lines: Vec<&str> = text.lines().collect();
        let first = lines.iter().position(|l| l.starts_with("    (pin \"21\"")).unwrap();
        lines[first..first + 3].reverse();
        assert!(lines[first].starts_with("    (pin \"22\""), "{}", lines[first]);
        assert_eq!(contact_numbers(&read(&lines.join("\n"))), [["21", "24", "22"]]);

        let blank = ["21", "24", "22"].iter().fold(text, |t, n| {
            t.replace(&format!("(pin \"{n}\""), "(pin \"\"").replace(&format!("(number \"{n}\""), "(number \"\"")
        });
        let project = read(&blank);
        assert_eq!(contact_numbers(&project), [["11", "14", "12"]]);
        assert!(project.devices.values().flat_map(|d| &d.functions).all(|f| f.terminals.iter().all(|t| !t.is_empty())));
    }

    /// A contact numbered like the coil of its relay stays a contact after a KiCad export and import.
    /// リレーのコイルと同じ番号を付けた接点は、KiCadへ書き出して読み戻しても接点のままになる。
    #[test]
    fn a_contact_numbered_like_its_coil_stays_a_contact() {
        use madake_base::command::{Command, Engine};
        let mut engine = Engine::new(relay_project());
        let id = *engine.project().devices.keys().next().unwrap();
        let mut functions = engine.project().devices[&id].functions.clone();
        for f in &mut functions {
            f.terminals = vec!["3".into(), "4".into()];
        }
        engine.execute(Command::SetDeviceFunctions { id, functions }).unwrap();
        let project = engine.project().clone();
        assert_eq!(contact_numbers(&project), [["3", "4"]]);
        // 読み込むたびにidが変わり、コイルと接点を見る順も変わる
        for _ in 0..20 {
            assert_eq!(contact_numbers(&round_trip(&project)), [["3", "4"]]);
        }
    }

    /// Only the endings added for terminal numbers are removed when a file is read; the user's own symbol names stay whole.
    /// 読み込みで外すのは端子番号のために付けた末尾だけで、利用者のシンボルの名前は変えない。
    #[test]
    fn a_user_symbol_name_is_not_cut() {
        assert_eq!(own_symbol_id("relay_contact_no__t13_14"), "relay_contact_no");
        assert_eq!(own_symbol_id("my__timer"), "my__timer");
        assert_eq!(own_symbol_id("relay_contact_no"), "relay_contact_no");
    }

    /// The KiCad export writes a label with the symbol's net name at the pin of every ground mark, so the marks stay connected in KiCad.
    /// KiCad書き出しは、接地の印それぞれのピンの位置にシンボルのネット名のラベルを書くので、KiCadでも印どうしのつながりが残る。
    #[test]
    fn the_kicad_export_writes_a_label_at_each_ground_mark_pin() {
        use madake_base::geometry::Point;
        use uuid::Uuid;
        let mut sheet = Sheet::new("Sheet1", PaperSize::A4, Orientation::Landscape);
        for (x, y) in [(20.0, 30.0), (80.0, 60.0)] {
            let e = Entity::Symbol(SymbolInstance {
                device: None,
                function: None,
                id: Uuid::new_v4(),
                symbol_id: "test_ground_mark".into(),
                at: Point::new(x, y),
                rotation: 0,
                mirror: false,
                reference: String::new(),
                value: String::new(),
                attrs: Default::default(),
            });
            sheet.entities.insert(e.id(), e);
        }
        let mut symbols = madake_base::symbol::builtin_symbols();
        symbols.push(madake_base::symbol::test_net_mark("test_ground_mark", "GND"));
        let (text, _) = export_kicad_sch(&sheet, &symbols);
        assert_eq!(text.matches("(label \"GND\"").count(), 2, "{text}");
        assert!(text.contains("(label \"GND\" (at 20 30 0)"), "{text}");
        assert!(text.contains("(label \"GND\" (at 80 60 0)"), "{text}");
    }

    fn placed(symbol_id: &str, reference: &str, value: &str, x: f64, y: f64) -> Entity {
        use uuid::Uuid;
        Entity::Symbol(SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: symbol_id.into(),
            at: madake_base::geometry::Point::new(x, y),
            rotation: 0,
            mirror: false,
            reference: reference.into(),
            value: value.into(),
            attrs: Default::default(),
        })
    }

    /// The KiCad export writes a label named after the value at the pin of every power rail, so rails with the same value stay connected in KiCad and a blank value writes no label.
    /// KiCad書き出しは、電源の印それぞれのピンの位置に値の名前のラベルを書くので、同じ値の印どうしのつながりがKiCadでも残る。値が空の印にはラベルを書かない。
    #[test]
    fn power_rails_are_written_as_labels_named_by_their_values() {
        let mut sheet = Sheet::new("Sheet1", PaperSize::A4, Orientation::Landscape);
        for e in [
            placed("power_rail", "", "V24", 20.0, 30.0),
            placed("power_rail", "", "V24", 80.0, 60.0),
            placed("power_rail", "", "", 120.0, 60.0),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let (text, _) = export_kicad_sch(&sheet, &defs(&sheet));
        assert_eq!(text.matches("(label \"V24\"").count(), 2, "{text}");
        assert!(text.contains("(label \"V24\" (at 20 30 0)") && text.contains("(label \"V24\" (at 80 60 0)"), "{text}");
        assert_eq!(text.matches("(label ").count(), 2, "{text}");
    }

    /// A connector contact is written with both of its same-numbered pins and imports back as the same symbol with its designator and pole, and the pole is still its pin key afterwards.
    /// コネクタ接点は、同じ番号の左右2ピンつきで書き出され、読み戻すと参照記号と極の番号を持つ同じシンボルになり、極の番号はその後もピンの鍵のままである。
    #[test]
    fn a_connector_contact_round_trips_through_kicad() {
        let mut sheet = Sheet::new("Sheet1", PaperSize::A4, Orientation::Landscape);
        let e = placed("connector_contact", "J7", "3", 50.0, 40.0);
        sheet.entities.insert(e.id(), e);
        let (text, _) = export_kicad_sch(&sheet, &defs(&sheet));
        assert!(text.contains("MadakeCAD:connector_contact"), "{text}");
        assert_eq!(text.matches("(pin passive").count(), 2, "{text}");
        assert_eq!(text.matches("(number \"1\"").count(), 2, "{text}");
        let (project, _) = import_kicad_sch(&text, "往復").unwrap();
        let back = project.sheets[0]
            .entities
            .values()
            .find_map(|e| match e {
                Entity::Symbol(s) => Some(s),
                _ => None,
            })
            .expect("the contact comes back");
        assert_eq!((back.symbol_id.as_str(), back.reference.as_str(), back.value.as_str()), ("connector_contact", "J7", "3"));
        // 読み戻した接点のピンの鍵も、書き出す前と同じ極の番号になる
        let def = madake_base::symbol::resolve_symbol("connector_contact").unwrap();
        let keys: Vec<String> = madake_base::netlist::pin_positions(back, &def).into_iter().map(|(n, _)| n).collect();
        assert_eq!(keys, ["3", "3"]);
    }

    /// The KiCad export report counts the electrical kinds it wrote and names the kinds it does not write at all (shapes, the wire part legend and the panel layout entities), so nothing is dropped without a word.
    /// KiCad書き出しの内訳は、書いた電気要素の件数と、まったく書かない種別(図形・電線品番凡例・盤レイアウト)を挙げるので、黙って落ちるものが無い。
    #[test]
    fn the_kicad_export_report_names_the_kinds_it_cannot_write() {
        use madake_base::geometry::Point;
        use uuid::Uuid;
        let mut sheet = export_fixture();
        let mut push = |e: Entity| {
            sheet.entities.insert(e.id(), e);
        };
        push(Entity::Shape(madake_base::model::Shape {
            id: Uuid::new_v4(),
            shape: madake_base::model::ShapeKind::Rect,
            points: vec![Point::new(10.0, 10.0), Point::new(30.0, 20.0)],
            stroke: madake_base::shape::DEFAULT_SHAPE_COLOR.into(),
            stroke_width_mm: 0.25,
            fill: None,
            dashed: false,
            arrow_end: false,
        }));
        push(Entity::WireLegend(WireLegend {
            id: Uuid::new_v4(),
            at: Point::new(100.0, 100.0),
        }));
        push(Entity::PanelOutline(PanelOutline {
            id: Uuid::new_v4(),
            at: Point::new(10.0, 100.0),
            w: 100.0,
            h: 80.0,
            name: String::new(),
        }));
        let (text, report) = export_kicad_sch(&sheet, &defs(&sheet));
        assert!(!text.contains("panel"), "盤レイアウトは書かない");
        assert_eq!(report.counts.get("symbol"), Some(&2));
        assert_eq!(report.counts.get("wire"), Some(&1));
        assert_eq!(report.counts.get("harness"), Some(&1));
        assert_eq!(
            report
                .skipped
                .iter()
                .map(|s| s.split(':').next().unwrap().to_string())
                .collect::<Vec<_>>(),
            vec!["panel_outline x1", "shape x1", "wire_legend x1"]
        );
    }

    /// Exporting a sheet to .kicad_sch and importing it back keeps paper, title block, symbols (id, reference, value, rotation, mirror), wires, junctions, labels and text.
    /// シートを.kicad_schへ書き出して読み戻すと、用紙・表題欄・シンボル(種類・参照記号・型番・回転・ミラー)・配線・ジャンクション・ラベル・注記が保たれる。
    #[test]
    fn export_then_import_round_trips_the_sheet() {
        let sheet = export_fixture();
        let (text, _report) = export_kicad_sch(&sheet, &defs(&sheet));
        let (project, report) = import_kicad_sch(&text, "往復").unwrap();
        let back = &project.sheets[0];
        assert_eq!(back.size, PaperSize::A4);
        assert_eq!(back.orientation, Orientation::Portrait);
        assert_eq!(back.title_block.title, "動力\"系統\"図");
        assert_eq!(back.title_block.company, "サンプル社");
        assert!(report.skipped.is_empty(), "{:?}", report.skipped);
        assert_eq!(report.symbols, 2);
        let k1 = back
            .entities
            .values()
            .find_map(|e| match e {
                Entity::Symbol(s) if s.reference == "K1" => Some(s),
                _ => None,
            })
            .expect("K1");
        assert_eq!(k1.symbol_id, "relay_coil");
        assert_eq!(k1.value, "MY2N");
        assert_eq!(k1.rotation, 90);
        assert!(k1.mirror);
        assert_eq!((k1.at.x, k1.at.y), (100.0, 50.0));
        let tb1 = back
            .entities
            .values()
            .find_map(|e| match e {
                Entity::Symbol(s) if s.reference == "TB1" => Some(s),
                _ => None,
            })
            .expect("TB1");
        assert_eq!(tb1.symbol_id, "terminal_block_3p");
        assert_eq!(report.junctions, 1);
        let texts: Vec<&str> = back
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::Text(t) => Some(t.text.as_str()),
                _ => None,
            })
            .collect();
        assert!(texts.contains(&"注記 \"A\"\n2行目"), "{texts:?}");
    }

    /// On a panel layout sheet at 1:5 a note lands at its place on the paper with its paper text height, so it stays on the KiCad page.
    /// 尺度1:5の盤レイアウトシートの注記は、用紙上の位置と用紙上の文字の高さで書き出され、KiCadのページに収まる。
    #[test]
    fn a_note_on_a_scaled_panel_sheet_lands_at_its_place_on_the_page() {
        let mut sheet = export_fixture();
        sheet.kind = madake_base::model::SheetKind::Panel;
        sheet.scale = 5;
        for e in sheet.entities.values_mut() {
            if let Entity::Text(t) = e {
                t.at = madake_base::geometry::Point::new(1000.0, 500.0);
            }
        }
        let (text, _) = export_kicad_sch(&sheet, &defs(&sheet));
        assert!(text.contains("(at 200 100 0) (effects (font (size 3 3))"), "{text}");
    }

    /// Everything else a scaled panel sheet can carry into KiCad (wires, junctions, labels, wire numbers, harness outlines, symbols) moves to its place on the paper too, and labels stay on their wires.
    /// 尺度のある盤レイアウトシートからKiCadへ書き出すほかの要素 (配線・接続点・ラベル・線番・ハーネス境界・シンボル) も用紙上の位置になり、線番は配線の上に載る。
    #[test]
    fn every_exported_element_of_a_scaled_panel_sheet_is_placed_on_the_paper() {
        let mut sheet = export_fixture();
        sheet.kind = madake_base::model::SheetKind::Panel;
        sheet.scale = 5;
        let (text, _) = export_kicad_sch(&sheet, &defs(&sheet));
        assert!(text.contains("(wire (pts (xy 2 2) (xy 8 2))"), "{text}");
        assert!(text.contains("(junction (at 8 2)"), "{text}");
        assert!(text.contains("(label \"24V\" (at 12 16 0)"), "{text}");
        // 線番は、ハーネスの囲みの線 (y=1) をよけて、配線の上を左へ寄る
        assert!(text.contains("(label \"101\" (at 2.625 2 0)"), "{text}");
        assert!(text.contains("(polyline (pts (xy 1 1) (xy 9 1) (xy 9 7) (xy 1 7) (xy 1 1))"), "{text}");
        assert!(text.contains("(text \"W1\" (at 1 0 0)"), "{text}");
        assert!(text.contains("(lib_id \"MadakeCAD:relay_coil\") (at 20 10 90)"), "{text}");
    }

    /// A wire drawn as a polyline is exported as one two-point KiCad wire per segment.
    /// 折れ線で描いた配線は、セグメントごとに2点のKiCad wireとして書き出される。
    #[test]
    fn polyline_wires_are_split_into_segments() {
        let sheet = export_fixture();
        let (text, _report) = export_kicad_sch(&sheet, &defs(&sheet));
        let root = parse_sexpr(&text).unwrap();
        let wires: Vec<_> = root.children("wire").collect();
        assert_eq!(wires.len(), 2);
        for w in &wires {
            assert_eq!(w.child("pts").unwrap().children("xy").count(), 2);
        }
    }

    /// Every symbol used on the sheet is embedded once in lib_symbols with its graphics and pins, so KiCad opens the file without MadakeCAD libraries.
    /// シートで使うシンボルは図形とピンごとにlib_symbolsへ1回だけ埋め込まれ、KiCad側にライブラリが無くても開ける。
    #[test]
    fn used_symbols_are_embedded_in_lib_symbols() {
        let sheet = export_fixture();
        let (text, _report) = export_kicad_sch(&sheet, &defs(&sheet));
        let root = parse_sexpr(&text).unwrap();
        let libs = root.child("lib_symbols").unwrap();
        let names: Vec<&str> = libs.children("symbol").filter_map(|s| s.arg_str(0)).collect();
        assert_eq!(names, vec!["MadakeCAD:relay_coil", "MadakeCAD:terminal_block_3p"]);
        let tb = libs
            .children("symbol")
            .find(|s| s.arg_str(0) == Some("MadakeCAD:terminal_block_3p"))
            .unwrap();
        let pins = tb
            .children("symbol")
            .flat_map(|unit| unit.children("pin").collect::<Vec<_>>())
            .count();
        assert_eq!(pins, 6, "端子台3極は左右貫通で6ピン");
    }

    /// Each distinct block shape is its own KiCad lib_symbol (MadakeCAD:block for the template, block_<hash> otherwise) with numbered pins and filled graphics as KiCad fill; equal shapes share one, and a block whose pin table cannot be read is reported as unresolved, not exported as the template box.
    /// ブロックは形ごとに別のlib_symbolになる(見本はMadakeCAD:block、他はblock_<ハッシュ>)。ピン番号つきで、塗りはKiCadの塗りになり、同じ形は1つを共有する。ピン表を読めないブロックは見本の箱にせず書けなかったものとして報告する。
    #[test]
    fn each_block_shape_is_its_own_kicad_lib_symbol() {
        let mut sheet = madake_base::block::export_blocks_sheet();
        let bad = madake_base::block::test_block("BX", "", 240.0, 40.0, "not json");
        sheet.entities.insert(bad.id(), bad);
        let (text, report) = export_kicad_sch(&sheet, &defs(&sheet));
        assert!(
            report.skipped.iter().any(|s| s.starts_with("symbol x1")),
            "{:?}",
            report.skipped
        );
        let root = parse_sexpr(&text).unwrap();
        let libs = root.child("lib_symbols").unwrap();
        let names: Vec<&str> = libs.children("symbol").filter_map(|s| s.arg_str(0)).collect();
        assert_eq!(names.iter().filter(|n| **n == "MadakeCAD:block").count(), 1, "{names:?}");
        let shaped: Vec<&&str> = names
            .iter()
            .filter(|n| {
                n.strip_prefix("MadakeCAD:block_").is_some_and(|h| {
                    h.len() == 16 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
                })
            })
            .collect();
        assert_eq!(shaped.len(), 3, "{names:?}");
        assert_eq!(names.len(), 4, "{names:?}");
        let tops: Vec<&SExpr> = root.children("symbol").collect();
        let top = |r: &str| -> &SExpr {
            tops.iter()
                .copied()
                .find(|s| {
                    s.children("property")
                        .any(|p| p.arg_str(0) == Some("Reference") && p.arg_str(1) == Some(r))
                })
                .unwrap()
        };
        let lib_of = |r: &str| top(r).child("lib_id").and_then(|l| l.arg_str(0)).unwrap().to_string();
        assert_eq!(lib_of("B1"), lib_of("B2"));
        assert_eq!(lib_of("B0"), "MadakeCAD:block");
        assert!(lib_of("B1") != lib_of("B8") && lib_of("B1") != lib_of("BU") && lib_of("B8") != lib_of("BU"));
        assert_eq!(top("B8").children("pin").count(), 8);
        assert!(!tops.iter().any(|s| s
            .children("property")
            .any(|p| p.arg_str(1) == Some("BX"))));
        let lib = |name: &str| libs.children("symbol").find(|s| s.arg_str(0) == Some(name)).unwrap();
        let b8 = lib(&lib_of("B8"));
        let pins: Vec<&SExpr> = b8.children("symbol").flat_map(|u| u.children("pin")).collect();
        assert_eq!(pins.len(), 8);
        let mut numbers: Vec<String> = pins
            .iter()
            .map(|p| p.child("number").and_then(|n| n.arg_str(0)).unwrap().to_string())
            .collect();
        numbers.sort();
        assert_eq!(numbers, ["1", "2", "3", "4", "5", "6", "7", "8"]);
        assert!(pins
            .iter()
            .any(|p| p.child("name").and_then(|n| n.arg_str(0)) == Some("OUT")));
        let bu = lib(&lib_of("BU"));
        let filled = bu
            .children("symbol")
            .flat_map(|u| u.children("rectangle"))
            .any(|r| {
                r.child("fill").and_then(|f| f.child("type")).and_then(|t| t.arg_str(0)) == Some("outline")
            });
        assert!(filled, "コネクタの塗り矩形がoutline塗りで出ていない");
    }

    /// Our per-shape block lib_symbols import back as blocks that keep their pin table (block_pins) instead of being skipped.
    /// 自前の形ごとのブロックlib_symbolは、スキップされずにピン表(block_pins)を保ったブロックとして読み戻せる。
    #[test]
    fn our_block_lib_symbols_import_back_as_blocks_with_their_pin_table() {
        let sheet = madake_base::block::export_blocks_sheet();
        let (text, _) = export_kicad_sch(&sheet, &defs(&sheet));
        let (project, report) = import_kicad_sch(&text, "往復").unwrap();
        assert!(report.skipped.is_empty(), "{:?}", report.skipped);
        assert_eq!(report.symbols, 5);
        let syms: Vec<&SymbolInstance> = entities_of(&project.sheets[0])
            .into_iter()
            .filter_map(|e| match e {
                Entity::Symbol(s) => Some(s),
                _ => None,
            })
            .collect();
        assert_eq!(syms.len(), 5);
        assert!(syms.iter().all(|s| s.symbol_id == "block"));
        let b8 = syms.iter().find(|s| s.reference == "B8").unwrap();
        let orig = sheet
            .entities
            .values()
            .find_map(|e| match e {
                Entity::Symbol(s) if s.reference == "B8" => Some(s),
                _ => None,
            })
            .unwrap();
        assert_eq!(b8.attrs["block_pins"], orig.attrs["block_pins"]);
    }

    /// A 2.5 mm block with numbers inside exported to KiCad imports back with its pitch and number position, and its pins are where they were.
    /// 番号を内側に描く2.5mm間隔のブロックは、KiCadへ書き出して読み戻しても間隔と番号の位置を保ち、ピンの位置も変わらない。
    #[test]
    fn a_fine_block_survives_a_kicad_round_trip() {
        let (sheet, orig) = madake_base::block::fine_block_sheet();
        let (text, _) = export_kicad_sch(&sheet, &defs(&sheet));
        let (project, report) = import_kicad_sch(&text, "往復").unwrap();
        assert!(report.skipped.is_empty(), "{:?}", report.skipped);
        let back = entities_of(&project.sheets[0])
            .into_iter()
            .find_map(|e| match e {
                Entity::Symbol(s) => Some(s),
                _ => None,
            })
            .expect("ブロックが読み戻される");
        assert_eq!(back.attrs["block_pitch"], "2.5");
        assert_eq!(back.attrs["block_numbers"], "inside");
        assert_eq!(madake_base::block::drawn_like(&back.attrs), madake_base::block::drawn_like(&orig));
    }

    /// A block with feed-through pins (one number on opposite sides) exports to KiCad with both pins and imports back as the same block.
    /// 貫通ピン (向かい合う辺に同じ番号) を持つブロックは、KiCadへ2本のピンとして書き出され、読み戻しても同じブロックに戻る。
    #[test]
    fn a_feedthrough_block_survives_a_kicad_round_trip() {
        let mut sheet = Sheet::new("S", PaperSize::A3, Orientation::Landscape);
        let block = madake_base::block::test_block(
            "CN1",
            "",
            60.0,
            50.0,
            r#"{"left":[{"no":"1","name":"P"},{"no":"2","name":"N"}],"right":[{"no":"1","name":"P"},{"no":"2","name":"N"}]}"#,
        );
        let Entity::Symbol(orig) = &block else { panic!("ブロックはシンボル") };
        let orig = orig.clone();
        sheet.entities.insert(block.id(), block);
        let (text, _) = export_kicad_sch(&sheet, &defs(&sheet));
        let (project, report) = import_kicad_sch(&text, "往復").unwrap();
        assert!(report.skipped.is_empty(), "{report:?}");
        let back = entities_of(&project.sheets[0])
            .into_iter()
            .find_map(|e| match e {
                Entity::Symbol(s) => Some(s),
                _ => None,
            })
            .expect("ブロックが読み戻される");
        assert_eq!(madake_base::block::drawn_like(&back.attrs), madake_base::block::drawn_like(&orig.attrs));
        let def = madake_base::block::block_symbol(&back.attrs).unwrap();
        assert_eq!(def.pins.iter().filter(|p| p.number == "1").count(), 2);
    }

    /// The KiCad export of a block without the pitch and number attributes does not mention them.
    /// 間隔と番号の属性を持たないブロックのKiCad書き出しには、その2つの属性は現れない。
    #[test]
    fn a_plain_block_kicad_export_does_not_mention_pitch_or_numbers() {
        let sheet = madake_base::block::export_blocks_sheet();
        let (text, _) = export_kicad_sch(&sheet, &defs(&sheet));
        assert!(text.contains("block_pins"));
        for word in ["block_pitch", "block_numbers"] {
            assert!(!text.contains(word), "{word}");
        }
    }

    /// A wire number becomes a KiCad label on the numbered net, so the net keeps its name in KiCad and on re-import.
    /// 線番はそのネット上のKiCadラベルになり、KiCadでも再インポート後もネット名として残る。
    #[test]
    fn wire_numbers_become_labels() {
        let sheet = export_fixture();
        let (text, _report) = export_kicad_sch(&sheet, &defs(&sheet));
        let root = parse_sexpr(&text).unwrap();
        let labels: Vec<&str> = root.children("label").filter_map(|l| l.arg_str(0)).collect();
        assert!(labels.contains(&"101"), "{labels:?}");
        assert!(labels.contains(&"24V"), "{labels:?}");
        let (project, _) = import_kicad_sch(&text, "往復").unwrap();
        let nets = madake_base::netlist::extract_netlist(&project.sheets[0], &[]);
        assert!(nets.iter().any(|n| n.name == "101"), "{:?}", nets.iter().map(|n| &n.name).collect::<Vec<_>>());
    }

    /// Tag attributes on a label (direction, destination text, flow) are not exported, like the tag itself, but the label keeps its name in KiCad.
    /// ラベルのタグの属性 (向き・行き先の文字・先端の置き方) はタグそのものと同じく書き出されないが、ラベルは名前のままKiCadに残る。
    #[test]
    fn tag_attributes_are_dropped_but_the_label_name_stays() {
        let mut sheet = export_fixture();
        for e in sheet.entities.values_mut() {
            if let Entity::NetLabel(l) = e {
                l.attrs.insert("tag".into(), "right".into());
                l.attrs.insert("tag_dest".into(), "Field box".into());
                l.attrs.insert("tag_flow".into(), "out".into());
            }
        }
        sheet.xref_style = madake_base::model::XrefStyle::SheetName;
        let (text, _report) = export_kicad_sch(&sheet, &defs(&sheet));
        assert!(!text.contains("Field box") && !text.contains("tag_flow"));
        let root = parse_sexpr(&text).unwrap();
        let labels: Vec<&str> = root.children("label").filter_map(|l| l.arg_str(0)).collect();
        assert!(labels.contains(&"24V"), "{labels:?}");
    }

    /// A harness boundary is exported as a dashed closed polyline plus a text with its name.
    /// ハーネス境界は破線の閉じた多角形と、その名前の注記として書き出される。
    #[test]
    fn harness_becomes_dashed_polyline_with_name() {
        let sheet = export_fixture();
        let (text, _report) = export_kicad_sch(&sheet, &defs(&sheet));
        let root = parse_sexpr(&text).unwrap();
        let poly = root.children("polyline").next().expect("polyline");
        assert_eq!(poly.child("pts").unwrap().children("xy").count(), 5, "閉じるため始点を再掲");
        assert_eq!(
            poly.child("stroke").unwrap().child("type").unwrap().arg_str(0),
            Some("dash")
        );
        assert!(root.children("text").any(|t| t.arg_str(0) == Some("W1")));
    }

    /// Quotes, backslashes and newlines in text are escaped so the exported file parses and reads back unchanged.
    /// 注記内の引用符・バックスラッシュ・改行はエスケープされ、書き出したファイルは正しく解釈されて同じ文字列に戻る。
    #[test]
    fn strings_are_escaped_and_read_back() {
        assert_eq!(esc("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
        let e = parse_sexpr(&format!("(text {})", esc("a\"b\\c\nd"))).unwrap();
        assert_eq!(e.arg_str(0), Some("a\"b\\c\nd"));
    }

    /// Importing a schematic exported by MadakeCAD resolves "MadakeCAD:<id>" library ids directly, including parametric terminal blocks and connectors.
    /// MadakeCADが書き出した回路図の"MadakeCAD:<id>"ライブラリidは、端子台・コネクタの動的シンボルも含めそのまま同じシンボルに戻る。
    #[test]
    fn madakecad_lib_ids_resolve_directly_on_import() {
        let text = r##"(kicad_sch (version 20250114) (generator "madakecad") (paper "A3")
  (symbol (lib_id "MadakeCAD:connector_12p") (at 10 10 0) (property "Reference" "J1" (at 0 0 0)) (property "Value" "" (at 0 0 0)))
  (symbol (lib_id "MadakeCAD:no_such_symbol") (at 20 10 0) (property "Reference" "X1" (at 0 0 0)) (property "Value" "" (at 0 0 0)))
)"##;
        let (project, report) = import_kicad_sch(text, "t").unwrap();
        let ids: Vec<String> = project.sheets[0]
            .entities
            .values()
            .filter_map(|e| match e {
                Entity::Symbol(s) => Some(s.symbol_id.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(ids, vec!["connector_12p"]);
        assert_eq!(report.skipped, vec!["MadakeCAD:no_such_symbol x1"]);
    }

    /// A dashed wire with its own weight exports to KiCad as a dashed stroke of that width and imports back dashed with the same weight; a plain wire stays solid with no weight of its own.
    /// 自分の太さを持つ破線の配線は、KiCadへその太さの破線として書き出され、読み戻しても破線・同じ太さになる。普通の配線は実線・太さなしのまま。
    #[test]
    fn a_dashed_wire_survives_a_kicad_round_trip() {
        let mut sheet = Sheet::new("S", PaperSize::A3, Orientation::Landscape);
        let wire = |y: f64, dashed: bool, weight: Option<f64>| {
            Entity::Wire(Wire {
                id: uuid::Uuid::new_v4(),
                points: vec![madake_base::geometry::Point::new(50.0, y), madake_base::geometry::Point::new(100.0, y)],
                color: "black".into(),
                sq: 0.0,
                length_m: None,
                length_source: Default::default(),
                part_no: None,
                net: None,
                dashed,
                weight_mm: weight,
                net_fixed: false,
                number: None,
                net_name: None,
            })
        };
        for e in [wire(50.0, true, Some(2.0)), wire(60.0, false, None)] {
            sheet.entities.insert(e.id(), e);
        }
        let (text, _) = export_kicad_sch(&sheet, &defs(&sheet));
        assert!(text.contains("(stroke (width 2) (type dash))"), "{text}");
        let (project, _) = import_kicad_sch(&text, "往復").unwrap();
        let mut wires: Vec<(f64, bool, Option<f64>)> = entities_of(&project.sheets[0])
            .into_iter()
            .filter_map(|e| match e {
                Entity::Wire(w) => Some((w.points[0].y, w.dashed, w.weight_mm)),
                _ => None,
            })
            .collect();
        wires.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        assert_eq!(wires, vec![(50.0, true, Some(2.0)), (60.0, false, None)]);
    }

    /// A block whose pins have no numbers exports to KiCad keyed by pin name, and a block with spacer and caption rows and a text size imports back drawn the same, with the same pin table.
    /// 番号のないピンだけのブロックは、ピン名を鍵にしてKiCadへ書き出される。見出し・すき間の行と文字の高さを持つブロックは、読み戻しても同じ絵・同じピン表に戻る。
    #[test]
    fn unnumbered_pins_and_pin_rows_survive_a_kicad_round_trip() {
        let sheet = madake_base::block::rows_block_sheet();
        let (text, _) = export_kicad_sch(&sheet, &defs(&sheet));
        let root = parse_sexpr(&text).unwrap();
        let mut keys: Vec<String> = Vec::new();
        fn walk(n: &SExpr, keys: &mut Vec<String>) {
            if n.name() == Some("pin") {
                if let Some(num) = n.child("number").and_then(|c| c.arg_str(0)) {
                    keys.push(num.to_string());
                }
            }
            if let SExpr::List(items) = n {
                for c in items {
                    walk(c, keys);
                }
            }
        }
        walk(&root, &mut keys);
        for key in ["EN", "IN", "OUT", "VIN", "7", "1"] {
            assert!(keys.iter().any(|k| k == key), "{key}: {keys:?}");
        }
        let (project, report) = import_kicad_sch(&text, "往復").unwrap();
        assert!(report.skipped.is_empty(), "{report:?}");
        for reference in ["BN", "BR"] {
            let back = entities_of(&project.sheets[0])
                .into_iter()
                .find_map(|e| match e {
                    Entity::Symbol(s) if s.reference == reference => Some(s),
                    _ => None,
                })
                .expect("ブロックが読み戻される");
            let orig = sheet
                .entities
                .values()
                .find_map(|e| match e {
                    Entity::Symbol(s) if s.reference == reference => Some(s),
                    _ => None,
                })
                .unwrap();
            assert_eq!(back.attrs, orig.attrs, "{reference}");
            assert_eq!(madake_base::block::drawn_like(&back.attrs), madake_base::block::drawn_like(&orig.attrs), "{reference}");
        }
    }

    /// A view block exported to KiCad imports back as a view, and a plain block does not become one.
    /// 部分表示のブロックはKiCadへ書き出して読み戻しても部分表示のままで、印の無い普通のブロックが部分表示になることはない。
    #[test]
    fn a_view_block_survives_a_kicad_round_trip() {
        let mut sheet = Sheet::new("S", PaperSize::A3, Orientation::Landscape);
        for e in [
            madake_base::block::test_view("U7", "P24X", 60.0, 50.0, r#"{"left":[{"no":"1","name":"A"}]}"#),
            madake_base::block::test_block("U8", "P24X", 160.0, 50.0, r#"{"left":[{"no":"1","name":"A"}]}"#),
        ] {
            sheet.entities.insert(e.id(), e);
        }
        let (text, _) = export_kicad_sch(&sheet, &defs(&sheet));
        let (project, report) = import_kicad_sch(&text, "往復").unwrap();
        assert!(report.skipped.is_empty(), "{report:?}");
        let back = |reference: &str| {
            entities_of(&project.sheets[0])
                .into_iter()
                .find_map(|e| match e {
                    Entity::Symbol(s) if s.reference == reference => Some(s),
                    _ => None,
                })
                .expect("ブロックが読み戻される")
        };
        assert!(madake_base::block::is_view(&back("U7")));
        assert!(!madake_base::block::is_view(&back("U8")));
    }

    /// When a jumper joins wires numbered 5 and 6, the KiCad file has a label for each of the two numbers.
    /// 渡りで線番5と6の配線がつながっていても、KiCadには5と6の両方のラベルが書き出される。
    #[test]
    fn kicad_labels_both_wire_numbers_of_a_jumpered_net() {
        let names: Vec<String> =
            exported_labels(&madake_base::svg::jumpered_numbered_sheet("5", "6")).into_iter().map(|(n, _)| n).collect();
        assert_eq!(names, vec!["5", "6"]);
    }

    /// 書き出したKiCadのラベルの (名前, Y座標)。名前、Y座標の順。
    fn exported_labels(sheet: &Sheet) -> Vec<(String, f64)> {
        let (text, _) = export_kicad_sch(sheet, &defs(sheet));
        let root = parse_sexpr(&text).unwrap();
        let mut labels: Vec<(String, f64)> = root
            .children("label")
            .map(|l| {
                let y = l.children("at").next().and_then(|a| a.arg_num(1)).unwrap();
                (l.arg_str(0).unwrap().to_string(), y)
            })
            .collect();
        labels.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        labels
    }

    /// When two wires that are not connected both carry number 5, the KiCad file has a label 5 on each of them.
    /// つながっていない2本の配線がどちらも線番5のとき、KiCadにはそれぞれの配線に5のラベルが書き出される。
    #[test]
    fn kicad_labels_the_same_wire_number_on_each_unconnected_net() {
        let labels = exported_labels(&madake_base::svg::numbered_rows_sheet(&["5", "5"]));
        assert_eq!(labels, vec![("5".to_string(), 50.0), ("5".to_string(), 70.0)]);
    }

    /// Number 5 on a net that has its own net label is left out, but another net also numbered 5 still gets its label.
    /// ネットラベルのあるネットの線番5は書き出されないが、別のネットの線番5はラベルとして書き出される。
    #[test]
    fn kicad_keeps_a_number_that_is_also_written_on_a_labelled_net() {
        let mut sheet = madake_base::svg::numbered_rows_sheet(&["5", "5"]);
        let label = Entity::NetLabel(NetLabel {
            id: uuid::Uuid::new_v4(),
            at: madake_base::geometry::Point::new(50.0, 50.0),
            name: "P24".into(),
            rotation: 0,
            attrs: Default::default(),
        });
        sheet.entities.insert(label.id(), label);
        assert_eq!(exported_labels(&sheet), vec![("5".to_string(), 70.0), ("P24".to_string(), 50.0)]);
    }

    /// In KiCad the reference and the part number of a breaker on vertical wires are written to its left, and every wire number stays attached to its own wire.
    /// 縦の配線の途中にある遮断器の参照記号と型番は、KiCadでも左側に書かれ、線番は自分の配線の上に付いたままになる。
    #[test]
    fn kicad_moves_crossed_texts_like_the_drawing() {
        let sheet = crate::label_fixture::motor_starter();
        let (text, _) = export_kicad_sch(&sheet, &defs(&sheet));
        assert!(text.contains("(property \"Reference\" \"CB1\" (at 93 "), "{text}");
        let line = text.lines().find(|l| l.contains("(property \"Value\"") && l.contains("SAMPLE-CB3")).unwrap();
        assert!(line.contains("(justify right)"), "{line}");
        let label = text.lines().find(|l| l.contains("(label") && l.contains("S2")).unwrap();
        assert!(label.contains("(at 100 ") && label.contains(" 90) "), "{label}");
        let (project, _) = import_kicad_sch(&text, "往復").unwrap();
        let nets = madake_base::netlist::extract_netlist(&project.sheets[0], &[]);
        for no in ["S1", "S2", "S3", "U1", "U2", "U3"] {
            assert!(nets.iter().any(|n| n.name == no), "{no}");
        }
    }

    /// Wire numbers are exported to KiCad even from a sheet set to hide them, because KiCad uses them as net names.
    /// 線番を描かない設定のシートでも、KiCadではネットの名前になるので、線番は書き出される。
    #[test]
    fn kicad_keeps_wire_numbers_of_a_sheet_that_hides_them() {
        let mut sheet = madake_base::svg::numbered_rows_sheet(&["5"]);
        sheet.hide_wire_numbers = true;
        assert_eq!(exported_labels(&sheet), vec![("5".to_string(), 50.0)]);
    }

    /// Every kind of element the KiCad import cannot bring in is listed with how many there were.
    /// KiCadから読み込めない要素は、種類ごとに件数が一覧になる。
    #[test]
    fn import_counts_every_kind_it_leaves_out() {
        for kind in ["sheet", "bus", "bus_entry", "no_connect", "polyline", "rectangle", "circle", "arc", "bezier", "text_box", "image", "table", "netclass_flag", "rule_area"] {
            let input = format!("(kicad_sch ({kind}) ({kind}))");
            let (_, report) = import_kicad_sch(&input, "t").unwrap();
            assert_eq!(report.skipped_items, vec![SkippedItem { kind, count: 2 }], "{kind}");
        }
    }

    /// The elements left out by the KiCad import are also announced in one warning with their Japanese names.
    /// 読み込まなかった要素は、日本語の名前と件数を並べた1件の警告でも知らされる。
    #[test]
    fn import_warns_about_the_elements_it_leaves_out() {
        let (_, report) = import_kicad_sch("(kicad_sch (bus) (sheet) (bus))", "t").unwrap();
        let warning = "読み込まなかった要素: 階層シート 1件、バス 2件";
        assert!(report.warnings.iter().any(|w| w == warning), "{:?}", report.warnings);
    }

    /// A file where everything can be imported has an empty list of left-out elements and no warning about them.
    /// すべて読み込めるファイルでは、読み込まなかった要素の一覧は空で、警告も出ない。
    #[test]
    fn import_with_nothing_left_out_reports_an_empty_list() {
        let (_, report) = import_kicad_sch(FIXTURE, "t").unwrap();
        assert!(report.skipped_items.is_empty(), "{:?}", report.skipped_items);
        assert!(!report.warnings.iter().any(|w| w.starts_with("読み込まなかった要素")));
    }
}

#[cfg(test)]
mod caption_direction_tests {
    use super::export_kicad_sch;
    use madake_base::block::test_block;
    use madake_base::model::{Entity, Orientation, PaperSize, Sheet};

    /// The wire number of a vertical wire is written to its left in KiCad too, as in the drawing, so it does not run into the wire on its right; on a horizontal wire the label is unchanged.
    /// 縦の配線の線番は、KiCadでも図面と同じく配線の左に書かれ、右隣の配線に掛からない。横の配線のラベルは変わらない。
    #[test]
    fn the_label_of_a_vertical_wire_is_written_to_its_left() {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        for (points, net) in [([(50.0, 40.0), (50.0, 80.0)], "101"), ([(100.0, 60.0), (140.0, 60.0)], "102")] {
            let points = points.map(|(x, y)| madake_base::Point::new(x, y)).to_vec();
            let e: Entity = serde_json::from_value(serde_json::json!({
                "kind": "wire", "id": madake_base::EntityId::new_v4(), "points": points, "net": net,
            }))
            .unwrap();
            sheet.entities.insert(e.id(), e);
        }
        let (sch, _) = export_kicad_sch(&sheet, &[]);
        assert!(sch.contains("(label \"101\" (at 50 60 180) (effects (font (size 1.27 1.27)) (justify right bottom)))"), "{sch}");
        assert!(sch.contains("(label \"102\" (at 120 60 0) (effects (font (size 1.27 1.27)) (justify left bottom)))"), "{sch}");
    }

    /// In a KiCad schematic the reference of a turned or mirrored part reads horizontally and grows away from the part: KiCad turns and flips a field together with its symbol, so the exported angle and justification undo that (checked against the KiCad 10 plot for all eight orientations).
    /// KiCadの回路図でも、回した部品や裏返した部品の参照記号は横書きで、部品から離れる側へ伸びる。KiCadは文字をシンボルと一緒に回して裏返すので、書き出す角度と寄せ方でそれを打ち消す (8通りの向きをKiCad 10の作図で確認した値)。
    #[test]
    fn captions_of_turned_and_mirrored_parts_stay_level_and_outside_the_part() {
        let expected = [
            (0, false, 0, "right"),
            (90, false, 90, "right"),
            (180, false, 0, "left"),
            (270, false, 90, "left"),
            (0, true, 0, "left"),
            (90, true, 90, "right"),
            (180, true, 0, "right"),
            (270, true, 90, "left"),
        ];
        for (rotation, mirror, angle, side) in expected {
            let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
            // どの向きでも上辺にピンがあり、参照記号は左上の角へ右揃えになる
            let pins = r#"{"top":[{"no":"1"}],"left":[{"no":"2"}],"right":[{"no":"3"}],"bottom":[{"no":"4"}]}"#;
            let mut block = test_block("A1", "SAMPLE", 100.0, 100.0, pins);
            let Entity::Symbol(inst) = &mut block else { unreachable!() };
            (inst.rotation, inst.mirror) = (rotation, mirror);
            sheet.entities.insert(block.id(), block);
            let (sch, _) = export_kicad_sch(&sheet, &madake_base::symbol::sheet_symbol_defs(&sheet));
            let line = sch.lines().find(|l| l.contains("(property \"Reference\" \"A1\"")).unwrap();
            assert!(line.contains(&format!(" {angle}) (effects")), "{rotation} {mirror}: {line}");
            assert!(line.contains(&format!("(justify {side})")), "{rotation} {mirror}: {line}");
        }
    }
}

#[cfg(test)]
mod orientation_tests {
    use super::*;
    use madake_base::geometry::Point;

    const EIGHT: [(u16, bool); 8] =
        [(0, false), (90, false), (180, false), (270, false), (0, true), (90, true), (180, true), (270, true)];

    /// KiCadの決まり (反時計回りに回してから、mirror xで上下、mirror yで左右を入れ替える)。座標は下向きが正。
    fn in_kicad(p: Point, angle: u16, mirror: &str) -> Point {
        let turned = match angle {
            90 => Point::new(p.y, -p.x),
            180 => Point::new(-p.x, -p.y),
            270 => Point::new(-p.y, p.x),
            _ => p,
        };
        match mirror {
            "x" => Point::new(turned.x, -turned.y),
            "y" => Point::new(-turned.x, turned.y),
            _ => turned,
        }
    }

    fn sheet_of(entities: Vec<serde_json::Value>) -> Sheet {
        let mut sheet = Sheet::new("t", PaperSize::A2, Orientation::Landscape);
        for e in entities {
            let e: Entity = serde_json::from_value(e).unwrap();
            sheet.entities.insert(e.id(), e);
        }
        sheet
    }

    fn symbols_of(sheet: &Sheet) -> Vec<&SymbolInstance> {
        sheet.entities.values().filter_map(|e| if let Entity::Symbol(s) = e { Some(s) } else { None }).collect()
    }

    fn eight_parts(symbol_id: &str) -> Sheet {
        sheet_of(EIGHT.iter().enumerate().map(|(i, (rotation, mirror))| serde_json::json!({
            "kind": "symbol", "id": madake_base::EntityId::new_v4(), "symbol_id": symbol_id, "reference": format!("S{i}"), "value": "",
            "at": {"x": 50.0 + 40.0 * i as f64, "y": 100.0}, "rotation": rotation, "mirror": mirror,
        })).collect())
    }

    /// In the exported file every part, turned by 0 to 270 degrees and mirrored or not, has its pins where KiCad draws them at the ends of the wires of the drawing, and reading the file back gives the same rotation and mirror (KiCad turns counterclockwise and then mirrors; checked with the netlist of kicad-cli 10).
    /// 0度から270度まで回した部品は、反転の有無によらず、書き出したファイルをKiCadで開いてもピンが図面と同じ配線の端に付き、読み戻すと回転と反転が元のままになる (KiCadは反時計回りに回してから反転する。kicad-cli 10のネットリストで確認した決まり)。
    #[test]
    fn exported_parts_have_their_pins_on_their_wires_in_kicad() {
        for id in ["diode", "contactor_3p", "terminal_block_3p"] {
            let sheet = eight_parts(id);
            let defs = madake_base::symbol::sheet_symbol_defs(&sheet);
            let (text, _) = export_kicad_sch(&sheet, &defs);
            let root = parse_sexpr(&text).unwrap();
            let (project, _) = import_kicad_sch(&text, "t").unwrap();
            for inst in symbols_of(&sheet) {
                let reference = |s: &SExpr| s.children("property").find(|p| p.arg_str(0) == Some("Reference")).and_then(|p| p.arg_str(1)) == Some(&inst.reference);
                let placed = root.children("symbol").find(|s| reference(s)).unwrap();
                let (x, y, angle) = read_at(placed).unwrap();
                let mirror = placed.child("mirror").and_then(|m| m.arg_str(0)).unwrap_or("");
                let def = defs.iter().find(|d| d.id == inst.symbol_id).unwrap();
                for (pin, (_, at)) in def.pins.iter().zip(madake_base::netlist::pin_positions(inst, def)) {
                    let p = in_kicad(pin.at, angle as u16, mirror);
                    assert!((x + p.x - at.x).abs() < 1e-6 && (y + p.y - at.y).abs() < 1e-6, "{id} {} {} pin {}", inst.rotation, inst.mirror, pin.number);
                }
                let back = symbols_of(&project.sheets[0]).into_iter().find(|s| s.reference == inst.reference).unwrap();
                assert_eq!((back.rotation, back.mirror), (inst.rotation, inst.mirror), "{id}");
            }
        }
    }

    /// Parts from KiCad's own library come in with their pins pointing the same way as in KiCad, for all four angles, plain and with `mirror x` or `mirror y`: a resistor that stands upright in KiCad stands upright, and a diode keeps its cathode on the same side.
    /// KiCadのライブラリの部品は、4つの角度と、反転なし・`mirror x`・`mirror y`の全てで、ピンがKiCadと同じ方を向いて読み込まれる。KiCadで縦の抵抗器は縦に、ダイオードはカソードが同じ側に置かれる。
    #[test]
    fn parts_saved_by_kicad_keep_their_direction() {
        // (lib_id, 本モデルのピン番号ごとのKiCadのピンの位置 (上向きが正), 埋め込まれた定義のピン)
        let parts = [
            ("Device:R", [("1", 0.0, 3.81), ("2", 0.0, -3.81)], [("1", "", 0.0, 3.81), ("2", "", 0.0, -3.81)]),
            ("Device:D", [("1", 3.81, 0.0), ("2", -3.81, 0.0)], [("1", "K", -3.81, 0.0), ("2", "A", 3.81, 0.0)]),
            ("Connector_Generic:Conn_01x02", [("1", -5.08, 0.0), ("2", -5.08, -2.54)], [("1", "Pin_1", -5.08, 0.0), ("2", "Pin_2", -5.08, -2.54)]),
        ];
        for (lib_id, expected, pins) in parts {
            let pins: String = pins.iter().map(|(no, name, x, y)| format!(r#"(pin passive line (at {x} {y} 0) (length 2.54) (name "{name}") (number "{no}"))"#)).collect();
            for angle in [0, 90, 180, 270] {
                for mirror in ["", "x", "y"] {
                    let flip = if mirror.is_empty() { String::new() } else { format!("(mirror {mirror})") };
                    let text = format!(
                        r#"(kicad_sch (version 20250114) (generator "eeschema") (generator_version "9.0") (paper "A3")
                          (lib_symbols (symbol "{lib_id}" (symbol "x_1_1" {pins})))
                          (symbol (lib_id "{lib_id}") (at 100 100 {angle}) {flip} (unit 1) (property "Reference" "Z1" (at 0 0 0))))"#
                    );
                    let (project, _) = import_kicad_sch(&text, "t").unwrap();
                    let inst = symbols_of(&project.sheets[0])[0];
                    let def = madake_base::symbol::resolve_symbol(&inst.symbol_id).unwrap();
                    for ((_, at), (no, x, y)) in madake_base::netlist::pin_positions(inst, &def).iter().zip(expected) {
                        let p = in_kicad(Point::new(x, -y), angle, mirror);
                        let (dx, dy) = (at.x - 100.0, at.y - 100.0);
                        let cos = (dx * p.x + dy * p.y) / (dx.hypot(dy) * p.x.hypot(p.y));
                        assert!(cos > 0.85, "{lib_id} {angle} {mirror} pin {no}: {dx} {dy} / {p:?}");
                    }
                }
            }
        }
    }

    /// A file that an earlier MadakeCAD wrote is recognised by its generator and version and read with the angles of that time; the same drawing saved again by KiCad is read as KiCad shows it.
    /// 以前のMadakeCADが書き出したファイルは、書き出したアプリの名前と版で見分けて、当時の角度の決まりで読み込まれる。同じ図面をKiCadで保存し直したファイルは、KiCadでの表示どおりに読み込まれる。
    #[test]
    fn files_of_earlier_versions_are_read_with_their_own_angles() {
        let read = |header: &str| {
            let text = format!(
                r#"(kicad_sch (version 20250114) {header} (paper "A3")
                  (symbol (lib_id "MadakeCAD:diode") (at 50 50 90) (property "Reference" "D1" (at 0 0 0)))
                  (symbol (lib_id "MadakeCAD:diode") (at 90 50 90) (mirror y) (property "Reference" "D2" (at 0 0 0)))
                  (text "NOTE" (at 10 10 90) (effects (font (size 3 3)) (justify left bottom))))"#
            );
            let (project, _) = import_kicad_sch(&text, "t").unwrap();
            let sheet = &project.sheets[0];
            let mut parts: Vec<_> = symbols_of(sheet).iter().map(|s| (s.reference.clone(), s.rotation, s.mirror)).collect();
            parts.sort();
            let note = sheet.entities.values().find_map(|e| if let Entity::Text(t) = e { Some(t.rotation) } else { None });
            (parts[0].1, parts[1].1, parts[1].2, note.unwrap())
        };
        assert_eq!(read(r#"(generator "madakecad") (generator_version "0.1.0")"#), (90, 90, true, 90));
        assert_eq!(read(r#"(generator "madakecad")"#), (90, 90, true, 90));
        assert_eq!(read(r#"(generator "eeschema") (generator_version "9.0")"#), (270, 90, true, 270));
        let (now, _) = export_kicad_sch(&eight_parts("diode"), &[]);
        assert_eq!(angles_of(&parse_sexpr(&now).unwrap()), Angles::Own);
    }

    /// A note turned by 90, 180 or 270 degrees covers the same area of the page in KiCad, which can only draw text that reads from the left or from the bottom, and comes back with its own rotation.
    /// 90度・180度・270度回した注記は、左からか下からだけ読める文字しか描けないKiCadでも、用紙の同じ範囲に書かれ、読み戻すと元の回転になる。
    #[test]
    fn turned_notes_keep_their_place_and_come_back() {
        for (rotation, written) in [
            (0, "(at 60 80 0) (effects (font (size 3 3)) (justify left bottom))"),
            (90, "(at 60 80 90) (effects (font (size 3 3)) (justify right top))"),
            (180, "(at 60 80 0) (effects (font (size 3 3)) (justify right top))"),
            (270, "(at 60 80 90) (effects (font (size 3 3)) (justify left bottom))"),
        ] {
            let sheet = sheet_of(vec![serde_json::json!({"kind": "text", "id": madake_base::EntityId::new_v4(), "at": {"x": 60.0, "y": 80.0}, "text": "NOTE", "height": 3.0, "rotation": rotation})]);
            let (text, _) = export_kicad_sch(&sheet, &[]);
            assert!(text.contains(&format!("(text \"NOTE\" {written}")), "{rotation}: {text}");
            let (project, _) = import_kicad_sch(&text, "t").unwrap();
            let back = project.sheets[0].entities.values().find_map(|e| if let Entity::Text(t) = e { Some(t.rotation) } else { None });
            assert_eq!(back, Some(rotation));
        }
    }
}

#[cfg(test)]
mod block_caption_tests {
    use super::export_kicad_sch;
    use madake_base::block::{block_symbol, test_block};

    /// KiCad's Reference/Value, the device XRef and the tidy text boxes all follow the corner placement of a block with top pins: right-justified, left of the box.
    /// 上辺にピンのあるブロックでは、KiCad の Reference/Value・デバイスXRef・整理用の文字の箱も左上の角 (外形の左・右揃え) に従う。
    #[test]
    fn kicad_xref_and_tidy_follow_the_top_left_corner_captions() {
        let mut sheet = madake_base::model::Sheet::new("t", madake_base::model::PaperSize::A3, madake_base::model::Orientation::Landscape);
        // 外形より広い参照記号: 中央揃えなら右端が外形の右端を越えるので、XRef のXで新旧が区別できる
        let block = test_block("M1-CONVEYOR-DRIVE", "USBハブ", 100.0, 100.0, r#"{"top":[{"no":"1"}],"left":[{"no":"2"}]}"#);
        let madake_base::model::Entity::Symbol(inst) = block.clone() else { unreachable!() };
        sheet.entities.insert(block.id(), block);
        let defs = madake_base::symbol::sheet_symbol_defs(&sheet);
        let def = block_symbol(&inst.attrs).expect("ブロック定義");
        let a = madake_base::svg::caption_anchor(&inst, &def);
        assert!(a.end);
        // KiCad
        let (sch, _) = export_kicad_sch(&sheet, &defs);
        let reference = sch.lines().find(|l| l.contains("(property \"Reference\" \"M1-CONVEYOR-DRIVE\"")).expect("Reference");
        assert!(reference.contains("(justify right)"), "{reference}");
        let at_x: f64 = reference.split("(at ").nth(1).and_then(|r| r.split_whitespace().next()).and_then(|v| v.parse().ok()).expect("at のX");
        assert!((at_x - a.x).abs() < 1e-3, "{reference}");
        // XRef は右揃えの参照記号の右ではなく、外形の右端から出る
        let (_, max) = madake_base::svg::symbol_bounds(&inst, &def);
        let centred_right = inst.at.x + madake_base::tidy::text_width(&inst.reference, madake_base::svg::LABEL_FONT) / 2.0;
        assert!(centred_right > max.x + 1.0, "参照記号が外形より十分広いこと: {centred_right} / {}", max.x);
        let x = madake_base::xref::device_xref_at(&inst, &def);
        assert!((x.x - (max.x + madake_base::xref::XREF_GAP)).abs() < 1e-9, "{x:?}");
        assert!((x.y - (a.top - madake_base::svg::REF_LABEL_DY)).abs() < 1e-9);
        // 整理用の文字の箱: 参照記号の箱の右端が基準X
        let boxes = madake_base::tidy::text_boxes(&sheet, &defs);
        let r = boxes.iter().find(|b| b.kind == madake_base::tidy::TextKind::Reference).expect("参照記号の箱");
        assert!((r.rect.max.x - a.x).abs() < 1e-9, "{:?}", r.rect);
    }
}

#[cfg(test)]
mod strip_jumper_tests {
    use super::export_project_kicad_sch;
    use madake_base::command::{Command, Engine};
    use madake_base::model::{Entity, Project};

    /// KiCad output draws strip jumpers as graphics only, so no wire is added.
    /// KiCadへの書き出しは端子台のジャンパを図形だけで描き、配線は増えない。
    #[test]
    fn kicad_draws_strip_jumpers_without_wires() {
        let mut engine = Engine::new(Project::new("test"));
        let sheet = engine.project().sheets[0].id;
        let entity: Entity = serde_json::from_value(serde_json::json!({"kind": "symbol", "id": uuid::Uuid::new_v4(),
            "symbol_id": "terminal_block_8p", "at": {"x": 100.0, "y": 100.0}, "reference": "X1"}))
        .unwrap();
        engine.execute(Command::AddEntity { sheet_id: sheet, entity }).unwrap();
        let symbols = madake_base::symbol::sheet_symbol_defs(engine.project().sheet(sheet).unwrap());
        let before = export_project_kicad_sch(engine.project(), sheet, &symbols).unwrap().0;
        let device = *engine.project().devices.keys().next().unwrap();
        let jumpers: Command = serde_json::from_value(serde_json::json!({"type": "set_strip_jumpers", "id": device,
            "jumpers": [{"from": "4", "to": "7", "kind": "wire"}]}))
        .unwrap();
        engine.execute(jumpers).unwrap();
        let after = export_project_kicad_sch(engine.project(), sheet, &symbols).unwrap().0;
        assert_eq!(after.matches("\n  (circle ").count(), 2, "{after}");
        assert_eq!(after.matches("\n  (polyline ").count(), before.matches("\n  (polyline ").count() + 1);
        assert_eq!(after.matches("(wire ").count(), before.matches("(wire ").count());
        assert_eq!(after.matches("(junction ").count(), before.matches("(junction ").count());
        assert_eq!(after.matches("label ").count(), before.matches("label ").count());
    }
}
