use std::path::Path;

use csv::ReaderBuilder;

use crate::error::{ParserError, Result};
use super::Converter;

/// CSV 转换器。
pub struct CsvConverter;

impl Converter for CsvConverter {
    fn convert(&self, path: &Path) -> Result<String> {
        // 尝试不同分隔符自动检测
        let content = try_parse_with_auto_delimiter(path)?;
        Ok(content)
    }
}

/// 尝试用不同分隔符解析 CSV。
fn try_parse_with_auto_delimiter(path: &Path) -> Result<String> {
    // 优先尝试逗号，再尝试制表符，最后尝试分号
    let delimiters = [b',', b'\t', b';'];

    for delimiter in delimiters {
        if let Ok(result) = parse_csv(path, delimiter) {
            if !result.is_empty() {
                return Ok(result);
            }
        }
    }

    // 全部失败，用逗号默认解析
    parse_csv(path, b',')
}

/// 用指定分隔符解析 CSV 为 Markdown 表格。
fn parse_csv(path: &Path, delimiter: u8) -> Result<String> {
    let mut reader = ReaderBuilder::new()
        .delimiter(delimiter)
        .has_headers(true)
        .from_path(path)
        .map_err(|e| {
            ParserError::ParseError(
                path.display().to_string(),
                format!("解析 CSV 失败: {}", e),
            )
        })?;

    let headers: Vec<String> = reader
        .headers()
        .map_err(|e| {
            ParserError::ParseError(
                path.display().to_string(),
                format!("读取表头失败: {}", e),
            )
        })?
        .iter()
        .map(|h| {
            let trimmed = h.trim();
            if trimmed.is_empty() {
                " ".to_string()
            } else {
                trimmed.replace('|', "\\|")
            }
        })
        .collect();

    let mut output = String::new();

    // 表头
    output.push_str(&headers.join(" | "));
    output.push('\n');

    // 表头分隔线
    let separator: Vec<&str> = (0..headers.len()).map(|_| "---").collect();
    output.push_str(&separator.join(" | "));
    output.push('\n');

    // 数据行
    let mut reader = ReaderBuilder::new()
        .delimiter(delimiter)
        .has_headers(true)
        .from_path(path)
        .map_err(|e| {
            ParserError::ParseError(
                path.display().to_string(),
                format!("解析 CSV 失败: {}", e),
            )
        })?;

    for result in reader.records() {
        let record = result.map_err(|e| {
            ParserError::ParseError(
                path.display().to_string(),
                format!("读取行失败: {}", e),
            )
        })?;

        let cells: Vec<String> = record
            .iter()
            .map(|c| {
                let trimmed = c.trim();
                if trimmed.is_empty() {
                    " ".to_string()
                } else {
                    trimmed.replace('|', "\\|")
                }
            })
            .collect();

        output.push_str(&cells.join(" | "));
        output.push('\n');
    }

    Ok(output.trim_end().to_string())
}
