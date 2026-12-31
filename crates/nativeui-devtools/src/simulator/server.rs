//! Petit serveur HTTP local, avec la seule bibliothèque standard.
//!
//! La page reçoit les changements par un flux (`text/event-stream`) et envoie
//! les événements par `POST`. Tout est sous un chemin tiré au hasard : un site
//! ouvert dans le même navigateur ne peut ni lire ni piloter l'application.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use nativeui_backend_android::protocol;
use nativeui_platform::StandardIcon;

use super::font;

/// Ce que le serveur envoie au thread de l'interface.
pub enum Request {
    /// Une page vient de s'ouvrir : lui répondre par ce canal.
    Opened(Sender<String>),
    /// Événements d'une page, un tableau JSON chacun.
    Events(String),
}

/// Dessins et images, lus par la page à leur changement.
pub type Blobs = Arc<Mutex<HashMap<String, Arc<Vec<u8>>>>>;

const PAGE: &str = include_str!("web/page.html");
const STYLE: &str = include_str!("web/page.css");
const SCRIPT: &str = include_str!("web/page.js");
const WIDGETS: &str = include_str!("web/widgets.js");
const FONTS: [(&str, &[u8]); 3] =
    [("inter-400.woff2", include_bytes!("web/inter-400.woff2")), ("inter-600.woff2", include_bytes!("web/inter-600.woff2")), ("inter-700.woff2", include_bytes!("web/inter-700.woff2"))];
/// Au-delà, ce n'est pas la page qui parle.
const MAX_BODY: usize = 64 << 20;

struct Shared {
    token: String,
    blobs: Blobs,
    /// Où écrire les fichiers choisis dans la page.
    files: std::path::PathBuf,
    send: Box<dyn Fn(Request) + Send + Sync>,
}

/// Ouvre le serveur sur `port` (0 : un port libre) et rend son adresse.
pub fn start(port: u16, blobs: Blobs, files: std::path::PathBuf, send: Box<dyn Fn(Request) + Send + Sync>) -> std::io::Result<(SocketAddr, String)> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
    let address = listener.local_addr()?;
    let token = crate::token();
    let url = format!("http://127.0.0.1:{}/{token}/", address.port());
    let shared = Arc::new(Shared { token, blobs, files, send });
    std::thread::Builder::new().name("nativeui-simulateur".into()).spawn(move || {
        for s in listener.incoming().flatten() {
            let shared = shared.clone();
            let _ = std::thread::Builder::new().spawn(move || {
                // Une connexion coupée par le navigateur n'est pas une erreur.
                let _ = serve(s, &shared);
            });
        }
    })?;
    Ok((address, url))
}

fn serve(stream: TcpStream, shared: &Shared) -> std::io::Result<()> {
    stream.set_nodelay(true)?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut out = stream;
    // Une connexion sert plusieurs requêtes.
    loop {
        let mut line = String::new();
        if reader.by_ref().take(8192).read_line(&mut line)? == 0 {
            return Ok(());
        }
        let mut parts = line.split_whitespace();
        let (method, path) = (parts.next().unwrap_or_default().to_string(), parts.next().unwrap_or_default().to_string());
        let mut length = 0;
        loop {
            let mut h = String::new();
            if reader.by_ref().take(16384).read_line(&mut h)? == 0 || h.trim().is_empty() {
                break;
            }
            if let Some((k, v)) = h.split_once(':') {
                if k.eq_ignore_ascii_case("content-length") {
                    length = v.trim().parse().unwrap_or(0);
                }
            }
        }
        if length > MAX_BODY {
            return Ok(());
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body)?;
        let path = path.split('?').next().unwrap_or_default();
        let Some(path) = path.strip_prefix('/').and_then(|p| p.strip_prefix(shared.token.as_str())).and_then(|p| p.strip_prefix('/')) else {
            respond(&mut out, "404 Not Found", "text/plain; charset=utf-8", "Ouvrez l'adresse complète affichée par l'application.".as_bytes())?;
            continue;
        };
        let js = "text/javascript; charset=utf-8";
        match (method.as_str(), path) {
            ("GET", "") => respond(&mut out, "200 OK", "text/html; charset=utf-8", PAGE.as_bytes())?,
            ("GET", "page.css") => respond(&mut out, "200 OK", "text/css; charset=utf-8", STYLE.as_bytes())?,
            ("GET", "page.js") => respond(&mut out, "200 OK", js, SCRIPT.as_bytes())?,
            ("GET", "widgets.js") => respond(&mut out, "200 OK", js, WIDGETS.as_bytes())?,
            ("GET", "releve.json") => respond(&mut out, "200 OK", "application/json", font::RELEVE.as_bytes())?,
            ("GET", p) if p.starts_with("inter-") => match FONTS.iter().find(|f| f.0 == p) {
                Some((_, f)) => respond(&mut out, "200 OK", "font/woff2", f)?,
                None => respond(&mut out, "404 Not Found", "text/plain", b"")?,
            },
            ("GET", "flux") => {
                let (tx, rx) = std::sync::mpsc::channel();
                (shared.send)(Request::Opened(tx));
                return stream_to(out, &rx);
            }
            ("GET", p) if p.starts_with("icone/") => match icon(&p[6..]) {
                Some(path) => respond(&mut out, "200 OK", "text/plain", path.as_bytes())?,
                None => respond(&mut out, "404 Not Found", "text/plain", b"")?,
            },
            // La version, à la fin du chemin, n'est là que pour le cache.
            ("GET", p) if p.starts_with("bloc/") => {
                let id = p[5..].split('/').next().unwrap_or_default();
                let blob = shared.blobs.lock().unwrap_or_else(|e| e.into_inner()).get(id).cloned();
                match blob {
                    Some(b) => respond(&mut out, "200 OK", "application/octet-stream", &b)?,
                    None => respond(&mut out, "404 Not Found", "text/plain", b"")?,
                }
            }
            ("POST", "evenements") => {
                (shared.send)(Request::Events(String::from_utf8_lossy(&body).into_owned()));
                respond(&mut out, "204 No Content", "text/plain", b"")?;
            }
            // iOS donne à l'application une copie du fichier choisi : ici aussi.
            ("POST", p) if p.starts_with("fichier/") => {
                let name = file_name(&p[8..]);
                std::fs::create_dir_all(&shared.files)?;
                let file = shared.files.join(name);
                std::fs::write(&file, &body)?;
                respond(&mut out, "200 OK", "text/plain; charset=utf-8", file.to_string_lossy().as_bytes())?;
            }
            _ => respond(&mut out, "404 Not Found", "text/plain", b"")?,
        }
    }
}

fn respond(out: &mut TcpStream, status: &str, kind: &str, body: &[u8]) -> std::io::Result<()> {
    let mut head = format!("HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n", body.len());
    head += "X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nCross-Origin-Resource-Policy: same-origin\r\n\r\n";
    out.write_all(head.as_bytes())?;
    out.write_all(body)
}

fn stream_to(mut out: TcpStream, rx: &Receiver<String>) -> std::io::Result<()> {
    out.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n")?;
    loop {
        match rx.recv_timeout(Duration::from_secs(5)) {
            // Un message JSON tient sur une ligne.
            Ok(m) => out.write_all(format!("data: {m}\n\n").as_bytes())?,
            // Un commentaire : révèle une page fermée.
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => out.write_all(b":\n\n")?,
            Err(_) => return Ok(()),
        }
    }
}

/// Tracé SVG d'une icône, dans une boîte de 256.
fn icon(name: &str) -> Option<String> {
    StandardIcon::from_name(name).map(|i| i.bundled_path().to_string())
}

/// Dernier élément d'un nom encodé pour une adresse, sans rien qui sorte du
/// dossier.
fn file_name(encoded: &str) -> String {
    let mut bytes = Vec::new();
    let raw = encoded.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        let hex = (raw[i] == b'%').then(|| raw.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
        bytes.push(hex.unwrap_or(raw[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    let name: String = String::from_utf8_lossy(&bytes).chars().map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { '_' } else { c }).collect();
    let name = name.trim_matches(['.', ' ']);
    if name.is_empty() { "fichier".into() } else { name.into() }
}

/// Le protocole des dessins est celui d'Android : la page le relit à l'identique.
pub fn drawing(ops: &[nativeui_platform::DrawOp]) -> Vec<u8> {
    protocol::draw_ops(ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_stays_in_its_folder() {
        assert_eq!(file_name("photo%20d%27%C3%A9t%C3%A9.png"), "photo d'été.png");
        assert_eq!(file_name("..%2F..%2Fetc%2Fpasswd"), "_.._etc_passwd");
        assert_eq!(file_name(".."), "fichier");
        assert_eq!(file_name("%"), "%");
    }
}
