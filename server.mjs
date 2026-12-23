import express from "express";
import { createServer } from "node:http";
import { randomBytes, randomUUID } from "node:crypto";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { WebSocketServer, WebSocket } from "ws";
import { createMcpHandler, McpServer } from "@modelcontextprotocol/server";
import { toNodeHandler } from "@modelcontextprotocol/node";
import { z } from "zod/v4";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const app = express();
const httpServer = createServer(app);
const wss = new WebSocketServer({ noServer: true, maxPayload: 1024 * 1024 });
const sessions = new Map();
const PORT = Number(process.env.PORT || 3000);
const PUBLIC_BASE_URL = process.env.PUBLIC_BASE_URL?.replace(/\/$/, "");
const allowedHosts = new Set((process.env.ALLOWED_HOSTS || "").split(",").map(v => v.trim().toLowerCase()).filter(Boolean));
const allowedOrigins = new Set((process.env.ALLOWED_ORIGINS || "").split(",").map(v => v.trim()).filter(Boolean));

app.set("trust proxy", 1);
app.use(express.json({ limit: "1mb", inflate: false }));
// Allow the Android wrapper (including file:// pages) to reach this tokenized API.
app.use("/api", (req, res, next) => {
  res.setHeader("Access-Control-Allow-Origin", "*");
  res.setHeader("Access-Control-Allow-Methods", "GET, POST, DELETE, OPTIONS");
  res.setHeader("Access-Control-Allow-Headers", "Content-Type, Accept, Authorization, apikey, x-client-info, x-supabase-api-version");
  if (req.method === "OPTIONS") return res.sendStatus(204);
  next();
});
// Fixed-destination Supabase proxy for Android WebViews whose opaque file:// origin
// cannot reliably call Supabase directly. Only the configured project and two
// required API surfaces are reachable; this is not an open proxy.
const SUPABASE_PROJECT_URL = "https://xlocmuihjrkwlyzflagh.supabase.co";
async function proxySupabase(req, res, upstreamPath) {
  try {
    const incoming = new URL(req.originalUrl, "http://localhost");
    const target = new URL(upstreamPath + incoming.search, SUPABASE_PROJECT_URL);
    const headers = {};
    for (const name of ["apikey", "authorization", "content-type", "accept", "x-client-info", "x-supabase-api-version"]) {
      const value = req.get(name);
      if (value) headers[name] = value;
    }
    const init = { method: req.method, headers };
    if (req.method !== "GET" && req.method !== "HEAD") {
      if (req.body !== undefined) init.body = JSON.stringify(req.body);
    }
    const upstream = await fetch(target, init);
    res.status(upstream.status);
    const contentType = upstream.headers.get("content-type");
    if (contentType) res.setHeader("Content-Type", contentType);
    const cacheControl = upstream.headers.get("cache-control");
    if (cacheControl) res.setHeader("Cache-Control", cacheControl);
    res.send(Buffer.from(await upstream.arrayBuffer()));
  } catch (error) {
    res.status(502).json({ error: "Cloud gateway failed: " + error.message });
  }
}
app.all("/api/cloud/auth/v1/*", (req, res) => {
  const suffix = String(req.params[0] || "").split("/").filter(Boolean).map(encodeURIComponent).join("/");
  if (!suffix) return res.status(404).json({ error: "Auth route not found." });
  return proxySupabase(req, res, "/auth/v1/" + suffix);
});
app.all("/api/cloud/functions/v1/radinblender-cloud", (req, res) =>
  proxySupabase(req, res, "/functions/v1/radinblender-cloud")
);

app.use("/mcp", (req, res, next) => {
  res.setHeader("Access-Control-Allow-Origin", "*");
  res.setHeader("Access-Control-Allow-Methods", "POST, OPTIONS");
  res.setHeader("Access-Control-Allow-Headers", "Content-Type, Accept, MCP-Protocol-Version, MCP-Session-Id, Last-Event-ID");
  if (req.method === "OPTIONS") return res.sendStatus(204);
  next();
});

function makeToken() { return randomBytes(32).toString("base64url"); }
function requestBase(req) {
  if (PUBLIC_BASE_URL) return PUBLIC_BASE_URL;
  const protocol = req.get("x-forwarded-proto")?.split(",")[0] || req.protocol;
  return protocol + "://" + req.get("host");
}
function checkMcpRequest(req, res) {
  const host = String(req.get("host") || "").toLowerCase();
  if (!host || (allowedHosts.size && !allowedHosts.has(host))) {
    res.status(403).json({ error: "This host is not allowed." });
    return false;
  }
  // The unguessable session token is the credential; remote MCP clients can be cross-origin.
  return true;
}
function publicSession(req, session) {
  const base = requestBase(req);
  return {
    token: session.token,
    mcpUrl: base + "/mcp/" + session.token,
    websocketUrl: base.replace(/^http/, "ws") + "/ws/" + session.token
  };
}
function sendToEditor(session, action, args = {}) {
  if (!session.socket || session.socket.readyState !== WebSocket.OPEN) {
    throw new Error("radinBLENDER editor is not connected. Keep the studio page open.");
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
  const vector = z.array(z.number().finite()).length(3);
  const part = z.object({
    kind: z.enum(["cube","sphere","cylinder","cone","plane","torus","lowsphere","prism","frustum","pyramid","hemisphere","capsule","wedge","gable"]),
    label: z.string().min(1).max(64).optional(),
    position: vector.optional(),
    rotation_deg: vector.optional(),
    scale: vector.optional(),
    color: z.string().regex(/^#?[0-9a-fA-F]{6}$/).optional(),
    metalness: z.number().min(0).max(1).optional(),
    roughness: z.number().min(0).max(1).optional()
  });
  const run = async (action, args) => {
    try {
      const result = await sendToEditor(session, action, args);
      return { content: [{ type: "text", text: typeof result === "string" ? result : JSON.stringify(result) }] };
    } catch (error) {
      return { isError: true, content: [{ type: "text", text: error.message }] };
    }
  };
  const addOne = z.object({
    type: part.shape.kind,
    name: z.string().min(1).max(64).optional(),
    position: vector.optional()
  });
  server.registerTool("create_object", {
    description: "Create one real Three.js object in the live radinBLENDER scene.",
    inputSchema: addOne
  }, args => run("create_object", args));
  server.registerTool("add_part", {
    description: "Add one named 3D part. Supports primitives and custom low-poly primitive forms.",
    inputSchema: part
  }, args => run("add_part", args));
  server.registerTool("add_objects", {
    description: "Add up to 150 parts in one batch. Use for building complete models efficiently.",
    inputSchema: z.object({ objects: z.array(part).min(1).max(150) })
  }, args => run("add_objects", args));
  server.registerTool("update_part", {
    description: "Update a part's name, shape, transform, color, roughness or metalness.",
    inputSchema: z.object({
      name: z.string().min(1).max(64),
      label: z.string().min(1).max(64).optional(),
      kind: part.shape.kind.optional(),
      position: vector.optional(),
      rotation_deg: vector.optional(),
      scale: vector.optional(),
      color: part.shape.color,
      metalness: part.shape.metalness,
      roughness: part.shape.roughness
    })
  }, args => run("update_part", args));
  server.registerTool("transform_object", {
    description: "Set an object's position, rotation in degrees, and/or scale by name.",
    inputSchema: z.object({
      name: z.string().min(1).max(64),
      position: vector.optional(),
      rotation: vector.optional(),
      scale: vector.optional()
    })
  }, args => run("transform_object", args));
  server.registerTool("set_material", {
    description: "Edit a live mesh material: base color, roughness, metalness, emissive glow, or procedural surface texture (scales, fur, wood, stone, metal, membrane, skin).",
    inputSchema: z.object({
      name: z.string().min(1).max(64),
      color: z.string().regex(/^#?[0-9a-fA-F]{6}$/).optional(),
      roughness: z.number().min(0).max(1).optional(),
      metalness: z.number().min(0).max(1).optional(),
      texture: z.enum(["none","scales","fur","wood","stone","metal","membrane","skin"]).optional(),
      textureScale: z.number().min(0.1).max(16).optional(),
      bumpScale: z.number().min(0).max(8).optional(),
      emissive: z.string().regex(/^#?[0-9a-fA-F]{6}$/).optional(),
      emissiveIntensity: z.number().min(0).max(10).optional()
    }).refine(value => ["color","roughness","metalness","texture","textureScale","bumpScale","emissive","emissiveIntensity"].some(key => value[key] !== undefined), "Provide at least one material property to change.")
  }, args => run("set_material", args));
  server.registerTool("delete_part", {
    description: "Delete one named part from the live scene.",
    inputSchema: z.object({ name: z.string().min(1).max(64) })
  }, args => run("delete_part", args));
  server.registerTool("delete_object", {
    description: "Delete one named object from the live scene.",
    inputSchema: z.object({ name: z.string().min(1).max(64) })
  }, args => run("delete_object", args));
  server.registerTool("clear", {
    description: "Clear all editable parts, animations and visual effects from the scene.",
    inputSchema: z.object({})
  }, () => run("clear", {}));
  server.registerTool("clear_scene", {
    description: "Clear all editable parts from the scene.",
    inputSchema: z.object({})
  }, () => run("clear_scene", {}));
  server.registerTool("set_scene", {
    description: "Replace the live scene with a validated list of up to 200 parts.",
    inputSchema: z.object({ objects: z.array(part).max(200) })
  }, args => run("set_scene", args));
  server.registerTool("add_limb", {
    description: "Create a connected limb between two 3D points.",
    inputSchema: z.object({
      from: vector, to: vector, radius: z.number().positive().max(20),
      shape: z.enum(["capsule","cylinder","cone","frustum"]).optional(),
      color: part.shape.color, label: z.string().min(1).max(64).optional()
    })
  }, args => run("add_limb", args));
  server.registerTool("make_mesh", {
    description: "Create real custom geometry: rounded box, ellipsoid, cylinder, capsule, torus, lathe, extruded outline, tube path, or indexed mesh.",
    inputSchema: z.object({
      type: z.enum(["box","ellipsoid","cylinder","capsule","torus","lathe","extrude","tube","raw"]),
      size: vector.optional(),
      bevel: z.number().min(0).max(100).optional(),
      profile: z.array(z.array(z.number().finite()).length(2)).min(2).max(200).optional(),
      outline: z.array(z.array(z.number().finite()).length(2)).min(3).max(200).optional(),
      path: z.array(vector).min(2).max(500).optional(),
      radius: z.number().positive().max(100).optional(),
      radiusTop: z.number().min(0).max(100).optional(),
      height: z.number().positive().max(1000).optional(),
      thickness: z.number().positive().max(100).optional(),
      depth: z.number().positive().max(1000).optional(),
      sides: z.number().int().min(3).max(96).optional(),
      widthSegments: z.number().int().min(8).max(96).optional(),
      heightSegments: z.number().int().min(8).max(64).optional(),
      vertices: z.array(vector).min(3).max(4000).optional(),
      faces: z.array(z.array(z.number().int().nonnegative()).min(3).max(20)).min(1).max(8000).optional(),
      position: vector.optional(),
      color: part.shape.color,
      label: z.string().min(1).max(64).optional()
    })
  }, args => run("make_mesh", args));
  server.registerTool("edit_mesh", {
    description: "Edit actual mesh geometry: triangular face extrusion, inset, subdivision, edge bevel, or vertex movement.",
    inputSchema: z.object({name:z.string().min(1).max(64),operation:z.enum(["extrude_face","inset_face","subdivide_face","bevel_edge","move_vertex"]),face_index:z.number().int().min(0),vertex_index:z.number().int().min(0).optional(),edge_indices:z.array(z.number().int().min(0)).length(2).optional(),axis:z.enum(["x","y","z"]).optional(),distance:z.number().finite().min(-20).max(20).optional(),amount:z.number().positive().max(.8).optional()})
  }, args => run("edit_mesh", args));
  server.registerTool("create_fur", {
    description: "Generate fine tapered hair or fur strands over a target mesh. Creates a real mesh that saves and exports with the project. Up to 500 strands per call; use multiple calls for layered grooming.",
    inputSchema: z.object({
      target: z.string().min(1).max(64),
      strands: z.number().int().min(1).max(500).optional(),
      length: z.number().positive().max(2).optional(),
      radius: z.number().positive().max(0.08).optional(),
      color: part.shape.color.optional(),
      seed: z.number().int().optional()
    })
  }, args => run("create_fur", args));
  server.registerTool("mirror_parts", {
    description: "Duplicate named parts across the X=0 plane.",
    inputSchema: z.object({ names: z.array(z.string().min(1).max(64)).min(1).max(150) })
  }, args => run("mirror_parts", args));
  server.registerTool("ring_array", {
    description: "Place up to 128 copies of a primitive around a circular ring.",
    inputSchema: z.object({
      kind: part.shape.kind, count: z.number().int().min(2).max(128),
      radius: z.number().positive().max(500), center: vector, scale: vector,
      color: part.shape.color, label: z.string().min(1).max(64).optional()
    })
  }, args => run("ring_array", args));
  server.registerTool("set_animation", {
    description: "Create a looping or one-shot animation from named part keyframes.",
    inputSchema: z.object({
      duration: z.number().positive().max(600),
      loop: z.boolean().optional(),
      keyframes: z.array(z.object({
        name: z.string().min(1).max(64), time: z.number().min(0),
        position: vector.optional(), rotation_deg: vector.optional(), scale: vector.optional()
      })).min(1).max(500)
    })
  }, args => run("set_animation", args));
  server.registerTool("add_vfx", {
    description: "Attach a realtime particle effect to a named part.",
    inputSchema: z.object({
      preset: z.enum(["fire","smoke","sparks","magic","heal","impact","explosion"]),
      attach_to: z.string().min(1).max(64),
      offset: vector.optional(), color: part.shape.color, color2: part.shape.color
    })
  }, args => run("add_vfx", args));
  server.registerTool("clear_vfx", {
    description: "Remove all particle effects from the scene.",
    inputSchema: z.object({})
  }, () => run("clear_vfx", {}));
  server.registerTool("set_cutscene", {
    description: "Set and play a camera cutscene with 1 to 8 camera shots.",
    inputSchema: z.object({
      shots: z.array(z.object({
        label: z.string().max(64).optional(), position: vector, target: vector,
        end_position: vector.optional(), end_target: vector.optional(),
        fov: z.number().min(10).max(120).optional(), duration: z.number().positive().max(120)
      })).max(8)
    })
  }, args => run("set_cutscene", args));

  server.registerTool("create_model_preset", {
    description: "Create a detailed procedural rigged model preset in the live scene: dragon, warrior, wolf or robot. Returns generated part names.",
    inputSchema: z.object({ preset: z.enum(["dragon","warrior","wolf","robot"]), name: z.string().min(1).max(48).optional() })
  }, args => run("create_model_preset", args));
  server.registerTool("play_animation_preset", {
    description: "Play a procedural animation on the current model: idle, walk, run, fly, attack, roar or spin.",
    inputSchema: z.object({ preset: z.enum(["idle","walk","run","fly","attack","roar","spin"]), speed: z.number().min(.25).max(2.5).optional() })
  }, args => run("play_animation_preset", args));
  server.registerTool("stop_animation", {
    description: "Stop the current animation and restore rig parts to their saved base transforms.",
    inputSchema: z.object({})
  }, () => run("stop_animation", {}));
  server.registerTool("get_scene", {
    description: "Read the live scene, including parts, transforms, animation and effects.",
    inputSchema: z.object({})
  }, () => run("get_scene", {}));
  server.registerTool("check_model", {
    description: "Check the live model for duplicate names, invalid transforms and below-ground parts.",
    inputSchema: z.object({})
  }, args => run("check_model", args));
  server.registerTool("get_export", {
    description: "Read-only export of the current scene as OBJ, Roblox Studio XML (RBXMX), or Luau.",
    inputSchema: z.object({ format: z.enum(["obj","rbxmx","lua"]) })
  }, args => run("get_export", args));
}
function createSession(requestedToken) {
  const token = requestedToken || makeToken();
  if (!/^[A-Za-z0-9_-]{40,64}$/.test(token)) throw new Error("Invalid persistent MCP token.");
  const existing = sessions.get(token);
  if (existing) return existing;
  const session = { token, socket: null, pending: new Map(), clients: new Map(), createdAt: Date.now(), mcpHandler: null, nodeHandler: null };
  session.mcpHandler = createMcpHandler(() => {
    const server = new McpServer({ name: "radinBLENDER", version: "0.3.0" });
    registerTools(server, session);
    return server;
  }, { legacy: "stateless", responseMode: "auto", maxRequestBodySize: 1024 * 1024 });
  session.nodeHandler = toNodeHandler(session.mcpHandler);
  sessions.set(token, session);
  return session;
}
function closeSession(session) {
  for (const item of session.pending.values()) {
    clearTimeout(item.timer);
    item.reject(new Error("MCP link was revoked."));
  }
  session.pending.clear();
  if (session.socket) session.socket.close(1000, "MCP link revoked");
  void session.mcpHandler?.close();
  sessions.delete(session.token);
}

app.get("/api/health", (_req, res) => res.json({
  ok: true, service: "radinBLENDER", mcp: "0.3.0 · Streamable HTTP · 2025/2026-compatible",
  sessions: sessions.size
}));
app.post("/api/session", (req, res) => {
  if (sessions.size >= 1000 && !sessions.has(req.body?.token)) return res.status(503).json({ error: "Session capacity reached. Try again later." });
  try {
    const requested = typeof req.body?.token === "string" ? req.body.token : undefined;
    const existed = requested && sessions.has(requested);
    const session = createSession(requested);
    res.status(existed ? 200 : 201).json({ ...publicSession(req, session), clients: [...session.clients.values()] });
  } catch (error) { res.status(400).json({ error: error.message }); }
});
app.get("/api/session/:token", (req, res) => {
  const session = sessions.get(req.params.token);
  if (!session) return res.status(404).json({ error: "This MCP link is no longer active." });
  res.json({
    active: true,
    editorConnected: Boolean(session.socket && session.socket.readyState === WebSocket.OPEN),
    clients: [...session.clients.values()],
    ...publicSession(req, session)
  });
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

app.all("/mcp/:token", (req, res) => {
  if (!checkMcpRequest(req, res)) return;
  const session = sessions.get(req.params.token);
  if (!session) return res.status(401).json({ error: "Invalid or revoked radinBLENDER MCP link." });
  if (req.method !== "POST") return res.status(405).json({ error: "Use POST for Streamable HTTP MCP requests." });
  if (!req.is("application/json")) return res.status(415).json({ error: "MCP requests must use application/json." });
  const ua = String(req.get("user-agent") || "Unknown MCP client").slice(0, 180);
  const lower = ua.toLowerCase();
  const name = lower.includes("chatgpt") || lower.includes("openai") ? "ChatGPT" : lower.includes("claude") || lower.includes("anthropic") ? "Claude" : lower.includes("gemini") || lower.includes("google") ? "Gemini" : "MCP client";
  session.clients.set(name + "|" + ua, { name, userAgent: ua, lastSeen: new Date().toISOString() });
  void session.nodeHandler(req, res, req.body);
});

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
    ws.on("close", () => {
      if (session.socket === ws) session.socket = null;
      for (const item of session.pending.values()) {
        clearTimeout(item.timer);
        item.reject(new Error("Editor disconnected before the command completed."));
      }
      session.pending.clear();
    });
    ws.on("error", error => console.error("Editor WebSocket error:", error.message));
    ws.send(JSON.stringify({ type: "connected", service: "radinBLENDER" }));
  });
});

app.use(express.static(path.join(__dirname, "web"), { extensions: ["html"] }));
app.get("*", (_req, res) => res.sendFile(path.join(__dirname, "web", "index.html")));
httpServer.listen(PORT, "0.0.0.0", () => console.log(`radinBLENDER web + MCP listening on ${PORT}`));
