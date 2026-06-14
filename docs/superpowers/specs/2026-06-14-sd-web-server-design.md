# Stable Diffusion Web Server — Design Spec

## Overview

A Rust tiny_http server that provides a custom web frontend for Stable Diffusion image generation. ComfyUI runs as the headless inference backend, and Rust acts as the API gateway + static file server.

## Architecture

```
Browser <--HTTP--> Rust :8080 <--HTTP--> ComfyUI :8188
(frontend)         (gateway)              (SD inference)
```

- Rust server: tiny_http on port 8080, synchronous, single-threaded
- ComfyUI: Python process on port 8188, GPU inference
- No external dependencies beyond Rust crates and ComfyUI

## Components

### 1. ComfyUI Backend

- Install ComfyUI + download an SD 1.5 or SDXL checkpoint
- Run forever in background, headless mode
- Exposes `/prompt` (POST) and `/history` (GET) endpoints

### 2. Rust Server (tiny_http)

Routes:

| Method | Path | Purpose |
|--------|------|---------|
| GET | `/` | Serve frontend HTML page |
| POST | `/api/generate` | Accept prompt params, submit to ComfyUI, poll until done, return image filename |
| GET | `/api/image?name=...` | Stream generated image file |
| GET | `/api/models` | List available SD checkpoints |

New dependencies:
- `serde` / `serde_json` — JSON parsing for request/response
- `reqwest` (blocking) — HTTP client to call ComfyUI
- `uuid` — unique image filenames

### 3. Frontend (single HTML page, inline)

- Prompt textarea + negative prompt
- Steps slider (1-50, default 20)
- Width/Height select (512/768/1024)
- Generate button with loading spinner
- Image display area
- Simple generation history (thumbnails)

## Data Flow

```
1. User fills prompt, clicks Generate
2. JS POST /api/generate with JSON { prompt, negative_prompt, steps, width, height }
3. Rust builds ComfyUI workflow JSON, POSTs to ComfyUI :8188/prompt
4. ComfyUI returns { prompt_id }
5. Rust polls ComfyUI :8188/history/{prompt_id} until status = complete
6. Rust extracts output image filename, saves to local output/ dir
7. Rust returns { image_url: "/api/image?name=xxx.png" } to frontend
8. JS sets <img src> to the URL, image displays
```

## File Structure (after implementation)

```
src/
  main.rs          — server setup, routing
  comfyui.rs       — ComfyUI API client (build workflow, submit, poll)
  routes.rs        — request handlers
  frontend.rs      — HTML template (or static/index.html)
output/            — generated images (gitignored)
```

## Scope

- Single prompt → single image generation
- No ControlNet, img2img, or batch in v1
- Error handling: ComfyUI unreachable → 503, timeout → 408
