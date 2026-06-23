use clap::Parser;

/// 高性能文档格式转换工具，支持 PDF/DOCX/XLSX/PPTX/HTML/CSV/TXT 转 Markdown。
#[derive(Parser, Debug)]
#[command(
    name = "casefile-parser-rust",
    version = env!("CARGO_PKG_VERSION"),
    about = env!("CARGO_PKG_DESCRIPTION"),
    after_help = r#"示例:
  casefile-parser-rust report.pdf
  casefile-parser-rust *.docx *.xlsx
  casefile-parser-rust --output-dir ./out *.pdf
  casefile-parser-rust --concurrency 2 *.xlsx
  casefile-parser-rust --vlm-api-key sk-xxx --vlm-model qwen-vl-plus *.png  # LLM 图片识别"#,
)]
pub struct CliArgs {
    /// 要转换的文件路径（支持 *.pdf *.docx *.xlsx *.pptx *.html *.csv *.txt *.png *.jpg 等）
    #[arg(required = true)]
    pub files: Vec<String>,

    /// 输出目录（默认与入参文件同级目录）
    #[arg(long)]
    pub output_dir: Option<String>,

    /// 最大并发数（默认等于 CPU 核心数）
    #[arg(long, default_value_t = 0)]
    pub concurrency: usize,

    /// LLM API Key（启用图片/扫描版 PDF 的 VLM 识别）
    #[arg(long)]
    pub vlm_api_key: Option<String>,

    /// LLM API 端点
    #[arg(long)]
    pub vlm_base_url: Option<String>,

    /// VLM 模型名称
    #[arg(long)]
    pub vlm_model: Option<String>,

    /// 静默模式（仅输出错误）
    #[arg(short, long)]
    pub quiet: bool,

    /// 详细日志
    #[arg(short, long)]
    pub verbose: bool,
}
