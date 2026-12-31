"use strict";

function createFileView({ token, showToast, scheduleTerminalFocus, openWeb }) {
  const panel = document.getElementById("files");
  const toggleButton = document.getElementById("btn-files");
  const el = name => document.getElementById(`files-${name}`);
  const root = el("root"), content = el("content"), status = el("message"), matches = el("matches");
  const counts = el("counts");
  const split = el("split"), back = el("back"), mode = el("mode"), tree = el("tree-toggle");
  const sketch = el("sketch");
  const messages = {
    zh: {
      files: "文件", tree: "项目目录", back: "返回上一处 (Alt+←)", preview: "预览", source: "源码",
      refresh: "刷新目录和文件", expand: "展开文件视图", restore: "恢复并排显示", close: "关闭文件视图",
      split: "调整文件视图宽度", select: "选择一个文件以预览", empty: "空目录", loading: "读取中…",
      hint: "Ctrl / ⌘ + 单击或 F12 转到定义", searching: "正在查找定义…", none: "项目中没有找到定义",
      choose: "选择定义", missing: "文件不存在或无法读取", binary: "不支持预览该文件类型",
      utf8: "该文件不是 UTF-8 文本", unsupported: "不支持此图片格式",
      diagram: "Mermaid 图表", zoom: "点击放大或缩小图表", diagramError: "图表无法渲染，显示源码",
      sketch: "手绘", sketchHint: "切换图表手绘风格",
      counts: (lines, chars) => `${lines} 行 · ${chars} 字符`,
      too_large: "文件超出预览大小限制", invalid: "无效路径或标识符", denied: "无法访问此路径",
      project_changed: "项目已切换，请刷新", render: "渲染失败，已显示纯文本", image: "图片",
    },
    en: {
      files: "Files", tree: "Project files", back: "Go back (Alt+Left)", preview: "Preview", source: "Source",
      refresh: "Refresh files", expand: "Expand files", restore: "Restore split view", close: "Close files",
      split: "Resize files", select: "Select a file to preview", empty: "Empty folder", loading: "Loading…",
      hint: "Ctrl / ⌘ + click or F12 to go to definition", searching: "Finding definition…", none: "No project definition found",
      choose: "Choose a definition", missing: "File missing or unreadable", binary: "Unsupported file type",
      utf8: "This file is not UTF-8 text", unsupported: "Unsupported image format",
      diagram: "Mermaid diagram", zoom: "Click to zoom in or out", diagramError: "Cannot render diagram. Showing source.",
      sketch: "Sketch", sketchHint: "Toggle hand-drawn diagrams",
      counts: (lines, chars) => `${lines} line${lines === 1 ? "" : "s"} · ${chars} char${chars === 1 ? "" : "s"}`,
      too_large: "File exceeds the preview limit", invalid: "Invalid path or identifier", denied: "Cannot access this path",
      project_changed: "Project changed. Refresh files.", render: "Rendering failed. Showing plain text.", image: "Image",
    },
  };
  let t = messages.zh, project, current, worker, pending, symbol;
  let theme, diagrams, handDrawn = true;
  let requestId = 0;
  const history = [];
  const image = path => /\.(png|jpe?g|gif|webp)$/i.test(path);
  const markdown = path => /\.(md|markdown|mdown)$/i.test(path);
  const workspace = document.getElementById("workspace");
  const ownsFocus = () => !panel.classList.contains("hidden") &&
    (panel.contains(document.activeElement) || getComputedStyle(workspace).visibility === "hidden");

  function label(node, name) {
    node.title = name;
    node.setAttribute("aria-label", name);
  }

  function updateCounts() {
    counts.textContent = current?.lines ? t.counts(current.lines, current.chars) : "";
  }

  function toolbar() {
    const open = !panel.classList.contains("hidden");
    const expanded = panel.classList.contains("expanded");
    toggleButton.disabled = !project;
    toggleButton.querySelector("span").textContent = t.files;
    toggleButton.setAttribute("aria-pressed", open);
    label(toggleButton, `${t.files} (Ctrl+Shift+E)`);
    label(panel, t.files);
    label(tree, t.tree);
    label(el("tree"), t.tree);
    label(back, t.back);
    label(split, t.split);
    label(el("refresh"), t.refresh);
    label(el("close"), t.close);
    label(el("expand"), expanded ? t.restore : t.expand);
    el("expand").setAttribute("aria-pressed", expanded);
    back.disabled = !history.length;
    tree.disabled = !current;
    tree.setAttribute("aria-pressed", !panel.classList.contains("no-tree"));
    el("path").textContent = el("path").title = current?.path || project?.name || t.files;
    el("tree").firstElementChild.textContent = project?.name || "";
    mode.classList.toggle("hidden", !current || !markdown(current.path));
    mode.textContent = current?.preview ? t.source : t.preview;
    label(sketch, t.sketchHint);
    sketch.querySelector("span").textContent = t.sketch;
    if (!current) content.textContent = t.select;
    status.textContent = !current ? "" : current.preview ? "Markdown" : image(current.path) ? t.image : t.hint;
    updateCounts();
  }

  async function api(op, path, options = {}, signal) {
    const query = new URLSearchParams({ token, project: project.path, op, path, ...options });
    const response = await fetch(`/api/files?${query}`, { signal });
    const data = await response.json();
    if (data.error) throw new Error(data.error);
    return data;
  }

  function markSelected() {
    for (const node of root.querySelectorAll("[data-path]")) {
      node.classList.toggle("selected", node.dataset.path === current?.path);
    }
    for (const node of root.querySelectorAll('[data-dir][aria-expanded="false"]')) {
      if (current?.path.startsWith(`${node.dataset.dir}/`)) node.click();
    }
  }

  async function directory(parent, path) {
    const list = document.createElement("div");
    list.className = "file-list";
    list.textContent = t.loading;
    parent.replaceChildren(list);
    try {
      const { entries } = await api("list", path);
      if (!list.isConnected) return;
      list.textContent = entries.length ? "" : t.empty;
      for (const { name, is_dir } of entries) {
        const item = document.createElement("button");
        const full = path ? `${path}/${name}` : name;
        item.textContent = name;
        item.title = full;
        list.append(item);
        if (is_dir) {
          const children = document.createElement("div");
          list.append(children);
          item.dataset.dir = full;
          item.setAttribute("aria-expanded", "false");
          item.onclick = () => {
            const opening = item.getAttribute("aria-expanded") === "false";
            item.setAttribute("aria-expanded", opening);
            if (opening) directory(children, full);
            else children.replaceChildren();
          };
        } else {
          item.dataset.path = full;
          item.onclick = () => navigate({ path: full });
        }
      }
      if (current && (!path || current.path.startsWith(`${path}/`))) markSelected();
    } catch (error) {
      list.textContent = t[error.message] || t.missing;
    }
  }

  function cancelRead() {
    diagrams?.abort();
    sketch.classList.add("hidden");
    pending?.abort();
    pending = null;
    matches.classList.add("hidden");
    symbol = null;
    requestId++;
  }

  function location() {
    return { ...current, top: content.scrollTop, left: content.scrollLeft };
  }

  async function navigate(next, remember = true) {
    cancelRead();
    pending = new AbortController();
    const { signal } = pending;
    const { path, line, top, left, anchor } = next;
    if (current && remember) {
      history.push(location());
      if (history.length > 60) history.shift();
    }
    current = { path, preview: markdown(path) && (next.preview ?? true), line };
    if (panel.clientWidth < 640) panel.classList.add("no-tree");
    toolbar();
    markSelected();
    content.className = "";
    content.textContent = t.loading;
    content.focus({ preventScroll: true });
    try {
      if (image(path)) {
        const { src } = await api("image", path, {}, signal);
        if (signal.aborted) return;
        const img = new Image();
        img.src = src;
        img.alt = path;
        content.replaceChildren(img);
      } else {
        const { text } = await api("read", path, {}, signal);
        if (signal.aborted) return;
        const body = text.replace(/\r\n?/g, "\n");
        // Count logical rows and Unicode code points, not UTF-16 units or rendered wraps.
        let lines = 1, chars = 0;
        for (const ch of body) {
          if (ch === "\n") lines++;
          else chars++;
        }
        current.lines = lines;
        current.chars = chars;
        updateCounts();
        const result = await render({ path, text: body, preview: current.preview }, signal);
        if (signal.aborted) return;
        if (result.error) {
          status.textContent = t.render;
          current.preview = false;
          mode.textContent = t.preview;
        }
        if (current.preview) {
          content.className = "file-markdown";
          content.innerHTML = result.html;
          loadImages(signal);
          renderDiagrams();
        } else {
          showCode(body, result.html, line);
        }
      }
      content.scrollTo(left || 0, top ?? (line ? Math.max(0, (line - 1) * lineHeight - content.clientHeight / 3) : 0));
      if (anchor) scrollToHeading(anchor);
    } catch (error) {
      if (signal.aborted) return;
      content.textContent = t[error.message] || t.missing;
      status.textContent = "";
    }
  }

  function render(input, signal) {
    return new Promise(resolve => {
      worker ??= new Worker("/file-renderer.js");
      const stop = () => {
        worker.terminate();
        worker = null;
        finish({ error: true });
      };
      const timer = setTimeout(stop, 6000);
      function finish(value) {
        clearTimeout(timer);
        signal.removeEventListener("abort", stop);
        resolve(value);
      }
      signal.addEventListener("abort", stop, { once: true });
      worker.onerror = stop;
      worker.onmessage = event => finish(event.data);
      worker.postMessage(input);
    });
  }

  let lineHeight;
  function setLineHeight(next) {
    // Keep the same source row in view, including entries visited via Back.
    const scale = lineHeight ? next / lineHeight : 1;
    const top = content.classList.contains("file-source") ? content.scrollTop * scale : null;
    for (const entry of history) {
      if (!entry.preview && !image(entry.path)) entry.top *= scale;
    }
    lineHeight = next;
    content.style.setProperty("--line-height", `${next}px`);
    if (top !== null) content.scrollTop = top;
  }
  function showCode(text, html, line) {
    const numbers = document.createElement("pre");
    numbers.className = "file-lines";
    numbers.setAttribute("aria-hidden", "true");
    numbers.textContent = Array.from({ length: current.lines }, (_, i) => i + 1).join("\n");
    const code = document.createElement("pre");
    code.className = "file-code";
    if (html) code.innerHTML = html;
    else code.textContent = text;
    if (line) code.style.setProperty("--target-line", line - 1);
    content.className = "file-source";
    content.replaceChildren(numbers, code);
  }

  function localPath(raw) {
    if (!raw || /^(?:[a-z]+:|\/\/)/i.test(raw)) return null;
    const parts = raw.startsWith("/") ? [] : current.path.split("/").slice(0, -1);
    for (const part of raw.split(/[?#]/)[0].split("/")) {
      if (!part || part === ".") continue;
      if (part === "..") {
        if (!parts.length) return null;
        parts.pop();
      } else {
        try { parts.push(decodeURIComponent(part)); } catch { return null; }
      }
    }
    return parts.join("/");
  }

  // Share the file worker, processing one fence at a time so each has its own
  // timeout and a bad diagram never discards the rest of the document.
  async function renderDiagrams() {
    diagrams?.abort();
    const blocks = content.querySelectorAll('pre > code:is([class~="language-mermaid" i], [class~="language-mmd" i])');
    if (!blocks.length) return;
    sketch.classList.remove("hidden");
    diagrams = new AbortController();
    const { signal } = diagrams;
    for (const code of blocks) {
      const pre = code.parentElement;
      const { src, width } = await render({ diagram: code.textContent, theme, handDrawn }, signal);
      if (signal.aborted) return;
      const img = new Image();
      if (src) {
        img.src = src;
        try { await img.decode(); } catch { img.removeAttribute("src"); }
        if (signal.aborted) return;
      }
      let button = pre.previousElementSibling;
      if (!button?.classList.contains("file-diagram")) button = null;
      if (!img.hasAttribute("src")) {
        button?.remove();
        pre.classList.remove("hidden");
        pre.dataset.diagramError = t.diagramError;
        continue;
      }
      if (!button) {
        button = document.createElement("button");
        button.type = "button";
        button.className = "file-diagram";
        button.setAttribute("aria-pressed", "false");
        button.onclick = () => {
          const zoom = button.getAttribute("aria-pressed") === "false";
          button.setAttribute("aria-pressed", zoom);
          if (!zoom) button.scrollTo(0, 0);
        };
        pre.before(button);
      }
      img.style.setProperty("--diagram-width", `${width}px`);
      img.alt = `${t.diagram} · ${code.textContent.trim().split("\n")[0]}`;
      button.title = t.zoom;
      button.classList.toggle("sketch", handDrawn);
      button.replaceChildren(img);
      delete pre.dataset.diagramError;
      pre.classList.add("hidden");
    }
  }

  async function loadImages(signal) {
    for (const img of content.querySelectorAll("img[data-path]")) {
      if (signal.aborted) return;
      const path = localPath(img.dataset.path);
      if (path && image(path)) {
        try { img.src = (await api("image", path, {}, signal)).src; }
        catch { img.replaceWith(img.alt); }
      } else {
        img.replaceWith(img.alt);
      }
    }
  }

  function scrollToHeading(anchor) {
    try { anchor = decodeURIComponent(anchor); } catch { return; }
    for (const heading of content.querySelectorAll("h1,h2,h3,h4,h5,h6")) {
      const slug = heading.textContent.trim().toLowerCase().replace(/[^\p{L}\p{N}\s_-]/gu, "").replace(/\s+/g, "-");
      if (slug === anchor.toLowerCase()) {
        heading.scrollIntoView({ block: "start" });
        break;
      }
    }
  }

  function clickedSymbol(ev, code) {
    const { clientX: x, clientY: y } = ev;
    const caret = document.caretPositionFromPoint?.(x, y);
    const range = caret ? null : document.caretRangeFromPoint?.(x, y);
    const node = caret?.offsetNode ?? range?.startContainer;
    if (!node || node.nodeType !== Node.TEXT_NODE || !code.contains(node)) return null;
    const offset = caret?.offset ?? range.startOffset;
    const line = 1 + Math.floor((y - code.getBoundingClientRect().top) / lineHeight);
    for (const match of node.data.matchAll(/[\p{L}_$][\p{L}\p{N}_$]*/gu)) {
      if (match.index > offset) break;
      if (offset <= match.index + match[0].length) return { symbol: match[0], line };
    }
    return null;
  }

  function goToDefinition({ path, line }) {
    return navigate({ path, line });
  }

  async function definition() {
    if (!symbol) return;
    const id = ++requestId;
    const name = symbol.symbol;
    status.textContent = t.searching;
    try {
      const { definitions } = await api("definition", current.path, symbol, pending.signal);
      if (id !== requestId) return;
      if (definitions.length === 1) return goToDefinition(definitions[0]);
      if (!definitions.length) return showToast("info", `${t.none}: ${name}`);
      matches.replaceChildren();
      const heading = document.createElement("strong");
      heading.textContent = `${t.choose} · ${name}`;
      matches.append(heading);
      for (const result of definitions) {
        const item = document.createElement("button");
        item.textContent = `${result.path}:${result.line}  ${result.preview}`;
        item.title = item.textContent;
        item.onclick = () => goToDefinition(result);
        matches.append(item);
      }
      matches.classList.remove("hidden");
      matches.querySelector("button").focus();
    } catch (error) {
      if (id === requestId) showToast("error", t[error.message] || t.missing);
    } finally {
      if (id === requestId) status.textContent = t.hint;
    }
  }

  content.onclick = ev => {
    matches.classList.add("hidden");
    const link = ev.target.closest("a[data-path]");
    if (link) {
      ev.preventDefault();
      const raw = link.dataset.path;
      if (/^https?:\/\//i.test(raw)) {
        try { openWeb(new URL(raw).href); } catch { showToast("error", t.invalid); }
        return;
      }
      const anchor = raw.split("#")[1];
      if (raw.startsWith("#")) return scrollToHeading(anchor);
      const path = localPath(raw);
      if (path) navigate({ path, anchor });
      else showToast("error", t.denied);
      return;
    }
    const code = ev.target.closest(".file-code");
    if (!code) return;
    symbol = clickedSymbol(ev, code);
    status.textContent = symbol ? `${symbol.symbol} · ${t.hint}` : t.hint;
    if (ev.ctrlKey || ev.metaKey) definition();
  };

  function refresh() {
    directory(root, "");
    if (current) navigate(location(), false);
  }

  function toggle() {
    if (!project) return;
    const closing = panel.classList.toggle("hidden");
    toolbar();
    if (closing) {
      cancelRead();
      scheduleTerminalFocus();
    } else {
      panel.focus();
      refresh();
    }
  }

  function sync(next, lang, nextTheme, nextLineHeight) {
    if (lineHeight !== nextLineHeight) setLineHeight(nextLineHeight);
    const labels = messages[lang] || messages.zh;
    const changed = project?.path !== next?.path;
    if (!changed && theme === nextTheme && labels === t && project?.name === next?.name) return;
    const recolor = theme !== nextTheme;
    theme = nextTheme;
    t = labels;
    project = next;
    if (!changed && current?.preview && !panel.classList.contains("hidden")) {
      if (recolor) renderDiagrams();
      for (const button of content.querySelectorAll(".file-diagram")) button.title = t.zoom;
      for (const pre of content.querySelectorAll("[data-diagram-error]")) pre.dataset.diagramError = t.diagramError;
    }
    if (changed) {
      cancelRead();
      history.length = 0;
      current = null;
      root.replaceChildren();
      content.className = "";
      panel.classList.remove("no-tree");
      if (!next) panel.classList.add("hidden");
      else if (!panel.classList.contains("hidden")) directory(root, "");
    }
    toolbar();
  }

  toolbar();
  let compact = false;
  new ResizeObserver(([entry]) => {
    const width = entry.contentRect.width;
    if (!width || compact === (width < 640)) return;
    compact = width < 640;
    if (current) {
      panel.classList.toggle("no-tree", compact);
      tree.setAttribute("aria-pressed", !compact);
    }
  }).observe(panel);
  toggleButton.onclick = el("close").onclick = toggle;
  el("refresh").onclick = refresh;
  el("expand").onclick = () => { panel.classList.toggle("expanded"); toolbar(); };
  tree.onclick = () => { panel.classList.toggle("no-tree"); toolbar(); };
  back.onclick = () => { if (history.length) navigate(history.pop(), false); };
  mode.onclick = () => navigate({ path: current.path, preview: !current.preview }, false);
  sketch.onclick = () => {
    handDrawn = !handDrawn;
    sketch.setAttribute("aria-pressed", handDrawn);
    renderDiagrams();
  };
  panel.onkeydown = ev => {
    if (ev.key === "F12" && symbol) definition();
    else if (ev.altKey && ev.key === "ArrowLeft") back.click();
    else if (ev.key === "Escape") {
      if (matches.classList.contains("hidden")) toggle();
      else { matches.classList.add("hidden"); content.focus(); }
    } else if (ev.target === split && ["ArrowLeft", "ArrowRight"].includes(ev.key)) {
      resize(panel.offsetWidth + (ev.key === "ArrowLeft" ? 24 : -24));
    } else return;
    ev.preventDefault();
  };

  function resize(width) {
    panel.style.width = `${Math.max(340, Math.min(panel.parentElement.clientWidth - 360, width))}px`;
  }
  split.onpointerdown = ev => {
    if (ev.button === 0) split.setPointerCapture(ev.pointerId);
  };
  split.onpointermove = ev => {
    if (split.hasPointerCapture(ev.pointerId)) resize(panel.getBoundingClientRect().right - ev.clientX);
  };
  split.ondblclick = () => panel.style.removeProperty("width");
  return { sync, toggle, ownsFocus };
}
