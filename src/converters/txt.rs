use std::path::Path;

use chardetng::EncodingDetector;

use crate::error::{ParserError, Result};
use super::Converter;

/// TXT 转换器（自动编码检测）。
pub struct TxtConverter;

impl Converter for TxtConverter {
    fn convert(&self, path: &Path) -> Result<String> {
        let data = std::fs::read(path).map_err(|e| {
            ParserError::ParseError(
                path.display().to_string(),
                format!("读取文件失败: {}", e),
            )
        })?;

        if data.is_empty() {
            return Ok(String::new());
        }

        // 自动检测编码
        let encoding = detect_encoding(&data);

        // 解码
        let (cow, _replaced) = encoding.decode_without_bom_handling(&data);

        Ok(cow.into_owned())
    }
}

/// 检测文件编码。
fn detect_encoding(data: &[u8]) -> &'static encoding_rs::Encoding {
    let mut detector = EncodingDetector::new();
    detector.feed(data, true);

    // 返回检测到的编码，默认 UTF-8
    detector.guess(None, true)
}
