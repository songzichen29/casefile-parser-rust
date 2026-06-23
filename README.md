# casefile-parser-rust

高性能文档格式转换工具，用 Rust 编写，支持 PDF/DOCX/XLSX/PPTX/HTML/CSV/TXT 转 Markdown。

相比 Python 版本的 markitdown，本工具利用 Rust 的零成本抽象和多线程能力，显著提升批量转换速度。

## 安装

### 从源码构建

```bash
cargo build --release
```

产物位于 `target/release/casefile-parser-rust.exe`（Windows）或 `target/release/casefile-parser-rust`（macOS/Linux）。

### Cargo 安装

```bash
cargo install --path .
```

## 快速开始

```bash
# 转换单个文件
casefile-parser-rust report.pdf

# 批量转换
casefile-parser-rust *.docx *.xlsx

# 指定输出目录
casefile-parser-rust --output-dir ./out *.pdf

# 控制并发数
casefile-parser-rust --concurrency 2 *.xlsx

# 静默模式
casefile-parser-rust -q *.pdf

# 详细日志
casefile-parser-rust -v *.docx
```

## 支持的输入格式

| 格式 | 说明 |
|------|------|
| `pdf` | 提取 PDF 文本内容，扫描版可调用 VLM 识别 |
| `docx` | 解析 OOXML，提取段落、标题、表格、加粗样式 |
| `xlsx` / `xls` | 读取 Excel，每个工作表输出为 Markdown 表格 |
| `pptx` | 解析幻灯片，提取文本框和表格，含备注支持 |
| `html` / `htm` | HTML 转 Markdown |
| `csv` | CSV 转 Markdown 表格（自动检测分隔符） |
| `txt` | 自动编码检测（UTF-8、GBK、GB2312） |
| `png` / `jpg` / `jpeg` / `bmp` / `gif` / `webp` / `tiff` | 图片元数据，启用 LLM 后调用 VLM 识别内容 |

## 命令行参数

| 参数 | 说明 | 默认值 |
|------|------|--------|
| `FILES...` | 要转换的文件路径 | 必填 |
| `--output-dir` | 输出目录 | 与入参文件同级目录 |
| `--concurrency` | 最大并发数 | CPU 核心数 |
| `--vlm-api-key` | LLM API Key（启用图片/扫描版 VLM 识别） | 无 |
| `--vlm-base-url` | LLM API 端点 | `https://api.openai.com/v1` |
| `--vlm-model` | VLM 模型名称 | `gpt-4o` |
| `-q, --quiet` | 静默模式 | 关闭 |
| `-v, --verbose` | 详细日志 | 关闭 |
| `-h, --help` | 帮助信息 | - |
| `-V, --version` | 版本号 | - |

## 输出说明

每个输入文件在同级目录生成对应的 `.md` 文件：

- `report.pdf` → `report.md`
- `data.xlsx` → `data.md`

## LLM/VLM 图片识别

默认模式下，图片（PNG/JPG 等）仅输出元数据（格式、尺寸）。
启用 LLM 后可调用 VLM 识别图片内容，输出完整 Markdown：

```bash
# 方式一：命令行参数
casefile-parser-rust --vlm-api-key sk-xxx \
                     --vlm-base-url https://dashscope.aliyuncs.com/compatible-mode/v1/ \
                     --vlm-model qwen3-vl-plus \
                     image.png

# 方式二：.env 文件
# 在项目根目录或工作目录放置 .env：
# OPENAI_API_KEY=sk-xxx
# OPENAI_BASE_URL=https://dashscope.aliyuncs.com/compatible-mode/v1/
# VLM_MODEL=qwen3-vl-plus
casefile-parser-rust image.png
```

扫描版 PDF 也会自动调用 VLM 进行内容识别。

## 性能优势

- **并发处理**：多文件自动并行处理，利用多核 CPU
- **零运行时依赖**：不需要 Python、Node.js 等运行时
- **独立二进制**：单文件分发，开箱即用

## 构建

```bash
# 开发构建
cargo build

# 发布构建（启用 LTO 优化）
cargo build --release

# 运行检查
cargo clippy

# 格式化
cargo fmt
```

## 许可证

MIT
