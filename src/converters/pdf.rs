use std::path::Path;

use crate::error::{ParserError, Result};
use crate::llm::LlmConfig;
use super::Converter;

/// PDF 转换器（使用 pdf-extract 提取文本，扫描版可调用 VLM）。
pub struct PdfConverter {
    llm_config: Option<LlmConfig>,
}

impl PdfConverter {
    pub fn new(llm_config: Option<LlmConfig>) -> Self {
        Self { llm_config }
    }
}

impl Converter for PdfConverter {
    fn convert(&self, path: &Path) -> Result<String> {
        // 先尝试用 pdf-extract 提取文本
        let text = pdf_extract::extract_text(path).map_err(|e| {
            let err_str = e.to_string();
            if err_str.contains("password") || err_str.contains("encrypt") {
                ParserError::Encrypted(path.display().to_string())
            } else {
                ParserError::ParseError(
                    path.display().to_string(),
                    format!("提取 PDF 文本失败: {}", e),
                )
            }
        })?;

        let trimmed = text.trim().to_string();

        // 如果提取到了文本，直接返回
        if !trimmed.is_empty() {
            return Ok(trimmed);
        }

        // 扫描版 PDF，如果有 LLM 配置，尝试用 VLM 识别
        if let Some(config) = &self.llm_config {
            let img_data = std::fs::read(path).map_err(|e| {
                ParserError::ParseError(
                    path.display().to_string(),
                    format!("读取 PDF 文件失败: {}", e),
                )
            })?;

            let result = crate::llm::extract_from_image(config, &img_data, "application/pdf");

            match result {
                Ok(desc) => return Ok(desc),
                Err(e) => {
                    eprintln!("[WARNING] VLM 无法识别扫描版 PDF: {}，输出空内容", e);
                }
            }
        }

        Ok(String::new())
    }
}
