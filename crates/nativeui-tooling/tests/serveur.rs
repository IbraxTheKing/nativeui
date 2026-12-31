//! `nativeui-tools lsp` vu par un éditeur : le vrai programme, par ses flux.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{json, Value};

struct Client {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    id: i64,
}

impl Client {
    fn start() -> Client {
        let mut child = Command::new(env!("CARGO_BIN_EXE_nativeui-tools")).arg("lsp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let (input, output) = (child.stdin.take().unwrap(), BufReader::new(child.stdout.take().unwrap()));
        let mut c = Client { child, input, output, id: 0 };
        let r = c.request("initialize", json!({"capabilities": {}}));
        assert_eq!(r["result"]["capabilities"]["textDocumentSync"]["change"], 1);
        c.notify("initialized", json!({}));
        c
    }
    fn write(&mut self, v: Value) {
        let body = v.to_string();
        write!(self.input, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    }
    fn notify(&mut self, method: &str, params: Value) {
        self.write(json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }
    fn read(&mut self) -> Value {
        let mut length = 0;
        loop {
            let mut line = String::new();
            assert!(self.output.read_line(&mut line).unwrap() > 0, "serveur arrêté");
            match line.trim().strip_prefix("Content-Length: ") {
                Some(n) => length = n.parse().unwrap(),
                None if line.trim().is_empty() => break,
                None => {}
            }
        }
        let mut body = vec![0; length];
        self.output.read_exact(&mut body).unwrap();
        serde_json::from_slice(&body).unwrap()
    }
    fn request(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        let id = self.id;
        self.write(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        loop {
            let v = self.read();
            if v["id"] == id {
                return v;
            }
        }
    }
    fn diagnostics(&mut self) -> Vec<String> {
        loop {
            let v = self.read();
            if v["method"] == "textDocument/publishDiagnostics" {
                return v["params"]["diagnostics"].as_array().unwrap().iter().map(|d| d["code"].as_str().unwrap().to_string()).collect();
            }
        }
    }
}

const URI: &str = "file:///nulle-part/a.nuiv";

fn open(c: &mut Client, uri: &str, text: &str) {
    c.notify("textDocument/didOpen", json!({"textDocument": {"uri": uri, "languageId": "nuiv", "version": 1, "text": text}}));
}

#[test]
fn a_view_is_checked_read_and_edited() {
    let mut c = Client::start();
    let doc = json!({"uri": URI});
    open(&mut c, URI, "<VBox>\n  <Lable/>\n</VBox>");
    assert_eq!(c.diagnostics(), ["unknown-element"]);
    let text = "<VBox>\n  <Label id=\"é\">Un</Label>\n</VBox>";
    c.notify("textDocument/didChange", json!({"textDocument": {"uri": URI, "version": 2}, "contentChanges": [{"text": text}]}));
    assert!(c.diagnostics().is_empty());

    let view = c.request("nativeui/view", json!({"textDocument": doc}));
    assert_eq!((&view["result"]["version"], &view["result"]["root"]["children"][0]["id"]), (&json!(2), &json!("é")));
    let p = c.request("nativeui/properties", json!({"textDocument": doc, "path": [0]}));
    assert_eq!(p["result"]["component"]["name"], "Label");

    let edit = json!({"op": "setText", "path": [0], "text": "Deux"});
    let r = c.request("nativeui/edit", json!({"textDocument": doc, "version": 2, "edit": edit}));
    assert_eq!(r["result"]["edits"], json!([{"range": {"start": {"line": 1, "character": 16}, "end": {"line": 1, "character": 18}}, "newText": "Deux"}]));
    // Le code a changé entre-temps : rien n'est écrasé.
    let r = c.request("nativeui/edit", json!({"textDocument": doc, "version": 1, "edit": edit}));
    assert_eq!(r["error"]["code"], -32801);

    let h = c.request("textDocument/hover", json!({"textDocument": doc, "position": {"line": 1, "character": 4}}));
    assert!(h["result"]["contents"]["value"].as_str().unwrap().contains("<Label>"));
    let s = c.request("textDocument/documentSymbol", json!({"textDocument": doc}));
    assert_eq!(s["result"][0]["children"][0]["name"], "Label");
    assert_eq!(c.request("textDocument/rename", json!({}))["error"]["code"], -32601);
    assert_eq!(c.request("textDocument/hover", json!({"textDocument": {"uri": "file:///x"}}))["error"]["code"], -32602);

    // Aperçu : le geste s'applique à la dernière image, puis la vue est redessinée.
    let text = "<CheckBox on:change=\"keep\">Oui</CheckBox>";
    c.notify("textDocument/didChange", json!({"textDocument": {"uri": URI, "version": 3}, "contentChanges": [{"text": text}]}));
    c.diagnostics();
    let preview = |extra: Value| {
        let mut p = json!({"textDocument": doc, "profile": "iphone", "styles": ["CheckBox { margin: 100; }"]});
        p.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        p
    };
    let r = c.request("nativeui/preview", preview(json!({})));
    assert_eq!((&r["result"]["version"], &r["result"]["fidelity"], &r["result"]["scene"]["width"]), (&json!(3), &json!("simulated"), &json!(402.0)));
    c.request("nativeui/preview", preview(json!({"input": {"type": "down", "x": 110, "y": 120}})));
    let r = c.request("nativeui/preview", preview(json!({"input": {"type": "up", "x": 110, "y": 120}})));
    assert_eq!(r["result"]["events"], json!([{"path": [], "element": "CheckBox", "event": "change", "handler": "keep", "value": "true"}]));
    assert_eq!(c.request("nativeui/preview", preview(json!({"profile": "x"})))["error"]["code"], -32602);
    assert_eq!(c.request("nativeui/preview", preview(json!({"input": {"type": "down"}})))["error"]["code"], -32602);
    assert!(c.request("nativeui/profiles", json!({}))["result"]["profiles"].as_array().unwrap().len() >= 7);

    c.request("shutdown", Value::Null);
    c.notify("exit", Value::Null);
    assert!(c.child.wait().unwrap().success());
}

#[test]
fn components_of_the_project_are_known() {
    let dir = std::env::temp_dir().join(format!("nativeui-lsp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::create_dir_all(dir.join("fausse/src")).unwrap();
    // Une crate « nativeui » vide suffit à Cargo, sans réseau.
    std::fs::write(dir.join("fausse/Cargo.toml"), "[package]\nname = \"nativeui\"\nversion = \"9.8.7\"\nedition = \"2021\"\n").unwrap();
    std::fs::write(dir.join("fausse/src/lib.rs"), "").unwrap();
    let cargo = "[package]\nname = \"essai\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[package.metadata.nativeui]\ncomponents = \"c.json\"\n\n[dependencies]\nnativeui = { path = \"fausse\" }\n";
    std::fs::write(dir.join("Cargo.toml"), cargo).unwrap();
    std::fs::write(dir.join("src/main.rs"), "fn main() {}\n").unwrap();
    std::fs::write(dir.join("c.json"), r#"{"formatVersion": 1, "components": [{"name": "Rating"}]}"#).unwrap();
    let slashes = dir.display().to_string().replace('\\', "/");
    let uri = format!("file://{}{slashes}/a.nuiv", if slashes.starts_with('/') { "" } else { "/" });

    let mut c = Client::start();
    let r = c.request("nativeui/project", json!({"uri": uri}));
    assert_eq!(r["result"]["project"]["nativeui"], "9.8.7", "{r}");
    assert_eq!(r["result"]["project"]["modules"][0]["components"], json!(["Rating"]));
    open(&mut c, &uri, "<VBox><Rating/><Gauge/></VBox>");
    assert_eq!(c.diagnostics(), ["unknown-element"]);
    // Le fichier de composants change : la vue est revue.
    std::fs::write(dir.join("c.json"), r#"{"formatVersion": 1, "components": [{"name": "Rating"}, {"name": "Gauge"}]}"#).unwrap();
    c.notify("textDocument/didSave", json!({"textDocument": {"uri": uri.replace("a.nuiv", "c.json")}}));
    assert!(c.diagnostics().is_empty());
    drop(c.input);
    c.child.wait().unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}
