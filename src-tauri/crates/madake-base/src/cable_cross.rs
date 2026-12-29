//! ほかのシートの部品のピンへ行く、区間ケーブルの芯。
//!
//! 芯の側のネットは、行き先のピンから決まる名前 ([`cross_name`]) を [`crate::netlist`] が付ける。ピンの側の
//! ネットへ同じ名前を付けるのがこのモジュールで、名前でネットを結ぶ処理 ([`crate::netlist::join_sheets`]
//! など) が、ネットリスト・線番・検証・シミュレーションのどれでも同じように両側をつなぐ。

use crate::lang::Text;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::model::{CoreEnd, Entity, EntityId, RunEnd, Sheet, SheetId};
use crate::netlist::{Net, NetNames, NetPin, SheetNetlist, TIE_PREFIX};
use crate::symbol::{sheet_symbol_defs, DefIndex, SymbolDef};

/// 芯の側とピンの側のネットを結ぶ名前。ラベルの名前とは重ならない ([`crate::netlist::is_tie`])。
pub(crate) fn cross_name(part: EntityId, pin: &str, contact: Option<&str>, core: &str) -> String {
    let contact = contact.unwrap_or("");
    format!("{CROSS_PREFIX}{part}{TIE_PREFIX}{pin}{TIE_PREFIX}{contact}{TIE_PREFIX}{core}")
}

/// 名前が、シートをまたぐ芯のものか。
pub(crate) fn is_cross(name: &str) -> bool {
    name.starts_with(CROSS_PREFIX)
}

const CROSS_PREFIX: &str = "\u{1}x\u{1}";

/// ほかのシートから届く芯1本。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Arrival {
    pub pin: String,
    pub contact: Option<String>,
    pub core: String,
    /// ケーブルを描いたシート。
    pub from: SheetId,
    name: String,
}

/// ほかのシートの部品へ行く芯のすべて。行き先の部品ごとに持つ。
#[derive(Debug, Default)]
pub(crate) struct CrossCores(BTreeMap<EntityId, BTreeSet<Arrival>>);

/// 芯が着くピン。
pub(crate) enum Landing {
    /// 着くピンの接点 (ポートでないピンは None)。
    At(Option<String>),
    /// 部品にそのピンがない。
    NoPin,
    /// ピンはあるが、接点が決まらない理由。
    NoContact(Text),
}

impl CrossCores {
    /// `sheets` のケーブルから集める。整え案の複製シートは、呼び出し側が除く。
    pub fn collect<'a>(sheets: impl IntoIterator<Item = &'a Sheet>) -> Self {
        let mut out: BTreeMap<EntityId, BTreeSet<Arrival>> = BTreeMap::new();
        for sheet in sheets {
            for e in sheet.entities.values() {
                let Entity::Cable(c) = e else { continue };
                if !c.is_run() {
                    continue;
                }
                for core in &c.cores {
                    for end in RunEnd::BOTH.into_iter().filter_map(|end| core.end(end)) {
                        let CoreEnd::Pin { part, pin, contact, .. } = end else { continue };
                        if sheet.entities.contains_key(part) {
                            continue;
                        }
                        let core = core.core.trim();
                        out.entry(*part).or_default().insert(Arrival {
                            pin: pin.clone(),
                            contact: contact.clone(),
                            core: core.to_string(),
                            from: sheet.id,
                            name: cross_name(*part, pin, contact.as_deref(), core),
                        });
                    }
                }
            }
        }
        Self(out)
    }

    /// `sheet` にある部品と、その部品へ届く芯。
    pub fn arriving<'a>(&'a self, sheet: &'a Sheet) -> impl Iterator<Item = (&'a crate::model::SymbolInstance, &'a BTreeSet<Arrival>)> {
        self.0.iter().filter_map(|(part, list)| match sheet.entities.get(part) {
            Some(Entity::Symbol(s)) => Some((s, list)),
            _ => None,
        })
    }

    /// 名前と、その名前のネットがあるシート (芯の側とピンの側)。
    pub fn holders<'a>(&'a self, sheets: impl IntoIterator<Item = &'a Sheet>) -> Vec<(String, SheetId)> {
        let mut out = Vec::new();
        for sheet in sheets {
            for a in self.arriving(sheet).flat_map(|(_, list)| list) {
                out.push((a.name.clone(), sheet.id));
                out.push((a.name.clone(), a.from));
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// `sheet` のネットに、ほかのシートとの間を行き来する芯の名前が付くか。
    pub fn touches(&self, sheet: &Sheet) -> bool {
        self.arriving(sheet).next().is_some() || self.0.values().flatten().any(|a| a.from == sheet.id)
    }

    /// シート1枚のネットリスト ([`crate::netlist::sheet_netlist`]) に、届く芯の名前を付けたもの。
    pub fn netlist(&self, sheet: &Sheet, split: bool) -> SheetNetlist {
        let defs = sheet_symbol_defs(sheet);
        let mut list = crate::netlist::sheet_netlist(sheet, &defs, split);
        self.link(sheet, &defs, &mut list);
        list
    }

    /// [`CrossCores::netlist`] (ポートを分けない) の、端子台の渡りを越えない版。
    pub fn netlist_without_jumpers(&self, sheet: &Sheet) -> SheetNetlist {
        let defs = sheet_symbol_defs(sheet);
        let mut list = crate::netlist::sheet_netlist_without_jumpers(sheet, &defs);
        self.link(sheet, &defs, &mut list);
        list
    }

    /// `sheet` のネットのうち、ほかのシートの芯が着くピンのネットへ名前を付ける。ネットの無いピンは、
    /// 名前だけの端子として足す。着くピンや接点が決まらない芯は、何ともつながない。
    pub fn link(&self, sheet: &Sheet, symbols: &[SymbolDef], list: &mut SheetNetlist) {
        let here: Vec<_> = self.arriving(sheet).collect();
        if here.is_empty() {
            return;
        }
        let defs = DefIndex::new(symbols);
        let parts: BTreeSet<EntityId> = here.iter().map(|(s, _)| s.id).collect();
        // ピンが入っているネット: (並びの番号, 接点)。シートのネットの後に、ラベルだけの端子
        let mut nets: HashMap<(EntityId, String), Vec<(usize, Option<String>)>> = HashMap::new();
        for (i, net) in list.nets.iter().chain(list.loose.iter().map(|l| &l.0)).enumerate() {
            for p in net.pins.iter().filter(|p| parts.contains(&p.entity_id)) {
                nets.entry((p.entity_id, p.pin.clone())).or_default().push((i, p.contact.clone()));
            }
        }
        for (s, arrivals) in here {
            let Some(def) = defs.get(s) else { continue };
            for a in arrivals {
                let Landing::At(contact) = landing(s, &def, &a.pin, a.contact.as_deref(), &a.core) else { continue };
                let held = nets.entry((s.id, a.pin.clone())).or_default();
                // ポートを分けないネットリストでは、どの接点もピンのネットに入る
                let at = held.iter().find(|(_, c)| *c == contact).or_else(|| held.iter().find(|(_, c)| c.is_none()));
                match at {
                    Some(&(i, _)) => {
                        let drawn = list.nets.len();
                        let names = if i < drawn { &mut list.names[i] } else { &mut list.loose[i - drawn].1 };
                        names.names.insert(a.name.clone());
                    }
                    // ポートの、まだ何もつながっていない接点か、つながりの無いピン
                    None if held.is_empty() || contact.is_some() => {
                        held.push((list.nets.len() + list.loose.len(), contact.clone()));
                        list.loose.push(loose_pin(s, a, contact));
                    }
                    None => {}
                }
            }
        }
    }
}

fn loose_pin(s: &crate::model::SymbolInstance, a: &Arrival, contact: Option<String>) -> (Net, NetNames) {
    let net = Net {
        name: String::new(),
        pins: vec![NetPin { reference: s.reference.clone(), entity_id: s.id, pin: a.pin.clone(), contact, terminal: None }],
        wire_ids: Vec::new(),
        label: None,
        wire_no: None,
        potential: None,
        other_wire_nos: Vec::new(),
        cable_cores: Vec::new(),
        contact: None,
        contact_labels: Vec::new(),
    };
    (net, NetNames::of_pin(a.name.clone()))
}

/// 芯 `core` の端が、部品 `s` のどの接点に着くか。同じシートの芯と同じ規則 ([`crate::netlist`])。
pub(crate) fn landing(s: &crate::model::SymbolInstance, def: &SymbolDef, pin: &str, contact: Option<&str>, core: &str) -> Landing {
    let Some(found) = def.pins.iter().find(|p| p.number == pin) else { return Landing::NoPin };
    let label = format!("{}:{pin}", s.reference);
    match contact {
        Some(c) if found.contacts.iter().any(|x| x == c) || found.contacts.is_empty() && crate::mate::is_mate_half(&s.symbol_id) => {
            Landing::At(Some(c.to_string()))
        }
        Some(c) => {
            let (list, list_en) = if found.contacts.is_empty() { ("なし".to_string(), "none".to_string()) } else { (found.contacts.join(", "), found.contacts.join(", ")) };
            Landing::NoContact(Text::new(format!("接点 {c} は {label} にありません (接点: {list})"), format!("Contact {c} is not on {label} (contacts: {list_en})")))
        }
        None if found.contacts.is_empty() => Landing::At(None),
        None if found.contacts.iter().any(|x| x == core) => Landing::At(Some(core.to_string())),
        None => Landing::NoContact(crate::t!(
            "{label} はポート (接点: {}) ですが、芯に接点の指定が無く、芯の名前もどの接点でもありません",
            "{label} is a port (contacts: {}), but the core has no contact assigned and its name matches no contact";
            found.contacts.join(", ")
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::port_fixtures::{port_block, USB};
    use crate::cable::test_support::{core, insert, pin_end, run_cable};
    use crate::model::{Orientation, PaperSize, Project};

    /// シート1の 39:U3 とシート2の 40:U1 (どちらもUSB) を、`names` の呼びの芯でつなぐ図面。
    fn usb(names: &[&str], contacts: bool) -> Project {
        let mut p = Project::new("t");
        p.sheets = ["1", "2"].map(|n| Sheet::new(n, PaperSize::A3, Orientation::Landscape)).to_vec();
        let a = insert(&mut p.sheets[0], Entity::Symbol(port_block("39", 100.0, 100.0, "right", "U3", &USB)));
        let b = insert(&mut p.sheets[1], Entity::Symbol(port_block("40", 200.0, 100.0, "left", "U1", &USB)));
        let end = |part, pin: &str, i: usize| match pin_end(part, pin) {
            CoreEnd::Pin { part, pin, index, .. } => CoreEnd::Pin { part, pin, index, contact: contacts.then(|| USB[i].to_string()) },
            wire => wire,
        };
        let cores = names.iter().enumerate().map(|(i, n)| core(n, "red", end(a, "U3", i), end(b, "U1", i))).collect();
        insert(&mut p.sheets[0], run_cable("W1", 0.3, cores));
        p
    }

    fn pairs(p: &Project) -> Vec<Vec<String>> {
        let nets = crate::netlist::extract_netlist_project(p).nets;
        let pins = nets.iter().map(|n| n.members.iter().flat_map(|m| m.net.pins.iter().map(|p| p.to_string())).collect());
        let mut out: Vec<Vec<String>> = pins.collect();
        out.sort();
        out
    }

    /// Cores between USB ports on two sheets join contact by contact, by the contact they name or by their own name.
    /// 2枚のシートのUSBポートをつなぐ芯は、指定した接点か、芯の名前と同じ接点どうしをつなぎます。
    #[test]
    fn port_contacts_join_one_by_one_across_sheets() {
        let want: Vec<Vec<String>> = ["D+", "D-", "GND", "VBUS"].map(|c| vec![format!("39:U3/{c}"), format!("40:U1/{c}")]).to_vec();
        assert_eq!(pairs(&usb(&USB, false)), want);
        assert_eq!(pairs(&usb(&["1", "2", "3", "4"], true)), want);
    }

    /// A core whose contact on the other sheet cannot be decided is reported with the reason, and joins nothing.
    /// ほかのシートのポートで接点が決まらない芯は、理由を付けて指摘し、何ともつなぎません。
    #[test]
    fn an_undecided_contact_on_another_sheet_is_reported() {
        let p = usb(&["1"], false);
        assert!(pairs(&p).iter().all(|n| !n.iter().any(|x| x.starts_with("40:"))), "{:?}", pairs(&p));
        let found: Vec<String> = crate::cable::check_cables_in(&p, &p.sheets[0]).into_iter().map(|d| d.message.to_string()).collect();
        assert!(found.iter().any(|m| m.contains("40:U1 はポート")), "{found:?}");
    }

    /// The wire numbers see a port as one conductor on both sides of the cores.
    /// 線番では、芯の両側のポートをそれぞれ1本の導体として扱います。
    #[test]
    fn numbering_joins_whole_ports() {
        let p = usb(&USB, false);
        let cross = CrossCores::collect(&p.sheets);
        let lists: Vec<SheetNetlist> = p.sheets.iter().map(|s| cross.netlist(s, false)).collect();
        assert_eq!(crate::netlist::join_sheets(&lists.iter().collect::<Vec<_>>()).len(), 1);
    }
}
