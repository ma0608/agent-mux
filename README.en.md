# Agent Mux

[简体中文](README.md) · English · [MIT](LICENSE)

Agent Mux is a desktop terminal for Windows and macOS that groups Claude Code, omp, Codex, Antigravity CLI, and shell sessions by project. Ask an agent to review code in one pane, run tests in another, and use the live hook log to see which session is using a tool, waiting for approval, or finished.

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

Agent Mux doesn't bundle agents or models. Install and sign in to the CLIs you want to use. Check that `claude`, `omp`, `codex`, or `agy` runs in PowerShell. You can use a plain shell without a model account.

[Antigravity CLI](https://antigravity.google/docs/cli/reference) supports new conversations, continuing the latest conversation and reopening by ID. Native callbacks supply the ID. Without one, history activation continues the project's most recent conversation. Use `/resume` in `agy` to switch.

On first launch, Agent Mux adds `agent-mux-cli` to `~/.gemini/config/hooks.json` without replacing other hooks or storing tokens. Each pane uses `--no-server` to isolate callbacks. Inspect the registration with `/hooks`. Tool, invocation and stop events come from [native hooks](https://antigravity.google/docs/hooks). `PTY Approval` indicates a detected terminal prompt; it never grants permission. To remove the integration, delete only the `agent-mux-cli` entry. Launching `agy` from Agent Mux registers it again.

## First session

1. Click **Open Folder** to add a project. Select it and launch an agent from the lower left, or save a command and its arguments as a preset.
2. Start a new conversation, continue the most recent one, or pick one from the agent's history. Double-click a tab to rename it. Manual names take precedence over automatic titles.
3. Choose a single pane, a horizontal or vertical split, a main pane with a side stack, or a four-pane grid. Promote any pane to the main position. Press `F11` to toggle fullscreen.
4. Open **Hooks**. Drag its top edge to resize the stream. Release to save the height, or double-click to reset. “Callback received” means the session has sent an event. If Codex is waiting for a callback, review the Agent Mux commands and their permissions in `/hooks`.
5. Open **Cockpit** (`Ctrl+Shift+M`). **All models** groups local omp, Claude Code and Codex JSONL history and Antigravity CLI SQLite usage across projects, even with no active sessions. Antigravity's local format is undocumented; unsupported usage and costs are not estimated. Click **Refresh usage** to rescan. **Current sessions** refreshes process resources and usage every two seconds. CPU is per core (100% each). Summed process-tree RSS can count shared memory more than once.

Local conversation totals include earlier turns after resume. The overview counts each conversation once. Cache hit rate is cache reads divided by uncached input plus cache reads and writes. Costs reflect client reports, not invoices. Tool completions, failures and turns count hooks received since launch. `—` means unavailable.

## Open a session in a specific pane

![Pane chooser showing the sessions that currently occupy panes 01 and 02](docs/images/panes-en.png)

- **Drag and drop** a history entry, running session, or tab onto a pane. Dragging one visible session onto another swaps their positions.
- **Click a history entry** to resume directly in the selected empty pane or its previous vacant position. Shift-click to choose a pane, or use a pane's dropdown. The previous session stays running in the tab bar.
- **Right-click** a terminal to copy selected text or paste when nothing is selected. Shift-right-click keeps the native menu.
- **Text density**: Click **Aa** to preview and save Compact, Comfortable (default), or Roomy. This adjusts spacing in terminals, session lists, hook logs, and files without requiring a change to terminal font size.
- **Click a terminal link** and confirm the destination to open a web page in your browser or an image, PDF or text document in its default app. Relative paths resolve from the session's project. Other files open their containing folder rather than running scripts.
- **Reopen the app** to see your projects and history without starting any processes. When you activate a session, Agent Mux uses its native conversation ID if available. For older omp entries, it looks for a unique project and title match. If the conversation can't be identified, the agent's history picker opens. Shells start a new process rather than restoring process memory.

## Browse project files

Click **Files** (`Ctrl+Shift+E`) in the top right to browse the selected project read-only. Drag the left edge to resize or expand the viewer across the workspace. In a narrow window, use the folder button to switch between the tree and the file. Closing the viewer leaves terminals running.

- Code is highlighted by file type. Ctrl-click (⌘-click on macOS) an identifier or click it and press `F12` to find its definition. Choose among matches and use `Alt+Left` to go back. Lookup uses local declarations, not full type inference.
- Markdown opens rendered. Click **Source** to switch views. Embedded HTML is not executed and remote images are not loaded automatically. Refresh to see changes written by an agent.
- The bottom right shows source lines and characters, including trailing empty lines and spaces but excluding line breaks from the character count. Markdown preview and source show the same totals.
- Fences marked `mermaid` or `mmd` render offline as flowcharts, sequence diagrams, class diagrams, ER diagrams and more. Previews default to a hand-drawn look. Toggle **Sketch** in the toolbar to switch back to the standard style without editing the file. Click a diagram to zoom in or out. If rendering fails, the source remains visible.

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

Starting with v0.2.6, the Windows installer shows **Select Destination Location** on both fresh installs and upgrades. Click **Browse** or enter a writable path such as `D:\Apps\Agent Mux`. Upgrades default to the previous location. Changing it does not automatically remove files in the old folder.

Built with Rust, Tao, Wry, portable-pty, and xterm.js. See the [MIT license](LICENSE) and [third-party notices](THIRD_PARTY_NOTICES).
