//! 画面47 (design/opendesign/screens/47-tutorial-symbols.html) の承認値と、同梱シンボルを照合する。

use madake_base::symbol::{builtin_symbols, PinDir, Primitive, SimRole, SymbolDef, SLOT_TAG};

/// 承認した画面の値 (図形、接続点、分類、接頭文字、参照記号の位置)。
const APPROVED: &str = include_str!("screen47_symbols.txt");

fn n(v: f64) -> String {
    // -0 と 0 は同じ
    format!("{:.3}", v + 0.0).trim_end_matches('0').trim_end_matches('.').to_string()
}

/// 承認値の1件を、比べられる形にそろえる。
fn normalized(block: &str) -> Vec<String> {
    block
        .lines()
        .map(|line| {
            let mut out = String::new();
            for part in line.split_inclusive([' ', '(', ')', ',', '→', '°']) {
                let end = part.trim_end_matches([' ', '(', ')', ',', '→', '°']);
                let number = end.strip_prefix(['r', 'h']).unwrap_or(end);
                match number.parse::<f64>() {
                    Ok(v) if !line.starts_with("== ") && !end.is_empty() => {
                        out.push_str(&end[..end.len() - number.len()]);
                        out.push_str(&n(v));
                        out.push_str(&part[end.len()..]);
                    }
                    _ => out.push_str(part),
                }
            }
            out.replace('°', "")
        })
        .collect()
}

fn describe(def: &SymbolDef) -> String {
    let at = |x: f64, y: f64| format!("({}, {})", n(x), n(y));
    let tag = def.text_slots.iter().find(|s| s.key == SLOT_TAG).expect("参照記号の位置");
    let mut out = format!("== {} {} {}\nref {}, {}\n", def.id, def.category, def.ref_prefix, n(tag.at.x), n(tag.at.y));
    for pin in &def.pins {
        let dir = match pin.dir {
            PinDir::Left => "Left",
            PinDir::Right => "Right",
            PinDir::Up => "Up",
            PinDir::Down => "Down",
        };
        let name = if pin.name.is_empty() { "-" } else { &pin.name };
        out += &format!("pin {} {name} {}, {} {dir}\n", pin.number, n(pin.at.x), n(pin.at.y));
    }
    if let Some(sim) = &def.sim {
        assert_eq!(sim.role, SimRole::Conductor, "{}", def.id);
        out += &format!("sim conductor [\"{}\"]\n", sim.pins.join("\", \""));
    }
    for p in &def.primitives {
        out += &match p {
            Primitive::Line { pts } => format!("line {}", pts.iter().map(|p| at(p.x, p.y)).collect::<Vec<_>>().join(" ")),
            Primitive::Circle { center, r, .. } => format!("circle {} r{}", at(center.x, center.y), n(*r)),
            Primitive::Arc { center, r, start_deg, end_deg } => {
                format!("arc {} r{} {}→{}", at(center.x, center.y), n(*r), n(*start_deg), n(*end_deg))
            }
            Primitive::Rect { p1, p2, filled } => {
                format!("rect {} {}{}", at(p1.x, p1.y), at(p2.x, p2.y), if *filled { " 塗り" } else { "" })
            }
            Primitive::Text { at: t, text, height, .. } => format!("text {} 「{text}」 h{}", at(t.x, t.y), n(*height)),
        };
        out.push('\n');
    }
    out
}

/// Each of the 15 symbols added for screen 47 matches the approved values: category, reference prefix, position of the reference designator, pins, roles in calculation and every drawn shape.
/// 画面47で追加した15個の記号が、承認した値と一致する (分類、接頭文字、参照記号の位置、接続点、計算の役割、図形)。
#[test]
fn the_fifteen_symbols_match_the_approved_screen() {
    let symbols = builtin_symbols();
    let blocks: Vec<&str> = APPROVED.split("== ").filter(|b| !b.is_empty()).collect();
    assert_eq!(blocks.len(), 15);
    for block in blocks {
        let id = block.split(' ').next().unwrap();
        let def = symbols.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("{id} がありません"));
        assert_eq!(normalized(&describe(def)), normalized(&format!("== {block}")), "{id}");
    }
}

/// Every pin of the 15 symbols lies on the 2.5 mm grid.
/// 15個の記号の接続点は、すべて2.5mmグリッドに乗る。
#[test]
fn the_pins_of_the_fifteen_symbols_are_on_the_grid() {
    let symbols = builtin_symbols();
    for block in APPROVED.split("== ").filter(|b| !b.is_empty()) {
        let id = block.split(' ').next().unwrap();
        for pin in &symbols.iter().find(|s| s.id == id).expect(id).pins {
            assert!(pin.number.chars().all(|c| c.is_ascii_alphanumeric()), "{id}: {:?}", pin.number);
            for v in [pin.at.x, pin.at.y] {
                assert!((v / 2.5 - (v / 2.5).round()).abs() < 1e-9, "{id} {}: {v}", pin.number);
            }
        }
    }
}
