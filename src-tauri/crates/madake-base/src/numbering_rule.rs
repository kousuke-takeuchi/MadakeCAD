//! 線番の書式 ([`NumberingRule`]): 番号の組み立て方、進め方、重複を避ける範囲。プロジェクトに保存し、
//! どの入口 (画面・MCP・Link API・CLI) の採番も同じ書式を使う。

use serde::{Deserialize, Serialize};

/// このバージョンで [`crate::model::Project::wire_numbering`] を加えたファイル形式。
pub const NUMBERING_RULE_FORMAT: u32 = 39;

/// 線番の文字を作る要素。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Token {
    /// 固定の文字。
    Text { text: String },
    /// シート番号 (何枚目か)。`digits` まで0で埋める。
    Sheet { digits: u8 },
    /// 図枠のゾーンの行の記号。
    ZoneRow,
    /// 図枠のゾーンの列の番号。
    ZoneCol,
    /// 連番。`digits` まで0で埋める。
    Counter { digits: u8 },
}

/// プロジェクト全体か、シートごとか。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    #[default]
    Project,
    Sheet,
}

/// 図面への線番の表示。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Show {
    #[default]
    OncePerSheet,
    EveryWire,
}

/// 除外する番号の範囲 (両端を含む)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Range {
    pub from: u32,
    pub to: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default)]
pub struct NumberingRule {
    pub format: Vec<Token>,
    /// 連番を最初の番号に戻す単位。
    pub reset: Scope,
    pub start: u32,
    pub step: u32,
    pub exclude: Vec<Range>,
    /// 同じ線番を許さない範囲。
    pub unique_in: Scope,
    pub show: Show,
}

impl Default for NumberingRule {
    fn default() -> Self {
        Self {
            format: vec![Token::Counter { digits: 1 }],
            reset: Scope::Project,
            start: 1,
            step: 1,
            exclude: Vec::new(),
            unique_in: Scope::Project,
            show: Show::OncePerSheet,
        }
    }
}

impl NumberingRule {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// 使えない書式なら理由を返す。
    pub fn validate(&self) -> Result<(), &'static str> {
        let digits = |d: u8| (1..=10).contains(&d);
        let mut counters = 0;
        for token in &self.format {
            match token {
                Token::Counter { digits: d } if digits(*d) => counters += 1,
                Token::Sheet { digits: d } if digits(*d) => {}
                Token::Counter { .. } | Token::Sheet { .. } => return Err("桁数は1から10で指定してください"),
                Token::Text { text } if text.trim().is_empty() || text.trim() != text => {
                    return Err("固定の文字は、前後に空白を付けずに指定してください")
                }
                _ => {}
            }
        }
        if counters != 1 {
            return Err("線番の書式には連番を1つ指定してください");
        }
        if self.start == 0 || self.step == 0 {
            return Err("開始番号と増分は1以上で指定してください");
        }
        if self.exclude.iter().any(|r| r.from > r.to) {
            return Err("除外する番号の範囲が正しくありません");
        }
        Ok(())
    }

    /// `counter` 以上で、除外しない最初の番号 (増分の刻みは保つ)。
    pub(crate) fn allowed(&self, mut counter: u64) -> u64 {
        while let Some(range) = self.exclude.iter().find(|r| (u64::from(r.from)..=u64::from(r.to)).contains(&counter)) {
            let step = u64::from(self.step.max(1));
            counter += (u64::from(range.to) - counter) / step * step + step;
        }
        counter
    }

    /// 線番の文字。`zone` は "A2" の形。
    pub(crate) fn text(&self, counter: u64, sheet: usize, zone: &str) -> String {
        self.format
            .iter()
            .map(|token| match token {
                Token::Text { text } => text.clone(),
                Token::Sheet { digits } => format!("{sheet:0width$}", width = usize::from(*digits)),
                Token::ZoneRow => zone.chars().take_while(char::is_ascii_alphabetic).collect(),
                Token::ZoneCol => zone.chars().skip_while(char::is_ascii_alphabetic).collect(),
                Token::Counter { digits } => format!("{counter:0width$}", width = usize::from(*digits)),
            })
            .collect()
    }
}
