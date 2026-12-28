//! 下書きの画面に出す、元の図の一覧 (機器、ネット、印のあるネット)。
use std::collections::BTreeSet;

use serde::Serialize;

use super::{analyse, SrcNet, BLOCK_SYMBOL_ID};
use madake_base::model::Project;
use madake_base::natural::natural_cmp;

/// 機能シートに置けない理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DraftRefusal {
    /// 描くピンがない。
    NoPins,
    /// 何個かのシンボルで描いた機器 (コイルと接点、分けて描いた端子台など)。
    SeveralSymbols,
    /// 配線の途中に描いたコネクタの接点。両側の配線は1つのネットなので、機器としては置かない。
    Contact,
}

/// 元の図の機器1つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DraftSourceDevice {
    pub reference: String,
    /// 機器が持つピンの数。
    pub pins: usize,
    /// 機能シートに置けるか。
    pub placeable: bool,
    /// 置けない理由。置けるなら書かない。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<DraftRefusal>,
}

/// 元の図の一覧。並びはどれも自然順。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DraftSource {
    pub devices: Vec<DraftSourceDevice>,
    /// ネットの名前。
    pub nets: Vec<String>,
    /// ネットの印を持つネット (接地のネットを省略したときに、電源を除いて接地にするもの)。
    pub marked_nets: Vec<String>,
}

/// 元の図を読んで、下書きの依頼に使える機器とネットを返す。図面は書き換えない。
pub fn source_summary(source: &Project) -> DraftSource {
    let src = analyse(source);
    let mut devices: Vec<DraftSourceDevice> = src
        .instances
        .iter()
        .map(|(reference, list)| {
            let pins = src.unit_pins.get(reference).map_or(0, Vec::len);
            // 描くピンがない機器と、下書き (`build_model`) が断る条件
            let reason = if pins == 0 {
                Some(DraftRefusal::NoPins)
            } else if list.len() >= 2 && list.iter().any(|s| s.symbol_id != BLOCK_SYMBOL_ID) {
                Some(DraftRefusal::SeveralSymbols)
            } else {
                None
            };
            DraftSourceDevice { reference: reference.clone(), pins, placeable: reason.is_none(), reason }
        })
        .collect();
    devices.extend(src.contacts.iter().map(|(reference, poles)| DraftSourceDevice {
        reference: reference.clone(),
        pins: poles.len(),
        placeable: false,
        reason: Some(DraftRefusal::Contact),
    }));
    devices.sort_by(|a, b| natural_cmp(&a.reference, &b.reference));
    let names = |filter: fn(&SrcNet) -> bool| {
        let set: BTreeSet<&str> = src.nets.iter().filter(|n| filter(n)).map(|n| n.name.as_str()).collect();
        let mut list: Vec<String> = set.into_iter().map(String::from).collect();
        list.sort_by(|a, b| natural_cmp(a, b));
        list
    };
    DraftSource { devices, nets: names(|_| true), marked_nets: names(|n| !n.marks.is_empty()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draft::fixture_source;
    use crate::draft::vertical_tests::{add_contact, strip_source};
    use madake_base::model::Entity;

    /// The list of the source drawing holds its devices in natural order with their pin counts.
    /// 元の図の一覧は、機器を自然順に並べ、ピンの数を持つ。
    #[test]
    fn the_summary_lists_devices_in_natural_order() {
        let summary = source_summary(&fixture_source());
        let references: Vec<&str> = summary.devices.iter().map(|d| d.reference.as_str()).collect();
        assert_eq!(references, ["M1", "R1", "TB1", "U1", "U2"]);
        assert!(summary.devices.iter().all(|d| d.pins > 0 && d.placeable), "{:?}", summary.devices);
    }

    /// The list holds the net names, and the nets with a ground or power mark are a part of them.
    /// 一覧はネットの名前を持ち、印のあるネットはその一部である。
    #[test]
    fn the_summary_lists_net_names_and_marked_nets() {
        let summary = source_summary(&fixture_source());
        for name in ["P24X", "GND", "SIG_A", "SIG_B"] {
            assert!(summary.nets.iter().any(|n| n == name), "{name}: {:?}", summary.nets);
        }
        assert!(summary.marked_nets.iter().all(|n| summary.nets.contains(n)));
    }

    /// A device drawn with two library symbols cannot be placed on a function sheet.
    /// 2個のライブラリのシンボルで描いた機器は、機能シートに置けない。
    #[test]
    fn a_device_drawn_by_two_symbols_is_not_placeable() {
        let mut source = fixture_source();
        let sheet = &mut source.sheets[0];
        let mut copy = sheet
            .entities
            .values()
            .find_map(|e| match e {
                Entity::Symbol(s) if s.reference == "R1" => Some(s.clone()),
                _ => None,
            })
            .expect("R1 is in the fixture");
        copy.id = uuid::Uuid::new_v4();
        copy.at.x += 100.0;
        sheet.entities.insert(copy.id, Entity::Symbol(copy));
        let summary = source_summary(&source);
        let r1 = summary.devices.iter().find(|d| d.reference == "R1").expect("R1 is listed");
        assert!(!r1.placeable);
        assert_eq!(r1.reason, Some(DraftRefusal::SeveralSymbols));
    }

    /// A terminal strip drawn as one symbol is listed with one pin per terminal and can be placed on a function sheet.
    /// 1つのシンボルで描いた端子台は、端子の数をピンの数として一覧に出て、機能シートに置ける。
    #[test]
    fn a_terminal_strip_is_listed_and_placeable() {
        let summary = source_summary(&strip_source("terminal_block_3p", 0, ""));
        let strip = summary.devices.iter().find(|d| d.reference == "X1").expect("X1 is listed");
        assert_eq!((strip.pins, strip.placeable, strip.reason), (3, true, None));
    }

    /// Connector contacts drawn on wires are listed once per connector with their own reason, so the user learns why the connector cannot be chosen.
    /// 配線の途中に描いたコネクタの接点は、コネクタごとに1回、専用の理由を付けて一覧に出る。選択できない理由が利用者に分かる。
    #[test]
    fn connector_contacts_are_listed_with_their_own_reason() {
        let mut source = strip_source("terminal_block_3p", 0, "");
        add_contact(&mut source, "J7", "1", 200.0);
        add_contact(&mut source, "J7", "2", 210.0);
        let summary = source_summary(&source);
        let found: Vec<_> = summary.devices.iter().filter(|d| d.reference == "J7").collect();
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].pins, found[0].placeable, found[0].reason), (2, false, Some(DraftRefusal::Contact)));
        let reply = serde_json::to_value(&summary).unwrap();
        let of = |r: &str| reply["devices"].as_array().unwrap().iter().find(|d| d["reference"] == r).unwrap().clone();
        assert_eq!(of("J7")["reason"], "contact");
        assert!(of("X1").get("reason").is_none(), "a placeable device has no reason");
    }

    /// A device block without any pin is listed but cannot be placed, because the draft would have nothing to draw for it.
    /// ピンのない機器ブロックは一覧に出るが、描くものがないので置けない。
    #[test]
    fn a_device_without_pins_is_not_placeable() {
        let mut source = fixture_source();
        let sheet = &mut source.sheets[0];
        let mut bare = sheet
            .entities
            .values()
            .find_map(|e| match e {
                Entity::Symbol(s) if s.symbol_id == BLOCK_SYMBOL_ID => Some(s.clone()),
                _ => None,
            })
            .expect("a device block is in the fixture");
        bare.id = uuid::Uuid::new_v4();
        bare.reference = "U9".into();
        bare.attrs.clear();
        sheet.entities.insert(bare.id, Entity::Symbol(bare));
        let summary = source_summary(&source);
        let u9 = summary.devices.iter().find(|d| d.reference == "U9").expect("U9 is listed");
        assert_eq!((u9.pins, u9.placeable), (0, false));
        assert_eq!(u9.reason, Some(DraftRefusal::NoPins));
    }

    /// An empty drawing gives empty lists.
    /// 空の図面の一覧は空である。
    #[test]
    fn an_empty_drawing_gives_empty_lists() {
        let summary = source_summary(&Project::new("empty"));
        assert!(summary.devices.is_empty() && summary.nets.is_empty() && summary.marked_nets.is_empty());
    }
}
