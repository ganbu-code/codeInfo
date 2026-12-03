/**
 * DSH -> codeInfo hook bridge.
 *
 * This is a Cordis plugin for DSH. It observes DSH's tool and session hooks,
 * normalizes them, and POSTs a small JSON record to the local codeInfo server.
 * It never sends file contents or complete tool output.
 */

export const name = "dsh-codeinfo-hooks";

export function apply(ctx, config = {}) {
  const endpoint = String(config.endpoint || "http://127.0.0.1:4317/api/dsh/events");
  const token = config.token ? String(config.token) : "";
  const repositoryId = Number.isFinite(Number(config.repositoryId))
    ? Number(config.repositoryId)
    : undefined;
  const queue = [];
  const turns = new Map();
  let timer = null;
  let flushing = false;
  let warned = false;

  const text = (value, max = 240) => String(value ?? "").replace(/\s+/g, " ").trim().slice(0, max);
  const pathText = (value, max = 500) => String(value ?? "").trim().slice(0, max);
  const longText = (value) => String(value ?? "").replace(/\r\n/g, "\n").slice(0, 20_000);
  const sessionOf = (exec) => exec?.agent?.session;
  const cwdOf = (session) => session?.header?.cwd || session?.cwd || "";
  const sessionId = (session) => String(session?.id || "");
  const turnOf = (session) => turns.get(sessionId(session)) || 0;

  function enqueue(event) {
    if (!event || !event.type) return;
    if (repositoryId !== undefined) event.repository_id = repositoryId;
    queue.push(event);
    if (queue.length > 200) queue.shift();
    if (timer || flushing) return;
    timer = setTimeout(() => {
      timer = null;
      void flush();
    }, 120);
  }

  async function flush() {
    if (flushing) return;
    flushing = true;
    try {
      while (queue.length) {
        const batch = queue.splice(0, 20);
        for (const event of batch) {
          try {
            const response = await fetch(endpoint, {
              method: "POST",
              headers: {
                "content-type": "application/json",
                ...(token ? { authorization: `Bearer ${token}` } : {}),
              },
              body: JSON.stringify(event),
              signal: AbortSignal.timeout(2500),
            });
            if (!response.ok && !warned) {
              warned = true;
              ctx.logger?.warn?.(`codeinfo hooks: HTTP ${response.status} from ${endpoint}`);
            }
          } catch (error) {
            if (!warned) {
              warned = true;
              ctx.logger?.warn?.(`codeinfo hooks: cannot reach ${endpoint}: ${error?.message || error}`);
            }
          }
        }
      }
    } finally {
      flushing = false;
      if (queue.length && !timer) {
        timer = setTimeout(() => {
          timer = null;
          void flush();
        }, 500);
      }
    }
  }

  function pathOf(args) {
    if (!args || typeof args !== "object") return "";
    const direct = args.path || args.file_path || args.filePath || args.target_file || args.notebook_path;
    if (typeof direct === "string") return pathText(direct);
    if (Array.isArray(args.paths) && typeof args.paths[0] === "string") return pathText(args.paths[0]);
    if (typeof args.patch === "string") {
      const match = args.patch.match(/^\*\*\* (?:Update|Add|Delete) File: (.+)$/m);
      if (match) return pathText(match[1]);
    }
    return "";
  }

  function summaryOf(tool, args, path) {
    const name = text(tool, 80);
    if (tool === "bash" || tool === "pwsh" || tool === "terminal") {
      return text(args?.command, 240);
    }
    if (tool === "grep" || tool === "web_search") {
      return text(args?.pattern || args?.query, 240);
    }
    if (tool === "subagent" || tool === "workflow") {
      return text(args?.description || args?.prompt, 240);
    }
    return path ? `${name} ${path}` : name;
  }

  function emitToolStart(exec) {
    const session = sessionOf(exec);
    if (!session) return;
    const args = exec.arguments || {};
    const path = pathOf(args);
    enqueue({
      type: "tool_start",
      session_id: sessionId(session),
      cwd: cwdOf(session),
      turn: turnOf(session),
      tool: text(exec.name, 80),
      path,
      summary: summaryOf(exec.name, args, path),
    });
  }

  function emitToolEnd(exec, result) {
    const session = sessionOf(exec);
    if (!session) return;
    const args = exec.arguments || {};
    const path = pathOf(args);
    const failed = Boolean(result?.isError);
    enqueue({
      type: "tool_end",
      session_id: sessionId(session),
      cwd: cwdOf(session),
      turn: turnOf(session),
      tool: text(exec.name, 80),
      path,
      summary: failed ? "失败" : "完成",
    });
  }

  ctx.on("tools/pre-execute", (exec, next) => {
    emitToolStart(exec);
    return next();
  });
  ctx.on("tools/result", (exec, result) => {
    emitToolEnd(exec, result);
  });

  ctx.on("session/event", (session, event) => {
    if (!event || !session) return;
    if (event.type === "turn/start") {
      const turn = Number(event.data?.turn || 0);
      turns.set(sessionId(session), turn);
      enqueue({
        type: "turn_start",
        session_id: sessionId(session),
        cwd: cwdOf(session),
        turn,
        summary: `第 ${turn} 轮开始`,
      });
      return;
    }
    if (event.type === "user/message") {
      const sourceKind = String(event.data?.source?.kind || "");
      if (sourceKind === "agent-instructions" || sourceKind === "system-reminder") return;
      const content = Array.isArray(event.data?.message?.content)
        ? event.data.message.content
        : [];
      const prompt = longText(content
        .map((block) => typeof block === "string" ? block : block?.text || "")
        .filter(Boolean)
        .join("\n"));
      if (!prompt.trim()) return;
      enqueue({
        type: "prompt",
        session_id: sessionId(session),
        cwd: cwdOf(session),
        turn: Number(event.data?.turn || turnOf(session)),
        text: prompt,
        summary: text(prompt, 240),
      });
      return;
    }
    if (event.type === "assistant/message") {
      const content = Array.isArray(event.data?.message?.content)
        ? event.data.message.content
        : [];
      const turn = Number(event.data?.turn || turnOf(session));
      const step = Number(event.data?.step || 0);
      for (const block of content) {
        if (block?.type !== "reasoning") continue;
        const text = longText(block.text);
        if (!text.trim()) continue;
        enqueue({
          type: "reasoning",
          session_id: sessionId(session),
          cwd: cwdOf(session),
          turn,
          step,
          text,
          summary: `思考 · 步骤 ${step || "?"}`,
        });
      }
      return;
    }
    if (event.type === "workspace/changes") {
      const summary = ctx.workspaceChanges?.summary?.(session.id, event.seq);
      if (!summary) return;
      const files = Array.isArray(summary.files)
        ? summary.files.map((file) => ({
            path: pathText(file.display || file.path),
            added: Number(file.added || 0),
            deleted: Number(file.deleted || 0),
          })).filter((file) => file.path)
        : [];
      if (!files.length) return;
      enqueue({
        type: "workspace_changes",
        session_id: sessionId(session),
        cwd: cwdOf(session),
        turn: Number(summary.turn || turnOf(session)),
        summary: `${files.length} 个文件 · +${summary.added || 0}/-${summary.deleted || 0}`,
        files,
      });
      return;
    }
    if (event.type === "turn/end") {
      const turn = Number(event.data?.turn || turnOf(session));
      enqueue({
        type: "turn_end",
        session_id: sessionId(session),
        cwd: cwdOf(session),
        turn,
        summary: `第 ${turn} 轮结束`,
      });
      turns.delete(sessionId(session));
    }
  });

  ctx.on("session/disposed", (session) => {
    turns.delete(sessionId(session));
  });
}
