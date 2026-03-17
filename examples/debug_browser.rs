use headless_chrome::{Browser, LaunchOptions, Tab};
use std::sync::Arc;
use std::time::Duration;
use std::ffi::OsStr;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    eprintln!("=== 浏览器调试测试 ===");
    
    // 1. 启动浏览器
    eprintln!("\n[步骤1] 启动浏览器...");
    let start = std::time::Instant::now();
    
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
        .build()?;
    
    let browser = Browser::new(launch_options)?;
    eprintln!("✅ 浏览器启动成功，耗时: {:?}", start.elapsed());
    
    // 等待浏览器稳定
    std::thread::sleep(Duration::from_millis(500));
    
    // 2. 创建第一个标签页
    eprintln!("\n[步骤2] 创建第一个标签页...");
    let tab1 = browser.new_tab()?;
    eprintln!("✅ 标签页1创建成功");
    
    // 3. 导航到页面
    eprintln!("\n[步骤3] 导航到 http://120.27.193.36/ ...");
    tab1.navigate_to("http://120.27.193.36/")?;
    eprintln!("✅ 导航命令已发送");
    
    // 等待页面加载
    eprintln!("\n[步骤4] 等待页面加载...");
    std::thread::sleep(Duration::from_millis(2000));
    
    // 检查页面状态
    let check_ready = "document.readyState";
    match tab1.evaluate(check_ready, true) {
        Ok(result) => {
            eprintln!("📄 document.readyState: {:?}", result.value);
        }
        Err(e) => {
            eprintln!("❌ 检查页面状态失败: {}", e);
        }
    }
    
    // 4. 获取页面标题
    eprintln!("\n[步骤5] 获取页面标题...");
    match tab1.evaluate("document.title", true) {
        Ok(result) => {
            eprintln!("📄 页面标题: {:?}", result.value);
        }
        Err(e) => {
            eprintln!("❌ 获取标题失败: {}", e);
        }
    }
    
    // 5. 获取页面URL
    eprintln!("\n[步骤6] 获取页面URL...");
    match tab1.evaluate("window.location.href", true) {
        Ok(result) => {
            eprintln!("📄 页面URL: {:?}", result.value);
        }
        Err(e) => {
            eprintln!("❌ 获取URL失败: {}", e);
        }
    }
    
    // 6. 等待JS渲染
    eprintln!("\n[步骤7] 等待JavaScript渲染...");
    std::thread::sleep(Duration::from_millis(3000));
    
    // 7. 获取页面内容
    eprintln!("\n[步骤8] 获取页面内容...");
    match tab1.get_content() {
        Ok(content) => {
            eprintln!("📄 页面内容长度: {} 字节", content.len());
            eprintln!("📄 前500字符:\n{}", &content.chars().take(500).collect::<String>());
        }
        Err(e) => {
            eprintln!("❌ 获取内容失败: {}", e);
        }
    }
    
    // 8. 查找注册按钮
    eprintln!("\n[步骤9] 查找注册按钮...");
    let find_button_script = r#"
        (function() {
            const buttons = Array.from(document.querySelectorAll('button, a, [role="button"]'));
            const registerBtn = buttons.find(b => b.innerText.includes('注册'));
            if (registerBtn) {
                return {
                    found: true,
                    text: registerBtn.innerText,
                    tagName: registerBtn.tagName,
                    className: registerBtn.className
                };
            }
            return { found: false };
        })()
    "#;
    
    match tab1.evaluate(find_button_script, true) {
        Ok(result) => {
            eprintln!("📄 注册按钮信息: {:?}", result.value);
        }
        Err(e) => {
            eprintln!("❌ 查找注册按钮失败: {}", e);
        }
    }
    
    // 9. 尝试点击注册按钮
    eprintln!("\n[步骤10] 点击注册按钮...");
    let click_script = r#"
        (function() {
            const buttons = Array.from(document.querySelectorAll('button, a, [role="button"]'));
            const registerBtn = buttons.find(b => b.innerText.includes('注册'));
            if (registerBtn) {
                registerBtn.click();
                return { success: true, clicked: registerBtn.innerText };
            }
            return { success: false, message: '未找到注册按钮' };
        })()
    "#;
    
    match tab1.evaluate(click_script, true) {
        Ok(result) => {
            eprintln!("📄 点击结果: {:?}", result.value);
        }
        Err(e) => {
            eprintln!("❌ 点击失败: {}", e);
        }
    }
    
    // 等待弹窗出现
    eprintln!("\n[步骤11] 等待弹窗出现...");
    std::thread::sleep(Duration::from_millis(2000));
    
    // 10. 获取弹窗内容
    eprintln!("\n[步骤12] 获取弹窗内容...");
    let get_modal_script = r#"
        (function() {
            const modals = document.querySelectorAll('[role="dialog"], .modal, .dialog');
            if (modals.length > 0) {
                return {
                    found: true,
                    count: modals.length,
                    content: modals[0].innerText.substring(0, 500)
                };
            }
            return { found: false };
        })()
    "#;
    
    match tab1.evaluate(get_modal_script, true) {
        Ok(result) => {
            eprintln!("📄 弹窗信息: {:?}", result.value);
        }
        Err(e) => {
            eprintln!("❌ 获取弹窗失败: {}", e);
        }
    }
    
    // 11. 查找输入框
    eprintln!("\n[步骤13] 查找输入框...");
    let find_input_script = r#"
        (function() {
            const inputs = document.querySelectorAll('input[type="text"], input:not([type])');
            return {
                count: inputs.length,
                inputs: Array.from(inputs).map(i => ({
                    name: i.name,
                    placeholder: i.placeholder,
                    type: i.type
                }))
            };
        })()
    "#;
    
    match tab1.evaluate(find_input_script, true) {
        Ok(result) => {
            eprintln!("📄 输入框信息: {:?}", result.value);
        }
        Err(e) => {
            eprintln!("❌ 查找输入框失败: {}", e);
        }
    }
    
    // 12. 尝试创建第二个标签页（测试连接是否稳定）
    eprintln!("\n[步骤14] 测试创建第二个标签页...");
    match browser.new_tab() {
        Ok(tab2) => {
            eprintln!("✅ 标签页2创建成功");
            
            // 测试在第二个标签页上执行操作
            match tab2.evaluate("1+1", true) {
                Ok(result) => {
                    eprintln!("📄 标签页2测试结果: {:?}", result.value);
                }
                Err(e) => {
                    eprintln!("❌ 标签页2执行失败: {}", e);
                }
            }
        }
        Err(e) => {
            eprintln!("❌ 创建标签页2失败: {}", e);
        }
    }
    
    // 13. 回到第一个标签页继续操作
    eprintln!("\n[步骤15] 回到第一个标签页继续操作...");
    match tab1.evaluate("document.title", true) {
        Ok(result) => {
            eprintln!("📄 标签页1仍然可用，标题: {:?}", result.value);
        }
        Err(e) => {
            eprintln!("❌ 标签页1已断开: {}", e);
        }
    }
    
    // 保持浏览器运行一段时间
    eprintln!("\n[步骤16] 保持浏览器运行10秒...");
    std::thread::sleep(Duration::from_secs(10));
    
    // 再次测试
    eprintln!("\n[步骤17] 10秒后再次测试...");
    match tab1.evaluate("document.title", true) {
        Ok(result) => {
            eprintln!("📄 标签页1仍然可用，标题: {:?}", result.value);
        }
        Err(e) => {
            eprintln!("❌ 标签页1已断开: {}", e);
        }
    }
    
    eprintln!("\n=== 测试完成 ===");
    
    Ok(())
}
