use std::io::{self, BufRead, Read, Write};
use std::path::Path;

use etui_markup::{Registry, lower_with_bindings, parse, Bindings};

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("check") => {
            let mut ok = true;
            for path in args {
                if !check_file(Path::new(&path)) { ok = false; }
            }
            if !ok { std::process::exit(1); }
        }
        Some("lsp") => {
            if let Err(e) = run_lsp() { eprintln!("lsp error: {e}"); std::process::exit(1); }
        }
        Some("tokens") => {
            let path = args.next().unwrap_or_default();
            if path.is_empty() { eprintln!("usage: etui-tools tokens <tokens.json>"); std::process::exit(2); }
            if let Err(e) = import_tokens(Path::new(&path)) { eprintln!("tokens error: {e}"); std::process::exit(1); }
        }
        Some("help") | Some("-h") | Some("--help") | None => {
            eprintln!("etui-tools\n\nCommands:\n  check <file.etui>...   Parse/lower and report diagnostics\n  lsp                    Minimal LSP server (stdio, diagnostics + completion)\n  tokens <tokens.json>   Import simple design tokens JSON -> Theme TOML\n");
        }
        Some(other) => { eprintln!("unknown command: {other}"); std::process::exit(2); }
    }
}

fn check_file(path: &Path) -> bool {
    let src = match std::fs::read_to_string(path) { Ok(s) => s, Err(e) => { eprintln!("{}: {e}", path.display()); return false; } };
    let parsed = parse(&src);
    let lowered = lower_with_bindings(&parsed.document, &Registry::builtin(), &Bindings::new());
    let mut ok = true;
    for err in parsed.errors.iter().chain(lowered.errors.iter()) {
        let (line, col) = err.line_column(&src);
        eprintln!("{}:{}:{}: {}", path.display(), line, col, err.message);
        ok = false;
    }
    if ok { println!("{}: ok", path.display()); }
    ok
}

fn import_tokens(path: &Path) -> io::Result<()> {
    let src = std::fs::read_to_string(path)?;
    let v: serde_json::Value = serde_json::from_str(&src).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let get = |k: &str, def: &str| -> String {
        v.get(k).and_then(|x| x.as_str()).unwrap_or(def).to_string()
    };
    let num = |k: &str, def: f32| -> f32 {
        v.get(k).and_then(|x| x.as_f64()).map(|n| n as f32).unwrap_or(def)
    };
    println!("[theme]");
    println!("background = \"{}\"", get("background", "#F3F4F6"));
    println!("surface = \"{}\"", get("surface", "#FFFFFF"));
    println!("text = \"{}\"", get("text", "#1F2937"));
    println!("muted_text = \"{}\"", get("muted_text", "#6B7280"));
    println!("accent = \"{}\"", get("accent", "#2563EB"));
    println!("accent_text = \"{}\"", get("accent_text", "#FFFFFF"));
    println!("border = \"{}\"", get("border", "#D1D5DB"));
    println!("font_size = {}", num("font_size", 14.0));
    println!("line_height = {}", num("line_height", 20.0));
    println!("spacing = {}", num("spacing", 8.0));
    println!("radius = {}", num("radius", 4.0));
    Ok(())
}

fn run_lsp() -> io::Result<()> {
    let stdin = io::stdin();
    let mut stdin = stdin.lock();
    let stdout = io::stdout();
    let mut stdout = stdout.lock();
    loop {
        let Some(msg) = read_message(&mut stdin)? else { return Ok(()); };
        if let Some(resp) = handle_lsp(msg, &mut stdout)? { write_message(&mut stdout, &resp)?; }
    }
}

fn read_message<R: BufRead>(r: &mut R) -> io::Result<Option<serde_json::Value>> {
    let mut content_length: Option<usize> = None;
    loop {
        let mut line = String::new();
        let n = r.read_line(&mut line)?;
        if n == 0 { return Ok(None); }
        let line_trim = line.trim_end_matches(['\r', '\n']);
        if line_trim.is_empty() { break; }
        if let Some(v) = line_trim.strip_prefix("Content-Length:") { content_length = v.trim().parse::<usize>().ok(); }
    }
    let Some(len) = content_length else { return Ok(None); };
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    let v = serde_json::from_slice(&buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok(Some(v))
}

fn write_message<W: Write>(w: &mut W, v: &serde_json::Value) -> io::Result<()> {
    let body = serde_json::to_vec(v).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    write!(w, "Content-Length: {}\r\n\r\n", body.len())?;
    w.write_all(&body)?;
    w.flush()
}

fn handle_lsp(msg: serde_json::Value, stdout: &mut impl Write) -> io::Result<Option<serde_json::Value>> {
    let method = msg.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let id = msg.get("id").cloned();
    match method {
        "initialize" => Ok(Some(serde_json::json!({
            "jsonrpc": "2.0", "id": id,
            "result": {
                "capabilities": {
                    "textDocumentSync": 1,
                    "completionProvider": {"triggerCharacters": ["<", " ", "@"]}
                },
                "serverInfo": {"name": "etui-tools", "version": env!("CARGO_PKG_VERSION")}
            }
        }))),
        "initialized" => Ok(None),
        "shutdown" => Ok(Some(serde_json::json!({"jsonrpc":"2.0","id":id,"result":null}))),
        "exit" => std::process::exit(0),
        "textDocument/didOpen" => {
            if let Some(td) = msg.get("params").and_then(|p| p.get("textDocument")) {
                let uri = td.get("uri").and_then(|v| v.as_str()).unwrap_or("");
                let text = td.get("text").and_then(|v| v.as_str()).unwrap_or("");
                publish_diagnostics(stdout, uri, text)?;
            }
            Ok(None)
        }
        "textDocument/didChange" => {
            let uri = msg.pointer("/params/textDocument/uri").and_then(|v| v.as_str()).unwrap_or("");
            let text = msg.pointer("/params/contentChanges/0/text").and_then(|v| v.as_str()).unwrap_or("");
            publish_diagnostics(stdout, uri, text)?;
            Ok(None)
        }
        "textDocument/didSave" => {
            let uri = msg.pointer("/params/textDocument/uri").and_then(|v| v.as_str()).unwrap_or("");
            if let Some(text) = msg.pointer("/params/text").and_then(|v| v.as_str()) { publish_diagnostics(stdout, uri, text)?; }
            Ok(None)
        }
        "textDocument/completion" => {
            let reg = Registry::builtin();
            let mut items: Vec<serde_json::Value> = reg.elements().iter().map(|e| {
                serde_json::json!({"label": e.name, "kind": 10, "detail": "etui element"})
            }).collect();
            // common attributes
            for a in ["text","label","value","spacing","padding","width","height","min","max","step","selected","visible","when","on-press","on-click","id","name","title","placeholder","items","orientation"] {
                items.push(serde_json::json!({"label": a, "kind": 5, "detail": "etui attribute"}));
            }
            Ok(Some(serde_json::json!({"jsonrpc":"2.0","id":id,"result": {"isIncomplete": false, "items": items}})))
        }
        _ => {
            if id.is_some() { Ok(Some(serde_json::json!({"jsonrpc":"2.0","id":id,"result":null}))) } else { Ok(None) }
        }
    }
}

fn publish_diagnostics(stdout: &mut impl Write, uri: &str, text: &str) -> io::Result<()> {
    let parsed = parse(text);
    let lowered = lower_with_bindings(&parsed.document, &Registry::builtin(), &Bindings::new());
    let mut diags = Vec::new();
    for err in parsed.errors.iter().chain(lowered.errors.iter()) {
        let (line, col) = err.line_column(text);
        diags.push(serde_json::json!({
            "range": {
                "start": {"line": line.saturating_sub(1), "character": col.saturating_sub(1)},
                "end": {"line": line.saturating_sub(1), "character": col.saturating_sub(1).saturating_add(1)}
            },
            "severity": 1, "source": "etui", "message": err.message,
        }));
    }
    let msg = serde_json::json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params": {"uri": uri, "diagnostics": diags}});
    write_message(stdout, &msg)
}