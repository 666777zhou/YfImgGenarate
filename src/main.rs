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
