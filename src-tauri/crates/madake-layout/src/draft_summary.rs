//! 下書きの画面に出す、元の図の一覧 (機器、ネット、印のあるネット)。
use std::collections::BTreeSet;

use serde::Serialize;

use super::{analyse, SrcNet, BLOCK_SYMBOL_ID};
use madake_base::model::Project;
use madake_base::natural::natural_cmp;

/// 元の図の機器1つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DraftSourceDevice {
    pub reference: String,
    /// 機器が持つピンの数。
    pub pins: usize,
    /// 機能シートに置けるか。何個かのシンボルで描いた機器 (コイルと接点など) は置けない。
    pub placeable: bool,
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
        .map(|(reference, list)| DraftSourceDevice {
            reference: reference.clone(),
            pins: src.unit_pins.get(reference).map_or(0, Vec::len),
            // 下書き (`build_model`) が断る条件と、描くピンがない機器
            placeable: src.unit_pins.get(reference).is_some_and(|p| !p.is_empty())
                && (list.len() < 2 || list.iter().all(|s| s.symbol_id == BLOCK_SYMBOL_ID)),
        })
        .collect();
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
    }

    /// An empty drawing gives empty lists.
    /// 空の図面の一覧は空である。
    #[test]
    fn an_empty_drawing_gives_empty_lists() {
        let summary = source_summary(&Project::new("empty"));
        assert!(summary.devices.is_empty() && summary.nets.is_empty() && summary.marked_nets.is_empty());
    }
}
