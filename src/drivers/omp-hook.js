import net from "node:net";
import { existsSync } from "node:fs";

// Loaded by omp for this session only. Never forward tool results or full prompts.
export default function agentMuxHook(pi) {
  const [host, rawPort] = (process.env.AGENT_MUX_IPC_ADDR ?? "").split(":");
  const port = Number(rawPort);
  const token = process.env.AGENT_MUX_TOKEN;
  const session_id = process.env.AGENT_MUX_SESSION_ID;
  if (host !== "127.0.0.1" || !port || !token || !session_id) return;

  const brief = (s) => typeof s === "string" ? s.slice(0, 160).replace(/[\uD800-\uDBFF]$/, "") : undefined;
  let queue = Promise.resolve();
  function emit(ctx, event_hint, payload) {
    if (ctx?.agent?.kind === "sub") return;
    // Sample before queuing: the active session, model and usage can all change.
    const usage = ctx.getContextUsage?.();
    const limit = usage?.contextWindow ?? ctx.model?.contextWindow;
    const used = usage?.tokens;
    const line = JSON.stringify({ token, session_id, driver: "omp", event_hint,
      raw_payload: JSON.stringify({
        ...payload,
        session_id: savedSessionId(ctx),
        context_limit: Number.isSafeInteger(limit) && limit > 0 ? limit : undefined,
        context_used: Number.isSafeInteger(used) && used >= 0 ? used : undefined,
      }) }) + "\n";
    // The listener consumes one line per connection. Serialize sends without
    // making the agent wait for IPC, except to drain the queue on shutdown.
    queue = queue.then(() => new Promise((done) => {
      const sock = net.createConnection({ host, port }, () => sock.end(line));
      sock.setTimeout(250, () => sock.destroy());
      sock.once("error", () => sock.destroy());
      sock.once("close", done);
    }));
  }

  // omp allocates an ID before an empty session is actually resumable.
  function savedSessionId(ctx) {
    const file = ctx.sessionManager?.getSessionFile?.();
    if (file && existsSync(file)) return ctx.sessionManager.getSessionId();
  }
  pi.on("session_start", (_ev, ctx) => emit(ctx, "SessionStart"));
  pi.on("before_agent_start", (ev, ctx) => {
    if (ev.reason === "prompt") emit(ctx, "UserPromptSubmit", { prompt: brief(ev.prompt) });
  });
  pi.on("tool_execution_start", (ev, ctx) => {
    const args = ev.args ?? {};
    const detail = brief(ev.intent || args.i || args.intent || args.path || args.file_path);
    emit(ctx, ev.toolName === "ask" ? "PermissionRequest" : "PreToolUse", { tool: ev.toolName, detail });
  });
  pi.on("tool_execution_end", (ev, ctx) => emit(ctx, "PostToolUse", { tool: ev.toolName, ok: !ev.isError }));
  pi.on("tool_approval_requested", (ev, ctx) => emit(ctx, "PermissionRequest", { prompt: brief(ev.reason || ev.toolName) }));
  pi.on("tool_approval_resolved", (_ev, ctx) => emit(ctx, "Thinking"));
  pi.on("agent_end", (_ev, ctx) => emit(ctx, "Stop"));
  pi.on("session_shutdown", (_ev, ctx) => {
    emit(ctx, "SessionEnd");
    return queue;
  });
}
