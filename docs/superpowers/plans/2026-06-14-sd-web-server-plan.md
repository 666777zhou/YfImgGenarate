# Stable Diffusion Web Server — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a Rust web server with a custom frontend that generates images via local ComfyUI backend.

**Architecture:** tiny_http serves the web page and API routes on :8080. Requests to `POST /api/generate` trigger the ComfyUI workflow — Rust builds a workflow JSON, submits to ComfyUI :8188, polls for completion, downloads the image, and returns the filename. The frontend is a single HTML page with prompt inputs and image display.

**Tech Stack:** Rust, tiny_http, ureq (blocking HTTP client), serde_json, ComfyUI (Python, GPU inference)

**Files (3 source files):**
- `src/comfyui.rs` — ComfyUI client: build workflow, submit, poll, download image
- `src/frontend.rs` — HTML/CSS/JS as a const string
- `src/main.rs` — server setup + route dispatch

---

### Task 1: Install ComfyUI and download an SD 1.5 model

**Files:** None (system setup)

- [ ] **Step 1: Clone ComfyUI**

```bash
git clone https://github.com/comfyanonymous/ComfyUI.git ~/ComfyUI
```

- [ ] **Step 2: Create Python venv and install PyTorch**

```bash
cd ~/ComfyUI
python3 -m venv venv
source venv/bin/activate
pip install torch torchvision torchaudio --index-url https://download.pytorch.org/whl/cu121
pip install -r requirements.txt
```

- [ ] **Step 3: Download SD 1.5 checkpoint**

Download `v1-5-pruned-emaonly.safetensors` (~4GB) from:
https://huggingface.co/runwayml/stable-diffusion-v1-5/resolve/main/v1-5-pruned-emaonly.safetensors

Place it at `~/ComfyUI/models/checkpoints/v1-5-pruned-emaonly.safetensors`

```bash
mkdir -p ~/ComfyUI/models/checkpoints
wget -O ~/ComfyUI/models/checkpoints/v1-5-pruned-emaonly.safetensors \
  https://huggingface.co/runwayml/stable-diffusion-v1-5/resolve/main/v1-5-pruned-emaonly.safetensors
```

- [ ] **Step 4: Start ComfyUI and verify**

```bash
cd ~/ComfyUI
source venv/bin/activate
python main.py --listen 0.0.0.0 --port 8188
```

Visit `http://localhost:8188` — the default ComfyUI web UI should load, confirming it's working.

---

### Task 2: Update Cargo.toml with new dependencies

**Files:**
- Modify: `Cargo.toml`

- [ ] **Step 1: Add serde, serde_json, and ureq**

Replace the existing `Cargo.toml` content:

```toml
[package]
name = "hello_rust"
version = "0.1.0"
edition = "2021"

[dependencies]
tiny_http = "0.12"
ureq = "2"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
```

- [ ] **Step 2: Build to verify dependencies resolve**

```bash
cargo build
```

Expected: dependencies compile without errors.

- [ ] **Step 3: Commit**

```bash
git add Cargo.toml Cargo.lock
git commit -m "build: add ureq, serde, serde_json dependencies"
```

---

### Task 3: Create ComfyUI client module

**Files:**
- Create: `src/comfyui.rs`

- [ ] **Step 1: Write src/comfyui.rs**

```rust
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct ComfyUIClient {
    base_url: String,
}

impl ComfyUIClient {
    pub fn new(base_url: &str) -> Self {
        Self {
            base_url: base_url.to_string(),
        }
    }

    pub fn generate(
        &self,
        prompt: &str,
        negative_prompt: &str,
        steps: u32,
        width: u32,
        height: u32,
        checkpoint: &str,
    ) -> Result<String, String> {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();

        let workflow = self.build_workflow(prompt, negative_prompt, steps, width, height, checkpoint, seed);

        let body = json!({ "prompt": workflow });
        let resp: Value = ureq::post(&format!("{}/prompt", self.base_url))
            .set("Content-Type", "application/json")
            .send_json(&body)
            .map_err(|e| format!("ComfyUI unreachable: {}", e))?
            .into_json()
            .map_err(|e| format!("Bad response: {}", e))?;

        let prompt_id = resp["prompt_id"]
            .as_str()
            .ok_or("No prompt_id in response")?
            .to_string();

        self.poll_until_done(&prompt_id)
    }

    fn poll_until_done(&self, prompt_id: &str) -> Result<String, String> {
        for _ in 0..120 {
            std::thread::sleep(std::time::Duration::from_secs(1));

            let history: Value =
                ureq::get(&format!("{}/history/{}", self.base_url, prompt_id))
                    .call()
                    .map_err(|e| format!("History fetch failed: {}", e))?
                    .into_json()
                    .map_err(|e| format!("Bad history response: {}", e))?;

            if let Some(outputs) = history[prompt_id]["outputs"].as_object() {
                for (_node_id, output) in outputs {
                    if let Some(images) = output["images"].as_array() {
                        if let Some(img) = images.first() {
                            let filename = img["filename"]
                                .as_str()
                                .unwrap_or("unknown.png");
                            let subfolder = img["subfolder"].as_str().unwrap_or("");
                            let img_type = img["type"].as_str().unwrap_or("output");

                            let url = if subfolder.is_empty() {
                                format!(
                                    "{}/view?filename={}&type={}",
                                    self.base_url, filename, img_type
                                )
                            } else {
                                format!(
                                    "{}/view?filename={}&subfolder={}&type={}",
                                    self.base_url, filename, subfolder, img_type
                                )
                            };

                            let img_bytes = ureq::get(&url)
                                .call()
                                .map_err(|e| format!("Image fetch failed: {}", e))?;

                            let local_path = format!("output/{}", filename);
                            let mut reader = img_bytes.into_reader();
                            let mut file = std::fs::File::create(&local_path)
                                .map_err(|e| format!("Cannot create {}: {}", local_path, e))?;
                            std::io::copy(&mut reader, &mut file)
                                .map_err(|e| format!("Cannot save image: {}", e))?;

                            return Ok(filename.to_string());
                        }
                    }
                }
            }
        }
        Err("Timeout waiting for image generation".to_string())
    }

    pub fn list_checkpoints(&self, comfyui_path: &str) -> Result<Vec<String>, String> {
        let dir = PathBuf::from(comfyui_path).join("models/checkpoints");
        let mut models = Vec::new();
        let entries = std::fs::read_dir(&dir)
            .map_err(|_| format!("Cannot read checkpoints dir: {}", dir.display()))?;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".safetensors") || name.ends_with(".ckpt") {
                models.push(name);
            }
        }
        Ok(models)
    }

    fn build_workflow(
        &self,
        prompt: &str,
        negative_prompt: &str,
        steps: u32,
        width: u32,
        height: u32,
        checkpoint: &str,
        seed: u64,
    ) -> Value {
        json!({
            "1": {
                "class_type": "CheckpointLoaderSimple",
                "inputs": { "ckpt_name": checkpoint }
            },
            "2": {
                "class_type": "CLIPTextEncode",
                "inputs": { "text": prompt, "clip": ["1", 1] }
            },
            "3": {
                "class_type": "CLIPTextEncode",
                "inputs": { "text": negative_prompt, "clip": ["1", 1] }
            },
            "4": {
                "class_type": "EmptyLatentImage",
                "inputs": { "width": width, "height": height, "batch_size": 1 }
            },
            "5": {
                "class_type": "KSampler",
                "inputs": {
                    "seed": seed,
                    "steps": steps,
                    "cfg": 7.0,
                    "sampler_name": "euler",
                    "scheduler": "normal",
                    "denoise": 1.0,
                    "model": ["1", 0],
                    "positive": ["2", 0],
                    "negative": ["3", 0],
                    "latent_image": ["4", 0]
                }
            },
            "6": {
                "class_type": "VAEDecode",
                "inputs": { "samples": ["5", 0], "vae": ["1", 2] }
            },
            "7": {
                "class_type": "SaveImage",
                "inputs": { "filename_prefix": "sd_gen", "images": ["6", 0] }
            }
        })
    }
}
```

- [ ] **Step 2: Build to verify module compiles**

```bash
cargo build
```

Expected: compiles without errors.

- [ ] **Step 3: Commit**

```bash
git add src/comfyui.rs
git commit -m "feat: add ComfyUI API client module"
```

---

### Task 4: Create frontend HTML module

**Files:**
- Create: `src/frontend.rs`

- [ ] **Step 1: Write src/frontend.rs**

```rust
pub const PAGE: &str = r##"<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>SD Image Generator</title>
<style>
* { box-sizing: border-box; margin: 0; padding: 0; }
body { font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; background: #0f0f0f; color: #e0e0e0; min-height: 100vh; }
.container { max-width: 800px; margin: 0 auto; padding: 20px; }
h1 { text-align: center; margin-bottom: 24px; font-size: 1.8rem; color: #fff; }
.form-group { margin-bottom: 16px; }
label { display: block; margin-bottom: 6px; font-size: 0.9rem; color: #aaa; }
textarea, input[type="text"], select { width: 100%; padding: 10px 12px; border: 1px solid #333; border-radius: 8px; background: #1a1a1a; color: #e0e0e0; font-size: 0.95rem; resize: vertical; }
textarea:focus, input:focus, select:focus { outline: none; border-color: #6c5ce7; }
.row { display: flex; gap: 12px; }
.row > div { flex: 1; }
input[type="range"] { width: 100%; accent-color: #6c5ce7; }
.btn { width: 100%; padding: 12px; border: none; border-radius: 8px; background: #6c5ce7; color: #fff; font-size: 1rem; cursor: pointer; transition: background 0.2s; }
.btn:hover { background: #5a4bd1; }
.btn:disabled { background: #444; cursor: not-allowed; }
#spinner { display: none; text-align: center; margin: 16px 0; }
.spinner-icon { display: inline-block; width: 32px; height: 32px; border: 3px solid #333; border-top-color: #6c5ce7; border-radius: 50%; animation: spin 0.8s linear infinite; }
@keyframes spin { to { transform: rotate(360deg); } }
#result { margin-top: 24px; text-align: center; }
#result img { max-width: 100%; border-radius: 8px; border: 1px solid #333; }
#error { display: none; margin-top: 16px; padding: 12px; background: #3d1111; border: 1px solid #6b2020; border-radius: 8px; color: #ff6b6b; }
#history { margin-top: 32px; }
#history h2 { font-size: 1.1rem; margin-bottom: 12px; color: #aaa; }
#history .thumbnails { display: flex; gap: 8px; flex-wrap: wrap; }
#history img { width: 120px; height: 120px; object-fit: cover; border-radius: 6px; cursor: pointer; border: 2px solid transparent; transition: border-color 0.2s; }
#history img:hover { border-color: #6c5ce7; }
#step-value, #size-value { color: #aaa; font-size: 0.85rem; margin-left: 4px; }
</style>
</head>
<body>
<div class="container">
<h1>Stable Diffusion</h1>
<div class="form-group">
  <label>正向提示词</label>
  <textarea id="prompt" rows="3" placeholder="A beautiful landscape, mountain lake at sunset, high quality, detailed"></textarea>
</div>
<div class="form-group">
  <label>反向提示词</label>
  <input type="text" id="negative" placeholder="ugly, blurry, low quality, distorted" value="ugly, blurry, low quality, distorted">
</div>
<div class="row">
  <div class="form-group">
    <label>步数 <span id="step-value">20</span></label>
    <input type="range" id="steps" min="1" max="50" value="20" oninput="document.getElementById('step-value').textContent=this.value">
  </div>
  <div class="form-group">
    <label>尺寸</label>
    <select id="size">
      <option value="512x512">512 x 512</option>
      <option value="768x768" selected>768 x 768</option>
      <option value="1024x1024">1024 x 1024</option>
      <option value="512x768">512 x 768 (竖版)</option>
      <option value="768x512">768 x 512 (横版)</option>
    </select>
  </div>
</div>
<button class="btn" id="generate" onclick="generate()">生成图片</button>
<div id="spinner"><div class="spinner-icon"></div><p style="margin-top:8px;color:#aaa">生成中...</p></div>
<div id="error"></div>
<div id="result"></div>
<div id="history"><h2>历史记录</h2><div class="thumbnails"></div></div>
</div>
<script>
async function generate() {
  const btn = document.getElementById('generate');
  const spinner = document.getElementById('spinner');
  const errorDiv = document.getElementById('error');
  const resultDiv = document.getElementById('result');
  const sizeVal = document.getElementById('size').value;
  const [width, height] = sizeVal.split('x').map(Number);

  btn.disabled = true;
  spinner.style.display = 'block';
  errorDiv.style.display = 'none';
  resultDiv.innerHTML = '';

  try {
    const resp = await fetch('/api/generate', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        prompt: document.getElementById('prompt').value,
        negative_prompt: document.getElementById('negative').value,
        steps: parseInt(document.getElementById('steps').value),
        width: width,
        height: height
      })
    });
    const data = await resp.json();
    if (!resp.ok) throw new Error(data.error || 'Unknown error');
    const imgUrl = '/api/image?name=' + encodeURIComponent(data.filename);
    resultDiv.innerHTML = '<img src="' + imgUrl + '" alt="Generated image">';
    addToHistory(imgUrl);
  } catch (e) {
    errorDiv.textContent = 'Error: ' + e.message;
    errorDiv.style.display = 'block';
  } finally {
    btn.disabled = false;
    spinner.style.display = 'none';
  }
}

var historyImages = [];
function addToHistory(url) {
  historyImages.unshift(url);
  if (historyImages.length > 20) historyImages.pop();
  var container = document.querySelector('#history .thumbnails');
  container.innerHTML = '';
  historyImages.forEach(function(u) {
    var img = document.createElement('img');
    img.src = u;
    img.onclick = function() {
      document.getElementById('result').innerHTML = '<img src="' + u + '" alt="Generated image">';
    };
    container.appendChild(img);
  });
}
</script>
</body>
</html>
"##;
```

- [ ] **Step 2: Build to verify syntax**

```bash
cargo build
```

Expected: compiles without errors.

- [ ] **Step 3: Commit**

```bash
git add src/frontend.rs
git commit -m "feat: add frontend HTML page"
```

---

### Task 5: Rewrite main.rs with routes

**Files:**
- Modify: `src/main.rs`

- [ ] **Step 1: Write src/main.rs**

```rust
mod comfyui;
mod frontend;

use comfyui::ComfyUIClient;
use serde::Deserialize;
use std::fs;
use tiny_http::{Header, Method, Response};

const COMFYUI_URL: &str = "http://127.0.0.1:8188";
const COMFYUI_PATH: &str = "/home/zyf/ComfyUI";
const DEFAULT_CHECKPOINT: &str = "v1-5-pruned-emaonly.safetensors";

#[derive(Deserialize)]
struct GenerateRequest {
    prompt: String,
    #[serde(default = "default_negative")]
    negative_prompt: String,
    #[serde(default = "default_steps")]
    steps: u32,
    #[serde(default = "default_width")]
    width: u32,
    #[serde(default = "default_height")]
    height: u32,
}

fn default_negative() -> String {
    "ugly, blurry, low quality, distorted".to_string()
}
fn default_steps() -> u32 { 20 }
fn default_width() -> u32 { 768 }
fn default_height() -> u32 { 768 }

fn main() {
    let _ = fs::create_dir_all("output");
    let comfyui = ComfyUIClient::new(COMFYUI_URL);
    let server = tiny_http::Server::http("0.0.0.0:8080").expect("Cannot start server");
    println!("Server: http://0.0.0.0:8080");
    println!("ComfyUI: {}", COMFYUI_URL);

    for mut request in server.incoming_requests() {
        println!("{} {}", request.method(), request.url());
        let response = handle(&mut request, &comfyui);
        if let Err(e) = request.respond(response) {
            eprintln!("Response error: {}", e);
        }
    }
}

fn handle(request: &mut tiny_http::Request, comfyui: &ComfyUIClient) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    match (request.method(), request.url()) {
        (&Method::Get, "/") => html_response(200, frontend::PAGE.to_string()),

        (&Method::Post, "/api/generate") => {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                return json_response(400, r#"{"error":"Bad request body"}"#);
            }
            let req: GenerateRequest = match serde_json::from_str(&body) {
                Ok(r) => r,
                Err(e) => return json_response(400, &format!(r#"{{"error":"{}"}}"#, e)),
            };
            match comfyui.generate(
                &req.prompt,
                &req.negative_prompt,
                req.steps,
                req.width,
                req.height,
                DEFAULT_CHECKPOINT,
            ) {
                Ok(filename) => {
                    json_response(200, &format!(r#"{{"filename":"{}"}}"#, filename))
                }
                Err(e) => json_response(503, &format!(r#"{{"error":"{}"}}"#, e)),
            }
        }

        (&Method::Get, url) if url.starts_with("/api/image") => {
            let name = extract_query_param(url, "name").unwrap_or("unknown.png");
            let path = format!("output/{}", name);
            match fs::read(&path) {
                Ok(bytes) => {
                    let header = Header::from_bytes(&b"Content-Type"[..], &b"image/png"[..]).unwrap();
                    Response::from_data(bytes)
                        .with_status_code(200)
                        .with_header(header)
                }
                Err(_) => json_response(404, r#"{"error":"image not found"}"#),
            }
        }

        (&Method::Get, "/api/models") => {
            match comfyui.list_checkpoints(COMFYUI_PATH) {
                Ok(models) => {
                    let json = serde_json::to_string(&models).unwrap_or_default();
                    json_response(200, &json)
                }
                Err(e) => json_response(500, &format!(r#"{{"error":"{}"}}"#, e)),
            }
        }

        _ => html_response(404, "<h1>404 Not Found</h1>".to_string()),
    }
}

fn html_response(status: u16, body: String) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    let header = Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap();
    Response::from_string(body)
        .with_status_code(status)
        .with_header(header)
}

fn json_response(status: u16, body: &str) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    let header = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap();
    Response::from_string(body.to_string())
        .with_status_code(status)
        .with_header(header)
}

fn extract_query_param<'a>(url: &'a str, key: &str) -> Option<&'a str> {
    let query = url.split('?').nth(1)?;
    for pair in query.split('&') {
        let mut parts = pair.splitn(2, '=');
        let k = parts.next()?;
        let v = parts.next()?;
        if k == key {
            return Some(v);
        }
    }
    None
}
```

- [ ] **Step 2: Build**

```bash
cargo build
```

Expected: compiles without errors.

- [ ] **Step 3: Commit**

```bash
git add src/main.rs
git commit -m "feat: add generate/image routes with ComfyUI integration"
```

---

### Task 6: Update .gitignore and create output directory

**Files:**
- Create: `output/.gitkeep`
- Modify: `.gitignore`

- [ ] **Step 1: Create output directory with .gitkeep**

```bash
mkdir -p output && touch output/.gitkeep
```

- [ ] **Step 2: Update .gitignore**

Read current `.gitignore`, then ensure it contains:

```
target/
output/*.png
```

Edit with:

```bash
echo "target/" > .gitignore && echo "output/*.png" >> .gitignore
```

- [ ] **Step 3: Commit**

```bash
git add output/.gitkeep .gitignore
git commit -m "chore: gitignore generated images, keep output dir"
```

---

### Task 7: Integration test — full flow

- [ ] **Step 1: Start ComfyUI in background**

```bash
cd ~/ComfyUI && source venv/bin/activate && python main.py --listen 0.0.0.0 --port 8188 &
```

Wait for ComfyUI to finish loading (check log for "To see the GUI go to: http://0.0.0.0:8188").

- [ ] **Step 2: Start Rust server**

```bash
cd /home/zyf/Code/Rust-exp/hello_rust && cargo run &
```

Visit `http://localhost:8080` — the frontend page should load.

- [ ] **Step 3: Test generate via curl**

```bash
curl -X POST http://localhost:8080/api/generate \
  -H "Content-Type: application/json" \
  -d '{"prompt":"a cat sitting on a chair", "steps":10, "width":512, "height":512}'
```

Expected: JSON response with `{"filename":"sd_gen_00001_.png"}` (after ~10-20 seconds on 3090).

- [ ] **Step 4: Fetch the generated image**

```bash
curl -o test.png http://localhost:8080/api/image?name=sd_gen_00001_.png
file test.png
```

Expected: `test.png: PNG image data, 512 x 512, ...`

- [ ] **Step 5: Kill background processes**

```bash
kill %1  # ComfyUI
kill %2  # Rust server
```

---

### File Tree (after implementation)

```
.
├── Cargo.toml
├── Cargo.lock
├── output/
│   └── .gitkeep           (sd_gen_*.png files gitignored)
├── src/
│   ├── main.rs
│   ├── comfyui.rs
│   └── frontend.rs
└── docs/
    └── superpowers/
        ├── specs/2026-06-14-sd-web-server-design.md
        └── plans/2026-06-14-sd-web-server-plan.md
```
