use chromiumoxide::{Browser, BrowserConfig, Page, browser::HeadlessMode};
use std::sync::Arc;
use std::collections::HashMap;
use once_cell::sync::Lazy;
use tokio::sync::Mutex;
use futures::StreamExt;

pub struct BrowserSession {
    browser: Arc<Browser>,
    page: Arc<Page>,
    last_url: String,
}

pub struct BrowserManager {
    sessions: Arc<Mutex<HashMap<String, BrowserSession>>>,
}

impl BrowserManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
        }
    }
    
    fn cleanup_lock_files() {
        // 清理 chromiumoxide 的整个运行目录
        if let Ok(temp_dir) = std::env::var("TMPDIR") {
            let runner_dir = std::path::Path::new(&temp_dir).join("chromiumoxide-runner");
            if runner_dir.exists() {
                let _ = std::fs::remove_dir_all(&runner_dir);
                eprintln!("🧹 [调试] 清理运行目录: {:?}", runner_dir);
            }
        }
        
        // 也清理 /tmp 目录
        let tmp_runner = std::path::Path::new("/tmp/chromiumoxide-runner");
        if tmp_runner.exists() {
            let _ = std::fs::remove_dir_all(tmp_runner);
            eprintln!("🧹 [调试] 清理运行目录: {:?}", tmp_runner);
        }
    }
    
    async fn create_browser(&self) -> crate::Result<Browser> {
        // 先清理可能存在的锁文件
        Self::cleanup_lock_files();
        
        let headless = std::env::var("CACTUS_BROWSER_HEADLESS")
            .unwrap_or_else(|_| "true".to_string())
            .parse()
            .unwrap_or(true);
        
        eprintln!("🌐 [调试] 浏览器模式: {}", if headless { "无头" } else { "显示窗口" });
        
        let mut config = BrowserConfig::builder()
            .window_size(1920, 1080)
            .no_sandbox();
        
        if headless {
            config = config.headless_mode(HeadlessMode::New);
        }
        
        let config = config.build()
            .map_err(|e| {
                eprintln!("❌ [调试] 浏览器配置失败: {}", e);
                crate::CactusError::Tool(format!("浏览器配置失败: {}", e))
            })?;
        
        eprintln!("⏳ [调试] 正在启动浏览器...");
        let start = std::time::Instant::now();
        
        let (browser, mut handler) = Browser::launch(config)
            .await
            .map_err(|e| {
                eprintln!("❌ [调试] 浏览器启动失败: {}", e);
                crate::CactusError::Tool(format!("浏览器启动失败: {}", e))
            })?;
        
        eprintln!("✅ [调试] 浏览器启动成功，耗时: {:?}", start.elapsed());
        
        // 在后台处理浏览器事件
        tokio::spawn(async move {
            while let Some(h) = handler.next().await {
                if h.is_err() {
                    eprintln!("⚠️ [调试] 浏览器事件错误: {:?}", h);
                }
            }
        });
        
        Ok(browser)
    }
    
    async fn check_page_alive(page: &Arc<Page>) -> bool {
        match page.evaluate("1+1").await {
            Ok(_) => true,
            Err(e) => {
                eprintln!("⚠️ [调试] 页面检查失败: {}", e);
                false
            }
        }
    }
    
    pub async fn get_or_create_session(&self, profile: &str, url: &str) -> crate::Result<Arc<Page>> {
        let sessions = self.sessions.lock().await;
        
        if let Some(session) = sessions.get(profile) {
            eprintln!("✅ [调试] 复用现有会话: {}", profile);
            
            if Self::check_page_alive(&session.page).await {
                if !url.is_empty() && url != session.last_url {
                    let page = session.page.clone();
                    drop(sessions);
                    
                    eprintln!("🌐 [调试] 导航到新URL: {}", url);
                    page.goto(url).await
                        .map_err(|e| crate::CactusError::Tool(format!("导航失败: {}", e)))?;
                    self.wait_page_load(&page).await?;
                    
                    let mut sessions = self.sessions.lock().await;
                    if let Some(s) = sessions.get_mut(profile) {
                        s.last_url = url.to_string();
                    }
                    return Ok(page);
                }
                return Ok(session.page.clone());
            } else {
                eprintln!("⚠️ [调试] 页面已断开，重新创建");
                let last_url = if url.is_empty() { session.last_url.clone() } else { url.to_string() };
                drop(sessions);
                return self.create_new_session(profile, &last_url).await;
            }
        }
        
        drop(sessions);
        self.create_new_session(profile, url).await
    }
    
    pub async fn get_existing_session(&self, profile: &str) -> crate::Result<Arc<Page>> {
        let sessions = self.sessions.lock().await;
        
        if let Some(session) = sessions.get(profile) {
            eprintln!("✅ [调试] 复用现有会话: {}", profile);
            
            if Self::check_page_alive(&session.page).await {
                return Ok(session.page.clone());
            } else {
                eprintln!("⚠️ [调试] 页面已断开，使用上次URL重新创建");
                let last_url = session.last_url.clone();
                drop(sessions);
                return self.create_new_session(profile, &last_url).await;
            }
        }
        
        drop(sessions);
        Err(crate::CactusError::Tool("没有找到现有会话，请先使用 browser_use_fetch 或 browser_use_snapshot 打开页面".to_string()))
    }
    
    async fn create_new_session(&self, profile: &str, url: &str) -> crate::Result<Arc<Page>> {
        eprintln!("🆕 [调试] 创建新会话: {}, URL: {}", profile, url);
        
        let browser = self.create_browser().await?;
        let browser = Arc::new(browser);
        
        eprintln!("📄 [调试] 创建页面...");
        let page = browser.new_page("about:blank").await
            .map_err(|e| crate::CactusError::Tool(format!("创建页面失败: {}", e)))?;
        
        let page = Arc::new(page);
        
        if !url.is_empty() {
            eprintln!("🌐 [调试] 导航到: {}", url);
            page.goto(url).await
                .map_err(|e| crate::CactusError::Tool(format!("导航失败: {}", e)))?;
            
            self.wait_page_load(&page).await?;
        }
        
        let session = BrowserSession {
            browser,
            page: page.clone(),
            last_url: url.to_string(),
        };
        
        let mut sessions = self.sessions.lock().await;
        sessions.insert(profile.to_string(), session);
        
        eprintln!("✅ [调试] 会话创建成功");
        Ok(page)
    }
    
    async fn wait_page_load(&self, page: &Arc<Page>) -> crate::Result<()> {
        eprintln!("⏳ [调试] 等待页面加载...");
        
        page.wait_for_navigation().await
            .map_err(|e| crate::CactusError::Tool(format!("等待页面加载失败: {}", e)))?;
        
        eprintln!("✅ [调试] 页面加载完成");
        Ok(())
    }
    
    pub async fn close(&self, profile: &str) -> crate::Result<()> {
        let mut sessions = self.sessions.lock().await;
        if let Some(session) = sessions.remove(profile) {
            if let Ok(page) = Arc::try_unwrap(session.page) {
                let _ = page.close().await;
            }
            drop(session.browser);
        }
        eprintln!("🔒 [调试] 关闭会话: {}", profile);
        Ok(())
    }
    
    pub async fn close_all(&self) -> crate::Result<()> {
        let mut sessions = self.sessions.lock().await;
        let count = sessions.len();
        for (_, session) in sessions.drain() {
            if let Ok(page) = Arc::try_unwrap(session.page) {
                let _ = page.close().await;
            }
            drop(session.browser);
        }
        eprintln!("🔒 [调试] 关闭所有会话: {} 个", count);
        Ok(())
    }
}

impl Default for BrowserManager {
    fn default() -> Self {
        Self::new()
    }
}

static BROWSER_MANAGER: Lazy<BrowserManager> = Lazy::new(|| BrowserManager::new());

pub fn get_browser_manager() -> &'static BrowserManager {
    &BROWSER_MANAGER
}

pub async fn evaluate_js_async(page: &Arc<Page>, script: &str) -> crate::Result<String> {
    eprintln!("📝 [调试] 执行JS脚本: {}...", &script.chars().take(50).collect::<String>());
    
    let result = page.evaluate(script).await
        .map_err(|e| {
            eprintln!("❌ [调试] 执行脚本失败: {}", e);
            crate::CactusError::Tool(format!("执行脚本失败: {}", e))
        })?;
    
    let value = result.value()
        .ok_or_else(|| crate::CactusError::Tool("脚本返回值为空".to_string()))?;
    
    eprintln!("✅ [调试] 脚本执行成功");
    Ok(value.to_string())
}
