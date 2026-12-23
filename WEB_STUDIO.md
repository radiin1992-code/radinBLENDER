# radinBLENDER Web Studio (Three.js + MCP)

This is the online-first, browser-based implementation track for radinBLENDER. It is separate from the existing Android/RUSTUDIO source track while the web architecture is validated.

## Run locally

Requires Node.js 20 or newer.

```bash
npm install
npm run check
npm test
npm start
```

Open `http://localhost:3000`. The viewport loads Three.js modules from jsDelivr, so the first launch needs an internet connection.

## Deploy as one web service

Deploy the repository root as a Node web service (for example, on Render):

- Build command: `npm install --no-audit --no-fund`
- Start command: `npm start`
- Runtime: Node.js 20+
- Health check path: `/api/health`

The same service hosts the HTML app, WebSocket editor bridge, and Streamable HTTP MCP endpoint. Do not deploy the MCP endpoint as a static site: it needs a running Node process and WebSocket support.

Optional environment variables:

- `PUBLIC_BASE_URL`: canonical public origin, e.g. `https://your-service.example`. Recommended behind a reverse proxy so generated MCP links never depend on an untrusted Host header.
- `ALLOWED_HOSTS`: comma-separated allowed Host values, including ports if present.
- `ALLOWED_ORIGINS`: comma-separated exact browser Origin values. When unset, requests with an Origin are accepted only when its host matches the request Host.

## How the bridge works

1. The studio creates a random, private session token when MCP is enabled.
2. The browser opens an authenticated WebSocket to the Node service.
3. ChatGPT connects to the generated `/mcp/<private-token>` endpoint using Streamable HTTP.
4. MCP tool calls are validated by the server, sent to the active editor over WebSocket, executed against real Three.js objects, and returned to the MCP client.
5. **New link** revokes the previous token before issuing another. **Revoke** disables the endpoint.

The server uses the official split TypeScript SDK v2 packages and the 2026-07-28 MCP protocol revision. Its handler also retains the SDK's stateless 2025-era compatibility path for older MCP clients. The browser WebSocket is only the private editor bridge; it is not presented as an MCP transport.

Available tools include `create_object`, `add_part`, `add_objects`, `update_part`, `transform_object`, `set_material`, `delete_part`, `delete_object`, `clear`, `clear_scene`, `set_scene`, `add_limb`, `mirror_parts`, `ring_array`, `make_mesh`, `set_animation`, `add_vfx`, `clear_vfx`, `set_cutscene`, `get_scene`, `check_model`, and `get_export` (OBJ, RBXMX, Luau). These tools execute in the active Three.js editor; they are not mock responses.

## Current scope and honest limitations

- The editor has a real Three.js scene, orbit camera, primitive and custom-mesh creation (rounded box, ellipsoid, cylinder, capsule, torus, lathe, extrude, tube, and indexed raw mesh), selection, transform/material inspector, local `.radin3d` JSON save/open, GLB/GLTF/OBJ and Roblox text exports, and authenticated Supabase cloud projects with version restore.
- The material system includes RoomEnvironment/PMREM reflections, editable base color, roughness, metalness, emission, and cached procedural scales, fur, wood, stone, metal, membrane, and skin maps. AI clients can apply these through the validated MCP `set_material` tool, and procedural surface descriptors are persisted in `.radin3d` projects.
- MCP supports batch part creation, limb construction, mirroring, circular arrays, live keyframe animation, particle VFX, camera cutscenes, model checks, and read-only OBJ/RBXMX/Luau exports.
- Three.js is the viewport engine; it does not run MCP itself.
- The editor tab must remain open and connected while ChatGPT issues scene-changing tools.
- MCP session tokens and active WebSocket mappings are currently held in server memory. A service restart invalidates MCP links; use one server instance. Supabase cloud project documents and version history are persistent, but they do not yet persist MCP session routing.
- This is a working foundation, not a finished Blender replacement. Sculpting, a dedicated UV editor, full armature rigging, and a complete animation-authoring timeline are not implemented yet. The current procedural surface presets are not a substitute for a full node-based PBR material graph. Binary asset Storage and multi-user Realtime editing also remain future work. Cloud JSON save/load and version recovery are implemented, but require a signed-in user and the deployed app origin must be allowed in Supabase Auth settings.
- The web app is not packaged into an Android APK in this branch. Android WebView packaging and device testing are a later verification step.

## Security notes

Treat the generated MCP URL like a password. Anyone who has it can control the open scene. Revoke or rotate it if it is exposed. Do not commit generated session URLs or tokens.


## Supabase-inspired direction

See [SUPABASE_ARCHITECTURE.md](SUPABASE_ARCHITECTURE.md) for the planned use of Postgres, private Realtime channels, Storage, and Edge Functions for durable projects and multi-device sessions. This plan has not been deployed to a Supabase project yet.
