use crate::{CactusError, Result, ToolDefinition, FunctionDefinition};
use super::registry::{ToolHandler, Sandbox};
use super::browser_manager::{get_browser_manager, evaluate_js_async};
use serde_json::json;
use std::pin::Pin;
use std::future::Future;
use std::collections::HashMap;
use once_cell::sync::Lazy;
use tokio::sync::Mutex;
use std::time::Duration;

static PAGE_SNAPSHOTS: Lazy<Mutex<HashMap<String, String>>> = 
    Lazy::new(|| Mutex::new(HashMap::new()));

pub struct BrowserUseFetchTool;

impl ToolHandler for BrowserUseFetchTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "browser_use_fetch".to_string(),
                description: "【无头模式】使用无头浏览器自动获取网页内容，支持JavaScript渲染。注意：这是后台自动化工具，用户看不到浏览器窗口。如果需要用户看到浏览器并操作（如登录），请使用 human_collab_connect 工具。".to_string(),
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
                        "format": {
                            "type": "string",
                            "enum": ["yaml", "text", "html", "json"],
                            "description": "输出格式：yaml(无障碍树), text(纯文本), html(原始HTML), json(结构化数据)",
                            "default": "yaml"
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
        let format = args["format"].as_str().unwrap_or("yaml").to_string();
        let profile = args["profile"].as_str().unwrap_or("default").to_string();
        
        Box::pin(async move {
            if url.is_empty() {
                return Err(CactusError::Tool("缺少URL参数".into()));
            }
            
            fetch_page_with_accessibility(&url, wait_time, &format, &profile).await
        })
    }
}

async fn fetch_page_with_accessibility(url: &str, wait_ms: u64, format: &str, profile: &str) -> Result<String> {
    eprintln!("🌐 [调试] 开始获取页面: {}", url);
    eprintln!("⏱️ [调试] 等待时间: {}ms, 格式: {}, 配置: {}", wait_ms, format, profile);
    
    let manager = get_browser_manager();
    let page = manager.get_or_create_session(profile, url).await?;
    
    eprintln!("💤 [调试] 等待 {}ms 让JavaScript渲染...", wait_ms);
    tokio::time::sleep(Duration::from_millis(wait_ms)).await;
    
    eprintln!("📊 [调试] 提取内容，格式: {}", format);
    
    let result = match format {
        "yaml" => {
            let accessibility_script = r#"
                (function() {
                    function buildAccessibilityTree(element, refCounter) {
                        if (!element || element.nodeType !== 1) return null;
                        
                        const style = window.getComputedStyle(element);
                        if (style.display === 'none' || style.visibility === 'hidden') {
                            return null;
                        }
                        
                        const role = element.getAttribute('role') || getImplicitRole(element);
                        const name = element.getAttribute('aria-label') || 
                                    element.getAttribute('title') ||
                                    element.innerText?.trim().substring(0, 100) || '';
                        
                        const node = {
                            role: role || element.tagName.toLowerCase(),
                            name: name,
                            ref: 'e' + (refCounter.count++),
                            states: []
                        };
                        
                        if (element.disabled) node.states.push('disabled');
                        if (element.hidden) node.states.push('hidden');
                        if (element.getAttribute('tabindex') !== null) node.states.push('focusable');
                        if (element.checked) node.states.push('checked');
                        if (element.selected) node.states.push('selected');
                        
                        if (element.value) node.value = element.value.substring(0, 100);
                        if (element.placeholder) node.placeholder = element.placeholder;
                        
                        if (element.tagName === 'SELECT') {
                            const options = Array.from(element.options)
                                .map(o => o.text.trim())
                                .filter(t => t)
                                .slice(0, 10)
                                .join(', ');
                            if (options) node.options = options;
                        }
                        
                        const children = [];
                        for (const child of element.children) {
                            const childNode = buildAccessibilityTree(child, refCounter);
                            if (childNode) children.push(childNode);
                        }
                        if (children.length > 0) node.children = children;
                        
                        return node;
                    }
                    
                    function getImplicitRole(element) {
                        const tag = element.tagName.toLowerCase();
                        const roles = {
                            'a': 'link',
                            'button': 'button',
                            'input': element.type === 'checkbox' ? 'checkbox' : 
                                     element.type === 'radio' ? 'radio' :
                                     element.type === 'button' ? 'button' : 'textbox',
                            'select': 'combobox',
                            'textarea': 'textbox',
                            'img': 'img',
                            'h1': 'heading', 'h2': 'heading', 'h3': 'heading',
                            'ul': 'list', 'ol': 'list',
                            'li': 'listitem',
                            'table': 'table',
                            'tr': 'row',
                            'td': 'cell',
                            'th': 'columnheader',
                            'form': 'form',
                            'nav': 'navigation',
                            'main': 'main',
                            'header': 'banner',
                            'footer': 'contentinfo',
                            'article': 'article',
                            'section': 'region'
                        };
                        return roles[tag] || null;
                    }
                    
                    const tree = buildAccessibilityTree(document.body, { count: 0 });
                    return JSON.stringify(tree);
                })()
            "#;
            
            let result = evaluate_js_async(&page, accessibility_script).await?;
            
            let json_value: serde_json::Value = serde_json::from_str(&result)
                .unwrap_or(serde_json::Value::Null);
            
            let yaml = serde_yaml::to_string(&json_value)
                .unwrap_or_else(|_| "无法生成YAML".to_string());
            
            format!(
                "## 页面无障碍树 (YAML格式)\n\n```yaml\n{}\n```\n\n---\n\n💡 **提示**: \n\
                - 每个元素有一个 `ref` 标识符（如 e1, e2, e3）\n\
                - 使用 `browser_use_act` 工具与元素交互，传入 `ref_id` 参数\n\
                - 例如：点击按钮使用 `{{\"action\": \"click\", \"ref_id\": \"e5\"}}`\n\
                - 输入文本使用 `{{\"action\": \"type\", \"ref_id\": \"e3\", \"value\": \"文本内容\"}}`",
                yaml
            )
        }
        "text" => {
            let script = r#"
                document.body.innerText
                    .replace(/\s+/g, ' ')
                    .trim()
            "#;
            let result = evaluate_js_async(&page, script).await?;
            result.chars().take(5000).collect()
        }
        "html" => {
            page.content().await
                .map_err(|e| CactusError::Tool(format!("获取内容失败: {}", e)))?
        }
        "json" => {
            let script = r#"
                (function() {
                    return JSON.stringify({
                        title: document.title,
                        url: window.location.href,
                        meta: {
                            description: document.querySelector('meta[name="description"]')?.content || '',
                            keywords: document.querySelector('meta[name="keywords"]')?.content || ''
                        },
                        headings: Array.from(document.querySelectorAll('h1,h2,h3')).map(h => ({
                            tag: h.tagName,
                            text: h.innerText.trim().substring(0, 100)
                        })).slice(0, 20),
                        links: Array.from(document.querySelectorAll('a[href]')).map(a => ({
                            text: a.innerText.trim().substring(0, 50),
                            href: a.href
                        })).filter(l => l.text && l.href).slice(0, 30),
                        forms: Array.from(document.querySelectorAll('form')).map(f => ({
                            action: f.action,
                            method: f.method,
                            inputs: Array.from(f.querySelectorAll('input,select,textarea')).map(i => ({
                                name: i.name,
                                type: i.type || i.tagName.toLowerCase(),
                                placeholder: i.placeholder || ''
                            }))
                        }))
                    }, null, 2);
                })()
            "#;
            evaluate_js_async(&page, script).await?
        }
        _ => {
            return Err(CactusError::Tool(format!("不支持的格式: {}", format)));
        }
    };
    
    Ok(result)
}

pub struct BrowserUseSnapshotTool;

impl ToolHandler for BrowserUseSnapshotTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "browser_use_snapshot".to_string(),
                description: "【无头模式专用】获取页面快照，包括无障碍树结构、可交互元素等信息。注意：这是无头浏览器工具，用户看不到浏览器窗口。如果需要用户看到浏览器并操作，请使用 human_collab_snapshot 工具。".to_string(),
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
                        },
                        "compare": {
                            "type": "boolean",
                            "description": "是否与上次快照对比差异",
                            "default": false
                        },
                        "profile": {
                            "type": "string",
                            "description": "浏览器配置文件",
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
        let compare = args["compare"].as_bool().unwrap_or(false);
        let profile = args["profile"].as_str().unwrap_or("default").to_string();
        
        Box::pin(async move {
            if url.is_empty() {
                return Err(CactusError::Tool("缺少URL参数".into()));
            }
            
            get_page_snapshot_with_diff(&url, wait_time, compare, &profile).await
        })
    }
}

async fn get_page_snapshot_with_diff(url: &str, wait_ms: u64, compare: bool, profile: &str) -> Result<String> {
    let manager = get_browser_manager();
    let page = manager.get_or_create_session(profile, url).await?;
    
    tokio::time::sleep(Duration::from_millis(wait_ms)).await;
    
    let snapshot_script = r#"
        (function() {
            const info = {
                title: document.title,
                url: window.location.href,
                timestamp: new Date().toISOString(),
                viewport: {
                    width: window.innerWidth,
                    height: window.innerHeight
                },
                accessibility: buildAccessibilityTree(document.body, { count: 0 }),
                interactive: [],
                forms: []
            };
            
            function buildAccessibilityTree(element, refCounter) {
                if (!element || element.nodeType !== 1) return null;
                
                const style = window.getComputedStyle(element);
                if (style.display === 'none' || style.visibility === 'hidden') return null;
                
                const node = {
                    role: element.getAttribute('role') || element.tagName.toLowerCase(),
                    ref: 'e' + (refCounter.count++),
                    states: []
                };
                
                const name = element.getAttribute('aria-label') || 
                            element.getAttribute('title') ||
                            element.innerText?.trim().substring(0, 50) || '';
                if (name) node.name = name;
                
                if (element.disabled) node.states.push('disabled');
                if (element.getAttribute('tabindex') !== null) node.states.push('focusable');
                
                const children = [];
                for (const child of element.children) {
                    const childNode = buildAccessibilityTree(child, refCounter);
                    if (childNode) children.push(childNode);
                }
                if (children.length > 0) node.children = children;
                
                return node;
            }
            
            document.querySelectorAll('a, button, input, select, textarea, [onclick], [role="button"]').forEach((el, i) => {
                info.interactive.push({
                    ref: 'i' + i,
                    tag: el.tagName.toLowerCase(),
                    type: el.type || null,
                    text: el.innerText?.trim().substring(0, 50) || el.value?.substring(0, 50) || '',
                    selector: el.id ? '#' + el.id : 
                              el.className ? el.tagName.toLowerCase() + '.' + el.className.split(' ')[0] :
                              el.tagName.toLowerCase(),
                    disabled: el.disabled || false,
                    visible: el.offsetParent !== null
                });
            });
            
            document.querySelectorAll('form').forEach((form, fi) => {
                const formData = {
                    ref: 'form' + fi,
                    action: form.action,
                    method: form.method,
                    fields: []
                };
                
                form.querySelectorAll('input, select, textarea').forEach(input => {
                    formData.fields.push({
                        name: input.name,
                        type: input.type || input.tagName.toLowerCase(),
                        required: input.required,
                        placeholder: input.placeholder || ''
                    });
                });
                
                info.forms.push(formData);
            });
            
            return JSON.stringify(info, null, 2);
        })()
    "#;
    
    let current_snapshot = evaluate_js_async(&page, snapshot_script).await?;
    
    let output = if compare {
        let mut snapshots = PAGE_SNAPSHOTS.lock().await;
        let key = format!("{}:{}", profile, url);
        
        if let Some(previous) = snapshots.get(&key) {
            let diff_output = format!("## 快照差异\n\n旧快照长度: {} 字节\n新快照长度: {} 字节\n\n", 
                previous.len(), current_snapshot.len());
            
            snapshots.insert(key, current_snapshot.clone());
            
            format!("{}\n## 当前快照\n\n```json\n{}\n```", 
                diff_output, current_snapshot)
        } else {
            snapshots.insert(key.clone(), current_snapshot.clone());
            format!("## 首次快照\n\n```json\n{}\n```\n\n提示：下次调用时设置 compare=true 可对比差异", current_snapshot)
        }
    } else {
        let mut snapshots = PAGE_SNAPSHOTS.lock().await;
        let key = format!("{}:{}", profile, url);
        snapshots.insert(key, current_snapshot.clone());
        
        let json_value: serde_json::Value = serde_json::from_str(&current_snapshot)
            .unwrap_or(serde_json::Value::Null);
        
        let yaml = json_value.get("accessibility")
            .and_then(|a| serde_yaml::to_string(a).ok())
            .unwrap_or_else(|| "无法生成无障碍树".to_string());
        
        let title = json_value.get("title")
            .and_then(|t| t.as_str())
            .unwrap_or("");
        let snapshot_url = json_value.get("url")
            .and_then(|u| u.as_str())
            .unwrap_or("");
        
        let interactive = json_value.get("interactive")
            .and_then(|i| i.as_array())
            .map(|elements| {
                elements.iter()
                    .filter_map(|el| {
                        let ref_id = el.get("ref").and_then(|r| r.as_str()).unwrap_or("");
                        let tag = el.get("tag").and_then(|t| t.as_str()).unwrap_or("");
                        let text = el.get("text").and_then(|t| t.as_str()).unwrap_or("");
                        let disabled = el.get("disabled").and_then(|d| d.as_bool()).unwrap_or(false);
                        
                        Some(format!("- [{}] {} `{}` {}", 
                            ref_id, 
                            tag,
                            if text.is_empty() { "(无文本)" } else { text },
                            if disabled { "[已禁用]" } else { "" }
                        ))
                    })
                    .take(20)
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_else(|| "无".to_string());
        
        let forms = json_value.get("forms")
            .and_then(|f| f.as_array())
            .map(|forms| {
                if forms.is_empty() {
                    return "无".to_string();
                }
                
                forms.iter()
                    .filter_map(|form| {
                        let action = form.get("action").and_then(|a| a.as_str()).unwrap_or("");
                        let method = form.get("method").and_then(|m| m.as_str()).unwrap_or("GET");
                        let fields = form.get("fields")
                            .and_then(|f| f.as_array())
                            .map(|fs| {
                                fs.iter()
                                    .filter_map(|f| {
                                        let name = f.get("name").and_then(|n| n.as_str()).unwrap_or("");
                                        let typ = f.get("type").and_then(|t| t.as_str()).unwrap_or("");
                                        Some(format!("  - {} ({})", name, typ))
                                    })
                                    .collect::<Vec<_>>()
                                    .join("\n")
                            })
                            .unwrap_or_default();
                        
                        Some(format!("- 表单 [{}] {}\n{}", method, action, fields))
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_else(|| "无".to_string());
        
        format!("## 页面快照\n\n### 基本信息\n- 标题: {}\n- URL: {}\n\n### 无障碍树 (YAML)\n```yaml\n{}\n```\n\n### 可交互元素\n{}\n\n### 表单\n{}", 
            title, snapshot_url, yaml, interactive, forms
        )
    };
    
    Ok(output)
}

pub struct BrowserUseActTool;

impl ToolHandler for BrowserUseActTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "browser_use_act".to_string(),
                description: "在网页上执行交互操作（点击、输入、滚动、选择等），支持通过ref引用元素".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "url": { 
                            "type": "string", 
                            "description": "网页URL（可选，如果已打开页面可以不填）" 
                        },
                        "action": {
                            "type": "string",
                            "enum": ["click", "type", "scroll", "select", "hover", "wait"],
                            "description": "操作类型"
                        },
                        "ref_id": {
                            "type": "string",
                            "description": "元素引用ID（从snapshot获取，如e1, i2等）"
                        },
                        "selector": {
                            "type": "string",
                            "description": "CSS选择器（备选方案）"
                        },
                        "value": {
                            "type": "string",
                            "description": "输入值（type/select操作时使用）"
                        },
                        "wait_after": {
                            "type": "integer",
                            "description": "操作后等待时间（毫秒）",
                            "default": 1000
                        },
                        "profile": {
                            "type": "string",
                            "description": "浏览器配置文件",
                            "default": "default"
                        }
                    },
                    "required": ["action"]
                }),
            },
        }
    }
    
    fn execute(&self, args: serde_json::Value, _sandbox: &Sandbox) -> Pin<Box<dyn Future<Output = Result<String>> + Send>> {
        let url = args["url"].as_str().unwrap_or("").to_string();
        let action = args["action"].as_str().unwrap_or("").to_string();
        let ref_id = args["ref_id"].as_str().map(|s| s.to_string());
        let selector = args["selector"].as_str().map(|s| s.to_string());
        let value = args["value"].as_str().map(|s| s.to_string());
        let wait_after = args["wait_after"].as_u64().unwrap_or(1000) as u64;
        let profile = args["profile"].as_str().unwrap_or("default").to_string();
        
        Box::pin(async move {
            perform_browser_action(&url, &action, ref_id.as_deref(), selector.as_deref(), value.as_deref(), wait_after, &profile).await
        })
    }
}

async fn perform_browser_action(
    url: &str, 
    action: &str, 
    ref_id: Option<&str>, 
    selector: Option<&str>, 
    value: Option<&str>,
    wait_after: u64,
    profile: &str
) -> Result<String> {
    let manager = get_browser_manager();
    
    let page = if url.is_empty() {
        manager.get_existing_session(profile).await?
    } else {
        manager.get_or_create_session(profile, url).await?
    };
    
    let element_finder = if let Some(ref_val) = ref_id {
        format!(r#"
            (function() {{
                const refMap = {{}};
                document.querySelectorAll('a, button, input, select, textarea, [onclick], [role="button"]').forEach((el, i) => {{
                    refMap['i' + i] = el;
                    refMap['e' + i] = el;
                }});
                
                return refMap['{}'];
            }})()
        "#, ref_val)
    } else if let Some(sel) = selector {
        format!("document.querySelector('{}')", sel)
    } else {
        "null".to_string()
    };
    
    let result = match action {
        "click" => {
            let script = format!(r#"
                (function() {{
                    const el = {};
                    if (el) {{
                        el.scrollIntoView({{ behavior: 'smooth', block: 'center' }});
                        el.click();
                        return {{ success: true, message: '点击成功', tagName: el.tagName, text: el.innerText?.substring(0, 50) }};
                    }}
                    return {{ success: false, message: '未找到元素' }};
                }})()
            "#, element_finder);
            
            evaluate_js_async(&page, &script).await?
        }
        "type" => {
            if let Some(val) = value {
                let script = format!(r#"
                    (function() {{
                        const el = {};
                        if (el) {{
                            el.focus();
                            el.value = '{}';
                            el.dispatchEvent(new Event('input', {{ bubbles: true }}));
                            el.dispatchEvent(new Event('change', {{ bubbles: true }}));
                            return {{ success: true, message: '输入成功', value: el.value }};
                        }}
                        return {{ success: false, message: '未找到元素' }};
                    }})()
                "#, element_finder, val.replace('\'', "\\'"));
                
                evaluate_js_async(&page, &script).await?
            } else {
                return Err(CactusError::Tool("输入操作需要value参数".into()));
            }
        }
        "select" => {
            if let Some(val) = value {
                let script = format!(r#"
                    (function() {{
                        const el = {};
                        if (el && el.tagName === 'SELECT') {{
                            const option = Array.from(el.options).find(o => 
                                o.value === '{}' || o.text === '{}'
                            );
                            if (option) {{
                                el.value = option.value;
                                el.dispatchEvent(new Event('change', {{ bubbles: true }}));
                                return {{ success: true, message: '选择成功', value: option.text }};
                            }}
                            return {{ success: false, message: '未找到选项' }};
                        }}
                        return {{ success: false, message: '未找到下拉框' }};
                    }})()
                "#, element_finder, val.replace('\'', "\\'"), val.replace('\'', "\\'"));
                
                evaluate_js_async(&page, &script).await?
            } else {
                return Err(CactusError::Tool("选择操作需要value参数".into()));
            }
        }
        "scroll" => {
            let direction = value.unwrap_or("down");
            let script = match direction {
                "up" => "window.scrollBy(0, -window.innerHeight)",
                "down" => "window.scrollBy(0, window.innerHeight)",
                "top" => "window.scrollTo(0, 0)",
                "bottom" => "window.scrollTo(0, document.body.scrollHeight)",
                _ => "window.scrollBy(0, window.innerHeight)"
            };
            
            evaluate_js_async(&page, script).await?;
            
            r#"{"success": true, "message": "滚动成功"}"#.to_string()
        }
        "hover" => {
            let script = format!(r#"
                (function() {{
                    const el = {};
                    if (el) {{
                        el.scrollIntoView({{ behavior: 'smooth', block: 'center' }});
                        const event = new MouseEvent('mouseover', {{
                            bubbles: true,
                            cancelable: true,
                            view: window
                        }});
                        el.dispatchEvent(event);
                        return {{ success: true, message: '悬停成功' }};
                    }}
                    return {{ success: false, message: '未找到元素' }};
                }})()
            "#, element_finder);
            
            evaluate_js_async(&page, &script).await?
        }
        "wait" => {
            let wait_ms: u64 = value.and_then(|v| v.parse().ok()).unwrap_or(1000);
            tokio::time::sleep(Duration::from_millis(wait_ms)).await;
            r#"{"success": true, "message": "等待完成"}"#.to_string()
        }
        _ => {
            return Err(CactusError::Tool(format!("未知操作: {}", action)));
        }
    };
    
    tokio::time::sleep(Duration::from_millis(wait_after)).await;
    
    Ok(result)
}

pub struct BrowserUseCloseTool;

impl ToolHandler for BrowserUseCloseTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            tool_type: "function".to_string(),
            function: FunctionDefinition {
                name: "browser_use_close".to_string(),
                description: "关闭浏览器实例，当任务完成不再需要浏览器时使用".to_string(),
                parameters: json!({
                    "type": "object",
                    "properties": {
                        "profile": {
                            "type": "string",
                            "description": "要关闭的浏览器配置文件名称",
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
                manager.close_all().await?;
                PAGE_SNAPSHOTS.lock().await.clear();
                Ok("✅ 已关闭所有浏览器实例并清除快照缓存".to_string())
            } else {
                manager.close(&profile).await?;
                PAGE_SNAPSHOTS.lock().await.retain(|k, _| !k.starts_with(&format!("{}:", profile)));
                Ok(format!("✅ 已关闭浏览器实例: {} 并清除相关快照缓存", profile))
            }
        })
    }
}
