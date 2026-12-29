//! madake-base: MadakeCADのドキュメントモデルとCommandエンジン (`madake-core` の土台)。
//!
//! UIにもTauriにも依存しない。全ての編集はシリアライズ可能な [`command::Command`] として
//! [`command::Engine`] で実行され、UI(Tauri IPC)とAI(MCPサーバー)が同じAPIを共有する。

pub mod ac_calc;
#[cfg(test)]
mod ac_calc_tests;
pub mod autosave;
pub mod block;
pub mod block_spec;
pub mod cable;
pub mod cable_content;
mod cable_check;
mod cable_cross;
pub mod cable_device;
pub mod cable_run;
pub mod caption;
pub mod command;
pub mod conn;
pub mod conversion;
pub mod connection;
pub mod connection_content;
pub mod connection_data;
pub mod connection_number;
pub mod connector;
mod contact_short;
pub mod derived;
pub mod device;
pub mod device_edit;
pub mod device_function;
#[cfg(test)]
mod device_function_tests;
pub mod device_table;
pub mod device_view;
pub mod diagnostic;
pub mod electrical;
pub mod electrical_data;
pub mod frame_template;
pub mod geometry;
pub mod harness;
pub mod history;
pub mod io;
pub mod lang;
pub mod label_place;
pub mod leader;
pub mod macros;
pub mod manufacturing;
pub mod mate;
pub mod mech;
pub mod model;
#[doc(hidden)]
pub mod natural;
pub mod net_sequence;
pub mod not_calculated;
pub mod net_tag;
pub mod netlist;
pub mod ngspice;
pub mod number_query;
pub mod number_table;
pub mod numbering_rule;
pub mod panel;
pub mod parts;
pub mod pin_groups;
pub mod pin_wiring;
pub mod port;
pub mod potential;
pub mod protection;
pub mod protection_report;
pub mod rating;
pub mod plc;
pub mod project_sim;
pub mod plc_options;
pub mod relay_xref;
pub mod reports;
mod rollback;
pub mod search;
pub mod shape;
pub mod sheet_names;
pub mod sim;
pub mod spice;
pub mod strip;
pub mod strip_split;
pub mod strip_content;
pub mod strip_drawing;
pub mod supply_net;
pub mod stroke_font;
pub mod svg;
pub mod symbol;
pub mod symbol_library;
pub mod templates;
pub mod terminal_chart;
pub mod text_color;
pub mod text_style;
pub mod tidy;
pub mod timer;
pub mod transform;
pub mod variants;
pub mod verify;
pub mod voltage_drop;
mod wire_lanes;
pub mod wire_legend;
pub mod wire_no;
pub mod wire_number;
pub mod wire_note;
pub mod wire_parts;
pub mod xref;

pub use command::{Command, EditOrigin, Engine, Patch, PatchOp, Reverted};
pub use geometry::Point;
pub use io::ExportReport;
pub use lang::{localized, Lang, Localize, Text};
pub use model::*;
pub use wire_no::RenumberMode;
pub use net_tag::{net_tag, NetTag, TagDir};
pub use wire_note::{wire_note_text, wire_notes, WireNote};
pub use wire_parts::{wire_part_number, WIRE_PARTS_COLUMNS};
pub use block::{block_symbol, BLOCK_SYMBOL_ID};
pub use symbol::{
    builtin_symbols, dynamic_symbol, instance_symbol_def, resolve_symbol, sheet_symbol_defs, DefIndex,
    PinDef, Primitive, SymbolDef,
};

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("sheet not found: {0}")]
    SheetNotFound(uuid::Uuid),
    #[error("entity not found: {0}")]
    EntityNotFound(uuid::Uuid),
    #[error("symbol not found in library: {0}")]
    SymbolNotFound(String),
    #[error("invalid command: {0}")]
    InvalidCommand(String),
    /// 巻き戻し([`command::Engine::revert_range`])の逆適用が現在の図面と衝突した。
    /// 図面は変更されていない(部分適用しない)。
    #[error("revert conflict: {0}")]
    RevertConflict(String),
    /// 履歴の逆コマンドを適用できなかった ([`command::Engine::undo`])。不具合を表す。図面は変わらず、
    /// それより前の編集は元に戻せなくなる。
    #[error("undo history is broken; earlier edits can no longer be undone: {0}")]
    HistoryCorrupt(String),
    /// プロジェクトファイルがこのアプリより新しい形式で保存されている ([`crate::io::load_project`])。
    #[error("this file uses project format {found}, but this MadakeCAD reads up to format {supported}; update MadakeCAD to open it")]
    NewerFormat { found: u32, supported: u32 },
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, CoreError>;
