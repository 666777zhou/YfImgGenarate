mod comfyui;

use tiny_http::{Header, Method, Response, Server};

fn main() {
    let server = Server::http("0.0.0.0:8080").expect("无法启动服务器");
    println!("HTTP 服务器监听于 http://0.0.0.0:8080");

    for mut request in server.incoming_requests() {
        println!("{} {}", request.method(), request.url());

        let (status, body) = match (request.method(), request.url()) {
            (&Method::Get, "/") => (
                200,
                "<h1>Hello, HTTP!</h1><p>Welcome to the Rust HTTP server.</p>".to_string(),
            ),
            (&Method::Get, "/hello") => (
                200,
                "<h1>Hello!</h1><p>You visited /hello.</p>".to_string(),
            ),
            (&Method::Post, "/echo") => {
                let mut body_str = String::new();
                request.as_reader().read_to_string(&mut body_str).unwrap();
                (
                    200,
                    format!(
                        "<h1>POST /echo</h1><p>Body: {}</p>",
                        body_str.trim()
                    ),
                )
            }
            _ => (404, "<h1>404</h1><p>Page not found.</p>".to_string()),
        };

        let response = Response::from_string(body)
            .with_status_code(status)
            .with_header(
                Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..])
                    .unwrap(),
            );

        if let Err(e) = request.respond(response) {
            eprintln!("发送响应时出错: {}", e);
        }
    }
}
