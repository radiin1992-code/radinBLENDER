import test from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { setTimeout as delay } from "node:timers/promises";
import { Client as LegacyClient } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport as LegacyTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";
import { Client as ModernClient, StreamableHTTPClientTransport as ModernTransport } from "@modelcontextprotocol/client";
import WebSocket from "ws";

async function bootServer(t) {
  const port = 32000 + Math.floor(Math.random() * 20000);
  const base = `http://127.0.0.1:${port}`;
  const child = spawn(process.execPath, ["server.mjs"], {
    cwd: process.cwd(), env: { ...process.env, PORT: String(port) }, stdio: "ignore"
  });
  t.after(() => child.kill("SIGTERM"));
  let healthy = false;
  for (let i = 0; i < 80; i++) {
    try {
      const response = await fetch(base + "/api/health");
      if (response.ok) { healthy = true; break; }
    } catch {}
    await delay(250);
  }
  assert.equal(healthy, true, "server should start");
  return base;
}

async function exerciseBridge(base, ClientCtor, TransportCtor, label) {
  const created = await fetch(base + "/api/session", { method: "POST" });
  assert.equal(created.status, 201);
  const session = await created.json();
  const socket = new WebSocket(session.websocketUrl);
  await once(socket, "open");
  const client = new ClientCtor({ name: "radinblender-" + label, version: "1.0.0" });
  const transport = new TransportCtor(new URL(session.mcpUrl));
  await client.connect(transport);
  const listed = await client.listTools();
  const names = listed.tools.map(tool => tool.name);
  for (const name of ["create_object", "transform_object", "set_material", "delete_object", "get_scene", "clear_scene"]) {
    assert.ok(names.includes(name), `missing MCP tool: ${name}`);
  }
  const commandSeen = new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("No command reached the editor socket")), 5000);
    socket.on("message", raw => {
      const message = JSON.parse(raw.toString());
      if (message.type !== "command") return;
      clearTimeout(timer);
      assert.equal(message.action, "create_object");
      assert.equal(message.args.name, "MCP_Test_Cube_" + label);
      socket.send(JSON.stringify({
        type: "result", id: message.id,
        result: { ok: true, name: "MCP_Test_Cube_" + label }
      }));
      resolve();
    });
  });
  const call = client.callTool({
    name: "create_object",
    arguments: { type: "cube", name: "MCP_Test_Cube_" + label }
  });
  await commandSeen;
  const toolResult = await call;
  assert.equal(toolResult.isError, undefined);
  assert.match(toolResult.content[0].text, new RegExp("MCP_Test_Cube_" + label));

  const disconnectCommand = new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("No disconnect test command reached the editor")), 5000);
    socket.on("message", raw => {
      const message = JSON.parse(raw.toString());
      if (message.type !== "command" || message.action !== "get_scene") return;
      clearTimeout(timer);
      socket.close();
      resolve();
    });
  });
  const pendingCall = client.callTool({ name: "get_scene", arguments: {} });
  await disconnectCommand;
  const disconnectedResult = await pendingCall;
  assert.equal(disconnectedResult.isError, true);
  assert.match(disconnectedResult.content[0].text, /editor disconnected/i);

  await client.close();
  return session;
}

test("2026 MCP protocol reaches the active Three.js editor", async t => {
  const base = await bootServer(t);
  const session = await exerciseBridge(base, ModernClient, ModernTransport, "modern");
  const status = await fetch(base + "/api/session/" + session.token);
  assert.equal((await status.json()).editorConnected, false, "closed editor socket should be reported offline");
  await fetch(base + "/api/session/" + session.token, { method: "DELETE" });
});

test("2025 MCP clients remain compatible and rotated links are revoked", async t => {
  const base = await bootServer(t);
  const session = await exerciseBridge(base, LegacyClient, LegacyTransport, "legacy");
  const rotatedResponse = await fetch(base + "/api/session/" + session.token + "/rotate", { method: "POST" });
  assert.equal(rotatedResponse.status, 201);
  const rotated = await rotatedResponse.json();
  assert.notEqual(rotated.token, session.token);
  const oldLink = await fetch(session.mcpUrl, {
    method: "POST",
    headers: { "content-type": "application/json", accept: "application/json, text/event-stream" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "initialize", params: {} })
  });
  assert.equal(oldLink.status, 401);
  await fetch(base + "/api/session/" + rotated.token, { method: "DELETE" });
});
