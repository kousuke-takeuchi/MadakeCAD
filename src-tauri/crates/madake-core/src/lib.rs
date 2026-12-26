//! madake-core: MadakeCADのドキュメントモデルとCommandエンジン。
//!
//! UIにもTauriにも依存しない。全ての編集はシリアライズ可能な [`command::Command`] として
//! [`command::Engine`] で実行され、UI(Tauri IPC)とAI(MCPサーバー)が同じAPIを共有する。
//!
//! 中身は `madake-base` と、その上の3クレートにある。このクレートはそれを再公開するだけの入口。
//! 追加するコードは、依存する側のクレートに置く (`docs/internal/architecture.md`)。

pub use madake_base::*;
pub use madake_interop::{dxf, kicad};
pub use madake_layout::{arrange, draft, draft_check, route};
pub use madake_output::{panel_wiring, pdf, raster, report_sheet, terminal_diagram};
