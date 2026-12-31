(() => {
  "use strict";

  const params = new URLSearchParams(window.location.search);
  const token = params.get("token") || "";
  const wsProto = window.location.protocol === "https:" ? "wss:" : "ws:";
  const wsUrl = `${wsProto}//${window.location.host}/ws?token=${encodeURIComponent(token)}`;
  const encoder = new TextEncoder();
  const files = createFileView({ token, showToast, scheduleTerminalFocus, openWeb(target) {
    if (window.confirm(`${t().open_link}\n\n${target}`)) sendCmd({ type: "open_link", target });
  } });

  const I18N = {
    zh: {
      metrics_btn: "驾驶舱",
      all_models: "全部模型",
      live_sessions: "当前会话",
      context_tab: "上下文",
      history_scope: "本机全部项目 · 含历史会话",
      history_empty: "尚未找到包含模型用量的本地记录。",
      history_refresh: "刷新用量",
      history_skipped: "未读取的文件或目录",
      history_loading: "正在汇总本地历史记录…",
      history_note: "按 Token 总量排序 · 费用只统计可归属到模型的已知金额",
      metrics_title: "智能体资源与模型驾驶舱",
      metrics_live_poll: "2s 实时采样",
      metrics_loading: "正在采样...",
      metrics_sessions_col: "会话列表",
      metrics_glance_col: "命中率 / 内存",
      metrics_sum_sessions: "活跃 / 总会话",
      metrics_sum_tokens: "已知总 Token",
      metrics_sum_hit: "整体缓存命中",
      metrics_sum_cost: "已知累计费用",
      metrics_sum_res: "总内存 RSS / CPU",
      metrics_active_badge: "当前",
      metrics_focus_btn: "切换到此终端",
      metrics_usage_card: "对话累计用量 · 最近模型",
      metrics_model_unknown: "未解析模型",
      model_breakdown: "各模型用量 · 整段会话",
      model_column: "模型",
      request_count: "请求数",
      metrics_hit_rate: "缓存命中率",
      metrics_hit_formula: "读取 / 总输入",
      metrics_total_tokens: "累计总 Token",
      metrics_requests_fmt: (n) => `${n} 次请求`,
      metrics_cost_label: "估算费用",
      metrics_cost_unknown: "未提供计费",
      metrics_tok_cache_read: "缓存读取",
      metrics_tok_input: "未命中输入",
      metrics_tok_cache_write: "缓存写入",
      metrics_tok_output: "模型输出",
      metrics_no_usage_shell: "原生交互终端不产生大模型调用，仅统计进程树资源占用与运行耗时。",
      metrics_no_usage_exited: "会话已退出，未检测到本轮对话的本地模型用量记录。",
      metrics_no_usage_pending: "暂无模型用量记录（等待首轮模型响应落盘或当前自定义命令不导出用量日志）。",
      metrics_res_card: "进程资源占用",
      metrics_act_card: "本次启动 · 钩子统计",
      metrics_cpu: "CPU（单核 100%）",
      metrics_rss: "内存 (RSS)",
      metrics_procs: "进程总数",
      metrics_uptime: "运行时长",
      metrics_turns: "对话轮次",
      metrics_tools: "工具调用",
      metrics_failures: "工具错误",
      metrics_hook_status: "遥测模式",
      metrics_empty_title: "当前没有运行中的智能体会话",
      metrics_empty_desc: "从项目栏或工作区启动智能体后，可在这里查看模型缓存命中率、Token 明细与系统资源占用。",
      metrics_na: "—",
      metrics_exited_res: "已退出",
      hooks_btn: "钩子流",
      theme_light: "切换到清瓷（浅色）",
      theme_dark: "切换到夜幕（深色）",
      layouts: "终端布局",
      modes: { single: "单窗", "split-h": "左右分屏", "split-v": "上下分屏", "main-stack": "左主右二", "grid-4": "四宫格" },
      fullscreen: "进入全屏 (F11)",
      exit_fullscreen: "退出全屏 (F11)",
      pane_select: (n) => `窗格 ${n}：选择会话`,
      pane_empty: "选择已有会话",
      choose_pane: "选择激活窗格",
      vacant: "空窗格",
      keep_open: "选中已占用的窗格时，原会话保留在标签栏。",
      pane_clear: "移出窗格（保留会话）",
      pane_custom: "自定义",
      pane_promote: "设为主窗格",
      pane_main: "主窗格",
      pane_unpin: "取消主窗格，恢复等分",
      main_badge_fmt: (n) => `主窗格 0${n}`,
      pane_zoom: "放大此窗格",
      pane_restore: "恢复分屏",
      projects_heading: "项目与智能体",
      add_project_btn: "选择文件夹",
      add_project_folder_btn: "添加项目文件夹...",
      quick_launch_in: "快捷启动于",
      custom_cmd_btn: "自定义智能体命令 / 预设...",
      rename_btn: "命名会话",
      respawn_btn: "重启会话",
      pane_badge_fmt: (n) => `窗格 0${n}`,
      empty_badge: "原生 CONPTY + XTERM.JS 智能体工作台",
      empty_title: "选择或启动一个终端智能体",
      target_project_label: "当前目标项目：",
      desc_claude: "通过临时 --settings 无侵入挂载生命周期钩子，零 .claude 仓库污染",
      desc_omp: "通过临时 --hook 扩展实时回传工具调用、审批与完成状态",
      desc_codex: "在 /hooks 中确认 Agent Mux 钩子后回传工具与审批状态，notify 回传完成事件",
      desc_agy: "通过原生钩子跟踪工具与回合，识别终端审批提示。输入 /resume 浏览历史。",
      agy_id: "完整会话 ID · 在 agy 中输入 /resume 可浏览历史",
      agy_resume: "按 ID 恢复",
      agy_usage: "等待 Antigravity 会话用量写入本机数据库。可在 /hooks 检查 agent-mux-cli。",
      shell_title: "原生交互终端",
      desc_shell: "在项目目录下打开 UTF-8 PowerShell / Bash，预置 AGENT_MUX_HOOK_CMD",
      saved_presets_heading: "已保存的自定义智能体预设",
      define_custom_btn: "自定义智能体命令...",
      drawer_heading: "实时钩子状态流",
      drawer_resize: "上下拖动或按 ↑ ↓ 调整钩子流高度，双击恢复默认",
      hook_waiting: "等待钩子事件回调 (SessionStart / UserPromptSubmit / PreToolUse / PostToolUse / PermissionRequest / Stop)...",
      modal_custom_title: "启动智能体 / 自定义命令",
      launch_new: "新建会话",
      launch_continue: "继续最近的会话",
      launch_resume: "选择历史会话",
      modal_target_proj: "目标项目：",
      modal_quick_presets: "已保存预设（点击直接启动）",
      modal_cmd_label: "启动命令与参数",
      modal_cmd_ph: "例如 claude --continue  或  aider --model sonnet",
      modal_alias_label: "标签别名（可选）",
      modal_alias_ph: "默认取命令名",
      modal_driver_label: "钩子挂载器",
      drv_auto: "自动按命令名识别",
      drv_generic: "通用终端 (ENV + PTY)",
      modal_save_preset: "保存到 workspaces.toml 供下次一键启动",
      modal_font_title: "终端字体与文字间距",
      density_label: "文字疏密 · 终端、会话、日志与文件",
      density_compact: "紧凑",
      density_comfortable: "舒适",
      density_roomy: "宽松",
      font_preview: "› 检查 src/main.rs",
      font_preview_status: "  已完成 · 12 项测试通过",
      font_quick_picks: "常用 Nerd Font 字体（点击即选）",
      font_family_label: "首选字体名称",
      font_size_label: "字号 (px)",
      font_fallback_hint: "已内置 Pure Nerd Font 图标字体与微软雅黑中文回退，缺失图标自动补齐不乱码。",
      modal_rename_title: "修改终端对话名称",
      rename_input_label: "对话名称（留空使用智能体命名或自动标题）",
      rename_input_ph: "例如：登录鉴权重构 / 修 Bug #42",
      reset_auto_title_btn: "恢复自动标题",
      new_chat_hint: "新对话",
      cancel_btn: "取消",
      launch_btn: "立即启动",
      save_btn: "应用并保存",
      running_fmt: (n) => `${n} 运行中`,
      approval_fmt: (n) => `${n} 待审批`,
      hook_prefix: "挂载：",
      hook_live: "已收到回调",
      hook_pending: "等待回调",
      hook_codex_pending: "等待回调，请在 /hooks 检查授权",
      hook_pty: "终端活动检测",
      state_idle: "空闲",
      state_thinking: "思考中...",
      state_approve: (p) => (p ? `待确认: ${p}` : "等待权限确认"),
      state_done: (s) => (s ? `已完成 · ${s}` : "已完成（未读）"),
      state_exited: (c) => (c != null ? `已退出 (${c})` : "已退出"),
      project_fold: (name, collapsed) => `${collapsed ? "展开" : "折叠"}项目 ${name}`,
      project_count: (n) => `${n} 个会话`,
      tip_launch_in: (name) => `在 ${name} 中启动智能体`,
      tip_remove_proj: "从工作区移除项目",
      tip_rename: "重命名对话（或双击）",
      tip_respawn: "重启会话",
      tip_close: "关闭并保留历史记录",
      history: "历史会话",
      activate: "待激活 · 点击打开",
      copy_done: "已复制选中文本",
      open_link: "用系统应用打开此链接或路径？",
      copy_failed: "无法复制，请按 Ctrl+Shift+C",
      paste_failed: "无法读取剪贴板，请按 Ctrl+V",
      pick_history: "待激活 · 选择历史对话",
      forget: "从历史列表移除",
      tip_del_preset: "删除预设",
    },
    en: {
      metrics_btn: "Cockpit",
      all_models: "All models",
      live_sessions: "Current sessions",
      context_tab: "Context",
      history_scope: "All local projects · Including history",
      history_empty: "No local model usage records found.",
      history_refresh: "Refresh usage",
      history_skipped: "Unread files or directories",
      history_loading: "Reading local usage history…",
      history_note: "Sorted by tokens · Only known costs attributable to a model are included",
      metrics_title: "Agent Resource & Model Cockpit",
      metrics_live_poll: "2s Live",
      metrics_loading: "Sampling...",
      metrics_sessions_col: "SESSIONS",
      metrics_glance_col: "CACHE / RSS",
      metrics_sum_sessions: "Active / Total",
      metrics_sum_tokens: "Known Tokens",
      metrics_sum_hit: "Overall Cache Hit",
      metrics_sum_cost: "Known Cost",
      metrics_sum_res: "Total RSS / CPU",
      metrics_active_badge: "ACTIVE",
      metrics_focus_btn: "Focus Terminal",
      metrics_usage_card: "Conversation totals · Latest model",
      metrics_model_unknown: "Model unreported",
      model_breakdown: "Model usage · Entire conversation",
      model_column: "Model",
      request_count: "Requests",
      metrics_hit_rate: "Cache Hit Rate",
      metrics_hit_formula: "cache_read / total_in",
      metrics_total_tokens: "Total Tokens",
      metrics_requests_fmt: (n) => `${n} req${n === 1 ? "" : "s"}`,
      metrics_cost_label: "Est. Cost",
      metrics_cost_unknown: "Not reported",
      metrics_tok_cache_read: "Cache Read",
      metrics_tok_input: "Uncached In",
      metrics_tok_cache_write: "Cache Write",
      metrics_tok_output: "Output",
      metrics_no_usage_shell: "Interactive shell sessions do not invoke LLMs; tracking process tree occupancy and uptime.",
      metrics_no_usage_exited: "Session exited with no native model conversation usage record detected.",
      metrics_no_usage_pending: "No model usage recorded yet (waiting for first response flush or unsupported custom CLI).",
      metrics_res_card: "Process Tree Occupancy",
      metrics_act_card: "Hooks since launch",
      metrics_cpu: "CPU (100% per core)",
      metrics_rss: "Memory (RSS)",
      metrics_procs: "Processes",
      metrics_uptime: "Uptime",
      metrics_turns: "Turns",
      metrics_tools: "Tool Calls",
      metrics_failures: "Tool Errors",
      metrics_hook_status: "Telemetry",
      metrics_empty_title: "No Active Agent Sessions",
      metrics_empty_desc: "Launch an agent to inspect its token usage, cache hit rate and process resources.",
      metrics_na: "—",
      metrics_exited_res: "Exited",
      hooks_btn: "Hooks",
      theme_light: "Switch to Porcelain (light)",
      theme_dark: "Switch to Midnight (dark)",
      layouts: "Terminal layout",
      modes: { single: "Single", "split-h": "Side by side", "split-v": "Stacked", "main-stack": "Main + two", "grid-4": "Four panes" },
      fullscreen: "Enter fullscreen (F11)",
      exit_fullscreen: "Exit fullscreen (F11)",
      pane_select: (n) => `Pane ${n}: select session`,
      pane_empty: "Select a session",
      choose_pane: "Choose a pane",
      vacant: "Empty",
      keep_open: "The previous session stays open in the tab bar.",
      pane_clear: "Remove from pane (keep session)",
      pane_custom: "Custom",
      pane_promote: "Set as main pane",
      pane_main: "Main pane",
      pane_unpin: "Unpin main pane and restore equal sizes",
      main_badge_fmt: (n) => `Main 0${n}`,
      pane_zoom: "Expand pane",
      pane_restore: "Restore split view",
      projects_heading: "PROJECTS & AGENTS",
      add_project_btn: "Open Folder",
      add_project_folder_btn: "Open Project Folder...",
      quick_launch_in: "Quick Launch in",
      custom_cmd_btn: "Custom Agent Command / Presets...",
      rename_btn: "Rename",
      respawn_btn: "Respawn",
      pane_badge_fmt: (n) => `P0${n}`,
      empty_badge: "NATIVE CONPTY + XTERM.JS WORKSPACE",
      empty_title: "Select or Launch a Coding Agent",
      target_project_label: "Target project:",
      desc_claude: "Mounts ephemeral --settings lifecycle hooks without touching .claude/",
      desc_omp: "Mounts an ephemeral --hook extension for live tool, approval & turn events",
      desc_codex: "Review Agent Mux in /hooks for tool and approval events. Notify reports turn completion.",
      desc_agy: "Native tool and turn hooks with terminal approval detection. Use /resume for history.",
      agy_id: "Full conversation ID · Use /resume in agy to browse history",
      agy_resume: "Resume by ID",
      agy_usage: "Waiting for local Antigravity usage records. Check agent-mux-cli in /hooks.",
      shell_title: "Terminal Shell",
      desc_shell: "Interactive UTF-8 PowerShell / Bash with AGENT_MUX_HOOK_CMD preloaded",
      saved_presets_heading: "Saved Custom Agent Presets",
      define_custom_btn: "Define Custom Agent Command...",
      drawer_heading: "LIVE HOOK STREAM",
      drawer_resize: "Drag or press ↑ ↓ to resize the hook stream. Double-click to reset.",
      hook_waiting: "Waiting for hook events (SessionStart / UserPromptSubmit / PreToolUse / PostToolUse / PermissionRequest / Stop)...",
      modal_custom_title: "Launch Agent / Custom Command",
      launch_new: "New session",
      launch_continue: "Continue latest",
      launch_resume: "Choose a session",
      modal_target_proj: "Target Project:",
      modal_quick_presets: "Saved Presets (click to launch)",
      modal_cmd_label: "Command & Arguments",
      modal_cmd_ph: "e.g. claude --continue   or   aider --model sonnet",
      modal_alias_label: "Tab Label (optional)",
      modal_alias_ph: "Auto from command",
      modal_driver_label: "Hook Mounter",
      drv_auto: "Auto-detect from command",
      drv_generic: "Generic (ENV + PTY)",
      modal_save_preset: "Save to workspaces.toml reusable presets",
      modal_font_title: "Terminal font & text spacing",
      density_label: "Text density · Terminal, sessions, logs and files",
      density_compact: "Compact",
      density_comfortable: "Comfortable",
      density_roomy: "Roomy",
      font_preview: "› Check src/main.rs",
      font_preview_status: "  Done · 12 tests passed",
      font_quick_picks: "Common Nerd Fonts (click to fill)",
      font_family_label: "Primary Font Face",
      font_size_label: "Font Size (px)",
      font_fallback_hint: "Includes embedded Pure Nerd Font symbols and CJK fallbacks so missing icons never render as boxes.",
      modal_rename_title: "Rename Conversation",
      rename_input_label: "Conversation title (leave blank for the agent’s title or automatic title)",
      rename_input_ph: "e.g. OAuth2 Refactor / Fix Bug #42",
      reset_auto_title_btn: "Reset to Auto",
      new_chat_hint: "New chat",
      cancel_btn: "Cancel",
      launch_btn: "Launch Agent",
      save_btn: "Apply & Save",
      running_fmt: (n) => `${n} Running`,
      approval_fmt: (n) => `${n} Approval`,
      hook_prefix: "Hook: ",
      hook_live: "Callback received",
      hook_pending: "Waiting for callback",
      hook_codex_pending: "Waiting for callback; check /hooks",
      hook_pty: "Terminal activity",
      state_idle: "Idle",
      state_thinking: "Thinking...",
      state_approve: (p) => (p ? `Approve: ${p}` : "Approval Needed"),
      state_done: (s) => (s ? `Done · ${s}` : "Done (unread)"),
      state_exited: (c) => (c != null ? `Exited (${c})` : "Exited"),
      project_fold: (name, collapsed) => `${collapsed ? "Expand" : "Collapse"} project ${name}`,
      project_count: (n) => `${n} session${n === 1 ? "" : "s"}`,
      tip_launch_in: (name) => `Launch Agent in ${name}`,
      tip_remove_proj: "Remove project from workspace",
      tip_rename: "Rename Conversation (or double-click)",
      tip_respawn: "Respawn Session",
      tip_close: "Close and keep in history",
      history: "Session history",
      activate: "Inactive · Open",
      copy_done: "Selection copied",
      open_link: "Open this link or path in a system app?",
      copy_failed: "Copy failed. Press Ctrl+Shift+C.",
      paste_failed: "Clipboard unavailable. Press Ctrl+V.",
      pick_history: "Inactive · Pick conversation",
      forget: "Remove from history",
      tip_del_preset: "Delete Preset",
    },
  };

  const terminalThemes = {
    dark: {
      background: "#0b1120", foreground: "#f1f5f9",
      cursor: "#38bdf8", cursorAccent: "#0b1120",
      selectionBackground: "rgba(56, 189, 248, 0.28)",
      black: "#1e293b", red: "#f87171", green: "#4ade80", yellow: "#fbbf24",
      blue: "#60a5fa", magenta: "#c084fc", cyan: "#22d3ee", white: "#e2e8f0",
      brightBlack: "#64748b", brightRed: "#fca5a5", brightGreen: "#86efac", brightYellow: "#fde047",
      brightBlue: "#93c5fd", brightMagenta: "#d8b4fe", brightCyan: "#67e8f9", brightWhite: "#ffffff",
    },
    light: {
      background: "#fcfdfa", foreground: "#142f31",
      cursor: "#00695e", cursorAccent: "#fcfdfa",
      selectionBackground: "rgba(0, 116, 103, 0.22)",
      black: "#162d30", red: "#aa223a", green: "#146837", yellow: "#8c5300",
      blue: "#2357a2", magenta: "#814198", cyan: "#00675e", white: "#d8e3e0",
      brightBlack: "#536c6f", brightRed: "#c02b27", brightGreen: "#00784e", brightYellow: "#a14800",
      brightBlue: "#165cc2", brightMagenta: "#9a3374", brightCyan: "#007282", brightWhite: "#ffffff",
    },
  };
  let currentTheme = "dark";
  let currentLang = "zh";
  let currentFontPrimary = "JetBrainsMono NF";
  let currentFontSize = 14;
  const densities = {
    compact: { terminal: 1.08, code: 21 },
    comfortable: { terminal: 1.24, code: 24 },
    roomy: { terminal: 1.4, code: 27 },
  };
  let currentDensity = "comfortable";
  document.documentElement.dataset.density = currentDensity;
  const estimatedRowHeight = () => Math.ceil(currentFontSize * 1.25 * densities[currentDensity].terminal);
  /** @type {WebSocket | null} */
  let ws = null;
  /** @type {any | null} */
  let snapshot = null;

  const terminals = new Map();

  function buildFontStack(primaryFace) {
    const clean = (primaryFace || "JetBrainsMono NF").replace(/"/g, "").trim();
    const fallbacks = [
      clean,
      "JetBrainsMono NF",
      "JetBrainsMono Nerd Font",
      "JetBrainsMonoNL NF",
      "CaskaydiaCove NF",
      "CaskaydiaCove Nerd Font",
      "Cascadia Code NF",
      "Maple Mono NF CN",
      "Maple Mono NF",
      "Sarasa Term SC Nerd",
      "FiraCode NF",
      "FiraCode Nerd Font",
      "MesloLGS NF",
      "Hack NF",
      "Cascadia Mono",
      "Cascadia Code",
      "JetBrains Mono",
      "Consolas",
      "Pure Nerd Font",
      "Microsoft YaHei Mono",
      "Microsoft YaHei UI",
      "Microsoft YaHei",
      "Segoe UI Symbol",
    ];
    const seen = new Set();
    const unique = [];
    for (const f of fallbacks) {
      if (!f || seen.has(f.toLowerCase())) continue;
      seen.add(f.toLowerCase());
      unique.push(`"${f}"`);
    }
    unique.push("monospace");
    return unique.join(", ");
  }

  // DOM Elements
  const sidebarEl = document.getElementById("sidebar");
  const resizerEl = document.getElementById("sidebar-resizer");
  const projectTreeEl = document.getElementById("project-tree");
  const dockProjNameEl = document.getElementById("dock-project-name");
  const statRunningEl = document.getElementById("stat-running");
  const btnJumpUrgentEl = document.getElementById("btn-jump-urgent");
  const statUrgentTextEl = document.getElementById("stat-urgent-text");
  const titlebarContextEl = document.getElementById("titlebar-context");
  const fontBadgeLabelEl = document.getElementById("font-badge-label");
  const fontButton = document.getElementById("btn-font-settings");

  const themeBtn = document.getElementById("btn-theme-toggle");
  const langZhEl = document.getElementById("lang-zh");
  const langEnEl = document.getElementById("lang-en");
  const iconWinMaxEl = document.getElementById("icon-win-max");
  const iconWinRestoreEl = document.getElementById("icon-win-restore");

  const tabListEl = document.getElementById("tab-list");
  const btnMetricsCockpitEl = document.getElementById("btn-metrics-cockpit");
  const btnToggleHooksEl = document.getElementById("btn-toggle-hooks");
  const hookCountBadgeEl = document.getElementById("hook-count-badge");

  const inspectorEl = document.getElementById("session-inspector");
  const inspStatePillEl = document.getElementById("insp-state-pill");
  const inspCmdEl = document.getElementById("insp-cmd");
  const inspCwdEl = document.getElementById("insp-cwd");
  const inspHookModeEl = document.getElementById("insp-hook-mode");
  const btnRenameActiveEl = document.getElementById("btn-rename-active");
  const btnRespawnActiveEl = document.getElementById("btn-respawn-active");

  const stageEl = document.getElementById("terminal-stage");
  const layoutPicker = document.getElementById("layout-picker");
  const fullscreenBtn = document.getElementById("btn-fullscreen");
  const paneTemplate = document.getElementById("pane-template");
  const paneSlots = [];
  let zoomedNum = null;
  let selectedEmptySlot = null;
  let sessionDrag = null;
  const emptyStateEl = document.getElementById("empty-state");
  const emptyProjPathEl = document.getElementById("empty-project-path");
  const ipcEndpointLabelEl = document.getElementById("ipc-endpoint-label");
  const savedPresetsSecEl = document.getElementById("saved-presets-section");
  const emptyPresetsListEl = document.getElementById("empty-presets-list");

  const hookDrawerEl = document.getElementById("hook-drawer");
  const hookResizer = document.getElementById("hook-resizer");
  const drawerIpcAddrEl = document.getElementById("drawer-ipc-addr");
  const hookLogListEl = document.getElementById("hook-log-list");

  const modalBackdropEl = document.getElementById("modal-backdrop");
  const launchModalEl = document.getElementById("modal-launch");
  const historyModalEl = document.getElementById("modal-history");
  const launchChoices = [...launchModalEl.querySelectorAll("[data-launch-mode]")];
  const formCustomAgentEl = document.getElementById("modal-custom-agent");
  const modalTargetProjEl = document.getElementById("modal-target-project");
  const modalPresetsWrapEl = document.getElementById("modal-presets-wrap");
  const modalPresetsChipsEl = document.getElementById("modal-presets-chips");
  const inputCustomCmdEl = document.getElementById("input-custom-cmd");
  const inputCustomLabelEl = document.getElementById("input-custom-label");
  const selectCustomDriverEl = document.getElementById("select-custom-driver");
  const checkSavePresetEl = document.getElementById("check-save-preset");

  const formFontSettingsEl = document.getElementById("modal-font-settings");
  const inputFontFamilyEl = document.getElementById("input-font-family");
  const inputFontSizeEl = document.getElementById("input-font-size");
  const densityInput = formFontSettingsEl.elements.namedItem("density");
  const fontPreview = document.getElementById("font-preview");

  const formRenameSessionEl = document.getElementById("modal-rename-session");
  const inputSessionTitleEl = document.getElementById("input-session-title");
  const btnResetAutoTitleEl = document.getElementById("btn-reset-auto-title");

  const modalMetricsEl = document.getElementById("modal-metrics");
  const metricsLiveTextEl = document.getElementById("metrics-live-text");
  const metricsSummaryStripEl = document.getElementById("metrics-summary-strip");
  const metricsEmptyEl = document.getElementById("metrics-empty");
  const metricsSplitEl = document.getElementById("metrics-split");
  const metricsSessionListEl = document.getElementById("metrics-session-list");
  const metricsDetailEl = document.getElementById("metrics-detail");
  const toastContainerEl = document.getElementById("toast-container");

  let modalProjectIndex = 0;
  let modalTargetSlot = null;
  let renameTargetSessionNum = null;
  const historyView = document.getElementById("model-history");
  const historyTab = document.getElementById("metrics-all");
  const sessionsTab = document.getElementById("metrics-current");
  const refreshHistory = document.getElementById("refresh-models");
  const contextTab = document.getElementById("metrics-context");
  let metricsView = "history";
  const contextView = createContextView({
    compact: formatCompactInt, exact: formatExactInt,
    select(num) {
      metricsSelectedNum = num;
      renderContext();
      requestMetricsNow();
    },
  });
  let metricsPollTimer = null;
  let metricsSelectedNum = null;
  let latestMetricsByNum = new Map();
  let hasReceivedMetrics = false;

  function t() {
    return I18N[currentLang] || I18N.zh;
  }

  function applyStaticI18n() {
    const dict = t();
    document.documentElement.lang = currentLang === "en" ? "en" : "zh-CN";
    const light = currentTheme === "light";
    setToggle(themeBtn, light ? dict.theme_dark : dict.theme_light, light);
    fontButton.title = dict.modal_font_title;
    fontButton.setAttribute("aria-label", dict.modal_font_title);
    hookResizer.title = dict.drawer_resize;
    hookResizer.setAttribute("aria-label", dict.drawer_resize);
    langZhEl.classList.toggle("active", currentLang === "zh");
    langEnEl.classList.toggle("active", currentLang === "en");

    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const key = el.getAttribute("data-i18n");
      if (key && typeof dict[key] === "string") {
        el.textContent = dict[key];
      }
    });
    inputCustomCmdEl.placeholder = dict.modal_cmd_ph;
    inputCustomLabelEl.placeholder = dict.modal_alias_ph;
    if (inputSessionTitleEl) {
      inputSessionTitleEl.placeholder = dict.rename_input_ph;
    }
  }

  function formatSessionState(sess) {
    const dict = t();
    switch (sess.state_kind) {
      case "idle":
        return dict.state_idle;
      case "thinking":
        return dict.state_thinking;
      case "running_tool": {
        const tool = sess.state_tool || "tool";
        return sess.state_detail ? `${tool}: ${sess.state_detail}` : tool;
      }
      case "needs_approval":
        return dict.state_approve(sess.state_detail);
      case "completed_unread":
        return dict.state_done(sess.state_detail);
      case "exited":
        return dict.state_exited(sess.exit_code);
      default:
        return dict.state_idle;
    }
  }

  function sendCmd(payload) {
    if (payload.type === "select_session" || payload.type === "assign_pane_slot") {
      selectedEmptySlot = null;
    }
    if (ws && ws.readyState === WebSocket.OPEN) {
      ws.send(JSON.stringify(payload));
    }
  }

  function sendPtyInput(sessionNum, strData) {
    if (!ws || ws.readyState !== WebSocket.OPEN || !strData) return;
    const body = encoder.encode(strData);
    const frame = new Uint8Array(5 + body.length);
    frame[0] = 0x02;
    frame[1] = (sessionNum >>> 24) & 0xff;
    frame[2] = (sessionNum >>> 16) & 0xff;
    frame[3] = (sessionNum >>> 8) & 0xff;
    frame[4] = sessionNum & 0xff;
    frame.set(body, 5);
    ws.send(frame);
  }

  function estimateStageGeometry(slot = null) {
    const active = terminals.get(snapshot?.active_session_num);
    if (slot == null && active?.lastCols) {
      return { cols: active.lastCols, rows: active.lastRows };
    }
    const cell = paneSlots[slot]?.root;
    const rect = (cell || stageEl).getBoundingClientRect();
    const cols = Math.max(2, Math.floor((rect.width - (cell ? 28 : 38)) / (currentFontSize * 0.6)));
    const rows = Math.max(1, Math.floor((rect.height - (cell ? 41 : 18)) / estimatedRowHeight()));
    return { cols, rows };
  }

  // TUI programs often hard-code dark RGB surfaces instead of using the ANSI
  // palette. Recolor the rendered cells only; keep PTY data and scrollback intact.
  const porcelainStyles = new Map();
  const linear = Array.from({ length: 256 }, (_, i) =>
    i <= 10 ? i / 3294.6 : ((i / 255 + 0.055) / 1.055) ** 2.4);
  function luminance([r, g, b]) {
    return 0.2126 * linear[r] + 0.7152 * linear[g] + 0.0722 * linear[b];
  }

  function porcelainCell(fg, bg) {
    const rgb = value => value.match(/\d+/g).slice(0, 3).map(Number);
    const ink = rgb(fg);
    let paper = [252, 253, 250];
    const hasFill = bg !== "rgba(0, 0, 0, 0)" && bg !== "transparent";
    if (hasFill) {
      const [r, g, b] = rgb(bg);
      if (Math.max(r, g, b) < 85 || Math.max(r, g, b) - Math.min(r, g, b) < 22) {
        paper = [232, 240, 238];
      } else if (r > g && g > b && r - b > 60) {
        paper = [255, 241, 211];
      } else {
        paper = [r, g, b].map((c, i) => Math.round(0.14 * c + 0.86 * paper[i]));
      }
    }
    // Preserve syntax hues, darkening toward deep teal until contrast is ≥ 4.5:1.
    const limit = (luminance(paper) + 0.05) / 4.5 - 0.05;
    const base = [20, 47, 49];
    let color = ink;
    for (let step = 1; luminance(color) > limit && step <= 10; step++) {
      color = ink.map((c, i) => Math.round(c + (base[i] - c) * step / 10));
    }
    return [color === ink && !hasFill ? "" : `rgb(${color})`, hasFill ? `rgb(${paper})` : ""];
  }

  function bindTerminalPalette(pane) {
    const rows = pane.querySelector(".xterm-rows");
    // xterm's redraw-only passes (focus, resize, cursor blink) can replace
    // DOM cells without firing onRender. Observe replacements before paint.
    const observer = new MutationObserver(changes => {
      const updates = [];
      for (const change of changes) {
        for (const span of change.addedNodes) {
          if (span.nodeName !== "SPAN" || !span.isConnected || span.classList.contains("xterm-cursor")) continue;
          if (!span.style.color && !span.style.backgroundColor && !span.className.includes("xterm-fg-") &&
              !span.className.includes("xterm-bg-")) continue;
          const key = `${span.className}|${span.style.color}|${span.style.backgroundColor}`;
          let pair = porcelainStyles.get(key);
          if (!pair) {
            const css = getComputedStyle(span);
            pair = porcelainCell(css.color, css.backgroundColor);
            if (porcelainStyles.size >= 2048) porcelainStyles.clear();
            porcelainStyles.set(key, pair);
          }
          if (pair[0] || pair[1]) updates.push([span, pair]);
        }
      }
      for (const [span, [fg, bg]] of updates) {
        if (fg) span.style.setProperty("--cell-ink", fg);
        if (bg) span.style.setProperty("--cell-paper", bg);
        span.classList.add("porcelain-cell");
      }
    });
    function setLight(enabled) {
      if (enabled) observer.observe(rows, { childList: true, subtree: true });
      else observer.disconnect();
    }
    setLight(currentTheme === "light");
    return setLight;
  }

  function bindImeAnchor(term, pane) {
    const input = term.textarea;
    const helpers = input.parentElement;
    let lastX, lastY, lastHeight;

    function sync() {
      if (document.activeElement !== input || !pane.classList.contains("visible")) return;
      const cursor = pane.querySelector(".xterm-cursor");
      // During a TUI repaint the hidden hardware cursor can be parked at
      // the last output cell. Keep the last visible caret until it returns.
      if (!cursor || !cursor.offsetHeight) return;
      const rect = cursor.getBoundingClientRect();
      const origin = helpers.getBoundingClientRect();
      const x = rect.left - origin.left;
      const y = rect.top - origin.top;
      if (x === lastX && y === lastY && rect.height === lastHeight) return;
      lastX = x;
      lastY = y;
      lastHeight = rect.height;
      helpers.style.setProperty("--ime-x", `${x}px`);
      helpers.style.setProperty("--ime-y", `${y}px`);
      helpers.style.setProperty("--ime-height", `${rect.height}px`);
      helpers.classList.add("ime-anchored");
    }

    input.addEventListener("focus", sync);
    input.addEventListener("compositionstart", sync, true);
    input.addEventListener("keydown", ev => {
      if (ev.isComposing || ev.keyCode === 229) sync();
    }, true);
    term.onRender(sync);
    term.onResize(() => {
      helpers.classList.remove("ime-anchored");
      lastHeight = undefined;
    });
  }

  // xterm handles OSC 8 first. Plain text needs a provider that maps UTF-16
  // offsets back to terminal cells (wide glyphs, combining marks and wraps).
  function terminalLinks(term, row, activate) {
    const buf = term.buffer.active;
    let first = row - 1;
    let last = first;
    while (first > 0 && buf.getLine(first)?.isWrapped && row - first < 32) first--;
    while (last - first < 64 && buf.getLine(last + 1)?.isWrapped) last++;
    let text = "";
    for (let y = first; y <= last; y++) {
      const line = buf.getLine(y);
      if (!line) return [];
      text += line.translateToString(y === last);
    }
    const pattern = /(?:https?|file):\/\/[^\s<>"'`，。！？；]+|(?<quote>["'`])(?<path>(?:[a-z]:[\\/]|\.{0,2}[\\/]|[\w.-]+[\\/])[^"'`]+)\k<quote>|(?:[a-z]:[\\/]|\.{0,2}[\\/]|(?<![\w.-])[\w.-]+[\\/])[^\s<>"'`，。！？；]+|(?<![\w.-])[\w.-]+\.(?:png|jpe?g|webp|gif|pdf|md|txt|log)\b/gi;
    const links = [];
    let y = first, x = 0, offset = 0;
    const cell = buf.getNullCell();
    function position(index) {
      for (; y <= last; y++, x = 0) {
        const line = buf.getLine(y);
        for (; x < line.length; x++) {
          line.getCell(x, cell);
          if (!cell.getWidth()) continue;
          const length = cell.getChars().length || 1;
          if (index < offset + length) return { x: x + 1, y: y + 1 };
          offset += length;
        }
      }
    }
    for (const match of text.matchAll(pattern)) {
      const quoted = match.groups.path;
      let target = quoted || match[0].replace(/[.,;:!?\]}]+$/, "");
      if (!quoted && target.endsWith(")") && !target.includes("(")) target = target.slice(0, -1);
      if (target.length < 2) continue;
      const index = match.index + (quoted ? 1 : 0);
      const start = position(index);
      const end = position(index + target.length - 1);
      if (start && end && start.y <= row && end.y >= row) {
        links.push({ text: target, range: { start, end }, activate });
      }
    }
    return links;
  }

  function ensureTerminal(sessionNum, slot = -1) {
    const existing = terminals.get(sessionNum);
    if (existing) return existing;

    const pane = document.createElement("div");
    pane.className = "term-pane";
    pane.dataset.num = String(sessionNum);
    if (slot >= 0) {
      pane.style.gridArea = `p${slot}`;
      pane.classList.add("visible");
    }
    pane.addEventListener("mousedown", (ev) => {
      if (ev.button === 2 && !ev.shiftKey) ev.stopPropagation();
      if (selectedEmptySlot != null || snapshot?.active_session_num !== sessionNum) {
        sendCmd({ type: "select_session", session_num: sessionNum });
      }
      term.focus();
    }, true);
    stageEl.appendChild(pane);

    function activate(ev, target) {
      if (ev.button !== 0 || !ev.isTrusted || term.hasSelection()) return;
      if (window.confirm(`${t().open_link}\n\n${target}`)) {
        sendCmd({ type: "open_link", session_num: sessionNum, target });
      }
    }

    const term = new window.Terminal({
      fontFamily: buildFontStack(currentFontPrimary),
      fontSize: currentFontSize,
      lineHeight: densities[currentDensity].terminal,
      customGlyphs: true,
      rescaleOverlappingGlyphs: true,
      cursorBlink: true,
      cursorStyle: "block",
      cursorInactiveStyle: "outline",
      scrollback: 8000,
      // ConPTY repaints from the old top row when a pane grows. Don't pull
      // history into the extra rows where that repaint would overwrite it.
      windowsPty: navigator.platform === "Win32" ? { backend: "conpty" } : {},
      linkHandler: { allowNonHttpProtocols: true, activate },
      allowProposedApi: true,
      macOptionIsMeta: true,
      theme: terminalThemes[currentTheme],
      minimumContrastRatio: 1,
    });

    const fit = new window.FitAddon.FitAddon();
    term.loadAddon(fit);

    if (window.Unicode11Addon && window.Unicode11Addon.Unicode11Addon) {
      const unicode11 = new window.Unicode11Addon.Unicode11Addon();
      term.loadAddon(unicode11);
      term.unicode.activeVersion = "11";
    }

    term.open(pane);
    term.parser.registerCsiHandler({ final: "J" }, params => {
      // ED 3 discards scrollback, but xterm leaves user scrolling latched.
      // Release it before the agent streams the replacement screen.
      if (params[0] === 3 && term.buffer.active.type === "normal") {
        term._core._bufferService.isUserScrolling = false;
      }
      return false;
    });
    term.registerLinkProvider({
      provideLinks(row, done) { done(terminalLinks(term, row, activate)); },
    });
    bindImeAnchor(term, pane);
    const setLight = bindTerminalPalette(pane);

    async function copySelection() {
      const selected = term.getSelection();
      if (!selected) return;
      try {
        await navigator.clipboard.writeText(selected);
        if (pane.isConnected && term.getSelection() === selected) term.clearSelection();
        showToast("success", t().copy_done);
      } catch {
        showToast("error", t().copy_failed);
      }
    }

    pane.addEventListener("contextmenu", async (ev) => {
      if (ev.shiftKey) return;
      ev.preventDefault();
      ev.stopPropagation();
      if (term.hasSelection()) return copySelection();
      term.focus();
      try {
        const text = await navigator.clipboard.readText();
        if (text && pane.isConnected && document.activeElement === term.textarea) {
          term.paste(text);
        }
      } catch {
        showToast("error", t().paste_failed);
      }
    }, true);

    term.attachCustomKeyEventHandler((ev) => {
      if (ev.type !== "keydown") return true;
      if (ev.ctrlKey && !ev.altKey && (ev.key === "c" || ev.key === "C")) {
        if (ev.shiftKey || term.hasSelection()) {
          ev.preventDefault();
          copySelection();
          return false;
        }
      }
      if (ev.altKey && (ev.key === "u" || ev.key === "U")) {
        jumpToUrgent();
        return false;
      }
      return true;
    });

    term.onData((data) => {
      sendPtyInput(sessionNum, data);
    });

    term.onTitleChange((title) => {
      sendCmd({ type: "osc_title", session_num: sessionNum, title });
    });

    const record = { term, fit, pane, setLight, lastCols: 0, lastRows: 0 };
    terminals.set(sessionNum, record);
    resizeObserver.observe(pane);
    return record;
  }

  function applyFontToAllTerminals() {
    const stack = buildFontStack(currentFontPrimary);
    for (const [num, entry] of terminals.entries()) {
      entry.term.options.fontFamily = stack;
      entry.term.options.fontSize = currentFontSize;
      entry.term.options.lineHeight = densities[currentDensity].terminal;
      if (typeof entry.term.clearTextureAtlas === "function") {
        entry.term.clearTextureAtlas();
      }
      entry.term.refresh(0, Math.max(0, entry.term.rows - 1));
      fitSingleTerminal(num, entry);
    }
  }

  // Ensure embedded Pure Nerd Font WOFF2 finishes decoding and purge any cached fallback glyph textures
  if (document.fonts) {
    Promise.allSettled([
      document.fonts.load('14px "Pure Nerd Font"'),
      document.fonts.ready,
    ]).then(applyFontToAllTerminals);
  }

  function fitPreservingScroll(term, fit) {
    const buf = term.buffer.active;
    if (buf.type !== "normal") return fit.fit();

    const oldCols = term.cols;
    const oldRows = term.rows;
    let marker;
    let offset = 0;
    if (buf.viewportY < buf.baseY) {
      // Reflow can delete continuation rows. Anchor the logical line instead.
      let first = buf.viewportY;
      while (first > 0 && buf.getLine(first).isWrapped) first--;
      offset = (buf.viewportY - first) * oldCols;
      marker = term.registerMarker(first - buf.baseY - buf.cursorY);
    }

    try {
      fit.fit();
      if (term.cols === oldCols && term.rows === oldRows) return;
      let target = buf.baseY;
      if (marker) {
        target = Math.max(0, marker.line);
        while (!marker.isDisposed && offset >= term.cols && target < buf.baseY &&
               buf.getLine(target + 1).isWrapped) {
          target++;
          offset -= term.cols;
        }
        target = Math.min(target, buf.baseY);
      }

      // Bundled xterm queues a scrollbar sync using the pre-reflow display
      // row. Invalidate it and move the buffer, not the stale pixel scrollbar
      // that public scrollToLine/scrollToBottom use until the next paint.
      const core = term._core;
      core._viewport._latestYDisp = undefined;
      const delta = target - buf.viewportY;
      core._bufferService.scrollLines(target === buf.baseY ? Math.max(0, delta) : delta);
    } finally {
      marker?.dispose();
    }
  }

  function fitSingleTerminal(sessionNum, entry) {
    if (!entry.pane.classList.contains("visible") ||
        !entry.pane.clientWidth || !entry.pane.clientHeight) return;
    fitPreservingScroll(entry.term, entry.fit);
    const { cols, rows } = entry.term;
    if (cols !== entry.lastCols || rows !== entry.lastRows) {
      entry.lastCols = cols;
      entry.lastRows = rows;
      sendCmd({ type: "resize_pty", session_num: sessionNum, cols, rows });
    }
  }

  function fitAllTerminals(forceRepaint = false) {
    for (const [num, entry] of terminals.entries()) {
      fitSingleTerminal(num, entry);
      if (forceRepaint && entry.pane.classList.contains("visible")) {
        try {
          entry.term.refresh(0, Math.max(0, entry.term.rows - 1));
        } catch (_) {}
      }
    }
  }

  function scheduleLayoutRefit() {
    requestAnimationFrame(() => {
      fitAllTerminals(true);
      setTimeout(() => fitAllTerminals(true), 60);
    });
  }

  function setToggle(button, label, pressed) {
    button.title = label;
    button.setAttribute("aria-label", label);
    button.setAttribute("aria-pressed", String(pressed));
  }

  function syncFullscreen() {
    const full = snapshot?.native_window ? snapshot.is_fullscreen : Boolean(document.fullscreenElement);
    document.body.classList.toggle("is-fullscreen", full);
    setToggle(fullscreenBtn, full ? t().exit_fullscreen : t().fullscreen, full);
  }

  async function toggleFullscreen() {
    if (snapshot?.native_window) {
      sendCmd({ type: "window_control", action: "toggle_fullscreen" });
    } else {
      try {
        if (document.fullscreenElement) await document.exitFullscreen();
        else await document.documentElement.requestFullscreen();
      } catch (err) {
        showToast("error", err.message);
      }
    }
  }

  document.addEventListener("fullscreenchange", syncFullscreen);
  fullscreenBtn.addEventListener("click", () => {
    fullscreenBtn.blur();
    toggleFullscreen();
    focusActiveTerminal();
  });

  layoutPicker.addEventListener("click", (event) => {
    const button = event.target.closest("[data-grid]");
    if (!button) return;
    button.blur();
    zoomedNum = null;
    sendCmd({ type: "set_grid_mode", mode: button.dataset.grid });
    scheduleTerminalFocus();
  });

  function createPaneSlot(slot) {
    const root = paneTemplate.content.firstElementChild.cloneNode(true);
    const select = root.querySelector("select");
    const pin = root.querySelector(".pane-main");
    const rename = root.querySelector(".pane-rename");
    const zoom = root.querySelector(".pane-zoom");
    const state = root.querySelector(".state-chip");
    const launch = root.querySelector(".pane-launch");
    const custom = root.querySelector(".pane-custom");
    const project = root.querySelector(".pane-project");
    root.dataset.slot = String(slot);
    root.querySelector(".pane-index").textContent = String(slot + 1).padStart(2, "0");

    select.addEventListener("change", () => {
      const value = select.value;
      select.blur();
      if (value.startsWith("history:")) {
        activateHistory(Number(value.slice(8)), slot);
        return;
      }
      zoomedNum = null;
      sendCmd({ type: "assign_pane_slot", slot, session_num: Number(value) || null });
      scheduleTerminalFocus();
    });
    root.addEventListener("click", (ev) => {
      if (ev.target.closest("select,button")) return;
      const num = snapshot?.pane_slots?.[slot];
      if (num != null) {
        sendCmd({ type: "select_session", session_num: num });
        terminals.get(num)?.term.focus();
      } else {
        selectedEmptySlot = slot;
        root.tabIndex = -1;
        root.focus({ preventScroll: true });
        syncTerminalsWithSnapshot(snapshot);
      }
    });
    pin.addEventListener("click", () => {
      pin.blur();
      zoomedNum = null;
      sendCmd({ type: "set_main_pane", slot: snapshot.main_slot === slot ? null : slot });
    });
    rename.addEventListener("click", () => {
      rename.blur();
      const num = snapshot?.pane_slots?.[slot];
      const sess = snapshot?.sessions?.find((s) => s.num === num);
      if (sess) openRenameSessionModal(sess);
    });
    root.querySelector(".pane-header").addEventListener("dblclick", (ev) => {
      if (ev.target.closest("select,button")) return;
      const num = snapshot?.pane_slots?.[slot];
      const sess = snapshot?.sessions?.find((s) => s.num === num);
      if (sess) openRenameSessionModal(sess);
    });
    zoom.addEventListener("click", () => {
      zoom.blur();
      const num = snapshot.pane_slots[slot];
      zoomedNum = zoomedNum == null ? num : null;
      if (num !== snapshot.active_session_num) {
        sendCmd({ type: "select_session", session_num: num });
      } else {
        syncTerminalsWithSnapshot(snapshot);
        scheduleLayoutRefit();
        scheduleTerminalFocus();
      }
    });
    for (const btn of launch.querySelectorAll("[data-agent]")) {
      btn.addEventListener("click", () => spawnBuiltinInSelected(btn.dataset.agent, slot));
    }
    custom.addEventListener("click", () => openCustomAgentModal(snapshot.selected_project_index, slot));
    // Insert pane-slot BEFORE any .term-pane in DOM as belt-and-suspenders alongside z-index
    const firstTermPane = stageEl.querySelector(".term-pane");
    if (firstTermPane) {
      stageEl.insertBefore(root, firstTermPane);
    } else {
      stageEl.appendChild(root);
    }
    return { root, select, pin, rename, zoom, state, launch, custom, project };
  }

  // Dividers share CSS grid lines with the panes. Their hit areas extend
  // over both neighbours without consuming terminal rows or columns.
  let dividerKey = "";
  let dividerDrag = null;
  let cuts = [];
  const dividers = [];

  function syncDividers(snap) {
    const mode = stageEl.dataset.mode;
    const stacked = mode === "grid-4" && snap.main_slot != null;
    const layout = stacked ? "grid-stack" : mode;
    const key = `${layout}:${snap.main_slot}:${snap.language}:${currentFontSize}:${currentDensity}`;
    if (key === dividerKey) return;
    dividerKey = key;
    dividerDrag = null;
    for (const el of dividers) el.remove();
    dividers.length = 0;
    stageEl.style.gridTemplateColumns = "";
    stageEl.style.gridTemplateRows = "";
    if (mode === "single") return;

    const side = stacked || mode === "main-stack";
    const cols = mode === "split-v" ? 1 : 2;
    const rows = stacked ? 3 : mode === "split-h" ? 1 : 2;
    // Leave room for the header, pane insets and four text rows before
    // allocating spare height to the drawer. Shrink evenly on tiny screens.
    const minHeight = 42 + estimatedRowHeight() * 4;
    const minWidth = Math.max(180, 28 + currentFontSize * 7);
    stageEl.style.setProperty("--min-stage", `${rows * minHeight + rows - 1}px`);
    const split = snap.main_slot === 0 ? 600 : snap.main_slot === 1 ? 400 : 500;
    const defaults = [side ? 600 : mode === "split-h" ? split : 500,
      stacked ? 333 : mode === "split-v" ? split : 500, stacked ? 667 : 1000];
    const saved = snap.pane_sizes[layout];
    cuts = saved && saved[0] >= 100 && saved[0] <= 900 && saved[1] >= 100 &&
      saved[2] - saved[1] >= 100 && (!stacked || saved[2] <= 900) ? [...saved] : defaults.slice();

    function applyCuts() {
      const tracks = (min, ...sizes) => {
        const floor = `min(${min}px, calc((100% - ${sizes.length - 1}px) / ${sizes.length}))`;
        return sizes.map(n => `minmax(${floor}, ${n}fr)`).join(" ");
      };
      if (cols === 2) stageEl.style.gridTemplateColumns = tracks(minWidth, cuts[0], 1000 - cuts[0]);
      if (rows === 2) stageEl.style.gridTemplateRows = tracks(minHeight, cuts[1], 1000 - cuts[1]);
      if (rows === 3) stageEl.style.gridTemplateRows = tracks(minHeight, cuts[1], cuts[2] - cuts[1], 1000 - cuts[2]);
      for (const el of dividers) el.setAttribute("aria-valuenow", Math.round(cuts[el.dataset.cut] / 10));
    }

    function save() {
      sendCmd({ type: "resize_panes", layout, sizes: cuts });
      scheduleLayoutRefit();
    }

    function addDivider(i) {
      const vertical = i === 0;
      const el = document.createElement("div");
      el.className = "pane-divider";
      el.dataset.cut = i;
      el.tabIndex = 0;
      el.setAttribute("role", "separator");
      el.setAttribute("aria-orientation", vertical ? "vertical" : "horizontal");
      el.title = currentLang === "zh" ? "拖动调整窗格大小，双击恢复默认" : "Drag to resize panes, double-click to reset";
      el.setAttribute("aria-label", el.title);
      el.style.gridColumn = vertical ? "1 / 2" : side ? "2 / 3" : "1 / -1";
      el.style.gridRow = vertical ? "1 / -1" : `${i} / ${i + 1}`;
      function resize(value) {
        const length = vertical ? stageEl.clientWidth : stageEl.clientHeight;
        const low = i === 2 ? cuts[1] : 0;
        const high = i === 1 && stacked ? cuts[2] : 1000;
        const min = Math.min(Math.floor((high - low) / 2),
          Math.max(100, Math.ceil((vertical ? minWidth : minHeight) * 1000 / length)));
        const next = Math.max(low + min, Math.min(high - min, Math.round(value)));
        if (next === cuts[i]) return;
        cuts[i] = next;
        applyCuts();
      }
      el.addEventListener("pointerdown", ev => {
        if (ev.button !== 0 || dividerDrag) return;
        ev.preventDefault();
        el.setPointerCapture(ev.pointerId);
        dividerDrag = { id: ev.pointerId, pos: vertical ? ev.clientX : ev.clientY, start: cuts[i] };
        el.classList.add("dragging");
      });
      el.addEventListener("pointermove", ev => {
        if (dividerDrag?.id !== ev.pointerId) return;
        const delta = (vertical ? ev.clientX : ev.clientY) - dividerDrag.pos;
        resize(dividerDrag.start + delta * 1000 / (vertical ? stageEl.clientWidth : stageEl.clientHeight));
      });
      el.addEventListener("lostpointercapture", ev => {
        if (dividerDrag?.id !== ev.pointerId) return;
        const changed = dividerDrag.start !== cuts[i];
        dividerDrag = null;
        el.classList.remove("dragging");
        if (changed) save();
      });
      el.addEventListener("dblclick", () => {
        if (vertical) cuts[0] = defaults[0];
        else [cuts[1], cuts[2]] = defaults.slice(1);
        applyCuts();
        save();
      });
      el.addEventListener("keydown", ev => {
        const keys = vertical ? ["ArrowLeft", "ArrowRight"] : ["ArrowUp", "ArrowDown"];
        if (!keys.includes(ev.key)) return;
        ev.preventDefault();
        resize(cuts[i] + (ev.key === keys[0] ? -20 : 20));
        save();
      });
      stageEl.appendChild(el);
      dividers.push(el);
    }
    if (cols === 2) addDivider(0);
    for (let i = 1; i < rows; i++) addDivider(i);
    applyCuts();
  }

  function syncPaneSlots(snap) {
    const dict = t();
    layoutPicker.setAttribute("aria-label", dict.layouts);
    for (const button of layoutPicker.children) {
      const mode = button.dataset.grid;
      setToggle(button, dict.modes[mode], mode === snap.grid_mode);
    }
    if (snap.grid_mode === "single" || !snap.pane_slots.includes(zoomedNum)) zoomedNum = null;
    const multi = snap.grid_mode !== "single";
    stageEl.classList.toggle("multi", multi);
    stageEl.classList.toggle("zoomed", zoomedNum != null);
    stageEl.dataset.mode = zoomedNum == null ? snap.grid_mode : "single";
    stageEl.dataset.main = snap.main_slot ?? "";
    syncDividers(snap);
    emptyStateEl.classList.toggle("hidden", multi || snap.active_session_num != null);
    inspectorEl.classList.toggle("hidden", multi || snap.active_session_num == null);

    const count = multi ? snap.pane_slots.length : 0;
    while (paneSlots.length < count) paneSlots.push(createPaneSlot(paneSlots.length));
    while (paneSlots.length > count) paneSlots.pop().root.remove();
    if (!multi) return;

    const choices = snap.sessions.map((s) => {
      const display = s.conversation_title
        ? `${s.conversation_title}  (${s.label} #${s.num})`
        : `${s.label} #${s.num}  @${s.project_name}`;
      return { value: String(s.num), text: display };
    });
    for (const proj of snap.projects) {
      for (const entry of proj.history) {
        const name = entry.title || `${entry.label} #${entry.id}`;
        choices.push({ value: `history:${entry.id}`, text: `${dict.history} · ${name} @${proj.name}` });
      }
    }
    paneSlots.forEach(({ root, select, pin, rename, zoom, state, launch, custom, project }, slot) => {
      const num = snap.pane_slots[slot];
      const sess = snap.sessions.find((s) => s.num === num);
      root.classList.toggle("hidden", zoomedNum != null && zoomedNum !== num);
      root.style.gridArea = `p${zoomedNum == null ? slot : 0}`;
      root.classList.toggle("active", selectedEmptySlot != null
        ? selectedEmptySlot === slot : num != null && num === snap.active_session_num);
      select.setAttribute("aria-label", dict.pane_select(slot + 1));
      // Keep the native list open across periodic status snapshots.
      if (document.activeElement !== select) {
        const emptyText = sess ? dict.pane_clear : dict.pane_empty;
        if (!select.length) select.add(new Option(emptyText, ""));
        if (select.options[0].text !== emptyText) select.options[0].text = emptyText;
        choices.forEach(({ text, value }, i) => {
          const option = select.options[i + 1];
          if (!option) select.add(new Option(text, value));
          else if (option.value !== value || option.text !== text) {
            option.text = text;
            option.value = value;
          }
        });
        select.length = choices.length + 1;
        select.value = num == null ? "" : String(num);
        select.title = select.selectedOptions[0].text;
        select.disabled = !choices.length;
      }
      state.className = sess ? `state-chip state-${sess.state_kind}` : "state-chip hidden";
      const isMain = slot === snap.main_slot;
      pin.classList.toggle("hidden", !sess);
      pin.disabled = isMain && snap.grid_mode === "main-stack";
      setToggle(pin, pin.disabled ? dict.pane_main : isMain ? dict.pane_unpin : dict.pane_promote, isMain);
      rename.classList.toggle("hidden", !sess);
      rename.title = dict.tip_rename;
      rename.setAttribute("aria-label", dict.tip_rename);
      zoom.classList.toggle("hidden", !sess);
      launch.classList.toggle("hidden", Boolean(sess));
      if (sess) {
        state.textContent = state.title = formatSessionState(sess);
        setToggle(zoom, zoomedNum == null ? dict.pane_zoom : dict.pane_restore, zoomedNum != null);
      } else {
        const proj = snap.projects[snap.selected_project_index] || snap.projects[0];
        project.textContent = proj ? `${dict.quick_launch_in} ${proj.name}` : "";
        custom.textContent = `+ ${dict.pane_custom}`;
      }
    });
  }

  function syncTerminalsWithSnapshot(snap) {
    const aliveNums = new Set(snap.sessions.map((s) => s.num));

    for (const [num, entry] of terminals.entries()) {
      if (!aliveNums.has(num)) {
        try {
          entry.setLight(false);
          entry.term.dispose();
        } catch (_) {}
        resizeObserver.unobserve(entry.pane);
        entry.pane.remove();
        terminals.delete(num);
      }
    }

    syncPaneSlots(snap);
    const visible = zoomedNum == null ? snap.pane_slots : [zoomedNum];
    let geometryDirty = false;
    for (const sess of snap.sessions) {
      const slot = visible.indexOf(sess.num);
      const { pane } = ensureTerminal(sess.num, slot);
      const targetArea = slot >= 0 ? `p${slot}` : "p0";
      const wasVisible = pane.classList.contains("visible");
      if ((slot >= 0) !== wasVisible || pane.style.gridArea !== targetArea) {
        geometryDirty = true;
      }
      pane.classList.toggle("active", selectedEmptySlot == null && sess.num === snap.active_session_num);
      pane.classList.toggle("visible", slot >= 0);
      pane.style.gridArea = targetArea;
    }
    if (geometryDirty) {
      scheduleLayoutRefit();
    }
  }

  function focusActiveTerminal() {
    if (selectedEmptySlot != null || sessionDrag || files.ownsFocus()) return;
    if (!snapshot || snapshot.active_session_num == null) return;
    if (!modalBackdropEl.classList.contains("hidden")) return;
    const activeEntry = terminals.get(snapshot.active_session_num);
    if (!activeEntry) return;

    if (document.activeElement?.matches("select, input, button:focus-visible, [role=separator]")) return;
    activeEntry.term.focus();
  }

  function scheduleTerminalFocus() {
    focusActiveTerminal();
    requestAnimationFrame(() => {
      fitAllTerminals();
      focusActiveTerminal();
      setTimeout(focusActiveTerminal, 35);
    });
  }

  function formatElapsed(secs) {
    if (secs < 60) return `${secs}s`;
    if (secs < 3600) return `${Math.floor(secs / 60)}m`;
    return `${Math.floor(secs / 3600)}h`;
  }

  function renderSnapshot(snap) {
    const prevActive = snapshot?.active_session_num;
    const layoutChanged =
      snapshot?.grid_mode !== snap.grid_mode ||
      snapshot?.main_slot !== snap.main_slot ||
      snapshot?.is_fullscreen !== snap.is_fullscreen ||
      snapshot?.show_hook_drawer !== snap.show_hook_drawer;
    if (
      snapshot?.grid_mode !== snap.grid_mode ||
      (prevActive !== snap.active_session_num && zoomedNum !== snap.active_session_num)
    ) {
      zoomedNum = null;
    }
    if (selectedEmptySlot != null && (snapshot?.grid_mode !== snap.grid_mode ||
        snap.pane_slots[selectedEmptySlot] !== null || prevActive !== snap.active_session_num)) {
      selectedEmptySlot = null;
    }
    snapshot = snap;
    // 1. Appearance
    if (currentTheme !== snap.theme) {
      currentTheme = snap.theme;
      document.documentElement.dataset.theme = currentTheme;
      for (const { term, setLight } of terminals.values()) {
        setLight(currentTheme === "light");
        term.options.theme = terminalThemes[currentTheme];
        term.refresh(0, term.rows - 1);
      }
    }
    currentLang = snap.language === "en" ? "en" : "zh";
    applyStaticI18n();
    syncFullscreen();


    const nextFont = snap.font_family || "JetBrainsMono NF";
    const nextSize = snap.font_size || 14;
    fontBadgeLabelEl.textContent = nextFont;
    fontBadgeLabelEl.title = `${nextFont} (${nextSize}px)`;
    if (nextFont !== currentFontPrimary || nextSize !== currentFontSize || snap.text_density !== currentDensity) {
      currentFontPrimary = nextFont;
      currentFontSize = nextSize;
      currentDensity = snap.text_density;
      document.documentElement.dataset.density = currentDensity;
      applyFontToAllTerminals();
    }

    document.body.classList.toggle("is-maximized", Boolean(snap.is_maximized));
    iconWinMaxEl.classList.toggle("hidden", Boolean(snap.is_maximized));
    iconWinRestoreEl.classList.toggle("hidden", !snap.is_maximized);

    // 2. Persisted layout dimensions
    if (!isDraggingSidebar && snap.sidebar_width >= 200) {
      sidebarEl.style.width = `${snap.sidebar_width}px`;
    }
    hookDrawerEl.classList.toggle("hidden", !snap.show_hook_drawer);
    if (!drawerDrag) setDrawerHeight(snap.hook_drawer_height);
    btnToggleHooksEl.classList.toggle("active", snap.show_hook_drawer);

    // 3. Global counters
    const dict = t();
    let runningCount = 0;
    let urgentCount = 0;
    for (const s of snap.sessions) {
      if (s.is_active) runningCount++;
      if (s.is_urgent) urgentCount++;
    }

    statRunningEl.innerHTML = "";
    const runDot = document.createElement("span");
    runDot.className = `dot ${runningCount > 0 ? "dot-running_tool" : "dot-idle"}`;
    const runTxt = document.createElement("span");
    runTxt.textContent = dict.running_fmt(runningCount);
    statRunningEl.append(runDot, runTxt);

    if (urgentCount > 0) {
      btnJumpUrgentEl.classList.remove("hidden");
      statUrgentTextEl.textContent = dict.approval_fmt(urgentCount);
    } else {
      btnJumpUrgentEl.classList.add("hidden");
    }

    // 4. Selected project & Titlebar context
    const selProj = snap.projects[snap.selected_project_index] || snap.projects[0];
    files.sync(selProj, currentLang, currentTheme, densities[currentDensity].code);
    if (selProj) {
      dockProjNameEl.textContent = selProj.name;
      dockProjNameEl.title = selProj.path;
      emptyProjPathEl.textContent = selProj.path;
    }
    const activeSess = snap.sessions.find((s) => s.num === snap.active_session_num);
    if (activeSess) {
      const convPart = activeSess.conversation_title ? `${activeSess.conversation_title} · ` : "";
      titlebarContextEl.textContent = `${convPart}${activeSess.label} — ${activeSess.project_path}`;
    } else if (selProj) {
      titlebarContextEl.textContent = selProj.path;
    } else {
      titlebarContextEl.textContent = "";
    }

    ipcEndpointLabelEl.textContent = `Hook IPC: ${snap.ipc_addr}`;
    drawerIpcAddrEl.title = snap.ipc_addr;

    // 5. Render Tree, Tabs, Presets, Terminals, Hook Drawer
    renderProjectTree(snap);
    renderTabsAndInspector(snap);
    renderPresetsChips(snap.custom_agents, emptyPresetsListEl, snap.selected_project_index);
    savedPresetsSecEl.classList.toggle("hidden", snap.custom_agents.length === 0);
    syncTerminalsWithSnapshot(snap);
    renderHookDrawer(snap);

    if (layoutChanged) {
      scheduleLayoutRefit();
    }
    if (
      snap.active_session_num != null &&
      (layoutChanged || snap.active_session_num !== prevActive || document.activeElement === document.body)
    ) {
      scheduleTerminalFocus();
    }
  }

  function renderProjectTree(snap) {
    const dict = t();
    const focusedPath = document.activeElement?.dataset.foldProject;
    projectTreeEl.innerHTML = "";
    for (const proj of snap.projects) {
      const group = document.createElement("div");
      group.className = `project-group${proj.index === snap.selected_project_index ? " selected" : ""}`;

      const row = document.createElement("div");
      row.className = "project-row";
      row.title = proj.path;
      row.addEventListener("click", () => {
        sendCmd({ type: "select_project", project_index: proj.index });
      });

      const projSessions = snap.sessions.filter((s) => s.project_index === proj.index);
      const sessionCount = projSessions.length + proj.history.length;
      const fold = document.createElement("button");
      fold.type = "button";
      fold.className = "icon-btn-sm project-fold";
      fold.dataset.foldProject = proj.path;
      fold.disabled = !sessionCount;
      fold.title = dict.project_fold(proj.name, proj.collapsed);
      fold.setAttribute("aria-label", fold.title);
      fold.setAttribute("aria-expanded", String(!proj.collapsed));
      fold.innerHTML = `<svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 3 5 5-5 5"/></svg>`;
      fold.addEventListener("click", (ev) => {
        ev.stopPropagation();
        sendCmd({ type: "set_project_collapsed", project_index: proj.index, collapsed: !proj.collapsed });
      });

      const main = document.createElement("div");
      main.className = "project-main";
      main.innerHTML = `<svg class="icon folder-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M22 19a2 2 0 01-2 2H4a2 2 0 01-2-2V5a2 2 0 012-2h5l2 3h9a2 2 0 012 2z"></path></svg>`;

      const nameSpan = document.createElement("span");
      nameSpan.className = "project-name";
      nameSpan.textContent = proj.name;
      main.appendChild(nameSpan);

      if (proj.git_branch) {
        const br = document.createElement("span");
        br.className = "branch-tag";
        br.textContent = proj.git_branch;
        main.appendChild(br);
      }

      const actions = document.createElement("div");
      actions.className = "row-actions";

      const addAgentBtn = document.createElement("button");
      addAgentBtn.type = "button";
      addAgentBtn.className = "icon-btn-sm";
      addAgentBtn.title = dict.tip_launch_in(proj.name);
      addAgentBtn.textContent = "+";
      addAgentBtn.addEventListener("click", (ev) => {
        ev.stopPropagation();
        openCustomAgentModal(proj.index);
      });
      actions.appendChild(addAgentBtn);

      if (snap.projects.length > 1) {
        const rmProjBtn = document.createElement("button");
        rmProjBtn.type = "button";
        rmProjBtn.className = "icon-btn-sm";
        rmProjBtn.title = dict.tip_remove_proj;
        rmProjBtn.textContent = "×";
        rmProjBtn.addEventListener("click", (ev) => {
          ev.stopPropagation();
          sendCmd({ type: "remove_project", project_index: proj.index });
        });
        actions.appendChild(rmProjBtn);
      }

      row.append(fold, main);
      if (proj.collapsed && sessionCount) {
        const count = document.createElement("span");
        count.className = "project-count";
        count.title = dict.project_count(sessionCount);
        const status = projSessions.find((s) => s.is_urgent)
          || projSessions.find((s) => s.is_unread)
          || projSessions.find((s) => s.is_active);
        if (status) {
          const dot = document.createElement("span");
          dot.className = `dot dot-${status.state_kind}`;
          count.appendChild(dot);
          count.title += ` · ${formatSessionState(status)}`;
        }
        count.setAttribute("aria-label", count.title);
        count.append(String(sessionCount));
        row.appendChild(count);
      }
      row.appendChild(actions);
      group.appendChild(row);

      if (!proj.collapsed && sessionCount) {
        const list = document.createElement("div");
        list.className = "session-list";

        for (const sess of projSessions) {
          const item = document.createElement("div");
          const isActive = snap.active_session_num === sess.num;
          const localizedState = formatSessionState(sess);
          const convTitle = sess.conversation_title;

          item.className = `session-item${isActive ? " active" : ""}${sess.is_urgent ? " urgent" : ""}`;
          bindSessionDrag(item, sess.num, false);
          item.addEventListener("click", () => {
            sendCmd({ type: "select_session", session_num: sess.num });
            scheduleTerminalFocus();
          });
          item.addEventListener("dblclick", (ev) => {
            ev.stopPropagation();
            openRenameSessionModal(sess);
          });

          const info = document.createElement("div");
          info.className = "session-info";

          const top = document.createElement("div");
          top.className = "session-top";
          const dot = document.createElement("span");
          dot.className = `dot dot-${sess.state_kind}`;

          const lbl = document.createElement("span");
          lbl.className = "session-label";
          const fallbackName = `${sess.label} #${sess.num}`;
          lbl.textContent = convTitle || fallbackName;
          lbl.title = convTitle ? `${convTitle} (${fallbackName})` : fallbackName;
          top.append(dot, lbl);

          const visibleSlotIdx =
            snap.grid_mode !== "single" ? snap.pane_slots.indexOf(sess.num) : -1;
          if (visibleSlotIdx >= 0) {
            const slotBadge = document.createElement("span");
            slotBadge.className = "session-slot-badge";
            const isMain = visibleSlotIdx === snap.main_slot;
            slotBadge.classList.toggle("main", isMain);
            slotBadge.textContent = (isMain ? dict.main_badge_fmt : dict.pane_badge_fmt)(visibleSlotIdx + 1);
            top.appendChild(slotBadge);
          }

          const subRow = document.createElement("div");
          subRow.className = "session-sub-row";

          const agentTag = document.createElement("span");
          agentTag.className = "session-agent-tag";
          agentTag.textContent = convTitle ? `${sess.label} #${sess.num}` : sess.driver;
          subRow.appendChild(agentTag);

          const sub = document.createElement("span");
          sub.className = "session-sub";
          const subText =
            !convTitle && sess.state_kind === "idle"
              ? `${localizedState} · ${dict.new_chat_hint}`
              : localizedState;
          sub.textContent = subText;
          sub.title = subText;
          subRow.appendChild(sub);

          const elap = document.createElement("span");
          elap.className = "session-elapsed";
          elap.textContent = formatElapsed(sess.elapsed_secs);
          subRow.appendChild(elap);

          info.append(top, subRow);

          const sActions = document.createElement("div");
          sActions.className = "row-actions session-actions";

          const renBtn = document.createElement("button");
          renBtn.type = "button";
          renBtn.className = "icon-btn-sm";
          renBtn.dataset.renameSession = String(sess.num);
          renBtn.title = dict.tip_rename;
          renBtn.textContent = "✎";
          renBtn.addEventListener("click", (ev) => {
            ev.stopPropagation();
            renBtn.blur();
            openRenameSessionModal(sess);
          });
          sActions.appendChild(renBtn);

          const reBtn = document.createElement("button");
          reBtn.type = "button";
          reBtn.className = "icon-btn-sm";
          reBtn.title = dict.tip_respawn;
          reBtn.textContent = "↻";
          reBtn.addEventListener("click", (ev) => {
            ev.stopPropagation();
            reBtn.blur();
            const geo = estimateStageGeometry();
            sendCmd({
              type: "respawn_session",
              session_num: sess.num,
              cols: geo.cols,
              rows: geo.rows,
            });
          });

          const killBtn = document.createElement("button");
          killBtn.type = "button";
          killBtn.className = "icon-btn-sm";
          killBtn.title = dict.tip_close;
          killBtn.textContent = "×";
          killBtn.addEventListener("click", (ev) => {
            ev.stopPropagation();
            killBtn.blur();
            sendCmd({ type: "close_session", session_num: sess.num });
          });

          sActions.append(reBtn, killBtn);
          item.append(info, sActions);
          list.appendChild(item);
        }

        if (proj.history.length) {
          const heading = document.createElement("div");
          heading.className = "history-heading";
          heading.textContent = `${dict.history} · ${proj.history.length}`;
          list.appendChild(heading);
          for (const entry of proj.history) {
            const row = document.createElement("div");
            row.className = "session-item history-row";
            const open = document.createElement("button");
            open.type = "button";
            open.className = "session-info history-open";
            bindSessionDrag(open, entry.id, true);
            const title = document.createElement("span");
            title.className = "session-label";
            title.textContent = entry.title || `${entry.label} #${entry.id}`;
            const detail = document.createElement("span");
            detail.className = "session-sub";
            detail.textContent = `${entry.label} · ${entry.picker ? dict.pick_history : dict.activate}`;
            open.title = `${title.textContent}\n${entry.command}`;
            if (snap.grid_mode !== "single") open.title += `\nShift + ${dict.choose_pane}`;
            open.append(title, detail);
            open.addEventListener("click", (ev) => {
              if (ev.shiftKey) chooseHistoryPane(entry.id, title.textContent);
              else activateHistory(entry.id, selectedEmptySlot);
            });
            const forget = document.createElement("button");
            forget.type = "button";
            forget.className = "icon-btn-sm";
            forget.title = dict.forget;
            forget.setAttribute("aria-label", `${dict.forget}: ${title.textContent}`);
            forget.textContent = "×";
            forget.addEventListener("click", () => sendCmd({ type: "forget_history", id: entry.id }));
            row.append(open, forget);
            list.appendChild(row);
          }
        }
        group.appendChild(list);
      }

      projectTreeEl.appendChild(group);
      if (focusedPath === proj.path) fold.focus({ preventScroll: true });
    }
  }

  function renderTabsAndInspector(snap) {
    const dict = t();
    tabListEl.innerHTML = "";
    let activeSess = null;

    for (const sess of snap.sessions) {
      const isActive = sess.num === snap.active_session_num;
      if (isActive) activeSess = sess;

      const tab = document.createElement("div");
      tab.className = `tab-item${isActive ? " active" : ""}${sess.is_urgent ? " urgent" : ""}`;
      tab.setAttribute("role", "tab");
      bindSessionDrag(tab, sess.num, false);
      tab.setAttribute("aria-selected", String(isActive));
      tab.addEventListener("click", () => {
        sendCmd({ type: "select_session", session_num: sess.num });
        scheduleTerminalFocus();
      });
      tab.addEventListener("dblclick", (ev) => {
        ev.stopPropagation();
        openRenameSessionModal(sess);
      });

      const dot = document.createElement("span");
      dot.className = `dot dot-${sess.state_kind}`;

      const title = document.createElement("span");
      title.className = "tab-title";
      title.textContent = sess.conversation_title || `${sess.label} #${sess.num}`;
      tab.title = sess.conversation_title
        ? `${sess.conversation_title} (${sess.label} #${sess.num} @ ${sess.project_path})`
        : `${sess.label} #${sess.num} @ ${sess.project_path}`;

      const proj = document.createElement("span");
      proj.className = "tab-proj";
      proj.textContent = sess.conversation_title
        ? `${sess.label}#${sess.num}`
        : `@${sess.project_name}`;

      const closeBtn = document.createElement("button");
      closeBtn.type = "button";
      closeBtn.className = "tab-close";
      closeBtn.title = dict.tip_close;
      closeBtn.textContent = "×";
      closeBtn.addEventListener("click", (ev) => {
        ev.stopPropagation();
        closeBtn.blur();
        sendCmd({ type: "close_session", session_num: sess.num });
      });

      tab.append(dot, title, proj, closeBtn);
      tabListEl.appendChild(tab);
    }

    if (activeSess) {
      inspStatePillEl.className = `state-chip state-${activeSess.state_kind}`;
      inspStatePillEl.textContent = formatSessionState(activeSess);
      inspCmdEl.textContent = activeSess.command_preview;
      inspCwdEl.textContent = activeSess.project_path;
      const live = activeSess.has_hook_telemetry && !activeSess.is_exited;
      let status = dict.hook_pending;
      if (activeSess.is_exited) status = dict.state_exited(activeSess.exit_code);
      else if (live) status = dict.hook_live;
      else if (activeSess.driver === "codex") status = dict.hook_codex_pending;
      else if (activeSess.driver === "shell" || activeSess.hook_mode_desc === "PTY + MCP") status = dict.hook_pty;
      inspHookModeEl.classList.toggle("live", live);
      inspHookModeEl.textContent = `${dict.hook_prefix}${status} · ${activeSess.hook_mode_desc}`;
      const name = activeSess.conversation_title ? `${activeSess.conversation_title} · ` : "";
      drawerIpcAddrEl.textContent = `${name}${activeSess.label} #${activeSess.num} · ${status}`;
      drawerIpcAddrEl.title = `${drawerIpcAddrEl.textContent}\n${snap.ipc_addr}`;
    } else {
      drawerIpcAddrEl.textContent = `(${snap.ipc_addr})`;
    }
  }

  function renderPresetsChips(presets, container, projectIndex, targetSlot = null) {
    const dict = t();
    container.innerHTML = "";
    for (const p of presets) {
      const chip = document.createElement("div");
      chip.className = "preset-chip";

      const launchBtn = document.createElement("button");
      launchBtn.type = "button";
      launchBtn.className = "preset-launch";
      launchBtn.textContent = `${p.label} (${p.command_preview})`;
      launchBtn.addEventListener("click", () => {
        launchBtn.blur();
        const geo = estimateStageGeometry(targetSlot);
        sendCmd({
          type: "spawn_preset",
          target_slot: targetSlot,
          project_index: projectIndex,
          preset_index: p.index,
          cols: geo.cols,
          rows: geo.rows,
        });
        closeAllModals();
      });

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "preset-del";
      delBtn.title = dict.tip_del_preset;
      delBtn.textContent = "×";
      delBtn.addEventListener("click", () => {
        sendCmd({ type: "delete_preset", preset_index: p.index });
      });

      chip.append(launchBtn, delBtn);
      container.appendChild(chip);
    }
  }

  function renderHookDrawer(snap) {
    const dict = t();
    hookCountBadgeEl.textContent = String(snap.hook_logs.length);
    hookLogListEl.innerHTML = "";

    if (snap.hook_logs.length === 0) {
      const empty = document.createElement("div");
      empty.className = "hook-empty";
      empty.textContent = dict.hook_waiting;
      hookLogListEl.appendChild(empty);
      return;
    }

    const titles = new Map();
    for (const sess of snap.sessions) {
      if (sess.conversation_title) titles.set(sess.id, sess.conversation_title);
    }
    for (const entry of snap.hook_logs) {
      const row = document.createElement("div");
      row.className = "hook-row";
      if (entry.session_num != null) {
        row.addEventListener("click", () => {
          sendCmd({ type: "select_session", session_num: entry.session_num });
          scheduleTerminalFocus();
        });
      }

      const ts = document.createElement("span");
      ts.className = "hook-ts";
      ts.textContent = entry.timestamp;

      const ag = document.createElement("span");
      ag.className = "hook-agent";
      const source = `[${entry.label}:${entry.session_id}]`;
      const title = titles.get(entry.session_id);
      ag.textContent = title ? `${title} ${source}` : source;
      ag.title = ag.textContent;

      const ev = document.createElement("span");
      ev.className = `hook-ev hook-ev-${entry.level}`;
      ev.textContent = entry.event_name;

      const sum = document.createElement("span");
      sum.className = "hook-sum";
      sum.textContent = entry.summary;
      sum.title = entry.summary;

      row.append(ts, ag, ev, sum);
      hookLogListEl.appendChild(row);
    }
    hookLogListEl.scrollTop = hookLogListEl.scrollHeight;
  }

  // Pointer capture keeps the gesture inside WebView2 and survives sidebar
  // rebuilds. Hit-test the grid cells, not the xterm layers covering them.
  function bindSessionDrag(el, id, history) {
    el.addEventListener("pointerdown", (ev) => {
      if (!ev.isPrimary || ev.button !== 0 || !paneSlots.length ||
          ev.target.closest(".session-actions,.tab-close")) return;
      sessionDrag = { id, history, pointer: ev.pointerId, x: ev.clientX, y: ev.clientY, slot: -1 };
    });
  }

  function dropSlot(ev) {
    return paneSlots.findIndex(({ root }) => {
      const rect = root.getBoundingClientRect();
      return ev.clientX >= rect.left && ev.clientX < rect.right &&
        ev.clientY >= rect.top && ev.clientY < rect.bottom;
    });
  }

  window.addEventListener("pointermove", (ev) => {
    const drag = sessionDrag;
    if (!drag || ev.pointerId !== drag.pointer) return;
    if (!drag.moving) {
      if (Math.hypot(ev.clientX - drag.x, ev.clientY - drag.y) < 6) return;
      drag.moving = true;
      stageEl.setPointerCapture(ev.pointerId);
      stageEl.classList.add("moving-session");
    }
    const slot = dropSlot(ev);
    if (slot !== drag.slot) {
      paneSlots[drag.slot]?.root.classList.remove("drop-target");
      paneSlots[slot]?.root.classList.add("drop-target");
      drag.slot = slot;
    }
  });

  function endSessionDrag(ev) {
    const drag = sessionDrag;
    if (!drag || (ev.pointerId != null && ev.pointerId !== drag.pointer)) return;
    sessionDrag = null;
    if (!drag.moving) return;
    stageEl.classList.remove("moving-session");
    paneSlots[drag.slot]?.root.classList.remove("drop-target");
    if (stageEl.hasPointerCapture(drag.pointer)) stageEl.releasePointerCapture(drag.pointer);
    if (ev.type !== "pointerup") return;
    const slot = dropSlot(ev);
    if (slot < 0) return;
    if (drag.history) activateHistory(drag.id, slot);
    else {
      zoomedNum = null;
      sendCmd({ type: "assign_pane_slot", slot, session_num: drag.id });
      scheduleTerminalFocus();
    }
  }

  window.addEventListener("pointerup", endSessionDrag, true);
  window.addEventListener("pointercancel", endSessionDrag);
  window.addEventListener("blur", endSessionDrag);

  function activateHistory(id, slot = null) {
    if (zoomedNum != null) {
      zoomedNum = null;
      syncPaneSlots(snapshot);
    }
    const { cols, rows } = estimateStageGeometry(slot);
    sendCmd({ type: "activate_history", id, target_slot: slot, cols, rows });
    scheduleTerminalFocus();
  }

  function chooseHistoryPane(id, name) {
    if (snapshot.grid_mode === "single" || selectedEmptySlot != null) {
      return activateHistory(id, selectedEmptySlot);
    }
    const dict = t();
    const body = historyModalEl.querySelector(".modal-body");
    const hint = document.createElement("div");
    hint.className = "field-hint";
    hint.textContent = name;
    body.replaceChildren(hint);
    snapshot.pane_slots.forEach((num, slot) => {
      const sess = snapshot.sessions.find((s) => s.num === num);
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "dock-btn";
      const label = document.createElement("strong");
      label.textContent = (slot === snapshot.main_slot ? dict.main_badge_fmt : dict.pane_badge_fmt)(slot + 1);
      const current = document.createElement("span");
      current.textContent = sess ? sess.conversation_title || `${sess.label} #${num}` : dict.vacant;
      current.title = current.textContent;
      btn.append(label, current);
      btn.addEventListener("click", () => {
        closeAllModals();
        activateHistory(id, slot);
      });
      body.appendChild(btn);
    });
    if (snapshot.pane_slots.some((num) => num != null)) {
      const note = document.createElement("div");
      note.className = "field-hint";
      note.textContent = dict.keep_open;
      body.appendChild(note);
    }
    stopMetricsPolling();
    modalMetricsEl.classList.add("hidden");
    modalBackdropEl.classList.remove("hidden");
    historyModalEl.classList.remove("hidden");
    body.querySelector("button").focus();
  }

  const agyId = document.getElementById("agy-id");

  function launchCommand(driver, mode) {
    if (mode === "continue") return driver === "codex" ? "codex resume --last" : `${driver} -c`;
    if (driver === "agy" && mode === "resume") return "agy --conversation";
    if (mode === "resume") return driver === "codex" ? "codex resume" : `${driver} -r`;
    return driver;
  }

  function spawnBuiltinInSelected(driver, slot = selectedEmptySlot, project = snapshot?.selected_project_index ?? 0) {
    if (driver === "shell") {
      const { cols, rows } = estimateStageGeometry(slot);
      sendCmd({ type: "spawn_builtin", driver, project_index: project, target_slot: slot, cols, rows });
      return;
    }
    modalProjectIndex = project;
    modalTargetSlot = slot;
    launchModalEl.dataset.driver = driver;
    document.getElementById("launch-title").textContent = { claude: "Claude Code", omp: "omp", codex: "Codex", agy: "Antigravity CLI" }[driver];
    document.getElementById("agy-target").classList.toggle("hidden", driver !== "agy");
    agyId.value = "";
    const resumeLabel = launchModalEl.querySelector('[data-launch-mode="resume"] span');
    resumeLabel.dataset.i18n = driver === "agy" ? "agy_resume" : "launch_resume";
    resumeLabel.textContent = t()[resumeLabel.dataset.i18n];
    document.getElementById("launch-project").textContent = snapshot?.projects[project]?.path ?? ".";
    for (const btn of launchChoices) {
      btn.querySelector("code").textContent = launchCommand(driver, btn.dataset.launchMode);
    }
    stopMetricsPolling();
    modalMetricsEl.classList.add("hidden");
    formCustomAgentEl.classList.add("hidden");
    modalBackdropEl.classList.remove("hidden");
    launchModalEl.classList.remove("hidden");
    launchChoices[0].focus();
  }

  document.querySelectorAll("#modal-builtins [data-driver]").forEach((btn) => {
    btn.addEventListener("click", () => {
      spawnBuiltinInSelected(btn.dataset.driver, modalTargetSlot, modalProjectIndex);
    });
  });

  for (const btn of launchChoices) {
    btn.addEventListener("click", () => {
      const { cols, rows } = estimateStageGeometry(modalTargetSlot);
      const driver = launchModalEl.dataset.driver;
      let command = launchCommand(driver, btn.dataset.launchMode);
      if (driver === "agy" && btn.dataset.launchMode === "resume") {
        if (!agyId.reportValidity()) return;
        command += ` ${agyId.value}`;
      }
      const launch = btn.dataset.launchMode === "new"
        ? { type: "spawn_builtin" }
        : { type: "spawn_custom", command, save_preset: false };
      sendCmd({ ...launch, driver, target_slot: modalTargetSlot, project_index: modalProjectIndex, cols, rows });
      closeAllModals();
    });
  }

  launchModalEl.addEventListener("keydown", (ev) => {
    if (ev.target === agyId) {
      if (ev.key === "Enter") {
        ev.preventDefault();
        launchModalEl.querySelector('[data-launch-mode="resume"]').click();
      }
      return;
    }
    const index = launchChoices.indexOf(document.activeElement);
    if (ev.key === "ArrowDown" || ev.key === "ArrowUp") {
      ev.preventDefault();
      const step = ev.key === "ArrowDown" ? 1 : -1;
      launchChoices[(index + step + launchChoices.length) % launchChoices.length].focus();
    } else if (ev.key === "Tab") {
      const close = launchModalEl.querySelector("[data-close-modal]");
      if (ev.shiftKey && document.activeElement === close) {
        ev.preventDefault();
        launchChoices.at(-1).focus();
      } else if (!ev.shiftKey && index === launchChoices.length - 1) {
        ev.preventDefault();
        close.focus();
      }
    }
  });

  function jumpToUrgent() {
    if (!snapshot) return;
    const urgent =
      snapshot.sessions.find((s) => s.is_urgent) ||
      snapshot.sessions.find((s) => s.is_unread);
    if (urgent) {
      sendCmd({ type: "select_session", session_num: urgent.num });
      scheduleTerminalFocus();
    }
  }

  // === Native Folder Picker & Modals ===
  function requestNativeFolderPicker(ev) {
    if (ev && ev.currentTarget && typeof ev.currentTarget.blur === "function") {
      ev.currentTarget.blur();
    }
    sendCmd({ type: "pick_project_folder" });
  }

  function isMetricsModalOpen() {
    return (
      !modalBackdropEl.classList.contains("hidden") &&
      !modalMetricsEl.classList.contains("hidden")
    );
  }

  function stopMetricsPolling() {
    if (metricsPollTimer !== null) {
      clearInterval(metricsPollTimer);
      metricsPollTimer = null;
    }
    btnMetricsCockpitEl.classList.remove("active");
  }

  function closeAllModals() {
    stopMetricsPolling();
    modalBackdropEl.classList.add("hidden");
    launchModalEl.classList.add("hidden");
    historyModalEl.classList.add("hidden");
    formCustomAgentEl.classList.add("hidden");
    formFontSettingsEl.classList.add("hidden");
    formRenameSessionEl.classList.add("hidden");
    modalMetricsEl.classList.add("hidden");
    scheduleTerminalFocus();
  }

  function openRenameSessionModal(sess) {
    stopMetricsPolling();
    modalMetricsEl.classList.add("hidden");
    renameTargetSessionNum = sess.num;
    modalBackdropEl.classList.remove("hidden");
    formRenameSessionEl.classList.remove("hidden");
    formCustomAgentEl.classList.add("hidden");
    formFontSettingsEl.classList.add("hidden");
    inputSessionTitleEl.value = sess.conversation_title || "";
    btnResetAutoTitleEl.classList.toggle("hidden", !sess.has_custom_title);
    requestAnimationFrame(() => {
      inputSessionTitleEl.focus();
      inputSessionTitleEl.select();
    });
  }

  formRenameSessionEl.addEventListener("submit", (ev) => {
    ev.preventDefault();
    if (renameTargetSessionNum != null) {
      sendCmd({
        type: "rename_session",
        session_num: renameTargetSessionNum,
        title: inputSessionTitleEl.value.trim(),
      });
    }
    closeAllModals();
  });

  btnResetAutoTitleEl.addEventListener("click", () => {
    if (renameTargetSessionNum != null) {
      sendCmd({
        type: "rename_session",
        session_num: renameTargetSessionNum,
        title: "",
      });
    }
    closeAllModals();
  });

  function openCustomAgentModal(projectIndex, targetSlot = selectedEmptySlot) {
    modalTargetSlot = targetSlot;
    modalProjectIndex =
      typeof projectIndex === "number"
        ? projectIndex
        : snapshot
        ? snapshot.selected_project_index
        : 0;

    const proj = snapshot && snapshot.projects[modalProjectIndex];
    modalTargetProjEl.textContent = proj ? proj.path : ".";

    if (snapshot && snapshot.custom_agents.length > 0) {
      modalPresetsWrapEl.classList.remove("hidden");
      renderPresetsChips(snapshot.custom_agents, modalPresetsChipsEl, modalProjectIndex, targetSlot);
    } else {
      modalPresetsWrapEl.classList.add("hidden");
    }

    stopMetricsPolling();
    modalMetricsEl.classList.add("hidden");
    modalBackdropEl.classList.remove("hidden");
    formCustomAgentEl.classList.remove("hidden");
    formFontSettingsEl.classList.add("hidden");
    formRenameSessionEl.classList.add("hidden");
    inputCustomCmdEl.value = "";
    inputCustomLabelEl.value = "";
    selectCustomDriverEl.value = "auto";
    requestAnimationFrame(() => inputCustomCmdEl.focus());
  }

  function previewFont() {
    fontPreview.style.fontFamily = buildFontStack(inputFontFamilyEl.value);
    fontPreview.style.fontSize = `${Math.max(10, Math.min(28, inputFontSizeEl.valueAsNumber || 14))}px`;
    // xterm scales the font's measured cell height, not its nominal point size.
    fontPreview.style.lineHeight = 1.25 * densities[densityInput.value].terminal;
  }

  function openFontSettingsModal() {
    stopMetricsPolling();
    modalMetricsEl.classList.add("hidden");
    modalBackdropEl.classList.remove("hidden");
    formFontSettingsEl.classList.remove("hidden");
    formCustomAgentEl.classList.add("hidden");
    formRenameSessionEl.classList.add("hidden");
    inputFontFamilyEl.value = currentFontPrimary;
    inputFontSizeEl.value = String(currentFontSize);
    densityInput.value = currentDensity;
    previewFont();
    requestAnimationFrame(() => inputFontFamilyEl.focus());
  }

  function formatCompactInt(n) {
    if (typeof n !== "number" || !Number.isFinite(n)) return null;
    if (n < 1000) return String(Math.round(n));
    if (n < 1e6) {
      const v = n / 1e3;
      return `${v >= 100 ? Math.round(v) : v.toFixed(1).replace(/\.0$/, "")}k`;
    }
    if (n < 1e9) {
      const v = n / 1e6;
      return `${v >= 100 ? Math.round(v) : v.toFixed(2).replace(/\.?0+$/, "")}M`;
    }
    return `${(n / 1e9).toFixed(2).replace(/\.?0+$/, "")}B`;
  }

  function formatExactInt(n) {
    if (typeof n !== "number" || !Number.isFinite(n)) return null;
    return Math.round(n).toLocaleString("en-US");
  }

  function formatBytesRss(bytes) {
    if (typeof bytes !== "number" || !Number.isFinite(bytes) || bytes < 0) return null;
    if (bytes < 1024) return `${Math.round(bytes)} B`;
    const kib = bytes / 1024;
    if (kib < 1024) return `${kib.toFixed(0)} KB`;
    const mib = kib / 1024;
    if (mib < 1024) return `${mib >= 100 ? mib.toFixed(0) : mib.toFixed(1)} MB`;
    const gib = mib / 1024;
    return `${gib.toFixed(2)} GB`;
  }

  function formatCpuPct(cpu) {
    if (typeof cpu !== "number" || !Number.isFinite(cpu) || cpu < 0) return null;
    return `${cpu >= 10 ? cpu.toFixed(0) : cpu.toFixed(1)}%`;
  }

  function formatDurationFull(secs) {
    if (typeof secs !== "number" || !Number.isFinite(secs) || secs < 0) return null;
    const s = Math.floor(secs);
    if (s < 60) return `${s}s`;
    const m = Math.floor(s / 60);
    const remS = s % 60;
    if (m < 60) return `${m}m ${String(remS).padStart(2, "0")}s`;
    const h = Math.floor(m / 60);
    const remM = m % 60;
    return `${h}h ${String(remM).padStart(2, "0")}m`;
  }

  function formatUsdCost(cost) {
    if (typeof cost !== "number" || !Number.isFinite(cost) || cost < 0) return null;
    if (cost === 0) return "$0.00";
    if (cost < 0.01) return `$${cost.toFixed(4)}`;
    if (cost < 1) return `$${cost.toFixed(3)}`;
    return `$${cost.toFixed(2)}`;
  }

  function computeCacheHitRate(usage) {
    if (!usage) return null;
    const inp = typeof usage.input === "number" ? usage.input : 0;
    const cr = typeof usage.cache_read === "number" ? usage.cache_read : 0;
    const cw = typeof usage.cache_write === "number" ? usage.cache_write : 0;
    const denom = inp + cr + cw;
    if (denom <= 0) return null;
    return (cr / denom) * 100;
  }

  function requestMetricsNow() {
    if (metricsView === "history") {
      refreshHistory.disabled = true;
      metricsLiveTextEl.textContent = t().history_loading;
      sendCmd({ type: "request_model_history" });
    } else {
      sendCmd({ type: "request_metrics", context_session: metricsView === "context" ? metricsSelectedNum : null });
    }
  }

  function renderModelHistory({ models, skipped, range, undated }) {
    if (!isMetricsModalOpen() || metricsView !== "history") return;
    const dict = t();
    refreshHistory.disabled = false;
    metricsLiveTextEl.textContent = dict.history_scope;
    const dateLabel = document.getElementById("history-dates");
    const zh = currentLang === "zh";
    const localDay = ms => {
      const d = new Date(ms);
      return [d.getFullYear(), String(d.getMonth() + 1).padStart(2, "0"), String(d.getDate()).padStart(2, "0")].join("-");
    };
    dateLabel.textContent = range
      ? (zh ? "统计范围：" : "Date range: ") + range.map(localDay).join(" – ")
      : (zh ? "统计范围：暂无日期" : "Date range: unavailable");
    dateLabel.title = range ? range.map(ms => new Date(ms).toLocaleString()).join(" – ") : "";
    const sum = { input: 0, output: 0, cache_read: 0, cache_write: 0, cost: null };
    for (const m of models) {
      for (const key of ["input", "output", "cache_read", "cache_write"]) sum[key] += m[key];
      if (m.cost != null) sum.cost = (sum.cost ?? 0) + m.cost;
    }
    metricsSummaryStripEl.classList.toggle("hidden", !models.length);
    metricsSummaryStripEl.replaceChildren(
      makeSumCell(dict.all_models, String(models.length)),
      makeSumCell(dict.metrics_sum_tokens, formatCompactInt(modelTokens(sum))),
      makeSumCell(dict.metrics_sum_hit, modelHit(sum)),
      makeSumCell(dict.metrics_tok_output, formatCompactInt(sum.output)),
      makeSumCell(dict.metrics_sum_cost, formatUsdCost(sum.cost) ?? dict.metrics_na)
    );
    const note = document.createElement("p");
    note.textContent = models.length ? dict.history_note : dict.history_empty;
    if (undated) note.textContent += zh ? " · 无日期记录计入总量，不计入日期范围" : " · Undated usage included in totals only";
    if (skipped) note.textContent += ` · ${dict.history_skipped}: ${skipped}`;
    historyView.replaceChildren(...(models.length ? [modelTable(models, true), note] : [note]));
  }

  const modelTokens = m => m.input + m.output + m.cache_read + m.cache_write;

  function modelHit(m) {
    const rate = computeCacheHitRate(m);
    return rate == null ? t().metrics_na : `${rate.toFixed(1)}%`;
  }

  function modelTable(models, history = false) {
    const dict = t();
    const table = document.createElement("table");
    table.className = "model-usage";
    if (!history) table.createCaption().textContent = dict.model_breakdown;
    const header = table.createTHead().insertRow();
    for (const label of [dict.model_column, dict.metrics_total_tokens, dict.request_count, dict.metrics_tok_input,
      dict.metrics_tok_cache_read, dict.metrics_tok_cache_write, dict.metrics_tok_output,
      dict.metrics_hit_rate, dict.metrics_sum_cost]) {
      const th = document.createElement("th");
      th.textContent = label;
      header.append(th);
    }
    const body = table.createTBody();
    for (const m of models) {
      const row = body.insertRow();
      const name = row.insertCell();
      name.textContent = m.model || dict.metrics_model_unknown;
      name.title = name.textContent;
      for (const n of [modelTokens(m), m.requests, m.input, m.cache_read, m.cache_write, m.output]) {
        const cell = row.insertCell();
        cell.textContent = n == null ? dict.metrics_na : formatCompactInt(n);
        if (n != null) cell.title = formatExactInt(n);
      }
      row.insertCell().textContent = modelHit(m);
      row.insertCell().textContent = formatUsdCost(m.cost) ?? dict.metrics_na;
    }
    return table;
  }

  function sessionModels(container, sample) {
    const models = latestMetricsByNum.get(sample?.usage_owner)?.models;
    container.classList.toggle("hidden", !models?.length);
    if (!models?.length) {
      container.replaceChildren();
      return;
    }
    models.sort((a, b) => modelTokens(b) - modelTokens(a) || a.model.localeCompare(b.model));
    container.replaceChildren(modelTable(models));
  }

  function renderContext(series) {
    const sessions = (snapshot?.sessions || []).filter(s => s.driver !== "shell");
    if (!sessions.some(s => s.num === metricsSelectedNum)) {
      metricsSelectedNum = (sessions.find(s => s.num === snapshot?.active_session_num) || sessions[0])?.num ?? null;
    }
    metricsLiveTextEl.textContent = t().metrics_live_poll;
    contextView.render(currentLang, sessions, metricsSelectedNum, series);
    sessionModels(document.getElementById("ctx-models"), latestMetricsByNum.get(metricsSelectedNum));
  }

  function switchMetricsView(view) {
    metricsView = view;
    const history = view === "history";
    const context = view === "context";
    contextTab.setAttribute("aria-pressed", String(context));
    modalMetricsEl.classList.toggle("context-open", context);
    modalMetricsEl.classList.remove("context-expanded");
    document.getElementById("context-view").classList.toggle("hidden", !context);
    historyTab.setAttribute("aria-pressed", String(history));
    sessionsTab.setAttribute("aria-pressed", String(view === "sessions"));
    historyView.classList.toggle("hidden", !history);
    refreshHistory.classList.toggle("hidden", !history);
    document.getElementById("history-dates").textContent = "";
    document.getElementById("history-dates").title = "";
    metricsSplitEl.classList.add("hidden");
    metricsEmptyEl.classList.add("hidden");
    metricsSummaryStripEl.classList.add("hidden");
    clearInterval(metricsPollTimer);
    metricsPollTimer = null;
    if (history) {
      historyView.textContent = "";
    } else {
      if (context) renderContext();
      else renderMetricsCockpit();
      metricsPollTimer = setInterval(requestMetricsNow, 2000);
    }
    requestMetricsNow();
  }

  historyTab.addEventListener("click", () => switchMetricsView("history"));
  sessionsTab.addEventListener("click", () => switchMetricsView("sessions"));
  contextTab.addEventListener("click", () => switchMetricsView("context"));
  refreshHistory.addEventListener("click", requestMetricsNow);

  function openMetricsModal() {
    launchModalEl.classList.add("hidden");
    historyModalEl.classList.add("hidden");
    formCustomAgentEl.classList.add("hidden");
    formFontSettingsEl.classList.add("hidden");
    formRenameSessionEl.classList.add("hidden");

    const sessions = snapshot?.sessions || [];
    if (
      snapshot?.active_session_num != null &&
      sessions.some((s) => s.num === snapshot.active_session_num)
    ) {
      metricsSelectedNum = snapshot.active_session_num;
    } else if (!sessions.some((s) => s.num === metricsSelectedNum)) {
      metricsSelectedNum = sessions[0]?.num ?? null;
    }

    modalBackdropEl.classList.remove("hidden");
    modalMetricsEl.classList.remove("hidden");
    btnMetricsCockpitEl.classList.add("active");
    hasReceivedMetrics = false;
    latestMetricsByNum.clear();

    switchMetricsView("history");
    historyTab.focus();
  }

  function handleMetricsMessage(msg) {
    const nextMap = new Map();
    if (Array.isArray(msg.sessions)) {
      for (const item of msg.sessions) {
        if (item && typeof item.num === "number") {
          nextMap.set(item.num, item);
        }
      }
    }
    latestMetricsByNum = nextMap;
    hasReceivedMetrics = true;
    if (!isMetricsModalOpen()) return;
    if (metricsView === "sessions") renderMetricsCockpit();
    if (metricsView === "context") renderContext(msg.context);
  }

  function makeSumCell(label, val, sub = "") {
    const cell = document.createElement("div");
    cell.className = "metrics-sum-cell";
    const lbl = document.createElement("div");
    lbl.className = "metrics-sum-label";
    lbl.textContent = label;
    const v = document.createElement("div");
    v.className = "metrics-sum-val";
    v.textContent = val;
    if (sub) {
      const s = document.createElement("span");
      s.className = "metrics-sum-sub";
      s.textContent = sub;
      v.appendChild(s);
    }
    cell.append(lbl, v);
    return cell;
  }

  function makeKvBox(keyText, valText, titleText = "", errHighlight = false) {
    const box = document.createElement("div");
    box.className = "metrics-kv";
    const k = document.createElement("div");
    k.className = "metrics-kv-k";
    k.textContent = keyText;
    const v = document.createElement("div");
    v.className = `metrics-kv-v${errHighlight ? " has-err" : ""}`;
    v.textContent = valText;
    if (titleText) v.title = titleText;
    box.append(k, v);
    return box;
  }

  function renderMetricsCockpit() {
    const dict = t();
    const sessions = snapshot?.sessions || [];
    metricsLiveTextEl.textContent = hasReceivedMetrics
      ? dict.metrics_live_poll
      : dict.metrics_loading;

    if (sessions.length === 0) {
      metricsSummaryStripEl.classList.add("hidden");
      metricsSplitEl.classList.add("hidden");
      metricsEmptyEl.classList.remove("hidden");
      metricsEmptyEl.innerHTML = "";

      const iconWrap = document.createElement("div");
      iconWrap.className = "metrics-empty-icon";
      iconWrap.innerHTML = `<svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="12" width="4" height="8" rx="1"></rect><rect x="10" y="6" width="4" height="14" rx="1"></rect><rect x="17" y="9" width="4" height="11" rx="1"></rect></svg>`;
      const title = document.createElement("div");
      title.className = "metrics-empty-title";
      title.textContent = dict.metrics_empty_title;
      const desc = document.createElement("div");
      desc.className = "metrics-empty-desc";
      desc.textContent = dict.metrics_empty_desc;
      metricsEmptyEl.append(iconWrap, title, desc);
      return;
    }

    metricsEmptyEl.classList.add("hidden");
    metricsSummaryStripEl.classList.remove("hidden");
    metricsSplitEl.classList.remove("hidden");

    if (!sessions.some((s) => s.num === metricsSelectedNum)) {
      const activeExists = sessions.some((s) => s.num === snapshot?.active_session_num);
      metricsSelectedNum = activeExists ? snapshot.active_session_num : sessions[0].num;
    }

    // Aggregate top summary strip without faking unknown values as 0
    let activeCount = 0;
    let hasAnyUsage = false;
    let sumTotalTokens = 0;
    let sumIn = 0;
    let sumCacheRead = 0;
    let sumCacheWrite = 0;
    let hasAnyCost = false;
    let sumCost = 0;
    let hasAnyCpu = false;
    let sumCpu = 0;
    let hasAnyMem = false;
    let sumMem = 0;

    for (const s of sessions) {
      if (!s.is_exited) activeCount++;
      const m = latestMetricsByNum.get(s.num);
      if (!m) continue;
      if (typeof m.cpu === "number" && Number.isFinite(m.cpu)) {
        hasAnyCpu = true;
        sumCpu += m.cpu;
      }
      if (typeof m.memory === "number" && Number.isFinite(m.memory)) {
        hasAnyMem = true;
        sumMem += m.memory;
      }
      if (m.usage && m.usage_owner === s.num) {
        hasAnyUsage = true;
        const inp = m.usage.input || 0;
        const out = m.usage.output || 0;
        const cr = m.usage.cache_read || 0;
        const cw = m.usage.cache_write || 0;
        sumIn += inp;
        sumCacheRead += cr;
        sumCacheWrite += cw;
        sumTotalTokens += inp + out + cr + cw;
        if (typeof m.usage.cost === "number" && Number.isFinite(m.usage.cost)) {
          hasAnyCost = true;
          sumCost += m.usage.cost;
        }
      }
    }

    const totalHitDenom = sumIn + sumCacheRead + sumCacheWrite;
    const overallHit =
      hasAnyUsage && totalHitDenom > 0
        ? `${((sumCacheRead / totalHitDenom) * 100).toFixed(1)}%`
        : dict.metrics_na;

    const resPrimary = hasAnyMem ? formatBytesRss(sumMem) : dict.metrics_na;
    const resSub = hasAnyCpu ? formatCpuPct(sumCpu) : "";

    metricsSummaryStripEl.replaceChildren(
      makeSumCell(dict.metrics_sum_sessions, `${activeCount} / ${sessions.length}`),
      makeSumCell(
        dict.metrics_sum_tokens,
        hasAnyUsage ? formatCompactInt(sumTotalTokens) : dict.metrics_na
      ),
      makeSumCell(dict.metrics_sum_hit, overallHit),
      makeSumCell(
        dict.metrics_sum_cost,
        hasAnyCost ? formatUsdCost(sumCost) : dict.metrics_na
      ),
      makeSumCell(dict.metrics_sum_res, resPrimary, resSub)
    );

    // Render left at-a-glance session list
    const hadListFocus = metricsSessionListEl.contains(document.activeElement);
    metricsSessionListEl.innerHTML = "";

    for (const sess of sessions) {
      const m = latestMetricsByNum.get(sess.num) || null;
      const isSelected = sess.num === metricsSelectedNum;
      const isWorkspaceActive = sess.num === snapshot?.active_session_num;

      const row = document.createElement("button");
      row.type = "button";
      row.className = `metrics-row${isSelected ? " selected" : ""}`;
      row.dataset.sessionNum = String(sess.num);
      row.setAttribute("role", "option");
      row.setAttribute("aria-selected", String(isSelected));
      row.addEventListener("click", () => {
        metricsSelectedNum = sess.num;
        renderMetricsCockpit();
      });

      const top = document.createElement("div");
      top.className = "metrics-row-top";

      const titleWrap = document.createElement("div");
      titleWrap.className = "metrics-row-title";
      const dot = document.createElement("span");
      dot.className = `dot dot-${sess.state_kind}`;
      const name = document.createElement("span");
      name.className = "metrics-row-name";
      const displayName = sess.conversation_title || `${sess.label} #${sess.num}`;
      name.textContent = displayName;
      name.title = displayName;
      titleWrap.append(dot, name);
      top.appendChild(titleWrap);

      if (isWorkspaceActive) {
        const act = document.createElement("span");
        act.className = "metrics-active-tag";
        act.textContent = dict.metrics_active_badge;
        top.appendChild(act);
      }

      const sub = document.createElement("div");
      sub.className = "metrics-row-sub";

      const modelSpan = document.createElement("span");
      modelSpan.className = "metrics-row-model";
      const modelLabel = m?.usage?.model || `${sess.driver} · @${sess.project_name}`;
      modelSpan.textContent = modelLabel;
      modelSpan.title = modelLabel;

      const statsSpan = document.createElement("span");
      statsSpan.className = "metrics-row-stats";

      const hitPct = computeCacheHitRate(m?.usage);
      if (hitPct !== null) {
        const hitEl = document.createElement("span");
        hitEl.className = `metrics-hit-badge${hitPct < 35 ? " low" : ""}`;
        hitEl.textContent = `${hitPct.toFixed(0)}%`;
        statsSpan.appendChild(hitEl);
      } else if (m?.usage) {
        const tokEl = document.createElement("span");
        const tot =
          (m.usage.input || 0) +
          (m.usage.output || 0) +
          (m.usage.cache_read || 0) +
          (m.usage.cache_write || 0);
        tokEl.textContent = formatCompactInt(tot) || dict.metrics_na;
        statsSpan.appendChild(tokEl);
      }

      const memText = m ? formatBytesRss(m.memory) : null;
      if (memText) {
        const memEl = document.createElement("span");
        memEl.textContent = memText;
        statsSpan.appendChild(memEl);
      } else if (sess.is_exited) {
        const exEl = document.createElement("span");
        exEl.textContent = dict.metrics_exited_res;
        statsSpan.appendChild(exEl);
      } else {
        const naEl = document.createElement("span");
        naEl.textContent = dict.metrics_na;
        statsSpan.appendChild(naEl);
      }

      sub.append(modelSpan, statsSpan);
      row.append(top, sub);
      metricsSessionListEl.appendChild(row);

      if (hadListFocus && isSelected) {
        row.focus({ preventScroll: true });
      }
    }

    // Render right detail pane for selected session
    const selSess =
      sessions.find((s) => s.num === metricsSelectedNum) || sessions[0];
    const selMetrics = latestMetricsByNum.get(selSess.num) || null;
    renderMetricsDetailPane(selSess, selMetrics, dict);
  }

  function renderMetricsDetailPane(sess, m, dict) {
    const breakdown = metricsDetailEl.querySelector(".model-scroll") || document.createElement("div");
    breakdown.classList.add("model-scroll");
    metricsDetailEl.innerHTML = "";

    // 1. Detail Header
    const head = document.createElement("div");
    head.className = "metrics-detail-head";

    const ident = document.createElement("div");
    ident.className = "metrics-detail-ident";

    const titleRow = document.createElement("div");
    titleRow.className = "metrics-detail-title-row";

    const h3 = document.createElement("h3");
    h3.className = "metrics-detail-title";
    h3.textContent = sess.conversation_title
      ? `${sess.conversation_title} (${sess.label} #${sess.num})`
      : `${sess.label} #${sess.num}`;

    const drvPill = document.createElement("span");
    drvPill.className = "metrics-driver-pill";
    const drvDot = document.createElement("span");
    drvDot.className = `driver-dot driver-${sess.driver}`;
    drvPill.append(drvDot, document.createTextNode(sess.driver));

    const stChip = document.createElement("span");
    stChip.className = `state-chip state-${sess.state_kind}`;
    stChip.textContent = formatSessionState(sess);

    titleRow.append(h3, drvPill, stChip);

    const meta = document.createElement("div");
    meta.className = "metrics-detail-meta";
    const projSpan = document.createElement("span");
    projSpan.textContent = sess.project_path;
    projSpan.title = sess.project_path;
    const sep = document.createElement("span");
    sep.textContent = "·";
    const cmdSpan = document.createElement("span");
    cmdSpan.textContent = sess.command_preview;
    cmdSpan.title = sess.command_preview;
    meta.append(projSpan, sep, cmdSpan);

    ident.append(titleRow, meta);
    head.appendChild(ident);

    if (snapshot?.active_session_num !== sess.num) {
      const focusBtn = document.createElement("button");
      focusBtn.type = "button";
      focusBtn.className = "mini-btn";
      focusBtn.textContent = dict.metrics_focus_btn;
      focusBtn.addEventListener("click", () => {
        sendCmd({ type: "select_session", session_num: sess.num });
        closeAllModals();
      });
      head.appendChild(focusBtn);
    }

    metricsDetailEl.appendChild(head);

    // 2. Model & Token Consumption Card
    const usageCard = document.createElement("div");
    usageCard.className = "metrics-card";

    const usageHead = document.createElement("div");
    usageHead.className = "metrics-card-head";
    const usageTitle = document.createElement("span");
    usageTitle.className = "metrics-card-title";
    usageTitle.textContent = dict.metrics_usage_card;
    usageHead.appendChild(usageTitle);

    const usage = m?.usage || null;
    const modelTag = document.createElement("code");
    modelTag.className = "metrics-model-tag";
    modelTag.textContent = usage?.model || dict.metrics_model_unknown;
    modelTag.title = modelTag.textContent;
    usageHead.appendChild(modelTag);
    usageCard.appendChild(usageHead);

    if (usage) {
      const inp = typeof usage.input === "number" ? usage.input : 0;
      const out = typeof usage.output === "number" ? usage.output : 0;
      const cr = typeof usage.cache_read === "number" ? usage.cache_read : 0;
      const cw = typeof usage.cache_write === "number" ? usage.cache_write : 0;
      const totalIn = inp + cr + cw;
      const totalAll = totalIn + out;
      const hitPct = computeCacheHitRate(usage);

      const hero = document.createElement("div");
      hero.className = "metrics-usage-hero";

      // KPI 1: Cache Hit Rate
      const kpiHit = document.createElement("div");
      kpiHit.className = "metrics-kpi";
      const kpiHitLbl = document.createElement("div");
      kpiHitLbl.className = "metrics-kpi-label";
      kpiHitLbl.textContent = dict.metrics_hit_rate;
      const kpiHitVal = document.createElement("div");
      kpiHitVal.className = `metrics-kpi-val${hitPct !== null && hitPct >= 50 ? " accent-hit" : ""}`;
      kpiHitVal.textContent = hitPct !== null ? `${hitPct.toFixed(1)}%` : dict.metrics_na;
      const kpiHitSub = document.createElement("div");
      kpiHitSub.className = "metrics-kpi-sub";
      kpiHitSub.textContent =
        totalIn > 0
          ? `${formatCompactInt(cr)} / ${formatCompactInt(totalIn)}`
          : dict.metrics_hit_formula;
      kpiHit.append(kpiHitLbl, kpiHitVal, kpiHitSub);

      // KPI 2: Total Tokens & Requests
      const kpiTok = document.createElement("div");
      kpiTok.className = "metrics-kpi";
      const kpiTokLbl = document.createElement("div");
      kpiTokLbl.className = "metrics-kpi-label";
      kpiTokLbl.textContent = dict.metrics_total_tokens;
      const kpiTokVal = document.createElement("div");
      kpiTokVal.className = "metrics-kpi-val";
      kpiTokVal.textContent = formatCompactInt(totalAll) ?? dict.metrics_na;
      kpiTokVal.title = formatExactInt(totalAll) || "";
      const kpiTokSub = document.createElement("div");
      kpiTokSub.className = "metrics-kpi-sub";
      kpiTokSub.textContent =
        typeof usage.requests === "number"
          ? dict.metrics_requests_fmt(usage.requests)
          : formatExactInt(totalAll) || "";
      kpiTok.append(kpiTokLbl, kpiTokVal, kpiTokSub);

      // KPI 3: Cost (only if known, otherwise clear non-fake indicator)
      const kpiCost = document.createElement("div");
      kpiCost.className = "metrics-kpi";
      const kpiCostLbl = document.createElement("div");
      kpiCostLbl.className = "metrics-kpi-label";
      kpiCostLbl.textContent = dict.metrics_cost_label;
      const costStr = formatUsdCost(usage.cost);
      const kpiCostVal = document.createElement("div");
      kpiCostVal.className = "metrics-kpi-val";
      kpiCostVal.textContent = costStr ?? dict.metrics_na;
      const kpiCostSub = document.createElement("div");
      kpiCostSub.className = "metrics-kpi-sub";
      kpiCostSub.textContent = costStr ? "USD" : dict.metrics_cost_unknown;
      kpiCost.append(kpiCostLbl, kpiCostVal, kpiCostSub);

      hero.append(kpiHit, kpiTok, kpiCost);
      usageCard.appendChild(hero);

      if (totalAll > 0) {
        const track = document.createElement("div");
        track.className = "metrics-bar-track";
        const segments = [
          { cls: "seg-cache-read", val: cr, label: dict.metrics_tok_cache_read },
          { cls: "seg-input", val: inp, label: dict.metrics_tok_input },
          { cls: "seg-cache-write", val: cw, label: dict.metrics_tok_cache_write },
          { cls: "seg-output", val: out, label: dict.metrics_tok_output },
        ];
        for (const seg of segments) {
          if (seg.val <= 0) continue;
          const el = document.createElement("div");
          el.className = `metrics-bar-seg ${seg.cls}`;
          el.style.width = `${((seg.val / totalAll) * 100).toFixed(2)}%`;
          el.title = `${seg.label}: ${formatExactInt(seg.val)}`;
          track.appendChild(el);
        }
        usageCard.appendChild(track);
      }

      const tokGrid = document.createElement("div");
      tokGrid.className = "metrics-token-grid";
      const breakdown = [
        { cls: "seg-cache-read", label: dict.metrics_tok_cache_read, val: cr },
        { cls: "seg-input", label: dict.metrics_tok_input, val: inp },
        { cls: "seg-cache-write", label: dict.metrics_tok_cache_write, val: cw },
        { cls: "seg-output", label: dict.metrics_tok_output, val: out },
      ];
      for (const item of breakdown) {
        const box = document.createElement("div");
        box.className = "metrics-tok-box";
        const th = document.createElement("div");
        th.className = "metrics-tok-head";
        const sw = document.createElement("span");
        sw.className = `metrics-swatch ${item.cls}`;
        const tl = document.createElement("span");
        tl.textContent = item.label;
        th.append(sw, tl);

        const tv = document.createElement("div");
        tv.className = "metrics-tok-val";
        tv.textContent = formatCompactInt(item.val) ?? dict.metrics_na;
        tv.title = formatExactInt(item.val) || "";
        box.append(th, tv);
        tokGrid.appendChild(box);
      }
      usageCard.appendChild(tokGrid);
    } else {
      const emptyUsage = document.createElement("div");
      emptyUsage.className = "metrics-no-usage";
      if (!hasReceivedMetrics) {
        emptyUsage.textContent = dict.metrics_loading;
      } else if (sess.driver === "shell") {
        emptyUsage.textContent = dict.metrics_no_usage_shell;
      } else if (sess.driver === "agy") {
        emptyUsage.textContent = dict.agy_usage;
      } else if (sess.is_exited) {
        emptyUsage.textContent = dict.metrics_no_usage_exited;
      } else {
        emptyUsage.textContent = dict.metrics_no_usage_pending;
      }
      usageCard.appendChild(emptyUsage);
    }

    metricsDetailEl.appendChild(usageCard);
    metricsDetailEl.appendChild(breakdown);
    sessionModels(breakdown, m);

    // 3. System Resources & Execution Telemetry Side-by-Side Cards
    const sysGrid = document.createElement("div");
    sysGrid.className = "metrics-sys-grid";

    // Card A: Process Resource Occupancy
    const resCard = document.createElement("div");
    resCard.className = "metrics-card";
    const resHead = document.createElement("div");
    resHead.className = "metrics-card-head";
    const resTitle = document.createElement("span");
    resTitle.className = "metrics-card-title";
    resTitle.textContent = dict.metrics_res_card;
    resHead.appendChild(resTitle);
    resCard.appendChild(resHead);

    const cpuStr = m ? formatCpuPct(m.cpu) : null;
    const rssStr = m ? formatBytesRss(m.memory) : null;
    const procStr =
      m && typeof m.processes === "number"
        ? m.processes === 0 && sess.is_exited
          ? dict.metrics_exited_res
          : String(m.processes)
        : dict.metrics_na;
    const uptimeStr = formatDurationFull(m?.uptime) ?? dict.metrics_na;

    const resList = document.createElement("div");
    resList.className = "metrics-kv-list";
    resList.append(
      makeKvBox(
        dict.metrics_cpu,
        cpuStr ?? (sess.is_exited ? dict.metrics_exited_res : dict.metrics_na)
      ),
      makeKvBox(
        dict.metrics_rss,
        rssStr ?? (sess.is_exited ? dict.metrics_exited_res : dict.metrics_na),
        m && typeof m.memory === "number" ? `${formatExactInt(m.memory)} B` : ""
      ),
      makeKvBox(dict.metrics_procs, procStr),
      makeKvBox(dict.metrics_uptime, uptimeStr)
    );
    resCard.appendChild(resList);

    // Card B: Session Execution & Turn Stats
    const actCard = document.createElement("div");
    actCard.className = "metrics-card";
    const actHead = document.createElement("div");
    actHead.className = "metrics-card-head";
    const actTitle = document.createElement("span");
    actTitle.className = "metrics-card-title";
    actTitle.textContent = dict.metrics_act_card;
    actHead.appendChild(actTitle);
    actCard.appendChild(actHead);

    const turnsVal = m && (sess.has_hook_telemetry || m.turns) ? String(m.turns) : dict.metrics_na;
    const toolsVal = m && sess.has_hook_telemetry ? String(m.tools) : dict.metrics_na;
    const failCount = m && sess.has_hook_telemetry ? m.failures : null;
    const failVal = failCount !== null ? String(failCount) : dict.metrics_na;

    const actList = document.createElement("div");
    actList.className = "metrics-kv-list";
    actList.append(
      makeKvBox(dict.metrics_turns, turnsVal),
      makeKvBox(dict.metrics_tools, toolsVal),
      makeKvBox(dict.metrics_failures, failVal, "", failCount !== null && failCount > 0),
      makeKvBox(dict.metrics_hook_status, sess.hook_mode_desc, sess.hook_mode_desc)
    );
    actCard.appendChild(actList);

    sysGrid.append(resCard, actCard);
    metricsDetailEl.appendChild(sysGrid);
  }

  function showToast(level, message) {
    const el = document.createElement("div");
    el.className = `toast toast-${level}`;
    el.textContent = message;
    toastContainerEl.appendChild(el);
    setTimeout(() => el.remove(), 4200);
  }

  // === Frameless Window Drag, Double-Click Maximize, Resize & Caption Controls ===
  function bindDragRegion(el) {
    el.addEventListener("mousedown", (ev) => {
      if (ev.button !== 0) return;
      if (ev.target.closest("button")) return;
      if (ev.detail === 2) {
        sendCmd({ type: "window_control", action: "toggle_maximize" });
      } else {
        sendCmd({ type: "window_control", action: "drag" });
      }
    });
  }

  bindDragRegion(document.getElementById("titlebar-drag"));
  bindDragRegion(document.getElementById("titlebar-drag-left"));

  document.getElementById("win-min").addEventListener("click", (ev) => {
    ev.currentTarget.blur();
    sendCmd({ type: "window_control", action: "minimize" });
  });
  document.getElementById("win-max").addEventListener("click", (ev) => {
    ev.currentTarget.blur();
    sendCmd({ type: "window_control", action: "toggle_maximize" });
  });
  document.getElementById("win-close").addEventListener("click", () => {
    sendCmd({ type: "window_control", action: "close" });
  });

  document.querySelectorAll("[data-rz]").forEach((handle) => {
    handle.addEventListener("mousedown", (ev) => {
      if (ev.button !== 0) return;
      ev.preventDefault();
      const direction = handle.getAttribute("data-rz");
      sendCmd({ type: "window_control", action: "resize", direction });
    });
  });

  // === Appearance controls ===
  themeBtn.addEventListener("click", () => {
    themeBtn.blur();
    sendCmd({ type: "set_theme", theme: currentTheme === "light" ? "dark" : "light" });
    scheduleTerminalFocus();
  });
  document.getElementById("btn-lang-toggle").addEventListener("click", (ev) => {
    ev.currentTarget.blur();
    const next = currentLang === "zh" ? "en" : "zh";
    currentLang = next;
    applyStaticI18n();
    if (snapshot) renderSnapshot({ ...snapshot, language: next });
    sendCmd({ type: "set_language", language: next });
    scheduleTerminalFocus();
  });

  fontButton.addEventListener("click", (ev) => {
    ev.currentTarget.blur();
    openFontSettingsModal();
  });

  document.querySelectorAll("[data-pick-font]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const f = btn.getAttribute("data-pick-font");
      if (f) inputFontFamilyEl.value = f;
      previewFont();
    });
  });

  formFontSettingsEl.addEventListener("input", previewFont);
  formFontSettingsEl.addEventListener("submit", (ev) => {
    ev.preventDefault();
    const family = inputFontFamilyEl.value.trim() || "JetBrainsMono NF";
    const size = Math.max(10, Math.min(28, parseInt(inputFontSizeEl.value, 10) || 14));
    sendCmd({ type: "set_font", font_family: family, font_size: size, text_density: densityInput.value });
    closeAllModals();
  });

  // === Action Listeners ===
  document.querySelectorAll("[data-spawn-builtin]").forEach((btn) => {
    btn.addEventListener("click", () => {
      btn.blur();
      const driver = btn.getAttribute("data-spawn-builtin");
      if (driver) spawnBuiltinInSelected(driver);
    });
  });

  document.getElementById("btn-add-project").addEventListener("click", requestNativeFolderPicker);
  document.getElementById("btn-empty-pick-folder").addEventListener("click", requestNativeFolderPicker);
  document.getElementById("btn-open-custom").addEventListener("click", (ev) => {
    ev.currentTarget.blur();
    openCustomAgentModal();
  });
  document.getElementById("btn-empty-custom").addEventListener("click", (ev) => {
    ev.currentTarget.blur();
    openCustomAgentModal();
  });
  document.getElementById("btn-new-tab").addEventListener("click", (ev) => {
    ev.currentTarget.blur();
    openCustomAgentModal();
  });
  btnJumpUrgentEl.addEventListener("click", (ev) => {
    ev.currentTarget.blur();
    jumpToUrgent();
  });

  btnRenameActiveEl.addEventListener("click", (ev) => {
    ev.currentTarget.blur();
    if (!snapshot || snapshot.active_session_num == null) return;
    const sess = snapshot.sessions.find((s) => s.num === snapshot.active_session_num);
    if (sess) openRenameSessionModal(sess);
  });

  btnRespawnActiveEl.addEventListener("click", (ev) => {
    ev.currentTarget.blur();
    if (!snapshot || snapshot.active_session_num == null) return;
    const geo = estimateStageGeometry();
    sendCmd({
      type: "respawn_session",
      session_num: snapshot.active_session_num,
      cols: geo.cols,
      rows: geo.rows,
    });
  });


  function toggleHooksDrawer(ev) {
    if (ev && ev.currentTarget && typeof ev.currentTarget.blur === "function") {
      ev.currentTarget.blur();
    }
    if (!snapshot) return;
    const nextShow = !snapshot.show_hook_drawer;
    const width = Math.round(sidebarEl.getBoundingClientRect().width);
    sendCmd({
      type: "update_layout",
      sidebar_width: width,
      show_hook_drawer: nextShow,
    });
    scheduleTerminalFocus();
  }

  btnMetricsCockpitEl.addEventListener("click", (ev) => {
    ev.currentTarget.blur();
    if (isMetricsModalOpen()) {
      closeAllModals();
    } else {
      openMetricsModal();
    }
  });

  modalMetricsEl.addEventListener("keydown", (ev) => {
    if (metricsView !== "sessions") return;
    if (ev.key !== "ArrowDown" && ev.key !== "ArrowUp") return;
    const rows = [...metricsSessionListEl.querySelectorAll(".metrics-row")];
    if (rows.length < 2) return;
    ev.preventDefault();
    const curIdx = rows.findIndex((r) => Number(r.dataset.sessionNum) === metricsSelectedNum);
    const step = ev.key === "ArrowDown" ? 1 : -1;
    const nextIdx = ((curIdx < 0 ? 0 : curIdx) + step + rows.length) % rows.length;
    const nextNum = Number(rows[nextIdx].dataset.sessionNum);
    if (Number.isFinite(nextNum)) {
      metricsSelectedNum = nextNum;
      renderMetricsCockpit();
      metricsSessionListEl.querySelector(".metrics-row.selected")?.focus();
    }
  });

  btnToggleHooksEl.addEventListener("click", toggleHooksDrawer);
  document.getElementById("btn-close-drawer").addEventListener("click", toggleHooksDrawer);

  document.querySelectorAll("[data-close-modal]").forEach((btn) => {
    btn.addEventListener("click", closeAllModals);
  });

  modalBackdropEl.addEventListener("click", (ev) => {
    if (ev.target === modalBackdropEl) closeAllModals();
  });

  // === Global Keyboard Safety Net: Never drop Up/Down/Enter/Esc when terminal is open ===
  function encodeFallbackTerminalKey(ev, appCursor) {
    switch (ev.key) {
      case "ArrowUp":
        return appCursor ? "\x1bOA" : "\x1b[A";
      case "ArrowDown":
        return appCursor ? "\x1bOB" : "\x1b[B";
      case "ArrowRight":
        return appCursor ? "\x1bOC" : "\x1b[C";
      case "ArrowLeft":
        return appCursor ? "\x1bOD" : "\x1b[D";
      case "Enter":
        return ev.altKey ? "\x1b\r" : "\r";
      case "Escape":
        return "\x1b";
      case "Backspace":
        return "\x7f";
      case "Tab":
        return ev.shiftKey ? "\x1b[Z" : "\t";
      case "Home":
        return appCursor ? "\x1bOH" : "\x1b[H";
      case "End":
        return appCursor ? "\x1bOF" : "\x1b[F";
      case "PageUp":
        return "\x1b[5~";
      case "PageDown":
        return "\x1b[6~";
      default:
        if (ev.key.length === 1 && !ev.ctrlKey && !ev.metaKey) {
          return ev.altKey ? `\x1b${ev.key}` : ev.key;
        }
        return null;
    }
  }

  window.addEventListener(
    "keydown",
    (ev) => {
      if (ev.ctrlKey && ev.shiftKey && !ev.altKey && !ev.metaKey && ev.code === "KeyM"
          && (isMetricsModalOpen() || modalBackdropEl.classList.contains("hidden"))) {
        ev.preventDefault();
        ev.stopPropagation();
        if (!ev.repeat) btnMetricsCockpitEl.click();
        return;
      }
      if (ev.key === "F11" && !ev.altKey && !ev.ctrlKey && !ev.shiftKey && !ev.metaKey) {
        ev.preventDefault();
        ev.stopPropagation();
        if (!ev.repeat) toggleFullscreen();
        return;
      }
      if (!modalBackdropEl.classList.contains("hidden")) {
        if (ev.key === "Escape") {
          ev.preventDefault();
          closeAllModals();
        }
        return;
      }

      if (ev.isComposing || ev.keyCode === 229) return;
      if ((ev.ctrlKey || ev.metaKey) && ev.shiftKey && ev.code === "KeyE") {
        ev.preventDefault();
        if (!ev.repeat) files.toggle();
        return;
      }
      if (files.ownsFocus()) return;
      if (!snapshot || selectedEmptySlot != null || snapshot.active_session_num == null) return;

      const ae = document.activeElement;
      if (ae && ae.classList && ae.classList.contains("xterm-helper-textarea")) {
        return; // xterm already owns focus and will handle this keydown natively
      }
      if (ae?.matches("input, select, textarea, button:focus-visible, [role=separator]")) {
        return;
      }

      if (ev.altKey && (ev.key === "u" || ev.key === "U")) {
        ev.preventDefault();
        jumpToUrgent();
        return;
      }

      const activeNum = snapshot.active_session_num;
      const entry = terminals.get(activeNum);
      if (!entry) return;

      const appCursor = Boolean(entry.term.modes && entry.term.modes.applicationCursorKeysMode);
      const seq = encodeFallbackTerminalKey(ev, appCursor);
      if (seq !== null) {
        ev.preventDefault();
        ev.stopPropagation();
        focusActiveTerminal();
        sendPtyInput(activeNum, seq);
      }
    },
    true
  );

  window.addEventListener("focus", () => {
    scheduleLayoutRefit();
    scheduleTerminalFocus();
  });

  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) {
      scheduleLayoutRefit();
      scheduleTerminalFocus();
    }
  });

  formCustomAgentEl.addEventListener("submit", (ev) => {
    ev.preventDefault();
    const command = inputCustomCmdEl.value.trim();
    if (!command) return;
    const label = inputCustomLabelEl.value.trim() || null;
    const driver = selectCustomDriverEl.value;
    const savePreset = checkSavePresetEl.checked;
    const geo = estimateStageGeometry(modalTargetSlot);
    sendCmd({
      type: "spawn_custom",
      target_slot: modalTargetSlot,
      project_index: modalProjectIndex,
      command,
      label,
      driver,
      save_preset: savePreset,
      cols: geo.cols,
      rows: geo.rows,
    });
    closeAllModals();
  });

  // Keep the preferred height independent of temporary window constraints.
  let drawerDrag = null;
  function setDrawerHeight(height) {
    hookDrawerEl.style.height = height == null ? "" : `${height}px`;
  }

  function drawerLimit() {
    const minStage = stageEl.dataset.mode === "single" ? 120
      : parseFloat(stageEl.style.getPropertyValue("--min-stage"));
    return Math.max(64, hookDrawerEl.offsetHeight + stageEl.offsetHeight - minStage);
  }

  function saveDrawerHeight(height) {
    setDrawerHeight(height);
    sendCmd({ type: "resize_hook_drawer", height });
    scheduleLayoutRefit();
  }

  hookResizer.addEventListener("pointerdown", ev => {
    if (ev.button !== 0 || drawerDrag) return;
    ev.preventDefault();
    hookResizer.setPointerCapture(ev.pointerId);
    drawerDrag = { id: ev.pointerId, y: ev.clientY, start: hookDrawerEl.offsetHeight, max: drawerLimit() };
    hookResizer.classList.add("dragging");
  });
  hookResizer.addEventListener("pointermove", ev => {
    if (drawerDrag?.id !== ev.pointerId) return;
    const { start, y, max } = drawerDrag;
    setDrawerHeight(Math.max(64, Math.min(max, Math.round(start + y - ev.clientY))));
  });
  hookResizer.addEventListener("lostpointercapture", ev => {
    if (drawerDrag?.id !== ev.pointerId) return;
    const changed = drawerDrag.start !== hookDrawerEl.offsetHeight;
    drawerDrag = null;
    hookResizer.classList.remove("dragging");
    if (changed) saveDrawerHeight(hookDrawerEl.offsetHeight);
    else setDrawerHeight(snapshot.hook_drawer_height);
  });
  hookResizer.addEventListener("dblclick", () => saveDrawerHeight(null));
  hookResizer.addEventListener("keydown", ev => {
    if (ev.key === "Enter") return saveDrawerHeight(null);
    if (ev.key !== "ArrowUp" && ev.key !== "ArrowDown") return;
    ev.preventDefault();
    const height = hookDrawerEl.offsetHeight + (ev.key === "ArrowUp" ? 16 : -16);
    saveDrawerHeight(Math.max(64, Math.min(drawerLimit(), height)));
  });
  const drawerObserver = new ResizeObserver(() => {
    if (!hookDrawerEl.offsetHeight) return;
    hookResizer.setAttribute("aria-valuemax", drawerLimit());
    hookResizer.setAttribute("aria-valuenow", hookDrawerEl.offsetHeight);
  });
  drawerObserver.observe(hookDrawerEl);
  drawerObserver.observe(stageEl);

  // === Draggable Sidebar Splitter ===
  let isDraggingSidebar = false;
  resizerEl.addEventListener("mousedown", (ev) => {
    ev.preventDefault();
    isDraggingSidebar = true;
    resizerEl.classList.add("dragging");
    document.body.style.cursor = "col-resize";
  });

  window.addEventListener("mousemove", (ev) => {
    if (!isDraggingSidebar) return;
    const clamped = Math.max(200, Math.min(560, ev.clientX));
    sidebarEl.style.width = `${clamped}px`;
    fitAllTerminals();
  });

  window.addEventListener("mouseup", () => {
    if (!isDraggingSidebar) return;
    isDraggingSidebar = false;
    resizerEl.classList.remove("dragging");
    document.body.style.cursor = "";
    const width = Math.round(sidebarEl.getBoundingClientRect().width);
    sendCmd({
      type: "update_layout",
      sidebar_width: width,
      show_hook_drawer: snapshot ? snapshot.show_hook_drawer : true,
    });
    scheduleTerminalFocus();
  });

  const resizeObserver = new ResizeObserver(() => {
    requestAnimationFrame(() => fitAllTerminals());
  });

  // === WebSocket Connection ===
  function connectWebSocket() {
    ws = new WebSocket(wsUrl);
    ws.binaryType = "arraybuffer";

    ws.addEventListener("message", (ev) => {
      if (typeof ev.data === "string") {
        try {
          const msg = JSON.parse(ev.data);
          if (msg.type === "snapshot") {
            renderSnapshot(msg);
          } else if (msg.type === "model_history") {
            renderModelHistory(msg);
          } else if (msg.type === "metrics") {
            handleMetricsMessage(msg);
          } else if (msg.type === "toast") {
            showToast(msg.level || "info", msg.message || "");
          }
        } catch (_) {}
      } else if (ev.data instanceof ArrayBuffer) {
        const view = new Uint8Array(ev.data);
        if (view.length > 5 && view[0] === 0x01) {
          const sessionNum =
            ((view[1] << 24) | (view[2] << 16) | (view[3] << 8) | view[4]) >>> 0;
          const entry = ensureTerminal(sessionNum);
          entry.term.write(view.subarray(5));
        }
      }
    });

    ws.addEventListener("open", () => {
      if (isMetricsModalOpen()) {
        requestMetricsNow();
      }
    });

    ws.addEventListener("close", () => {
      setTimeout(connectWebSocket, 1000);
    });
  }

  applyStaticI18n();
  connectWebSocket();
})();
