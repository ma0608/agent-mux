# Agent Mux

简体中文 · [English](README.en.md) · [MIT](LICENSE)

Agent Mux 是一个支持 Windows 和 macOS 的桌面终端，按项目管理 Claude Code、omp、Codex、Antigravity CLI 和普通 Shell。你可以在左边让智能体检查代码，右边运行测试，再从底部的钩子日志查看哪个会话在调用工具、等待审批或已经完成。

## 下载 v0.2.3

- [Windows x64 安装包（EXE）](https://github.com/ma0608/agent-mux/releases/download/v0.2.3/Agent-Mux-0.2.3-windows-x64-setup.exe)
- [macOS 12+ 通用安装包（DMG，Apple Silicon 和 Intel）](https://github.com/ma0608/agent-mux/releases/download/v0.2.3/Agent-Mux-0.2.3-macos-universal.dmg)

[最新版本](https://github.com/ma0608/agent-mux/releases/latest) · [v0.2.3 SHA-256 校验值](https://github.com/ma0608/agent-mux/releases/download/v0.2.3/SHA256SUMS.txt)

macOS 版尚未经过 Apple 公证。打开 DMG 后，将 Agent Mux 拖入“应用程序”文件夹。

![深色主题下，omp 检查 API 路由，PowerShell 运行 Rust 测试，底部显示实时工具事件](docs/images/workspace-zh.png)

*演示工作区：左侧是使用本地测试服务的 omp，右侧是 PowerShell。*

## 从源码运行

准备 Windows 10/11 x64、[Rust 稳定版](https://rustup.rs/)（MSVC 工具链）、Visual Studio C++ 生成工具、Windows SDK 和 [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)。

```powershell
git clone https://github.com/ma0608/agent-mux.git
cd agent-mux
cargo run --locked --release
```

Agent Mux 不捆绑智能体或模型。请先单独安装需要的 CLI，完成登录，并确保能在 PowerShell 中运行 `claude`、`omp`、`codex` 或 `agy`。只使用 Shell 则不需要模型账号。

[Antigravity CLI](https://antigravity.google/docs/cli/reference) 支持新建、继续最近会话和按 ID 恢复。收到原生回调后会记录会话 ID；没有 ID 的旧记录默认继续项目最近的会话，输入 `/resume` 可切换。

首次启动 `agy` 时，Agent Mux 在 `~/.gemini/config/hooks.json` 中追加 `agent-mux-cli`，保留其他配置，不在文件中保存令牌。每个窗格使用 `--no-server` 隔离回调。输入 `/hooks` 检查注册情况。工具、模型调用和结束事件来自[原生钩子](https://antigravity.google/docs/hooks)；`PTY Approval` 来自终端审批提示识别，不会自动批准。移除集成时只需删除 `agent-mux-cli` 项，之后从 Agent Mux 启动会再次注册。

## 第一次使用

1. 点击 **选择文件夹** 添加项目。选择项目后，从左下角启动智能体，或将常用命令和参数保存为预设。
2. 选择新建、继续最近的会话，或从智能体自己的历史列表中选择。双击标签可以改名，手动名称优先于自动命名。
3. 在右上角选择单窗格、左右或上下分屏、主窗格加侧栏、四宫格。可以将任意窗格设为主窗格，按 `F11` 切换全屏。
4. 打开 **钩子流**。上下拖动顶部的分隔线调整高度，松手保存，双击恢复默认。看到“已收到回调”表示该会话已经发来事件。Codex 若一直等待回调，请在 `/hooks` 中检查 Agent Mux 的命令和授权。
5. 打开 **驾驶舱**（`Ctrl+Shift+M`）。**全部模型** 汇总本机 omp、Claude Code、Codex 的 JSONL 历史和 Antigravity CLI 的 SQLite 会话用量，不必先启动会话。Antigravity 的本地格式未公开，无法识别时不估算用量或费用。点击「刷新用量」重新统计。**当前会话** 每 2 秒刷新进程资源和会话用量。CPU 按单核 100% 计算，内存为进程树的 RSS 之和，可能重复计算共享内存。

模型数据来自本机对话记录，包含恢复前的用量；同一对话在总览只计一次。缓存命中率 = 缓存读取 ÷（未缓存输入 + 缓存读取 + 缓存写入）。费用只显示客户端记录的金额，不代表实际账单。工具完成、失败和回合数按本次启动收到的钩子统计，未提供的数据用 `—` 表示。

## 把会话放到指定窗格

![选择激活窗格弹窗，列出两个窗格当前的会话名](docs/images/panes-zh.png)

- **拖放**：把历史记录、运行中的会话或顶部标签拖到目标窗格。拖动两个可见会话会交换位置。
- **点选**：单击历史记录直接恢复，优先使用选中的空窗格或原来的空闲位置。按住 `Shift` 单击可选择窗格，也可以用窗格顶部的下拉框。已占用的窗格被替换时，原会话仍在标签栏运行。
- **右键**：终端有选区时复制，没有选区时粘贴。`Shift` + 右键保留原生菜单。
- **文字疏密**：点击顶部 **Aa**，预览并保存紧凑、舒适（默认）或宽松。间距同时应用到终端、会话列表、钩子日志和文件视图，不必改动终端字号。
- **单击终端链接**：确认目标后，用默认浏览器打开网页，或用系统应用打开图片、PDF 和文本文档。相对路径从该会话的项目目录解析，其他文件打开所在目录，不执行脚本。
- **下次打开**：项目和历史记录会恢复，但不会自动启动进程。点击记录时，Agent Mux 优先使用原生会话 ID；旧版 omp 记录会尝试按项目和标题唯一匹配。无法确定时会打开智能体的历史选择器。Shell 重新启动进程，不恢复上次的内存状态。

## 浏览项目文件

点击工作区右上角的 **文件**（`Ctrl+Shift+E`）打开当前项目的只读文件树。拖动左边界调整宽度，或展开到整个工作区。窄窗口中用文件夹按钮切换目录与内容。关闭文件视图不会关闭终端。

- 代码按文件类型高亮。按住 `Ctrl`（macOS 用 `⌘`）单击标识符，或单击后按 `F12`，在项目内查找定义。多个候选可手动选择；`Alt+←` 返回。查找基于本地声明，不做完整的类型推断。
- Markdown 默认渲染，可点 **源码** 切换。预览不执行内嵌 HTML，也不自动加载远程图片。点击刷新按钮查看智能体刚写入的内容。
- 底栏右侧显示原文件的行数和字符数。行数包含末尾空行，字符数包含空格、不含换行。Markdown 预览和源码的统计一致。
- 标为 `mermaid` 或 `mmd` 的代码块会在本机渲染为流程图、时序图、类图、ER 图等。预览默认使用手绘风格，点击工具栏的 **手绘** 可切回标准样式，不会修改文件。点击图表可放大或缩小。无法渲染的图表保留源码。

## 数据与隐私

工作区默认保存在 `%APPDATA%\agent-mux\workspaces.toml`，包含项目路径、布局、会话名和启动参数。可用 `AGENT_MUX_CONFIG` 指定其他配置文件。不要把密钥写入命令预设。原始对话由各 CLI 管理，移除侧栏历史记录不会删除它们的对话文件。

钩子通过本机回环地址回传事件，日志可能包含提示词片段、文件路径和工具参数。分享截图前请检查这些内容。

## 构建与测试

```powershell
cargo test --locked
cargo build --release --locked
.\target\release\agent-mux.exe --project 'D:\work\my-project'
```

要生成 Windows 安装包，在项目根目录运行 `powershell -NoProfile -File .\packaging\build.ps1`。脚本会联网下载打包工具和 WebView2 引导程序，输出到 `dist\`。

从 v0.2.6 起，Windows 安装向导在首次安装和升级时都会显示目录选择页。点击「浏览」或直接输入当前用户可写的路径，例如 `D:\Apps\Agent Mux`。升级默认沿用上次的安装目录，改选新目录不会自动删除旧目录里的文件。

基于 Rust、Tao、Wry、portable-pty 和 xterm.js 构建。项目采用 [MIT 许可证](LICENSE)，内置资源见[第三方声明](THIRD_PARTY_NOTICES)。
