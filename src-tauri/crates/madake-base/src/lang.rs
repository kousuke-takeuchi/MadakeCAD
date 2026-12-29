//! Rustが作る文章の言語。言語は引数で明示的に渡す (全体の状態は持たない)。
//!
//! 指摘や計算の結果は、日本語と英語の両方を持つ [`Text`] で組み立て、外へ返す直前に
//! [`Localize::localize`] で言語を選ぶ。選ばなければ日本語のままで、JSONも変わらない。

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// 表示の言語。日本語と英語だけを持つ。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Lang {
    #[default]
    Ja,
    En,
}

impl Lang {
    /// 言語タグから選ぶ。"ja" は日本語、ほか (en、zh、es、fr、de など) は英語。
    pub fn from_tag(tag: &str) -> Lang {
        if tag == "ja" {
            Lang::Ja
        } else {
            Lang::En
        }
    }

    /// 言語の指定がなければ日本語。
    pub fn from_opt(tag: Option<&str>) -> Lang {
        tag.map_or(Lang::Ja, Lang::from_tag)
    }

    /// この言語の方を返す。
    pub fn pick<'a>(self, ja: &'a str, en: &'a str) -> &'a str {
        match self {
            Lang::Ja => ja,
            Lang::En => en,
        }
    }
}

/// 日本語と英語の両方を持つ文章。`str` としては日本語 ([`Localize::localize`] の後は選んだ言語) を指す。
#[derive(Debug, Clone, Default)]
pub struct Text {
    shown: String,
    /// 英語。`None` は翻訳しない文章 (利用者が入力した名前など)。
    en: Option<String>,
}

impl Text {
    pub fn new(ja: impl Into<String>, en: impl Into<String>) -> Text {
        Text { shown: ja.into(), en: Some(en.into()) }
    }

    /// この言語の文章。
    pub fn get(&self, lang: Lang) -> &str {
        match lang {
            Lang::Ja => &self.shown,
            Lang::En => self.en.as_deref().unwrap_or(&self.shown),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.shown
    }

    /// 後ろに書き足す。
    pub fn push(&mut self, ja: &str, en: &str) {
        if let Some(own) = self.en.as_mut() {
            own.push_str(en);
        } else if ja != en {
            self.en = Some(format!("{}{en}", self.shown));
        }
        self.shown.push_str(ja);
    }

    /// 言語ごとに区切りを変えてつなぐ。
    pub fn join(parts: &[Text], ja: &str, en: &str) -> Text {
        let side = |lang: Lang, sep: &str| parts.iter().map(|p| p.get(lang)).collect::<Vec<_>>().join(sep);
        Text::new(side(Lang::Ja, ja), side(Lang::En, en))
    }
}

/// [`Text`] を作る。`t!("日本語 {x}", "English {x}")`。引数は `;` の後に書くと両方に渡る。
#[macro_export]
macro_rules! t {
    ($ja:literal, $en:literal $(,)?) => {
        $crate::lang::Text::new(format!($ja), format!($en))
    };
    ($ja:literal, $en:literal; $($args:tt)+) => {
        $crate::lang::Text::new(format!($ja, $($args)+), format!($en, $($args)+))
    };
}

/// 英語の文の、数と名詞 ("1 wire"、"3 wires")。
pub(crate) fn counted(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// 英語の文の、芯の並びの主語 ("Core 1 of cable W1 is"、"Cores 1, 2 of cable W1 are")。
pub(crate) fn cores_of(cores: &str, count: usize, cable: &str) -> String {
    if count == 1 {
        format!("Core {cores} of cable {cable} is")
    } else {
        format!("Cores {cores} of cable {cable} are")
    }
}

/// 持っている [`Text`] を、この言語の文章にする。
pub trait Localize {
    fn localize(&mut self, lang: Lang);
}

impl Localize for Text {
    fn localize(&mut self, lang: Lang) {
        if lang == Lang::En {
            if let Some(en) = self.en.take() {
                self.shown = en;
            }
        }
    }
}

impl<T: Localize> Localize for Vec<T> {
    fn localize(&mut self, lang: Lang) {
        self.iter_mut().for_each(|item| item.localize(lang));
    }
}

impl<T: Localize> Localize for Option<T> {
    fn localize(&mut self, lang: Lang) {
        if let Some(item) = self {
            item.localize(lang);
        }
    }
}

impl std::ops::Deref for Text {
    type Target = str;
    fn deref(&self) -> &str {
        &self.shown
    }
}

impl std::fmt::Display for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.shown.fmt(f)
    }
}

impl From<String> for Text {
    fn from(text: String) -> Text {
        Text { shown: text, en: None }
    }
}

impl From<&str> for Text {
    fn from(text: &str) -> Text {
        Text::from(text.to_string())
    }
}

impl From<Text> for String {
    fn from(text: Text) -> String {
        text.shown
    }
}

impl PartialEq for Text {
    fn eq(&self, other: &Text) -> bool {
        self.shown == other.shown
    }
}

impl Eq for Text {}

impl PartialOrd for Text {
    fn partial_cmp(&self, other: &Text) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Text {
    fn cmp(&self, other: &Text) -> std::cmp::Ordering {
        self.shown.cmp(&other.shown)
    }
}

impl std::hash::Hash for Text {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.shown.hash(state);
    }
}

impl PartialEq<str> for Text {
    fn eq(&self, other: &str) -> bool {
        self.shown == other
    }
}

impl PartialEq<&str> for Text {
    fn eq(&self, other: &&str) -> bool {
        self.shown == *other
    }
}

impl PartialEq<String> for Text {
    fn eq(&self, other: &String) -> bool {
        &self.shown == other
    }
}

impl Serialize for Text {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.shown)
    }
}

impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Text, D::Error> {
        String::deserialize(deserializer).map(Text::from)
    }
}

impl schemars::JsonSchema for Text {
    fn inline_schema() -> bool {
        true
    }
    fn schema_name() -> std::borrow::Cow<'static, str> {
        String::schema_name()
    }
    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        String::json_schema(generator)
    }
}

/// 覚えてある計算結果を、言語を選んで返す。日本語はそのまま返し、ほかは写しを作って切り替える。
pub fn localized<T: Clone + Localize>(value: std::sync::Arc<T>, lang: Lang) -> std::sync::Arc<T> {
    if lang == Lang::Ja {
        return value;
    }
    let mut copy = (*value).clone();
    copy.localize(lang);
    std::sync::Arc::new(copy)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the tag "ja" selects Japanese; every other display language gets English.
    /// タグ "ja" だけが日本語で、ほかの表示の言語は英語になる。
    #[test]
    fn only_ja_is_japanese() {
        assert_eq!(Lang::from_opt(None), Lang::Ja);
        assert_eq!(Lang::from_tag("ja"), Lang::Ja);
        for tag in ["en", "zh", "es", "fr", "de"] {
            assert_eq!(Lang::from_tag(tag), Lang::En);
        }
    }

    /// A message is written out in Japanese unless English was asked for; text without English stays as it is.
    /// 文章は英語を指定しなければ日本語で出力し、英語を持たない文章は変えない。
    #[test]
    fn localize_picks_the_language() {
        let mut list = vec![t!("ネット {n}", "Net {n}"; n = 1), Text::from("主電源")];
        assert_eq!(serde_json::to_string(&list).unwrap(), r#"["ネット 1","主電源"]"#);
        list.localize(Lang::En);
        assert_eq!(serde_json::to_string(&list).unwrap(), r#"["Net 1","主電源"]"#);
    }
}

#[cfg(test)]
#[path = "english_text_tests.rs"]
mod english_text_tests;
