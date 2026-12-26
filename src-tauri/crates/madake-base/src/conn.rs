//! 帳票とネット抽出が共有する小さな土台: 実シートの列挙と、端子の表記。
//!
//! - [`Project::real_sheets`]: 配置比較用の複製シート ([`Sheet::variant_of`]) を除いたシート。
//!   部品表・接点表・線番の採番・ケーブル一覧など、図面全体を数える処理は必ずこれを通す
//!   (複製は元シートの写しなので、数えると二重になる)。
//! - [`pin_label`]: 端子の表記。端子番号の振り直し ([`TerminalLabels`]) とコネクタの極番号を
//!   反映する。`参照記号:端子` を書く出力は必ずこれを通す (電線リスト・端子台チャートの接続先・
//!   PLC入出力表の接続先・盤内配線図・クロスリファレンス表)。

use crate::model::{Entity, EntityId, Project, Sheet, SymbolInstance};
use crate::symbol::SymbolDef;
use crate::device_function::Devices;
use crate::terminal_chart::{is_terminal_block, TerminalLabels};

impl Project {
    /// 配置比較用の複製シートを除いたシート (プロジェクトの並び順)。
    pub fn real_sheets(&self) -> impl Iterator<Item = &Sheet> {
        self.sheets.iter().filter(|s| !s.is_variant())
    }

    /// [`Project::real_sheets`] に、シート番号 (プロジェクトの並びで1始まり。複製シートも
    /// 番号を1つ使う) を添えたもの。図面上の住所 (`/2.B3`) の番号と一致する。
    pub fn real_sheets_numbered(&self) -> impl Iterator<Item = (usize, &Sheet)> {
        self.sheets
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.is_variant())
            .map(|(i, s)| (i + 1, s))
    }
}

/// 配置済みシンボルの端子`raw_pin` (シンボル定義のピン番号) の、帳票に書く表記。
///
/// - リレーの接点・コイル、主接点: 置かれている機能の端子番号 ([`crate::device_function`])
/// - 端子台: 端子番号の振り直し (`attrs["terminal_numbers"]`) があればその表示ラベル
/// - プラグ・ソケット: 極番号 (`attrs["pole"]`) があればその極番号
/// - それ以外: ピン番号のまま
pub fn instance_pin_label(devices: &Devices, inst: &SymbolInstance, raw_pin: &str) -> String {
    let def = if is_terminal_block(&inst.symbol_id) { crate::symbol::resolve_symbol(&inst.symbol_id) } else { None };
    PinLabels::of(devices, inst, def.as_ref()).display(raw_pin)
}

/// シンボル1個の端子の表記。全部の端子を書くときに、シンボルの定義を端子ごとに引かないためのもの。
pub(crate) struct PinLabels {
    block: TerminalLabels,
    pole: Option<String>,
    /// 機器の機能の端子番号 ([`crate::device_function`])。
    function: Vec<(&'static str, String)>,
}

impl PinLabels {
    /// `def`は`inst`の定義 (端子台のときだけ使う)。
    pub(crate) fn of(devices: &Devices, inst: &SymbolInstance, def: Option<&SymbolDef>) -> Self {
        let block = match def {
            Some(def) if is_terminal_block(&inst.symbol_id) => TerminalLabels::of(def, &inst.attrs),
            _ => TerminalLabels::default(),
        };
        let pole = if crate::mate::is_mate_half(&inst.symbol_id) {
            inst.attrs.get(crate::mate::POLE_ATTR).map(|p| p.trim().to_string()).filter(|p| !p.is_empty())
        } else {
            None
        };
        let function = crate::device_function::pin_labels(devices, inst).unwrap_or_default();
        Self { block, pole, function }
    }

    pub(crate) fn display(&self, raw_pin: &str) -> String {
        if let Some((_, label)) = self.function.iter().find(|(pin, _)| *pin == raw_pin) {
            return label.clone();
        }
        self.pole.clone().unwrap_or_else(|| self.block.display_of(raw_pin))
    }
}

/// シート上のシンボル`entity_id`の端子`raw_pin`の表記 ([`instance_pin_label`])。
/// シンボルが見つからなければピン番号のまま返す。
pub fn pin_label(devices: &Devices, sheet: &Sheet, entity_id: EntityId, raw_pin: &str) -> String {
    match sheet.entities.get(&entity_id) {
        Some(Entity::Symbol(s)) => instance_pin_label(devices, s, raw_pin),
        _ => raw_pin.to_string(),
    }
}

/// `参照記号:端子` の表記 ([`pin_label`] を通した端子)。
pub fn pin_ref(devices: &Devices, sheet: &Sheet, entity_id: EntityId, reference: &str, raw_pin: &str) -> String {
    format!("{reference}:{}", pin_label(devices, sheet, entity_id, raw_pin))
}

/// 配線や芯の端に書く端子の名前: `参照記号:端子` ([`pin_ref`])、ポートの接点を運ぶなら `/接点` を添える。
/// 出力が端の端子を書くときはすべてこれを通す (機器と端子の決め方を変えるときはここだけを変える)。
pub fn end_ref(
    devices: &Devices,
    sheet: &Sheet,
    entity_id: EntityId,
    reference: &str,
    raw_pin: &str,
    contact: Option<&str>,
) -> String {
    end_text(reference, &pin_label(devices, sheet, entity_id, raw_pin), contact)
}

/// [`end_ref`] の書き方。`label`は端子の表記。
pub(crate) fn end_text(reference: &str, label: &str, contact: Option<&str>) -> String {
    match contact {
        Some(c) => format!("{reference}:{label}/{c}"),
        None => format!("{reference}:{label}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point;
    use crate::model::*;
    use uuid::Uuid;

    fn symbol(symbol_id: &str, reference: &str, attrs: &[(&str, &str)]) -> SymbolInstance {
        SymbolInstance {
            device: None,
            function: None,
            id: Uuid::new_v4(),
            symbol_id: symbol_id.into(),
            at: Point::new(100.0, 50.0),
            rotation: 0,
            mirror: false,
            reference: reference.into(),
            value: String::new(),
            attrs: attrs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        }
    }

    /// A layout-comparison copy of a sheet is not one of the real sheets, and the remaining sheets keep their sheet numbers.
    /// 配置比較用の複製シートは実シートに含まれず、残りのシートのシート番号は変わらない。
    #[test]
    fn real_sheets_skip_layout_comparison_copies() {
        let mut project = Project::new("t");
        let original = project.sheets[0].id;
        let mut copy = Sheet::new("案1", PaperSize::A3, Orientation::Landscape);
        copy.variant_of = Some(original);
        project.sheets.push(copy);
        project.sheets.push(Sheet::new("3枚目", PaperSize::A3, Orientation::Landscape));

        let names: Vec<&str> = project.real_sheets().map(|s| s.name.as_str()).collect();
        assert_eq!(names.len(), 2);
        assert_eq!(names[1], "3枚目");
        let numbers: Vec<usize> = project.real_sheets_numbered().map(|(n, _)| n).collect();
        assert_eq!(numbers, vec![1, 3]);
    }

    /// A terminal whose numbers were renumbered is written with its new number.
    /// 端子番号を振り直した端子台の端子は、新しい端子番号で表記される。
    #[test]
    fn a_renumbered_terminal_is_written_with_its_new_number() {
        let tb = symbol("terminal_block_3p", "TB1", &[("terminal_numbers", "11,12,13")]);
        assert_eq!(instance_pin_label(&Default::default(), &tb, "2"), "12");
    }

    /// A terminal block without renumbering, and any other symbol, keeps the pin number of its symbol.
    /// 振り直しの無い端子台とその他のシンボルは、シンボルのピン番号のまま表記される。
    #[test]
    fn pins_without_an_override_keep_their_number() {
        assert_eq!(instance_pin_label(&Default::default(), &symbol("terminal_block_3p", "TB1", &[]), "2"), "2");
        // 端子台でないシンボルに terminal_numbers があっても無視する
        assert_eq!(instance_pin_label(&Default::default(), &symbol("resistor", "R1", &[("terminal_numbers", "8,9")]), "1"), "1");
    }

    /// A plug or socket that has a pole number is written with the pole number instead of its only pin number.
    /// 極番号を持つプラグ・ソケットは、ピン番号の代わりに極番号で表記される。
    #[test]
    fn a_plug_with_a_pole_number_is_written_with_the_pole() {
        let plug = symbol("connector_plug", "X1", &[("pole", "4")]);
        assert_eq!(instance_pin_label(&Default::default(), &plug, "1"), "4");
    }

    /// On a sheet, a pin is written as reference and terminal joined by a colon, with the renumbered terminal number; an unknown entity keeps the raw pin.
    /// シート上の端子は「参照記号:端子」で表記され、振り直した端子番号が使われる。見つからないシンボルはピン番号のままになる。
    #[test]
    fn pin_ref_joins_reference_and_label() {
        let mut sheet = Sheet::new("t", PaperSize::A3, Orientation::Landscape);
        let tb = symbol("terminal_block_3p", "TB1", &[("terminal_numbers", "11,12,13")]);
        let id = tb.id;
        sheet.entities.insert(id, Entity::Symbol(tb));
        assert_eq!(pin_ref(&Default::default(), &sheet, id, "TB1", "3"), "TB1:13");
        assert_eq!(pin_ref(&Default::default(), &sheet, Uuid::new_v4(), "K1", "A1"), "K1:A1");
    }
}
