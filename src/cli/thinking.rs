use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use chrono::Local;

static SHOW_THINKING: AtomicBool = AtomicBool::new(true);

#[derive(Debug, Clone)]
pub struct ThinkingConfig {
    pub show_thinking: bool,
    pub show_iterations: bool,
    pub show_tool_calls: bool,
    pub show_tool_results: bool,
    pub show_timing: bool,
    pub show_memory: bool,
    pub show_errors: bool,
}

impl Default for ThinkingConfig {
    fn default() -> Self {
        Self {
            show_thinking: true,
            show_iterations: true,
            show_tool_calls: true,
            show_tool_results: true,
            show_timing: true,
            show_memory: true,
            show_errors: true,
        }
    }
}

pub fn is_thinking_enabled() -> bool {
    SHOW_THINKING.load(Ordering::Relaxed)
}

pub fn set_thinking_enabled(enabled: bool) {
    SHOW_THINKING.store(enabled, Ordering::Relaxed);
}

pub fn toggle_thinking() -> bool {
    let current = SHOW_THINKING.load(Ordering::Relaxed);
    let new_value = !current;
    SHOW_THINKING.store(new_value, Ordering::Relaxed);
    new_value
}

pub struct ThinkingDisplay;

impl ThinkingDisplay {
    pub fn header(title: &str) {
        if !is_thinking_enabled() { return; }
        let timestamp = Local::now().format("%H:%M:%S%.3f");
        println!("\n┌────────────────────────────────────────────────────────────");
        println!("│ 🧠 {} [{}]", title, timestamp);
        println!("├────────────────────────────────────────────────────────────");
    }
    
    pub fn footer() {
        if !is_thinking_enabled() { return; }
        println!("└────────────────────────────────────────────────────────────\n");
    }
    
    pub fn section(title: &str) {
        if !is_thinking_enabled() { return; }
        println!("│");
        println!("│ ▸ {}", title);
        println!("│");
    }
    
    pub fn iteration(current: usize, max: usize) {
        if !is_thinking_enabled() { return; }
        println!("│ 🔄 迭代: {}/{}", current, max);
    }
    
    pub fn message_count(count: usize, max: usize) {
        if !is_thinking_enabled() { return; }
        println!("│ 📝 消息数: {} (最大: {})", count, max);
    }
    
    pub fn token_info(estimated: usize, max: usize) {
        if !is_thinking_enabled() { return; }
        let percentage = (estimated as f64 / max as f64 * 100.0) as u8;
        let bar = Self::progress_bar(percentage);
        println!("│ 📊 Token: {} {} {}%", bar, estimated, percentage);
    }
    
    pub fn tool_call(tool_name: &str, call_id: &str) {
        if !is_thinking_enabled() { return; }
        let id_short = &call_id[..8.min(call_id.len())];
        println!("│ 🔧 调用工具: {} [{}]", tool_name, id_short);
    }
    
    pub fn tool_args(args: &str) {
        if !is_thinking_enabled() { return; }
        let truncated: String = args.chars().take(80).collect();
        let args_display = if truncated.len() < args.len() {
            format!("{}...", truncated)
        } else {
            truncated
        };
        println!("│    参数: {}", args_display);
    }
    
    pub fn tool_result(success: bool, result_preview: &str) {
        if !is_thinking_enabled() { return; }
        let icon = if success { "✅" } else { "❌" };
        let status = if success { "成功" } else { "失败" };
        let truncated: String = result_preview.chars().take(100).collect();
        let preview = if truncated.len() < result_preview.len() {
            format!("{}...", truncated)
        } else {
            truncated
        };
        println!("│    {} {}: {}", icon, status, preview);
    }
    
    pub fn tool_timing(duration_ms: u64) {
        if !is_thinking_enabled() { return; }
        let timing_icon = if duration_ms < 1000 { "⚡" } 
                         else if duration_ms < 5000 { "⏱️" } 
                         else { "🐢" };
        println!("│    {} 耗时: {}ms", timing_icon, duration_ms);
    }
    
    pub fn thinking_process(thought: &str) {
        if !is_thinking_enabled() { return; }
        println!("│ 💭 思考: {}", thought);
    }
    
    pub fn action_plan(actions: &[&str]) {
        if !is_thinking_enabled() { return; }
        println!("│ 📋 行动计划:");
        for (i, action) in actions.iter().enumerate() {
            println!("│    {}. {}", i + 1, action);
        }
    }
    
    pub fn decision(decision: &str, reason: &str) {
        if !is_thinking_enabled() { return; }
        println!("│ ⚖️ 决策: {}", decision);
        println!("│    原因: {}", reason);
    }
    
    pub fn memory_op(operation: &str, details: &str) {
        if !is_thinking_enabled() { return; }
        println!("│ 🧠 记忆: {} - {}", operation, details);
    }
    
    pub fn error(error_type: &str, message: &str) {
        if !is_thinking_enabled() { return; }
        println!("│ ❌ 错误: {}", error_type);
        println!("│    详情: {}", message);
    }
    
    pub fn retry(attempt: usize, max: usize, reason: &str) {
        if !is_thinking_enabled() { return; }
        println!("│ 🔄 重试: {}/{} - {}", attempt, max, reason);
    }
    
    pub fn fallback(from: &str, to: &str) {
        if !is_thinking_enabled() { return; }
        println!("│ 🔀 回退: {} → {}", from, to);
    }
    
    pub fn timing(operation: &str, duration: std::time::Duration) {
        if !is_thinking_enabled() { return; }
        let ms = duration.as_millis();
        let secs = duration.as_secs_f64();
        let timing_str = if ms < 1000 {
            format!("{}ms", ms)
        } else {
            format!("{:.2}s", secs)
        };
        println!("│ ⏱️ {}: {}", operation, timing_str);
    }
    
    pub fn summary(total_time: std::time::Duration, iterations: usize, tools_called: usize, success: bool) {
        if !is_thinking_enabled() { return; }
        let status_icon = if success { "✅" } else { "⚠️" };
        println!("│");
        println!("│ {} 执行摘要", status_icon);
        println!("│ ├─ 总耗时: {:.2}s", total_time.as_secs_f64());
        println!("│ ├─ 迭代次数: {}", iterations);
        println!("│ ├─ 工具调用: {} 次", tools_called);
        println!("│ └─ 状态: {}", if success { "成功" } else { "部分失败" });
    }
    
    fn progress_bar(percentage: u8) -> String {
        let filled = (percentage as usize) / 5;
        let empty = 20 - filled;
        format!("[{}{}]", "█".repeat(filled), "░".repeat(empty))
    }
}

pub fn print_thinking_status() {
    let enabled = is_thinking_enabled();
    println!("\n🧠 思考信息显示: {}", if enabled { "开启 ✅" } else { "关闭 ❌" });
    println!("\n💡 使用 /think 命令切换显示状态");
    
    if enabled {
        println!("\n当前显示的信息类型:");
        println!("  • 迭代次数和进度");
        println!("  • 消息数量和Token统计");
        println!("  • 工具调用和参数");
        println!("  • 工具执行结果和耗时");
        println!("  • AI思考过程和决策");
        println!("  • 错误信息和重试");
        println!("  • 执行摘要");
    }
}
