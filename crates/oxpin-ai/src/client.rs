//! One bounded, cancellable HTTP job. Dropping the last handle aborts the
//! connection even when the server has not delivered headers or any tokens.
use super::*;
use async_channel::{Receiver, Sender};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use reqwest::header::HeaderValue;
use serde_json::{Value, json};
use std::time::Duration;

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    pub input: u64,
    pub output: u64,
    pub total: u64,
}
pub struct Request {
    pub model: Model,
    pub prompt: String,
    pub history: Vec<(String, String)>,
    pub images: Vec<Vec<u8>>,
}
pub enum Event {
    Text(String),
    Finish(Result<Usage, String>),
}
pub struct Job {
    rx: Receiver<Event>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.rx.close();
    }
}
impl Job {
    pub fn receiver(&self) -> Receiver<Event> {
        self.rx.clone()
    }
    pub fn start(request: Request) -> Result<Self, String> {
        request.model.validate()?;
        let (tx, rx) = async_channel::bounded(64);
        std::thread::Builder::new()
            .name("oxpin-model".into())
            .spawn(move || {
                let run = || {
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|_| "无法启动网络请求")?;
                    let key = vault::read(&request.model)?;
                    runtime.block_on(async {
                        let mut call = std::pin::pin!(run_request(request, key, &tx));
                        let start = std::time::Instant::now();
                        while !tx.is_closed() {
                            if start.elapsed() > Duration::from_secs(100) {
                                return Err("请求超时".into());
                            }
                            if let Ok(result) =
                                tokio::time::timeout(Duration::from_millis(60), &mut call).await
                            {
                                return result;
                            }
                        }
                        Err("已停止".into())
                    })
                };
                let _ = tx.send_blocking(Event::Finish(run()));
            })
            .map_err(|_| "无法启动请求线程")?;
        Ok(Self { rx })
    }
}

fn payload(req: &Request) -> Result<Value, String> {
    let m = &req.model;
    if req.images.len() > 3 || req.images.iter().map(Vec::len).sum::<usize>() > 16 * 1024 * 1024 {
        return Err("最多发送 3 张图片，总计不超过 16 MiB".into());
    }
    if !req.images.is_empty() && !m.vision {
        return Err("此模型未启用图片输入".into());
    }
    if req.prompt.len()
        + req
            .history
            .iter()
            .map(|(q, a)| q.len() + a.len())
            .sum::<usize>()
        > 220_000
    {
        return Err("对话过长，请缩小范围或新建对话".into());
    }
    let mut msgs = vec![];
    for (q, a) in &req.history {
        msgs.push(json!({"role":"user","content":q}));
        msgs.push(json!({"role":"assistant","content":a}));
    }
    let content = if req.images.is_empty() {
        json!(req.prompt)
    } else {
        let mut chunks = vec![json!({"type":"text","text":req.prompt})];
        for image in &req.images {
            let data = STANDARD.encode(image);
            chunks.push(if m.anthropic{json!({"type":"image","source":{"type":"base64","media_type":"image/png","data":data}})}
            else{json!({"type":"image_url","image_url":{"url":format!("data:image/png;base64,{data}")}})});
        }
        Value::Array(chunks)
    };
    msgs.push(json!({"role":"user","content":content}));
    let mut body = json!({"model":m.model,"messages":msgs,"stream":!m.plain});
    if m.anthropic {
        body["max_tokens"] = json!(4096)
    } else if !m.plain && !m.local() && m.base.contains("api.openai.com/") {
        body["stream_options"] = json!({"include_usage":true})
    }
    Ok(body)
}
#[derive(Default)]
struct Decoder {
    used: Usage,
    size: usize,
    complete: bool,
    terminal: bool,
}
impl Decoder {
    fn decode(&mut self, raw: &[u8]) -> Result<Option<String>, String> {
        let raw = std::str::from_utf8(raw)
            .map_err(|_| "响应不是 UTF-8")?
            .trim();
        if self.terminal {
            return Ok(None);
        }
        if raw == "[DONE]" {
            self.complete = true;
            self.terminal = true;
            return Ok(None);
        }
        if raw.is_empty() {
            return Ok(None);
        }
        let value: Value = serde_json::from_str(raw)
            .map_err(|_| "无法解析返回内容，请检查模型协议或切换普通响应")?;
        if value.get("error").is_some() || value["type"] == "error" {
            return Err("服务返回错误，已隐藏响应详情".into());
        }
        self.terminal = value["type"] == "message_stop";
        if self.terminal || value["choices"][0]["finish_reason"].is_string() {
            self.complete = true
        }
        if value["choices"][0]["finish_reason"] == "length"
            || value["delta"]["stop_reason"] == "max_tokens"
            || value["stop_reason"] == "max_tokens"
        {
            return Err("服务截断了结果，请缩小选区后重试".into());
        }
        for u in [&value["usage"], &value["message"]["usage"]] {
            self.used.input = u["prompt_tokens"]
                .as_u64()
                .or(u["input_tokens"].as_u64())
                .unwrap_or(self.used.input);
            self.used.output = u["completion_tokens"]
                .as_u64()
                .or(u["output_tokens"].as_u64())
                .unwrap_or(self.used.output);
            self.used.total = u["total_tokens"].as_u64().unwrap_or(self.used.total);
        }
        let text = [
            "/choices/0/delta/content",
            "/choices/0/message/content",
            "/delta/text",
            "/content/0/text",
        ]
        .into_iter()
        .find_map(|path| value.pointer(path)?.as_str())
        .unwrap_or("");
        self.size += text.len();
        if self.size > 128 * 1024 {
            return Err("回答过长，已停止接收".into());
        }
        Ok((!text.is_empty()).then(|| text.into()))
    }
}
async fn run_request(
    req: Request,
    key: Option<Zeroizing<String>>,
    tx: &Sender<Event>,
) -> Result<Usage, String> {
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .connect_timeout(Duration::from_secs(12))
        .timeout(Duration::from_secs(95))
        .build()
        .map_err(|_| "无法初始化网络")?;
    let mut call = client.post(req.model.endpoint()?).json(&payload(&req)?);
    if req.model.anthropic {
        call = call.header("anthropic-version", "2023-06-01")
    }
    if let Some(k) = key {
        if req.model.anthropic {
            let mut h = HeaderValue::from_str(&k).map_err(|_| "无效密钥")?;
            h.set_sensitive(true);
            call = call.header("x-api-key", h)
        } else {
            call = call.bearer_auth(k.as_str())
        }
    }
    let mut res = call.send().await.map_err(|e| {
        if e.is_timeout() {
            "连接超时"
        } else {
            "连接失败，请检查地址、证书以及模型服务"
        }
    })?;
    if !res.status().is_success() {
        return Err(format!(
            "服务返回 HTTP {}，请核对模型 ID、协议和凭据",
            res.status().as_u16()
        ));
    }
    let sse = res
        .headers()
        .get("content-type")
        .is_some_and(|h| h.as_bytes().starts_with(b"text/event-stream"));
    let mut buf = vec![];
    let mut size = 0;
    let mut decoder = Decoder::default();
    while let Some(chunk) = res.chunk().await.map_err(|_| "网络中断，未完成生成")? {
        size += chunk.len();
        if size > 4 * 1024 * 1024 {
            return Err("响应超过限制".into());
        }
        buf.extend_from_slice(&chunk);
        if !sse {
            continue;
        }
        let mut cursor = 0;
        while let Some(n) = buf[cursor..].iter().position(|&c| c == b'\n') {
            let line = &buf[cursor..cursor + n];
            cursor += n + 1;
            if let Some(raw) = line.strip_prefix(b"data:")
                && let Some(delta) = decoder.decode(raw)?
            {
                tx.send(Event::Text(delta)).await.map_err(|_| "已取消")?;
            }
        }
        buf.drain(..cursor);
        if decoder.terminal {
            break;
        }
    }
    if !sse || buf.starts_with(b"data:") {
        let raw = if sse { &buf[5..] } else { &buf };
        if let Some(text) = decoder.decode(raw)? {
            tx.send(Event::Text(text)).await.map_err(|_| "已取消")?;
        }
    }
    if sse && !decoder.complete {
        return Err("流式响应提前结束，保留已接收的内容".into());
    }
    if decoder.size == 0 {
        return Err("服务未返回文本，请检查模型与协议".into());
    }
    if decoder.used.total == 0 {
        decoder.used.total = decoder.used.input.saturating_add(decoder.used.output)
    }
    Ok(decoder.used)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recognize_streams_and_usage() {
        let mut d = Decoder::default();
        assert_eq!(
            d.decode(br#"{"choices":[{"delta":{"content":"text"}}]}"#)
                .unwrap()
                .as_deref(),
            Some("text")
        );
        d.decode(br#"{"usage":{"total_tokens":9}}"#).unwrap();
        assert_eq!(d.used.total, 9);
        assert_eq!(
            d.decode(br#"{"delta":{"text":"hello"}}"#)
                .unwrap()
                .as_deref(),
            Some("hello")
        );
        assert!(
            !d.decode(br#"{"error":{"message":"private"}}"#)
                .unwrap_err()
                .contains("private")
        );
    }
    #[test]
    fn done_finishes_an_open_stream_without_usage() {
        let mut d = Decoder::default();
        d.decode(br#"{"choices":[{"finish_reason":"stop"}]}"#)
            .unwrap();
        assert!(d.complete && !d.terminal);
        d.decode(b"[DONE]").unwrap();
        assert!(d.terminal);
        assert!(d.decode(b"trailing data").unwrap().is_none());
    }
    #[test]
    fn native_and_compatible_vision_preserve_history_and_attachment_order() {
        let mut r = Request {
            model: Model {
                vision: true,
                ..Default::default()
            },
            prompt: "compare".into(),
            history: vec![("q".into(), "a".into())],
            images: vec![vec![1], vec![2]],
        };
        let body = payload(&r).unwrap();
        assert_eq!(body["messages"][1]["role"], "assistant");
        assert_eq!(
            body["messages"][2]["content"][1]["image_url"]["url"],
            "data:image/png;base64,AQ=="
        );
        r.model.anthropic = true;
        let body = payload(&r).unwrap();
        assert_eq!(body["messages"][2]["content"][2]["source"]["data"], "Ag==");
        r.images.extend([vec![3], vec![4]]);
        assert!(payload(&r).is_err());
    }
    #[test]
    fn no_image_without_permission() {
        let mut r = Request {
            model: Model::default(),
            prompt: "hi".into(),
            history: vec![],
            images: vec![vec![1, 2]],
        };
        assert!(payload(&r).is_err());
        r.images.clear();
        assert_eq!(payload(&r).unwrap()["messages"][0]["content"], "hi");
    }
}
