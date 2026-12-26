//! 文字と図形の色トークン。図面データに保存する名前と印刷色の表で、モデル層に置く ([`crate::text_style`] が再公開する)。

/// 注記色のセマンティックトークンと**印刷色** (紙・PDF・SVG)。
///
/// 画面 (キャンバス) 側の色は `src/canvas/theme.ts` の `textColors` が持つ。
/// 両者は同じトークン名で対応する。
///
/// `default`だけ`#000`という短い記法なのは、色を指定していない従来の注記の出力を
/// **1バイトも変えない**ため。
pub const TEXT_COLORS: &[(&str, &str)] = &[
    // 通常の注記。
    ("default", "#000"),
    // 強調・参照 (青系)。
    ("accent", "#0000c0"),
    // 注意喚起 (赤系)。
    ("warning", "#c00000"),
    // 確認済み・良好 (緑系)。
    ("success", "#008040"),
    // 補足・控えめ (灰)。
    ("muted", "#808080"),
];

/// 色を指定していない注記が使うトークン。
pub const DEFAULT_TEXT_COLOR: &str = "default";

/// 使える注記色のトークン名 (定義順)。
pub fn text_color_tokens() -> impl Iterator<Item = &'static str> {
    TEXT_COLORS.iter().map(|(token, _)| *token)
}

/// トークン名が使える注記色か。
pub fn is_text_color_token(token: &str) -> bool {
    TEXT_COLORS.iter().any(|(name, _)| *name == token)
}

/// トークン名 → 印刷色。知らない名前や生の色コードは`None`。
pub fn text_print_color(token: &str) -> Option<&'static str> {
    TEXT_COLORS
        .iter()
        .find(|(name, _)| *name == token)
        .map(|(_, hex)| *hex)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every note colour is a named token with a print colour, and the default token prints black.
    /// 注記の色はどれも印刷色を持つ名前付きトークンで、既定のトークンは黒で刷られる。
    #[test]
    fn every_colour_token_has_a_print_colour() {
        for token in text_color_tokens() {
            let hex = text_print_color(token).expect(token);
            assert!(hex.starts_with('#'), "{token} → {hex}");
        }
        assert_eq!(text_print_color(DEFAULT_TEXT_COLOR), Some("#000"));
        assert!(is_text_color_token("accent"));
        assert!(is_text_color_token("warning"));
    }

    /// A raw colour code is not a colour token, so it can never sneak into a drawing.
    /// 生の色コードは色トークンではないので、図面に紛れ込むことはない。
    #[test]
    fn a_raw_colour_code_is_not_a_colour_token() {
        for value in ["#ff0000", "red", "赤", "", "DEFAULT"] {
            assert!(!is_text_color_token(value), "{value}");
            assert_eq!(text_print_color(value), None, "{value}");
        }
    }
}
