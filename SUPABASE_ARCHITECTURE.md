# Supabase-inspired backend plan for radinBLENDER

This document records the architecture direction inspired by the supplied Forma/Nexora connector example. radinBLENDER keeps its own code, protocol endpoint, tool names, validation rules, and UI; this is not a copy of that connector.

## Current implementation

- Supabase project `RAVION Device Registry` now contains isolated `radinblender_projects` and `radinblender_project_versions` tables with Row Level Security. The pre-existing registry function and data were left unchanged.
- A dedicated `radinblender-cloud` Edge Function is deployed with JWT verification enabled. It supports authenticated project listing, save, load, delete, version listing, and version restore. It uses the caller's JWT and RLS; it does not use or expose a service-role key.
- The HTML studio now includes Supabase email/password sign-in, cloud project management, and version recovery using the project's publishable key.

- The Node service owns the official MCP Streamable HTTP endpoint.
- Each MCP link is a high-entropy private token.
- The browser editor connects to the matching session over WebSocket.
- MCP tools dispatch validated commands to the live Three.js scene and wait for an editor acknowledgement.
- The editor currently saves `.radin3d` files locally and exports GLB from the UI; MCP can read OBJ, RBXMX, and Luau text exports.
- Session state is currently in memory. A service restart invalidates active links.

## Supabase's role in a later production phase

Use Supabase as a data and collaboration layer, not as a reason to put privileged credentials in the HTML app:

1. **Postgres** — durable project metadata, version history, per-user MCP session records (store token hashes, never raw link tokens), saved animation clips, and asset metadata.
2. **Storage** — GLB/OBJ exports and project snapshots, with private buckets and signed, expiring download links.
3. **Realtime Broadcast** — private per-session channels for editor command delivery and acknowledgement if we later replace the current WebSocket bridge. Channel authorization must be scoped to the owning session; never use a public channel for private scene commands.
4. **Edge Functions** — optional stateless MCP gateway / session-management API. The function must validate the private token on every request and must not expose the Supabase secret/service-role key to the browser.

## Security requirements

- Never place Supabase secret/service-role keys in `web/index.html`, a public GitHub file, or an APK.
- Store only a cryptographic hash of each private MCP link in the database.
- Keep project and asset ownership checks on the server and enforce RLS on exposed tables.
- Use private Realtime channels with narrow authorization policies.
- Revoke a session by invalidating its token hash and closing the active editor connection.
- Do not use the example endpoint's query-string key pattern for radinBLENDER.

## Deployment status

The database tables and `radinblender-cloud` Edge Function are deployed to the existing Supabase project. The existing `ravion-device-registry` Edge Function was not modified. Cloud project save/load and version restore are implemented in the browser UI; a real signed-in browser round-trip still needs to be tested after the web app is deployed. Realtime collaboration and binary asset Storage remain future work; the current cloud layer stores validated JSON scene documents in Postgres.
