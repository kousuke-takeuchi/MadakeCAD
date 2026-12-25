//! 公開しているMCPツールの説明文(エージェントがツールを選ぶ手がかり)のテスト。

use madake_mcp::tool_descriptions;

fn description_of(name: &str) -> String {
    tool_descriptions()
        .into_iter()
        .find(|(tool, _)| tool == name)
        .unwrap_or_else(|| panic!("MCPツール「{name}」が公開されていない"))
        .1
}

/// The parts search tool advertises selection, comparison and alternative-part use, so the agent reaches for it when asked "what can replace this?".
/// 部品検索ツールの説明には選定・比較・代替品の用途が書かれており、「これの代替は?」と聞かれたエージェントがこれを使う。
#[test]
fn the_parts_search_tool_advertises_selection_and_comparison() {
    let description = description_of("search_parts");
    for needle in ["選定", "比較", "代替", "価格", "定格"] {
        assert!(
            description.contains(needle),
            "search_partsの説明に「{needle}」が無い: {description}"
        );
    }
}

/// The template tools explain that a template is a starting skeleton, that it lands ERC-clean, and that applying it is a single undo step.
/// テンプレートのツール説明には「作図の雛形であること」「ERC指摘ゼロで入ること」「undo一発で戻せること」が書かれている。
#[test]
fn the_template_tools_explain_what_a_template_is() {
    let list = description_of("list_templates");
    for needle in ["雛形", "24V制御基本", "モータ起動回路", "非常停止回路"] {
        assert!(
            list.contains(needle),
            "list_templatesの説明に「{needle}」が無い: {list}"
        );
    }
    let apply = description_of("apply_template");
    for needle in ["ERC", "undo一発", "run_verification"] {
        assert!(
            apply.contains(needle),
            "apply_templateの説明に「{needle}」が無い: {apply}"
        );
    }
}

/// Every published tool carries a description, so no tool is offered to the agent unexplained.
/// 公開ツールには全て説明文が付いており、説明の無いツールをエージェントへ見せない。
#[test]
fn every_published_tool_has_a_description() {
    let tools = tool_descriptions();
    assert!(tools.len() > 10, "ツールが少なすぎる: {tools:?}");
    for (name, description) in tools {
        assert!(!description.trim().is_empty(), "{name}の説明が空");
    }
}

/// The edit tool tells an agent how to write a jumper on a multi-level terminal block (with the level letter), so it does not send a plain numeric pair that would be refused.
/// 編集ツールの説明には多段端子台のジャンパの書き方 (段記号つき) が書かれているので、エージェントが拒否される数字だけの指定を送らずに済む。
#[test]
fn the_edit_tool_explains_the_multilevel_jumper_form() {
    let description = description_of("execute_commands");
    for needle in ["1a-1b", "段記号"] {
        assert!(
            description.contains(needle),
            "execute_commandsの説明に「{needle}」が無い: {description}"
        );
    }
}

/// The placement tool states the contact rule (2 to 32 per pin, trimmed, unique within the pin), and the cable tool says order mapping onto a port needs equal counts and that a partial name match and style multi are refused.
/// 配置ツールの説明は接点の決まり (1ピンに2〜32個、前後の空白は除き、ピンの中で重ならない) を書き、ケーブルのツールの説明はポートへの並び順の対応は数が同じときだけで、名前の一部だけの一致と style multi は断ると書く。
#[test]
fn the_port_tools_state_the_contact_rules() {
    let place = description_of("place_symbol");
    for needle in ["1ピンに2〜32個", "前後の空白は除き", "ピンの中で重ならない"] {
        assert!(place.contains(needle), "place_symbolの説明に「{needle}」が無い: {place}");
    }
    let cable = description_of("connect_cable");
    for needle in ["数が同じときだけ", "名前の一部", "style=multi は断る"] {
        assert!(cable.contains(needle), "connect_cableの説明に「{needle}」が無い: {cable}");
    }
}

/// The descriptions of export_report and export_pdf_book name every report kind, and export_report explains every remark mark of the wire list.
/// export_reportとexport_pdf_bookの説明は全部の帳票の種類を挙げ、export_reportは電線リストの備考の印をすべて説明する。
#[test]
fn report_tool_descriptions_cover_every_kind_and_remark() {
    for tool in ["export_report", "export_pdf_book"] {
        let description = description_of(tool);
        for kind in madake_core::report_sheet::ReportKind::ALL {
            let name = serde_json::to_value(kind).unwrap();
            let name = name.as_str().unwrap();
            assert!(description.contains(name), "{tool}に{name}が無い: {description}");
        }
    }
    let report = description_of("export_report");
    for mark in [
        madake_core::reports::REMARK_MULTI_ENDED,
        madake_core::reports::REMARK_NO_DEVICE,
        madake_core::reports::REMARK_BRANCH,
    ] {
        assert!(report.contains(&format!("`{mark}`")), "{mark}: {report}");
    }
}

/// The description of generate_plc_sheet says which layout the tool makes and where the other layouts are chosen.
/// generate_plc_sheetの説明は、このツールが作る形式と、ほかの形式を指定できる入口を示す。
#[test]
fn the_plc_sheet_tool_says_where_the_other_layouts_are_chosen() {
    let description = description_of("generate_plc_sheet");
    assert!(description.contains("縦バス+横ラング"), "{description}");
    assert!(description.contains("/api/v1/plc/generate"), "{description}");
}
