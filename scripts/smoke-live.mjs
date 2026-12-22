import { setTimeout as delay } from "node:timers/promises";
import { Client } from "@modelcontextprotocol/client";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/client";

const base = (process.env.RADINBLENDER_BASE_URL || "https://radinblender-web.onrender.com").replace(/\/$/, "");
const required = [
  "create_object","add_part","add_objects","update_part","transform_object","set_material",
  "delete_part","delete_object","clear","clear_scene","set_scene","add_limb","mirror_parts",
  "ring_array","make_mesh","set_animation","add_vfx","clear_vfx","set_cutscene","get_scene","check_model","get_export"
];

let healthy = false;
for (let attempt = 1; attempt <= 30; attempt++) {
  try {
    const response = await fetch(base + "/api/health", { signal: AbortSignal.timeout(8000) });
    if (response.ok) { healthy = true; break; }
  } catch {}
  await delay(10000);
}
if (!healthy) throw new Error("Live radinBLENDER service did not pass /api/health within five minutes");

const created = await fetch(base + "/api/session", { method: "POST" });
if (created.status !== 201) throw new Error("Live MCP session creation failed: HTTP " + created.status);
const session = await created.json();
if (!session.mcpUrl?.startsWith("https://")) throw new Error("Server did not return a public HTTPS MCP URL");

const client = new Client({ name: "radinblender-live-smoke", version: "1.0.0" });
const transport = new StreamableHTTPClientTransport(new URL(session.mcpUrl));
try {
  await client.connect(transport);
  const result = await client.listTools();
  const names = new Set(result.tools.map(tool => tool.name));
  const missing = required.filter(name => !names.has(name));
  if (missing.length) throw new Error("Live MCP server is missing tools: " + missing.join(", "));
  console.log("Live smoke test passed: health endpoint, private session, Streamable HTTP MCP, and " + required.length + " tools.");
} finally {
  await client.close().catch(() => {});
  await fetch(base + "/api/session/" + encodeURIComponent(session.token), { method: "DELETE" }).catch(() => {});
}
