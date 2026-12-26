use serde::{Deserialize, Serialize};

use crate::model::SymbolInstance;

/// 2D座標。単位はmm(用紙座標系、左上原点・下向きY)。
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn translated(&self, dx: f64, dy: f64) -> Self {
        Self::new(self.x + dx, self.y + dy)
    }

    /// グリッドピッチに丸める。
    pub fn snapped(&self, pitch: f64) -> Self {
        Self::new(
            (self.x / pitch).round() * pitch,
            (self.y / pitch).round() * pitch,
        )
    }

    pub fn distance_to(&self, other: &Point) -> f64 {
        ((self.x - other.x).powi(2) + (self.y - other.y).powi(2)).sqrt()
    }
}

/// グリッドピッチ (mm)。シンボル原点・配線頂点はこの格子に乗せる。
pub const GRID_PITCH: f64 = 2.5;

/// 半角文字の文字送り (文字高さに対する比)。
const NARROW_ADVANCE: f64 = 0.6;
/// 全角文字 (CJK等) の文字送り (文字高さに対する比)。
const WIDE_ADVANCE: f64 = 1.0;

/// ローカル座標をミラー→回転(0/90/180/270、時計回り、Y下向き座標系)する。
///
/// 平行移動は含まない。シンボルのピン解決 ([`transform_local`]) と回路マクロの
/// 回転挿入 ([`crate::macros`]) が同じ回転規則を共有するための共通部品。
pub fn rotate_local(p: Point, rotation: u16, mirror: bool) -> Point {
    let (x, y) = if mirror { (-p.x, p.y) } else { (p.x, p.y) };
    match rotation % 360 {
        90 => Point::new(-y, x),
        180 => Point::new(-x, -y),
        270 => Point::new(y, -x),
        _ => Point::new(x, y),
    }
}

/// 弧の開始・終了角をミラー→回転する([`rotate_local`]と同じ規則)。
///
/// 描画は常に start→end を時計回りに描くので、ミラーのときは向きが反転する分だけ
/// 始点と終点を入れ替える。
pub fn rotate_arc_angles(start_deg: f64, end_deg: f64, rotation: u16, mirror: bool) -> (f64, f64) {
    let (s, e) = if mirror {
        (180.0 - end_deg, 180.0 - start_deg)
    } else {
        (start_deg, end_deg)
    };
    let span = e - s;
    let start = (s + f64::from(rotation % 360)).rem_euclid(360.0);
    (start, start + span)
}

/// ローカル座標をミラー→回転(0/90/180/270、時計回り、Y下向き座標系)→平行移動する。
pub fn transform_local(p: Point, inst: &SymbolInstance) -> Point {
    let r = rotate_local(p, inst.rotation, inst.mirror);
    Point::new(inst.at.x + r.x, inst.at.y + r.y)
}

/// 文字列を高さ`height`で描いたときの見積もり幅 (mm)。全角は半角の約1.7倍で数える。
pub fn text_width(text: &str, height: f64) -> f64 {
    height
        * text
            .chars()
            .map(|c| if is_wide(c) { WIDE_ADVANCE } else { NARROW_ADVANCE })
            .sum::<f64>()
}

/// 全角幅で描かれる文字か (CJK・かな・全角記号)。
fn is_wide(c: char) -> bool {
    matches!(c as u32,
        0x1100..=0x115F
        | 0x2E80..=0x303E
        | 0x3041..=0x33FF
        | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        | 0xA000..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE6F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x20000..=0x3FFFD)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// snapped() rounds a coordinate to the nearest grid pitch (default 2.5 mm), so everything lands on the pin grid.
    /// snapped()は座標を最も近いグリッドピッチ(既定2.5mm)へ丸め、すべてがピングリッドに乗る。
    #[test]
    fn snapped_rounds_to_grid_pitch() {
        assert_eq!(Point::new(3.7, 6.3).snapped(2.5), Point::new(2.5, 7.5));
        assert_eq!(Point::new(-1.2, 1.26).snapped(2.5), Point::new(0.0, 2.5));
    }

    /// translated() returns a shifted copy and never mutates the original point.
    /// translated()は平行移動したコピーを返し、元の点を変更しない。
    #[test]
    fn translated_shifts_without_mutation() {
        let p = Point::new(1.0, 2.0);
        let q = p.translated(4.0, -2.0);
        assert_eq!(q, Point::new(5.0, 0.0));
        assert_eq!(p, Point::new(1.0, 2.0));
    }

    /// distance_to() is the Euclidean distance (a 3-4-5 triangle measures 5).
    /// distance_to()はユークリッド距離である(3-4-5の直角三角形で5になる)。
    #[test]
    fn distance_is_euclidean() {
        let d = Point::new(0.0, 0.0).distance_to(&Point::new(3.0, 4.0));
        assert!((d - 5.0).abs() < 1e-12);
    }

    /// An arc inside a symbol turns with the symbol, so the contactor's half circle keeps facing its moving contact at every rotation, and mirroring flips it without reversing the drawing direction.
    /// シンボル内の弧はシンボルと一緒に回るので、電磁接触器の半円はどの回転角でも可動接点の側を向き続け、ミラーでは描画方向を保ったまま左右が入れ替わる。
    #[test]
    fn arc_angles_follow_symbol_rotation_and_mirror() {
        // 下向きに開いた椀 (0→180) を90度ずつ回すと、開く向きも90度ずつ回る
        assert_eq!(rotate_arc_angles(0.0, 180.0, 0, false), (0.0, 180.0));
        assert_eq!(rotate_arc_angles(0.0, 180.0, 90, false), (90.0, 270.0));
        assert_eq!(rotate_arc_angles(0.0, 180.0, 180, false), (180.0, 360.0));
        assert_eq!(rotate_arc_angles(0.0, 180.0, 270, false), (270.0, 450.0));
        // 左右反転: 下向きの椀はそのまま、右向きの半円 (270→450) は左向きになる
        assert_eq!(rotate_arc_angles(0.0, 180.0, 0, true), (0.0, 180.0));
        assert_eq!(rotate_arc_angles(270.0, 450.0, 0, true), (90.0, 270.0));
    }
}
