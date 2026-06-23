mod cli;
mod converters;
mod error;
mod llm;
mod progress;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use clap::Parser;
use tokio::sync::Semaphore;

use crate::cli::CliArgs;
use crate::error::{ParserError, Result};
use crate::llm::LlmConfig;
use crate::progress::Progress;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = CliArgs::parse();

    // 加载 .env 文件（如果存在）
    // 仅当命令行指定了 --vlm-api-key 参数才加载 .env 中的 LLM 配置
    // 避免被 Python 子进程调用时误触发
    let env_has_vlm = std::env::var("VLM_MODEL").is_ok();
    let env_has_key = std::env::var("OPENAI_API_KEY").is_ok();

    if env_has_vlm && env_has_key {
        // 系统环境变量已设置，无需加载 .env
    } else {
        let _ = dotenvy::dotenv();
    }
    // 但即便加载了 .env，也要靠 build_llm_config 的门槛判断

    // 构建 LLM 配置（仅当命令行指定了 VLM 参数时才启用）
    let llm_config = build_llm_config(&args);
    if let Some(ref c) = llm_config {
        if c.use_llm {
            eprintln!("[INFO] LLM/VLM 已启用 (模型: {})", c.vlm_model);
        }
    }

    // 确定并发数
    let concurrency = if args.concurrency > 0 {
        args.concurrency
    } else {
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
    };

    if args.verbose {
        eprintln!("[INFO] 并发数: {}", concurrency);
    }

    // 克隆文件列表和配置，移入 async block
    let files: Vec<String> = args.files;
    let output_dir: Option<String> = args.output_dir;
    let quiet = args.quiet;
    let verbose = args.verbose;

    let total = files.len();
    let progress = Arc::new(Progress::new(total, quiet));

    let semaphore = Arc::new(Semaphore::new(concurrency));
    let success_count = Arc::new(AtomicUsize::new(0));
    let fail_count = Arc::new(AtomicUsize::new(0));
    let llm_config_clone = llm_config.clone();

    let mut handles = Vec::new();

    for (idx, file_path) in files.into_iter().enumerate() {
        let semaphore = semaphore.clone();
        let progress = progress.clone();
        let success_count = success_count.clone();
        let fail_count = fail_count.clone();
        let output_dir = output_dir.clone();
        let llm_config = llm_config_clone.clone();

        let handle = tokio::spawn(async move {
            let _permit = semaphore.acquire().await.unwrap();

            let path = PathBuf::from(&file_path);
            let filename: String = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or(file_path.clone());

            progress.start(idx, &filename);

            match process_single(&path, &output_dir, verbose, llm_config.as_ref()).await {
                Ok(_) => {
                    success_count.fetch_add(1, Ordering::SeqCst);
                }
                Err(e) => {
                    if !quiet {
                        eprintln!("[ERROR] {}", e);
                    } else {
                        eprintln!("{}", e);
                    }
                    fail_count.fetch_add(1, Ordering::SeqCst);
                }
            }

            progress.mark_done();
        });

        handles.push(handle);
    }

    for handle in handles {
        let _ = handle.await;
    }

    let success = success_count.load(Ordering::SeqCst);
    let fail = fail_count.load(Ordering::SeqCst);
    progress.summary(success, fail);

    if fail > 0 {
        std::process::exit(1);
    }

    Ok(())
}

/// 处理单个文件。
async fn process_single(
    path: &Path,
    output_dir: &Option<String>,
    verbose: bool,
    llm_config: Option<&LlmConfig>,
) -> Result<()> {
    if !path.exists() {
        return Err(ParserError::FileNotFound(path.to_path_buf()));
    }

    let out_dir = if let Some(dir) = output_dir {
        PathBuf::from(dir)
    } else {
        path.parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf()
    };

    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .ok_or_else(|| {
            ParserError::UnsupportedFormat(path.display().to_string())
        })?;

    if verbose {
        eprintln!("[INFO] 检测格式: .{}", extension);
    }

    let converter = converters::get_converter(extension, llm_config)?;

    if verbose {
        eprintln!("[INFO] 开始转换: {}", path.display());
    }

    let markdown = converter.convert(path)?;

    let output_path = out_dir.join(format!("{}.md", path.file_stem().unwrap().to_string_lossy()));
    std::fs::write(&output_path, &markdown).map_err(|e| {
        ParserError::ParseError(
            output_path.display().to_string(),
            format!("写入输出文件失败: {}", e),
        )
    })?;

    eprintln!("[INFO] 输出: {}", output_path.display());

    Ok(())
}

/// 从命令行参数和环境变量构建 LLM 配置。
/// 仅当命令行指定 --vlm-api-key 时才启用 LLM。
/// 环境变量（包括 .env）本身不会触发 LLM 启用，避免被 Python subprocess 误触发。
fn build_llm_config(args: &CliArgs) -> Option<LlmConfig> {
    // 必须命令行指定 --vlm-api-key 才启用
    let api_key = args.vlm_api_key.clone()?;

    let base_url = args
        .vlm_base_url
        .clone()
        .or_else(|| std::env::var("OPENAI_BASE_URL").ok())
        .unwrap_or_else(|| "https://api.openai.com/v1".to_string());

    let vlm_model = args
        .vlm_model
        .clone()
        .or_else(|| std::env::var("VLM_MODEL").ok())
        .unwrap_or_else(|| "gpt-4o".to_string());

    Some(LlmConfig { api_key, base_url, vlm_model, use_llm: true })
}
