(() => {
  "use strict";

  const params = new URLSearchParams(window.location.search);
  const token = params.get("token") || "";
  const wsProto = window.location.protocol === "https:" ? "wss:" : "ws:";
  const wsUrl = `${wsProto}//${window.location.host}/ws?token=${encodeURIComponent(token)}`;
  const encoder = new TextEncoder();

  const I18N = {
    zh: {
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
      shell_title: "原生交互终端",
      desc_shell: "在项目目录下打开 UTF-8 PowerShell / Bash，预置 AGENT_MUX_HOOK_CMD",
      saved_presets_heading: "已保存的自定义智能体预设",
      define_custom_btn: "自定义智能体命令...",
      drawer_heading: "实时钩子状态流",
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
      modal_font_title: "终端字体与图标设置",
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
      pick_history: "待激活 · 选择历史对话",
      forget: "从历史列表移除",
      tip_del_preset: "删除预设",
    },
    en: {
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
      shell_title: "Terminal Shell",
      desc_shell: "Interactive UTF-8 PowerShell / Bash with AGENT_MUX_HOOK_CMD preloaded",
      saved_presets_heading: "Saved Custom Agent Presets",
      define_custom_btn: "Define Custom Agent Command...",
      drawer_heading: "LIVE HOOK STREAM",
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
      modal_font_title: "Terminal Font & Glyph Settings",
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

  const themeBtn = document.getElementById("btn-theme-toggle");
  const langZhEl = document.getElementById("lang-zh");
  const langEnEl = document.getElementById("lang-en");
  const iconWinMaxEl = document.getElementById("icon-win-max");
  const iconWinRestoreEl = document.getElementById("icon-win-restore");

  const tabListEl = document.getElementById("tab-list");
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

  const formRenameSessionEl = document.getElementById("modal-rename-session");
  const inputSessionTitleEl = document.getElementById("input-session-title");
  const btnResetAutoTitleEl = document.getElementById("btn-reset-auto-title");
  const toastContainerEl = document.getElementById("toast-container");

  let modalProjectIndex = 0;
  let modalTargetSlot = null;
  let renameTargetSessionNum = null;

  function t() {
    return I18N[currentLang] || I18N.zh;
  }

  function applyStaticI18n() {
    const dict = t();
    document.documentElement.lang = currentLang === "en" ? "en" : "zh-CN";
    const light = currentTheme === "light";
    setToggle(themeBtn, light ? dict.theme_dark : dict.theme_light, light);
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
    const cols = Math.max(10, Math.floor((rect.width - 24) / (currentFontSize * 0.6)));
    const rows = Math.max(4, Math.floor((rect.height - (cell ? 42 : 18)) / (currentFontSize * 1.35)));
    return { cols, rows };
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
    pane.addEventListener("mousedown", () => {
      if (selectedEmptySlot != null || snapshot?.active_session_num !== sessionNum) {
        sendCmd({ type: "select_session", session_num: sessionNum });
      }
      term.focus();
    }, true);
    stageEl.appendChild(pane);

    const term = new window.Terminal({
      fontFamily: buildFontStack(currentFontPrimary),
      fontSize: currentFontSize,
      lineHeight: 1.08,
      customGlyphs: true,
      rescaleOverlappingGlyphs: true,
      cursorBlink: true,
      cursorStyle: "block",
      cursorInactiveStyle: "outline",
      scrollback: 8000,
      allowProposedApi: true,
      macOptionIsMeta: true,
      theme: terminalThemes[currentTheme],
      minimumContrastRatio: currentTheme === "light" ? 4.5 : 1,
    });

    const fit = new window.FitAddon.FitAddon();
    term.loadAddon(fit);

    if (window.Unicode11Addon && window.Unicode11Addon.Unicode11Addon) {
      const unicode11 = new window.Unicode11Addon.Unicode11Addon();
      term.loadAddon(unicode11);
      term.unicode.activeVersion = "11";
    }

    term.open(pane);

    term.attachCustomKeyEventHandler((ev) => {
      if (ev.type !== "keydown") return true;
      if (ev.ctrlKey && !ev.altKey && (ev.key === "c" || ev.key === "C")) {
        if (ev.shiftKey || term.hasSelection()) {
          const sel = term.getSelection();
          if (sel && navigator.clipboard) {
            navigator.clipboard.writeText(sel).catch(() => {});
            term.clearSelection();
          }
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

    const record = { term, fit, pane, lastCols: 0, lastRows: 0 };
    terminals.set(sessionNum, record);
    resizeObserver.observe(pane);
    return record;
  }

  function applyFontToAllTerminals(primaryFace, fontSize) {
    const stack = buildFontStack(primaryFace);
    for (const [num, entry] of terminals.entries()) {
      entry.term.options.fontFamily = stack;
      entry.term.options.fontSize = fontSize;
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
    ]).then(() => {
      applyFontToAllTerminals(currentFontPrimary, currentFontSize);
    });
  }

  function fitSingleTerminal(sessionNum, entry) {
    if (!entry.pane.classList.contains("visible")) return;
    try {
      const buf = entry.term.buffer?.active;
      const wasAtBottom = !buf || buf.viewportY >= buf.baseY - 1;
      entry.fit.fit();
      if (wasAtBottom) {
        entry.term.scrollToBottom();
      }
      const cols = entry.term.cols;
      const rows = entry.term.rows;
      if (cols !== entry.lastCols || rows !== entry.lastRows) {
        entry.lastCols = cols;
        entry.lastRows = rows;
        sendCmd({ type: "resize_pty", session_num: sessionNum, cols, rows });
      }
    } catch (_) {}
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
    if (selectedEmptySlot != null || sessionDrag) return;
    if (!snapshot || snapshot.active_session_num == null) return;
    if (!modalBackdropEl.classList.contains("hidden")) return;
    const activeEntry = terminals.get(snapshot.active_session_num);
    if (!activeEntry) return;

    if (document.activeElement?.matches("select, input, button:focus-visible")) return;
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
      for (const { term } of terminals.values()) {
        term.options.theme = terminalThemes[currentTheme];
        term.options.minimumContrastRatio = currentTheme === "light" ? 4.5 : 1;
      }
    }
    currentLang = snap.language === "en" ? "en" : "zh";
    applyStaticI18n();
    syncFullscreen();


    const nextFont = snap.font_family || "JetBrainsMono NF";
    const nextSize = snap.font_size || 14;
    fontBadgeLabelEl.textContent = nextFont;
    fontBadgeLabelEl.title = `${nextFont} (${nextSize}px)`;
    if (nextFont !== currentFontPrimary || nextSize !== currentFontSize) {
      currentFontPrimary = nextFont;
      currentFontSize = nextSize;
      applyFontToAllTerminals(currentFontPrimary, currentFontSize);
    }

    document.body.classList.toggle("is-maximized", Boolean(snap.is_maximized));
    iconWinMaxEl.classList.toggle("hidden", Boolean(snap.is_maximized));
    iconWinRestoreEl.classList.toggle("hidden", !snap.is_maximized);

    // 2. Persisted layout dimensions
    if (!isDraggingSidebar && snap.sidebar_width >= 200) {
      sidebarEl.style.width = `${snap.sidebar_width}px`;
    }
    hookDrawerEl.classList.toggle("hidden", !snap.show_hook_drawer);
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
            open.append(title, detail);
            open.addEventListener("click", () => chooseHistoryPane(entry.id, title.textContent));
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
    modalBackdropEl.classList.remove("hidden");
    historyModalEl.classList.remove("hidden");
    body.querySelector("button").focus();
  }

  function launchCommand(driver, mode) {
    if (mode === "continue") return driver === "codex" ? "codex resume --last" : `${driver} -c`;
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
    document.getElementById("launch-title").textContent = { claude: "Claude Code", omp: "omp", codex: "Codex" }[driver];
    document.getElementById("launch-project").textContent = snapshot?.projects[project]?.path ?? ".";
    for (const btn of launchChoices) {
      btn.querySelector("code").textContent = launchCommand(driver, btn.dataset.launchMode);
    }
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
      const command = launchCommand(driver, btn.dataset.launchMode);
      const launch = btn.dataset.launchMode === "new"
        ? { type: "spawn_builtin" }
        : { type: "spawn_custom", command, save_preset: false };
      sendCmd({ ...launch, driver, target_slot: modalTargetSlot, project_index: modalProjectIndex, cols, rows });
      closeAllModals();
    });
  }

  launchModalEl.addEventListener("keydown", (ev) => {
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

  function closeAllModals() {
    modalBackdropEl.classList.add("hidden");
    launchModalEl.classList.add("hidden");
    historyModalEl.classList.add("hidden");
    formCustomAgentEl.classList.add("hidden");
    formFontSettingsEl.classList.add("hidden");
    formRenameSessionEl.classList.add("hidden");
    scheduleTerminalFocus();
  }

  function openRenameSessionModal(sess) {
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

    modalBackdropEl.classList.remove("hidden");
    formCustomAgentEl.classList.remove("hidden");
    formFontSettingsEl.classList.add("hidden");
    formRenameSessionEl.classList.add("hidden");
    inputCustomCmdEl.value = "";
    inputCustomLabelEl.value = "";
    selectCustomDriverEl.value = "auto";
    requestAnimationFrame(() => inputCustomCmdEl.focus());
  }

  function openFontSettingsModal() {
    modalBackdropEl.classList.remove("hidden");
    formFontSettingsEl.classList.remove("hidden");
    formCustomAgentEl.classList.add("hidden");
    formRenameSessionEl.classList.add("hidden");
    inputFontFamilyEl.value = currentFontPrimary;
    inputFontSizeEl.value = String(currentFontSize);
    requestAnimationFrame(() => inputFontFamilyEl.focus());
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

  document.getElementById("btn-font-settings").addEventListener("click", (ev) => {
    ev.currentTarget.blur();
    openFontSettingsModal();
  });

  document.querySelectorAll("[data-pick-font]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const f = btn.getAttribute("data-pick-font");
      if (f) inputFontFamilyEl.value = f;
    });
  });

  formFontSettingsEl.addEventListener("submit", (ev) => {
    ev.preventDefault();
    const family = inputFontFamilyEl.value.trim() || "JetBrainsMono NF";
    const size = Math.max(10, Math.min(28, parseInt(inputFontSizeEl.value, 10) || 14));
    currentFontPrimary = family;
    currentFontSize = size;
    applyFontToAllTerminals(family, size);
    sendCmd({ type: "set_font", font_family: family, font_size: size });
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

      if (!snapshot || selectedEmptySlot != null || snapshot.active_session_num == null) return;

      const ae = document.activeElement;
      if (ae && ae.classList && ae.classList.contains("xterm-helper-textarea")) {
        return; // xterm already owns focus and will handle this keydown natively
      }
      if (ae?.matches("input, select, textarea, button:focus-visible")) {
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
    requestAnimationFrame(fitAllTerminals);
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

    ws.addEventListener("close", () => {
      setTimeout(connectWebSocket, 1000);
    });
  }

  applyStaticI18n();
  connectWebSocket();
})();
