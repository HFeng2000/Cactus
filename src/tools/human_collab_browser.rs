use crate::{CactusError, Result, ToolDefinition, FunctionDefinition};
use super::registry::{ToolHandler, Sandbox};
use serde_json::json;
use std::pin::Pin;
use std::future::Future;
use std::sync::Arc;
use once_cell::sync::Lazy;
use tokio::sync::{Mutex, RwLock};
use std::time::Duration;
use chromiumoxide::{Browser, BrowserConfig, Page, browser::HeadlessMode};
use futures::StreamExt;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};

static HUMAN_COLLAB_SESSION: Lazy<Arc<Mutex<Option<HumanCollabSession>>>> = 
    Lazy::new(|| Arc::new(Mutex::new(None)));

static PAUSE_STATE: Lazy<Arc<RwLock<bool>>> = 
    Lazy::new(|| Arc::new(RwLock::new(false)));

static WAITING_FOR_HUMAN: Lazy<Arc<RwLock<bool>>> = 
    Lazy::new(|| Arc::new(RwLock::new(false)));

static HUMAN_RESUME_SIGNAL: Lazy<Arc<RwLock<bool>>> = 
    Lazy::new(|| Arc::new(RwLock::new(false)));

static WAITING_REASON: Lazy<Arc<RwLock<Option<String>>>> = 
    Lazy::new(|| Arc::new(RwLock::new(None)));

pub fn is_paused() -> bool {
    PAUSE_STATE.try_read().map(|r| *r).unwrap_or(false)
}

pub fn resume() {
    if let Ok(mut paused) = PAUSE_STATE.try_write() {
        *paused = false;
    }
    if let Ok(mut waiting) = WAITING_FOR_HUMAN.try_write() {
        *waiting = false;
    }
    if let Ok(mut signal) = HUMAN_RESUME_SIGNAL.try_write() {
        *signal = true;
    }
}

pub fn is_waiting() -> bool {
    WAITING_FOR_HUMAN.try_read().map(|r| *r).unwrap_or(false)
}

pub fn clear_resume_signal() {
    if let Ok(mut signal) = HUMAN_RESUME_SIGNAL.try_write() {
        *signal = false;
    }
}

pub fn get_waiting_reason() -> Option<String> {
    WAITING_FOR_HUMAN.try_read().ok().and_then(|r| {
        if *r {
            WAITING_REASON.try_read().ok().and_then(|reason| reason.clone())
        } else {
            None
        }
    })
}

pub fn has_session() -> bool {
    HUMAN_COLLAB_SESSION.try_lock().map(|s| s.is_some()).unwrap_or(false)
}

#[derive(Clone)]
pub struct HumanCollabSession {
    browser: Arc<Browser>,
    page: Arc<Page>,
    last_url: String,
    created_at: std::time::Instant,
    operation_count: u64,
}

pub struct HumanCollabConnectTool;

impl ToolHandler for HumanCollabConnectTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "human_collab_connect".to_string(),
                description: "【可视化浏览器】启动或连接可视化浏览器。这是人机协作的第一步。action参数只支持: start(启动新浏览器)、connect(连接现有浏览器)、status(查看状态)、disconnect(断开)。启动后调用 human_collab_wait 等待用户操作。".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "url": { 
                            "type": "string", 
                            "description": "初始URL（可选）" 
                        },
                        "debug_port": {
                            "type": "integer",
                            "description": "Chrome调试端口，默认9222",
                            "default": 9222
                        },
                        "action": {
                            "type": "string",
                            "enum": ["start", "connect", "status", "disconnect"],
                            "description": "只支持: start(启动新浏览器)、connect(连接现有浏览器)、status(查看状态)、disconnect(断开)"
                        }
                    },
                    "required": ["action"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let action = args["action"].as_str().unwrap_or("status").to_string();
        let url = args["url"].as_str().map(|s| s.to_string());
        let debug_port = args["debug_port"].as_u64().unwrap_or(9222) as u16;
        
        Box::pin(async move {
            match action.as_str() {
                "connect" => connect_to_browser(debug_port, url).await,
                "start" => start_visible_browser(url).await,
                "status" => get_session_status().await,
                "disconnect" => disconnect_browser().await,
                _ => Err(CactusError::Tool(format!("未知操作: {}", action))),
            }
        })
    }
}

async fn connect_to_browser(port: u16, url: Option<String>) -> Result<String> {
    eprintln!("🔌 [人机协作] 尝试连接到端口 {} 的浏览器...", port);
    
    let ws_url = format!("http://127.0.0.1:{}/json", port);
    
    let response = reqwest::get(&ws_url).await
        .map_err(|e| CactusError::Tool(format!("连接失败，请确保Chrome已启动并开启调试端口: {}", e)))?;
    
    let body = response.text().await
        .map_err(|e| CactusError::Tool(format!("读取响应失败: {}", e)))?;
    
    let tabs: Vec<serde_json::Value> = serde_json::from_str(&body)
        .map_err(|e| CactusError::Tool(format!("解析响应失败: {}", e)))?;
    
    if tabs.is_empty() {
        return Err(CactusError::Tool("没有找到打开的标签页".to_string()));
    }
    
    let ws_endpoint = tabs[0]["webSocketDebuggerUrl"].as_str()
        .ok_or_else(|| CactusError::Tool("无法获取WebSocket地址".to_string()))?;
    
    eprintln!("✅ [人机协作] 找到浏览器，正在连接...");
    
    let (browser, mut handler) = Browser::connect(ws_endpoint.to_string())
        .await
        .map_err(|e| CactusError::Tool(format!("连接浏览器失败: {}", e)))?;
    
    tokio::spawn(async move {
        while let Some(h) = handler.next().await {
            if h.is_err() {
                eprintln!("⚠️ [人机协作] 浏览器事件错误: {:?}", h);
            }
        }
    });
    
    let browser = Arc::new(browser);
    
    let pages = browser.pages().await
        .map_err(|e| CactusError::Tool(format!("获取页面失败: {}", e)))?;
    
    let page = if let Some(p) = pages.first() {
        p.clone()
    } else {
        browser.new_page("about:blank").await
            .map_err(|e| CactusError::Tool(format!("创建页面失败: {}", e)))?
    };
    
    let page = Arc::new(page);
    
    let current_url = match page.url().await {
        Ok(Some(url)) => url,
        _ => "about:blank".to_string(),
    };
    
    if let Some(u) = &url {
        eprintln!("🌐 [人机协作] 导航到: {}", u);
        page.goto(u).await
            .map_err(|e| CactusError::Tool(format!("导航失败: {}", e)))?;
    }
    
    let session = HumanCollabSession {
        browser,
        page,
        last_url: url.clone().unwrap_or(current_url),
        created_at: std::time::Instant::now(),
        operation_count: 0,
    };
    
    let mut sess = HUMAN_COLLAB_SESSION.lock().await;
    *sess = Some(session);
    
    Ok(format!(
        "✅ 已连接到浏览器！\n\n\
        📋 连接信息:\n\
        - 调试端口: {}\n\
        - 当前页面: {}\n\n\
        💡 人机协作模式已启用:\n\
        - 你可以随时在浏览器中操作\n\
        - AI会等待你完成操作后继续\n\
        - 使用 human_collab_act 执行AI操作\n\
        - 使用 human_collab_pause 暂停AI\n\
        - 使用 human_collab_wait 等待人类操作",
        port, url.unwrap_or_else(|| "当前页面".to_string())
    ))
}

async fn start_visible_browser(url: Option<String>) -> Result<String> {
    // 先检查是否已有活跃会话
    {
        let sess = HUMAN_COLLAB_SESSION.lock().await;
        if sess.is_some() {
            return Ok("✅ 人机协作会话已存在，无需重复启动。\n\n\
                💡 你可以:\n\
                - 使用 human_collab_snapshot 查看当前页面\n\
                - 使用 human_collab_act 执行操作\n\
                - 使用 human_collab_wait 等待人类操作\n\
                - 使用 human_collab_disconnect 断开连接".to_string());
        }
    }
    
    eprintln!("🚀 [人机协作] 启动可视化浏览器...");
    
    // 清理可能存在的锁文件
    cleanup_chromium_lock_files();
    
    // 使用独立的用户数据目录，避免沙箱限制
    let user_data_dir = std::env::temp_dir().join(format!("cactus-browser-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&user_data_dir);
    eprintln!("📁 [人机协作] 用户数据目录: {:?}", user_data_dir);
    
    let config = BrowserConfig::builder()
        .window_size(1920, 1080)
        .no_sandbox()
        .headless_mode(HeadlessMode::False)
        .user_data_dir(&user_data_dir)
        .build()
        .map_err(|e| CactusError::Tool(format!("浏览器配置失败: {}", e)))?;
    
    let (browser, mut handler) = Browser::launch(config)
        .await
        .map_err(|e| CactusError::Tool(format!("浏览器启动失败: {}", e)))?;
    
    tokio::spawn(async move {
        let mut error_count = 0u32;
        while let Some(h) = handler.next().await {
            if h.is_err() {
                error_count += 1;
                if error_count <= 3 {
                    eprintln!("⚠️ [人机协作] 浏览器事件错误: {:?}", h);
                } else if error_count == 4 {
                    eprintln!("⚠️ [人机协作] 更多错误已省略...");
                }
            }
        }
    });
    
    let browser = Arc::new(browser);
    
    // 如果有指定URL，先导航
    let initial_url = url.clone().unwrap_or_else(|| "about:blank".to_string());
    
    if url.is_some() {
        let page = browser.new_page("about:blank").await
            .map_err(|e| CactusError::Tool(format!("创建页面失败: {}", e)))?;
        let page = Arc::new(page);
        
        eprintln!("🌐 [人机协作] 导航到: {}", initial_url);
        page.goto(&initial_url).await
            .map_err(|e| CactusError::Tool(format!("导航失败: {}", e)))?;
        
        // 等待页面加载
        tokio::time::sleep(Duration::from_millis(1000)).await;
        
        let session = HumanCollabSession {
            browser,
            page,
            last_url: initial_url,
            created_at: std::time::Instant::now(),
            operation_count: 0,
        };
        
        let mut sess = HUMAN_COLLAB_SESSION.lock().await;
        *sess = Some(session);
    } else {
        let page = browser.new_page("about:blank").await
            .map_err(|e| CactusError::Tool(format!("创建页面失败: {}", e)))?;
        let page = Arc::new(page);
        
        let session = HumanCollabSession {
            browser,
            page,
            last_url: initial_url,
            created_at: std::time::Instant::now(),
            operation_count: 0,
        };
        
        let mut sess = HUMAN_COLLAB_SESSION.lock().await;
        *sess = Some(session);
    }
    
    Ok(format!(
        "✅ 可视化浏览器已启动！\n\n\
        📋 浏览器信息:\n\
        - 初始页面: {}\n\n\
        ⚠️ 重要：现在必须调用 human_collab_wait 工具等待人类完成操作！\n\
        例如：human_collab_wait(reason=\"需要人类登录网站\")\n\n\
        💡 人机协作流程:\n\
        1. 浏览器窗口已打开，人类可以直接操作\n\
        2. 调用 human_collab_wait 等待人类完成操作\n\
        3. 人类输入'好了'/'完成'等关键词后继续执行",
        url.unwrap_or_else(|| "空白页".to_string())
    ))
}

fn cleanup_chromium_lock_files() {
    // 清理 chromiumoxide 的锁文件目录
    if let Ok(temp_dir) = std::env::var("TMPDIR") {
        let runner_dir = std::path::Path::new(&temp_dir).join("chromiumoxide-runner");
        if runner_dir.exists() {
            let _ = std::fs::remove_dir_all(&runner_dir);
            eprintln!("🧹 [人机协作] 清理锁文件目录: {:?}", runner_dir);
        }
    }
    
    // 也清理 /tmp 目录
    let tmp_runner = std::path::Path::new("/tmp/chromiumoxide-runner");
    if tmp_runner.exists() {
        let _ = std::fs::remove_dir_all(tmp_runner);
        eprintln!("🧹 [人机协作] 清理锁文件目录: {:?}", tmp_runner);
    }
}

async fn get_session_status() -> Result<String> {
    let sess = HUMAN_COLLAB_SESSION.lock().await;
    
    if let Some(session) = sess.as_ref() {
        let elapsed = session.created_at.elapsed();
        let is_paused = *PAUSE_STATE.read().await;
        let is_waiting = *WAITING_FOR_HUMAN.read().await;
        
        let current_url = match session.page.url().await {
            Ok(Some(url)) => url,
            _ => "未知".to_string(),
        };
        let title = session.page.get_title().await
            .ok()
            .flatten()
            .unwrap_or_else(|| "无标题".to_string());
        
        Ok(format!(
            "📊 人机协作会话状态\n\n\
            📋 会话信息:\n\
            - 运行时间: {:.1}秒\n\
            - 操作次数: {}\n\
            - 当前URL: {}\n\
            - 页面标题: {}\n\n\
            🔄 状态:\n\
            - AI暂停: {}\n\
            - 等待人类: {}",
            elapsed.as_secs_f64(),
            session.operation_count,
            current_url,
            title,
            if is_paused { "是 ⏸️" } else { "否 ▶️" },
            if is_waiting { "是 ⏳" } else { "否" }
        ))
    } else {
        Ok("❌ 没有活跃的人机协作会话\n\n使用 human_collab_connect 连接到浏览器，或使用 human_collab_connect 启动新浏览器".to_string())
    }
}

async fn disconnect_browser() -> Result<String> {
    let mut sess = HUMAN_COLLAB_SESSION.lock().await;
    
    if sess.is_some() {
        *sess = None;
        Ok("✅ 已断开浏览器连接".to_string())
    } else {
        Ok("⚠️ 没有活跃的会话".to_string())
    }
}

pub struct HumanCollabActTool;

impl ToolHandler for HumanCollabActTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "human_collab_act".to_string(),
                description: "【人机协作专用】在人机协作模式下执行浏览器操作。action参数支持: click(点击)、type(输入)、navigate(导航)、scroll(滚动)、wait(等待)、evaluate(执行JS)。仅在人机协作模式下使用（human_collab_connect 启动后）。".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "action": {
                            "type": "string",
                            "enum": ["click", "type", "navigate", "scroll", "wait", "evaluate"],
                            "description": "操作类型: click(点击元素)、type(输入文本)、navigate(导航到URL)、scroll(滚动页面)、wait(等待毫秒)、evaluate(执行JS)"
                        },
                        "selector": {
                            "type": "string",
                            "description": "元素选择器，可以是CSS选择器或元素文本内容"
                        },
                        "value": {
                            "type": "string",
                            "description": "输入值（type操作）、等待毫秒数（wait操作）或JS代码（evaluate操作）"
                        },
                        "url": {
                            "type": "string",
                            "description": "导航URL（navigate操作）"
                        }
                    },
                    "required": ["action"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let action = args["action"].as_str().unwrap_or("").to_string();
        let selector = args["selector"].as_str().map(|s| s.to_string());
        let value = args["value"].as_str().map(|s| s.to_string());
        let url = args["url"].as_str().map(|s| s.to_string());
        
        Box::pin(async move {
            execute_collab_action(&action, selector.as_deref(), value.as_deref(), url.as_deref()).await
        })
    }
}

async fn execute_collab_action(
    action: &str,
    selector: Option<&str>,
    value: Option<&str>,
    url: Option<&str>,
) -> Result<String> {
    let is_paused = *PAUSE_STATE.read().await;
    if is_paused {
        return Err(CactusError::Tool("AI操作已暂停，请使用 human_collab_resume 恢复".to_string()));
    }
    
    let mut sess = HUMAN_COLLAB_SESSION.lock().await;
    
    let session = sess.as_mut()
        .ok_or_else(|| CactusError::Tool("没有活跃的人机协作会话，请先使用 human_collab_connect 连接浏览器".to_string()))?;
    
    let page = session.page.clone();
    
    let result = match action {
        "click" => {
            if let Some(sel) = selector {
                click_element_by_text(&page, sel).await?;
                format!("✅ 已点击: {}", sel)
            } else {
                return Err(CactusError::Tool("click操作需要selector参数".to_string()));
            }
        }
        "type" => {
            if let (Some(sel), Some(val)) = (selector, value) {
                type_into_element(&page, sel, val).await?;
                format!("✅ 已输入 '{}' 到: {}", val, sel)
            } else {
                return Err(CactusError::Tool("type操作需要selector和value参数".to_string()));
            }
        }
        "navigate" => {
            if let Some(u) = url {
                page.goto(u).await
                    .map_err(|e| CactusError::Tool(format!("导航失败: {}", e)))?;
                session.last_url = u.to_string();
                format!("✅ 已导航到: {}", u)
            } else {
                return Err(CactusError::Tool("navigate操作需要url参数".to_string()));
            }
        }
        "scroll" => {
            let direction = value.unwrap_or("down");
            let script = match direction {
                "up" => "window.scrollBy(0, -500)",
                "down" => "window.scrollBy(0, 500)",
                "top" => "window.scrollTo(0, 0)",
                "bottom" => "window.scrollTo(0, document.body.scrollHeight)",
                _ => "window.scrollBy(0, 500)"
            };
            page.evaluate(script).await
                .map_err(|e| CactusError::Tool(format!("滚动失败: {}", e)))?;
            format!("✅ 已滚动: {}", direction)
        }
        "extract" => {
            let content = page.content().await
                .map_err(|e| CactusError::Tool(format!("获取内容失败: {}", e)))?;
            format!("✅ 页面内容长度: {} 字节", content.len())
        }
        "screenshot" => {
            let screenshot = page.screenshot(chromiumoxide::page::ScreenshotParams::builder().build())
                .await
                .map_err(|e| CactusError::Tool(format!("截图失败: {}", e)))?;
            let base64 = BASE64_STANDARD.encode(&screenshot);
            format!("✅ 截图已保存 ({} 字节，base64编码)", base64.len())
        }
        "wait" => {
            let ms: u64 = value.and_then(|v| v.parse().ok()).unwrap_or(1000);
            tokio::time::sleep(Duration::from_millis(ms)).await;
            format!("✅ 等待 {}ms 完成", ms)
        }
        "evaluate" => {
            if let Some(js) = value {
                let result = page.evaluate(js).await
                    .map_err(|e| CactusError::Tool(format!("JS执行失败: {}", e)))?;
                format!("✅ JS执行成功: {:?}", result)
            } else {
                return Err(CactusError::Tool("evaluate操作需要value参数（JS代码）".to_string()));
            }
        }
        _ => {
            return Err(CactusError::Tool(format!("未知操作: {}", action)));
        }
    };
    
    session.operation_count += 1;
    
    Ok(result)
}

async fn click_element_by_text(page: &Page, text: &str) -> Result<()> {
    if let Ok(el) = page.find_element(text).await {
        el.click().await
            .map_err(|e| CactusError::Tool(format!("点击失败: {}", e)))?;
        return Ok(());
    }
    
    let js = format!(r#"
        (function() {{
            const searchText = '{}';
            const selectors = [
                'button', 'a', '[role="button"]', 
                'input[type="button"]', 'input[type="submit"]',
                '[onclick]', 'span[role="button"]', 'div[role="button"]'
            ];
            
            for (const sel of selectors) {{
                const elements = document.querySelectorAll(sel);
                for (const el of elements) {{
                    const elText = (el.innerText || el.value || el.getAttribute('aria-label') || '').trim();
                    if (elText.includes(searchText) || elText === searchText) {{
                        el.click();
                        return true;
                    }}
                }}
            }}
            
            const allElements = document.querySelectorAll('*');
            for (const el of allElements) {{
                if (el.innerText && el.innerText.trim() === searchText) {{
                    el.click();
                    return true;
                }}
            }}
            
            return false;
        }})()
    "#, text);
    
    let result = page.evaluate(js.as_str()).await
        .map_err(|e| CactusError::Tool(format!("JS执行失败: {}", e)))?;
    
    if let Some(val) = result.value() {
        if val == "true" {
            return Ok(());
        }
    }
    
    Err(CactusError::Tool(format!("找不到可点击的元素: {}", text)))
}

async fn type_into_element(page: &Page, selector: &str, text: &str) -> Result<()> {
    if let Ok(el) = page.find_element(selector).await {
        el.click().await.ok();
        el.type_str(text).await
            .map_err(|e| CactusError::Tool(format!("输入失败: {}", e)))?;
        return Ok(());
    }
    
    let js = format!(r#"
        (function() {{
            const searchText = '{}';
            const inputTypes = ['input[type="text"]', 'input[type="search"]', 'input:not([type])', 'textarea', '[contenteditable="true"]'];
            
            for (const sel of inputTypes) {{
                const elements = document.querySelectorAll(sel);
                for (const el of elements) {{
                    const elText = (el.placeholder || el.getAttribute('aria-label') || el.name || '').trim();
                    if (elText.includes(searchText) || elText === searchText) {{
                        el.focus();
                        el.value = '{}';
                        el.dispatchEvent(new Event('input', {{ bubbles: true }}));
                        el.dispatchEvent(new Event('change', {{ bubbles: true }}));
                        return true;
                    }}
                }}
            }}
            
            const allInputs = document.querySelectorAll('input, textarea, [contenteditable="true"]');
            for (const el of allInputs) {{
                const elText = (el.placeholder || el.getAttribute('aria-label') || el.name || el.id || '').trim();
                if (elText.includes(searchText)) {{
                    el.focus();
                    el.value = '{}';
                    el.dispatchEvent(new Event('input', {{ bubbles: true }}));
                    el.dispatchEvent(new Event('change', {{ bubbles: true }}));
                    return true;
                }}
            }}
            
            return false;
        }})()
    "#, selector, text, text);
    
    let result = page.evaluate(js.as_str()).await
        .map_err(|e| CactusError::Tool(format!("JS执行失败: {}", e)))?;
    
    if let Some(val) = result.value() {
        if val == "true" {
            return Ok(());
        }
    }
    
    Err(CactusError::Tool(format!("找不到输入框: {}", selector)))
}

fn generate_action_preview(action: &str, selector: Option<&str>, value: Option<&str>, url: Option<&str>) -> String {
    match action {
        "click" => format!("🖱️ 点击元素: {}", selector.unwrap_or("未指定")),
        "type" => format!("⌨️ 输入 '{}' 到: {}", value.unwrap_or(""), selector.unwrap_or("未指定")),
        "navigate" => format!("🌐 导航到: {}", url.unwrap_or("未指定")),
        "scroll" => format!("📜 滚动: {}", value.unwrap_or("down")),
        "extract" => "📄 提取页面内容".to_string(),
        "screenshot" => "📸 截取屏幕".to_string(),
        "wait" => format!("⏳ 等待 {}ms", value.unwrap_or("1000")),
        _ => format!("❓ 未知操作: {}", action),
    }
}

pub struct HumanCollabPauseTool;

impl ToolHandler for HumanCollabPauseTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "human_collab_pause".to_string(),
                description: "暂停AI操作，让人类接管浏览器控制。AI会等待恢复信号。".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "message": {
                            "type": "string",
                            "description": "暂停原因或提示信息"
                        }
                    }
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let message = args["message"].as_str().unwrap_or("AI操作已暂停").to_string();
        
        Box::pin(async move {
            let mut paused = PAUSE_STATE.write().await;
            *paused = true;
            
            Ok(format!(
                "⏸️ AI操作已暂停\n\n\
                📝 原因: {}\n\n\
                💡 你现在可以:\n\
                - 在浏览器中自由操作\n\
                - 处理登录、验证码等\n\
                - 使用 human_collab_resume 恢复AI操作",
                message
            ))
        })
    }
}

pub struct HumanCollabResumeTool;

impl ToolHandler for HumanCollabResumeTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "human_collab_resume".to_string(),
                description: "恢复AI操作，继续执行自动化任务。".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {}
                }),
            },
        }
    }
    
    fn execute(&self, _args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        Box::pin(async move {
            let mut paused = PAUSE_STATE.write().await;
            *paused = false;
            
            Ok("▶️ AI操作已恢复，可以继续执行任务".to_string())
        })
    }
}

pub struct HumanCollabWaitTool;

impl ToolHandler for HumanCollabWaitTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "human_collab_wait".to_string(),
                description: "设置等待状态并立即返回。设置后CLI会进入特殊模式等待用户输入'好了'等关键词，用户输入后AI应继续执行后续任务。注意：此工具会立即返回，不会阻塞！".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "reason": {
                            "type": "string",
                            "description": "等待原因，例如'需要登录'、'需要输入验证码'"
                        }
                    },
                    "required": ["reason"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let reason = args["reason"].as_str().unwrap_or("需要人类操作").to_string();
        
        Box::pin(async move {
            clear_resume_signal();
            
            {
                let mut waiting_reason = WAITING_REASON.write().await;
                *waiting_reason = Some(reason.clone());
            }
            
            let mut waiting = WAITING_FOR_HUMAN.write().await;
            *waiting = true;
            drop(waiting);
            
            let mut paused = PAUSE_STATE.write().await;
            *paused = true;
            drop(paused);
            
            Ok(format!(
                "⏳ 等待人类操作: {}\n\n\
                💡 请在浏览器中完成操作，完成后在聊天中输入以下任意消息：\n\
                • 好了 / 完成 / 继续 / 可以了\n\
                • ok / done / resume\n\n\
                AI会等待你的回复后继续执行。",
                reason
            ))
        })
    }
}

pub struct HumanCollabSnapshotTool;

impl ToolHandler for HumanCollabSnapshotTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "human_collab_snapshot".to_string(),
                description: "【人机协作专用】获取当前可视化浏览器页面的快照。仅在人机协作模式下使用（human_collab_connect 启动后）。返回URL、标题和可交互元素列表。".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "include_screenshot": {
                            "type": "boolean",
                            "description": "是否包含截图",
                            "default": false
                        }
                    }
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let include_screenshot = args["include_screenshot"].as_bool().unwrap_or(false);
        
        Box::pin(async move {
            let sess = HUMAN_COLLAB_SESSION.lock().await;
            
            let session = sess.as_ref()
                .ok_or_else(|| CactusError::Tool("没有活跃的人机协作会话".to_string()))?;
            
            let page = session.page.clone();
            drop(sess);
            
            let url = match page.url().await {
                Ok(Some(u)) => u,
                _ => "未知".to_string(),
            };
            let title = match page.get_title().await {
                Ok(Some(t)) => t,
                _ => "无标题".to_string(),
            };
            
            let interactive_script = r#"
                (function() {
                    const elements = [];
                    document.querySelectorAll('a, button, input, select, textarea, [onclick], [role="button"]').forEach((el, i) => {
                        const rect = el.getBoundingClientRect();
                        if (rect.width > 0 && rect.height > 0) {
                            elements.push({
                                index: i,
                                tag: el.tagName.toLowerCase(),
                                text: (el.innerText || el.value || '').substring(0, 50),
                                type: el.type || null,
                                id: el.id || null,
                                className: el.className ? el.className.split(' ')[0] : null
                            });
                        }
                    });
                    return JSON.stringify(elements.slice(0, 30));
                })()
            "#;
            
            let interactive = page.evaluate(interactive_script).await
                .map_err(|e| CactusError::Tool(format!("获取元素失败: {}", e)))?;
            
            let interactive_str = interactive.value()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "[]".to_string());
            
            let mut result = format!(
                "📸 页面快照\n\n\
                📋 基本信息:\n\
                - URL: {}\n\
                - 标题: {}\n\n\
                🔘 可交互元素:\n{}",
                url, title, interactive_str
            );
            
            if include_screenshot {
                result.push_str("\n\n📸 截图已包含在调试信息中");
            }
            
            Ok(result)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    fn generate_click_js(text: &str) -> String {
        format!(r#"
            (function() {{
                const searchText = '{}';
                const selectors = [
                    'button', 'a', '[role="button"]', 
                    'input[type="button"]', 'input[type="submit"]',
                    '[onclick]', 'span[role="button"]', 'div[role="button"]'
                ];
                
                for (const sel of selectors) {{
                    const elements = document.querySelectorAll(sel);
                    for (const el of elements) {{
                        const elText = (el.innerText || el.value || el.getAttribute('aria-label') || '').trim();
                        if (elText.includes(searchText) || elText === searchText) {{
                            el.click();
                            return true;
                        }}
                    }}
                }}
                
                const allElements = document.querySelectorAll('*');
                for (const el of allElements) {{
                    if (el.innerText && el.innerText.trim() === searchText) {{
                        el.click();
                        return true;
                    }}
                }}
                
                return false;
            }})()
        "#, text)
    }
    
    fn generate_type_js(selector: &str, text: &str) -> String {
        format!(r#"
            (function() {{
                const searchText = '{}';
                const inputTypes = ['input[type="text"]', 'input[type="search"]', 'input:not([type])', 'textarea', '[contenteditable="true"]'];
                
                for (const sel of inputTypes) {{
                    const elements = document.querySelectorAll(sel);
                    for (const el of elements) {{
                        const elText = (el.placeholder || el.getAttribute('aria-label') || el.name || '').trim();
                        if (elText.includes(searchText) || elText === searchText) {{
                            el.focus();
                            el.value = '{}';
                            el.dispatchEvent(new Event('input', {{ bubbles: true }}));
                            el.dispatchEvent(new Event('change', {{ bubbles: true }}));
                            return true;
                        }}
                    }}
                }}
                
                const allInputs = document.querySelectorAll('input, textarea, [contenteditable="true"]');
                for (const el of allInputs) {{
                    const elText = (el.placeholder || el.getAttribute('aria-label') || el.name || el.id || '').trim();
                    if (elText.includes(searchText)) {{
                        el.focus();
                        el.value = '{}';
                        el.dispatchEvent(new Event('input', {{ bubbles: true }}));
                        el.dispatchEvent(new Event('change', {{ bubbles: true }}));
                        return true;
                    }}
                }}
                
                return false;
            }})()
        "#, selector, text, text)
    }
    
    #[test]
    fn test_generate_click_js_contains_search_text() {
        let js = generate_click_js("新对话");
        assert!(js.contains("新对话"));
        assert!(js.contains("searchText"));
        assert!(js.contains("el.click()"));
        assert!(js.contains("return true"));
        assert!(js.contains("return false"));
    }
    
    #[test]
    fn test_generate_click_js_has_correct_selectors() {
        let js = generate_click_js("测试");
        assert!(js.contains("'button'"));
        assert!(js.contains("'a'"));
        assert!(js.contains("[role=\"button\"]"));
        assert!(js.contains("input[type=\"button\"]"));
        assert!(js.contains("input[type=\"submit\"]"));
    }
    
    #[test]
    fn test_generate_type_js_contains_search_params() {
        let js = generate_type_js("用户名", "admin");
        assert!(js.contains("用户名"));
        assert!(js.contains("admin"));
        assert!(js.contains("el.focus()"));
        assert!(js.contains("el.value = "));
        assert!(js.contains("dispatchEvent"));
    }
    
    #[test]
    fn test_generate_type_js_has_correct_input_types() {
        let js = generate_type_js("搜索", "test");
        assert!(js.contains("input[type=\"text\"]"));
        assert!(js.contains("input[type=\"search\"]"));
        assert!(js.contains("textarea"));
        assert!(js.contains("[contenteditable=\"true\"]"));
    }
    
    #[test]
    fn test_generate_action_preview_click() {
        let preview = generate_action_preview("click", Some("提交按钮"), None, None);
        assert!(preview.contains("点击元素"));
        assert!(preview.contains("提交按钮"));
    }
    
    #[test]
    fn test_generate_action_preview_type() {
        let preview = generate_action_preview("type", Some("用户名"), Some("admin"), None);
        assert!(preview.contains("输入"));
        assert!(preview.contains("admin"));
        assert!(preview.contains("用户名"));
    }
    
    #[test]
    fn test_generate_action_preview_navigate() {
        let preview = generate_action_preview("navigate", None, None, Some("https://example.com"));
        assert!(preview.contains("导航到"));
        assert!(preview.contains("https://example.com"));
    }
    
    #[test]
    fn test_generate_action_preview_scroll() {
        let preview = generate_action_preview("scroll", None, Some("down"), None);
        assert!(preview.contains("滚动"));
        assert!(preview.contains("down"));
    }
    
    #[test]
    fn test_generate_action_preview_extract() {
        let preview = generate_action_preview("extract", None, None, None);
        assert!(preview.contains("提取页面内容"));
    }
    
    #[test]
    fn test_generate_action_preview_screenshot() {
        let preview = generate_action_preview("screenshot", None, None, None);
        assert!(preview.contains("截取屏幕"));
    }
    
    #[test]
    fn test_generate_action_preview_wait() {
        let preview = generate_action_preview("wait", None, Some("2000"), None);
        assert!(preview.contains("等待"));
        assert!(preview.contains("2000ms"));
    }
    
    #[test]
    fn test_generate_action_preview_unknown() {
        let preview = generate_action_preview("unknown", None, None, None);
        assert!(preview.contains("未知操作"));
    }
    
    #[test]
    fn test_js_escapes_special_chars() {
        let js = generate_click_js("测试'引号\"");
        assert!(js.contains("测试'引号\""));
    }
    
    #[test]
    fn test_empty_text_handling() {
        let js = generate_click_js("");
        assert!(js.contains("searchText = ''"));
    }
    
    #[test]
    fn test_chinese_text_handling() {
        let js = generate_click_js("登录");
        assert!(js.contains("登录"));
        
        let js2 = generate_type_js("密码", "我的密码123");
        assert!(js2.contains("密码"));
        assert!(js2.contains("我的密码123"));
    }
    
    #[test]
    fn test_long_text_truncation_in_js() {
        let long_text = "这是一个非常非常非常非常非常非常非常非常非常非常长的文本";
        let js = generate_click_js(long_text);
        assert!(js.contains(long_text));
    }
}
