use headless_chrome::{Browser, LaunchOptions, Tab};
use std::sync::Arc;
use std::time::Duration;
use std::ffi::OsStr;

fn main() {
    println!("🚀 开始测试浏览器工具...");
    
    let args = vec![
        OsStr::new("--disable-gpu"),
        OsStr::new("--disable-dev-shm-usage"),
        OsStr::new("--disable-software-rasterizer"),
        OsStr::new("--disable-extensions"),
        OsStr::new("--no-first-run"),
    ];
    
    let launch_options = LaunchOptions::default_builder()
        .headless(true)
        .sandbox(false)
        .window_size(Some((1920, 1080)))
        .args(args)
        .build()
        .expect("Failed to build launch options");
    
    println!("⏳ 启动浏览器...");
    let start = std::time::Instant::now();
    
    let browser = Browser::new(launch_options).expect("Failed to launch browser");
    println!("✅ 浏览器启动成功，耗时: {:?}", start.elapsed());
    
    let browser = Arc::new(browser);
    
    println!("📄 创建标签页...");
    let tab = browser.new_tab().expect("Failed to create tab");
    
    let url = "http://120.27.193.36/";
    println!("🌐 导航到: {}", url);
    
    tab.navigate_to(url).expect("Failed to navigate");
    
    println!("⏳ 等待页面加载...");
    std::thread::sleep(Duration::from_secs(2));
    
    // 等待页面ready
    for i in 0..10 {
        match tab.evaluate("document.readyState === 'complete'", true) {
            Ok(result) => {
                if let Some(value) = result.value {
                    if value.as_bool().unwrap_or(false) {
                        println!("✅ 页面加载完成 (尝试 {} 次)", i + 1);
                        break;
                    }
                }
            }
            Err(e) => {
                println!("⚠️ 检查页面状态失败: {}", e);
            }
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    
    // 额外等待JavaScript渲染
    println!("💤 等待5秒让JavaScript渲染...");
    std::thread::sleep(Duration::from_secs(5));
    
    // 获取页面信息
    println!("\n📊 获取页面信息...");
    
    let title_script = "document.title";
    match tab.evaluate(title_script, true) {
        Ok(result) => {
            println!("📄 页面标题: {:?}", result.value);
        }
        Err(e) => println!("❌ 获取标题失败: {}", e),
    }
    
    let url_script = "window.location.href";
    match tab.evaluate(url_script, true) {
        Ok(result) => {
            println!("🔗 当前URL: {:?}", result.value);
        }
        Err(e) => println!("❌ 获取URL失败: {}", e),
    }
    
    let html_script = "document.body.innerHTML.length";
    match tab.evaluate(html_script, true) {
        Ok(result) => {
            println!("📏 HTML长度: {:?}", result.value);
        }
        Err(e) => println!("❌ 获取HTML长度失败: {}", e),
    }
    
    // 获取页面内容
    println!("\n📝 获取页面内容...");
    match tab.get_content() {
        Ok(content) => {
            println!("📄 页面内容长度: {} 字节", content.len());
            println!("📄 页面内容预览 (前2000字符):\n{}", &content.chars().take(2000).collect::<String>());
        }
        Err(e) => println!("❌ 获取内容失败: {}", e),
    }
    
    // 测试第二次操作 - 这是关键测试
    println!("\n🔄 测试第二次操作 (检查连接是否保持)...");
    match tab.evaluate("1+1", true) {
        Ok(result) => {
            println!("✅ 第二次操作成功: 1+1 = {:?}", result.value);
        }
        Err(e) => {
            println!("❌ 第二次操作失败: {}", e);
            println!("⚠️ 连接已断开!");
        }
    }
    
    // 测试第三次操作
    println!("\n🔄 测试第三次操作...");
    match tab.evaluate("document.body.innerText.substring(0, 500)", true) {
        Ok(result) => {
            println!("✅ 第三次操作成功: {:?}", result.value);
        }
        Err(e) => {
            println!("❌ 第三次操作失败: {}", e);
        }
    }
    
    println!("\n✅ 测试完成!");
    
    // 保持浏览器打开一段时间以便观察
    println!("⏳ 等待5秒后关闭...");
    std::thread::sleep(Duration::from_secs(5));
    
    println!("🔒 关闭浏览器...");
    drop(tab);
    drop(browser);
    
    println!("✅ 浏览器已关闭");
}
