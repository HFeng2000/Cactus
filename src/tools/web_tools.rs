use crate::{CactusError, Result, ToolDefinition, FunctionDefinition};
use super::registry::{ToolHandler, Sandbox};
use super::http_client::HttpClient;
use serde_json::json;
use std::pin::Pin;
use std::future::Future;
use std::sync::Arc;

static HTTP_CLIENT: once_cell::sync::Lazy<HttpClient> = once_cell::sync::Lazy::new(|| HttpClient::default());

pub struct WebFetchTool;

impl ToolHandler for WebFetchTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "web_fetch".to_string(),
                description: "获取网页内容，支持提取文本、链接、图片等信息".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "url": { 
                            "type": "string", 
                            "description": "要获取的网页URL" 
                        },
                        "extract": { 
                            "type": "string", 
                            "enum": ["text", "links", "images", "all"],
                            "description": "提取内容类型：text(纯文本), links(链接), images(图片), all(全部)",
                            "default": "text"
                        },
                        "selector": {
                            "type": "string",
                            "description": "CSS选择器，用于提取特定元素（可选）"
                        }
                    },
                    "required": ["url"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let url = args["url"].as_str().unwrap_or("").to_string();
        let extract = args["extract"].as_str().unwrap_or("text").to_string();
        let selector = args["selector"].as_str().map(|s| s.to_string());
        let client = HTTP_CLIENT.client();
        
        Box::pin(async move {
            if url.is_empty() {
                return Err(CactusError::Tool("缺少URL参数".into()));
            }
            
            let response = client.get(&url)
                .send()
                .await
                .map_err(|e| CactusError::Http(format!("请求失败: {}", e)))?;
            
            let html = response.text()
                .await
                .map_err(|e| CactusError::Http(format!("读取失败: {}", e)))?;
            
            let result = match extract.as_str() {
                "text" => extract_text(&html, selector.as_deref()),
                "links" => extract_links(&html, &url),
                "images" => extract_images(&html, &url),
                "all" => format!(
                    "## 文本内容\n{}\n\n## 链接\n{}\n\n## 图片\n{}",
                    extract_text(&html, selector.as_deref()),
                    extract_links(&html, &url),
                    extract_images(&html, &url)
                ),
                _ => extract_text(&html, selector.as_deref()),
            };
            
            Ok(result)
        })
    }
}

fn extract_text(html: &str, selector: Option<&str>) -> String {
    let text = html
        .replace("<script[^>]*>.*?</script>", "")
        .replace("<style[^>]*>.*?</style>", "")
        .replace("<[^>]+>", " ")
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    
    if let Some(sel) = selector {
        format!("提取选择器 '{}' 的内容:\n{}", sel, text)
    } else {
        text.chars().take(5000).collect()
    }
}

fn extract_links(html: &str, base_url: &str) -> String {
    let mut links = Vec::new();
    let mut in_link = false;
    let mut current_href = String::new();
    let mut current_text = String::new();
    
    for line in html.lines() {
        if line.contains("<a ") || line.contains("<a>") {
            in_link = true;
            if let Some(start) = line.find("href=\"") {
                let rest = &line[start + 6..];
                if let Some(end) = rest.find("\"") {
                    current_href = rest[..end].to_string();
                }
            }
        }
        
        if in_link {
            let text: String = line
                .replace("<[^>]+>", "")
                .chars()
                .filter(|c| c.is_alphanumeric() || c.is_whitespace())
                .collect();
            current_text.push_str(&text);
        }
        
        if line.contains("</a>") {
            in_link = false;
            if !current_href.is_empty() {
                let full_url = if current_href.starts_with("http") {
                    current_href.clone()
                } else if current_href.starts_with("/") {
                    format!("{}{}", base_url.trim_end_matches('/'), current_href)
                } else {
                    format!("{}/{}", base_url.trim_end_matches('/'), current_href)
                };
                
                links.push(format!("- [{}] {}", current_text.trim(), full_url));
            }
            current_href.clear();
            current_text.clear();
        }
    }
    
    links.truncate(50);
    links.join("\n")
}

fn extract_images(html: &str, base_url: &str) -> String {
    let mut images = Vec::new();
    
    for line in html.lines() {
        if line.contains("<img") {
            let mut src = String::new();
            let mut alt = String::new();
            
            if let Some(start) = line.find("src=\"") {
                let rest = &line[start + 5..];
                if let Some(end) = rest.find("\"") {
                    src = rest[..end].to_string();
                }
            }
            
            if let Some(start) = line.find("alt=\"") {
                let rest = &line[start + 5..];
                if let Some(end) = rest.find("\"") {
                    alt = rest[..end].to_string();
                }
            }
            
            if !src.is_empty() {
                let full_url = if src.starts_with("http") {
                    src
                } else if src.starts_with("//") {
                    format!("https:{}", src)
                } else if src.starts_with("/") {
                    format!("{}{}", base_url.trim_end_matches('/'), src)
                } else {
                    format!("{}/{}", base_url.trim_end_matches('/'), src)
                };
                
                images.push(format!("- {} [{}]", full_url, alt));
            }
        }
    }
    
    images.truncate(30);
    images.join("\n")
}

pub struct WebSearchTool;

impl ToolHandler for WebSearchTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "web_search".to_string(),
                description: "使用搜索引擎搜索网页信息".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "query": { 
                            "type": "string", 
                            "description": "搜索关键词" 
                        },
                        "engine": {
                            "type": "string",
                            "enum": ["google", "bing", "baidu"],
                            "description": "搜索引擎",
                            "default": "bing"
                        },
                        "count": {
                            "type": "integer",
                            "description": "返回结果数量",
                            "default": 5
                        }
                    },
                    "required": ["query"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let query = args["query"].as_str().unwrap_or("").to_string();
        let engine = args["engine"].as_str().unwrap_or("bing").to_string();
        let count = args["count"].as_u64().unwrap_or(5) as usize;
        
        Box::pin(async move {
            if query.is_empty() {
                return Err(CactusError::Tool("缺少搜索关键词".into()));
            }
            
            let search_url = match engine.as_str() {
                "google" => format!("https://www.google.com/search?q={}", 
                    urlencoding::encode(&query)),
                "bing" => format!("https://www.bing.com/search?q={}", 
                    urlencoding::encode(&query)),
                "baidu" => format!("https://www.baidu.com/s?wd={}", 
                    urlencoding::encode(&query)),
                _ => format!("https://www.bing.com/search?q={}", 
                    urlencoding::encode(&query)),
            };
            
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(30))
                .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36")
                .build()
                .map_err(|e| CactusError::Http(e.to_string()))?;
            
            let response = client.get(&search_url)
                .send()
                .await
                .map_err(|e| CactusError::Http(format!("搜索请求失败: {}", e)))?;
            
            let html = response.text()
                .await
                .map_err(|e| CactusError::Http(format!("读取失败: {}", e)))?;
            
            let results = parse_search_results(&html, &engine, count);
            
            Ok(format!("搜索结果 ({}):\n\n{}", query, results))
        })
    }
}

fn parse_search_results(html: &str, _engine: &str, count: usize) -> String {
    let mut results = Vec::new();
    
    for line in html.lines() {
        if line.contains("<a ") && line.contains("href=\"http") {
            if let Some(start) = line.find("href=\"") {
                let rest = &line[start + 6..];
                if let Some(end) = rest.find("\"") {
                    let url = &rest[..end];
                    if url.starts_with("http") && !url.contains("bing.com") && !url.contains("google.com") && !url.contains("baidu.com") {
                        let text: String = line
                            .replace("<[^>]+>", "")
                            .chars()
                            .take(100)
                            .collect();
                        
                        if !text.trim().is_empty() {
                            results.push(format!("{}. [{}]({})", results.len() + 1, text.trim(), url));
                        }
                    }
                }
            }
        }
        
        if results.len() >= count {
            break;
        }
    }
    
    if results.is_empty() {
        "未找到相关结果".to_string()
    } else {
        results.join("\n\n")
    }
}

pub struct WebApiTool;

impl ToolHandler for WebApiTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "web_api".to_string(),
                description: "调用Web API接口".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "url": { 
                            "type": "string", 
                            "description": "API URL" 
                        },
                        "method": {
                            "type": "string",
                            "enum": ["GET", "POST", "PUT", "DELETE"],
                            "description": "HTTP方法",
                            "default": "GET"
                        },
                        "headers": {
                            "type": "object",
                            "description": "请求头（可选）"
                        },
                        "body": {
                            "type": "string",
                            "description": "请求体（POST/PUT时使用）"
                        }
                    },
                    "required": ["url"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let url = args["url"].as_str().unwrap_or("").to_string();
        let method = args["method"].as_str().unwrap_or("GET").to_string();
        let body = args["body"].as_str().map(|s| s.to_string());
        
        Box::pin(async move {
            if url.is_empty() {
                return Err(CactusError::Tool("缺少URL参数".into()));
            }
            
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(30))
                .build()
                .map_err(|e| CactusError::Http(e.to_string()))?;
            
            let mut request = match method.as_str() {
                "POST" => client.post(&url),
                "PUT" => client.put(&url),
                "DELETE" => client.delete(&url),
                _ => client.get(&url),
            };
            
            if let Some(headers) = args.get("headers") {
                if let Some(obj) = headers.as_object() {
                    for (key, value) in obj {
                        if let Some(v) = value.as_str() {
                            request = request.header(key, v);
                        }
                    }
                }
            }
            
            if let Some(b) = body {
                request = request.body(b);
            }
            
            let response = request
                .send()
                .await
                .map_err(|e| CactusError::Http(format!("请求失败: {}", e)))?;
            
            let status = response.status();
            let text = response.text()
                .await
                .map_err(|e| CactusError::Http(format!("读取失败: {}", e)))?;
            
            Ok(format!("状态码: {}\n\n{}", status, text))
        })
    }
}

pub struct WebScrapeTool;

impl ToolHandler for WebScrapeTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "web_scrape".to_string(),
                description: "批量抓取多个页面的内容".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "urls": { 
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "要抓取的URL列表" 
                        },
                        "concurrent": {
                            "type": "integer",
                            "description": "并发数量",
                            "default": 3
                        }
                    },
                    "required": ["urls"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let urls: Vec<String> = args["urls"]
            .as_array()
            .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_default();
        
        Box::pin(async move {
            if urls.is_empty() {
                return Err(CactusError::Tool("缺少URL列表".into()));
            }
            
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(30))
                .user_agent("Mozilla/5.0")
                .build()
                .map_err(|e| CactusError::Http(e.to_string()))?;
            
            let mut results = Vec::new();
            
            for url in urls.iter().take(10) {
                match client.get(url).send().await {
                    Ok(response) => {
                        if let Ok(text) = response.text().await {
                            let content: String = text
                                .replace("<[^>]+>", " ")
                                .split_whitespace()
                                .take(200)
                                .collect::<Vec<_>>()
                                .join(" ");
                            results.push(format!("## {}\n{}\n", url, content));
                        }
                    }
                    Err(e) => {
                        results.push(format!("## {}\n错误: {}\n", url, e));
                    }
                }
            }
            
            Ok(results.join("\n"))
        })
    }
}
