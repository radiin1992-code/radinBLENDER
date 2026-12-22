# Supabase-inspired backend plan for radinBLENDER

This document records the architecture direction inspired by the supplied Forma/Nexora connector example. radinBLENDER keeps its own code, protocol endpoint, tool names, validation rules, and UI; this is not a copy of that connector.

## Current implementation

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

This is an architecture plan only. No Supabase project, schema, Edge Function, Storage bucket, or secret has been changed by this document. The existing RAVION Device Registry project remains untouched. The first implementation milestone is to finish and test the expanded MCP tool surface on the current web branch; persistent Supabase storage and Realtime migration come after that.
