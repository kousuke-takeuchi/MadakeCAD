//! 接点をすべて閉じると電源が短絡する回路 (正転・逆転など) を、同時に閉じない組に分けるための探索。
//! 図面に依存しない純関数で、検証 ([`crate::verify`]) が使う。
//!
//! 開いて分けるのは、コイルで動く接点だけ。人が操作するスイッチと保護機器は、短絡の経路にあっても閉じたままにする。
//! 結果は辺と電源を渡す順によらない (参照記号の自然順で選ぶ)。

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::natural::natural_cmp;
use crate::spice::Groups;

/// 分けて計算する状態の数の上限 (c接点の側ごと)。
pub(crate) const MAX_CONTACT_STATES: usize = 16;
/// 同時に閉じない接点の組をすべて調べる、機器の数の上限。
const MAX_PAIRED: usize = 40;

/// 接点が閉じているとき。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Closes {
    AtRest,
    WhenOperated,
    Always,
}

/// コイルで動く接点。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Contact<'a> {
    /// 参照記号 (未入力なら空)。
    pub reference: &'a str,
    pub closes: Closes,
}

/// 節点と節点をつなぐ導体。`contact` が None の辺は、いつも閉じている。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Edge<'a> {
    pub a: &'a str,
    pub b: &'a str,
    pub contact: Option<Contact<'a>>,
}

/// 短絡を分けた結果。
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Split {
    /// 状態ごとの、開く機器の組。どれも余分に開いていない。分ける短絡がなければ空。
    pub open_sets: Vec<BTreeSet<String>>,
    /// すべてを同時に閉じると短絡する機器の組 (参照記号の自然順)。
    pub groups: Vec<Vec<String>>,
    /// 状態の数の上限のため、閉じた状態を1つも計算しない機器。
    pub unclosed: Vec<String>,
    /// 参照記号のない接点のため分けられない短絡の、経路にある接点 (辺の番号)。
    pub undecided: Vec<usize>,
}

/// 接点だけを残してまとめた回路の、接点1つ。
struct Link<'a> {
    a: &'a str,
    b: &'a str,
    contact: Contact<'a>,
    /// もとの辺の番号。
    edge: usize,
}

struct Circuit<'a> {
    links: Vec<Link<'a>>,
    at: BTreeMap<&'a str, Vec<usize>>,
}

/// 辺をすべて閉じたとき、`pairs` の両端がつながるか。
pub(crate) fn connected<'a>(edges: &[Edge<'a>], pairs: &[(&'a str, &'a str)]) -> Vec<bool> {
    let mut nodes = Groups::new();
    for e in edges {
        nodes.union(&e.a, &e.b);
    }
    pairs.iter().map(|(from, to)| nodes.find(from) == nodes.find(to)).collect()
}

/// 接点をすべて閉じると短絡する電源 (+ 側と − 側の節点) を調べ、同時に閉じない組に分ける。
///
/// 分けるのは、違う参照記号の接点が2つ以上閉じて初めて短絡する電源と、1つの機器のa接点とb接点が直列の電源だけ。
/// それ以外は図面の短絡なので、分けずに残す。
pub(crate) fn split_shorts<'a>(edges: &[Edge<'a>], supplies: &[(&'a str, &'a str)]) -> Split {
    let mut nodes = Groups::new();
    for e in edges.iter().filter(|e| e.contact.is_none()) {
        nodes.union(&e.a, &e.b);
    }
    let mut links: Vec<Link> = Vec::new();
    for (edge, e) in edges.iter().enumerate() {
        let Some(contact) = e.contact else { continue };
        let (a, b) = (nodes.find(&e.a), nodes.find(&e.b));
        if a != b {
            links.push(Link { a, b, contact, edge });
        }
    }
    links.sort_by(|x, y| natural_cmp(x.contact.reference, y.contact.reference).then_with(|| (x.a, x.b).cmp(&(y.a, y.b))));
    let circuit = Circuit::new(links);
    let supplies: BTreeSet<(&str, &str)> = supplies.iter().map(|(p, m)| (nodes.find(p), nodes.find(m))).collect();

    let mut split = Split::default();
    let mut kept: Vec<(&str, &str)> = Vec::new();
    for (from, to) in supplies {
        if circuit.path(from, to, |_| true).is_none() || circuit.is_drawn_short(from, to) {
            continue;
        }
        match circuit.unnamed_path(from, to) {
            Some(path) => split.undecided.extend(path.iter().map(|&i| circuit.links[i].edge)),
            None => kept.push((from, to)),
        }
    }
    if !kept.is_empty() {
        let mut search = Search { circuit: &circuit, supplies: kept, groups: BTreeSet::new() };
        (split.open_sets, split.unclosed) = search.states();
        split.groups = search.conflicts();
    }
    split
}

impl<'a> Circuit<'a> {
    fn new(links: Vec<Link<'a>>) -> Self {
        let mut at: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (i, link) in links.iter().enumerate() {
            at.entry(link.a).or_default().push(i);
            at.entry(link.b).or_default().push(i);
        }
        Self { links, at }
    }

    /// `closed` の接点だけを通る、接点の数が一番少ない経路。
    fn path(&self, from: &str, to: &str, closed: impl Fn(&Contact) -> bool) -> Option<Vec<usize>> {
        // 節点ごとの、たどってきた接点と手前の節点
        let mut came: BTreeMap<&str, Option<(usize, &str)>> = BTreeMap::from([(from, None)]);
        let mut queue = VecDeque::from([from]);
        while let Some(node) = queue.pop_front() {
            if node == to {
                break;
            }
            for &i in self.at.get(node).into_iter().flatten() {
                let link = &self.links[i];
                let next = if link.a == node { link.b } else { link.a };
                if closed(&link.contact) && !came.contains_key(next) {
                    came.insert(next, Some((i, node)));
                    queue.push_back(next);
                }
            }
        }
        let mut path = Vec::new();
        let mut step = *came.get(to)?;
        while let Some((i, previous)) = step {
            path.push(i);
            step = came[previous];
        }
        Some(path)
    }

    /// 参照記号のある機器 (重複なし)。
    fn references(&self) -> BTreeSet<&'a str> {
        self.links.iter().map(|l| l.contact.reference).filter(|r| !r.is_empty()).collect()
    }

    /// 何も動いていないとき、または1つの機器が動いただけで短絡するか。
    fn is_drawn_short(&self, from: &str, to: &str) -> bool {
        from == to
            || self.path(from, to, |c| c.closes != Closes::WhenOperated).is_some()
            || self.links.iter().any(|l| (l.a, l.b) == (from, to) || (l.b, l.a) == (from, to))
            || self.one_device_path(from, to, false).is_some()
    }

    /// 参照記号のない接点と、機器1つだけを通る経路。
    fn unnamed_path(&self, from: &str, to: &str) -> Option<Vec<usize>> {
        self.path(from, to, |c| c.reference.is_empty()).or_else(|| self.one_device_path(from, to, true))
    }

    /// 1つの機器の、同時に閉じる接点だけを通る経路。`unnamed` なら参照記号のない接点も通る。
    fn one_device_path(&self, from: &str, to: &str, unnamed: bool) -> Option<Vec<usize>> {
        self.references().into_iter().find_map(|r| {
            [Closes::AtRest, Closes::WhenOperated].into_iter().find_map(|state| {
                self.path(from, to, |c| {
                    if c.reference.is_empty() { unnamed } else { c.reference == r && [state, Closes::Always].contains(&c.closes) }
                })
            })
        })
    }
}

struct Search<'c, 'a> {
    circuit: &'c Circuit<'a>,
    supplies: Vec<(&'a str, &'a str)>,
    /// 見つかった短絡の経路にある機器の組。
    groups: BTreeSet<BTreeSet<String>>,
}

impl Search<'_, '_> {
    /// `open` を開いても残る短絡の経路にある機器 (自然順)。短絡がなければ None。
    fn short(&mut self, open: &BTreeSet<String>) -> Option<Vec<String>> {
        let circuit = self.circuit;
        let path = self.supplies.iter().find_map(|(from, to)| circuit.path(from, to, |c| !open.contains(c.reference)))?;
        let references = path.iter().map(|&i| circuit.links[i].contact.reference).filter(|r| !r.is_empty());
        let group: BTreeSet<String> = references.map(str::to_string).collect();
        self.groups.insert(group.clone());
        Some(sorted(group))
    }

    /// 短絡がなくなるまで経路の機器を1つずつ開き、開かなくてよかったものを閉じ直す。`keep` は開かない。
    fn repair(&mut self, mut open: BTreeSet<String>, keep: Option<&str>) -> Option<BTreeSet<String>> {
        while let Some(path) = self.short(&open) {
            open.insert(path.into_iter().find(|r| Some(r.as_str()) != keep)?);
        }
        for reference in sorted(open.clone()) {
            open.remove(&reference);
            if self.short(&open).is_some() {
                open.insert(reference);
            }
        }
        Some(open)
    }

    /// 短絡しない状態と、上限のため閉じた状態を計算しない機器。
    /// 最初の状態で開いた機器ごとに、それを閉じて代わりの機器を開いた状態を足す。
    fn states(&mut self) -> (Vec<BTreeSet<String>>, Vec<String>) {
        let Some(first) = self.repair(BTreeSet::new(), None) else { return Default::default() };
        let opened = sorted(first.clone());
        let mut states = vec![first.clone()];
        let mut unclosed = Vec::new();
        for reference in opened {
            if states.iter().any(|open| !open.contains(&reference)) {
                continue;
            }
            let mut open = first.clone();
            open.remove(&reference);
            // 1つの機器のa接点とb接点が直列で短絡するものは、閉じた状態がない
            let Some(state) = self.repair(open, Some(&reference)) else { continue };
            if states.len() < MAX_CONTACT_STATES {
                states.push(state);
            } else {
                unclosed.push(reference);
            }
        }
        (states, unclosed)
    }

    /// 同時に閉じると短絡する機器の組。探索で通らなかった2つの組も調べ、ほかの組を含む組は除く。
    fn conflicts(&self) -> Vec<Vec<String>> {
        let mut groups = self.groups.clone();
        let involved: Vec<&String> = self.groups.iter().filter(|g| g.len() > 1).flatten().collect::<BTreeSet<_>>().into_iter().collect();
        if involved.len() <= MAX_PAIRED {
            for (i, a) in involved.iter().enumerate() {
                for b in &involved[i + 1..] {
                    let both = |c: &Contact| c.reference == *a || c.reference == *b || c.reference.is_empty();
                    if self.supplies.iter().any(|(from, to)| self.circuit.path(from, to, both).is_some()) {
                        groups.insert(BTreeSet::from([a.to_string(), b.to_string()]));
                    }
                }
            }
        }
        let minimal = groups.iter().filter(|g| !groups.iter().any(|other| other != *g && other.is_subset(g)));
        let mut out: Vec<Vec<String>> = minimal.map(|g| sorted(g.clone())).collect();
        out.sort_by(|x, y| {
            let mut pairs = x.iter().zip(y).map(|(a, b)| natural_cmp(a, b));
            pairs.find(|o| *o != Ordering::Equal).unwrap_or(x.len().cmp(&y.len()))
        });
        out
    }
}

/// 参照記号の自然順。
fn sorted(references: BTreeSet<String>) -> Vec<String> {
    let mut out: Vec<String> = references.into_iter().collect();
    out.sort_by(|a, b| natural_cmp(a, b));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wire<'a>(a: &'a str, b: &'a str) -> Edge<'a> {
        Edge { a, b, contact: None }
    }

    fn make<'a>(reference: &'a str, a: &'a str, b: &'a str) -> Edge<'a> {
        Edge { a, b, contact: Some(Contact { reference, closes: Closes::WhenOperated }) }
    }

    fn brk<'a>(reference: &'a str, a: &'a str, b: &'a str) -> Edge<'a> {
        Edge { a, b, contact: Some(Contact { reference, closes: Closes::AtRest }) }
    }

    fn set(refs: &[&str]) -> BTreeSet<String> {
        refs.iter().map(|r| r.to_string()).collect()
    }

    /// 辺の順をいろいろに変えて同じ結果になることを確かめ、その結果を返す。
    fn split(edges: &[Edge]) -> Split {
        let result = split_shorts(edges, &[("p", "n")]);
        let count = edges.len();
        for step in 1..12 {
            let mut shuffled = edges.to_vec();
            for i in 0..count {
                shuffled.swap(i, (i * 7 + step * 5) % count);
            }
            for e in shuffled.iter_mut().skip(step % 2).step_by(2) {
                (e.a, e.b) = (e.b, e.a);
            }
            let again = split_shorts(&shuffled, &[("p", "n")]);
            assert_eq!((&again.open_sets, &again.groups, &again.unclosed), (&result.open_sets, &result.groups, &result.unclosed));
        }
        result
    }

    /// `count` 組の正転 F と逆転 R の接点。`from` は組につながる + 側の節点。
    fn reversing(count: usize) -> Vec<[String; 3]> {
        (1..=count).map(|i| [format!("F{i}"), format!("R{i}"), format!("m{i}")]).collect()
    }

    fn reversing_edges<'a>(pairs: &'a [[String; 3]], from: &'a str) -> Vec<Edge<'a>> {
        pairs.iter().flat_map(|[f, r, m]| [make(f, from, m), make(r, m, "n")]).collect()
    }

    fn assert_every_contact_closes(found: &Split, pairs: &[[String; 3]]) {
        for reference in pairs.iter().flat_map(|[f, r, _]| [f, r]) {
            assert!(found.open_sets.iter().any(|open| !open.contains(reference)), "{reference}: {:?}", found.open_sets);
        }
        // 閉じると短絡する機器だけを開いている (組ごとに1つ)
        assert!(found.open_sets.iter().all(|open| open.len() == pairs.len()), "{:?}", found.open_sets);
    }

    /// A forward and a reverse contactor give two states, each with one of them open.
    /// 正転と逆転の接触器は、どちらか一方を開いた2つの状態に分けます。
    #[test]
    fn one_pair_gives_two_states() {
        let found = split(&[make("K2", "p", "a"), make("K1", "a", "n")]);
        assert_eq!(found.open_sets, vec![set(&["K1"]), set(&["K2"])]);
        assert_eq!(found.groups, vec![vec!["K1".to_string(), "K2".to_string()]]);
        assert!(found.unclosed.is_empty() && found.undecided.is_empty());
    }

    /// Three contactors of which only one may close give three states, each with one of them closed.
    /// 1つだけしか閉じてはいけない3つの接触器は、1つずつ閉じた3つの状態に分けます。
    #[test]
    fn three_exclusive_contactors_give_three_states() {
        let contacts = [("K1", "u", "v"), ("K2", "v", "w"), ("K3", "w", "u")];
        let edges: Vec<Edge> = contacts.iter().flat_map(|(k, plus, minus)| [make(k, "p", plus), make(k, "n", minus)]).collect();
        let mut found = split(&edges);
        found.open_sets.sort();
        assert_eq!(found.open_sets, vec![set(&["K1", "K2"]), set(&["K1", "K3"]), set(&["K2", "K3"])]);
        assert_eq!(found.groups.len(), 3, "{:?}", found.groups);
    }

    /// Five independent pairs need only six states, and every contactor is closed in at least one of them.
    /// 互いに関係のない5組の正転・逆転は6つの状態で足り、どの接触器もどれかの状態で閉じています。
    #[test]
    fn independent_pairs_do_not_multiply() {
        let pairs = reversing(5);
        let found = split(&reversing_edges(&pairs, "p"));
        assert_eq!(found.open_sets.len(), 6, "{:?}", found.open_sets);
        assert_every_contact_closes(&found, &pairs);
        assert!(found.unclosed.is_empty());
        assert_eq!(found.groups.len(), 5, "{:?}", found.groups);
    }

    /// Switches worked by hand in front of the pairs change nothing: they stay closed and each contactor still closes in some state.
    /// 手で操作するスイッチが手前に2つあっても閉じたままにし、どの接触器もどれかの状態で閉じています。
    #[test]
    fn pairs_behind_switches_split_only_by_their_contactors() {
        let pairs = reversing(3);
        let mut edges = reversing_edges(&pairs, "q");
        edges.extend([wire("p", "s"), wire("s", "q")]);
        let found = split(&edges);
        assert_every_contact_closes(&found, &pairs);
        assert!(found.unclosed.is_empty());
    }

    /// References are taken in number order, so K2 is opened before K10.
    /// 参照記号は番号の順に選ぶので、K10 より先に K2 を開きます。
    #[test]
    fn references_are_taken_in_number_order() {
        let found = split(&[make("K10", "p", "a"), make("K2", "a", "n")]);
        assert_eq!(found.open_sets, vec![set(&["K2"]), set(&["K10"])]);
        assert_eq!(found.groups, vec![vec!["K2".to_string(), "K10".to_string()]]);
    }

    /// When the limit of sixteen states is reached, the contactors that never close are listed.
    /// 状態の数が上限の16に達すると、閉じた状態を計算しない接触器を挙げます。
    #[test]
    fn contactors_beyond_the_limit_are_listed() {
        let pairs = reversing(18);
        let found = split(&reversing_edges(&pairs, "p"));
        assert_eq!(found.open_sets.len(), MAX_CONTACT_STATES);
        assert_eq!(found.unclosed, vec!["F16".to_string(), "F17".to_string(), "F18".to_string()]);
    }

    /// A short that one device closes by itself, or that needs no contact at all, is not split.
    /// 1つの機器が閉じるだけで起きる短絡と、接点を通らない短絡は、分けません。
    #[test]
    fn a_short_through_one_device_is_not_split() {
        assert_eq!(split(&[make("K1", "p", "n")]), Split::default());
        assert_eq!(split(&[make("K1", "p", "a"), make("K1", "a", "n")]), Split::default());
        assert_eq!(split(&[wire("p", "a"), wire("a", "n")]), Split::default());
    }

    /// A short through one device is found even when a shorter way through two devices exists.
    /// 2つの機器を通る短絡が別にあっても、1つの機器だけで起きる短絡を見つけ、分けません。
    #[test]
    fn a_one_device_short_is_found_among_others() {
        let edges = [
            make("K1", "p", "a"),
            make("K2", "a", "n"),
            make("K3", "p", "b"),
            make("K3", "b", "c"),
            make("K3", "c", "n"),
        ];
        assert_eq!(split(&edges), Split::default());
    }

    /// Break contacts of different devices are closed together at rest, so a short through them is not split.
    /// 別々の機器のb接点は何も動いていないとき同時に閉じているので、それらを通る短絡は分けません。
    #[test]
    fn a_short_at_rest_is_not_split() {
        assert_eq!(split(&[brk("K1", "p", "a"), brk("K2", "a", "n")]), Split::default());
    }

    /// A make and a break contact of one device never close together, so the device is opened in the only state.
    /// 1つの機器のa接点とb接点は同時に閉じないので、その機器を開いた状態だけになります。
    #[test]
    fn a_make_and_break_pair_of_one_device_is_opened() {
        let found = split(&[make("K1", "p", "a"), brk("K1", "a", "n")]);
        assert_eq!(found.open_sets, vec![set(&["K1"])]);
        assert_eq!(found.groups, vec![vec!["K1".to_string()]]);
        assert!(found.unclosed.is_empty());
    }

    /// Contacts without a reference cannot be told apart, so the short is reported as undecided.
    /// 参照記号のない接点は区別できないので、その短絡は分けられないものとして返します。
    #[test]
    fn contacts_without_a_reference_are_undecided() {
        let found = split_shorts(&[make("", "p", "a"), make("", "a", "n")], &[("p", "n")]);
        assert!(found.open_sets.is_empty());
        assert_eq!(found.undecided.iter().copied().collect::<BTreeSet<_>>(), BTreeSet::from([0, 1]));
    }

    /// A supply shorted by the drawing does not keep another supply from being split.
    /// 図面の短絡がある電源と別の電源は、それぞれ分けて調べます。
    #[test]
    fn supplies_are_examined_one_by_one() {
        let edges = [make("K9", "p", "n"), make("K1", "p2", "a"), make("K2", "a", "n2")];
        let found = split_shorts(&edges, &[("p", "n"), ("p2", "n2")]);
        assert_eq!(found.open_sets, vec![set(&["K1"]), set(&["K2"])]);
    }

    /// Nodes are connected when wires and closed contacts join them, and separate otherwise.
    /// 配線と閉じた接点でつながる節点だけを、つながっていると判定します。
    #[test]
    fn connected_follows_wires_and_contacts() {
        let edges = [wire("p", "a"), make("K1", "a", "n")];
        assert_eq!(connected(&edges, &[("p", "n"), ("p", "x")]), vec![true, false]);
    }
}
