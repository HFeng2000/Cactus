use crate::{CactusError, Result, ToolDefinition, FunctionDefinition};
use super::registry::{ToolHandler, Sandbox};
use super::browser_manager::get_browser_manager;
use serde_json::json;
use std::pin::Pin;
use std::future::Future;
use std::sync::Arc;

pub struct BrowserFetchTool;

impl ToolHandler for BrowserFetchTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "browser_fetch".to_string(),
                description: "使用浏览器获取网页内容，支持JavaScript渲染，适用于SPA单页应用和实时通讯技术".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "url": { 
                            "type": "string", 
                            "description": "要获取的网页URL" 
                        },
                        "wait_time": {
                            "type": "integer",
                            "description": "等待JavaScript渲染的时间（毫秒）",
                            "default": 2000
                        },
                        "extract": {
                            "type": "string",
                            "enum": ["text", "html", "links"],
                            "description": "提取内容类型",
                            "default": "text"
                        },
                        "profile": {
                            "type": "string",
                            "description": "浏览器配置文件名称，用于保持会话状态",
                            "default": "default"
                        }
                    },
                    "required": ["url"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let url = args["url"].as_str().unwrap_or("").to_string();
        let wait_time = args["wait_time"].as_u64().unwrap_or(2000) as u64;
        let extract = args["extract"].as_str().unwrap_or("text").to_string();
        let profile = args["profile"].as_str().unwrap_or("default").to_string();
        
        Box::pin(async move {
            if url.is_empty() {
                return Err(CactusError::Tool("缺少URL参数".into()));
            }
            
            let result = tokio::task::spawn_blocking(move || {
                render_page_with_chrome(&url, wait_time, &extract, &profile)
            }).await
                .map_err(|e| CactusError::Tool(format!("任务执行失败: {}", e)))??;
            
            Ok(result)
        })
    }
}

fn render_page_with_chrome(url: &str, wait_ms: u64, extract: &str, profile: &str) -> Result<String> {
    let manager = get_browser_manager();
    let browser = manager.get_or_create(profile)?;
    let browser = browser.lock().unwrap();
    
    // 获取现有标签页
    let tabs = browser.get_tabs();
    let tabs_guard = tabs.lock().unwrap();
    
    eprintln!("📊 [调试] 当前标签页数量: {}", tabs_guard.len());
    
    let tab = if tabs_guard.is_empty() {
        // 如果没有标签页，创建新的
        eprintln!("🆕 [调试] 创建新标签页: {}", url);
        drop(tabs_guard);
        browser.new_tab()
            .map_err(|e| CactusError::Tool(format!("创建标签页失败: {}", e)))?
    } else {
        // 复用第一个标签页
        eprintln!("🔄 [调试] 复用现有标签页，当前URL: {}", tabs_guard[0].get_url());
        Arc::clone(&tabs_guard[0])
    };
    // tabs_guard在这里已经不在作用域内了（要么被drop，要么离开作用域）
    
    // 检查是否需要导航到新URL
    let current_url = tab.get_url();
    
    if current_url != url {
        eprintln!("🌐 [调试] 导航到新URL: {} -> {}", current_url, url);
        tab.navigate_to(url)
            .map_err(|e| CactusError::Tool(format!("导航失败: {}", e)))?;
        
        // 等待页面加载完成
        tab.wait_until_navigated()
            .map_err(|e| CactusError::Tool(format!("等待导航失败: {}", e)))?;
    } else {
        eprintln!("✅ [调试] URL匹配，直接使用当前页面");
    }
    
    // 额外等待JavaScript渲染
    std::thread::sleep(std::time::Duration::from_millis(wait_ms));
    
    let result = match extract {
        "html" => {
            tab.get_content()
                .map_err(|e| CactusError::Tool(format!("获取内容失败: {}", e)))?
        }
        "links" => {
            let script = r#"
                Array.from(document.querySelectorAll('a[href]'))
                    .map(a => ({ text: a.innerText.trim(), href: a.href }))
                    .filter(l => l.href && !l.href.startsWith('javascript:'))
                    .slice(0, 50)
                    .map(l => `- [${l.text}](${l.href})`)
                    .join('\n')
            "#;
            let result = tab.evaluate(script, false)
                .map_err(|e| CactusError::Tool(format!("执行脚本失败: {}", e)))?;
            result.value.unwrap_or_default().as_str().unwrap_or("无法提取链接").to_string()
        }
        _ => {
            let script = r#"
                document.body.innerText
                    .replace(/\s+/g, ' ')
                    .trim()
            "#;
            let result = tab.evaluate(script, false)
                .map_err(|e| CactusError::Tool(format!("执行脚本失败: {}", e)))?;
            result.value.unwrap_or_default().as_str().unwrap_or("").chars().take(5000).collect()
        }
    };
    
    // 不关闭浏览器，保持实例
    // drop(tab);
    // drop(browser);
    
    Ok(result)
}

pub struct BrowserSnapshotTool;

impl ToolHandler for BrowserSnapshotTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "browser_snapshot".to_string(),
                description: "获取页面快照，包括页面结构、可交互元素等信息".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "url": { 
                            "type": "string", 
                            "description": "要获取快照的网页URL" 
                        },
                        "wait_time": {
                            "type": "integer",
                            "description": "等待渲染时间（毫秒）",
                            "default": 2000
                        }
                    },
                    "required": ["url"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let url = args["url"].as_str().unwrap_or("").to_string();
        let wait_time = args["wait_time"].as_u64().unwrap_or(2000) as u64;
        
        Box::pin(async move {
            if url.is_empty() {
                return Err(CactusError::Tool("缺少URL参数".into()));
            }
            
            let result = tokio::task::spawn_blocking(move || {
                get_page_snapshot(&url, wait_time)
            }).await
                .map_err(|e| CactusError::Tool(format!("任务执行失败: {}", e)))??;
            
            Ok(result)
        })
    }
}

fn get_page_snapshot(url: &str, wait_ms: u64) -> Result<String> {
    let manager = get_browser_manager();
    let browser = manager.get_or_create("default")?;
    let browser = browser.lock().unwrap();
    
    let tab = browser.new_tab()
        .map_err(|e| CactusError::Tool(format!("创建标签页失败: {}", e)))?;
    
    tab.navigate_to(url)
        .map_err(|e| CactusError::Tool(format!("导航失败: {}", e)))?;
    
    tab.wait_until_navigated()
        .map_err(|e| CactusError::Tool(format!("等待导航失败: {}", e)))?;
    
    std::thread::sleep(std::time::Duration::from_millis(wait_ms));
    
    let script = r#"
        (function() {
            const info = {
                title: document.title,
                url: window.location.href,
                headings: Array.from(document.querySelectorAll('h1,h2,h3')).map(h => ({
                    tag: h.tagName,
                    text: h.innerText.trim().slice(0, 100)
                })).slice(0, 20),
                links: Array.from(document.querySelectorAll('a[href]')).map(a => ({
                    text: a.innerText.trim().slice(0, 50),
                    href: a.href
                })).filter(l => l.text && l.href).slice(0, 30),
                buttons: Array.from(document.querySelectorAll('button')).map(b => ({
                    text: b.innerText.trim().slice(0, 50)
                })).slice(0, 20)
            };
            return JSON.stringify(info, null, 2);
        })()
    "#;
    
    let result = tab.evaluate(script, false)
        .map_err(|e| CactusError::Tool(format!("获取快照失败: {}", e)))?;
    
    let binding = result.value.unwrap_or_default();
    let snapshot = binding.as_str().unwrap_or("无法获取快照");
    
    // 不关闭浏览器，保持实例
    // drop(tab);
    // drop(browser);
    
    Ok(format!("## 页面快照\n\n```json\n{}\n```", snapshot))
}

pub struct BrowserActTool;

impl ToolHandler for BrowserActTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "browser_act".to_string(),
                description: "在网页上执行交互操作（点击、输入、滚动等）".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "url": { 
                            "type": "string", 
                            "description": "网页URL" 
                        },
                        "action": {
                            "type": "string",
                            "enum": ["click", "type", "scroll"],
                            "description": "操作类型"
                        },
                        "selector": {
                            "type": "string",
                            "description": "目标元素选择器"
                        },
                        "value": {
                            "type": "string",
                            "description": "输入值（type操作时使用）"
                        }
                    },
                    "required": ["url", "action"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let url = args["url"].as_str().unwrap_or("").to_string();
        let action = args["action"].as_str().unwrap_or("").to_string();
        let selector = args["selector"].as_str().map(|s| s.to_string());
        let value = args["value"].as_str().map(|s| s.to_string());
        
        Box::pin(async move {
            if url.is_empty() {
                return Err(CactusError::Tool("缺少URL参数".into()));
            }
            
            let result = tokio::task::spawn_blocking(move || {
                perform_browser_action(&url, &action, selector.as_deref(), value.as_deref())
            }).await
                .map_err(|e| CactusError::Tool(format!("任务执行失败: {}", e)))??;
            
            Ok(result)
        })
    }
}

fn perform_browser_action(url: &str, action: &str, selector: Option<&str>, value: Option<&str>) -> Result<String> {
    let manager = get_browser_manager();
    let browser = manager.get_or_create("default")?;
    let browser = browser.lock().unwrap();
    
    let tab = browser.new_tab()
        .map_err(|e| CactusError::Tool(format!("创建标签页失败: {}", e)))?;
    
    tab.navigate_to(url)
        .map_err(|e| CactusError::Tool(format!("导航失败: {}", e)))?;
    
    tab.wait_until_navigated()
        .map_err(|e| CactusError::Tool(format!("等待导航失败: {}", e)))?;
    
    std::thread::sleep(std::time::Duration::from_millis(1000));
    
    match action {
        "click" => {
            if let Some(sel) = selector {
                let script = format!(
                    r#"
                    (function() {{
                        const el = document.querySelector('{}');
                        if (el) {{
                            el.click();
                            return '点击成功';
                        }}
                        return '未找到元素';
                    }})()
                    "#,
                    sel
                );
                let result = tab.evaluate(&script, false)
                    .map_err(|e| CactusError::Tool(format!("执行脚本失败: {}", e)))?;
                let msg = result.value.unwrap_or_default().as_str().unwrap_or("执行完成").to_string();
                Ok(msg)
            } else {
                Err(CactusError::Tool("点击操作需要selector参数".into()))
            }
        }
        "type" => {
            if let (Some(sel), Some(val)) = (selector, value) {
                let script = format!(
                    r#"
                    (function() {{
                        const el = document.querySelector('{}');
                        if (el) {{
                            el.value = '{}';
                            el.dispatchEvent(new Event('input', {{ bubbles: true }}));
                            return '输入成功';
                        }}
                        return '未找到元素';
                    }})()
                    "#,
                    sel, val
                );
                let result = tab.evaluate(&script, false)
                    .map_err(|e| CactusError::Tool(format!("执行脚本失败: {}", e)))?;
                let msg = result.value.unwrap_or_default().as_str().unwrap_or("执行完成").to_string();
                Ok(msg)
            } else {
                Err(CactusError::Tool("输入操作需要selector和value参数".into()))
            }
        }
        "scroll" => {
            let script = "window.scrollTo(0, document.body.scrollHeight)";
            tab.evaluate(script, false)
                .map_err(|e| CactusError::Tool(format!("滚动失败: {}", e)))?;
            Ok("滚动成功".to_string())
        }
        _ => Err(CactusError::Tool(format!("未知操作: {}", action)))
    }
}

pub struct BrowserCloseTool;

impl ToolHandler for BrowserCloseTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "browser_close".to_string(),
                description: "关闭浏览器实例，当任务完成不再需要浏览器时使用".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "profile": {
                            "type": "string",
                            "description": "要关闭的浏览器配置文件名称，默认为'default'",
                            "default": "default"
                        },
                        "close_all": {
                            "type": "boolean",
                            "description": "是否关闭所有浏览器实例",
                            "default": false
                        }
                    }
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let profile = args["profile"].as_str().unwrap_or("default").to_string();
        let close_all = args["close_all"].as_bool().unwrap_or(false);
        
        Box::pin(async move {
            let manager = get_browser_manager();
            
            if close_all {
                manager.close_all()?;
                Ok("✅ 已关闭所有浏览器实例".to_string())
            } else {
                manager.close(&profile)?;
                Ok(format!("✅ 已关闭浏览器实例: {}", profile))
            }
        })
    }
}
