use std::path::Path;

use calamine::{open_workbook_auto, Data, Reader, Sheets};

use crate::error::{ParserError, Result};
use super::Converter;

/// XLSX/XLS 转换器。
pub struct XlsxConverter;

impl Converter for XlsxConverter {
    fn convert(&self, path: &Path) -> Result<String> {
        let mut workbook: Sheets<_> = open_workbook_auto(path).map_err(|e| {
            ParserError::ParseError(
                path.display().to_string(),
                format!("无法打开 Excel 文件: {}", e),
            )
        })?;

        let mut outputs: Vec<String> = Vec::new();
        let sheet_names = workbook.sheet_names().to_vec();

        for sheet_name in &sheet_names {
            if let Ok(range) = workbook.worksheet_range(sheet_name) {
                let table = range_to_markdown(&range, sheet_name);
                if !table.is_empty() {
                    outputs.push(table);
                }
            }
        }

        // 多个工作表之间用分隔线分隔
        Ok(outputs.join("\n\n---\n\n"))
    }
}

/// 将 calamine 的 Range 转换为 Markdown 表格。
fn range_to_markdown(range: &calamine::Range<Data>, sheet_name: &str) -> String {
    if range.get_size().0 == 0 || range.get_size().1 == 0 {
        return String::new();
    }

    let mut output = String::new();

    // 工作表名称作为二级标题（与 markitdown 一致）
    output.push_str(&format!("## {}\n", sheet_name));

    let rows: Vec<_> = range.rows().collect();

    for (i, row) in rows.iter().enumerate() {
        let cells: Vec<String> = row
            .iter()
            .map(|cell| {
                let s = cell.to_string();
                let trimmed = s.trim();
                if trimmed.is_empty() || trimmed == "NaN" {
                    String::new()
                } else {
                    trimmed.replace('|', "\\|")
                }
            })
            .collect();

        // 表头行
        output.push('|');
        output.push_str(&cells.join(" | "));
        output.push_str(" |\n");

        // 表头分隔线
        output.push('|');
        for _ in 0..cells.len() {
            output.push_str(" --- |");
        }
        output.push('\n');

        // 数据行
        for row in rows.iter().skip(i + 1) {
            let cells: Vec<String> = row
                .iter()
                .map(|cell| {
                    let s = cell.to_string();
                    let trimmed = s.trim();
                    if trimmed.is_empty() || trimmed == "NaN" {
                        String::new()
                    } else {
                        trimmed.replace('|', "\\|")
                    }
                })
                .collect();

            output.push('|');
            output.push_str(&cells.join(" | "));
            output.push_str(" |\n");
        }
        break; // only one table per sheet
    }

    output.trim_end().to_string()
}
