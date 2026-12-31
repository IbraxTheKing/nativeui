//! Relie l'entrée et la sortie standard à l'inspecteur d'une application en
//! marche (`NATIVEUI_INSPECT`) : un éditeur lui parle comme à un serveur de
//! langage, sans ouvrir de connexion lui-même.

use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};

/// Présente le jeton d'`address` (`hôte:port/jeton`), puis recopie les
/// messages dans les deux sens jusqu'à la fin de l'un des deux.
pub fn run(address: &str, mut input: impl Read + Send + 'static, mut output: impl Write) -> Result<(), String> {
    let (host, token) = address.split_once('/').ok_or("adresse attendue : hôte:port/jeton, telle que l'application l'écrit")?;
    let mut stream = TcpStream::connect(host).map_err(|e| format!("{host} : {e}"))?;
    let hello = serde_json::json!({"jsonrpc": "2.0", "id": "hello", "method": "hello", "params": {"token": token}}).to_string();
    let fail = |e: io::Error| format!("{host} : {e}");
    write!(stream, "Content-Length: {}\r\n\r\n{hello}", hello.len()).map_err(fail)?;
    let mut to = stream.try_clone().map_err(fail)?;
    std::thread::spawn(move || {
        let _ = io::copy(&mut input, &mut to);
        let _ = to.shutdown(Shutdown::Both);
    });
    // Sans tampon : l'éditeur attend chaque message.
    let mut block = vec![0; 64 << 10];
    let mut said = false;
    loop {
        match stream.read(&mut block) {
            Ok(0) => break,
            Ok(n) => {
                said = true;
                output.write_all(&block[..n]).and_then(|()| output.flush()).map_err(|e| e.to_string())?;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    if said { Ok(()) } else { Err("l'application a refusé la connexion : jeton périmé ?".into()) }
}
