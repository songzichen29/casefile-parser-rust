mod csv;
mod docx;
mod html;
mod image;
mod pdf;
mod pptx;
mod txt;
mod xlsx;

use std::path::Path;

use crate::error::{ParserError, Result};
use crate::llm::LlmConfig;

/// 文档转换器 trait。
pub trait Converter: Send + Sync {
    /// 将指定路径的文件转换为 Markdown 字符串。
    fn convert(&self, path: &Path) -> Result<String>;
}

/// 根据文件扩展名获取对应的转换器。
pub fn get_converter(
    extension: &str,
    llm_config: Option<&LlmConfig>,
) -> Result<Box<dyn Converter>> {
    match extension.to_lowercase().as_str() {
        "pdf" => Ok(Box::new(pdf::PdfConverter::new(llm_config.cloned()))),
        "docx" => Ok(Box::new(docx::DocxConverter)),
        "xlsx" | "xls" => Ok(Box::new(xlsx::XlsxConverter)),
        "pptx" => Ok(Box::new(pptx::PptxConverter)),
        "html" | "htm" => Ok(Box::new(html::HtmlConverter)),
        "csv" => Ok(Box::new(csv::CsvConverter)),
        "txt" | "text" => Ok(Box::new(txt::TxtConverter)),
        "png" | "jpg" | "jpeg" | "bmp" | "gif" | "webp" | "tiff" | "tif" => {
            Ok(Box::new(image::ImageConverter::new(llm_config.cloned())))
        }
        _ => Err(ParserError::UnsupportedFormat(extension.to_string())),
    }
}
