use crate::{CactusError, Result, ToolDefinition, FunctionDefinition};
use super::registry::{ToolHandler, Sandbox};
use super::http_client::HttpClient;
use serde_json::json;
use std::pin::Pin;
use std::future::Future;
use std::sync::Arc;
use once_cell::sync::Lazy;
use std::collections::HashMap;

static HTTP_CLIENT: Lazy<HttpClient> = once_cell::sync::Lazy::new(|| HttpClient::default());

static SEARCH_CACHE: Lazy<std::sync::Mutex<HashMap<String, (u64, Vec<SearchResult>)>>> = 
    Lazy::new(|| std::sync::Mutex::new(HashMap::new()));

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct SearchResult {
    title: String,
    url: String,
    snippet: String,
    source: String,
}

pub struct WebSearchV2Tool;

impl ToolHandler for WebSearchV2Tool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "web_search_v2".to_string(),
                description: "智能网络搜索工具，支持多搜索引擎、结果缓存、自动获取摘要".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "query": { 
                            "type": "string", 
                            "description": "搜索关键词" 
                        },
                        "engines": {
                            "type": "array",
                            "items": { "type": "string", "enum": ["google", "bing", "baidu", "duckduckgo"] },
                            "description": "搜索引擎列表（可多选）",
                            "default": ["bing"]
                        },
                        "count": {
                            "type": "integer",
                            "description": "返回结果数量",
                            "default": 5
                        },
                        "fetch_content": {
                            "type": "boolean",
                            "description": "是否获取结果页面的内容摘要",
                            "default": false
                        },
                        "use_cache": {
                            "type": "boolean",
                            "description": "是否使用缓存（5分钟内有效）",
                            "default": true
                        }
                    },
                    "required": ["query"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let query = args["query"].as_str().unwrap_or("").to_string();
        let engines: Vec<String> = args["engines"].as_array()
            .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_else(|| vec!["bing".to_string()]);
        let count = args["count"].as_u64().unwrap_or(5) as usize;
        let fetch_content = args["fetch_content"].as_bool().unwrap_or(false);
        let use_cache = args["use_cache"].as_bool().unwrap_or(true);
        
        Box::pin(async move {
            if query.is_empty() {
                return Err(CactusError::Tool("缺少搜索关键词".into()));
            }
            
            let cache_key = format!("{}:{:?}", query, engines);
            
            if use_cache {
                let cache = SEARCH_CACHE.lock().unwrap();
                if let Some((timestamp, results)) = cache.get(&cache_key) {
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs();
                    if now - timestamp < 300 {
                        return Ok(format_results(&query, results, count));
                    }
                }
            }
            
            let mut all_results = Vec::new();
            
            for engine in &engines {
                match search_with_engine(&query, engine, count).await {
                    Ok(results) => all_results.extend(results),
                    Err(e) => eprintln!("搜索 {} 失败: {}", engine, e),
                }
            }
            
            all_results.sort_by(|a, b| {
                let a_score = calculate_relevance_score(&a.title, &a.snippet, &query);
                let b_score = calculate_relevance_score(&b.title, &b.snippet, &query);
                b_score.cmp(&a_score)
            });
            
            all_results.dedup_by(|a, b| a.url == b.url);
            
            let mut results_to_return: Vec<SearchResult> = all_results.into_iter().take(count).collect();
            
            if fetch_content && !results_to_return.is_empty() {
                let client = HTTP_CLIENT.client();
                for result in &mut results_to_return {
                    if let Ok(content) = fetch_page_summary(&client, &result.url).await {
                        result.snippet = format!("{}\n\n[页面摘要] {}", result.snippet, content);
                    }
                }
            }
            
            {
                let mut cache = SEARCH_CACHE.lock().unwrap();
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs();
                cache.insert(cache_key, (now, results_to_return.clone()));
            }
            
            Ok(format_results(&query, &results_to_return, count))
        })
    }
}

async fn search_with_engine(query: &str, engine: &str, count: usize) -> Result<Vec<SearchResult>> {
    let search_url = match engine {
        "google" => format!("https://www.google.com/search?q={}", 
            urlencoding::encode(query)),
        "bing" => format!("https://www.bing.com/search?q={}", 
            urlencoding::encode(query)),
        "baidu" => format!("https://www.baidu.com/s?wd={}", 
            urlencoding::encode(query)),
        "duckduckgo" => format!("https://duckduckgo.com/html/?q={}", 
            urlencoding::encode(query)),
        _ => return Err(CactusError::Tool(format!("不支持的搜索引擎: {}", engine))),
    };
    
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
        .build()
        .map_err(|e| CactusError::Http(e.to_string()))?;
    
    let response = client.get(&search_url)
        .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
        .header("Accept-Language", "zh-CN,zh;q=0.9,en;q=0.8")
        .send()
        .await
        .map_err(|e| CactusError::Http(format!("搜索请求失败: {}", e)))?;
    
    let html = response.text()
        .await
        .map_err(|e| CactusError::Http(format!("读取失败: {}", e)))?;
    
    let results = parse_search_results(&html, engine, count);
    
    Ok(results)
}

fn parse_search_results(html: &str, engine: &str, count: usize) -> Vec<SearchResult> {
    let mut results = Vec::new();
    
    match engine {
        "bing" => {
            for line in html.lines() {
                if line.contains("<li class=\"b_algo\"") || line.contains("class=\"b_algo\"") {
                    let title = extract_text_between(&line, "<h2>", "</h2>")
                        .or_else(|| extract_text_between(&line, "<a", "</a>"));
                    
                    let url = extract_href(&line);
                    
                    let snippet = extract_text_between(&line, "<p>", "</p>")
                        .or_else(|| extract_text_between(&line, "<span class=\"news_dt\">", "</span>"))
                        .unwrap_or_default();
                    
                    if let (Some(t), Some(u)) = (title, url) {
                        if !u.contains("bing.com") && !u.is_empty() {
                            results.push(SearchResult {
                                title: clean_html(&t),
                                url: u,
                                snippet: clean_html(&snippet),
                                source: "bing".to_string(),
                            });
                        }
                    }
                }
                
                if results.len() >= count { break; }
            }
        }
        "google" => {
            for line in html.lines() {
                if line.contains("<div class=\"g\"") || line.contains("data-hveid") {
                    let title = extract_text_between(&line, "<h3", "</h3>");
                    let url = extract_href(&line);
                    let snippet = extract_text_between(&line, "<div class=\"VwiC3b", "</div>")
                        .or_else(|| extract_text_between(&line, "<span class=\"st\"", "</span>"))
                        .unwrap_or_default();
                    
                    if let (Some(t), Some(u)) = (title, url) {
                        if !u.contains("google.com") && !u.is_empty() {
                            results.push(SearchResult {
                                title: clean_html(&t),
                                url: u,
                                snippet: clean_html(&snippet),
                                source: "google".to_string(),
                            });
                        }
                    }
                }
                
                if results.len() >= count { break; }
            }
        }
        "baidu" => {
            for line in html.lines() {
                if line.contains("class=\"result\"") || line.contains("class=\"c-container\"") {
                    let title = extract_text_between(&line, "<h3", "</h3>")
                        .or_else(|| extract_text_between(&line, "<a", "</a>"));
                    let url = extract_href(&line);
                    let snippet = extract_text_between(&line, "class=\"c-abstract\"", "</div>")
                        .or_else(|| extract_text_between(&line, "class=\"content-right\"", "</div>"))
                        .unwrap_or_default();
                    
                    if let (Some(t), Some(u)) = (title, url) {
                        if !u.contains("baidu.com") && !u.is_empty() {
                            results.push(SearchResult {
                                title: clean_html(&t),
                                url: u,
                                snippet: clean_html(&snippet),
                                source: "baidu".to_string(),
                            });
                        }
                    }
                }
                
                if results.len() >= count { break; }
            }
        }
        "duckduckgo" => {
            for line in html.lines() {
                if line.contains("class=\"result__a\"") {
                    let title = extract_text_between(&line, "class=\"result__a\"", "</a>");
                    let url = extract_href(&line);
                    let snippet = extract_text_between(&line, "class=\"result__snippet\"", "</a>")
                        .unwrap_or_default();
                    
                    if let (Some(t), Some(u)) = (title, url) {
                        if !u.is_empty() {
                            results.push(SearchResult {
                                title: clean_html(&t),
                                url: u,
                                snippet: clean_html(&snippet),
                                source: "duckduckgo".to_string(),
                            });
                        }
                    }
                }
                
                if results.len() >= count { break; }
            }
        }
        _ => {}
    }
    
    results
}

fn extract_text_between(html: &str, start: &str, end: &str) -> Option<String> {
    let start_idx = html.find(start)?;
    let rest = &html[start_idx + start.len()..];
    
    if let Some(end_idx) = rest.find(end) {
        let text = &rest[..end_idx];
        return Some(text.to_string());
    }
    
    if let Some(gt_idx) = rest.find('>') {
        let text = &rest[gt_idx + 1..];
        if let Some(end_idx) = text.find(end) {
            return Some(text[..end_idx].to_string());
        }
    }
    
    None
}

fn extract_href(html: &str) -> Option<String> {
    if let Some(start) = html.find("href=\"") {
        let rest = &html[start + 6..];
        if let Some(end) = rest.find("\"") {
            let url = &rest[..end];
            if url.starts_with("http") {
                return Some(url.to_string());
            }
        }
    }
    None
}

fn clean_html(s: &str) -> String {
    s.replace("<[^>]+>", "")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string()
}

fn calculate_relevance_score(title: &str, snippet: &str, query: &str) -> i32 {
    let mut score = 0;
    let query_lower = query.to_lowercase();
    let title_lower = title.to_lowercase();
    let snippet_lower = snippet.to_lowercase();
    
    for word in query_lower.split_whitespace() {
        if title_lower.contains(word) {
            score += 10;
        }
        if snippet_lower.contains(word) {
            score += 3;
        }
    }
    
    if title_lower.contains(&query_lower) {
        score += 20;
    }
    
    score
}

async fn fetch_page_summary(client: &Arc<reqwest::Client>, url: &str) -> Result<String> {
    let response = client.get(url)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| CactusError::Http(format!("获取页面失败: {}", e)))?;
    
    let html = response.text()
        .await
        .map_err(|e| CactusError::Http(format!("读取页面失败: {}", e)))?;
    
    let mut summary = String::new();
    
    if let Some(title_start) = html.find("<title>") {
        if let Some(title_end) = html.find("</title>") {
            let title = &html[title_start + 7..title_end];
            summary.push_str(&format!("标题: {}", clean_html(title)));
        }
    }
    
    if let Some(meta_start) = html.find("name=\"description\"") {
        if let Some(content_start) = html[meta_start..].find("content=\"") {
            let rest = &html[meta_start + content_start + 9..];
            if let Some(content_end) = rest.find("\"") {
                let desc = &rest[..content_end];
                if !desc.is_empty() {
                    summary.push_str(&format!("\n描述: {}", clean_html(desc)));
                }
            }
        }
    }
    
    let text_content: String = html
        .replace("<script[^>]*>.*?</script>", "")
        .replace("<style[^>]*>.*?</style>", "")
        .replace("<[^>]+>", " ")
        .split_whitespace()
        .take(100)
        .collect::<Vec<_>>()
        .join(" ");
    
    if !text_content.is_empty() {
        summary.push_str(&format!("\n内容预览: {}...", text_content.chars().take(200).collect::<String>()));
    }
    
    Ok(summary)
}

fn format_results(query: &str, results: &[SearchResult], count: usize) -> String {
    let mut output = Vec::new();
    
    output.push(format!("# 搜索结果: {}\n", query));
    output.push(format!("找到 {} 条结果（显示前 {} 条）\n", results.len(), count.min(results.len())));
    output.push("---\n".to_string());
    
    for (i, result) in results.iter().take(count).enumerate() {
        output.push(format!("\n## {}. {}\n", i + 1, result.title));
        output.push(format!("**URL**: {}\n", result.url));
        output.push(format!("**来源**: {}\n", result.source));
        if !result.snippet.is_empty() {
            output.push(format!("**摘要**: {}\n", result.snippet));
        }
    }
    
    output.join("")
}

pub struct WebFetchV2Tool;

impl ToolHandler for WebFetchV2Tool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "web_fetch_v2".to_string(),
                description: "智能网页获取工具，支持内容提取、结构化解析、Markdown转换".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "url": { 
                            "type": "string", 
                            "description": "要获取的网页URL" 
                        },
                        "extract": { 
                            "type": "string", 
                            "enum": ["markdown", "text", "links", "images", "article", "json"],
                            "description": "提取模式：markdown(Markdown格式), text(纯文本), links(链接), images(图片), article(文章提取), json(结构化)",
                            "default": "markdown"
                        },
                        "selector": {
                            "type": "string",
                            "description": "CSS选择器，提取特定区域"
                        },
                        "max_length": {
                            "type": "integer",
                            "description": "最大内容长度（字符）",
                            "default": 10000
                        }
                    },
                    "required": ["url"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let url = args["url"].as_str().unwrap_or("").to_string();
        let extract = args["extract"].as_str().unwrap_or("markdown").to_string();
        let selector = args["selector"].as_str().map(|s| s.to_string());
        let max_length = args["max_length"].as_u64().unwrap_or(10000) as usize;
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
                "markdown" => html_to_markdown(&html, selector.as_deref(), max_length),
                "text" => extract_plain_text(&html, max_length),
                "links" => extract_all_links(&html, &url),
                "images" => extract_all_images(&html, &url),
                "article" => extract_article(&html, max_length),
                "json" => extract_structured(&html, &url),
                _ => extract_plain_text(&html, max_length),
            };
            
            Ok(result)
        })
    }
}

fn html_to_markdown(html: &str, selector: Option<&str>, max_length: usize) -> String {
    let mut markdown = String::new();
    
    if let Some(title_start) = html.find("<title>") {
        if let Some(title_end) = html.find("</title>") {
            let title = &html[title_start + 7..title_end];
            markdown.push_str(&format!("# {}\n\n", clean_html(title)));
        }
    }
    
    if let Some(meta_start) = html.find("name=\"description\"") {
        if let Some(content_start) = html[meta_start..].find("content=\"") {
            let rest = &html[meta_start + content_start + 9..];
            if let Some(content_end) = rest.find("\"") {
                let desc = &rest[..content_end];
                if !desc.is_empty() {
                    markdown.push_str(&format!("> {}\n\n", clean_html(desc)));
                }
            }
        }
    }
    
    let content = if let Some(sel) = selector {
        html.find(&format!("class=\"{}\"", sel))
            .or_else(|| html.find(&format!("id=\"{}\"", sel)))
            .map(|idx| {
                let start = html[..idx].rfind('<').unwrap_or(0);
                let end = html[idx..].find("</div>").map(|e| idx + e + 6).unwrap_or(html.len());
                html[start..end].to_string()
            })
            .unwrap_or_else(|| html.to_string())
    } else {
        html.to_string()
    };
    
    let mut in_h1 = false;
    let mut in_h2 = false;
    let mut in_h3 = false;
    let mut in_p = false;
    let mut in_list = false;
    let mut in_link = false;
    let mut link_href = String::new();
    let mut link_text = String::new();
    
    for line in content.lines() {
        let line_lower = line.to_lowercase();
        
        if line_lower.contains("<h1") { in_h1 = true; }
        if line_lower.contains("</h1>") { 
            in_h1 = false;
            markdown.push('\n');
        }
        
        if line_lower.contains("<h2") { in_h2 = true; markdown.push_str("## "); }
        if line_lower.contains("</h2>") { 
            in_h2 = false;
            markdown.push('\n');
        }
        
        if line_lower.contains("<h3") { in_h3 = true; markdown.push_str("### "); }
        if line_lower.contains("</h3>") { 
            in_h3 = false;
            markdown.push('\n');
        }
        
        if line_lower.contains("<p") { in_p = true; }
        if line_lower.contains("</p>") { 
            in_p = false;
            markdown.push_str("\n\n");
        }
        
        if line_lower.contains("<li") { in_list = true; markdown.push_str("- "); }
        if line_lower.contains("</li>") { 
            in_list = false;
            markdown.push('\n');
        }
        
        if line_lower.contains("<a ") {
            in_link = true;
            if let Some(start) = line.find("href=\"") {
                let rest = &line[start + 6..];
                if let Some(end) = rest.find("\"") {
                    link_href = rest[..end].to_string();
                }
            }
        }
        if line_lower.contains("</a>") { 
            in_link = false;
            if !link_href.is_empty() && !link_text.is_empty() {
                markdown.push_str(&format!("[{}]({})", link_text, link_href));
            }
            link_href.clear();
            link_text.clear();
        }
        
        if line_lower.contains("<code>") { markdown.push('`'); }
        if line_lower.contains("</code>") { markdown.push('`'); }
        if line_lower.contains("<strong>") || line_lower.contains("<b>") { markdown.push_str("**"); }
        if line_lower.contains("</strong>") || line_lower.contains("</b>") { markdown.push_str("**"); }
        if line_lower.contains("<em>") || line_lower.contains("<i>") { markdown.push('*'); }
        if line_lower.contains("</em>") || line_lower.contains("</i>") { markdown.push('*'); }
        
        if in_h1 || in_h2 || in_h3 || in_p || in_list {
            let text = clean_html(line);
            if !text.is_empty() {
                if in_link {
                    link_text.push_str(&text);
                } else {
                    markdown.push_str(&text);
                    markdown.push(' ');
                }
            }
        }
    }
    
    markdown.chars().take(max_length).collect()
}

fn extract_plain_text(html: &str, max_length: usize) -> String {
    html.replace("<script[^>]*>.*?</script>", "")
        .replace("<style[^>]*>.*?</style>", "")
        .replace("<[^>]+>", " ")
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max_length)
        .collect()
}

fn extract_all_links(html: &str, base_url: &str) -> String {
    let mut links = Vec::new();
    
    for line in html.lines() {
        if line.contains("<a ") && line.contains("href=") {
            let mut href = String::new();
            let mut text = String::new();
            
            if let Some(start) = line.find("href=\"") {
                let rest = &line[start + 6..];
                if let Some(end) = rest.find("\"") {
                    href = rest[..end].to_string();
                }
            }
            
            if let Some(start) = line.find(">") {
                let rest = &line[start + 1..];
                if let Some(end) = rest.find("</a>") {
                    text = clean_html(&rest[..end]);
                }
            }
            
            if !href.is_empty() && href.starts_with("http") {
                links.push(format!("- [{}]({})", if text.is_empty() { &href } else { &text }, href));
            }
        }
    }
    
    links.truncate(50);
    format!("# 链接列表\n\n{}", links.join("\n"))
}

fn extract_all_images(html: &str, base_url: &str) -> String {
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
                let full_url = if src.starts_with("//") {
                    format!("https:{}", src)
                } else if src.starts_with("/") {
                    format!("{}{}", base_url.trim_end_matches('/'), src)
                } else {
                    src
                };
                
                images.push(format!("- ![{}]({})", alt, full_url));
            }
        }
    }
    
    images.truncate(30);
    format!("# 图片列表\n\n{}", images.join("\n"))
}

fn extract_article(html: &str, max_length: usize) -> String {
    let mut article = String::new();
    
    if let Some(title_start) = html.find("<h1") {
        if let Some(gt) = html[title_start..].find(">") {
            let rest = &html[title_start + gt + 1..];
            if let Some(end) = rest.find("</h1>") {
                article.push_str(&format!("# {}\n\n", clean_html(&rest[..end])));
            }
        }
    }
    
    for tag in &["article", "main", "div class=\"content\"", "div class=\"post\""] {
        if let Some(start) = html.find(tag) {
            let rest = &html[start..];
            if let Some(end) = rest.find("</article>")
                .or_else(|| rest.find("</main>"))
                .or_else(|| rest.find("</div>"))
            {
                let content = &rest[..end];
                
                for line in content.lines() {
                    if line.contains("<p>") {
                        if let Some(p_start) = line.find("<p>") {
                            let rest = &line[p_start + 3..];
                            if let Some(p_end) = rest.find("</p>") {
                                article.push_str(&clean_html(&rest[..p_end]));
                                article.push_str("\n\n");
                            }
                        }
                    }
                }
                break;
            }
        }
    }
    
    if article.is_empty() {
        return extract_plain_text(html, max_length);
    }
    
    article.chars().take(max_length).collect()
}

fn extract_structured(html: &str, base_url: &str) -> String {
    let mut structured = serde_json::json!({
        "title": "",
        "description": "",
        "url": base_url,
        "headings": [],
        "links": [],
        "images": [],
        "paragraphs": []
    });
    
    if let Some(title_start) = html.find("<title>") {
        if let Some(title_end) = html.find("</title>") {
            structured["title"] = serde_json::json!(clean_html(&html[title_start + 7..title_end]));
        }
    }
    
    if let Some(meta_start) = html.find("name=\"description\"") {
        if let Some(content_start) = html[meta_start..].find("content=\"") {
            let rest = &html[meta_start + content_start + 9..];
            if let Some(content_end) = rest.find("\"") {
                structured["description"] = serde_json::json!(clean_html(&rest[..content_end]));
            }
        }
    }
    
    let headings: Vec<_> = html.lines()
        .filter(|l| l.contains("<h1") || l.contains("<h2") || l.contains("<h3"))
        .filter_map(|l| {
            let tag = if l.contains("<h1") { "h1" } else if l.contains("<h2") { "h2" } else { "h3" };
            let start = l.find(">")?;
            let end = l.find(&format!("</{}>", tag))?;
            Some(serde_json::json!({
                "level": tag,
                "text": clean_html(&l[start + 1..end])
            }))
        })
        .take(20)
        .collect();
    structured["headings"] = serde_json::json!(headings);
    
    serde_json::to_string_pretty(&structured).unwrap_or_else(|_| "{}".to_string())
}
