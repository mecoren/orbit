// CSV/ICS 导入预览模型（对齐 Tauri sync-section 预览表：标题 / 项目 / 截止 / 状态 + 逐行说明）。
// 纯函数，设置页导入对话框与单测共用。

import type { CsvImportPreview } from "./types";

export interface CsvPreviewRow {
  line: number;
  title: string;
  project: string;
  due: boolean;
  status: string;
  skipped: boolean;
}

export interface CsvPreviewModel {
  success: number;
  skipped: number;
  failed: number;
  notes: string[];
  rows: CsvPreviewRow[];
}

/** 预览载荷 → 展示模型：跳过行标红并带原因，未跳过按 done 标已完成/待办。 */
export function buildCsvPreviewModel(
  preview: CsvImportPreview,
  maxRows = 40,
): CsvPreviewModel {
  return {
    success: preview.stats.success,
    skipped: preview.stats.skipped,
    failed: preview.stats.failed ?? 0,
    notes: preview.stats.notes ?? [],
    rows: preview.rows.slice(0, maxRows).map((row) => {
      const skipped = row.skip_reason != null && row.skip_reason !== "";
      return {
        line: row.source_line,
        title: row.input?.title || "（无标题）",
        project: row.project_title ?? "未分组",
        due: row.input?.due_date != null,
        status: skipped
          ? `跳过：${row.skip_reason}`
          : row.input?.done === 1
            ? "已完成"
            : "待办",
        skipped,
      };
    }),
  };
}
