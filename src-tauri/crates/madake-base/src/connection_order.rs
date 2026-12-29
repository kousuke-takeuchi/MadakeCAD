//! 接続順 (接続モデルの段階5): 指定した順と、1本だけの端子を端へ移す規則。[`super`]の表の一部。
//!
//! 順の単位は、描いた配線・接続点・ラベル・ケーブルの芯でつながる端子のまとまり (端子台の左右は別、渡りは
//! 含まない)。指定した順 ([`NetSequence`]) は、端子がまとまりの端子とちょうど同じで、図面に描いた事実と
//! 食い違わないときだけ使う。使わないときは図面の順にして、理由を [`Unapplied`] に残す。
//! 順を使っても道の区間の和は変わらないので、配線が欠けたり、接続が重なったりしない。

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde::Serialize;

use super::{Builder, Cond, End, Route, Tree};
use crate::connection_content::{ConnectionDataEntry, NetSequence};

/// 表を作るときに読む、図面に保存した内容。
#[derive(Clone, Copy, Default)]
pub(crate) struct Stored<'a> {
    pub sequences: &'a [NetSequence],
    pub data: &'a [ConnectionDataEntry],
    /// 使えなくても使う順の番号 (画面の確認が、その順の接続を示すため)。
    pub forced: Option<usize>,
}

/// 指定した順を使えない理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProblemKind {
    /// ネットに端子が増えた。
    Added,
    /// 順の端子がネットにない。
    Removed,
    /// 端子が入れ替わった (ネットを分けた・つないだ場合など)。
    Changed,
    /// 電線を1本だけ接続できる端子が途中にある。
    Capacity,
    /// ケーブルの芯の端の組が変わる。
    Core,
    /// 重ねて描いた端子の組が変わる。
    Stacked,
    /// 長さを入力した配線が直接つなぐ組が変わる。
    Length,
    /// ネットの配線の線色・線径・品番・線番が違う。
    Mixed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OrderProblem {
    pub kind: ProblemKind,
    /// 理由に出てくる端子の表記。
    pub terminals: Vec<String>,
}

impl OrderProblem {
    /// 「〜ため」の形の理由。
    pub fn reason(&self) -> crate::lang::Text {
        use crate::t;
        let list = self.terminals.join("、");
        let list_en = self.terminals.join(", ");
        let were = match self.terminals.as_slice() {
            [one] => format!("terminal {one} was"),
            _ => format!("terminals {list_en} were"),
        };
        match self.kind {
            ProblemKind::Added => t!("端子 {list} が追加されたため", "because {were} added"),
            ProblemKind::Removed if list.is_empty() => crate::lang::Text::new("指定した接続順の端子が削除されたため", "because terminals of the specified order were deleted"),
            ProblemKind::Removed => t!("端子 {list} がネットから外れたため", "because {were} removed from the net"),
            ProblemKind::Changed => crate::lang::Text::new("ネットの端子が変わったため", "because the terminals of the net changed"),
            ProblemKind::Capacity => t!("{list} に接続できる電線は1本で、順の途中にあるため", "because {list_en} accepts one wire and is in the middle of the order"),
            ProblemKind::Core => t!("{list} の間のケーブルの芯と食い違うため", "because it conflicts with the cable core between {list_en}"),
            ProblemKind::Stacked => t!("重ねて描いた {list} が隣り合わないため", "because the stacked terminals {list_en} are not adjacent"),
            ProblemKind::Length => t!("長さを入力した配線が直接つなぐ {list} が隣り合わないため", "because {list_en}, joined directly by a wire with a length, are not adjacent"),
            ProblemKind::Mixed => crate::lang::Text::new("線色・線径・品番・線番の異なる配線があるため", "because the wires differ in color, size, part number or wire number"),
        }
    }
}

/// 順の単位1つ。端子はどれも [`super::ConnectionTable::ends`] の番号。
#[derive(Debug, Clone)]
pub struct OrderGroup {
    /// 使っている順。
    pub ends: Vec<usize>,
    /// 図面の順。
    pub drawing: Vec<usize>,
    /// 使っている指定の番号 ([`Stored::sequences`])。
    pub sequence: Option<usize>,
}

/// 使っていない指定。
#[derive(Debug, Clone)]
pub struct Unapplied {
    pub sequence: usize,
    /// 指定の端子が一番多いまとまり ([`super::ConnectionTable::orders`] の番号)。
    pub group: usize,
    pub problem: OrderProblem,
}

/// まとまり1つの、順を調べるための控え。
struct Group {
    /// 図面の順の端子。
    ends: Vec<usize>,
    /// このまとまりの道 (`routes`の範囲)。
    routes: std::ops::Range<usize>,
}

/// 順の隣どうしの道。`(From側, To側, 道 (To側から並ぶ))`。
type Path = (usize, usize, Vec<usize>);

fn pair(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}

impl Tree {
    /// 節`from`から`to`までの辺 (`from`の側から順)。
    fn path(&self, from: usize, to: usize) -> Vec<usize> {
        let (mut a, mut b) = (from, to);
        let (mut up, mut down) = (Vec::new(), Vec::new());
        while a != b {
            let (node, list) = if self.depth[a] >= self.depth[b] { (&mut a, &mut up) } else { (&mut b, &mut down) };
            let Some((next, edge)) = self.parent[*node] else { break };
            list.push(edge);
            *node = next;
        }
        up.extend(down.into_iter().rev());
        up
    }
}

impl Builder<'_> {
    /// `routes` (図面の順の道。まとまりごとに続けて並ぶ) に、指定した順を当てる。
    pub(super) fn apply_orders(
        &self,
        routes: Vec<Route>,
        arrival: Vec<Vec<usize>>,
        tree: &Tree,
        ends: &[End],
        node_of_end: &[usize],
    ) -> (Vec<Route>, Vec<OrderGroup>, Vec<Unapplied>) {
        let mut groups: Vec<Group> = Vec::new();
        let mut at = 0;
        for (k, members) in arrival.into_iter().enumerate() {
            let start = at;
            while routes.get(at).is_some_and(|r| r.group == k) {
                at += 1;
            }
            groups.push(Group { ends: members, routes: start..at });
        }
        let resolved = self.resolve(ends);
        let group_of: HashMap<usize, usize> =
            groups.iter().enumerate().flat_map(|(k, g)| g.ends.iter().map(move |&e| (e, k))).collect();
        // 指定ごとの、まとまりと、そのまとまりにある端子
        let shared: Vec<BTreeMap<usize, BTreeSet<usize>>> = resolved
            .iter()
            .map(|list| {
                let mut shared: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
                for &end in list.iter().flatten() {
                    if let Some(&k) = group_of.get(&end) {
                        shared.entry(k).or_default().insert(end);
                    }
                }
                shared
            })
            .collect();
        // 指定ごとの、端子がちょうど同じまとまり
        let same: Vec<Option<usize>> = resolved
            .iter()
            .zip(&shared)
            .map(|(list, shared)| {
                let (&k, found) = shared.first_key_value()?;
                let exact = found.len() == groups[k].ends.len() && list.len() == found.len() && list.iter().all(Option::is_some);
                (shared.len() == 1 && exact).then_some(k)
            })
            .collect();
        // 端子がちょうど同じ指定がなければ、端子が一番多いまとまり。別の指定があるまとまりには当てない
        // (ネットを分けて片方だけ指定し直したとき、もう片方を知らせ続ける)
        let ordered: BTreeSet<usize> = same.iter().flatten().copied().collect();
        let homes: Vec<Option<(usize, bool)>> = shared
            .iter()
            .zip(&same)
            .map(|(shared, same)| match same {
                Some(k) => Some((*k, true)),
                None => shared
                    .iter()
                    .filter(|(k, _)| !ordered.contains(k))
                    .max_by_key(|(k, found)| (found.len(), usize::MAX - **k))
                    .map(|(&k, _)| (k, false)),
            })
            .collect();

        let mut out_routes = Vec::new();
        let mut orders = Vec::new();
        let mut unapplied = Vec::new();
        let mut rest = routes.into_iter();
        for (k, group) in groups.iter().enumerate() {
            let own: Vec<Route> = rest.by_ref().take(group.routes.len()).collect();
            let forced = self.stored.forced.filter(|&i| homes.get(i) == Some(&Some((k, true))));
            let exact = forced.or_else(|| homes.iter().position(|h| *h == Some((k, true))));
            let drawing = self.drawing_order(group, &own, tree, ends, node_of_end);
            let mut chosen = None;
            if let Some(i) = exact {
                let order: Vec<usize> = resolved[i].iter().flatten().copied().collect();
                let problem = self.problem(&order, &own, tree, ends, node_of_end);
                if problem.is_none() || forced.is_some() {
                    chosen = Some((i, order));
                }
                if let Some(problem) = problem {
                    unapplied.push(Unapplied { sequence: i, group: k, problem });
                }
            } else {
                for (i, list) in resolved.iter().enumerate().filter(|(i, _)| homes[*i] == Some((k, false))) {
                    unapplied.push(Unapplied { sequence: i, group: k, problem: mismatch(list, &group.ends, ends) });
                }
            }
            let order = chosen.as_ref().map(|c| c.1.clone()).unwrap_or_else(|| drawing.clone());
            if chosen.is_some() || drawing != group.ends {
                let root = own.first().map(|r| r.root);
                let mut used = HashSet::new();
                for (from, to, path) in chain(&order, tree, node_of_end) {
                    let fresh = path.iter().copied().filter(|&e| used.insert(e)).collect();
                    out_routes.push(Route {
                        nodes: [node_of_end[from], node_of_end[to]],
                        ends: [from, to],
                        path,
                        own: fresh,
                        root: root.unwrap_or_default(),
                        group: k,
                        sequenced: chosen.is_some(),
                    });
                }
            } else {
                out_routes.extend(own);
            }
            orders.push(OrderGroup { ends: order, drawing, sequence: chosen.map(|c| c.0) });
        }
        (out_routes, orders, unapplied)
    }

    /// 指定ごとの端点 (指す端子がなければNone。同じ端点を2回指したものは2回)。
    fn resolve(&self, ends: &[End]) -> Vec<Vec<Option<usize>>> {
        if self.stored.sequences.is_empty() {
            return Vec::new();
        }
        let of: HashMap<_, usize> = ends.iter().enumerate().flat_map(|(i, e)| e.refs.iter().map(move |r| (r, i))).collect();
        self.stored.sequences.iter().map(|s| s.ends.iter().map(|r| of.get(r).copied()).collect()).collect()
    }

    /// 図面の順。電線を1本だけ接続できる端子が途中になるときは、順の端へ移す (移せなければ描いたまま)。
    fn drawing_order(&self, group: &Group, routes: &[Route], tree: &Tree, ends: &[End], node_of_end: &[usize]) -> Vec<usize> {
        let order = group.ends.clone();
        let drawn: Vec<(usize, usize)> =
            routes.iter().filter(|r| self.conducts(&r.path)).map(|r| (r.ends[0], r.ends[1])).collect();
        let singles: Vec<usize> = order.iter().copied().filter(|&e| ends[e].single).collect();
        let crowded = singles.iter().any(|e| drawn.iter().filter(|(a, b)| a == e || b == e).count() > 1);
        if order.len() < 3 || singles.len() > 2 || !crowded {
            return order;
        }
        let mut moved: Vec<usize> = order.iter().copied().filter(|e| !singles.contains(e)).collect();
        let front = order.iter().position(|e| *e == singles[0]).is_some_and(|i| 2 * i < order.len());
        match singles[..] {
            [one] if front => moved.insert(0, one),
            [one] => moved.push(one),
            [first, second] => {
                moved.insert(0, first);
                moved.push(second);
            }
            _ => {}
        }
        // 長さや端末処理を記録した組は、記録を失わないように崩さない
        let kept: BTreeSet<(usize, usize)> = moved.windows(2).map(|w| pair(w[0], w[1])).collect();
        let loses = routes.iter().any(|r| !kept.contains(&pair(r.ends[0], r.ends[1])) && self.records(r, ends).next().is_some());
        if loses || self.problem(&moved, routes, tree, ends, node_of_end).is_some() {
            return order;
        }
        moved
    }

    /// 道に電線か芯がある (重ねた端子だけの道ではない)。
    fn conducts(&self, path: &[usize]) -> bool {
        path.iter().any(|&e| {
            let edge = &self.edges[e];
            edge.cond != Cond::None || [edge.a, edge.b].iter().any(|&n| self.nodes[n].sheet == usize::MAX)
        })
    }

    /// 順`order`を使えない理由。`drawn`はこのまとまりの図面の順の道。
    fn problem(&self, order: &[usize], drawn: &[Route], tree: &Tree, ends: &[End], node_of_end: &[usize]) -> Option<OrderProblem> {
        let paths = chain(order, tree, node_of_end);
        let text = |list: &[usize]| list.iter().map(|&e| ends[e].text.clone()).collect::<Vec<_>>();
        let of = |kind, list: &[usize]| Some(OrderProblem { kind, terminals: text(list) });
        for (i, &e) in order.iter().enumerate() {
            let interior = i > 0 && i + 1 < order.len();
            if interior && ends[e].single && self.conducts(&paths[i - 1].2) && self.conducts(&paths[i].2) {
                return of(ProblemKind::Capacity, &[e]);
            }
        }
        let mut cores = HashSet::new();
        for (from, to, path) in &paths {
            if path.iter().any(|&e| self.is_core(e) && !cores.insert(e)) {
                return of(ProblemKind::Core, &[*from, *to]);
            }
        }
        let new: BTreeSet<(usize, usize)> = paths.iter().map(|p| pair(p.0, p.1)).collect();
        let old: BTreeSet<(usize, usize)> = drawn.iter().map(|r| pair(r.ends[0], r.ends[1])).collect();
        if new == old {
            return None;
        }
        let dropped = || drawn.iter().filter(|r| !new.contains(&pair(r.ends[0], r.ends[1])));
        let fixed = [ProblemKind::Core, ProblemKind::Stacked, ProblemKind::Length];
        for kind in fixed {
            let found = dropped().find(|r| match kind {
                ProblemKind::Core => r.own.iter().any(|&e| self.is_core(e)),
                ProblemKind::Stacked => !self.conducts(&r.path),
                _ => self.own_length(r, ends),
            });
            if let Some(r) = found {
                return of(kind, &r.ends);
            }
        }
        self.mixed(drawn).then(|| OrderProblem { kind: ProblemKind::Mixed, terminals: Vec::new() })
    }

    /// 道が描いた配線1本まるごとで、その配線に、接続の記録の写しではない長さがある。
    fn own_length(&self, route: &Route, ends: &[End]) -> bool {
        let mut wire = None;
        let mut covered = 0.0;
        for &e in &route.path {
            let (w, length) = match self.edges[e].cond {
                Cond::Wire(w, length) => (w, length),
                // ラベルと重ねた端子には電線がない
                Cond::None => continue,
                Cond::Core(_) => return false,
            };
            if wire.is_some_and(|x| x != w) {
                return false;
            }
            wire = Some(w);
            covered += length;
        }
        let Some(w) = wire.map(|w| &self.wires[w]) else { return false };
        let Some(length) = w.wire.length_m else { return false };
        if (covered - w.length).abs() >= crate::netlist::CONNECT_EPS {
            return false;
        }
        !self.records(route, ends).any(|d| d.data.length_m == Some(length))
    }

    /// 道の両端の組に記録した、長さと端末処理。
    fn records<'s>(&'s self, route: &Route, ends: &'s [End]) -> impl Iterator<Item = &'s ConnectionDataEntry> {
        let [a, b] = route.ends.map(|e| &ends[e].refs);
        self.stored.data.iter().filter(move |d| {
            let key = &d.key;
            a.contains(&key.a) && b.contains(&key.b) || a.contains(&key.b) && b.contains(&key.a)
        })
    }

    /// まとまりの配線に書いた線色・線径・品番・線番が、2種類以上ある (芯の配線は数えない)。
    fn mixed(&self, drawn: &[Route]) -> bool {
        let mut values: [BTreeSet<String>; 4] = Default::default();
        for &e in drawn.iter().flat_map(|r| &r.path) {
            let Cond::Wire(w, _) = self.edges[e].cond else { continue };
            let w = &self.wires[w];
            if w.breakout || w.core_label.is_some() {
                continue;
            }
            let sq = if w.wire.sq > 0.0 { crate::reports::fmt_num(w.wire.sq) } else { String::new() };
            let written = [
                crate::wire_note::color_display(&w.wire.color).to_string(),
                sq,
                w.wire.part_no.clone().unwrap_or_default(),
                w.wire.net.clone().unwrap_or_default(),
            ];
            for (list, value) in values.iter_mut().zip(written) {
                if !value.trim().is_empty() {
                    list.insert(value.trim().to_string());
                }
            }
        }
        values.iter().any(|v| v.len() > 1)
    }
}

fn chain(order: &[usize], tree: &Tree, node_of_end: &[usize]) -> Vec<Path> {
    order.windows(2).map(|w| (w[0], w[1], tree.path(node_of_end[w[1]], node_of_end[w[0]]))).collect()
}

/// 端子の組が違う指定の理由。
fn mismatch(stored: &[Option<usize>], group: &[usize], ends: &[End]) -> OrderProblem {
    let added: Vec<String> =
        group.iter().filter(|e| !stored.contains(&Some(**e))).map(|&e| ends[e].text.clone()).collect();
    let outside: Vec<String> = stored.iter().flatten().filter(|e| !group.contains(e)).map(|&e| ends[e].text.clone()).collect();
    let missing = !outside.is_empty() || stored.iter().any(Option::is_none);
    let (kind, terminals) = match (added.is_empty(), missing) {
        (false, false) => (ProblemKind::Added, added),
        (true, _) => (ProblemKind::Removed, outside),
        (false, true) => (ProblemKind::Changed, Vec::new()),
    };
    OrderProblem { kind, terminals }
}
