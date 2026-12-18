//! Built-in zero-dependency HTTP server for the interactive `gitstrata serve` studio.

use crate::analysis::{self, report_to_json};
use crate::model::{AnalysisConfig, AnalysisReport};
use crate::render::report::web_app_shell;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::thread;

struct ServerState {
    repo_path: Option<PathBuf>,
    config: AnalysisConfig,
    json_cache: RwLock<String>,
}

/// Start the interactive web dashboard on `host:port`.
pub fn serve(
    repo_path: Option<PathBuf>,
    config: AnalysisConfig,
    initial_report: AnalysisReport,
    host: &str,
    port: u16,
) -> Result<(), String> {
    let addr = format!("{host}:{port}");
    let listener =
        TcpListener::bind(&addr).map_err(|e| format!("Failed to bind to {addr}: {e}"))?;

    let state = Arc::new(ServerState {
        repo_path,
        config,
        json_cache: RwLock::new(report_to_json(&initial_report)),
    });

    println!(
        "gitstrata studio running at http://{addr}  (repo: {}, Ctrl+C to stop)",
        initial_report.summary.repo_name
    );

    for stream in listener.incoming() {
        match stream {
            Ok(conn) => {
                let st = Arc::clone(&state);
                thread::spawn(move || {
                    let _ = handle_connection(conn, &st);
                });
            }
            Err(e) => {
                eprintln!("warning: connection error: {e}");
            }
        }
    }
    Ok(())
}

fn handle_connection(mut stream: TcpStream, state: &ServerState) -> std::io::Result<()> {
    let reader = BufReader::new(stream.try_clone()?);
    let mut lines = reader.lines();
    let Some(Ok(request_line)) = lines.next() else {
        return Ok(());
    };
    // Drain request headers until blank line.
    for line in lines.by_ref() {
        match line {
            Ok(l) if l.is_empty() => break,
            Ok(_) => continue,
            Err(_) => break,
        }
    }

    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_path = parts.next().unwrap_or("/");
    let path = raw_path.split('?').next().unwrap_or("/");

    match (method, path) {
        ("GET", "/") | ("GET", "/index.html") => respond(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            web_app_shell().as_bytes(),
        ),
        ("GET", "/api/health") => respond(
            &mut stream,
            "200 OK",
            "application/json; charset=utf-8",
            br#"{"status":"ok","service":"gitstrata"}"#,
        ),
        ("GET", "/api/report") => {
            let body = state
                .json_cache
                .read()
                .map(|g| g.clone())
                .unwrap_or_else(|_| "{}".to_string());
            respond(
                &mut stream,
                "200 OK",
                "application/json; charset=utf-8",
                body.as_bytes(),
            )
        }
        ("POST", "/api/refresh") => {
            let refreshed = match &state.repo_path {
                Some(p) => analysis::analyze_repo(p, &state.config, true, None),
                None => Ok(analysis::analyze_demo(&state.config)),
            };
            match refreshed {
                Ok(report) => {
                    let json = report_to_json(&report);
                    if let Ok(mut guard) = state.json_cache.write() {
                        *guard = json.clone();
                    }
                    respond(
                        &mut stream,
                        "200 OK",
                        "application/json; charset=utf-8",
                        json.as_bytes(),
                    )
                }
                Err(err) => {
                    let escaped = err.replace('"', "\\\"");
                    let body = format!(r#"{{"error":"{escaped}"}}"#);
                    respond(
                        &mut stream,
                        "500 Internal Server Error",
                        "application/json; charset=utf-8",
                        body.as_bytes(),
                    )
                }
            }
        }
        _ => respond(
            &mut stream,
            "404 Not Found",
            "application/json; charset=utf-8",
            br#"{"error":"not found"}"#,
        ),
    }
}

fn respond(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}
