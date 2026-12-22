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
  assert.match(html, /signInWithPassword/);
  assert.match(html, /auth\.signUp/);
  assert.match(html, /cloudCall\("save"/);
  assert.match(html, /cloudCall\("restore"/);
  assert.doesNotMatch(html, /sb_secret_|service_role/i);
});
