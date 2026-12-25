//! 接点を閉じると電源が短絡する回路 (正転・逆転など) を、同時に閉じない組に分けるための探索。
//! 図面に依存しない純関数で、検証 ([`crate::verify`]) が使う。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// 分けて計算する状態の数の上限 (接点の側ごと)。
pub(crate) const MAX_CONTACT_STATES: usize = 16;
/// 同時に開く機器の数の上限。
const MAX_DEPTH: usize = 4;
/// 調べる組み合わせの数の上限。
const MAX_PROBES: usize = 64;

/// 節点と節点をつなぐ導体。`switch` は開くと切れる機器の参照記号。
pub(crate) struct Edge<'a> {
    pub a: &'a str,
    pub b: &'a str,
    pub switch: Option<&'a str>,
}

/// `from` から `to` への一番短い経路にある機器の参照記号 (経路の順・重複なし)。経路がなければ None。
pub(crate) fn shortest_path(edges: &[Edge], from: &str, to: &str) -> Option<Vec<String>> {
    let mut neighbours: BTreeMap<&str, Vec<(&str, Option<&str>)>> = BTreeMap::new();
    for e in edges {
        neighbours.entry(e.a).or_default().push((e.b, e.switch));
        neighbours.entry(e.b).or_default().push((e.a, e.switch));
    }
    // 節点ごとの、たどってきた手前の節点と機器
    let mut came: BTreeMap<&str, (&str, Option<&str>)> = BTreeMap::from([(from, (from, None))]);
    let mut queue = VecDeque::from([from]);
    while let Some(node) = queue.pop_front() {
        if node == to {
            break;
        }
        for &(next, switch) in neighbours.get(node).into_iter().flatten() {
            if let std::collections::btree_map::Entry::Vacant(slot) = came.entry(next) {
                slot.insert((node, switch));
                queue.push_back(next);
            }
        }
    }
    came.get(to)?;
    let mut path: Vec<String> = Vec::new();
    let mut at = to;
    while at != from {
        let (previous, switch) = came[at];
        if let Some(r) = switch {
            path.push(r.to_string());
        }
        at = previous;
    }
    path.reverse();
    let mut seen = BTreeSet::new();
    path.retain(|r| seen.insert(r.clone()));
    Some(path)
}

/// 短絡しない「開く機器の組」を深さ優先で集める。`path` はすべて閉じたときの短絡経路の機器。
/// `probe` は組を開いた状態を調べ、まだ短絡していればその経路の機器を返す。
pub(crate) fn exclusive_states(
    path: &[String],
    mut probe: impl FnMut(&BTreeSet<String>) -> Option<Vec<String>>,
) -> Vec<BTreeSet<String>> {
    let mut search = Search { seen: BTreeSet::new(), states: Vec::new() };
    search.split(&BTreeSet::new(), path, &mut probe);
    search.states.sort();
    search.states
}

struct Search {
    seen: BTreeSet<BTreeSet<String>>,
    states: Vec<BTreeSet<String>>,
}

impl Search {
    /// `open` を開いてもまだ `path` で短絡しているので、経路の機器を1つずつ足して開く。
    fn split(
        &mut self,
        open: &BTreeSet<String>,
        path: &[String],
        probe: &mut dyn FnMut(&BTreeSet<String>) -> Option<Vec<String>>,
    ) {
        for reference in path {
            if self.states.len() >= MAX_CONTACT_STATES || self.seen.len() >= MAX_PROBES {
                return;
            }
            let mut next = open.clone();
            next.insert(reference.clone());
            if !self.seen.insert(next.clone()) {
                continue;
            }
            match probe(&next) {
                None => self.states.push(next),
                Some(path) if next.len() < MAX_DEPTH => self.split(&next, &path, probe),
                Some(_) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edge<'a>(a: &'a str, b: &'a str, switch: Option<&'a str>) -> Edge<'a> {
        Edge { a, b, switch }
    }

    fn set(refs: &[&str]) -> BTreeSet<String> {
        refs.iter().map(|r| r.to_string()).collect()
    }

    fn names(refs: &[&str]) -> Vec<String> {
        refs.iter().map(|r| r.to_string()).collect()
    }

    /// A path lists the devices it passes through, taking the shortest way.
    /// 経路は一番短い道を通り、その道にある機器を順に挙げます。
    #[test]
    fn the_shortest_path_lists_its_devices() {
        let edges = [
            edge("p", "a", Some("K1")),
            edge("a", "b", None),
            edge("b", "n", Some("K2")),
            edge("p", "c", Some("K3")),
            edge("c", "d", Some("K4")),
            edge("d", "e", Some("K4")),
            edge("e", "n", Some("K5")),
        ];
        assert_eq!(shortest_path(&edges, "p", "n"), Some(names(&["K1", "K2"])));
    }

    /// Nodes that are not connected have no path, and a plain wire path lists no device.
    /// つながらない節点には経路がなく、配線だけの経路には機器がありません。
    #[test]
    fn no_path_and_a_wire_only_path_are_told_apart() {
        let edges = [edge("p", "n", None)];
        assert_eq!(shortest_path(&edges, "p", "n"), Some(Vec::new()));
        assert_eq!(shortest_path(&edges, "p", "x"), None);
    }

    /// Opening either of two devices that together short the supply gives one state each.
    /// 2つで短絡する機器は、どちらか一方を開いた状態を1つずつ作ります。
    #[test]
    fn two_devices_give_two_states() {
        let states = exclusive_states(&names(&["K2", "K1"]), |_| None);
        assert_eq!(states, vec![set(&["K1"]), set(&["K2"])]);
    }

    /// A state that is still shorted is split again, and the same combination is kept only once.
    /// まだ短絡する状態はさらに分け、同じ組み合わせは1回だけ残します。
    #[test]
    fn a_still_shorted_state_is_split_again() {
        // K1・K2・K3 のうち2つを閉じると短絡する
        let all = ["K1", "K2", "K3"];
        let states = exclusive_states(&names(&["K1", "K2"]), |open| {
            let closed: Vec<String> = all.iter().filter(|r| !open.contains(**r)).map(|r| r.to_string()).collect();
            (closed.len() >= 2).then(|| closed[..2].to_vec())
        });
        assert_eq!(states, vec![set(&["K1", "K2"]), set(&["K1", "K3"]), set(&["K2", "K3"])]);
    }

    /// Nothing is found when the short has no device that can be opened.
    /// 短絡の経路に開ける機器がなければ、状態は1つもありません。
    #[test]
    fn a_path_without_devices_gives_no_state() {
        assert!(exclusive_states(&[], |_| None).is_empty());
    }

    /// The search gives up beyond four devices opened at once.
    /// 同時に開く機器が4つを超える組み合わせは探しません。
    #[test]
    fn the_search_stops_at_four_open_devices() {
        let mut deepest = 0;
        let states = exclusive_states(&names(&["K0"]), |open| {
            deepest = deepest.max(open.len());
            Some(vec![format!("K{}", open.len())])
        });
        assert!(states.is_empty());
        assert_eq!(deepest, 4);
    }

    /// No more than sixteen states are collected.
    /// 集める状態は16個までです。
    #[test]
    fn at_most_sixteen_states_are_collected() {
        let path: Vec<String> = (0..30).map(|i| format!("K{i:02}")).collect();
        assert_eq!(exclusive_states(&path, |_| None).len(), MAX_CONTACT_STATES);
    }
}
