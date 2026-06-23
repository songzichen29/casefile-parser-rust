use std::path::Path;

use crate::error::{ParserError, Result};
use super::Converter;

/// HTML 转换器。
pub struct HtmlConverter;

impl Converter for HtmlConverter {
    fn convert(&self, path: &Path) -> Result<String> {
        let html = std::fs::read_to_string(path).map_err(|e| {
            ParserError::ParseError(
                path.display().to_string(),
                format!("读取 HTML 文件失败: {}", e),
            )
        })?;

        // 使用 html2md 转换
        let md = html2md::parse_html(&html);

        Ok(md)
    }
}
