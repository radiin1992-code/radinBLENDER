import { createClient } from "npm:@supabase/supabase-js@2";

const SUPABASE_URL = Deno.env.get("SUPABASE_URL") ?? "";
const SUPABASE_KEY = Deno.env.get("SUPABASE_ANON_KEY") ?? Deno.env.get("SUPABASE_PUBLISHABLE_KEY") ?? "";
if (!SUPABASE_URL || !SUPABASE_KEY) throw new Error("Supabase project credentials are unavailable");

const corsHeaders = {
  "access-control-allow-origin": "*",
  "access-control-allow-headers": "authorization, x-client-info, apikey, content-type",
  "access-control-allow-methods": "POST, OPTIONS",
  "content-type": "application/json",
  "cache-control": "no-store"
};
const reply = (data: unknown, status = 200) =>
  new Response(JSON.stringify(data), { status, headers: corsHeaders });

const isUuid = (v: unknown): v is string =>
  typeof v === "string" && /^[0-9a-f]{8}-[0-9a-f]{4}-[1-8][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i.test(v);

function validScene(scene: unknown): scene is Record<string, unknown> {
  if (!scene || typeof scene !== "object" || Array.isArray(scene)) return false;
  const s = scene as Record<string, unknown>;
  return s.format === "radin3d" && Array.isArray(s.objects) && s.objects.length <= 2000;
}

Deno.serve(async (req: Request) => {
  if (req.method === "OPTIONS") return new Response("ok", { headers: corsHeaders });
  if (req.method !== "POST") return reply({ error: "POST required" }, 405);

  const authHeader = req.headers.get("authorization") ?? "";
  if (!authHeader.startsWith("Bearer ")) return reply({ error: "Sign in to use cloud projects" }, 401);

  const client = createClient(SUPABASE_URL, SUPABASE_KEY, {
    global: { headers: { Authorization: authHeader } },
    auth: { persistSession: false, autoRefreshToken: false }
  });
  const { data: userData, error: userError } = await client.auth.getUser();
  if (userError || !userData.user) return reply({ error: "Your session is invalid or expired. Sign in again." }, 401);
  const userId = userData.user.id;

  const declaredLength = Number(req.headers.get("content-length") ?? 0);
  if (declaredLength > 1_200_000) return reply({ error: "Project payload is too large (maximum 1.2 MB)" }, 413);
  let body: Record<string, unknown>;
  try {
    const raw = await req.text();
    if (new TextEncoder().encode(raw).byteLength > 1_200_000) return reply({ error: "Project payload is too large (maximum 1.2 MB)" }, 413);
    const parsed = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) throw new Error("Invalid body");
    body = parsed;
  } catch {
    return reply({ error: "Invalid JSON request body" }, 400);
  }

  const action = body.action;
  if (action === "list") {
    const { data, error } = await client.from("radinblender_projects")
      .select("id,name,created_at,updated_at")
      .eq("user_id", userId).order("updated_at", { ascending: false }).limit(100);
    if (error) return reply({ error: "Could not list cloud projects" }, 500);
    return reply({ projects: data ?? [] });
  }

  if (action === "save") {
    const name = typeof body.name === "string" ? body.name.trim().slice(0, 80) : "";
    const scene = body.scene;
    if (!name) return reply({ error: "Project name is required" }, 400);
    if (!validScene(scene)) return reply({ error: "Invalid radin3d scene document" }, 400);
    const id = body.id;
    let project;
    let saveError;
    if (id === undefined || id === null || id === "") {
      const result = await client.from("radinblender_projects")
        .insert({ user_id: userId, name, scene }).select("id,name,created_at,updated_at").single();
      project = result.data; saveError = result.error;
    } else {
      if (!isUuid(id)) return reply({ error: "Invalid project id" }, 400);
      const result = await client.from("radinblender_projects")
        .update({ name, scene }).eq("id", id).eq("user_id", userId)
        .select("id,name,created_at,updated_at").maybeSingle();
      project = result.data; saveError = result.error;
    }
    if (saveError) return reply({ error: "Could not save cloud project" }, 500);
    if (!project) return reply({ error: "Project not found or access denied" }, 404);

    const { error: versionError } = await client.from("radinblender_project_versions")
      .insert({ project_id: project.id, user_id: userId, scene });
    if (versionError) return reply({ project, saved: true, warning: "Project saved, but version history could not be updated" });

    const { data: oldVersions } = await client.from("radinblender_project_versions")
      .select("id").eq("project_id", project.id).eq("user_id", userId)
      .order("created_at", { ascending: false }).range(20, 200);
    if (oldVersions?.length) {
      await client.from("radinblender_project_versions").delete()
        .eq("project_id", project.id).eq("user_id", userId)
        .in("id", oldVersions.map(v => v.id));
    }
    return reply({ project, saved: true });
  }

  if (action === "load") {
    if (!isUuid(body.id)) return reply({ error: "Invalid project id" }, 400);
    const { data, error } = await client.from("radinblender_projects")
      .select("id,name,scene,created_at,updated_at")
      .eq("id", body.id).eq("user_id", userId).maybeSingle();
    if (error) return reply({ error: "Could not load cloud project" }, 500);
    if (!data) return reply({ error: "Project not found or access denied" }, 404);
    return reply({ project: data });
  }

  if (action === "versions") {
    if (!isUuid(body.id)) return reply({ error: "Invalid project id" }, 400);
    const { data, error } = await client.from("radinblender_project_versions")
      .select("id,created_at").eq("project_id", body.id).eq("user_id", userId)
      .order("created_at", { ascending: false }).limit(20);
    if (error) return reply({ error: "Could not load version history" }, 500);
    return reply({ versions: data ?? [] });
  }

  if (action === "restore") {
    if (!isUuid(body.project_id) || !isUuid(body.version_id)) return reply({ error: "Invalid version reference" }, 400);
    const { data: version, error: versionError } = await client.from("radinblender_project_versions")
      .select("scene").eq("id", body.version_id).eq("project_id", body.project_id)
      .eq("user_id", userId).maybeSingle();
    if (versionError) return reply({ error: "Could not read project version" }, 500);
    if (!version) return reply({ error: "Version not found" }, 404);
    const { data, error } = await client.from("radinblender_projects")
      .update({ scene: version.scene }).eq("id", body.project_id).eq("user_id", userId)
      .select("id,name,scene,updated_at").maybeSingle();
    if (error) return reply({ error: "Could not restore project version" }, 500);
    if (!data) return reply({ error: "Project not found" }, 404);
    return reply({ project: data, restored: true });
  }

  if (action === "delete") {
    if (!isUuid(body.id)) return reply({ error: "Invalid project id" }, 400);
    const { data, error } = await client.from("radinblender_projects")
      .delete().eq("id", body.id).eq("user_id", userId).select("id").maybeSingle();
    if (error) return reply({ error: "Could not delete cloud project" }, 500);
    if (!data) return reply({ error: "Project not found or access denied" }, 404);
    return reply({ deleted: true });
  }

  return reply({ error: "Unknown action" }, 400);
});
