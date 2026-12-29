//! 端子台の内容 (設計 `2026-12-25-connection-model-design.md` §4、段階3)。
//!
//! 端子番号・ジャンパ・付属品・内外の向きは端子台の機器 ([`Device::content`]) が持つ。端子は
//! **鍵** (極の番号と段記号。採番し直しても変わらない) で指す。端子台のシンボルは `strip_poles`
//! (省略時は1から順) の極を描く。
//!
//! シンボルの属性 `terminal_numbers` / `jumpers` / `accessories` / `swapped` / `strip_ties` /
//! `strip_side` は、そのシンボルが描く分の**写し** (参照記号が機器のタグの写しであるのと同じ) で、
//! ファイルには書かない ([`for_file`])。編集で属性が変われば内容へ取り込み ([`settle`])、内容から
//! 写し直す。属性を書くだけの利用側はそのまま使える。

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub use crate::strip_content::*;

use crate::command::{Command, PatchOp};
use crate::device::{Device, DeviceId};
use crate::geometry::Point;
use crate::model::{Entity, EntityId, Project, SheetId, SymbolInstance};
use crate::symbol::{parse_terminal_no, resolve_symbol, SymbolDef};
use crate::terminal_chart::{
    is_terminal_block, terminal_numbers_of, terminal_numbers_of_instance, valid_terminal_numbers,
    ACCESSORIES_ATTR, ACCESSORY_END, SWAPPED_ATTR, TERMINAL_NUMBERS_ATTR,
};

/// 変換の知らせで、参照記号のない端子台を示す言葉。
const UNNAMED_STRIP: &str = "参照記号のない端子台";
/// ジャンパの属性。
pub const JUMPERS_ATTR: &str = "jumpers";
/// シンボルが描く極 (`"5-8"` や `"5,6,9"`)。省略時は1から順。写しではなく図面の内容。
pub const POLES_ATTR: &str = "strip_poles";
/// ほかのシンボルの端子へ渡すジャンパの写し (`"ピン番号=渡りの名前"` の `;` 区切り)。
pub const TIES_ATTR: &str = "strip_ties";
/// 内部側にするシンボルの側 (`left` / `right`) の写し。
pub const SIDE_ATTR: &str = "strip_side";

pub(crate) const VIEW_ATTRS: [&str; 6] = [TERMINAL_NUMBERS_ATTR, JUMPERS_ATTR, ACCESSORIES_ATTR, SWAPPED_ATTR, TIES_ATTR, SIDE_ATTR];

fn poles_of_def(def: &SymbolDef) -> usize {
    terminal_numbers_of(def).iter().map(|n| parse_terminal_no(n).0).collect::<BTreeSet<_>>().len()
}

/// `"5-8"` や `"5,6,9"` を極の番号の列にする。
pub fn parse_poles(spec: &str) -> Option<Vec<u32>> {
    let mut out = Vec::new();
    for item in spec.split(',').map(str::trim) {
        match item.split_once('-') {
            Some((a, b)) => {
                let (a, b) = (a.trim().parse::<u32>().ok()?, b.trim().parse::<u32>().ok()?);
                if a == 0 || b < a || (b - a) as usize >= crate::symbol::DYNAMIC_PIN_MAX {
                    return None;
                }
                out.extend(a..=b);
            }
            None => out.push(item.parse::<u32>().ok().filter(|n| *n > 0)?),
        }
    }
    let unique = out.iter().collect::<BTreeSet<_>>().len() == out.len();
    unique.then_some(out)
}

/// 極の番号の列を短く書く (連続は範囲)。
pub fn poles_to_string(poles: &[u32]) -> String {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for &p in poles {
        match out.last_mut() {
            Some((_, b)) if *b + 1 == p => *b = p,
            _ => out.push((p, p)),
        }
    }
    out.iter().map(|&(a, b)| if a == b { a.to_string() } else { format!("{a}-{b}") }).collect::<Vec<_>>().join(",")
}

/// シンボルが描く極の番号 (シンボルの極の順)。
pub fn symbol_poles(s: &SymbolInstance, def: &SymbolDef) -> Vec<u32> {
    let n = poles_of_def(def);
    s.attrs
        .get(POLES_ATTR)
        .and_then(|spec| parse_poles(spec))
        .filter(|p| p.len() == n)
        .unwrap_or_else(|| (1..=n as u32).collect())
}

/// シンボルの端子の鍵 (ピン順。[`terminal_numbers_of`]と同じ並び)。
pub fn symbol_keys(s: &SymbolInstance, def: &SymbolDef) -> Vec<String> {
    let poles = symbol_poles(s, def);
    terminal_numbers_of(def)
        .into_iter()
        .map(|raw| {
            let (pole, level) = parse_terminal_no(&raw);
            match poles.get((pole as usize).wrapping_sub(1)) {
                Some(p) => format!("{p}{}", level.map(String::from).unwrap_or_default()),
                None => raw,
            }
        })
        .collect()
}

/// 端子台を描くシンボル1個。
#[derive(Debug, Clone)]
pub struct Member {
    pub sheet: usize,
    pub id: EntityId,
    /// 整え案 (比較用) のシート。
    pub variant: bool,
    pub def: SymbolDef,
    /// 置いた向きで用紙の左 (上) にある側 ([`paper_side`])。
    pub paper: PinSide,
    pub keys: Vec<String>,
}

/// 端子台の機器を描くシンボル。並びは最初の端子の順 (同じならシート順)。
pub fn members(project: &Project, device: DeviceId) -> Vec<Member> {
    members_by_device(project, &BTreeSet::from([device])).remove(&device).unwrap_or_default()
}

/// 端子台の機器ごとの[`members`] (図面を1回だけ読む)。
pub fn members_by_device(project: &Project, devices: &BTreeSet<DeviceId>) -> BTreeMap<DeviceId, Vec<Member>> {
    let mut out: BTreeMap<DeviceId, Vec<Member>> = BTreeMap::new();
    for (i, sheet) in project.sheets.iter().enumerate() {
        for e in sheet.entities.values() {
            let Entity::Symbol(s) = e else { continue };
            let Some(device) = s.device.filter(|d| devices.contains(d)) else { continue };
            if !is_terminal_block(&s.symbol_id) {
                continue;
            }
            let Some(def) = resolve_symbol(&s.symbol_id) else { continue };
            let keys = symbol_keys(s, &def);
            out.entry(device).or_default().push(Member { sheet: i, id: s.id, variant: sheet.is_variant(), def, paper: paper_side(s), keys });
        }
    }
    for list in out.values_mut() {
        list.sort_by_cached_key(|m| (m.variant, m.keys.first().map(|k| parse_terminal_no(k)), m.sheet, m.id));
    }
    out
}

fn symbol<'a>(project: &'a Project, m: &Member) -> &'a SymbolInstance {
    match &project.sheets[m.sheet].entities[&m.id] {
        Entity::Symbol(s) => s,
        _ => unreachable!("シンボルだけを集める"),
    }
}

impl StripContent {
    /// 鍵の端子の番号。
    pub fn number_of<'a>(&'a self, key: &'a str) -> &'a str {
        self.terminals.iter().find(|t| t.key == key).map_or(key, |t| t.number.as_str())
    }

    fn set_number(&mut self, key: &str, number: Option<&str>) {
        let at = self.terminals.iter().position(|t| t.key == key);
        match (at, number) {
            (Some(i), Some(n)) => self.terminals[i].number = n.to_string(),
            (Some(i), None) => {
                self.terminals.remove(i);
            }
            (None, Some(n)) => self.terminals.push(StripTerminal { key: key.to_string(), number: n.to_string() }),
            (None, None) => {}
        }
        self.terminals.sort_by_cached_key(|t| parse_terminal_no(&t.key));
    }

    /// 鍵を指す欄をすべて`f`で置き換える。
    fn map_keys(&mut self, f: impl Fn(&str) -> Option<String>) {
        let swap = |k: &mut String| {
            if let Some(new) = f(k) {
                *k = new;
            }
        };
        if self.terminals.iter().any(|t| f(&t.key).is_some()) {
            self.terminals.iter_mut().for_each(|t| swap(&mut t.key));
            // 段の付け替えで同じ端子になった番号は、先の1つを残す
            let mut seen = BTreeSet::new();
            self.terminals.retain(|t| seen.insert(t.key.clone()));
            self.terminals.sort_by_cached_key(|t| parse_terminal_no(&t.key));
        }
        for j in &mut self.jumpers {
            swap(&mut j.from);
            swap(&mut j.to);
        }
        // 段の付け替えで両端が同じ端子になった指定は、何もつながない
        self.jumpers.retain(|j| j.from != j.to);
        self.accessories.iter_mut().filter_map(|a| a.before.as_mut()).for_each(swap);
        self.sides.swapped.iter_mut().for_each(swap);
    }
}

/// 端子台全体で、番号から鍵を引く表 (同じ番号は先のシンボル)。
fn by_number(content: &StripContent, members: &[Member]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for m in members {
        for key in &m.keys {
            out.entry(content.number_of(key).to_string()).or_insert_with(|| key.clone());
        }
    }
    out
}

/// `m`が末尾の付属品を持つシンボル (最も大きい極を描くもの) か。整え案のシートの写しも、元と同じに持つ。
fn holds_end(members: &[Member], m: &Member) -> bool {
    let top = |m: &Member| m.keys.iter().map(|k| parse_terminal_no(k).0).max();
    let last = members.iter().filter(|m| !m.variant).map(top).max();
    last.or_else(|| members.iter().map(top).max()) == Some(top(m))
}

/// 書いたとおりの指定`text`が、いまの番号でも同じ内容を指すならそれを使う。
fn kept_text(text: &Option<String>, parts: &[&str], sep: char, canonical: String) -> String {
    match text {
        Some(t) => {
            let mut read: Vec<&str> = t.split(sep).map(str::trim).collect();
            read.resize(parts.len(), "");
            if read == parts {
                t.clone()
            } else {
                canonical
            }
        }
        None => canonical,
    }
}

/// `members[index]`のシンボルの写し。値がNoneの属性は持たない。
fn view(content: &StripContent, device: DeviceId, members: &[Member], index: usize) -> BTreeMap<&'static str, String> {
    let m = &members[index];
    let has = |k: &str| m.keys.iter().any(|x| x == k);
    let mut out = BTreeMap::new();
    let mut put = |key: &'static str, items: Vec<String>, sep: &str| {
        if !items.is_empty() {
            out.insert(key, items.join(sep));
        }
    };
    let raw = terminal_numbers_of(&m.def);
    let numbers: Vec<String> = m.keys.iter().map(|k| content.number_of(k).to_string()).collect();
    let explicit = content.terminals.iter().any(|t| has(&t.key));
    if (explicit || numbers != raw) && valid_terminal_numbers(&numbers, raw.len()) {
        put(TERMINAL_NUMBERS_ATTR, numbers, ",");
    }
    let mut jumpers = Vec::new();
    let mut ties = Vec::new();
    for j in &content.jumpers {
        if j.to.is_empty() {
            if has(&j.from) {
                jumpers.extend(j.text.clone());
            }
            continue;
        }
        if j.rejected {
            continue;
        }
        match (has(&j.from), has(&j.to)) {
            (true, true) => {
                let (a, b) = (content.number_of(&j.from), content.number_of(&j.to));
                jumpers.push(kept_text(&j.text, &[a, b], '-', format!("{a}-{b}")));
            }
            (false, false) => {}
            (from, _) => {
                let (here, there) = if from { (&j.from, &j.to) } else { (&j.to, &j.from) };
                // 相手を描くシンボルが無ければ、つながない
                if members.iter().any(|o| o.keys.iter().any(|k| k == there)) {
                    if let Some(i) = m.keys.iter().position(|k| k == here) {
                        let tie = format!("{}={device}:{}:{}", raw[i], j.from, j.to);
                        if !ties.contains(&tie) {
                            ties.push(tie);
                        }
                    }
                }
            }
        }
    }
    put(JUMPERS_ATTR, jumpers, ",");
    put(TIES_ATTR, ties, ";");
    let holds_end = holds_end(members, m);
    let accessories = content
        .accessories
        .iter()
        .filter_map(|a| {
            let Some(kind) = a.kind else {
                return a.text.clone().filter(|_| a.before.as_deref().is_some_and(has));
            };
            let label = match &a.before {
                Some(k) if has(k) => content.number_of(k),
                None if holds_end => ACCESSORY_END,
                _ => return None,
            };
            let parts = [label, kind.as_str(), a.part_no.as_str()];
            Some(kept_text(&a.text, &parts, ':', parts.join(":")))
        })
        .collect();
    put(ACCESSORIES_ATTR, accessories, ",");
    let swapped = content
        .sides
        .swapped
        .iter()
        .filter_map(|k| match k.strip_prefix('?') {
            Some(unknown) => (index == 0).then(|| unknown.to_string()),
            None => has(k).then(|| content.number_of(k).to_string()),
        })
        .collect();
    put(SWAPPED_ATTR, swapped, ",");
    // 向きと違うときだけ写す (写しが無ければ、置いた向きがそのまま内部側)
    let side = content.sides.internal.filter(|side| *side != m.paper);
    put(SIDE_ATTR, side.map(|s| s.as_str().to_string()).into_iter().collect(), "");
    out
}

/// 属性`key`の値が、内容に取り込めない壊れた指定 (写しで消さずに残す) か。
fn unreadable_numbers(key: &str, value: &str, m: &Member) -> bool {
    let numbers: Vec<String> = value.split(',').map(|s| s.trim().to_string()).collect();
    key == TERMINAL_NUMBERS_ATTR && !valid_terminal_numbers(&numbers, m.keys.len())
}

/// `attrs`を写し`view`にする。
fn apply_view(attrs: &mut BTreeMap<String, String>, view: &BTreeMap<&'static str, String>, m: &Member) {
    for key in VIEW_ATTRS {
        match view.get(key) {
            Some(value) => {
                attrs.insert(key.to_string(), value.clone());
            }
            None => {
                if attrs.get(key).is_some_and(|v| !unreadable_numbers(key, v, m)) {
                    attrs.remove(key);
                }
            }
        }
    }
}

/// 同じ2つの端子のジャンパか (向きは問わない)。
fn same_ends(a: &StripJumper, b: &StripJumper) -> bool {
    (&a.from, &a.to) == (&b.from, &b.to) || (&a.from, &a.to) == (&b.to, &b.from)
}

/// `items`のうち`owned`のものを`new`に置き換える (位置は最初の`owned`の場所)。
fn replace_owned<T>(items: &mut Vec<T>, owned: impl Fn(&T) -> bool, new: Vec<T>) {
    let at = items.iter().position(&owned).unwrap_or(items.len());
    items.retain(|x| !owned(x));
    items.splice(at.min(items.len())..at.min(items.len()), new);
}

/// `members[index]`のシンボル`s`の属性のうち`changed`のものを内容へ取り込む。端子番号は先に
/// [`absorb_numbers`]で全部のシンボルの分を取り込んでおく。
fn absorb(content: &mut StripContent, s: &SymbolInstance, members: &[Member], index: usize, changed: &[&str]) {
    let m = &members[index];
    let has = |k: &str| m.keys.iter().any(|x| x == k);
    let keys = by_number(content, members);
    let Some(first) = m.keys.first().cloned() else { return };
    let spec = |key: &str| s.attrs.get(key).map(String::as_str).unwrap_or_default();
    let items = |key: &str| spec(key).split(',').filter(|i| !i.trim().is_empty()).map(str::to_string).collect::<Vec<_>>();
    if changed.contains(&JUMPERS_ATTR) {
        let old = content.jumpers.clone();
        let mut new: Vec<StripJumper> = Vec::new();
        for item in items(JUMPERS_ATTR) {
            let parts: Vec<&str> = item.split('-').map(str::trim).collect();
            let ends = match parts.as_slice() {
                [a, b] => keys.get(*a).zip(keys.get(*b)).filter(|(a, b)| a != b),
                _ => None,
            };
            new.push(match ends {
                Some((from, to)) => {
                    let wanted = StripJumper { from: from.clone(), to: to.clone(), ..Default::default() };
                    let same = old.iter().find(|j| same_ends(j, &wanted));
                    let canonical = format!("{}-{}", content.number_of(from), content.number_of(to));
                    StripJumper {
                        from: from.clone(),
                        to: to.clone(),
                        kind: same.map(|j| j.kind).unwrap_or_default(),
                        text: (item != canonical).then_some(item),
                        rejected: false,
                    }
                }
                None => StripJumper { from: first.clone(), text: Some(item), ..Default::default() },
            });
        }
        // ほかのシンボルへ渡るジャンパと同じ指定は増やさない
        new.retain(|n| {
            n.to.is_empty()
                || (has(&n.from) && has(&n.to))
                || !old.iter().any(|o| same_ends(o, n))
        });
        // 無効のままの指定は写しに出ないので、同じ端子を指定し直したときだけ置き換える
        let again: Vec<StripJumper> = new.iter().filter(|j| !j.to.is_empty()).cloned().collect();
        let owned = |j: &StripJumper| match j.to.is_empty() {
            true => has(&j.from),
            false => has(&j.from) && has(&j.to) && (!j.rejected || again.iter().any(|n| same_ends(n, j))),
        };
        replace_owned(&mut content.jumpers, owned, new);
    }
    if changed.contains(&ACCESSORIES_ATTR) {
        let holds_end = holds_end(members, m);
        let new = items(ACCESSORIES_ATTR)
            .into_iter()
            .map(|item| {
                let parts: Vec<&str> = item.split(':').map(str::trim).collect();
                let read = (parts.len() == 2 || parts.len() == 3)
                    .then(|| {
                        let kind: AccessoryKind =
                            serde_json::from_value(serde_json::Value::String(parts[1].to_string())).ok()?;
                        let before = match parts[0] {
                            ACCESSORY_END => None,
                            label => Some(keys.get(label)?.clone()),
                        };
                        Some((before, kind))
                    })
                    .flatten();
                match read {
                    Some((before, kind)) => {
                        let part_no = parts.get(2).copied().unwrap_or_default().to_string();
                        let canonical = format!("{}:{}:{part_no}", parts[0], kind.as_str());
                        let text = (item != canonical).then(|| item.clone());
                        StripAccessory { before, kind: Some(kind), part_no, text }
                    }
                    None => StripAccessory { before: Some(first.clone()), text: Some(item), ..Default::default() },
                }
            })
            .collect();
        let owned = |a: &StripAccessory| a.before.as_deref().map_or(holds_end, has);
        replace_owned(&mut content.accessories, owned, new);
    }
    if changed.contains(&SWAPPED_ATTR) {
        let new = items(SWAPPED_ATTR)
            .iter()
            .map(|item| item.trim())
            .map(|label| keys.get(label).cloned().unwrap_or_else(|| format!("?{label}")))
            .collect();
        let owned = |k: &String| if k.starts_with('?') { index == 0 } else { has(k) };
        replace_owned(&mut content.sides.swapped, owned, new);
    }
    if changed.contains(&SIDE_ATTR) && content.sides.internal.is_none() {
        content.sides.internal = PinSide::parse(spec(SIDE_ATTR));
    }
}

fn absorb_numbers(content: &mut StripContent, s: &SymbolInstance, m: &Member) {
    let numbers: Vec<String> =
        s.attrs.get(TERMINAL_NUMBERS_ATTR).map(|v| v.split(',').map(|n| n.trim().to_string()).collect()).unwrap_or_default();
    let valid = valid_terminal_numbers(&numbers, m.keys.len());
    for (i, key) in m.keys.iter().enumerate() {
        content.set_number(key, valid.then(|| numbers[i].as_str()));
    }
}

/// 指定した時点で相手の端子が無く読めなかったジャンパのうち、いまは両端の端子があるものを端子につなぐ。
fn resolve_texts(content: &mut StripContent, members: &[Member]) {
    if !content.jumpers.iter().any(|j| j.to.is_empty()) {
        return;
    }
    let keys = by_number(content, members);
    for j in content.jumpers.iter_mut().filter(|j| j.to.is_empty()) {
        let Some(text) = j.text.clone() else { continue };
        let Some((a, b)) = text.split_once('-').map(|(a, b)| (a.trim(), b.trim())) else { continue };
        if let Some((from, to)) = keys.get(a).zip(keys.get(b)).filter(|(from, to)| from != to) {
            let written = (text != format!("{a}-{b}")).then(|| text.clone());
            *j = StripJumper { from: from.clone(), to: to.clone(), text: written, ..Default::default() };
        }
    }
}

/// 描く極の範囲だけを変えたシンボルの端子を指す鍵を、新しい範囲の鍵に付け替える。
fn follow_ranges(content: &mut StripContent, members: &[Member], before: impl Fn(&EntityId) -> Option<Vec<String>>) {
    let mut moved: HashMap<String, String> = HashMap::new();
    for m in members.iter().filter(|m| !m.variant) {
        if let Some(old) = before(&m.id).filter(|old| old.len() == m.keys.len() && *old != m.keys) {
            moved.extend(old.into_iter().zip(m.keys.iter().cloned()).filter(|(a, b)| a != b));
        }
    }
    if !moved.is_empty() {
        content.map_keys(|key| moved.get(key).cloned());
    }
}

/// 同じ編集で入った`arrived`のシンボルどうしに渡るジャンパを、写し ([`TIES_ATTR`]) から足す
/// (端子台の全部のシンボルを複製・貼り付けしたとき)。
fn adopt_ties(content: &mut StripContent, project: &Project, members: &[Member], arrived: &[usize]) {
    let mut ends: BTreeMap<&str, usize> = BTreeMap::new();
    for &i in arrived {
        let spec = symbol(project, &members[i]).attrs.get(TIES_ATTR).map(String::as_str).unwrap_or_default();
        for (_, tie) in spec.split(';').filter_map(|item| item.split_once('=')) {
            *ends.entry(tie).or_default() += 1;
        }
    }
    for (tie, _) in ends.into_iter().filter(|(_, n)| *n == 2) {
        let mut parts = tie.rsplitn(3, ':');
        let (Some(to), Some(from)) = (parts.next(), parts.next()) else { continue };
        let j = StripJumper { from: from.into(), to: to.into(), ..Default::default() };
        let drawn = |key: &str| arrived.iter().any(|&i| members[i].keys.iter().any(|k| k == key));
        if drawn(from) && drawn(to) && !content.jumpers.iter().any(|o| same_ends(o, &j)) {
            content.jumpers.push(j);
        }
    }
}

/// 別の端子台`source`から移ってきたシンボルのジャンパに、写しに出ない内容 (種類、無効のままの指定) を引き継ぐ。
fn carry_jumpers(content: &mut StripContent, source: &StripContent, m: &Member) {
    let has = |k: &str| m.keys.iter().any(|x| x == k);
    for j in source.jumpers.iter().filter(|j| has(&j.from) && has(&j.to)) {
        match content.jumpers.iter_mut().find(|n| same_ends(n, j)) {
            Some(n) if !j.rejected => n.kind = j.kind,
            None if j.rejected => content.jumpers.push(j.clone()),
            _ => {}
        }
    }
}

/// 端子台の中で重複している端子番号。
fn repeated_numbers(content: &StripContent, members: &[Member]) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let keys = members.iter().filter(|m| !m.variant).flat_map(|m| &m.keys);
    keys.map(|k| content.number_of(k)).filter(|n| !seen.insert(*n)).map(str::to_string).collect()
}

/// 段を変えたシンボルの端子を指す鍵を、段記号の有無を合わせて付け替える。
fn relevel(content: &mut StripContent, members: &[Member]) {
    let all: BTreeSet<String> = members.iter().flat_map(|m| m.keys.iter().cloned()).collect();
    content.map_keys(|key| {
        if all.contains(key) {
            return None;
        }
        let (pole, level) = parse_terminal_no(key);
        let wanted = match level {
            Some('a') | None => [pole.to_string(), format!("{pole}a")],
            Some(_) => return None,
        };
        wanted.into_iter().find(|k| all.contains(k))
    });
}

/// 置いた向きで用紙の左 (縦向きなら上) にある、シンボルの側。
pub fn paper_side(s: &SymbolInstance) -> PinSide {
    let at = |x: f64| crate::netlist::transform_local(Point::new(x, 0.0), s);
    let (left, right) = (at(-2.5), at(2.5));
    let same = (left.x - right.x).abs() < crate::netlist::CONNECT_EPS;
    if if same { left.y <= right.y } else { left.x < right.x } {
        PinSide::Left
    } else {
        PinSide::Right
    }
}

fn settle_side(content: &mut StripContent, project: &Project, members: &[Member]) {
    if content.sides.internal.is_none() {
        if let Some(m) = members.iter().find(|m| !m.variant) {
            content.sides.internal = Some(paper_side(symbol(project, m)));
        }
    }
}

/// 写しで上書きされる、読めない端子番号の指定を持つシンボルを戻すコマンド。内容からは作り直せない。
fn overwritten(project: &Project, device: DeviceId, members: &[Member]) -> Vec<Command> {
    let Some(content) = project.devices.get(&device).and_then(|d| d.content.strip()) else { return Vec::new() };
    let lost = |(i, m): (usize, &Member)| {
        let s = symbol(project, m);
        let written = s.attrs.get(TERMINAL_NUMBERS_ATTR).filter(|v| unreadable_numbers(TERMINAL_NUMBERS_ATTR, v, m))?;
        let shown = view(content, device, members, i).remove(TERMINAL_NUMBERS_ATTR)?;
        let sheet_id = project.sheets[m.sheet].id;
        (*written != shown).then(|| Command::UpdateEntity { sheet_id, entity: Entity::Symbol(s.clone()) })
    };
    members.iter().enumerate().filter_map(lost).collect()
}

/// 機器の内容を、描くシンボルへ写す。変わったシンボルを返す。
fn project_views(project: &mut Project, device: DeviceId, members: &[Member]) -> Vec<(SheetId, Entity)> {
    let Some(content) = project.devices.get(&device).and_then(|d| d.content.strip()) else { return Vec::new() };
    let views: Vec<_> = (0..members.len()).map(|i| view(content, device, members, i)).collect();
    let mut changed = Vec::new();
    for (m, v) in members.iter().zip(views) {
        let sheet = &mut project.sheets[m.sheet];
        let sheet_id = sheet.id;
        let Some(Entity::Symbol(s)) = sheet.entities.get_mut(&m.id) else { continue };
        let before = s.attrs.clone();
        apply_view(&mut s.attrs, &v, m);
        if s.attrs != before {
            changed.push((sheet_id, Entity::Symbol(s.clone())));
        }
    }
    changed
}

/// `ops`が触った端子台の機器。
fn touched_devices(project: &Project, ops: &[PatchOp]) -> BTreeSet<DeviceId> {
    let strip = |e: &Entity| match e {
        Entity::Symbol(s) if is_terminal_block(&s.symbol_id) => s.device,
        _ => None,
    };
    let mut out = BTreeSet::new();
    for op in ops {
        match op {
            PatchOp::EntityUpserted { entity, .. } => out.extend(strip(entity)),
            PatchOp::SheetAdded { sheet, .. } => out.extend(sheet.entities.values().filter_map(strip)),
            PatchOp::DeviceUpserted { device } if !device.content.is_none() => {
                out.insert(device.id);
            }
            _ => {}
        }
    }
    out.retain(|d| project.devices.contains_key(d));
    out
}

/// 写しを内容に合わせ直す (元に戻す・やり直すのあと。内容は変えない)。
pub(crate) fn refresh(project: &mut Project, ops: &mut Vec<PatchOp>) {
    // シンボルが離れた端子台も、残ったシンボルの写し (渡るジャンパ、末尾の付属品) が変わる。離れた元は
    // `ops`から分からないので、端子台は全部見直す
    let devices: BTreeSet<DeviceId> =
        project.devices.values().filter(|d| !d.content.is_none()).map(|d| d.id).collect();
    if devices.is_empty() || ops.is_empty() {
        return;
    }
    let mut changed = Vec::new();
    for (device, members) in members_by_device(project, &devices) {
        changed.extend(project_views(project, device, &members));
    }
    crate::device_table::patch_entities(ops, changed);
}

/// 内容の変わった部分を元へ戻すコマンド。
fn restore_commands(id: DeviceId, old: &StripContent, new: &StripContent) -> Vec<Command> {
    let mut out = Vec::new();
    if old.terminals != new.terminals {
        out.push(Command::SetStripTerminals { id, terminals: old.terminals.clone() });
    }
    if old.jumpers != new.jumpers {
        out.push(Command::SetStripJumpers { id, jumpers: old.jumpers.clone() });
    }
    if old.accessories != new.accessories {
        out.push(Command::SetStripAccessories { id, accessories: old.accessories.clone() });
    }
    if old.sides != new.sides {
        out.push(Command::SetStripSides { id, sides: old.sides.clone() });
    }
    out
}

/// 編集のあとで ([`crate::device_table::reconcile`]の後)、編集で変わった属性を端子台の内容へ取り込み、
/// 写しを合わせる。内容の変更は`ops`へ足し、戻すコマンドを`inverse`の先頭へ入れる。
/// 端子台の中で重複する端子番号ができたら、その番号を返す (呼び出し側が編集を断る)。
pub(crate) fn settle(project: &mut Project, ops: &mut Vec<PatchOp>, inverse: &mut Vec<Command>) -> Option<String> {
    let mut touched: BTreeSet<EntityId> = ops
        .iter()
        .flat_map(|op| match op {
            PatchOp::EntityUpserted { entity: Entity::Symbol(s), .. } => vec![s.id],
            PatchOp::EntityRemoved { id, .. } => vec![*id],
            PatchOp::SheetAdded { sheet, .. } => sheet.entities.keys().copied().collect(),
            _ => Vec::new(),
        })
        .collect();
    let previous = crate::device_table::previous(project, inverse);
    if ops.iter().any(|op| matches!(op, PatchOp::SheetRemoved { .. })) {
        touched.extend(previous.keys().copied());
    }
    let strip_before = |id: &EntityId| {
        previous.get(id).and_then(|p| p.symbol.as_ref()).filter(|s| is_terminal_block(&s.symbol_id))
    };
    let mut devices = touched_devices(project, ops);
    devices.extend(touched.iter().filter_map(|id| strip_before(id).and_then(|s| s.device)));
    devices.retain(|d| project.devices.contains_key(d));
    if devices.is_empty() {
        return None;
    }
    // この編集で取り除いた機器 (別の端子台へまとめたもの) の内容
    let removed: HashMap<DeviceId, StripContent> = inverse
        .iter()
        .filter_map(|c| match c {
            Command::RestoreDevices { devices, .. } => Some(devices),
            _ => None,
        })
        .flatten()
        .filter_map(|d| Some((d.id, d.content.strip()?.clone())))
        .collect();
    let mut repeated = None;
    // この編集で作った機器は、機器を戻すコマンドが取り除く
    let made: BTreeSet<DeviceId> = inverse
        .iter()
        .filter_map(|c| match c {
            Command::RestoreDevices { remove, .. } => Some(remove.iter().copied()),
            _ => None,
        })
        .flatten()
        .collect();
    // 移る前の端子台の内容 (この編集で書き換える前)
    let mut sources: HashMap<DeviceId, StripContent> =
        devices.iter().filter_map(|d| Some((*d, project.devices[d].content.strip()?.clone()))).collect();
    sources.extend(removed);
    let mut by_device = members_by_device(project, &devices);
    let mut changed = Vec::new();
    for id in devices {
        let members = by_device.remove(&id).unwrap_or_default();
        let Some(device) = project.devices.get(&id) else { continue };
        let old = device.content.strip().cloned();
        if old.is_none() && members.is_empty() {
            continue;
        }
        let mut content = old.clone().unwrap_or_default();
        follow_ranges(&mut content, &members, |e| {
            let before = strip_before(e).filter(|s| s.device == Some(id))?;
            Some(symbol_keys(before, &resolve_symbol(&before.symbol_id)?))
        });
        let known = repeated_numbers(&content, &members);

        // この端子台から離れた (削除か、別の端子台へ移った) シンボルの分を捨てる
        let left: BTreeSet<String> = touched
            .iter()
            .filter_map(|e| strip_before(e).filter(|s| s.device == Some(id)))
            .filter(|s| !members.iter().any(|m| m.id == s.id))
            .filter_map(|s| resolve_symbol(&s.symbol_id).map(|def| symbol_keys(s, &def)))
            .flatten()
            .filter(|k| !members.iter().any(|m| m.keys.contains(k)))
            .collect();
        if !left.is_empty() {
            content.terminals.retain(|t| !left.contains(&t.key));
            content.jumpers.retain(|j| !(left.contains(&j.from) && (j.to.is_empty() || left.contains(&j.to))));
            content.accessories.retain(|a| !a.before.as_ref().is_some_and(|k| left.contains(k)));
            content.sides.swapped.retain(|k| !left.contains(k));
        }
        relevel(&mut content, &members);

        // 属性を取り込むシンボル: (並びの位置, 変わった属性)
        let writes: Vec<(usize, Vec<&str>)> = members
            .iter()
            .enumerate()
            .filter(|(_, m)| !m.variant && touched.contains(&m.id))
            .map(|(i, m)| {
                let s = symbol(project, m);
                let baseline: BTreeMap<String, String> = match previous.get(&m.id) {
                    // 追加した、またはほかの端子台から移ったシンボルは、持っている属性だけ
                    Some(p) if p.symbol.as_ref().is_none_or(|b| b.device != Some(id)) => BTreeMap::new(),
                    Some(p) => p.symbol.as_ref().expect("上で確かめた").attrs.clone(),
                    None => view(&content, id, &members, i).into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
                };
                let changed = VIEW_ATTRS.into_iter().filter(|k| s.attrs.get(*k) != baseline.get(*k)).collect();
                (i, changed)
            })
            .filter(|(_, c): &(usize, Vec<&str>)| !c.is_empty())
            .collect();
        for (i, keys) in &writes {
            if keys.contains(&TERMINAL_NUMBERS_ATTR) {
                absorb_numbers(&mut content, symbol(project, &members[*i]), &members[*i]);
            }
        }
        for (i, keys) in &writes {
            absorb(&mut content, symbol(project, &members[*i]), &members, *i, keys);
        }
        let arrived: Vec<usize> = (0..members.len())
            .filter(|&i| !members[i].variant)
            .filter(|&i| {
                previous.get(&members[i].id).is_some_and(|p| p.symbol.as_ref().is_none_or(|b| b.device != Some(id)))
            })
            .collect();
        adopt_ties(&mut content, project, &members, &arrived);
        for &i in &arrived {
            let from = strip_before(&members[i].id).and_then(|s| s.device);
            if let Some(source) = from.and_then(|d| sources.get(&d)) {
                carry_jumpers(&mut content, source, &members[i]);
            }
        }
        resolve_texts(&mut content, &members);
        settle_side(&mut content, project, &members);
        if let Some(n) = repeated_numbers(&content, &members).difference(&known).next() {
            repeated.get_or_insert_with(|| n.clone());
        }

        let device = project.devices.get_mut(&id).expect("直前に確認した");
        if old.as_ref() != Some(&content) {
            device.content = DeviceContent::TerminalStrip(content.clone());
            ops.push(PatchOp::DeviceUpserted { device: device.clone() });
            if !made.contains(&id) {
                // 最後にした変更なので最初に戻す
                inverse.splice(0..0, restore_commands(id, &old.unwrap_or_default(), &content));
            }
        }
        inverse.splice(0..0, overwritten(project, id, &members));
        changed.extend(project_views(project, id, &members));
    }
    crate::device_table::patch_entities(ops, changed);
    repeated
}

/// まとめた編集の途中で、シンボルの属性だけを変えた分を端子台の内容へ取り込む。
fn absorb_pending(project: &Project, id: DeviceId, content: &mut StripContent, members: &[Member]) {
    relevel(content, members);
    let writes: Vec<(usize, Vec<&str>)> = members
        .iter()
        .enumerate()
        .filter(|(_, m)| !m.variant)
        .map(|(i, m)| {
            let (s, now) = (symbol(project, m), view(content, id, members, i));
            let changed = VIEW_ATTRS
                .into_iter()
                .filter(|k| s.attrs.get(*k) != now.get(k))
                .filter(|k| s.attrs.get(*k).is_none_or(|v| !unreadable_numbers(k, v, m)))
                .collect();
            (i, changed)
        })
        .collect();
    for (i, keys) in &writes {
        if keys.contains(&TERMINAL_NUMBERS_ATTR) {
            absorb_numbers(content, symbol(project, &members[*i]), &members[*i]);
        }
    }
    for (i, keys) in &writes {
        absorb(content, symbol(project, &members[*i]), members, *i, keys);
    }
}

/// 保存した図面には無いシンボルの写しを、機器の内容から補う。参照記号をアプリの外で書き換えた
/// シンボルも、これで元の端子番号などを持って別の端子台へ移る。
pub(crate) fn fill_views(project: &mut Project) {
    let devices: BTreeSet<DeviceId> = project.devices.values().filter(|d| !d.content.is_none()).map(|d| d.id).collect();
    for (id, members) in members_by_device(project, &devices) {
        let Some(content) = project.devices[&id].content.strip().cloned() else { continue };
        for (i, m) in members.iter().enumerate() {
            let v = view(&content, id, &members, i);
            let Some(Entity::Symbol(s)) = project.sheets[m.sheet].entities.get_mut(&m.id) else { continue };
            for (key, value) in v {
                s.attrs.entry(key.to_string()).or_insert(value);
            }
        }
    }
}

/// 読み込んだ図面の属性を内容へ取り込み、写しを合わせる (何度行っても同じ結果)。属性の無いシンボルは
/// 内容を変えない。`legacy`は前の版の変換で、隣り合わない端子のジャンパを無効のままにする。
/// 取り込んだ無効な指定の (参照記号, 指定) を返す。
pub(crate) fn adopt(project: &mut Project, legacy: bool) -> Vec<(String, String)> {
    let devices: BTreeSet<DeviceId> = project
        .devices
        .values()
        .filter(|d| d.kind == crate::device::DeviceKind::TerminalStrip || !d.content.is_none())
        .map(|d| d.id)
        .collect();
    let mut rejected = Vec::new();
    for (id, members) in members_by_device(project, &devices) {
        let mut content = project.devices.get(&id).and_then(|d| d.content.strip()).cloned().unwrap_or_default();
        // 機器に入っていない属性を持つシンボル (前の版のファイル、アプリの外で書いたもの)
        let writes: Vec<(usize, Vec<&str>)> = members
            .iter()
            .enumerate()
            .filter(|(_, m)| !m.variant || members.iter().all(|x| x.variant))
            .map(|(i, m)| {
                let s = symbol(project, m);
                let now = view(&content, id, &members, i);
                let changed =
                    VIEW_ATTRS.into_iter().filter(|k| s.attrs.get(*k).is_some_and(|v| now.get(*k) != Some(v))).collect();
                (i, changed)
            })
            .filter(|(_, c): &(usize, Vec<&str>)| !c.is_empty())
            .collect();
        for (i, keys) in &writes {
            if keys.contains(&TERMINAL_NUMBERS_ATTR) {
                absorb_numbers(&mut content, symbol(project, &members[*i]), &members[*i]);
            }
        }
        for (i, keys) in &writes {
            absorb(&mut content, symbol(project, &members[*i]), &members, *i, keys);
        }
        settle_side(&mut content, project, &members);
        if legacy {
            let raw_of: HashMap<&str, (usize, String)> = members
                .iter()
                .enumerate()
                .flat_map(|(i, m)| {
                    m.keys.iter().zip(terminal_numbers_of(&m.def)).map(move |(k, raw)| (k.as_str(), (i, raw)))
                })
                .collect();
            let tag = project.devices.get(&id).map(|d| d.tag.product.clone()).unwrap_or_default();
            let numbers = content.clone();
            for j in content.jumpers.iter_mut().filter(|j| !j.to.is_empty()) {
                let adjacent = match (raw_of.get(j.from.as_str()), raw_of.get(j.to.as_str())) {
                    (Some((a, x)), Some((b, y))) => a == b && crate::terminal_chart::terminals_are_adjacent(x, y),
                    _ => true,
                };
                let ends = [numbers.number_of(&j.from), numbers.number_of(&j.to)];
                let multilevel = raw_of.get(j.from.as_str()).is_some_and(|(_, raw)| parse_terminal_no(raw).1.is_some());
                if !adjacent || multilevel && digits_only(ends) {
                    j.rejected = true;
                    rejected.push((tag.clone(), ends.join("-")));
                }
            }
        }
        if let Some(device) = project.devices.get_mut(&id) {
            device.content = DeviceContent::TerminalStrip(content);
        }
        project_views(project, id, &members);
    }
    if legacy {
        rejected.extend(disable_unowned(project));
    }
    rejected
}

/// 段記号の無い番号どうしか。前の版は、多段端子台のこの指定を無効にしていた。
fn digits_only(ends: [&str; 2]) -> bool {
    ends.iter().all(|n| n.bytes().all(|c| c.is_ascii_digit()))
}

/// 端子台の機器を持たないシンボル (参照記号が無い) の、前の版で無効だったジャンパを読めない指定
/// (`"1-3?"`) にする。前の版と同じく接続せず、端子台チェックが指摘する。
fn disable_unowned(project: &mut Project) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for sheet in &mut project.sheets {
        for e in sheet.entities.values_mut() {
            let Entity::Symbol(s) = e else { continue };
            if s.device.is_some() || !is_terminal_block(&s.symbol_id) {
                continue;
            }
            let (Some(spec), Some(def)) = (s.attrs.get(JUMPERS_ATTR), resolve_symbol(&s.symbol_id)) else { continue };
            let (raw, shown) = (terminal_numbers_of(&def), terminal_numbers_of_instance(&def, &s.attrs));
            let at = |n: &str| shown.iter().position(|x| x == n.trim());
            let mut found = Vec::new();
            let items: Vec<String> = spec
                .split(',')
                .map(|item| match item.split_once('-').and_then(|(a, b)| at(a).zip(at(b))) {
                    Some((a, b))
                        if a != b
                            && (!crate::terminal_chart::terminals_are_adjacent(&raw[a], &raw[b])
                                || parse_terminal_no(&raw[a]).1.is_some() && digits_only([&shown[a], &shown[b]])) =>
                    {
                        found.push(item.trim().to_string());
                        format!("{}?", item.trim())
                    }
                    _ => item.to_string(),
                })
                .collect();
            if !found.is_empty() {
                s.attrs.insert(JUMPERS_ATTR.to_string(), items.join(","));
                out.extend(found.into_iter().map(|j| (UNNAMED_STRIP.to_string(), j)));
            }
        }
    }
    out
}

/// 版を上げるときの変換 ([`crate::io::MIGRATION_STEPS`])。
pub(crate) fn migrate(project: &mut Project, notes: &mut Vec<crate::conversion::Note>) -> crate::Result<()> {
    let rejected = adopt(project, true);
    if project.devices.values().any(|d| d.content.strip().is_some()) {
        notes.push(crate::conversion::Note::changed(
            crate::lang::Text::new(
                "端子台の端子番号、ジャンパ、付属品、内部側と外部側の向きを、端子台のデバイスに保存しました。\
                 シンボルを回転または反転しても、内部側と外部側は入れ替わりません",
                "Terminal numbers, jumpers, accessories and the internal/external orientation are now stored in the terminal block device. \
                 Rotating or mirroring the symbol does not swap the internal and external sides",
            ),
        ));
    }
    if !rejected.is_empty() {
        let list: Vec<crate::lang::Text> = rejected
            .iter()
            .take(20)
            .map(|(tag, j)| {
                let tag_en = if tag == UNNAMED_STRIP { "a terminal block with no reference" } else { tag };
                crate::lang::Text::new(format!("{tag}の{j}"), format!("{j} of {tag_en}"))
            })
            .collect();
        let list = crate::lang::Text::join(&list, ", ", ", ");
        notes.push(crate::conversion::Note::check(crate::lang::Text::new(
            format!("前の版で無効だったジャンパがあります: {list}。これまでと同じく接続していません。端子台エディタで確認してください"),
            format!(
                "Some jumpers were invalid in the previous version: {}. As before, they are not connected. Check them in the terminal strip editor",
                list.get(crate::lang::Lang::En)
            ),
        )));
    }
    Ok(())
}

/// ファイルに書く図面: シンボルの写しの属性を除く (内容は機器が持つ)。
pub(crate) fn for_file(project: &Project) -> Cow<'_, Project> {
    let devices: BTreeSet<DeviceId> =
        project.devices.values().filter(|d| !d.content.is_none()).map(|d| d.id).collect();
    if devices.is_empty() {
        return Cow::Borrowed(project);
    }
    let by_device = members_by_device(project, &devices);
    let mut out = project.clone();
    for (id, members) in by_device {
        let Some(content) = project.devices.get(&id).and_then(|d| d.content.strip()) else { continue };
        for (i, m) in members.iter().enumerate() {
            let v = view(content, id, &members, i);
            let Some(Entity::Symbol(s)) = out.sheets[m.sheet].entities.get_mut(&m.id) else { continue };
            for (key, value) in v {
                if s.attrs.get(key) == Some(&value) {
                    s.attrs.remove(key);
                }
            }
        }
    }
    Cow::Owned(out)
}

/// シンボルの写しのうち、ほかのシンボルへ渡るジャンパ (ピン番号, 渡りの名前)。
pub(crate) fn ties_of(s: &SymbolInstance) -> impl Iterator<Item = (&str, &str)> {
    // 複製したシンボルに残る、ほかの機器の名前は使わない
    let own = s.device.map(|d| d.to_string());
    s.attrs
        .get(TIES_ATTR)
        .into_iter()
        .flat_map(|v| v.split(';'))
        .filter_map(|item| item.split_once('='))
        .filter(move |(_, tie)| own.as_deref().is_some_and(|d| tie.starts_with(d)))
}

/// [`Command::SetStripTerminals`]などの実装。`edit`で内容を変える。
pub(crate) fn set(
    project: &mut Project,
    id: DeviceId,
    restoring: bool,
    edit: impl FnOnce(&mut StripContent),
) -> crate::Result<(Vec<PatchOp>, Vec<Command>)> {
    let invalid = |m: String| crate::CoreError::InvalidCommand(m);
    let device: Option<&mut Device> = project.devices.get_mut(&id);
    let Some(device) = device else {
        return if restoring {
            Ok((Vec::new(), Vec::new()))
        } else {
            Err(invalid(format!("デバイスがありません: {id}")))
        };
    };
    if device.kind != crate::device::DeviceKind::TerminalStrip {
        return Err(invalid(format!("端子台ではありません: {}", device.tag.product)));
    }
    let old = device.content.strip().cloned().unwrap_or_default();
    let mut new = old.clone();
    let members = if restoring { Vec::new() } else { members(project, id) };
    absorb_pending(project, id, &mut new, &members);
    let base = new.clone();
    edit(&mut new);
    if !restoring {
        check(&new, &base, &members).map_err(invalid)?;
    }
    if new == old {
        return Ok((Vec::new(), Vec::new()));
    }
    let mut inverse = restore_commands(id, &old, &new);
    let device = project.devices.get_mut(&id).expect("直前に確認した");
    device.content = DeviceContent::TerminalStrip(new);
    let mut ops = vec![PatchOp::DeviceUpserted { device: device.clone() }];
    // 同じ編集の続きのコマンドが、いまの番号とジャンパを読めるようにする
    inverse.splice(0..0, overwritten(project, id, &members));
    let views = project_views(project, id, &members);
    ops.extend(views.into_iter().map(|(sheet_id, entity)| PatchOp::EntityUpserted { sheet_id, entity }));
    Ok((ops, inverse))
}

fn check(new: &StripContent, old: &StripContent, members: &[Member]) -> std::result::Result<(), String> {
    if new.terminals != old.terminals {
        let drawn = |key: &str| members.is_empty() || members.iter().any(|m| m.keys.iter().any(|k| k == key));
        if let Some(t) = new.terminals.iter().find(|t| !drawn(&t.key) && !old.terminals.contains(t)) {
            return Err(format!("端子台に無い端子です: {}", t.key));
        }
        if let Some(n) = repeated_numbers(new, members).difference(&repeated_numbers(old, members)).next() {
            return Err(format!("端子番号が重複しています: {n}"));
        }
        let mut keys = BTreeSet::new();
        let mut numbers = BTreeSet::new();
        for t in &new.terminals {
            let n = t.number.trim();
            if t.key.trim().is_empty() || n.is_empty() || n.contains(',') || n != t.number {
                return Err("端子番号は空欄や「,」を含まない値で指定してください".into());
            }
            if !keys.insert(t.key.as_str()) || !numbers.insert(n) {
                return Err("端子番号が重複しています".into());
            }
        }
    }
    let new_jumper = |j: &&StripJumper| !old.jumpers.contains(j);
    if new.jumpers.iter().filter(new_jumper).any(|j| !j.to.is_empty() && (j.from.is_empty() || j.from == j.to)) {
        return Err("ジャンパは異なる2つの端子を指定してください".into());
    }
    Ok(())
}

/// 端子台の内容が指す、最も大きい極の番号 (内容が無ければ0)。
pub(crate) fn top_pole(project: &Project, device: Option<DeviceId>) -> u32 {
    let Some(content) = device.and_then(|d| project.devices.get(&d)).and_then(|d| d.content.strip()) else { return 0 };
    let jumpers = content.jumpers.iter().flat_map(|j| [&j.from, &j.to]);
    let keys = jumpers
        .chain(content.terminals.iter().map(|t| &t.key))
        .chain(content.accessories.iter().filter_map(|a| a.before.as_ref()))
        .chain(&content.sides.swapped);
    // 数字の無い鍵 (手で書いた指定) は極の番号ではない
    keys.map(|k| parse_terminal_no(k).0).filter(|p| *p < u32::MAX / 2).max().unwrap_or(0)
}

/// 端子台全体を対象にする操作の相手: このシンボルと同じ端子台を描く実シートのシンボル (端子の順)。
/// 1個で描く端子台、比較用の複製シート、参照記号の無い端子台は、このシンボルだけ。
pub(crate) fn group(project: &Project, sheet_id: SheetId, entity_id: EntityId) -> Vec<(SheetId, EntityId, Vec<String>)> {
    let Some(sheet) = project.sheet(sheet_id) else { return Vec::new() };
    let Some(Entity::Symbol(s)) = sheet.entities.get(&entity_id) else { return Vec::new() };
    if let Some(device) = s.device.filter(|_| !sheet.is_variant()) {
        let list: Vec<_> = members(project, device)
            .into_iter()
            .filter(|m| !m.variant)
            .map(|m| (project.sheets[m.sheet].id, m.id, m.keys))
            .collect();
        if list.len() > 1 {
            return list;
        }
    }
    let keys = resolve_symbol(&s.symbol_id).map(|def| symbol_keys(s, &def)).unwrap_or_default();
    vec![(sheet_id, entity_id, keys)]
}
