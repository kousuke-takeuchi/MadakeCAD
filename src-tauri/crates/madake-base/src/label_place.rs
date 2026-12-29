//! 参照記号・型番・機能ラベル、線番、配線注記を、配線と重ならない場所へ置く規則。
//!
//! これまでの置き場所が空いていれば、そこから動かさない。塞がっている文字だけを、決まった順の候補のうち
//! 最初に空いている場所へ移す。どの候補も塞がっていれば、これまでの置き場所のまま描く (文字は省かない)。
//! 利用者が置いた位置 (`caption_layout`)、外形の中へ書く設定、シンボル定義の`FUNCTION`スロットは動かさない。
//!
//! - シンボルの文字: 配線が横切るときだけ、まとまりごと左、右の順に移し、どちらも塞がっていれば下へ移す
//!   (縦の線では名称を左に書く JIS C 1082-1 4.7.2 の順)。
//! - 線番と配線注記: 同じ線分の別の点、ほかの線分、反対側、配線に沿って90度回した向き (用紙の右から読む) の順。
//! - ケーブル・ハーネスの囲み・図形・図枠の線は、よけられる場所があるときだけよける。
//!
//! 画面 (`src/canvas/labelPlacement.ts`)、SVG・PDF、DXF、KiCadが同じ規則を使う。
//! 共通の見本は `tests/fixtures/label_place_cases.json`。

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

use crate::geometry::{transform_local, Point};
use crate::model::{Entity, EntityId, Project, ShapeKind, Sheet, SheetId, SymbolInstance, TextAnchor};
use crate::svg::{LABEL_FONT, REF_LABEL_DY, VALUE_LABEL_DY, WIRE_NO_FONT, WIRE_NO_GAP};
use crate::symbol::{SymbolDef, SLOT_FUNCTION};
use crate::tidy::Rect;
use crate::wire_note::{WIRE_NOTE_FONT, WIRE_NOTE_GAP};

/// 重なり判定の許容誤差 (mm)。
const EPS: f64 = 0.01;
/// 文字の見える高さ ÷ 文字高。塞がっているかの判定に使う (上の余白だけに線がかかるのは重なりに数えない)。
const INK_RATIO: f64 = 0.75;
/// 文字の見える下端 ÷ 文字高。ベースラインの上を通る線は、qやgの下ひげと漢字の下端にかかる。
const INK_DESCENT: f64 = 0.1;
/// 文字の左右の端に足す幅 ÷ 文字高。端の字が線の真上にあるときも、塞がっているとみなす。
const INK_SIDE: f64 = 0.05;
/// 移した文字と、ほかのものとの最小の間隔 (mm)。
const CLEARANCE: f64 = 0.25;
/// ベースラインより下へ出る分 ÷ 文字高 (移した文字の間隔に含める)。
const DESCENT_RATIO: f64 = 0.2;
/// シンボルの外形と、横へ移した文字の間隔 (mm)。
const SIDE_GAP: f64 = 1.0;
/// 横へ移したシンボルの文字の行送り (mm)。参照記号と型番の間隔と同じ。
pub const LINE_PITCH: f64 = REF_LABEL_DY - VALUE_LABEL_DY;
/// 横へ移すとき、外形から離していく量 (mm)。
const SIDE_STEPS: [f64; 3] = [0.0, 2.5, 5.0];
/// 線分に沿ってずらす間隔 (mm)。
const SLIDE_STEP: f64 = 2.5;
/// 線分に沿ってずらす回数の上限 (片側)。
const SLIDE_MAX: usize = 24;
/// 候補にする線分の数の上限 (長い順)。
const SEGMENT_MAX: usize = 8;
/// 配線に沿って回した文字・反対側の横書きの文字と配線の間隔 (mm、注記文字高が既定のとき)。
/// 分岐点の丸 (半径0.6mm) の上にも書ける間隔にする。
const NEAR_GAP: f64 = 0.65;
/// 索引の升目の大きさ (mm、尺度1:1のとき)。
const CELL: f64 = 10.0;

/// 1行の文字の置き場所。`turned`なら基準点を中心に270度 (時計回り) 回し、用紙の右から読む向きに描く。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextPlace {
    pub at: Point,
    pub anchor: TextAnchor,
    pub turned: bool,
}

/// 動かしたシンボルの文字のまとまり。`None`の行は、このまとまりに入らない (描かないか、元の置き場所)。
#[derive(Debug, Clone, PartialEq)]
pub struct MovedCaption {
    pub anchor: TextAnchor,
    pub reference: Option<Point>,
    pub value: Option<Point>,
    pub function: Option<Point>,
    /// 参照記号の外側に書くデバイス単位クロスリファレンスの左端。
    pub device_xref: Option<Point>,
    pub rect: Rect,
}

impl MovedCaption {
    /// まとまりの最後の行の`n`行下のベースライン (DXFの説明・定格の欄)。
    pub fn line_below(&self, n: usize) -> Point {
        let last = [self.reference, self.value, self.function].into_iter().flatten().last();
        let last = last.unwrap_or(self.rect.min);
        Point::new(last.x, last.y + LINE_PITCH * n as f64)
    }
}

/// 線番か配線注記1件の置き場所。
#[derive(Debug, Clone, PartialEq)]
pub struct WireText {
    /// 配線注記の元の配線 (線番では`None`)。
    pub wire_id: Option<EntityId>,
    pub text: String,
    /// これまでの置き場所を決める代表線分。
    pub segment: (Point, Point),
    pub place: TextPlace,
    /// 文字の脇の、配線の上の点 (KiCadの線番はここへ付ける)。
    pub on: Point,
    /// `on`のある線分。
    pub on_segment: (Point, Point),
    pub moved: bool,
    pub rect: Rect,
}

/// シート1枚の文字の置き場所。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LabelPlaces {
    /// 動かしたシンボルの文字だけ (無いシンボルはこれまでの置き場所)。
    pub captions: BTreeMap<EntityId, MovedCaption>,
    /// 線番 ([`crate::svg::number_segments`]と同じ並び)。
    pub numbers: Vec<WireText>,
    /// 配線注記 (配線のid順)。
    pub notes: Vec<WireText>,
}

/// シート単体では分からない、図面に描かれるもの。
#[derive(Debug, Clone, Default)]
pub struct Drawn {
    /// 実機ブロック表示のコイル → 描かれる外形。このシンボルの文字は動かさない。
    pub blocks: BTreeMap<EntityId, Rect>,
    /// 接点マップを付けるコイル → 表の (幅, 高さ)。
    pub maps: BTreeMap<EntityId, (f64, f64)>,
    /// シンボル → 参照記号の脇のデバイス単位クロスリファレンス。
    pub device_xrefs: BTreeMap<EntityId, String>,
    /// ネットラベル → 脇のクロスリファレンス。
    pub label_xrefs: BTreeMap<EntityId, String>,
    /// 注記の層の倍率を、シートの設定の代わりにこの値にする (DXFの線番は常に既定の大きさ)。
    pub annotation_scale: Option<f64>,
    /// 文字を重ねない範囲: 表題欄、改訂欄、電線品番の凡例、端子台のジャンパの行き先の文字。
    pub boxes: Vec<Rect>,
    /// 図枠の線と、端子台のジャンパの線。
    pub lines: Vec<(Point, Point)>,
}

impl Drawn {
    /// プロジェクトの中のシートに描かれるもの。
    pub fn of_project(project: &Project, sheet_id: SheetId) -> Drawn {
        let drawn = Drawn::new(
            project.sheet(sheet_id),
            &crate::relay_xref::sheet_contact_maps(project, sheet_id),
            &crate::relay_xref::sheet_device_blocks(project, sheet_id),
            crate::xref::sheet_device_xrefs(project, sheet_id),
            crate::xref::sheet_xrefs(project, sheet_id),
        );
        let Some(sheet) = project.sheet(sheet_id) else { return drawn };
        let frame = crate::frame_template::for_sheet(project, sheet);
        drawn.on_page(sheet, &frame, &project.wire_parts, &crate::strip_drawing::jumper_marks(project, sheet_id))
    }

    /// 座標を用紙上の位置に直す ([`Sheet::to_paper`])。用紙の座標へ直したシートの文字を置くとき (KiCad) に使う。
    pub fn to_paper(mut self, sheet: &Sheet) -> Drawn {
        self.boxes.iter_mut().for_each(|r| *r = Rect::from_corners(sheet.to_paper(r.min), sheet.to_paper(r.max)));
        self.lines.iter_mut().for_each(|(a, b)| (*a, *b) = (sheet.to_paper(*a), sheet.to_paper(*b)));
        self
    }

    /// 図枠と、シートの上に置かれる表・端子台のジャンパを加える。
    pub(crate) fn on_page(
        mut self,
        sheet: &Sheet,
        frame: &crate::frame_template::FrameTemplate,
        wire_parts: &[crate::model::WirePart],
        marks: &[crate::strip_drawing::JumperMark],
    ) -> Drawn {
        use crate::strip_drawing::{JumperMark, JUMPER_TEXT_HEIGHT};
        // 図枠は用紙の寸法なので、図の座標 (盤レイアウトの尺度) に直す
        let k = sheet.scale_factor();
        let (pw, ph) = sheet.paper_mm();
        let corners = |x0: f64, y0: f64, x1: f64, y1: f64| Rect::from_corners(Point::new(x0 * k, y0 * k), Point::new(x1 * k, y1 * k));
        let (x0, y0, x1, y1) = frame.frame_rect(pw, ph);
        self.lines.extend(outline(&corners(x0, y0, x1, y1)));
        let (tx, ty) = frame.title_block_origin(pw, ph);
        let top = ty - crate::svg::revision_block_height(sheet, frame);
        self.boxes.push(corners(tx, top, tx + frame.title_block.w, ty + frame.title_block.h));
        self.boxes.extend(crate::wire_legend::legends(sheet).map(|l| {
            let (min, max) = crate::wire_legend::legend_rect_with(sheet, wire_parts, l);
            Rect::from_corners(min, max)
        }));
        for mark in marks {
            match mark {
                JumperMark::Line { from, to, .. } => self.lines.push((*from, *to)),
                JumperMark::Text { at, text, end, vertical } => {
                    let place = TextPlace { at: *at, anchor: if *end { TextAnchor::End } else { TextAnchor::Start }, turned: *vertical };
                    self.boxes.push(ink_rect(&place, text, JUMPER_TEXT_HEIGHT));
                }
                JumperMark::Dot { .. } => {}
            }
        }
        self
    }

    pub(crate) fn new(
        sheet: Option<&Sheet>,
        maps: &BTreeMap<EntityId, Vec<crate::relay_xref::ContactMapRow>>,
        blocks: &BTreeMap<EntityId, crate::relay_xref::DeviceBlock>,
        device_xrefs: BTreeMap<EntityId, String>,
        label_xrefs: BTreeMap<EntityId, String>,
    ) -> Drawn {
        let instance = |id: &EntityId| match sheet?.entities.get(id) {
            Some(Entity::Symbol(s)) => Some(s),
            _ => None,
        };
        Drawn {
            blocks: blocks
                .iter()
                .filter_map(|(id, b)| {
                    let (min, max) = crate::relay_xref::device_block_bounds(instance(id)?, b);
                    Some((*id, Rect::from_corners(min, max)))
                })
                .collect(),
            maps: maps
                .iter()
                .filter(|(_, rows)| !rows.is_empty())
                .map(|(id, rows)| {
                    let l = crate::relay_xref::contact_map_layout(rows, 0.0, 0.0);
                    (*id, (l.width(), l.height()))
                })
                .collect(),
            device_xrefs,
            label_xrefs,
            ..Drawn::default()
        }
    }
}

/// 線番か配線注記1件の、置き場所を決める前の姿。
struct WireTextInput {
    wire_id: Option<EntityId>,
    text: String,
    /// 先頭が代表線分。
    segments: Vec<(Point, Point)>,
}

/// 線番と配線注記の違い (文字高・配線からの距離・どちら側に置くか)。
#[derive(Clone, Copy)]
struct Style {
    font: f64,
    gap: f64,
    near: f64,
    /// 横線の上・縦線の左に置くか (線番)。偽なら下・右 (配線注記)。
    before: bool,
}

#[derive(Clone, Copy)]
enum Shape {
    Line(Point, Point),
    Box(Rect),
}

/// 図面に描かれるものの索引。升目ごとに持ち、近くのものだけを調べる。
struct Index {
    cell: f64,
    cells: HashMap<(i32, i32), Vec<u32>>,
    /// (形, 移す先でだけ避けるか, 取り除いたか)
    items: Vec<(Shape, bool, bool)>,
}

impl Index {
    fn new(cell: f64) -> Self {
        Index { cell, cells: HashMap::new(), items: Vec::new() }
    }

    fn span(&self, r: &Rect) -> (i32, i32, i32, i32) {
        let c = |v: f64| (v / self.cell).floor() as i32;
        (c(r.min.x), c(r.min.y), c(r.max.x), c(r.max.y))
    }

    /// `soft`は、空いている場所が無ければ横切ってよいもの (ケーブル・囲み・図形・図枠の線)。番号を返す。
    fn add(&mut self, shape: Shape, soft: bool) -> usize {
        let bounds = match shape {
            Shape::Line(a, b) => Rect::from_corners(a, b),
            Shape::Box(r) => r,
        };
        let id = self.items.len() as u32;
        self.items.push((shape, soft, false));
        let (x0, y0, x1, y1) = self.span(&bounds);
        for x in x0..=x1 {
            for y in y0..=y1 {
                self.cells.entry((x, y)).or_default().push(id);
            }
        }
        id as usize
    }

    fn set_removed(&mut self, id: usize, removed: bool) {
        self.items[id].2 = removed;
    }

    /// 矩形`r`に重なる、取り除いていない矩形の番号 (足した順)。
    fn boxes_in(&self, r: &Rect) -> Vec<usize> {
        let (x0, y0, x1, y1) = self.span(r);
        let mut out: Vec<usize> = (x0..=x1)
            .flat_map(|x| (y0..=y1).filter_map(move |y| self.cells.get(&(x, y))))
            .flatten()
            .map(|id| *id as usize)
            .filter(|id| matches!(&self.items[*id], (Shape::Box(b), _, false) if b.overlaps(r)))
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    fn hit(&self, r: &Rect, with_soft: bool) -> bool {
        let (x0, y0, x1, y1) = self.span(r);
        (x0..=x1).any(|x| {
            (y0..=y1).any(|y| {
                self.cells.get(&(x, y)).is_some_and(|ids| {
                    ids.iter().any(|id| {
                        let (shape, soft, removed) = &self.items[*id as usize];
                        !removed
                            && (with_soft || !soft)
                            && match shape {
                                Shape::Line(a, b) => line_in_rect(*a, *b, r),
                                Shape::Box(b) => b.overlaps(r),
                            }
                    })
                })
            })
        })
    }
}

/// 線分が矩形の内側を通るか (辺に触れるだけは通らない)。
fn line_in_rect(a: Point, b: Point, r: &Rect) -> bool {
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (from, d, lo, hi) in [
        (a.x, b.x - a.x, r.min.x + EPS, r.max.x - EPS),
        (a.y, b.y - a.y, r.min.y + EPS, r.max.y - EPS),
    ] {
        if lo >= hi {
            return false;
        }
        if d.abs() < 1e-9 {
            if from <= lo || from >= hi {
                return false;
            }
        } else {
            let (u, v) = ((lo - from) / d, (hi - from) / d);
            t0 = t0.max(u.min(v));
            t1 = t1.min(u.max(v));
            if t0 >= t1 {
                return false;
            }
        }
    }
    true
}

/// 文字の外接矩形 (ベースラインから文字高まで)。
fn text_rect(place: &TextPlace, width: f64, up: f64, down: f64) -> Rect {
    let before = match place.anchor {
        TextAnchor::Start => 0.0,
        TextAnchor::Middle => width / 2.0,
        TextAnchor::End => width,
    };
    let at = place.at;
    if place.turned {
        // 270度回すと、文字は下から上へ進み、字の上は左を向く
        Rect::from_corners(Point::new(at.x - up, at.y + before - width), Point::new(at.x + down, at.y + before))
    } else {
        Rect::from_corners(Point::new(at.x - before, at.y - up), Point::new(at.x - before + width, at.y + down))
    }
}

/// 図面に描かれる文字の幅。プロジェクトの書体で書き出している間は、その書体の幅 (それ以外は見積もり)。
fn text_width(text: &str, height: f64) -> f64 {
    crate::svg::text_advance(text, height, 1.0)
}

fn ink_rect(place: &TextPlace, text: &str, font: f64) -> Rect {
    let r = text_rect(place, text_width(text, font), font * INK_RATIO, font * INK_DESCENT);
    let side = font * INK_SIDE;
    if place.turned { grown(&r, 0.0, side, 0.0, side) } else { grown(&r, side, 0.0, side, 0.0) }
}

/// 矩形の4辺。
fn outline(r: &Rect) -> [(Point, Point); 4] {
    let (a, b) = (Point::new(r.max.x, r.min.y), Point::new(r.min.x, r.max.y));
    [(r.min, a), (a, r.max), (r.max, b), (b, r.min)]
}

/// 楕円に内接する16角形の辺。`degrees`は長軸の向き。
fn ellipse(center: Point, rx: f64, ry: f64, degrees: f64) -> Vec<(Point, Point)> {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let at = |i: u32| {
        let t = f64::from(i) * std::f64::consts::PI / 8.0;
        let (x, y) = (rx * t.cos(), ry * t.sin());
        Point::new(center.x + x * cos - y * sin, center.y + x * sin + y * cos)
    };
    (0..16).map(|i| (at(i), at(i + 1))).collect()
}

fn grown(r: &Rect, left: f64, top: f64, right: f64, bottom: f64) -> Rect {
    Rect::from_corners(Point::new(r.min.x - left, r.min.y - top), Point::new(r.max.x + right, r.max.y + bottom))
}

fn union(rects: &[Rect]) -> Option<Rect> {
    rects.iter().copied().reduce(|a, b| {
        Rect::from_corners(
            Point::new(a.min.x.min(b.min.x), a.min.y.min(b.min.y)),
            Point::new(a.max.x.max(b.max.x), a.max.y.max(b.max.y)),
        )
    })
}

fn straight(at: Point, anchor: TextAnchor) -> TextPlace {
    TextPlace { at, anchor, turned: false }
}

#[derive(Clone, Copy, PartialEq)]
enum Line {
    Reference,
    Value,
    Function,
}

/// シンボルの文字の、これまでの置き場所。
struct Caption {
    /// 動かせる行: (行, 文字, これまでの見える矩形)。上から読む順。
    movable: Vec<(Line, String, Rect)>,
    /// 動かせない行の見える矩形。
    fixed: Vec<Rect>,
}

fn caption_of(inst: &SymbolInstance, def: &SymbolDef) -> Caption {
    let layout = crate::caption::layout_of(&inst.attrs).unwrap_or_default();
    let home = crate::svg::caption_anchor(inst, def);
    let anchor = if home.end { TextAnchor::End } else { TextAnchor::Middle };
    let placed_by_user = [layout.reference, layout.value].into_iter().flatten().any(|l| !l.hide);
    let inside = crate::svg::caption_is_inside(inst, def);
    let mut out = Caption { movable: Vec::new(), fixed: Vec::new() };
    let mut push = |line: Line, text: &str, rect: Rect, fixed: bool| {
        if fixed {
            out.fixed.push(rect);
        } else {
            out.movable.push((line, text.to_string(), rect));
        }
    };
    let reference = if inst.shows_reference() { inst.reference.as_str() } else { "" };
    for (line, text, dy, custom) in [
        (Line::Reference, reference, REF_LABEL_DY, layout.reference),
        (Line::Value, inst.value.as_str(), VALUE_LABEL_DY, layout.value),
    ] {
        if text.is_empty() || custom.is_some_and(|l| l.hide) {
            continue;
        }
        let (place, font) = match custom {
            Some(l) => (straight(Point::new(inst.at.x + l.x, inst.at.y + l.y), l.anchor), l.h.unwrap_or(LABEL_FONT)),
            None => (straight(Point::new(home.x, home.top - dy), anchor), LABEL_FONT),
        };
        push(line, text, ink_rect(&place, text, font), placed_by_user || inside);
    }
    if let Some(label) = crate::text_style::function_label_placement(inst, def) {
        let text = crate::text_style::function_label(inst).unwrap_or_default();
        let slot = def.text_slots.iter().any(|s| s.key == SLOT_FUNCTION);
        push(Line::Function, text, ink_rect(&straight(label.at, TextAnchor::Middle), text, label.height), placed_by_user || slot);
    }
    out
}

/// 横か下へ移したまとまり。`first`は1行目のベースラインの基準点。
fn stacked(caption: &Caption, anchor: TextAnchor, first: Point, xref: Option<&str>) -> MovedCaption {
    let mut out = MovedCaption {
        anchor,
        reference: None,
        value: None,
        function: None,
        device_xref: None,
        rect: Rect::from_corners(first, first),
    };
    let mut rects = Vec::new();
    for (i, (line, text, _)) in caption.movable.iter().enumerate() {
        let at = Point::new(first.x, first.y + LINE_PITCH * i as f64);
        let width = text_width(text, LABEL_FONT);
        rects.push(text_rect(&straight(at, anchor), width, LABEL_FONT, 0.0));
        match line {
            Line::Reference => {
                out.reference = Some(at);
                if let Some(xref) = xref {
                    let w = crate::xref::XREF_FONT * crate::xref::CHAR_WIDTH_RATIO * xref.chars().count() as f64;
                    let gap = crate::xref::XREF_GAP;
                    let x = match anchor {
                        TextAnchor::Start => at.x + width + gap,
                        TextAnchor::Middle => at.x + width / 2.0 + gap,
                        TextAnchor::End => at.x - width - gap - w,
                    };
                    let at = Point::new(x, at.y);
                    rects.push(text_rect(&straight(at, TextAnchor::Start), w, crate::xref::XREF_FONT, 0.0));
                    out.device_xref = Some(at);
                }
            }
            Line::Value => out.value = Some(at),
            Line::Function => out.function = Some(at),
        }
    }
    out.rect = union(&rects).unwrap_or(out.rect);
    out
}

/// 配線が横切るシンボルの文字のまとまりを移す場所。空いた場所が無ければ`None`。
fn move_caption(
    inst: &SymbolInstance,
    def: &SymbolDef,
    caption: &Caption,
    xref: Option<&str>,
    index: &Index,
    paper: &Rect,
) -> Option<MovedCaption> {
    let (min, max) = crate::svg::caption_bounds(inst, def);
    let height = LINE_PITCH * (caption.movable.len() as f64 - 1.0) + LABEL_FONT;
    let widest = caption.movable.iter().map(|(_, t, _)| text_width(t, LABEL_FONT)).fold(0.0, f64::max);
    // 1行目のベースライン: 外形の中央・上端・下端にそろえる高さと、左右の辺にピンのある部品のための、角の外 (上・下)
    let rows = [
        (min.y + max.y - height) / 2.0,
        min.y,
        max.y - height,
        min.y - SIDE_GAP - height,
        max.y + SIDE_GAP,
    ]
    .map(|top| top + LABEL_FONT);
    // まだ配線の無いピンの前も空けておく (後から配線しても文字が動かない)
    let reach = widest + 2.0 * SIDE_GAP;
    let leads: Vec<(Point, Point)> = def
        .pins
        .iter()
        .map(|pin| {
            let d = crate::cable_run::unit(pin.dir);
            let end = Point::new(pin.at.x + d.x * reach, pin.at.y + d.y * reach);
            (transform_local(pin.at, inst), transform_local(end, inst))
        })
        .collect();
    let mut candidates = Vec::new();
    for step in SIDE_STEPS {
        for y in rows {
            candidates.push((TextAnchor::End, Point::new(min.x - SIDE_GAP - step, y)));
            candidates.push((TextAnchor::Start, Point::new(max.x + SIDE_GAP + step, y)));
        }
    }
    candidates.push((TextAnchor::Middle, Point::new((min.x + max.x) / 2.0, max.y + SIDE_GAP + LABEL_FONT)));
    // ケーブル・ハーネス境界もよけられる場所が無ければ、それらだけは横切ってよい (配線に横切られるよりは読める)
    [true, false].into_iter().find_map(|avoid_soft| {
        candidates.iter().map(|(anchor, first)| stacked(caption, *anchor, *first, xref)).find(|c| {
            let r = grown(&c.rect, CLEARANCE, CLEARANCE, CLEARANCE, LABEL_FONT * DESCENT_RATIO);
            inside(&r, paper) && !leads.iter().any(|(a, b)| line_in_rect(*a, *b, &r)) && !index.hit(&r, avoid_soft)
        })
    })
}

fn inside(r: &Rect, paper: &Rect) -> bool {
    r.min.x >= paper.min.x && r.min.y >= paper.min.y && r.max.x <= paper.max.x && r.max.y <= paper.max.y
}

fn is_level(a: Point, b: Point) -> bool {
    (b.x - a.x).abs() >= (b.y - a.y).abs()
}

/// これまでの置き場所: 代表線分の中点の脇。
fn home_place(seg: (Point, Point), s: Style) -> TextPlace {
    let mid = crate::svg::midpoint(&seg.0, &seg.1);
    match (is_level(seg.0, seg.1), s.before) {
        (true, true) => straight(Point::new(mid.x, mid.y - s.gap), TextAnchor::Middle),
        (true, false) => straight(Point::new(mid.x, mid.y + s.gap), TextAnchor::Middle),
        (false, true) => straight(Point::new(mid.x - s.gap, mid.y), TextAnchor::End),
        (false, false) => straight(Point::new(mid.x + s.gap, mid.y), TextAnchor::Start),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// いつもの側の横書き。
    Own,
    /// 反対側の横書き。
    Other,
    /// 縦の線に沿った向き (いつもの側・反対側)。
    TurnedOwn,
    TurnedOther,
}

/// 試す順。横書きを優先する。
const WAYS: [Way; 4] = [Way::Own, Way::Other, Way::TurnedOwn, Way::TurnedOther];
/// 場所をゆずる文字が試す順。狭い所の横書きは、いつもの高さから外れると隣の線の文字に見えるので、
/// 線に沿った向きを優先する。反対側へは移さない (2本の線の間に両方の線番が並び、どちらの線番か分からなくなる)。
const YIELD_WAYS: [Way; 2] = [Way::TurnedOwn, Way::Own];

/// 線分の上の点`p`の脇の置き場所と、避ける範囲。縦の線に沿う向きは縦の線分だけ。
fn beside(p: Point, level: bool, way: Way, text: &str, s: Style) -> Option<(TextPlace, Rect)> {
    let width = text_width(text, s.font);
    let before = s.before == matches!(way, Way::Own | Way::TurnedOwn);
    let (down, c) = (s.font * DESCENT_RATIO, CLEARANCE);
    let rect = |place: TextPlace, l: f64, t: f64, r: f64, b: f64| {
        let body = text_rect(&place, width, s.font, 0.0);
        (place, grown(&body, l, t, r, b))
    };
    Some(match (way, level) {
        (Way::Own, _) => {
            let (dx, dy, anchor) = match (level, before) {
                (true, true) => (0.0, -s.gap, TextAnchor::Middle),
                (true, false) => (0.0, s.gap, TextAnchor::Middle),
                (false, true) => (-s.gap, 0.0, TextAnchor::End),
                (false, false) => (s.gap, 0.0, TextAnchor::Start),
            };
            // いつもの側の下の横書きは、これまでの距離だと下ひげが線の際まで届くので、下の間隔は下ひげの分だけ
            rect(straight(Point::new(p.x + dx, p.y + dy), anchor), c, 0.0, c, down)
        }
        // 反対側では、隣の線の文字に見えないように、文字の向こう側も自分の線と同じだけ空ける
        (Way::Other, true) if before => rect(straight(Point::new(p.x, p.y - down - s.near), TextAnchor::Middle), c, s.near, c, down),
        (Way::Other, true) => rect(straight(Point::new(p.x, p.y + s.near + s.font), TextAnchor::Middle), c, 0.0, c, down + s.near),
        (Way::Other, false) if before => rect(straight(Point::new(p.x - s.gap, p.y), TextAnchor::End), s.gap, c, c, down),
        (Way::Other, false) => rect(straight(Point::new(p.x + s.gap, p.y), TextAnchor::Start), c, c, s.gap, down),
        (_, true) => return None,
        // 線に沿った向き: 字の上が左を向く。線の左ではベースラインが、右では字の上が線の側に来る
        (_, false) => {
            let x = if before { p.x - s.near } else { p.x + s.near + s.font };
            let place = TextPlace { at: Point::new(x, p.y), anchor: TextAnchor::Middle, turned: true };
            if before {
                rect(place, s.near, c, 0.0, c)
            } else {
                rect(place, 0.0, c, s.near, c)
            }
        }
    })
}

/// 線分に沿った点を、中点から近い順に返す。`need`は文字が線分の向きに占める長さ。
fn slide(seg: (Point, Point), need: f64, to_ends: bool) -> impl Iterator<Item = Point> {
    let (a, b) = seg;
    let len = a.distance_to(&b);
    let mid = crate::svg::midpoint(&a, &b);
    // 上・左の端から数える (配線を引いた向きによらない)
    let sign = if (b.y, b.x) < (a.y, a.x) { -1.0 } else { 1.0 };
    let (ux, uy) = if len > 0.0 { (sign * (b.x - a.x) / len, sign * (b.y - a.y) / len) } else { (0.0, 0.0) };
    let room = (len - need) / 2.0;
    let steps = if room > 0.0 { ((room + 1e-9) / SLIDE_STEP).floor().min(SLIDE_MAX as f64) as i32 } else { 0 };
    // 最後に、線分の端にそろえた位置も調べる (短い線分では、2.5mmずつの点の間にだけ空きがあることがある)。
    // 縦の線の脇の横書き (`to_ends`が偽) は、折れ角の先へ伸びて次の線の文字に見えるので、端までは寄せない
    let end = room - CLEARANCE;
    let flush = (to_ends && steps < SLIDE_MAX as i32 && end > SLIDE_STEP * f64::from(steps)).then_some([-end, end]);
    std::iter::once(0.0)
        .chain((1..=steps).flat_map(|i| [-SLIDE_STEP * f64::from(i), SLIDE_STEP * f64::from(i)]))
        .chain(flush.into_iter().flatten())
        .map(move |d| Point::new(mid.x + ux * d, mid.y + uy * d))
}

/// 線番・配線注記1件を移す場所と、そこで避けた範囲。空いた場所が無ければ`None`。
/// `ways`は順に試す置き方、`avoid`は順に試す避け方 (真ならケーブルなども避ける)。
fn move_wire_text(
    t: &WireTextInput,
    s: Style,
    index: &Index,
    paper: &Rect,
    ways: &[Way],
    avoid: &[bool],
) -> Option<(TextPlace, Point, (Point, Point), Rect)> {
    let width = text_width(&t.text, s.font);
    let try_way = |way: Way, avoid_soft: bool| {
        t.segments.iter().enumerate().find_map(|(i, seg)| {
            let level = is_level(seg.0, seg.1);
            let turned = matches!(way, Way::TurnedOwn | Way::TurnedOther);
            let need = if level || turned { width } else { s.font };
            // 短い線分の文字は、どの配線のものか分からなくなる。代表線分だけは、はみ出しても中点に置ける
            if (i > 0 || turned) && seg.0.distance_to(&seg.1) + 2.0 * s.near < need {
                return None;
            }
            slide(*seg, need, level || turned).find_map(|p| {
                let (place, rect) = beside(p, level, way, &t.text, s)?;
                (inside(&rect, paper) && !index.hit(&rect, avoid_soft)).then_some((place, p, *seg, rect))
            })
        })
    };
    avoid.iter().find_map(|&avoid_soft| {
        ways.iter().find_map(|&way| try_way(way, avoid_soft))
    })
}

fn by_position(a: Point, b: Point) -> Ordering {
    a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x))
}

/// 配線の線分を長い順 (同じ長さは上・左から) に並べたもの。先頭は代表線分 ([`crate::svg::longest_segment`]) と同じ。
fn segments_of(sheet: &Sheet, ids: &[EntityId]) -> Vec<(Point, Point)> {
    let mut out: Vec<(f64, Point, Point)> = Vec::new();
    for id in ids {
        if let Some(Entity::Wire(w)) = sheet.entities.get(id) {
            out.extend(w.points.windows(2).map(|p| (p[0].distance_to(&p[1]), p[0], p[1])));
        }
    }
    // 計算の誤差だけ違う長さを同じとみなすため、1/1000mmに丸めて比べる
    let key = |len: f64| (len * 1000.0).round();
    out.sort_by(|p, q| {
        key(q.0).total_cmp(&key(p.0)).then_with(|| by_position(crate::svg::midpoint(&p.1, &p.2), crate::svg::midpoint(&q.1, &q.2)))
    });
    let mut out: Vec<(Point, Point)> = out.into_iter().map(|(_, a, b)| (a, b)).collect();
    if let Some(at) = crate::svg::longest_segment(sheet, ids).and_then(|home| out.iter().position(|s| *s == home)) {
        let home = out.remove(at);
        out.insert(0, home);
    }
    out.truncate(SEGMENT_MAX);
    out
}

fn number_inputs(sheet: &Sheet, symbols: &[SymbolDef]) -> Vec<WireTextInput> {
    if sheet.hide_wire_numbers {
        return Vec::new();
    }
    let wires = crate::svg::wires_by_number(sheet, symbols).into_iter().map(|(no, ids)| WireTextInput {
        wire_id: None,
        text: no.to_string(),
        segments: segments_of(sheet, &ids),
    });
    let own = sheet.connection_numbers.iter().map(|p| WireTextInput {
        wire_id: None,
        text: p.text.clone(),
        segments: vec![(p.a, p.b)],
    });
    wires.chain(own).filter(|t| !t.segments.is_empty()).collect()
}

fn note_inputs(sheet: &Sheet) -> Vec<WireTextInput> {
    if sheet.hide_wire_notes {
        return Vec::new();
    }
    sheet
        .entities
        .values()
        .filter_map(|e| {
            let Entity::Wire(w) = e else { return None };
            let text = crate::wire_note::wire_note_text_in(w, sheet.lang)?;
            Some(WireTextInput { wire_id: Some(w.id), text, segments: segments_of(sheet, &[w.id]) })
        })
        .filter(|t| !t.segments.is_empty())
        .collect()
}

/// シートの文字の置き場所を決める。`sheet`は印刷する写し ([`Sheet::with_paper_sizes`]の後)。
pub fn label_places(sheet: &Sheet, symbols: &[SymbolDef], drawn: &Drawn) -> LabelPlaces {
    let mut out = LabelPlaces::default();
    if !sheet.entities.values().any(|e| matches!(e, Entity::Wire(_))) {
        return out;
    }
    let scale = drawn.annotation_scale.unwrap_or_else(|| sheet.annotation_scale());
    let mut index = Index::new(CELL * sheet.scale_factor());
    let (w, h) = sheet.paper_in_sheet_mm();
    let paper = Rect::from_corners(Point::new(0.0, 0.0), Point::new(w, h));
    for e in sheet.entities.values() {
        if let Entity::Wire(w) = e {
            w.points.windows(2).for_each(|p| { index.add(Shape::Line(p[0], p[1]), false); });
        }
    }

    // 1. 配線だけの索引で、横切られているシンボルの文字を見つける
    let defs = crate::symbol::DefIndex::new(symbols);
    let mut crossed = Vec::new();
    let mut boxes: Vec<Rect> = Vec::new();
    let mut maps = Vec::new();
    for e in sheet.entities.values() {
        let Entity::Symbol(s) = e else { continue };
        let Some(def) = defs.get(s) else { continue };
        if let Some(r) = drawn.blocks.get(&s.id) {
            boxes.push(*r);
            continue;
        }
        let (min, max) = crate::svg::symbol_bounds(s, &def);
        boxes.push(Rect::from_corners(min, max));
        let caption = caption_of(s, &def);
        boxes.extend(&caption.fixed);
        if let Some(size) = drawn.maps.get(&s.id) {
            maps.push((s, def.clone(), *size));
        }
        if caption.movable.iter().any(|(_, _, r)| index.hit(r, false)) {
            crossed.push((s, def, caption));
        } else {
            boxes.extend(caption.movable.iter().map(|(_, _, r)| *r));
            boxes.extend(home_device_xref(s, &def, drawn));
        }
    }
    add_other_items(&mut index, sheet, symbols, drawn, scale);
    drawn.boxes.iter().for_each(|r| { index.add(Shape::Box(*r), false); });
    drawn.lines.iter().for_each(|(a, b)| { index.add(Shape::Line(*a, *b), true); });
    boxes.into_iter().for_each(|r| { index.add(Shape::Box(r), false); });

    // 2. 横切られているまとまりを、上・左のシンボルから順に移す
    crossed.sort_by(|a, b| by_position(a.0.at, b.0.at));
    let mut kept = Vec::new();
    for (s, def, caption) in &crossed {
        let xref = drawn.device_xrefs.get(&s.id).map(String::as_str);
        match move_caption(s, def, caption, xref, &index, &paper) {
            Some(moved) => {
                index.add(Shape::Box(moved.rect), false);
                out.captions.insert(s.id, moved);
            }
            None => {
                kept.extend(caption.movable.iter().map(|(_, _, r)| *r));
                kept.extend(home_device_xref(s, def, drawn));
            }
        }
    }
    kept.into_iter().for_each(|r| { index.add(Shape::Box(r), false); });
    for (s, def, (w, h)) in maps {
        let top = crate::relay_xref::contact_map_origin_in(s, &def, out.captions.get(&s.id));
        index.add(Shape::Box(Rect::from_corners(Point::new(top.x - w / 2.0, top.y), Point::new(top.x + w / 2.0, top.y + h))), false);
    }

    // 3. 線番、配線注記の順に、空いているものを先に決めてから、塞がっているものを移す
    let number = Style { font: WIRE_NO_FONT * scale, gap: WIRE_NO_GAP * scale, near: NEAR_GAP * scale, before: true };
    let note = Style { font: WIRE_NOTE_FONT * scale, gap: WIRE_NOTE_GAP * scale, near: NEAR_GAP * scale, before: false };
    let mut texts: Vec<(WireTextInput, Style)> = number_inputs(sheet, symbols).into_iter().map(|t| (t, number)).collect();
    let numbers = texts.len();
    texts.extend(note_inputs(sheet).into_iter().map(|t| (t, note)));
    let mut placed = place_wire_texts(&texts, numbers, &mut index, &paper);
    out.notes = placed.split_off(numbers);
    out.numbers = placed;
    out
}

/// 動かしていない参照記号の脇のデバイス単位クロスリファレンスの矩形。
fn home_device_xref(inst: &SymbolInstance, def: &SymbolDef, drawn: &Drawn) -> Option<Rect> {
    use crate::xref::{CHAR_WIDTH_RATIO, XREF_FONT};
    let text = drawn.device_xrefs.get(&inst.id)?;
    let width = XREF_FONT * CHAR_WIDTH_RATIO * text.chars().count() as f64;
    let place = straight(crate::xref::device_xref_at(inst, def), TextAnchor::Start);
    Some(text_rect(&place, width, XREF_FONT * INK_RATIO, XREF_FONT * INK_DESCENT))
}

/// ネットラベル・注記・接続の丸・ケーブルとハーネスの名前と、空きが無ければ横切ってよい線 (ケーブル・ハーネス境界・図形・引き出し線)
/// を索引へ入れる。
fn add_other_items(index: &mut Index, sheet: &Sheet, symbols: &[SymbolDef], drawn: &Drawn, scale: f64) {
    use crate::xref::{CHAR_WIDTH_RATIO, XREF_FONT};
    let r = crate::svg::junction_dot_r(sheet);
    for e in sheet.entities.values() {
        match e {
            Entity::Junction(j) => {
                index.add(
                    Shape::Box(Rect::from_corners(Point::new(j.at.x - r, j.at.y - r), Point::new(j.at.x + r, j.at.y + r))),
                    false,
                );
            }
            Entity::Text(t) if !t.text.is_empty() => {
                index.add(Shape::Box(crate::leader::text_bounds(t)), false);
            }
            Entity::NetLabel(l) if !l.name.is_empty() => {
                let font = LABEL_FONT * scale;
                let own = || crate::net_tag::tag_dir(l).and_then(|_| crate::net_tag::tag_dest(l));
                let xref = drawn.label_xrefs.get(&l.id).map(String::as_str).or_else(own);
                let tag = crate::net_tag::net_tag_with(l, font, sheet.xref_style, xref);
                let body = match &tag {
                    Some(t) => {
                        let ys = t.points.iter().map(|p| p.y);
                        let (top, bottom) = (ys.clone().fold(f64::INFINITY, f64::min), ys.fold(f64::NEG_INFINITY, f64::max));
                        Rect::from_corners(Point::new(t.left, top), Point::new(t.right, bottom))
                    }
                    None => ink_rect(&straight(Point::new(l.at.x, l.at.y - crate::svg::NET_LABEL_DY * scale), TextAnchor::Start), &l.name, font),
                };
                index.add(Shape::Box(body), false);
                if let Some(text) = xref.filter(|_| tag.as_ref().is_none_or(|t| t.dest_at.is_none() && !t.bold)) {
                    let place = match &tag {
                        Some(t) => straight(t.xref_at, t.xref_anchor),
                        None => straight(crate::xref::xref_text_at(l, font), TextAnchor::Start),
                    };
                    let font = XREF_FONT * scale;
                    let width = font * CHAR_WIDTH_RATIO * text.chars().count() as f64;
                    index.add(Shape::Box(text_rect(&place, width, font * INK_RATIO, font * INK_DESCENT)), false);
                }
            }
            Entity::Cable(c) => add_cable(index, sheet, symbols, c),
            Entity::Harness(h) => {
                h.points.windows(2).for_each(|p| { index.add(Shape::Line(p[0], p[1]), true); });
                if let (Some(a), Some(b)) = (h.points.last(), h.points.first()) {
                    index.add(Shape::Line(*a, *b), true);
                }
                if let Some((min, _)) = crate::harness::bounds(h).filter(|_| !h.name.trim().is_empty()) {
                    let at = Point::new(min.x + crate::svg::HARNESS_LABEL_DX, min.y - crate::svg::HARNESS_LABEL_DY);
                    index.add(Shape::Box(ink_rect(&straight(at, TextAnchor::Start), h.name.trim(), crate::svg::HARNESS_FONT)), false);
                }
            }
            Entity::Shape(s) if crate::shape::validate(s).is_ok() => {
                let sides = match s.shape {
                    ShapeKind::Rect => crate::shape::rect_corners(s).map_or(Vec::new(), |(min, max)| outline(&Rect::from_corners(min, max)).to_vec()),
                    ShapeKind::Circle => crate::shape::circle(s).map_or(Vec::new(), |(center, r)| ellipse(center, r, r, 0.0)),
                    ShapeKind::Line | ShapeKind::Polyline => s.points.windows(2).map(|p| (p[0], p[1])).collect(),
                };
                sides.into_iter().for_each(|(a, b)| { index.add(Shape::Line(a, b), true); });
            }
            _ => {}
        }
    }
}

/// ケーブルの線・シールドの楕円は横切ってよいもの、名前・芯数・芯の呼び名は重ねないもの。
fn add_cable(index: &mut Index, sheet: &Sheet, symbols: &[SymbolDef], c: &crate::model::Cable) {
    use crate::cable;
    let mut lines: Vec<(Point, Point)> = c.points.windows(2).chain(c.run.windows(2)).map(|p| (p[0], p[1])).collect();
    let mut texts: Vec<(Point, TextAnchor, f64, String)> = Vec::new();
    if c.is_run() {
        lines.extend(cable::run_slash(c));
        lines.extend(cable::run_bars(sheet, symbols, c));
        for (a, b, core) in cable::run_fans(sheet, c) {
            lines.push((a, b));
            texts.push((Point::new(b.x, b.y - 0.8), TextAnchor::Middle, cable::CORE_LABEL_MM, core));
        }
        texts.extend(cable::run_count_at(c).map(|at| (at, TextAnchor::Start, 2.0, c.core_count.to_string())));
        texts.extend(cable::run_label_at(c).map(|at| (at, TextAnchor::Start, 2.5, cable::cable_label(c))));
    } else if let [a, b, ..] = c.points.as_slice() {
        let top = if a.y <= b.y { a } else { b };
        texts.push((Point::new(top.x + 1.5, top.y - 1.5), TextAnchor::Start, 2.5, cable::cable_label(c)));
    }
    if let Some((center, rx, ry, angle)) = cable::shield_ellipse(c).filter(|_| !c.is_run() || c.shield.is_some()) {
        lines.extend(ellipse(center, rx, ry, angle));
    }
    lines.into_iter().for_each(|(a, b)| { index.add(Shape::Line(a, b), true); });
    for (at, anchor, font, text) in texts {
        index.add(Shape::Box(ink_rect(&straight(at, anchor), &text, font)), false);
    }
}

fn place_wire_texts(texts: &[(WireTextInput, Style)], numbers: usize, index: &mut Index, paper: &Rect) -> Vec<WireText> {
    let mut out: Vec<WireText> = texts
        .iter()
        .map(|(t, s)| {
            let place = home_place(t.segments[0], *s);
            WireText {
                wire_id: t.wire_id,
                text: t.text.clone(),
                segment: t.segments[0],
                place,
                on: crate::svg::midpoint(&t.segments[0].0, &t.segments[0].1),
                on_segment: t.segments[0],
                moved: false,
                rect: ink_rect(&place, &t.text, s.font),
            }
        })
        .collect();
    // 線番を先に、同じ種類の中では上・左から順に決める (配線のidや引いた順によらない)
    let mut order: Vec<usize> = (0..out.len()).collect();
    order.sort_by(|a, b| {
        (*a >= numbers)
            .cmp(&(*b >= numbers))
            .then_with(|| by_position(out[*a].on, out[*b].on))
            .then_with(|| out[*a].text.cmp(&out[*b].text))
            .then(a.cmp(b))
    });
    let mut blocked = Vec::new();
    let mut ids: Vec<Option<usize>> = vec![None; out.len()];
    for &i in &order {
        if index.hit(&out[i].rect, true) {
            blocked.push(i);
        } else {
            ids[i] = Some(index.add(Shape::Box(out[i].rect), false));
        }
    }
    let moved_to = |out: &mut [WireText], i: usize, index: &Index, ways: &[Way], avoid: &[bool]| {
        let (t, s) = &texts[i];
        let found = move_wire_text(t, *s, index, paper, ways, avoid);
        if let Some((place, on, seg, _)) = found {
            let rect = ink_rect(&place, &t.text, s.font);
            out[i] = WireText { place, on, on_segment: seg, moved: true, rect, ..out[i].clone() };
        }
        found.map(|f| f.3)
    };
    let mut stuck = Vec::new();
    for i in blocked {
        // ケーブルなどだけに横切られる文字は、何も横切らない場所が無ければ動かさない
        let home_is_open = !index.hit(&out[i].rect, false);
        let avoid: &[bool] = if home_is_open { &[true] } else { &[true, false] };
        if moved_to(&mut out, i, index, &WAYS, avoid).is_some() || home_is_open {
            ids[i] = Some(index.add(Shape::Box(out[i].rect), false));
        } else {
            stuck.push(i);
        }
    }
    // 空きの無い文字は、近くの文字を1つ別の場所へ移すと両方が空いた場所に入るなら、そうする
    let rank: HashMap<usize, usize> = order.iter().enumerate().map(|(rank, &i)| (i, rank)).collect();
    let mut owner: HashMap<usize, usize> = ids.iter().enumerate().filter_map(|(i, id)| Some(((*id)?, i))).collect();
    stuck.retain(|&i| {
        let half = text_width(&texts[i].0.text, texts[i].1.font) + texts[i].1.font;
        let near = grown(&Rect::from_corners(out[i].on, out[i].on), half, half, half, half);
        let mut others: Vec<(usize, usize)> = index.boxes_in(&near).into_iter().filter_map(|id| Some((*owner.get(&id)?, id))).collect();
        others.sort_unstable_by_key(|(j, _)| rank[j]);
        !others.into_iter().any(|(j, id)| {
            let before = (out[i].clone(), out[j].clone());
            index.set_removed(id, true);
            if let Some(free) = moved_to(&mut out, i, index, &WAYS, &[true, false]) {
                // 相手は、この文字のまわりの空きも避ける
                let mine = index.add(Shape::Box(free), false);
                let both = moved_to(&mut out, j, index, &YIELD_WAYS, &[true, false]).is_some();
                index.set_removed(mine, true);
                if both {
                    for k in [i, j] {
                        let id = index.add(Shape::Box(out[k].rect), false);
                        ids[k] = Some(id);
                        owner.insert(id, k);
                    }
                    return true;
                }
            }
            index.set_removed(id, false);
            (out[i], out[j]) = before;
            false
        })
    });
    // どこにも空きの無い文字は、いつもの場所に描く。そこに重なる文字のほうを、空いている場所へ移す
    let mut taken = Index::new(index.cell);
    for i in stuck {
        taken.add(Shape::Box(out[i].rect), false);
        index.add(Shape::Box(out[i].rect), false);
    }
    for i in order {
        let Some(id) = ids[i].filter(|_| taken.hit(&out[i].rect, false)) else { continue };
        index.set_removed(id, true);
        if moved_to(&mut out, i, index, &WAYS, &[true, false]).is_some() {
            index.add(Shape::Box(out[i].rect), false);
        } else {
            index.set_removed(id, false);
        }
    }
    out
}
