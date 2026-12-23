import test from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { setTimeout as delay } from "node:timers/promises";
import { readFile } from "node:fs/promises";
import { spawnSync } from "node:child_process";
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
  const clientStatus = await fetch(base + "/api/session/" + session.token);
  assert.ok((await clientStatus.json()).clients.length >= 1, "MCP clients should be reported after a request");
  const names = listed.tools.map(tool => tool.name);
  const requiredTools = [
    "create_object","add_part","add_objects","update_part","transform_object","set_material","create_fur","edit_mesh",
    "delete_part","delete_object","clear","clear_scene","set_scene","add_limb","mirror_parts",
    "ring_array","make_mesh","set_animation","create_model_preset","play_animation_preset","stop_animation","add_vfx","clear_vfx","set_cutscene","get_scene","check_model","get_export"
  ];
  for (const name of requiredTools) assert.ok(names.includes(name), `missing MCP tool: ${name}`);
  const commandSeen = new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("No command reached the editor socket")), 5000);
    socket.on("message", raw => {
      const message = JSON.parse(raw.toString());
      if (message.type !== "command" || message.action !== "create_object") return;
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

  const batchSeen = new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("Batch command did not reach editor")), 5000);
    socket.on("message", raw => {
      const message = JSON.parse(raw.toString());
      if (message.type !== "command" || message.action !== "add_objects") return;
      clearTimeout(timer);
      assert.equal(message.args.objects.length, 2);
      socket.send(JSON.stringify({ type: "result", id: message.id, result: { ok: true, created: 2 } }));
      resolve();
    });
  });
  const batchCall = client.callTool({
    name: "add_objects",
    arguments: { objects: [
      { kind: "cube", label: "Batch_Body", position: [0, 1, 0] },
      { kind: "sphere", label: "Batch_Head", position: [0, 2, 0] }
    ] }
  });
  await batchSeen;
  const batchResult = await batchCall;
  assert.equal(batchResult.isError, undefined);
  assert.match(batchResult.content[0].text, /created/);

  const meshSeen = new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("Custom mesh command did not reach editor")), 5000);
    socket.on("message", raw => {
      const message = JSON.parse(raw.toString());
      if (message.type !== "command" || message.action !== "make_mesh") return;
      clearTimeout(timer);
      assert.equal(message.args.type, "tube");
      assert.equal(message.args.path.length, 3);
      socket.send(JSON.stringify({ type: "result", id: message.id, result: { ok: true, name: "TestTube", vertices: 24 } }));
      resolve();
    });
  });
  const meshCall = client.callTool({
    name: "make_mesh",
    arguments: { type: "tube", path: [[0,0,0],[1,1,0],[2,0,0]], radius: 0.1, label: "TestTube" }
  });
  await meshSeen;
  const meshResult = await meshCall;
  assert.equal(meshResult.isError, undefined);
  assert.match(meshResult.content[0].text, /vertices/);
  const editSeen = new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("Mesh edit command did not reach editor")), 5000);
    socket.on("message", raw => {
      const message = JSON.parse(raw.toString());
      if (message.type !== "command" || message.action !== "edit_mesh") return;
      clearTimeout(timer);
      assert.equal(message.args.operation, "extrude_face");
      assert.equal(message.args.face_index, 0);
      socket.send(JSON.stringify({ type: "result", id: message.id, result: { ok: true, operation: "extrude_face", triangles: 7 } }));
      resolve();
    });
  });
  const editCall = client.callTool({ name: "edit_mesh", arguments: { name: "TestTube", operation: "extrude_face", face_index: 0, distance: 0.2 } });
  await editSeen;
  const editResult = await editCall;
  assert.equal(editResult.isError, undefined);
  assert.match(editResult.content[0].text, /extrude_face/);


  const presetSeen = new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("Model preset did not reach editor")), 5000);
    socket.on("message", raw => {
      const message = JSON.parse(raw.toString());
      if (message.type !== "command" || message.action !== "create_model_preset") return;
      clearTimeout(timer);
      assert.equal(message.args.preset, "dragon");
      socket.send(JSON.stringify({ type: "result", id: message.id, result: { ok: true, preset: "dragon", parts: 24 } }));
      resolve();
    });
  });
  const presetCall = client.callTool({ name: "create_model_preset", arguments: { preset: "dragon" } });
  await presetSeen;
  const presetResult = await presetCall;
  assert.equal(presetResult.isError, undefined);
  assert.match(presetResult.content[0].text, /dragon/);

  const animationSeen = new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("Animation command did not reach editor")), 5000);
    socket.on("message", raw => {
      const message = JSON.parse(raw.toString());
      if (message.type !== "command" || message.action !== "play_animation_preset") return;
      clearTimeout(timer);
      assert.equal(message.args.preset, "fly");
      socket.send(JSON.stringify({ type: "result", id: message.id, result: { ok: true, preset: "fly", keyframes: 12 } }));
      resolve();
    });
  });
  const animationCall = client.callTool({ name: "play_animation_preset", arguments: { preset: "fly", speed: 1.2 } });
  await animationSeen;
  const animationResult = await animationCall;
  assert.equal(animationResult.isError, undefined);
  assert.match(animationResult.content[0].text, /fly/);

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

test("browser editor module has valid JavaScript syntax", async () => {
  const html = await readFile(new URL("../web/index.html", import.meta.url), "utf8");
  const scripts = [...html.matchAll(/<script type="module">([\s\S]*?)<\/script>/g)];
  assert.equal(scripts.length, 1, "expected one browser module script");
  const check = spawnSync(process.execPath, ["--check", "--input-type=module"], {
    input: scripts[0][1], encoding: "utf8"
  });
  assert.equal(check.status, 0, check.stderr || "browser module syntax check failed");
  for (const id of ["mcpDiagnostic", "testMcp", "mcpToggle", "mcpClose", "cloudOpen", "cloudClose", "cloudSignIn", "cloudSave", "projectOpen", "projectOverlay", "themePicker", "themeContinue", "mcpClients", "exportOverlay", "exportClose", "projectExportOpen"]) {
    assert.match(html, new RegExp('id="' + id + '"'), `missing required UI element: ${id}`);
  }
  assert.match(html, /RADINBLENDER MOBILE-FIRST FIX \+ THEMES/);
  assert.match(html, /function makePersistentToken/);
  assert.match(html, /function scheduleAutosave/);
  assert.match(html, /function initProjectSystem/);
  for (const id of ["radinHome","homeProjectList","homeNewProject","homeConnector","homeOpenConnector","homeBack","homeNewDialog","homeNewName","selectionActions","selectionDuplicate","selectionDelete","selectionClose","sidePanelClose"]) {
    assert.match(html, new RegExp('id="' + id + '"'), "missing project-home or close/action control: " + id);
  }
  assert.match(html, /async function renderHomeProjects/);
  assert.match(html, /async function openSavedProject/);
  assert.match(html, /function enterEditorFromHome/);
  assert.match(html, /function updateSelectionActions/);
  assert.match(html, /window\.addEventListener\("radin-home-open"/);

  assert.match(html, /\$\("mcpClose"\)\.onclick=/, "MCP close button must be wired");
  assert.match(html, /keydown.*Escape/s, "Escape should close an open dialog");
  assert.match(html, /visualViewport\?\.addEventListener\("resize"/, "viewport resize should handle Android visual viewport");
  assert.match(html, /grid-template-columns:34px minmax\(0,1fr\)!important/, "landscape mobile layout should use constrained columns");
  assert.match(html, /data-theme-choice="red"/);
  assert.match(html, /data-theme-choice="green"/);
  assert.match(html, /@media\(max-width:760px\) and \(orientation:landscape\)/);
});


test("persistent MCP token can be rehydrated after a server restart", async t => {
  const base = await bootServer(t);
  const token = "A".repeat(43);
  const first = await fetch(base + "/api/session", {
    method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ token })
  });
  assert.equal(first.status, 201);
  const firstSession = await first.json();
  assert.match(firstSession.mcpUrl, new RegExp(token + "$"));
  await fetch(base + "/api/session/" + token, { method: "DELETE" });
  const restored = await fetch(base + "/api/session", {
    method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ token })
  });
  assert.equal(restored.status, 201);
  const restoredSession = await restored.json();
  assert.equal(restoredSession.token, token);
  assert.equal(restoredSession.mcpUrl, firstSession.mcpUrl);
  await fetch(base + "/api/session/" + token, { method: "DELETE" });
});


test("studio UI exposes adjustable lighting, compact controls and triangle modeling", async () => {
  const html = await readFile(new URL("../web/index.html", import.meta.url), "utf8");
  for (const id of ["lightingToggle","lightingPanel","lightingClose","keyLightPower","fillLightPower","ambientPower","rimLightPower","sceneExposure","shadowToggle","meshDrawToggle","walkJoystick","meshEditPanel"]) {
    assert.match(html, new RegExp('id="' + id + '"'), "missing feature: " + id);
  }
  assert.match(html, /ACESFilmicToneMapping/);
  assert.match(html, /PCFSoftShadowMap/);
  assert.match(html, /function addDrawPoint\(\)/);
  assert.match(html, /meshDrawPoints\.length===3/);
  assert.match(html, /Compact control system/);
});
test("studio UI exposes MCP, mesh editing and always-on movement", async () => {
  const html = await readFile(new URL("../web/index.html", import.meta.url), "utf8");
  for (const id of ["mcpLedHeader","mcpLedRibbon","mcpLedTool","walkJoystick","walkKnob","meshEditPanel","meshEditToggle","meshEditClose","meshExtrude","meshInset","meshSubdivide","meshBevel","exportOverlay","exportClose","projectExportOpen"]) {
    assert.match(html, new RegExp('id="' + id + '"'), "missing UI element: " + id);
  }
  assert.match(html, /function updateMcpLed\(active\)/);
  assert.match(html, /\.mcp-led\.active\{background:#39e879/);
  assert.match(html, /function moveWalkCamera\(dt\)/);
  assert.match(html, /function applyMeshEdit\(operation,opts=\{\}\)/);
  assert.match(html, /function pickMeshComponent\(hit\)/);
  assert.match(html, /geometryToCustomSpec/);
  assert.doesNotMatch(html, /id="cameraWalkToggle"/);
  assert.match(html, /ui-icon/);
  assert.match(html, /appassets\\\.androidplatform\\\.net/);
  assert.match(html, /@media \(orientation:landscape\) and \(max-height:600px\) and \(pointer:coarse\)/);
  assert.match(html, /data-export-format="glb"/);
  assert.match(html, /data-export-format="gltf"/);
  assert.match(html, /data-export-format="obj"/);
  assert.match(html, /data-export-format="rbxmx"/);
  assert.match(html, /data-export-format="rbxlx"/);
  assert.match(html, /Only export formats supported by this editor are listed/);
  assert.doesNotMatch(html, /[آ-یءۀ]/, "all visible interface text should be English");
  assert.doesNotMatch(html, /exportRbxmxBtn|exportRbxllxBtn|exportLuaBtn/);
});

test("RadinMeshCore maintains shared indexed topology and mesh operations", async () => {
  const html = await readFile(new URL("../web/index.html", import.meta.url), "utf8");
  const start = html.indexOf("class RadinMeshCore{");
  const end = html.indexOf("\nfunction ensureEditableMesh", start);
  assert.ok(start >= 0 && end > start, "RadinMeshCore source block must exist");
  class Vec3 {
    constructor(x=0,y=0,z=0){this.x=x;this.y=y;this.z=z}
    clone(){return new Vec3(this.x,this.y,this.z)}
    sub(v){this.x-=v.x;this.y-=v.y;this.z-=v.z;return this}
    cross(v){const x=this.y*v.z-this.z*v.y,y=this.z*v.x-this.x*v.z,z=this.x*v.y-this.y*v.x;this.x=x;this.y=y;this.z=z;return this}
    normalize(){const n=Math.hypot(this.x,this.y,this.z)||1;this.x/=n;this.y/=n;this.z/=n;return this}
  }
  const THREE={Vector3:Vec3,MathUtils:{clamp:(v,a,b)=>Math.max(a,Math.min(b,v))}};
  const Core = new Function("THREE", html.slice(start,end) + "\nreturn RadinMeshCore;")(THREE);
  const mesh = new Core([[0,0,0],[1,0,0],[1,1,0],[0,1,0]],[[0,1,2],[0,2,3]]);
  assert.equal(mesh.vertices.length,4);
  assert.equal(mesh.edges.length,5, "shared diagonal should be represented by one edge");
  assert.equal(mesh.edges.filter(e=>e.faces.length===2).length,1);
  mesh.moveVertex(0,"z",1);
  assert.equal(mesh.vertices[0][2],1);
  mesh.extrudeFace(0,.5);
  assert.equal(mesh.faces.length,8);
  assert.equal(mesh.edges.some(e=>e.faces.length===2),true);
  const before=mesh.faces.length;
  mesh.subdivideFace(0);
  assert.equal(mesh.faces.length,before+3);
  const insetBefore=mesh.faces.length;
  mesh.insetFace(0,.2);
  assert.equal(mesh.faces.length,insetBefore+6);
  const bevelBefore=mesh.faces.length;
  mesh.bevelEdge(0,mesh.faces[0].slice(0,2),.1);
  assert.equal(mesh.faces.length,bevelBefore+2);
  assert.ok(mesh.vertexFaces.every(Array.isArray));
  assert.ok(mesh.vertexEdges.every(Array.isArray));
});

test("mobile New Project dialog does not auto-open the keyboard and Cloud stays accessible", async () => {
  const html = await readFile(new URL("../web/index.html", import.meta.url), "utf8");
  assert.doesNotMatch(html, /setTimeout\(\(\)=>\$\("homeNewName"\)\.focus\(\),80\)/,
    "opening New Project must not autofocus the name field");
  assert.match(html, /homeNewName"\)\.blur\(\);\$\("homeNewDialog"\)\.classList\.add\("show"\)/,
    "the dialog should open without focusing the text field");
  assert.match(html, /const button=\$\("homeNewCreate"\);if\(button\.disabled\)return/,
    "project creation must prevent duplicate submissions");
  assert.match(html, /homeDialog\?\.classList\.contains\("show"\)/,
    "Escape should close the project dialog before leaving the workspace");
  assert.match(html, /\.top-actions #cloudOpen\{display:inline-flex!important/,
    "Cloud must remain reachable in the mobile header");
});

test("procedural surface materials are available to MCP and persist in project files", async () => {
  const html = await readFile(new URL("../web/index.html", import.meta.url), "utf8");
  const server = await readFile(new URL("../server.mjs", import.meta.url), "utf8");
  assert.match(html, /import \{ RoomEnvironment \} from "three\/addons\/environments\/RoomEnvironment\.js"/);
  assert.match(html, /scene\.environmentIntensity=\.48/);
  assert.match(html, /function applyRadinSurface\(object,kind,options=\{\}\)/);
  assert.match(html, /surface:o\.userData\.radinSurface\?\{\.\.\.o\.userData\.radinSurface\}:null/);
  assert.match(html, /applyRadinSurface\(o,item\.surface\.kind,\{\.\.\.item\.surface,roughness:item\.roughness,metalness:item\.metalness/);
  assert.match(html, /const radinSurfaceCache=new Map\(\)/);
  assert.match(html, /material\.map=source\.map;material\.bumpMap=source\.bump/);
  assert.match(html, /uv\.array\[i\]=baseUV\[i\]\*scale/);
  assert.match(server, /texture: z\.enum\(\["none","scales","fur","wood","stone","metal","membrane","skin"\]\)\.optional\(\)/);
  assert.match(server, /emissiveIntensity: z\.number\(\)\.min\(0\)\.max\(10\)\.optional\(\)/);
  for (const id of ["objSurface","objRoughness","objMetalness","objTextureScale","objBumpScale","objEmissive","objEmissiveIntensity"]) {
    assert.match(html, new RegExp('id="' + id + '" '.trim()), "missing material inspector control: " + id);
  }
  assert.match(html, /function applyInspector\(\)[\s\S]*applyRadinSurface\(selected,surface/);
});

test("AI custom geometry tool supports rounded and curved primitives", async () => {
  const html = await readFile(new URL("../web/index.html", import.meta.url), "utf8");
  const server = await readFile(new URL("../server.mjs", import.meta.url), "utf8");
  assert.match(html, /import \{ RoundedBoxGeometry \} from "three\/addons\/geometries\/RoundedBoxGeometry\.js"/);
  for (const type of ["box","ellipsoid","cylinder","capsule","torus","lathe","extrude","tube","raw"]) {
    assert.ok(html.includes('spec.type==="' + type + '"'), "missing geometry implementation: " + type);
    assert.ok(server.includes('"' + type + '"'), "MCP schema does not expose geometry: " + type);
  }
});
