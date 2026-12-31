"use strict";

function createContextView({ compact, exact, select }) {
  const el = id => document.getElementById(`ctx-${id}`);
  const picker = el("session"), plot = el("plot"), modal = document.getElementById("modal-metrics");
  const labels = {
    zh: {
      session: "选择会话", empty: "启动一个智能体会话后，在这里查看上下文。", loading: "正在读取会话…",
      waiting: "等待首条模型用量记录。请确认智能体已收到钩子回调。", expand: "展开大屏", restore: "还原",
      window: "窗口占用", last: "最近请求输入", remaining: "可用空间", unknown: "未报告窗口上限",
      peak: "区间峰值", compactions: "压缩记录", requests: "次请求", recorded: "仅计明确记录的事件",
      timeline: "上下文趋势", follow: "跟随最新", back: "回到最新", parts: "上下文构成 · 估算", cache: "输入构成",
      hint: "点击锁定请求，← / → 逐条查看", compressed: "压缩后", input: "请求输入", diff: "较上次", output: "生成输出",
      hit: "缓存命中", cached: "缓存读取", written: "缓存写入", fresh: "未缓存输入", tools: "工具结果", assistant: "助手消息",
      system: "系统提示", injected: "注入上下文", user: "用户输入", other: "未归类", noRows: "已收到窗口数据，等待请求记录。",
      note: "每根柱表示一次请求的输入，包含缓存，不是累计消耗。分类按本地记录估算，无法识别的部分归入未归类。",
      cacheNote: "每根柱表示一次请求的输入，包含缓存，不是累计消耗。此会话未提供内容分类，按缓存用量展示。",
      jump: "最大增长", browse: "查看请求", model: "模型", native: "智能体最近上报", sample: "最近请求输入 / 上限",
    },
    en: {
      session: "Choose session", empty: "Start an agent session to inspect its context.", loading: "Reading session…",
      waiting: "Waiting for the first usage record. Check that the agent is sending hook events.", expand: "Expand", restore: "Restore",
      window: "Window used", last: "Latest input", remaining: "Remaining", unknown: "Window limit unavailable",
      peak: "Range peak", compactions: "Compactions", requests: "requests", recorded: "Explicit events only",
      timeline: "Context trend", follow: "Following latest", back: "Back to latest", parts: "Context · estimated", cache: "Input breakdown",
      hint: "Click to pin · ← / → to inspect", compressed: "After compaction", input: "Request input", diff: "Change", output: "Output",
      hit: "Cache hit", cached: "Cache read", written: "Cache write", fresh: "Uncached", tools: "Tool results", assistant: "Assistant",
      system: "System prompt", injected: "Injected context", user: "User input", other: "Unclassified", noRows: "Window reported. Waiting for requests.",
      note: "Each bar is one request’s input including cache, not cumulative usage. Categories are estimates from local records; missing content is unclassified.",
      cacheNote: "Each bar is one request’s input including cache, not cumulative usage. Only cache data is available for this session.",
      jump: "Largest increase", browse: "Inspect request", model: "Model", native: "Last agent report", sample: "Latest input / limit",
    },
  };
  let t, data, pinned, current, categories;
  const roles = ["system", "injected", "user", "assistant", "tools"];
  const pct = (n, total) => total > 0 ? `${(100 * n / total).toFixed(1)}%` : "—";
  function node(tag, text, cls) {
    const e = document.createElement(tag);
    if (text != null) e.textContent = text;
    if (cls) e.className = cls;
    return e;
  }
  function stat(label, value, sub) {
    const box = node("div");
    box.append(node("span", label), node("strong", value));
    if (sub) box.append(node("small", sub));
    return box;
  }
  function breakdown(p) {
    if (categories[0] === "cached") return [p.cached, p.written, Math.max(0, p.input - p.cached - p.written)];
    const values = roles.map(key => p.parts[key] || 0);
    const total = values.reduce((a, b) => a + b, 0);
    // Estimated visible text can exceed the actual prompt after history trimming.
    // Scale cumulative boundaries to avoid rounding an extra token into each bucket.
    let sum = 0, assigned = 0;
    const counts = values.map(v => {
      sum += v;
      const end = total > p.input ? Math.round(sum * p.input / total) : sum;
      const count = end - assigned;
      assigned = end;
      return count;
    });
    return [...counts, p.input - assigned];
  }
  function segments(values, max, dimension) {
    const fragment = document.createDocumentFragment();
    values.forEach((value, i) => {
      if (!value || !max) return;
      const part = node("i", null, `ctx-${categories[i]}`);
      part.style[dimension] = `${100 * value / max}%`;
      fragment.append(part);
    });
    return fragment;
  }
  function inspect(index) {
    const points = data.points, p = points[index];
    if (!p || index === current) return;
    plot.children[current]?.classList.remove("selected");
    current = index;
    plot.children[index].classList.add("selected");
    plot.setAttribute("aria-valuenow", p.seq);
    plot.setAttribute("aria-valuetext", `#${p.seq} · ${exact(p.input)} tokens · ${t.hit} ${pct(p.cached, p.input)}`);
    el("seq").textContent = `${p.compacted ? `${t.compressed} · ` : ""}#${p.seq}`;
    const values = breakdown(p);
    el("stack").replaceChildren(segments(values, p.input, "width"));
    el("list").replaceChildren(...categories.map((key, i) => {
      const row = node("div");
      row.append(node("i", null, `ctx-${key}`), node("span", t[key]), node("b", exact(values[i])), node("span", pct(values[i], p.input)));
      return row;
    }));
    const delta = index ? p.input - points[index - 1].input : null;
    el("detail").replaceChildren(
      stat(t.input, exact(p.input)), stat(t.diff, delta == null ? "—" : `${delta > 0 ? "+" : ""}${exact(delta)}`),
      stat(t.cached, exact(p.cached)), stat(t.written, exact(p.written)), stat(t.hit, pct(p.cached, p.input)), stat(t.output, exact(p.output))
    );
    el("model").textContent = p.model || "—";
  }
  function pin(index) {
    const last = data.points.length - 1;
    index = Math.min(last, Math.max(0, index));
    pinned = index === last ? null : data.points[index].seq;
    el("latest").textContent = pinned == null ? t.follow : t.back;
    el("latest").disabled = pinned == null;
    inspect(index);
  }
  function draw() {
    const { points, used } = data, last = points.at(-1);
    const limit = data.limit || last?.limit;
    const value = used ?? last?.input;
    const peak = points.reduce((v, p) => Math.max(v, p.input), 0);
    const compactions = points.filter(p => p.compacted);
    const windowStat = stat(used != null ? t.window : t.last, compact(value), limit ? `${pct(value, limit)} · ${exact(limit)} tokens` : t.unknown);
    if (limit) {
      const track = node("div", null, "ctx-meter");
      const fill = node("i");
      fill.style.width = `${Math.min(100, value * 100 / limit)}%`;
      if (value >= limit * 0.8) fill.style.background = value >= limit * 0.95 ? "var(--accent-red)" : "var(--accent-amber)";
      track.append(fill);
      windowStat.append(track);
    }
    el("summary").replaceChildren(windowStat,
      stat(t.remaining, limit ? exact(Math.max(0, limit - value)) : "—", used != null ? t.native : t.sample),
      stat(t.peak, last ? compact(peak) : "—", `${points.length} ${t.requests}`),
      stat(t.compactions, String(compactions.length), t.recorded));
    const content = el("content");
    content.classList.toggle("no-requests", !last);
    if (!last) { el("note").textContent = t.noRows; return; }
    const byRole = points.some(p => roles.some(k => p.parts[k] > 0));
    categories = byRole ? [...roles, "other"] : ["cached", "written", "fresh"];
    el("note").textContent = byRole ? t.note : t.cacheNote;
    el("breakdown").textContent = byRole ? t.parts : t.cache;
    el("heading").textContent = t.timeline;
    const max = Math.max(2, Math.ceil(peak / 2) * 2);
    el("max").textContent = compact(max);
    el("mid").textContent = compact(max / 2);
    plot.setAttribute("aria-label", t.browse);
    plot.setAttribute("aria-valuemin", points[0].seq);
    plot.setAttribute("aria-valuemax", last.seq);
    let jump = 0, jumpAt = 0;
    plot.replaceChildren(...points.map((p, i) => {
      const bar = node("div", null, `ctx-bar${p.compacted ? " compressed" : ""}`);
      bar.dataset.index = i;
      bar.title = `#${p.seq} · ${p.model} · ${exact(p.input)} tokens${p.compacted ? ` · ${t.compressed}` : ""}`;
      bar.append(segments(breakdown(p), max, "height"));
      const diff = i ? p.input - points[i - 1].input : 0;
      if (diff > jump) { jump = diff; jumpAt = i; }
      return bar;
    }));
    const ticks = Math.min(5, points.length);
    el("ticks").replaceChildren(...Array.from({length: ticks}, (_, i) => node("span", `#${points[Math.round(i * (points.length - 1) / Math.max(1, ticks - 1))].seq}`)));
    const hints = el("hint");
    hints.replaceChildren(node("span", t.hint));
    function marker(label, index) {
      const btn = node("button", label);
      btn.type = "button";
      btn.onclick = () => pin(index);
      hints.append(btn);
    }
    if (jump) marker(`${t.jump} +${compact(jump)} · #${points[jumpAt].seq}`, jumpAt);
    for (const p of compactions) marker(`${t.compressed} #${p.seq}`, points.indexOf(p));
    current = null;
    const selected = points.findIndex(p => p.seq === pinned);
    pin(selected < 0 ? points.length - 1 : selected);
  }
  plot.addEventListener("pointermove", ev => {
    if (pinned == null && ev.target.dataset.index != null) inspect(Number(ev.target.dataset.index));
  });
  plot.addEventListener("pointerleave", () => { if (pinned == null && data) inspect(data.points.length - 1); });
  plot.addEventListener("click", ev => { if (ev.target.dataset.index != null) pin(Number(ev.target.dataset.index)); });
  plot.addEventListener("keydown", ev => {
    const index = { ArrowLeft: current - 1, ArrowRight: current + 1, Home: 0, End: data.points.length - 1 }[ev.key];
    if (index != null) { ev.preventDefault(); pin(index); }
  });
  el("latest").onclick = () => pin(data.points.length - 1);
  picker.onchange = () => select(Number(picker.value));
  el("expand").onclick = () => {
    el("expand").textContent = modal.classList.toggle("context-expanded") ? t.restore : t.expand;
  };
  function render(lang, sessions, num, series) {
    const next = labels[lang] || labels.zh;
    const changedLanguage = t !== next;
    t = next;
    el("expand").textContent = modal.classList.contains("context-expanded") ? t.restore : t.expand;
    picker.setAttribute("aria-label", t.session);
    picker.disabled = !sessions.length;
    const names = sessions.map(s => `${s.project_name} · ${s.conversation_title || s.label}  /  ${s.driver} #${s.num}`);
    if (picker.length !== sessions.length || sessions.some((s,i) => picker.options[i].value !== String(s.num) || picker.options[i].textContent !== names[i])) {
      picker.replaceChildren(...sessions.map((s,i) => new Option(names[i], s.num)));
    }
    picker.value = String(num);
    if (series && series.num !== num && data?.num === num) return;
    if (series?.num !== num) series = null;
    if (!series || data?.num !== num || data?.id !== series.id) pinned = null;
    const empty = !series || (!series.points.length && series.used == null);
    el("empty").classList.toggle("hidden", !empty);
    el("content").classList.toggle("hidden", empty);
    if (empty) {
      el("model").textContent = "";
      el("empty").textContent = !sessions.length ? t.empty : series ? t.waiting : t.loading;
      data = null;
      return;
    }
    if (!changedLanguage && data && data.num === series.num && data.id === series.id &&
        data.used === series.used && data.limit === series.limit && data.points.length === series.points.length &&
        data.points.every((p, i) => {
          const q = series.points[i];
          return p.seq === q.seq && p.input === q.input && p.output === q.output && p.limit === q.limit &&
            p.cached === q.cached && p.written === q.written && p.compacted === q.compacted && p.model === q.model &&
            roles.every(k => p.parts[k] === q.parts[k]);
        })) return;
    data = series;
    draw();
  }
  return { render };
}
