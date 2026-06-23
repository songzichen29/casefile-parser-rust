use std::path::PathBuf;

use thiserror::Error;

/// 统一错误类型。
#[derive(Debug, Error)]
pub enum ParserError {
    #[error("文件不存在: {0}")]
    FileNotFound(PathBuf),

    #[error("不支持的文件格式: {0}")]
    UnsupportedFormat(String),

    #[error("解析失败 {0}: {1}")]
    ParseError(String, String),

    #[error("编码错误: {0}")]
    EncodeError(String),

    #[error("文件已加密，无法打开: {0}")]
    Encrypted(String),

    #[error("IO 错误: {0}")]
    Io(#[from] std::io::Error),
}

/// 便捷结果类型。
pub type Result<T> = std::result::Result<T, ParserError>;
