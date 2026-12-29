//! 画面・Link API・MCP・アプリ内エージェントが共通で使う、重い読み取りの本体。
//!
//! どれも [`crate::derived`] を通る: 図面の写しに対してロックの外で計算し、覚えられる結果は版番号ごとに覚える。
//! 時間がかかるので、非同期の処理からは [`crate::blocking`] で呼ぶ。

use madake_core::Lang;
use madake_core::Text;
use std::sync::Arc;

use madake_core::model::{Project, Sheet, SheetId};
use madake_core::netlist::Net;
use madake_core::number_table::WireNumberLabel;
use madake_core::report_sheet::{ReportFormat, ReportKind};
use madake_core::sim::{SimOpResult, SimOptions};
use madake_core::verify::{FailCause, SolveStatus, VerifyReport};
use madake_core::{sheet_symbol_defs, EntityId};

use crate::derived::{Key, Snapshot};
use crate::{bom_catalog, SharedDoc, SharedParts};

/// `id`のシート。省略は先頭シート。
pub fn sheet_of(project: &Project, id: Option<SheetId>) -> Result<&Sheet, String> {
    match id {
        Some(id) => project.sheet(id).ok_or_else(|| format!("sheet not found: {id}")),
        None => project.sheets.first().ok_or_else(|| "sheet not found".to_string()),
    }
}

impl SharedDoc {
    /// ERC+電気検証。`sheet_id`省略はプロジェクト全体。戻り値の版番号は計算した図面のもの。
    pub fn verify_report(&self, sheet_id: Option<SheetId>) -> Result<(u64, Arc<VerifyReport>), String> {
        let snapshot = self.snapshot();
        Ok((snapshot.revision, self.verify_report_of(&snapshot, sheet_id)?))
    }

    pub fn verify_report_of(&self, snapshot: &Snapshot, sheet_id: Option<SheetId>) -> Result<Arc<VerifyReport>, String> {
        self.derived(snapshot, Key::Verify(sheet_id), |project| {
            let report = match sheet_id {
                None => madake_core::verify::verify_project_report(project),
                Some(id) => {
                    let sheet = sheet_of(project, Some(id))?;
                    madake_core::device_function::verify_sheet_report_named(project, sheet)
                }
            };
            // 計算プログラムの失敗は一時的なことがあるので覚えない (もう一度検証すればやり直す)
            let keep = !matches!(report.solve, SolveStatus::Failed { cause: FailCause::Solver, .. });
            Ok((report, keep))
        })
    }

    /// シートのネットリスト。`sheet_id`省略は先頭シート。
    pub fn netlist(&self, sheet_id: Option<SheetId>) -> Result<Arc<Vec<Net>>, String> {
        self.netlist_of(&self.snapshot(), sheet_id)
    }

    pub fn netlist_of(&self, snapshot: &Snapshot, sheet_id: Option<SheetId>) -> Result<Arc<Vec<Net>>, String> {
        let id = sheet_of(&snapshot.project, sheet_id)?.id;
        self.derived(snapshot, Key::Netlist(id), |project| {
            let sheet = sheet_of(project, Some(id))?;
            let mut nets = madake_core::device_function::named_netlist(project, sheet);
            madake_core::potential::annotate_nets(project, sheet.id, &mut nets);
            Ok((nets, true))
        })
    }

    /// シートに描く線番 (印刷と同じまとまり)。`sheet_id`省略は先頭シート。
    pub fn wire_number_labels(&self, sheet_id: Option<SheetId>) -> Result<Arc<Vec<WireNumberLabel>>, String> {
        let snapshot = self.snapshot();
        let id = sheet_of(&snapshot.project, sheet_id)?.id;
        self.derived(&snapshot, Key::NumberLabels(id), |project| {
            let sheet = sheet_of(project, Some(id))?;
            Ok((madake_core::number_table::project_number_labels(project, sheet), true))
        })
    }

    /// 直流の動作点。回路はプロジェクト全体で1回作り、`sheet_id` は返すシートの指定 (省略は全体)。
    /// `case_id`のケースの条件を`options`に足して計算する。
    pub fn simulate(
        &self,
        sheet_id: Option<SheetId>,
        case_id: Option<EntityId>,
        options: SimOptions,
    ) -> Result<(u64, Arc<SimOpResult>), Text> {
        let snapshot = self.snapshot();
        if sheet_id.is_some() {
            sheet_of(&snapshot.project, sheet_id)?;
        }
        let options = madake_core::project_sim::options_for_view(&snapshot.project, sheet_id, case_id, options)?;
        let result = self.derived(&snapshot, Key::Simulation(sheet_id, format!("{options:?}")), |project| {
            let result = madake_core::project_sim::simulate_project(project, sheet_id, &options).map_err(|e| e.text())?;
            Ok::<_, Text>((result, true))
        })?;
        Ok((snapshot.revision, result))
    }

    /// 負荷ごとの電圧降下。検証と同じ値。`sheet_id` は整えバリアントのときだけそのシートを判定する。
    /// `case_id` のケースの属性の置き換えを当てる。`detail` の負荷は区間の内訳も返す。
    pub fn voltage_drops(
        &self,
        sheet_id: Option<SheetId>,
        case_id: Option<EntityId>,
        detail: Option<EntityId>,
    ) -> Result<(u64, Arc<madake_core::voltage_drop::VoltageDrops>), String> {
        let snapshot = self.snapshot();
        if sheet_id.is_some() {
            sheet_of(&snapshot.project, sheet_id)?;
        }
        let options = madake_core::project_sim::options_for_view(&snapshot.project, sheet_id, case_id, SimOptions::default())?;
        let key = Key::VoltageDrops(sheet_id, format!("{:?} {detail:?}", options.overrides));
        let result = self.derived(&snapshot, key, |project| {
            let drops = madake_core::voltage_drop::voltage_drops(project, sheet_id, &options.overrides, detail);
            Ok::<_, String>((drops, true))
        })?;
        Ok((snapshot.revision, result))
    }

    /// 帳票1種のファイルの中身と、行数 (CSV) かページ数 (PDF)。部品表は部品DBを引き、PDFは図枠を描くので
    /// 覚えず、ほかのCSVは版ごとに覚える。
    pub fn report_bytes(
        &self,
        parts: &SharedParts,
        kind: ReportKind,
        format: ReportFormat,
        entity_id: Option<EntityId>,
        lang: Lang,
    ) -> Result<(Vec<u8>, usize), String> {
        let snapshot = self.snapshot();
        let run = |project: &Project| {
            let project = &*project.shown_in(lang);
            let catalog = bom_catalog(project, parts);
            madake_core::report_sheet::report_bytes_with(project, kind, format, entity_id, &catalog)
                .map_err(|e| e.to_string())
        };
        if format != ReportFormat::Csv || kind == ReportKind::Bom {
            return self.compute(&snapshot, run);
        }
        let key = Key::ReportCsv(format!("{kind:?} {entity_id:?} {lang:?}"));
        self.derived(&snapshot, key, |project| run(project).map(|made| (made, true)))
            .map(|made| (*made).clone())
    }

    /// From-To電線リストのCSVファイルの中身。
    pub fn wire_list_file(&self, lang: Lang) -> Result<Arc<Vec<u8>>, String> {
        if lang != Lang::Ja {
            return Ok(Arc::new(self.compute(&self.snapshot(), |project| {
                madake_core::reports::csv_file_bytes(&madake_core::reports::wire_list_csv(&project.shown_in(lang)))
            })));
        }
        self.derived(&self.snapshot(), Key::WireList, |project| {
            let csv = madake_core::reports::wire_list_csv(project);
            Ok((madake_core::reports::csv_file_bytes(&csv), true))
        })
    }

    /// 部品表のCSVファイルの中身 (部品DBを引くので覚えない)。
    pub fn bom_file(&self, parts: &SharedParts, lang: Lang) -> Vec<u8> {
        self.compute(&self.snapshot(), |project| {
            let project = &*project.shown_in(lang);
            let catalog = bom_catalog(project, parts);
            madake_core::reports::csv_file_bytes(&madake_core::reports::bom_csv_with(project, &catalog))
        })
    }

    /// 表紙+回路図全シート+選択帳票のPDFと、そのページ数。
    pub fn pdf_book(
        &self,
        parts: &SharedParts,
        options: &madake_core::pdf::PdfBookOptions,
        lang: Lang,
    ) -> Result<(Vec<u8>, usize), String> {
        let svgs = self.compute(&self.snapshot(), |project| {
            let project = &*project.shown_in(lang);
            let catalog = bom_catalog(project, parts);
            madake_core::pdf::project_pdf_pages_with(project, options, &catalog)
        });
        let pdf = madake_core::pdf::svgs_to_pdf(&svgs).map_err(|e| e.to_string())?;
        Ok((pdf, svgs.len()))
    }

    /// シートのSVG。プロジェクト文脈で描くとネットラベルにシート間クロスリファレンスが入る。
    pub fn sheet_svg(&self, sheet_id: Option<SheetId>, lang: Lang) -> Result<String, String> {
        self.compute(&self.snapshot(), |project| {
            let project = &*project.shown_in(lang);
            let sheet = sheet_of(project, sheet_id)?;
            madake_core::svg::project_sheet_to_svg(project, sheet.id, &sheet_symbol_defs(sheet))
                .ok_or_else(|| "sheet not found".to_string())
        })
    }

    /// シート1枚のPDF。
    pub fn sheet_pdf(&self, sheet_id: Option<SheetId>, lang: Lang) -> Result<Vec<u8>, String> {
        self.compute(&self.snapshot(), |project| {
            let project = &*project.shown_in(lang);
            let sheet = sheet_of(project, sheet_id)?;
            madake_core::pdf::project_sheet_to_pdf(project, sheet.id, &sheet_symbol_defs(sheet))
                .ok_or_else(|| "sheet not found".to_string())?
                .map_err(|e| e.to_string())
        })
    }

    /// シートのDXFと書き出しの報告。
    pub fn sheet_dxf(&self, sheet_id: Option<SheetId>, lang: Lang) -> Result<(String, madake_core::ExportReport), String> {
        self.compute(&self.snapshot(), |project| {
            let project = &*project.shown_in(lang);
            let sheet = sheet_of(project, sheet_id)?;
            madake_core::dxf::project_sheet_to_dxf(project, sheet.id, &sheet_symbol_defs(sheet))
                .ok_or_else(|| "sheet not found".to_string())
        })
    }

    /// シートのKiCad回路図と書き出しの報告。
    pub fn sheet_kicad(&self, sheet_id: Option<SheetId>, lang: Lang) -> Result<(String, madake_core::ExportReport), String> {
        self.compute(&self.snapshot(), |project| {
            let project = &*project.shown_in(lang);
            let sheet = sheet_of(project, sheet_id)?;
            madake_core::kicad::export_project_kicad_sch(project, sheet.id, &sheet_symbol_defs(sheet))
                .ok_or_else(|| "sheet not found".to_string())
        })
    }
}
