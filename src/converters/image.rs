use std::path::Path;

use image::GenericImageView;

use crate::error::{ParserError, Result};
use super::Converter;
use crate::llm::LlmConfig;

/// 图片转换器（PNG/JPG/BMP/GIF/WEBP/TIFF）。
pub struct ImageConverter {
    llm_config: Option<LlmConfig>,
}

impl ImageConverter {
    pub fn new(llm_config: Option<LlmConfig>) -> Self {
        Self { llm_config }
    }
}

impl Converter for ImageConverter {
    fn convert(&self, path: &Path) -> Result<String> {
        // 读取图片获取元数据
        let img_data = std::fs::read(path).map_err(|e| {
            ParserError::ParseError(
                path.display().to_string(),
                format!("无法读取图片: {}", e),
            )
        })?;

        let img = image::ImageReader::new(std::io::Cursor::new(&img_data))
            .with_guessed_format()
            .map_err(|e| {
                ParserError::ParseError(
                    path.display().to_string(),
                    format!("无法解码图片: {}", e),
                )
            })?
            .decode()
            .map_err(|e| {
                ParserError::ParseError(
                    path.display().to_string(),
                    format!("无法解码图片: {}", e),
                )
            })?;

        let (width, height) = img.dimensions();
        let format = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("unknown")
            .to_uppercase();

        // 如果有 LLM 配置，调用 VLM 识别图片
        if let Some(config) = &self.llm_config {
            let mime_type = match format.to_lowercase().as_str() {
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "bmp" => "image/bmp",
                "gif" => "image/gif",
                "webp" => "image/webp",
                "tiff" | "tif" => "image/tiff",
                _ => "application/octet-stream",
            };

            let description = crate::llm::extract_from_image(config, &img_data, mime_type);

            match description {
                Ok(desc) => {
                    let mut output = String::new();
                    output.push_str(&desc);
                    output.push_str(&format!(
                        "\n\n---\n*图片: {}, {}x{} 像素*",
                        path.file_name().unwrap().to_string_lossy(),
                        width, height
                    ));
                    return Ok(output);
                }
                Err(e) => {
                    // LLM 失败，降级到元数据输出
                    eprintln!("[WARNING] LLM 图片识别失败: {}，使用元数据模式", e);
                }
            }
        }

        // 无 LLM 或 LLM 失败，输出图片元数据
        let mut output = String::new();
        output.push_str(&format!("# 图片: {}", path.file_name().unwrap().to_string_lossy()));
        output.push_str("\n\n");
        output.push_str(&format!("- **格式**: {}", format));
        output.push_str(&format!("\n- **尺寸**: {} x {} 像素", width, height));
        output.push_str("\n\n> 注：图片文本提取需要 OCR/VLM，当前仅输出元数据。");

        Ok(output)
    }
}
