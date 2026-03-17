# Cactus 智能体增强开发日志

## 项目信息
- **开始日期**: 2026-03-16
- **目标**: 基于 OpenClaw 设计理念增强 Cactus 智能体

---

## 开发进度

### Phase 1: 身份定义系统 ✅ 完成

#### 2026-03-16

**新增文件**:
- `src/config/identity.rs` - 身份定义配置
- `src/config/soul.rs` - 行为准则配置

**核心功能**:

1. **IdentityConfig** - 身份定义
   - name: 智能体名称
   - creature: 生物类型
   - vibe: 性格描述
   - emoji: 表情符号
   - personality: 性格配置（风格、幽默度、正式度）
   - greeting: 问候语配置

2. **SoulConfig** - 行为准则
   - principles: 核心原则（真诚帮助、有主见、先尝试再问）
   - boundaries: 行为边界（隐私保护、外部操作询问）
   - red_lines: 红线规则（不泄露数据、破坏性操作需询问）
   - interaction: 交互配置（最大迭代次数、避免重复、及时总结）

**动态系统提示词**:
```rust
fn build_system_prompt(&self) -> String {
    // 身份介绍 + 行为准则 + 工作原则
}
```

---

### Phase 2: 测试验证 ✅ 完成

**测试结果**:
```
running 16 tests
test result: ok. 16 passed; 0 failed; 0 ignored
```

**构建结果**:
```
Finished `release` profile [optimized] target(s) in 2.81s
```

---

## 配置文件示例

### cactus.toml (更新版)

```toml
# 身份定义
[identity]
name = "Cactus"
creature = "仙人掌小精灵"
vibe = "坚韧高效、有点幽默、知道什么时候该认真"
emoji = "🌵"

[identity.personality]
style = "efficient"  # efficient, friendly, professional, casual
humor_level = 0.3
formality = 0.4
proactive = true

[identity.greeting]
welcome = "你好！我是{name}，有什么可以帮你的？"
show_version = true

# 行为准则
[soul.principles]
be_genuinely_helpful = true
have_opinions = true
be_resourceful_first = true
earn_trust = true

[soul.boundaries]
private_stays_private = true
ask_before_external = true
no_half_baked_replies = true

[soul.red_lines]
no_exfiltrate_data = true
no_destructive_without_ask = true
prefer_trash_over_rm = true

[soul.interaction]
max_tool_iterations = 10
avoid_repetition = true
summarize_promptly = true

# 模型配置
[model]
local_base_url = "http://127.0.0.1:8000/v1"
local_model = "Qwen3.5-9B-MLX-4bit"
fallback_to_cloud = true

# 记忆配置
[memory]
max_tokens = 4096
auto_compress = true
compress_threshold = 0.8
```

---

## 代码变更记录

### v0.2.0 增强版本

**新增模块**:
- `src/config/identity.rs` - 身份定义系统
- `src/config/soul.rs` - 行为准则系统

**修改模块**:
- `src/config/mod.rs` - 导出新模块
- `src/config/config.rs` - 集成identity和soul配置
- `src/context/manager.rs` - 动态系统提示词生成
- `src/cli/cli.rs` - 使用新配置

**核心改进**:
1. 可配置的智能体身份和性格
2. 明确的行为边界和红线规则
3. 动态生成的系统提示词
4. 可配置的最大迭代次数

---

## 待实现功能

- [x] 三层记忆系统（工作记忆、日常记忆、长期记忆）✅
- [x] 心跳机制 ✅
- [x] 记忆持久化和检索 ✅

---

## Phase 3: 三层记忆系统 ✅ 完成

### 新增文件
- `src/memory/mod.rs` - 记忆模块导出
- `src/memory/system.rs` - 三层记忆系统实现

### 核心功能

**MemoryType 枚举**:
- `Working` - 工作记忆（当前会话）
- `Daily` - 日常记忆（按日期存储）
- `LongTerm` - 长期记忆（重要信息）

**MemorySystem**:
```rust
pub struct MemorySystem {
    working: Vec<Memory>,      // 工作记忆
    daily: Vec<Memory>,        // 日常记忆
    long_term: Vec<Memory>,    // 长期记忆
}

impl MemorySystem {
    pub fn add(&mut self, content: &str, importance: f32) -> Result<()>
    pub fn recall(&mut self, query: &str, limit: usize) -> Vec<Memory>
    pub fn consolidate(&mut self) -> Result<()>
}
```

**存储路径**:
```
~/.cactus/memory/
├── daily/
│   └── 2026-03-16.json    # 按日期存储
└── long_term.json          # 长期记忆
```

---

## Phase 4: 心跳机制 ✅ 完成

### 新增文件
- `src/heartbeat/mod.rs` - 心跳模块

### 核心功能

**HeartbeatConfig**:
```toml
[heartbeat]
enabled = true
interval_minutes = 30

[[heartbeat.tasks]]
type = "auto_save"
description = "自动保存会话"
interval_hours = 1

[[heartbeat.tasks]]
type = "memory_cleanup"
description = "清理过期记忆"
interval_hours = 24
```

**HeartbeatManager**:
```rust
impl HeartbeatManager {
    pub fn should_run(&self) -> bool
    pub fn tick(&mut self) -> Vec<HeartbeatAction>
    pub fn get_next_run(&self) -> Option<DateTime<Utc>>
}
```

---

## 最终测试结果

```
running 16 tests
test result: ok. 16 passed; 0 failed; 0 ignored
```

---

## 项目结构（最终版）

```
Cactus/
├── src/
│   ├── config/
│   │   ├── config.rs        # 主配置
│   │   ├── identity.rs      # 身份定义 ✨
│   │   ├── soul.rs          # 行为准则 ✨
│   │   └── mod.rs
│   ├── memory/              # 记忆系统 ✨
│   │   ├── system.rs
│   │   └── mod.rs
│   ├── heartbeat/           # 心跳机制 ✨
│   │   └── mod.rs
│   ├── context/
│   │   └── manager.rs       # 动态系统提示词
│   ├── cli/
│   ├── model/
│   ├── session/
│   ├── tools/
│   ├── message/
│   ├── error.rs
│   ├── lib.rs
│   └── main.rs
├── cactus.toml.example      # 完整配置示例
└── DEVELOPMENT_LOG.md       # 开发日志
```

---

*最后更新: 2026-03-16*

---

## Phase 5: 网站交互增强 🚧 进行中

### 背景

当前 `web_fetch` 工具只能获取静态HTML，无法处理SPA（单页应用）动态加载的内容。需要参考 OpenClaw 的实现方式增强网站交互能力。

### OpenClaw 技术方案分析

**核心技术栈**:
| 技术 | 用途 |
|------|------|
| Playwright-core | 浏览器自动化核心引擎 |
| CDP (Chrome DevTools Protocol) | Chrome远程调试协议 |
| WebSocket | 实时通信 |
| Express | HTTP控制服务器 |

**架构设计**:
```
Agent Tool Layer (browser-tool.ts)
        ↓
Control Server Layer (server.ts)
        ↓
Browser Driver Layer (Playwright + CDP)
        ↓
Chrome Browser (headless/headed)
```

**双驱动模式**:
1. **OpenClaw Browser** - 启动独立的Chrome实例
2. **Extension Relay** - 连接用户已有的Chrome浏览器

### 改进计划

#### 5.1 添加浏览器自动化工具

**新增工具**: `browser_fetch`
- 使用 headless Chrome 渲染页面
- 支持 JavaScript 执行
- 获取渲染后的完整DOM

**实现方案**:
1. 使用 `headless_chrome` crate（Rust原生）
2. 或通过命令行调用 Playwright/Puppeteer

#### 5.2 添加页面快照功能

**新增工具**: `browser_snapshot`
- 获取页面的ARIA树
- 提取可交互元素
- 生成页面结构摘要

#### 5.3 添加浏览器交互功能

**新增工具**: `browser_act`
- 点击元素
- 输入文本
- 滚动页面
- 执行JavaScript

### 技术选型

| 方案 | 优点 | 缺点 |
|------|------|------|
| headless_chrome (Rust) | 原生性能好，无外部依赖 | API相对底层 |
| Playwright (Node.js) | 功能完善，社区活跃 | 需要Node.js环境 |
| Selenium WebDriver | 成熟稳定 | 性能较差 |

**推荐方案**: 使用 `headless_chrome` crate

### 实现步骤

1. [ ] 添加 `headless_chrome` 依赖
2. [ ] 实现 `BrowserFetchTool`
3. [ ] 实现 `BrowserSnapshotTool`
4. [ ] 实现 `BrowserActTool`
5. [ ] 更新系统提示词
6. [ ] 测试验证

---

## Phase 5.1: 添加 headless_chrome 依赖

### 2026-03-16

**修改文件**: `Cargo.toml`

```toml
[dependencies]
# ... 现有依赖
headless_chrome = "1.0"
```

**新增文件**: `src/tools/browser_tools.rs`

### 实现进度

- [x] 分析 OpenClaw 技术方案
- [x] 添加浏览器自动化依赖 (headless_chrome)
- [x] 实现 browser_fetch 工具
- [x] 实现 browser_snapshot 工具
- [x] 实现 browser_act 工具
- [x] 修复沙箱环境兼容性问题
- [ ] 测试 SPA 页面访问

### 已知问题

**沙箱环境限制**: `headless_chrome` 需要启动Chrome浏览器进程，在某些沙箱环境中可能被限制。

**测试结果** (2026-03-16):
| 工具 | 状态 | 说明 |
|------|------|------|
| `browser_fetch` | ✅ 成功 | 可以获取渲染后的页面内容 |
| `browser_snapshot` | ✅ 成功 | 可以获取页面结构快照 |
| `browser_act` | ❌ 受限 | 沙箱环境禁止Chrome写入用户数据目录 |

**解决方案**：
1. 使用 `browser_fetch` 和 `browser_snapshot` 获取网页信息
2. 如果需要交互操作，提示用户在非沙箱环境中运行
3. 对于简单网页，使用 `web_fetch` 作为备选

### 错误恢复机制优化 (2026-03-16)

**问题**: AI在工具执行失败后直接放弃，没有尝试其他方法

**改进**: 更新系统提示词，添加错误恢复策略

```toml
## 错误恢复策略

当工具执行失败时，按以下顺序尝试：

### 网页相关错误
1. **browser_act失败** → 使用browser_snapshot获取页面结构
2. **web_api 404错误** → 尝试其他API路径
3. **找不到元素** → 使用browser_snapshot查看实际页面结构

### 通用错误处理
1. 分析错误信息，确定失败原因
2. 尝试替代工具
3. 尝试不同参数
4. 收集已获取的信息，给用户有价值的反馈
5. 只有在所有方法都失败后，才告诉用户无法完成

**重要**：永远不要在第一次失败后就放弃，必须尝试多种方法！
```

### 永不崩溃机制 (2026-03-16)

**问题**: AI在工具执行失败后直接崩溃退出程序

**改进**: 更新系统提示词，添加"永不崩溃"原则

```toml
## 核心原则
4. **永不崩溃**：工具执行失败时，绝对不能崩溃退出，必须：
   - 分析错误原因
   - 尝试替代工具或参数
   - 告诉用户遇到了什么问题
   - 提供解决方案或请求用户帮助
   - 继续尝试其他方法完成任务

**绝对禁止**：直接崩溃退出程序！
```

**错误恢复三步走**：
1. 分析错误（权限/网络/其他）
2. 尝试替代方案（browser_act失败→browser_snapshot）
3. 请求用户帮助（告诉用户问题+解决方案）

### 程序退出问题修复 (2026-03-16)

**问题**: 工具执行失败后，程序直接退出

**原因**: `src/cli/cli.rs` 中 `handle_message` 函数在错误时返回 `Err(e)`，导致主循环退出

**修复**:
```rust
// 修复前
Err(e) => {
    println!("❌ 错误: {}", e);
    return Err(e);  // 这会导致程序退出
}

// 修复后
Err(e) => {
    println!("❌ 错误: {}", e);
    println!("💡 我遇到了问题，但我会继续运行。请告诉我你需要什么帮助。");
    // 不再返回错误，程序继续运行
}
```

### 待解决问题

1. **会话记忆持久化** - ✅ 已修复
2. **浏览器启动优化** - ✅ 已修复

### 会话记忆持久化修复 (2026-03-16)

**问题**: 重启后AI不记得之前的对话

**原因**: Agent初始化时没有从SessionManager加载历史消息到ContextManager

**修复**: 在 `src/cli/cli.rs` 的 `Agent::new()` 中添加历史消息加载逻辑

```rust
// 加载历史消息到上下文
if let Some(sid) = session.current_session_id().map(|s| s.to_string()) {
    if let Ok(messages) = session.load_session(&sid) {
        for msg in messages.iter().rev().take(20) {
            // 过滤掉系统消息，因为系统消息会在build_messages时自动添加
            if msg.role != crate::Role::System {
                let _ = context.add_message(msg.clone());
            }
        }
    }
}
```

### 浏览器启动优化 (2026-03-16)

**问题**: 浏览器图标跳动但未打开

**原因**: `headless_chrome` 默认使用系统Chrome的用户数据目录，在沙箱环境中被限制

**修复**: 在 `src/tools/browser_tools.rs` 中配置独立的用户数据目录

```rust
fn create_browser() -> Result<headless_chrome::Browser> {
    let temp_dir = std::env::temp_dir().join("cactus_chrome");
    let _ = std::fs::create_dir_all(&temp_dir);
    
    headless_chrome::Browser::new(headless_chrome::LaunchOptions {
        headless: true,
        user_data_dir: Some(temp_dir),  // 使用独立目录
        args: vec![
            OsStr::new("--no-sandbox"),
            OsStr::new("--disable-setuid-sandbox"),
            // ... 其他参数
        ],
        ..Default::default()
    })
}
```

---

*最后更新: 2026-03-16*

### 新增工具

| 工具名称 | 功能 | 参数 |
|---------|------|------|
| `browser_fetch` | 使用无头浏览器获取网页内容 | url, wait_time, extract(text/html/links) |
| `browser_snapshot` | 获取页面快照（结构、元素） | url, wait_time |
| `browser_act` | 在网页上执行交互操作 | url, action(click/type/scroll), selector, value |

### 技术实现

**依赖**: `headless_chrome = "1.0"`

**核心功能**:
1. 启动无头Chrome浏览器
2. 导航到目标URL
3. 等待JavaScript渲染
4. 执行JavaScript脚本提取内容
5. 返回渲染后的页面内容

**与 web_fetch 的区别**:
| 特性 | web_fetch | browser_fetch |
|------|-----------|---------------|
| JavaScript渲染 | ❌ | ✅ |
| SPA支持 | ❌ | ✅ |
| 性能 | 快 | 较慢 |
| 资源占用 | 低 | 高 |

---

*最后更新: 2026-03-16*