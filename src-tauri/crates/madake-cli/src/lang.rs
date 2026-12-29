//! 出力の言語 (`--lang`)。言語は引数で明示的に渡す (全体の状態は持たない)。

/// `--lang` の値。指定しなければ日本語。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum Lang {
    #[default]
    Ja,
    En,
}

impl Lang {
    /// この言語の方を返す。
    pub fn pick<'a>(self, ja: &'a str, en: &'a str) -> &'a str {
        match self {
            Lang::Ja => ja,
            Lang::En => en,
        }
    }
}

/// 英語の数え方 (`1 row` / `2 rows`)。
pub fn count(n: u64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// 言語に合う方の書式で文字列を作る。`tr!(lang, "日本語 {x}", "English {x}")`。
macro_rules! tr {
    ($lang:expr, $ja:literal, $en:literal $(, $($args:tt)*)?) => {
        match $lang {
            $crate::lang::Lang::Ja => format!($ja $(, $($args)*)?),
            $crate::lang::Lang::En => format!($en $(, $($args)*)?),
        }
    };
}
pub(crate) use tr;
