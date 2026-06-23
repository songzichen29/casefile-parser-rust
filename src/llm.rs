use serde::{Deserialize, Serialize};

/// LLM 配置。
#[derive(Clone, Debug, Default)]
pub struct LlmConfig {
    pub api_key: String,
    pub base_url: String,
    pub vlm_model: String,
    pub use_llm: bool,
}

/// OpenAI 兼容 API 请求。
#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: Vec<Message<'a>>,
}

#[derive(Serialize)]
struct Message<'a> {
    role: &'a str,
    content: Vec<MessageContent<'a>>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum MessageContent<'a> {
    Text { text: &'a str },
    ImageUrl { image_url: ImageUrl<'a> },
}

#[derive(Serialize)]
struct ImageUrl<'a> {
    url: &'a str,
}

/// OpenAI 兼容 API 响应。
#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: MessageOut,
}

#[derive(Deserialize)]
struct MessageOut {
    content: Option<String>,
}

/// 调用 LLM 处理图片。
pub fn caption_image(
    config: &LlmConfig,
    image_data: &[u8],
    mime_type: &str,
    prompt: &str,
) -> anyhow::Result<String> {
    // base64 编码图片
    let base64_image = base64_encode(image_data);
    let data_uri = format!("data:{};base64,{}", mime_type, base64_image);

    let request = ChatRequest {
        model: &config.vlm_model,
        messages: vec![Message {
            role: "user",
            content: vec![
                MessageContent::Text { text: prompt },
                MessageContent::ImageUrl {
                    image_url: ImageUrl { url: &data_uri },
                },
            ],
        }],
    };

    let url = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));

    let resp = ureq::post(&url)
        .header("Content-Type", "application/json")
        .header("Authorization", &format!("Bearer {}", config.api_key))
        .send_json(&request)?;

    let body = resp.into_body().read_to_string()?;
    let response: ChatResponse = serde_json::from_str(&body)?;

    let content = response
        .choices
        .first()
        .and_then(|c| c.message.content.as_ref())
        .cloned()
        .unwrap_or_default();

    Ok(content)
}

/// 调用 LLM 提取 PDF/图片 文本。
pub fn extract_from_image(
    config: &LlmConfig,
    image_data: &[u8],
    mime_type: &str,
) -> anyhow::Result<String> {
    let prompt = "Please extract all text content from this image/document. Return the content in Markdown format. Preserve tables and structure if present.";
    caption_image(config, image_data, mime_type, prompt)
}

/// 简单的 base64 编码。
fn base64_encode(data: &[u8]) -> String {
    base64::Engine::encode(&base64::engine::general_purpose::STANDARD, data)
}
