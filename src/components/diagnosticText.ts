// 検証・シミュレーションの指摘を、内部コードではなく文章で見せるための対応表。
// 文章はi18nの `verification.codes.<コード>` にある。詳細はバックエンドの message が持つ。

/** バックエンドが出しうる指摘コード (madake-core)。増えたらここと全ロケールに足す。 */
export const DIAGNOSTIC_CODES = [
  "conn.attribute_conflict",
  "conn.data_orphaned",
  "conn.sequence_stale",
  "conn.terminal_many_wires",
  "conn.terminal_overfilled",
  "device.function_unassigned",
  "draft.extra",
  "draft.merged",
  "draft.missing",
  "draft.split",
  "device.generated_terminals",
  "device.invalid_function_template",
  "erc.cable_core_duplicate",
  "erc.cable_core_free",
  "erc.cable_core_overflow",
  "erc.cable_core_unassigned",
  "erc.cable_core_unknown",
  "erc.cable_cores_shorted",
  "erc.cable_run_end_detached",
  "erc.coil_without_contact",
  "erc.contact_overflow",
  "erc.contact_pole_repeated",
  "erc.dangling_label",
  "erc.dangling_wire",
  "device.tag_duplicate",
  "erc.empty_net_name",
  "erc.empty_reference",
  "erc.invalid_contact_config",
  "erc.label_conflict",
  "erc.leader_target_missing",
  "erc.mate_one_sided",
  "erc.mate_pole_mismatch",
  "erc.mate_unknown",
  "erc.orphan_contact",
  "erc.outside_paper",
  "erc.pin_on_wire",
  "erc.pin_group_invalid",
  "erc.pin_group_overlap",
  "erc.pin_group_unknown_pin",
  "erc.pin_group_unsupported",
  "erc.port_contact_by_label",
  "erc.port_contact_unmatched",
  "erc.port_label_unsplit",
  "erc.port_to_plain_pin",
  "erc.terminal_swap_unknown",
  "erc.unconnected_pin",
  "erc.view_part_mismatch",
  "erc.view_pin_repeated",
  "erc.wire_overlap",
  "wireno.duplicate_text",
  "wireno.net_has_two",
  "wireno.shared_by_nets",
  "elec.approximate_mode",
  "elec.assumptions",
  "elec.device_excluded",
  "elec.exclusive_contacts",
  "elec.load_not_energized",
  "elec.not_evaluated",
  "elec.unreadable_value",
  "elec.not_judged",
  "elec.solve_failed",
  "elec.voltage_drop_unevaluated",
  "elec.voltage_drop_unevaluated_load",
  "elec.wire_unchecked",
  "elec.fuse_rating",
  "elec.breaking_capacity",
  "elec.pe_missing",
  "elec.protection_exceeds_wire",
  "elec.voltage_class_mixed",
  "elec.coil_voltage",
  "elec.contact_rating",
  "elec.transformer_rating",
  "elec.no_current_attr",
  "elec.unreachable_load",
  "elec.voltage_drop",
  "elec.wire_ampacity",
  "panel.off_rail",
  "panel.orphan_footprint",
  "panel.overlap",
  "panel.rail_fill",
  "potential.conflict",
  "terminal.accessory_invalid",
  "terminal.jumper_invalid",
  "strip.jumper_unknown_terminal",
  "terminal.unconnected",
  "sim.contacts_unstable",
  "sim.contact_rating",
  "sim.transformer_rating",
  "sim.voltage_drop",
  "sim.converter_overload",
  "sim.fuse_rating",
  "sim.load_voltage",
  "sim.pin_rating",
  "sim.unreadable_value",
  "sim.not_judged",
  "sim.source_overload",
  "sim.wire_ampacity",
  "sim.wire_unchecked",
] as const;

const known = new Set<string>(DIAGNOSTIC_CODES);

/** 指摘コードの見出し文。知らないコードは汎用の文にする (コードそのものは返さない)。 */
export function diagnosticTitle(code: string, t: (key: string) => string): string {
  return t(known.has(code) ? `verification.codes.${code}` : "verification.unknownCode");
}

const MARKS: Record<string, string> = { error: "✗", warning: "⚠", info: "ℹ" };

/** 重さの印。知らない重さは中立の印にする。 */
export function severityMark(severity: string): string {
  return MARKS[severity] ?? "•";
}

/** 一覧に出す指摘1件 (バックエンドの`Diagnostic`のうち、表示に使う項目)。 */
export interface DiagnosticRow {
  severity: "error" | "warning" | "info";
  code: string;
  message: string;
  sheet_id: string;
  entity_ids: string[];
}

/**
 * バックエンドが返したチェック結果を、表示用の行の一覧にそろえる。
 * 配列をそのまま返す形と、`{ diagnostics: [...] }`で包んだ形の両方を受ける。説明文の無い指摘は
 * 空の説明に、知らない重要度は「情報」にする (読めない項目が1つあっても、ほかの指摘を表示する)。
 */
export function normalizeDiagnostics(raw: unknown): DiagnosticRow[] {
  const list = Array.isArray(raw)
    ? raw
    : raw && typeof raw === "object" && Array.isArray((raw as { diagnostics?: unknown }).diagnostics)
      ? (raw as { diagnostics: unknown[] }).diagnostics
      : [];
  const rows: DiagnosticRow[] = [];
  for (const item of list) {
    if (!item || typeof item !== "object") continue;
    const d = item as Record<string, unknown>;
    const severity = d.severity === "error" || d.severity === "warning" ? d.severity : "info";
    rows.push({
      severity,
      code: typeof d.code === "string" ? d.code : "",
      message: typeof d.message === "string" ? d.message : "",
      sheet_id: typeof d.sheet_id === "string" ? d.sheet_id : "",
      entity_ids: Array.isArray(d.entity_ids) ? d.entity_ids.filter((id): id is string => typeof id === "string") : [],
    });
  }
  return rows;
}

/** チェック結果の1行の色。指摘が無ければok、あればいちばん重い指摘の重さ (未実行・情報だけは色なし)。 */
export function checkTone(diagnostics: readonly { severity: string }[] | null): "ok" | "error" | "warning" | "" {
  if (diagnostics === null) return "";
  if (diagnostics.length === 0) return "ok";
  if (diagnostics.some((d) => d.severity === "error")) return "error";
  return diagnostics.some((d) => d.severity === "warning") ? "warning" : "";
}
