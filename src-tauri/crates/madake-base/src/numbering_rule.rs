//! 線番の書式 ([`NumberingRule`]): 番号の組み立て方、進め方、重複を避ける範囲。プロジェクトに保存し、
//! どの入口 (画面・MCP・Link API・CLI) の採番も同じ書式を使う。

use serde::{Deserialize, Serialize};

/// このバージョンで [`crate::model::Project::wire_numbering`] を加えたファイル形式。
pub const NUMBERING_RULE_FORMAT: u32 = 39;

/// 接続ごとの採番、端子台の扱い、書式の電位名を加えたファイル形式。コードの中の版番号はここだけに書く。
pub const NUMBER_POTENTIAL_FORMAT: u32 = 45;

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
    /// ネットの電位名 (電位を指定したラベルや印の名前。[`crate::potential`])。
    PotentialName,
}

/// プロジェクト全体か、シートごとか。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    #[default]
    Project,
    Sheet,
}

/// 1つの番号を付ける単位。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NumberingScope {
    /// ネット (同じ電位の配線) ごと。
    #[default]
    Net,
    /// 接続 (端子から端子への1本) ごと。
    Connection,
}

/// 端子台の端子の両側の番号。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ThroughTerminal {
    /// 両側で同じ番号。
    #[default]
    Keep,
    /// 端子台の端子で番号を変える。
    Change,
}

/// 連番を最初の番号に戻す単位。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Reset {
    #[default]
    Project,
    Sheet,
    /// 電位名ごと (名前の無いネットは、まとめて1つ)。
    Potential,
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
    pub scope: NumberingScope,
    pub through_terminal: ThroughTerminal,
    pub format: Vec<Token>,
    /// 連番を最初の番号に戻す単位。
    pub reset: Reset,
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
            scope: NumberingScope::Net,
            through_terminal: ThroughTerminal::Keep,
            format: vec![Token::Counter { digits: 1 }],
            reset: Reset::Project,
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
    pub fn validate(&self) -> Result<(), crate::lang::Text> {
        use crate::lang::Text;
        let digits = |d: u8| (1..=10).contains(&d);
        let mut counters = 0;
        for token in &self.format {
            match token {
                Token::Counter { digits: d } if digits(*d) => counters += 1,
                Token::Sheet { digits: d } if digits(*d) => {}
                Token::Counter { .. } | Token::Sheet { .. } => return Err(Text::new("桁数は1から10で指定してください", "enter 1 to 10 digits")),
                Token::Text { text } if text.trim().is_empty() || text.trim() != text => {
                    return Err(Text::new("固定の文字は、前後に空白を付けずに指定してください", "enter fixed text without spaces before or after it"))
                }
                _ => {}
            }
        }
        if counters != 1 {
            return Err(Text::new("線番の書式には連番を1つ指定してください", "the wire number format needs exactly one counter"));
        }
        if self.start == 0 || self.step == 0 {
            return Err(Text::new("開始番号と増分は1以上で指定してください", "the start number and the step must be 1 or more"));
        }
        if self.exclude.iter().any(|r| r.from > r.to) {
            return Err(Text::new("除外する番号の範囲が正しくありません", "the range of excluded numbers is not valid"));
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

    pub(crate) fn uses_potential(&self) -> bool {
        self.reset == Reset::Potential || self.format.contains(&Token::PotentialName)
    }

    /// 線番の文字。`zone` は "A2" の形。電位名が無ければ、その要素と隣の固定の文字 (区切り) を省く。
    pub(crate) fn text(&self, counter: u64, sheet: usize, zone: &str, potential: Option<&str>) -> String {
        let separator = |i: usize| matches!(self.format.get(i), Some(Token::Text { .. }));
        let mut skip = std::collections::BTreeSet::new();
        for (i, token) in self.format.iter().enumerate() {
            if potential.is_none() && *token == Token::PotentialName {
                skip.insert(i);
                if separator(i + 1) {
                    skip.insert(i + 1);
                } else if i > 0 && separator(i - 1) {
                    skip.insert(i - 1);
                }
            }
        }
        self.format
            .iter()
            .enumerate()
            .filter(|(i, _)| !skip.contains(i))
            .map(|(_, token)| match token {
                Token::PotentialName => potential.unwrap_or_default().to_string(),
                Token::Text { text } => text.clone(),
                Token::Sheet { digits } => format!("{sheet:0width$}", width = usize::from(*digits)),
                Token::ZoneRow => zone.chars().take_while(char::is_ascii_alphabetic).collect(),
                Token::ZoneCol => zone.chars().skip_while(char::is_ascii_alphabetic).collect(),
                Token::Counter { digits } => format!("{counter:0width$}", width = usize::from(*digits)),
            })
            .collect()
    }
}
