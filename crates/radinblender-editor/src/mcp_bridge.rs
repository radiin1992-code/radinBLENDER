use serde_json::{json, Value};
use std::sync::{mpsc::{self, Receiver, Sender}, Arc, Mutex, atomic::{AtomicBool, Ordering}};
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct McpBridge {
    inner: Arc<Mutex<BridgeState>>,
    tx: Sender<McpEvent>,
    rx: Arc<Mutex<Receiver<McpEvent>>>,
    connecting: Arc<AtomicBool>,
    polling: Arc<AtomicBool>,
}

struct BridgeState {
    api_url: String,
    pairing_code: String,
    client_id: String,
    status: String,
    paired: bool,
    last_state_sync: Instant,
}

pub struct McpAck {
    pub command_ids: Vec<String>,
    pub results: Vec<Value>,
}

pub enum McpEvent {
    Commands { items: Vec<Value>, ack: Sender<McpAck> },
}

impl Default for McpBridge {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            inner: Arc::new(Mutex::new(BridgeState {
                api_url: "https://monsteria-ai-engine.onrender.com".to_owned(),
                pairing_code: String::new(),
                client_id: uuid::Uuid::new_v4().to_string(),
                status: "Not connected · use connect_studio in ChatGPT to get a pairing code".to_owned(),
                paired: false,
                last_state_sync: Instant::now() - Duration::from_secs(10),
            })),
            tx,
            rx: Arc::new(Mutex::new(rx)),
            connecting: Arc::new(AtomicBool::new(false)),
            polling: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl McpBridge {
    pub fn show(&self, ui: &mut egui::Ui) {
        ui.ctx().request_repaint_after(Duration::from_millis(250));
        ui.collapsing("ChatGPT MCP · Live connection", |ui| {
            let pair_clicked;
            let status;
            {
                let Ok(mut state) = self.inner.lock() else { ui.label("MCP state unavailable"); return; };
                ui.label("Backend API · Monsteria engine");
                ui.text_edit_singleline(&mut state.api_url);
                ui.label("One-time pairing code from ChatGPT → connect_studio");
                ui.text_edit_singleline(&mut state.pairing_code);
                pair_clicked = ui.button("PAIR CHATGPT WITH THIS BLENDER WORKSPACE").clicked();
                status = state.status.clone();
            }
            if pair_clicked { self.start_pairing(); }
            ui.label(status);
            ui.small("The private MCP route token stays in ChatGPT/Cloudflare. This app only uses the one-time pairing code.");
        });
    }

    fn start_pairing(&self) {
        if self.connecting.swap(true, Ordering::SeqCst) { return; }
        let (base, code, client_id) = {
            let Ok(mut state) = self.inner.lock() else { self.connecting.store(false, Ordering::SeqCst); return; };
            state.status = "Connecting to Monsteria MCP backend…".to_owned();
            (state.api_url.trim().trim_end_matches('/').to_owned(), state.pairing_code.trim().to_uppercase(), state.client_id.clone())
        };
        let inner = self.inner.clone();
        let tx = self.tx.clone();
        let connecting = self.connecting.clone();
        let polling = self.polling.clone();
        std::thread::spawn(move || {
            if base.is_empty() || !(6..=8).contains(&code.len()) {
                if let Ok(mut state) = inner.lock() { state.status = "Enter a backend URL and the 6–8 character pairing code.".to_owned(); }
                connecting.store(false, Ordering::SeqCst);
                return;
            }
            let payload = json!({"pairing_code": code});
            match request_json("POST", &format!("{base}/api/studio/pair"), &client_id, Some(&payload)) {
                Ok(_) => {
                    if let Ok(mut state) = inner.lock() { state.paired = true; state.status = "Connected · waiting for ChatGPT scene commands".to_owned(); }
                    connecting.store(false, Ordering::SeqCst);
                    if polling.swap(true, Ordering::SeqCst) { return; }
                    loop {
                        std::thread::sleep(Duration::from_secs(2));
                        match request_json("GET", &format!("{base}/api/studio/inbox"), &client_id, None) {
                            Ok(response) => {
                                let items = response.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
                                if items.is_empty() { continue; }
                                let (ack_tx, ack_rx) = mpsc::channel();
                                if tx.send(McpEvent::Commands { items, ack: ack_tx }).is_err() { break; }
                                if let Ok(ack) = ack_rx.recv_timeout(Duration::from_secs(30)) {
                                    let body = json!({"command_ids": ack.command_ids, "results": ack.results});
                                    let _ = request_json("POST", &format!("{base}/api/studio/inbox/ack"), &client_id, Some(&body));
                                }
                            }
                            Err(error) => {
                                if let Ok(mut state) = inner.lock() { state.status = format!("MCP polling error · retrying: {error}"); }
                                std::thread::sleep(Duration::from_secs(4));
                            }
                        }
                    }
                    polling.store(false, Ordering::SeqCst);
                }
                Err(error) => {
                    if let Ok(mut state) = inner.lock() { state.status = format!("Pairing failed: {error}"); }
                    connecting.store(false, Ordering::SeqCst);
                }
            }
        });
    }

    pub fn take_events(&self) -> Vec<McpEvent> {
        let Ok(receiver) = self.rx.lock() else { return Vec::new(); };
        let mut events = Vec::new();
        while let Ok(event) = receiver.try_recv() { events.push(event); }
        events
    }


    pub fn upload_glb(&self, bytes: Vec<u8>) -> Result<Value, String> {
        if bytes.len() < 20 || &bytes[0..4] != b"glTF" {
            return Err("Exporter did not produce a valid GLB header".to_owned());
        }
        let (base, client_id) = {
            let state = self.inner.lock().map_err(|_| "MCP state unavailable")?;
            if !state.paired { return Err("Pair this workspace with ChatGPT before exporting".to_owned()); }
            (state.api_url.trim().trim_end_matches('/').to_owned(), state.client_id.clone())
        };
        let response = ureq::post(&format!("{base}/api/studio/export"))
            .header("X-Monsteria-Owner", &client_id)
            .header("Content-Type", "model/gltf-binary")
            .send(bytes.as_slice())
            .map_err(|error| error.to_string())?;
        let body = response.into_body().read_to_string().map_err(|error| error.to_string())?;
        serde_json::from_str(&body).map_err(|error| format!("Invalid export response: {error}"))
    }

    pub fn publish_state_if_due(&self, state_json: Value) {
        let (base, client_id) = {
            let Ok(mut state) = self.inner.lock() else { return; };
            if !state.paired || state.last_state_sync.elapsed() < Duration::from_secs(5) { return; }
            state.last_state_sync = Instant::now();
            (state.api_url.trim().trim_end_matches('/').to_owned(), state.client_id.clone())
        };
        std::thread::spawn(move || {
            let _ = request_json("POST", &format!("{base}/api/studio/state"), &client_id, Some(&state_json));
        });
    }
}

fn request_json(method: &str, url: &str, client_id: &str, payload: Option<&Value>) -> Result<Value, String> {
    let response = if method == "GET" {
        ureq::get(url).header("X-Monsteria-Owner", client_id).call()
    } else {
        let body = serde_json::to_vec(payload.unwrap_or(&json!({}))).map_err(|error| error.to_string())?;
        ureq::post(url)
            .header("X-Monsteria-Owner", client_id)
            .header("Content-Type", "application/json")
            .send(body.as_slice())
    }.map_err(|error| error.to_string())?;
    let text = response.into_body().read_to_string().map_err(|error| error.to_string())?;
    serde_json::from_str(&text).map_err(|error| format!("Invalid backend JSON: {error}"))
}
