# Agent Mux

[简体中文](README.md) · English · [MIT](LICENSE)

Agent Mux is a desktop terminal for Windows and macOS that groups Claude Code, omp, Codex, and shell sessions by project. Ask an agent to review code in one pane, run tests in another, and use the live hook log to see which session is using a tool, waiting for approval, or finished.

## Download v0.2.3

- [Windows x64 installer (EXE)](https://github.com/ma0608/agent-mux/releases/download/v0.2.3/Agent-Mux-0.2.3-windows-x64-setup.exe)
- [macOS 12+ universal installer (DMG, Apple Silicon and Intel)](https://github.com/ma0608/agent-mux/releases/download/v0.2.3/Agent-Mux-0.2.3-macos-universal.dmg)

[Latest release](https://github.com/ma0608/agent-mux/releases/latest) · [v0.2.3 SHA-256 checksums](https://github.com/ma0608/agent-mux/releases/download/v0.2.3/SHA256SUMS.txt)

The macOS app is not notarized by Apple. Open the DMG and drag Agent Mux to Applications.

![Light theme with an omp API review, Rust tests in PowerShell, and live tool events below both panes](docs/images/workspace-en.png)

*Demo workspace: omp connected to a local test service on the left, PowerShell on the right.*

## Run from source

On Windows 10 or 11 x64, install [stable Rust](https://rustup.rs/) with the MSVC toolchain, Visual Studio C++ Build Tools, the Windows SDK, and the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

```powershell
git clone https://github.com/ma0608/agent-mux.git
cd agent-mux
cargo run --locked --release
```

Agent Mux doesn't bundle agents or models. Install and sign in to the CLIs you want to use. Check that `claude`, `omp`, or `codex` runs in PowerShell. You can use a plain shell without a model account.

## First session

1. Click **Open Folder** to add a project. Select it and launch an agent from the lower left, or save a command and its arguments as a preset.
2. Start a new conversation, continue the most recent one, or pick one from the agent's history. Double-click a tab to rename it. Manual names take precedence over automatic titles.
3. Choose a single pane, a horizontal or vertical split, a main pane with a side stack, or a four-pane grid. Promote any pane to the main position. Press `F11` to toggle fullscreen.
4. Open **Hooks**. “Callback received” means the session has sent an event. If Codex is waiting for a callback, review the Agent Mux commands and their permissions in `/hooks`.

## Open a session in a specific pane

![Pane chooser showing the sessions that currently occupy panes 01 and 02](docs/images/panes-en.png)

- **Drag and drop** a history entry, running session, or tab onto a pane. Dragging one visible session onto another swaps their positions.
- **Click an empty pane** before opening a history entry or launching an agent. You can also use the dropdown at the top of a pane. Opening a conversation in an occupied pane leaves the previous session running in the tab bar.
- **Reopen the app** to see your projects and history without starting any processes. When you activate a session, Agent Mux uses its native conversation ID if available. For older omp entries, it looks for a unique project and title match. If the conversation can't be identified, the agent's history picker opens. Shells start a new process rather than restoring process memory.

## Data and privacy

The default workspace file is `%APPDATA%\agent-mux\workspaces.toml`. It stores project paths, layout, session names, and launch arguments. Set `AGENT_MUX_CONFIG` to use a different file. Keep secrets out of command presets. Each CLI manages its own transcripts; removing a sidebar entry does not delete the underlying conversation files.

Hook events travel over the local loopback interface. Logs can include prompt excerpts, paths, and tool arguments. Review them before sharing screenshots.

## Build and test

```powershell
cargo test --locked
cargo build --release --locked
.\target\release\agent-mux.exe --project 'D:\work\my-project'
```

To build the Windows installer, run `powershell -NoProfile -File .\packaging\build.ps1` from the repository root. The script downloads packaging tools and the WebView2 bootstrapper, then writes the installer to `dist\`.

Built with Rust, Tao, Wry, portable-pty, and xterm.js. See the [MIT license](LICENSE) and [third-party notices](THIRD_PARTY_NOTICES).
