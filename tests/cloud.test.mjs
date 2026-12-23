import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const read = path => readFile(new URL(path, import.meta.url), "utf8");

test("cloud schema isolates every project and version with RLS", async () => {
  const sql = await read("../supabase/migrations/202612230001_radinblender_cloud_projects.sql");
  assert.match(sql, /alter table public\.radinblender_projects enable row level security/i);
  assert.match(sql, /alter table public\.radinblender_project_versions enable row level security/i);
  assert.match(sql, /auth\.uid\(\).*user_id/s);
  assert.match(sql, /where p\.id = project_id and p\.user_id = \(select auth\.uid\(\)\)/);
  assert.match(sql, /on delete cascade/i);
});

test("cloud Edge Function requires a user JWT and scopes reads and writes to that user", async () => {
  const source = await read("../supabase/functions/radinblender-cloud/index.ts");
  assert.match(source, /req\.headers\.get\("authorization"\)/);
  assert.match(source, /client\.auth\.getUser\(\)/);
  assert.match(source, /eq\("user_id", userId\)/);
  assert.match(source, /1_200_000/);
  assert.match(source, /version history/i);
});

test("browser cloud client uses only a publishable key and supports project recovery", async () => {
  const html = await read("../web/index.html");
  assert.match(html, /sb_publishable_/);
  assert.match(html, /radinblender-cloud/);
  assert.match(html, /cloudAuthRequest\("token\?grant_type=password"/);
  assert.match(html, /cloudAuthRequest\("signup"/);
  assert.doesNotMatch(html, /import\s*\{\s*createClient\s*\}\s*from/);
  assert.match(html, /cloudCall\("save"/);
  assert.match(html, /cloudCall\("restore"/);
  assert.doesNotMatch(html, /sb_secret_|service_role/i);
});

test("Android WebView cloud requests use the same-origin Render gateway and safe storage adapter", async () => {
  const html = await read("../web/index.html");
  const server = await read("../server.mjs");
  assert.match(html, /api\/cloud\/functions\/v1\/radinblender-cloud/);
  assert.match(html, /api\/cloud\/auth\/v1\//);
  assert.match(html, /radinblender\\.cloudSession/);
  assert.match(html, /cloudAuthRequest/);
  assert.match(html, /\["file:","data:","blob:"\]/);
  assert.match(server, /app\.all\("\/api\/cloud\/auth\/v1\/\*"/);
  assert.match(server, /app\.all\("\/api\/cloud\/functions\/v1\/radinblender-cloud"/);
  assert.match(server, /Access-Control-Allow-Headers.*Authorization, apikey/);
});

test("Android-safe cloud auth does not depend on a startup CDN import", async () => {
  const html = await read("../web/index.html");
  assert.match(html, /async function cloudAuthRequest/);
  assert.match(html, /ensureCloudSession/);
  assert.match(html, /api\/cloud\/auth\/v1\//);
  assert.doesNotMatch(html, /supabase\.auth\./);
});

test("selection outline, fine fur mesh, and export handoff are wired", async () => {
  const html = await read("../web/index.html");
  const server = await read("../server.mjs");
  assert.match(html, /__RADIN_SELECTION_OUTLINE__/);
  assert.match(html, /0xff8a00/);
  assert.match(html, /function createFur\(args\)/);
  assert.match(html, /case"create_fur"/);
  assert.match(server, /registerTool\("create_fur"/);
  assert.match(html, /FILE READY/);
  assert.match(html, /SAVE \/ SHARE/);
});

test("project and Roblox exports preserve the selected project name", async () => {
  const html = await read("../web/index.html");
  assert.match(html, /projectName:currentProjectName/);
  assert.match(html, /safeFileName\(currentProjectName\)\+"\.radin3d"/);
  assert.match(html, /base\+"\.rbxmx"/);
  assert.match(html, /base\+"\.rbxlx"/);
  assert.match(html, /format==="rbxlx"/);
});
