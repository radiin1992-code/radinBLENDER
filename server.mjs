import express from "express";
import { createServer } from "node:http";
import { randomBytes, randomUUID } from "node:crypto";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { WebSocketServer, WebSocket } from "ws";
import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { StreamableHTTPServerTransport } from "@modelcontextprotocol/sdk/server/streamableHttp.js";
import { z } from "zod";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const app = express();
const httpServer = createServer(app);
const wss = new WebSocketServer({ noServer: true });
const sessions = new Map();
const PORT = Number(process.env.PORT || 3000);
app.set("trust proxy", 1);
app.use(express.json({ limit: "1mb", inflate: false }));

function makeToken() { return randomBytes(32).toString("base64url"); }
function createSession() {
  const token = makeToken();
  const session = { token, socket: null, pending: new Map(), createdAt: Date.now() };
  sessions.set(token, session);
  return session;
}
function publicSession(req, session) {
  const protocol = req.get("x-forwarded-proto")?.split(",")[0] || req.protocol;
  const host = req.get("host");
  return { token: session.token, mcpUrl: `${protocol}://${host}/mcp/${session.token}`, websocketUrl: `${protocol === "https" ? "wss" : "ws"}://${host}/ws/${session.token}` };
}
function sendToEditor(session, action, args = {}) {
  if (!session.socket || session.socket.readyState !== WebSocket.OPEN) {
    throw new Error("radinBLENDER editor is not connected. Open the studio page and keep it active.");
  }
  return new Promise((resolve, reject) => {
    const id = randomUUID();
    const timer = setTimeout(() => {
      session.pending.delete(id);
      reject(new Error("The editor did not respond within 15 seconds."));
    }, 15000);
    session.pending.set(id, { resolve, reject, timer });
    session.socket.send(JSON.stringify({ type: "command", id, action, args }));
  });
}
function registerTools(server, session) {
  const run = async (action, args) => {
    try {
      const result = await sendToEditor(session, action, args);
      return { content: [{ type: "text", text: JSON.stringify(result) }] };
    } catch (error) {
      return { isError: true, content: [{ type: "text", text: error.message }] };
    }
  };
  server.registerTool("create_object", {
    description: "Create a real Three.js mesh in the open radinBLENDER scene.",
    inputSchema: z.object({
      type: z.enum(["cube", "sphere", "cylinder", "cone", "torus", "plane"]),
      name: z.string().min(1).max(64).optional(),
      position: z.array(z.number()).length(3).optional()
    })
  }, ({ type, name, position }) => run("create_object", { type, name, position }));
  server.registerTool("transform_object", {
    description: "Set an object's position, rotation in degrees, and/or scale. Identify it by name.",
    inputSchema: z.object({
      name: z.string().min(1).max(64),
      position: z.array(z.number()).length(3).optional(),
      rotation: z.array(z.number()).length(3).optional(),
      scale: z.array(z.number()).length(3).optional()
    })
  }, args => run("transform_object", args));
  server.registerTool("set_material", {
    description: "Change a mesh material color and optional roughness/metalness.",
    inputSchema: z.object({
      name: z.string().min(1).max(64),
      color: z.string().regex(/^#?[0-9a-fA-F]{6}$/),
      roughness: z.number().min(0).max(1).optional(),
      metalness: z.number().min(0).max(1).optional()
    })
  }, args => run("set_material", args));
  server.registerTool("delete_object", {
    description: "Delete an object from the active Three.js scene by name.",
    inputSchema: z.object({ name: z.string().min(1).max(64) })
  }, args => run("delete_object", args));
  server.registerTool("get_scene", {
    description: "Return the current scene hierarchy and object transforms.",
    inputSchema: z.object({})
  }, () => run("get_scene"));
  server.registerTool("clear_scene", {
    description: "Remove all editable meshes from the current scene.",
    inputSchema: z.object({})
  }, () => run("clear_scene"));
}

app.get("/api/health", (_req, res) => res.json({ ok: true, service: "radinBLENDER", mcp: "streamable-http", sessions: sessions.size }));
app.post("/api/session", (_req, res) => {
  if (sessions.size >= 1000) return res.status(503).json({ error: "Session capacity reached. Try again later." });
  const session = createSession();
  res.status(201).json(publicSession(_req, session));
});
app.get("/api/session/:token", (req, res) => {
  const session = sessions.get(req.params.token);
  if (!session) return res.status(404).json({ error: "This MCP link is no longer active." });
  res.json({ active: true, editorConnected: Boolean(session.socket && session.socket.readyState === WebSocket.OPEN), ...publicSession(req, session) });
});
app.post("/api/session/:token/rotate", (req, res) => {
  const old = sessions.get(req.params.token);
  if (!old) return res.status(404).json({ error: "Session not found." });
  closeSession(old);
  const next = createSession();
  res.status(201).json(publicSession(req, next));
});
app.delete("/api/session/:token", (req, res) => {
  const session = sessions.get(req.params.token);
  if (!session) return res.status(404).json({ error: "Session not found." });
  closeSession(session);
  res.json({ ok: true });
});
function closeSession(session) {
  for (const item of session.pending.values()) { clearTimeout(item.timer); item.reject(new Error("MCP link was revoked.")); }
  session.pending.clear();
  if (session.socket) session.socket.close(1000, "MCP link revoked");
  sessions.delete(session.token);
}

app.post("/mcp/:token", async (req, res) => {
  const session = sessions.get(req.params.token);
  if (!session) return res.status(401).json({ error: "Invalid or revoked radinBLENDER MCP link." });
  const mcp = new McpServer({ name: "radinBLENDER", version: "0.1.0" });
  registerTools(mcp, session);
  const transport = new StreamableHTTPServerTransport({ sessionIdGenerator: undefined });
  try {
    await mcp.connect(transport);
    await transport.handleRequest(req, res, req.body);
    res.on("close", () => { void transport.close(); void mcp.close(); });
  } catch (error) {
    console.error("MCP request failed:", error);
    if (!res.headersSent) res.status(500).json({ jsonrpc: "2.0", error: { code: -32603, message: "Internal server error" }, id: null });
    void transport.close();
    void mcp.close();
  }
});
app.all("/mcp/:token", (_req, res) => res.status(405).json({ error: "Use POST for Streamable HTTP MCP requests." }));

httpServer.on("upgrade", (req, socket, head) => {
  const match = req.url?.match(/^\/ws\/([A-Za-z0-9_-]{40,})$/);
  const session = match ? sessions.get(match[1]) : null;
  if (!session) { socket.write("HTTP/1.1 401 Unauthorized\r\n\r\n"); socket.destroy(); return; }
  wss.handleUpgrade(req, socket, head, ws => {
    if (session.socket && session.socket.readyState === WebSocket.OPEN) session.socket.close(1000, "Editor reconnected");
    session.socket = ws;
    ws.on("message", raw => {
      let message;
      try { message = JSON.parse(raw.toString()); } catch { return; }
      if (message.type === "result" && typeof message.id === "string") {
        const pending = session.pending.get(message.id);
        if (!pending) return;
        clearTimeout(pending.timer);
        session.pending.delete(message.id);
        if (message.error) pending.reject(new Error(String(message.error)));
        else pending.resolve(message.result ?? { ok: true });
      }
    });
    ws.on("close", () => { if (session.socket === ws) session.socket = null; });
    ws.send(JSON.stringify({ type: "connected", service: "radinBLENDER" }));
  });
});

app.use(express.static(path.join(__dirname, "web"), { extensions: ["html"] }));
app.get("*", (_req, res) => res.sendFile(path.join(__dirname, "web", "index.html")));
httpServer.listen(PORT, "0.0.0.0", () => console.log(`radinBLENDER web + MCP listening on ${PORT}`));
