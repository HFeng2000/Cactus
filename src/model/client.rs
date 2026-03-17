use crate::{CactusError, Message, Result, ToolDefinition, ToolCallResponse};
use crate::model::{ChatRequest, ChatResponse, StreamChunk, StreamToolCall};
use futures::Stream;
use std::pin::Pin;
use std::time::Duration;
use tracing::{info, debug, warn, error};

pub struct ModelClient {
    base_url: String,
    model: String,
    api_key: Option<String>,
    http: reqwest::Client,
    max_retries: usize,
}

impl ModelClient {
    pub fn new(
        base_url: String,
        model: String,
        api_key: Option<String>,
        timeout_secs: u64,
        max_retries: usize,
    ) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(timeout_secs))
            .build()
            .unwrap();
        
        Self { base_url, model, api_key, http, max_retries }
    }
    
    pub async fn health_check(&self) -> Result<()> {
        debug!("健康检查: 向 {} 发送请求", self.base_url);
        let response = self.http
            .get(format!("{}/models", self.base_url))
            .send()
            .await
            .map_err(|e| {
                error!("健康检查失败: 连接错误 - {}", e);
                CactusError::ModelConnection(e.to_string())
            })?;
        
        if response.status().is_success() {
            debug!("健康检查成功: {} 状态码: {}", self.base_url, response.status());
            Ok(())
        } else {
            error!("健康检查失败: {} 状态码: {}", self.base_url, response.status());
            Err(CactusError::ModelConnection("服务返回错误状态".into()))
        }
    }
    
    pub fn model_name(&self) -> &str {
        &self.model
    }
    
    pub async fn complete(&self, messages: Vec<Message>, tools: Vec<ToolDefinition>) -> Result<ChatResponse> {
        let tools_empty = tools.is_empty();
        let request = ChatRequest {
            model: self.model.clone(),
            messages: messages.into_iter().map(|m| m.into()).collect(),
            tools: if tools_empty { None } else { Some(tools) },
            tool_choice: if tools_empty { None } else { Some("auto".to_string()) },
            stream: false,
        };
        
        let mut retries = 0;
        let mut delay = Duration::from_millis(100);
        
        loop {
            match self.send_request(&request).await {
                Ok(response) => return Ok(response),
                Err(CactusError::ModelConnection(_) | CactusError::ModelTimeout) if retries < self.max_retries => {
                    tokio::time::sleep(delay).await;
                    delay = std::cmp::min(delay * 2, Duration::from_secs(5));
                    retries += 1;
                }
                Err(e) => return Err(e),
            }
        }
    }
    
    async fn send_request(&self, request: &ChatRequest) -> Result<ChatResponse> {
        debug!("发送模型请求: {} 模型: {}", self.base_url, self.model);
        let mut req = self.http.post(format!("{}/chat/completions", self.base_url));
        
        if let Some(key) = &self.api_key {
            req = req.header("Authorization", format!("Bearer {}", key));
        }
        
        let response = req.json(request).send().await
            .map_err(|e| {
                if e.is_timeout() {
                    error!("模型请求超时: {}", self.base_url);
                    CactusError::ModelTimeout
                } else {
                    error!("模型请求失败: 连接错误 - {}", e);
                    CactusError::ModelConnection(e.to_string())
                }
            })?;
        
        if !response.status().is_success() {
            let status = response.status();
            let error = response.text().await.unwrap_or_default();
            error!("模型请求失败: 状态码: {} 错误: {}", status, error);
            return Err(CactusError::Model(format!("API错误: {}", error)));
        }
        
        debug!("模型请求成功: {} 状态码: {}", self.base_url, response.status());
        let text = response.text().await.map_err(|e| {
            error!("读取响应失败: {}", e);
            CactusError::Http(e.to_string())
        })?;
        serde_json::from_str(&text).map_err(|e| {
            error!("解析响应失败: {}", e);
            CactusError::Http(e.to_string())
        })
    }
    
    pub async fn complete_stream(&self, messages: Vec<Message>, tools: Vec<ToolDefinition>) -> Result<Pin<Box<dyn Stream<Item = Result<String>> + Send>>> {
        debug!("发送流式模型请求: {} 模型: {}", self.base_url, self.model);
        let tools_empty = tools.is_empty();
        let request = ChatRequest {
            model: self.model.clone(),
            messages: messages.into_iter().map(|m| m.into()).collect(),
            tools: if tools_empty { None } else { Some(tools) },
            tool_choice: if tools_empty { None } else { Some("auto".to_string()) },
            stream: true,
        };
        
        let mut req = self.http.post(format!("{}/chat/completions", self.base_url));
        
        if let Some(key) = &self.api_key {
            req = req.header("Authorization", format!("Bearer {}", key));
        }
        
        let response = req.json(&request).send().await
            .map_err(|e| {
                error!("流式请求失败: 连接错误 - {}", e);
                CactusError::Http(e.to_string())
            })?;
        
        if !response.status().is_success() {
            let status = response.status();
            let error = response.text().await.unwrap_or_default();
            error!("流式请求失败: 状态码: {} 错误: {}", status, error);
            return Err(CactusError::Model(format!("API错误: {}", error)));
        }
        
        debug!("流式请求成功: {} 状态码: {}", self.base_url, response.status());
        Ok(self.parse_stream(response))
    }
    
    fn parse_stream(&self, response: reqwest::Response) -> Pin<Box<dyn Stream<Item = Result<String>> + Send>> {
        use futures::StreamExt;
        
        let stream = response.bytes_stream();
        let mut buffer = String::new();
        
        Box::pin(async_stream::stream! {
            let mut stream = stream;
            while let Some(chunk) = stream.next().await {
                match chunk {
                    Ok(bytes) => {
                        let text = String::from_utf8_lossy(&bytes);
                        buffer.push_str(&text);
                        
                        while let Some(pos) = buffer.find("\n\n") {
                            let message = buffer[..pos].to_string();
                            buffer = buffer[pos + 2..].to_string();
                            
                            if message.starts_with("data: ") {
                                let data = &message[6..];
                                if data == "[DONE]" {
                                    return;
                                }
                                
                                if let Ok(chunk) = serde_json::from_str::<StreamChunk>(data) {
                                    if let Some(choice) = chunk.choices.first() {
                                        if let Some(content) = &choice.delta.content {
                                            yield Ok(content.clone());
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        yield Err(CactusError::Http(e.to_string()));
                        return;
                    }
                }
            }
        })
    }
}
