# Agent Mux

简体中文 · [English](README.en.md) · [MIT](LICENSE)

Agent Mux 是一个支持 Windows 和 macOS 的桌面终端，按项目管理 Claude Code、omp、Codex 和普通 Shell。你可以在左边让智能体检查代码，右边运行测试，再从底部的钩子日志查看哪个会话在调用工具、等待审批或已经完成。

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

Agent Mux 不捆绑智能体或模型。请先单独安装需要的 CLI，完成登录，并确保能在 PowerShell 中运行 `claude`、`omp` 或 `codex`。只使用 Shell 则不需要模型账号。

## 第一次使用

1. 点击 **选择文件夹** 添加项目。选择项目后，从左下角启动智能体，或将常用命令和参数保存为预设。
2. 选择新建、继续最近的会话，或从智能体自己的历史列表中选择。双击标签可以改名，手动名称优先于自动命名。
3. 在右上角选择单窗格、左右或上下分屏、主窗格加侧栏、四宫格。可以将任意窗格设为主窗格，按 `F11` 切换全屏。
4. 打开 **钩子流**。看到“已收到回调”表示该会话已经发来事件。Codex 若一直等待回调，请在 `/hooks` 中检查 Agent Mux 的命令和授权。

## 把会话放到指定窗格

![选择激活窗格弹窗，列出两个窗格当前的会话名](docs/images/panes-zh.png)

- **拖放**：把历史记录、运行中的会话或顶部标签拖到目标窗格。拖动两个可见会话会交换位置。
- **点选**：先点空窗格，再点历史记录或启动智能体。也可以直接用窗格顶部的下拉框。目标已被占用时，原会话仍在标签栏运行。
- **下次打开**：项目和历史记录会恢复，但不会自动启动进程。点击记录时，Agent Mux 优先使用原生会话 ID；旧版 omp 记录会尝试按项目和标题唯一匹配。无法确定时会打开智能体的历史选择器。Shell 重新启动进程，不恢复上次的内存状态。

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

基于 Rust、Tao、Wry、portable-pty 和 xterm.js 构建。项目采用 [MIT 许可证](LICENSE)，内置资源见[第三方声明](THIRD_PARTY_NOTICES)。
