use super::MermaidThemeId;
use super::parser::MermaidBlock;
use flate2::read::GzDecoder;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use tungstenite::Message;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderedMermaid {
    pub id: String,
    pub file_name: String,
    pub width: u32,
    pub height: u32,
    pub print_width_percent: u8,
}

#[derive(Clone, Debug)]
pub struct MermaidRenderOutput {
    pub rendered: HashMap<String, RenderedMermaid>,
    pub warnings: Vec<String>,
}

pub fn print_width_percent(width: u32, height: u32) -> u8 {
    if width == 0 {
        return 100;
    }
    let ratio = height as f64 / width as f64;
    if ratio > 1.05 {
        62
    } else if ratio > 0.8 {
        78
    } else {
        100
    }
}

pub fn theme_variables(theme: MermaidThemeId) -> Value {
    match theme {
        MermaidThemeId::FormalBlue => json!({
            "fontFamily": "\"Noto Sans CJK SC\", \"Microsoft YaHei\", sans-serif",
            "fontSize": "15px",
            "primaryColor": "#eef3f9",
            "primaryBorderColor": "#1f4e79",
            "primaryTextColor": "#1a1a1a",
            "secondaryColor": "#f4f7fa",
            "secondaryBorderColor": "#9fb3c8",
            "tertiaryColor": "#ffffff",
            "tertiaryBorderColor": "#9fb3c8",
            "lineColor": "#5b6b7c",
            "textColor": "#1a1a1a",
            "edgeLabelBackground": "#ffffff",
            "clusterBkg": "#f7f9fb",
            "clusterBorder": "#9fb3c8"
        }),
        MermaidThemeId::ModernIndigo => json!({
            "fontFamily": "\"Microsoft YaHei\", \"Segoe UI\", sans-serif",
            "fontSize": "15px",
            "primaryColor": "#eff6ff",
            "primaryBorderColor": "#1d4ed8",
            "primaryTextColor": "#0f172a",
            "secondaryColor": "#f8fafc",
            "secondaryBorderColor": "#94a3b8",
            "tertiaryColor": "#ffffff",
            "tertiaryBorderColor": "#cbd5e1",
            "lineColor": "#475569",
            "textColor": "#0f172a",
            "edgeLabelBackground": "#ffffff",
            "clusterBkg": "#f8fafc",
            "clusterBorder": "#cbd5e1"
        }),
        MermaidThemeId::ClaudeWarm => json!({
            "fontFamily": "\"Microsoft YaHei\", \"Segoe UI\", sans-serif",
            "fontSize": "15px",
            "primaryColor": "#f4efe6",
            "primaryBorderColor": "#c96a4b",
            "primaryTextColor": "#1a1918",
            "secondaryColor": "#faf9f5",
            "secondaryBorderColor": "#b8b0a2",
            "tertiaryColor": "#ffffff",
            "tertiaryBorderColor": "#d6cfc3",
            "lineColor": "#6b665e",
            "textColor": "#1a1918",
            "edgeLabelBackground": "#faf9f5",
            "clusterBkg": "#f5f2ea",
            "clusterBorder": "#d6cfc3"
        }),
        MermaidThemeId::CleanSlate => json!({
            "fontFamily": "\"Microsoft YaHei\", \"Segoe UI\", sans-serif",
            "fontSize": "14px",
            "primaryColor": "#eef3f2",
            "primaryBorderColor": "#3a6b68",
            "primaryTextColor": "#171c1b",
            "secondaryColor": "#fafaf7",
            "secondaryBorderColor": "#b8c4c0",
            "tertiaryColor": "#ffffff",
            "tertiaryBorderColor": "#d5ddd9",
            "lineColor": "#5c6865",
            "textColor": "#171c1b",
            "edgeLabelBackground": "#fafaf7",
            "clusterBkg": "#f2f4f2",
            "clusterBorder": "#d2dad6"
        }),
    }
}

const EMBEDDED_MERMAID_GZ: &[u8] = include_bytes!("../../assets/mermaid/mermaid.min.js.gz");

pub fn load_mermaid_script() -> Result<String, String> {
    let mut candidates = Vec::new();
    if let Some(env_path) = std::env::var_os("PAPERSAIL_MERMAID_JS") {
        candidates.push(PathBuf::from(env_path));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        candidates.push(exe_dir.join("tools").join("mermaid.min.js.gz"));
        candidates.push(
            crate::update::install_root(exe_dir)
                .join("tools")
                .join("mermaid.min.js.gz"),
        );
    }
    if let Ok(data_dir) = crate::preferences::data_dir() {
        candidates.push(data_dir.join("tools").join("mermaid.min.js.gz"));
    }
    candidates.push(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("mermaid")
            .join("mermaid.min.js.gz"),
    );

    for path in candidates {
        if !path.is_file() {
            continue;
        }
        let bytes = fs::read(&path).map_err(|e| e.to_string())?;
        if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("gz"))
        {
            let mut decoder = GzDecoder::new(&bytes[..]);
            let mut script = String::new();
            decoder
                .read_to_string(&mut script)
                .map_err(|e| format!("解压 mermaid.min.js.gz 失败: {e}"))?;
            return Ok(script);
        }
        return String::from_utf8(bytes).map_err(|e| e.to_string());
    }

    let mut decoder = GzDecoder::new(EMBEDDED_MERMAID_GZ);
    let mut script = String::new();
    decoder
        .read_to_string(&mut script)
        .map_err(|e| format!("解压内置 mermaid.min.js.gz 失败: {e}"))?;
    Ok(script)
}

pub fn resolve_browser_path(configured: &str) -> Option<PathBuf> {
    if let Some(env_path) = std::env::var_os("PAPERSAIL_MERMAID_BROWSER") {
        let p = PathBuf::from(env_path);
        if p.is_file() {
            return Some(p);
        }
    }
    let trimmed = configured.trim();
    if !trimmed.is_empty() {
        let p = PathBuf::from(trimmed);
        if p.is_file() {
            return Some(p);
        }
    }

    let mut candidates = vec![
        PathBuf::from(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"),
        PathBuf::from(r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"),
        PathBuf::from(r"C:\Program Files\Google\Chrome\Application\chrome.exe"),
    ];
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let base = PathBuf::from(local);
        candidates.push(base.join(r"Microsoft\Edge\Application\msedge.exe"));
        candidates.push(base.join(r"Google\Chrome\Application\chrome.exe"));
    }

    candidates.into_iter().find(|p| p.is_file())
}

struct BrowserGuard {
    child: Child,
    _profile_dir: tempfile::TempDir,
}

impl Drop for BrowserGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct ActiveCdpSession {
    socket: tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<TcpStream>>,
    next_id: u64,
    scale: u8,
    theme: Option<MermaidThemeId>,
    render_seq: u64,
    // Keep `_guard` after `socket` so WebSocket closes before child kill & profile cleanup.
    _guard: BrowserGuard,
}

impl Drop for ActiveCdpSession {
    fn drop(&mut self) {
        let _ = self.socket.close(None);
    }
}

impl ActiveCdpSession {
    fn start(
        browser: &Path,
        mermaid_script: &str,
        scale: u8,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        let profile_dir = tempfile::Builder::new()
            .prefix("ps-mmd-")
            .tempdir()
            .map_err(|e| e.to_string())?;

        let mut cmd = Command::new(browser);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.args([
            "--headless=new",
            "--disable-gpu",
            "--no-sandbox",
            "--disable-extensions",
            "--disable-background-networking",
            "--no-first-run",
            "--no-default-browser-check",
            "--remote-debugging-port=0",
        ])
        .arg(format!("--user-data-dir={}", profile_dir.path().display()))
        .arg("about:blank")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

        let mut child = cmd.spawn().map_err(|e| format!("启动浏览器失败: {e}"))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| "无法读取浏览器调试端口输出。".to_string())?;
        let guard = BrowserGuard {
            child,
            _profile_dir: profile_dir,
        };

        let port = read_devtools_port(stderr, cancel)?;
        let ws_url = fetch_page_ws_url(port, cancel)?;
        let (mut socket, _) = tungstenite::connect(&ws_url).map_err(|e| {
            crate::tr_format!(
                "连接 CDP WebSocket 失败: {}",
                "Failed to connect to CDP WebSocket: {}",
                e
            )
        })?;
        if let tungstenite::stream::MaybeTlsStream::Plain(stream) = socket.get_mut() {
            let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
            let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
        }

        let init_timeout = Duration::from_secs(10);
        let mut next_id = 1u64;
        cdp_call(
            &mut socket,
            &mut next_id,
            "Page.enable",
            json!({}),
            cancel,
            init_timeout,
        )?;
        cdp_call(
            &mut socket,
            &mut next_id,
            "Runtime.enable",
            json!({}),
            cancel,
            init_timeout,
        )?;
        cdp_call(
            &mut socket,
            &mut next_id,
            "Emulation.setDeviceMetricsOverride",
            json!({
                "width": 1600,
                "height": 1200,
                "deviceScaleFactor": scale,
                "mobile": false
            }),
            cancel,
            init_timeout,
        )?;

        let frame_tree = cdp_call(
            &mut socket,
            &mut next_id,
            "Page.getFrameTree",
            json!({}),
            cancel,
            init_timeout,
        )?;
        let frame_id = frame_tree["frameTree"]["frame"]["id"]
            .as_str()
            .ok_or_else(|| {
                crate::tr_format!(
                    "无法获取页面 Frame ID。",
                    "Could not get browser page Frame ID."
                )
            })?
            .to_string();

        let html = "<!doctype html><html><head><meta charset=\"utf-8\"></head><body style=\"margin:0;padding:0;background:#fff;\"><div id=\"c\"></div></body></html>";
        cdp_call(
            &mut socket,
            &mut next_id,
            "Page.setDocumentContent",
            json!({ "frameId": frame_id, "html": html }),
            cancel,
            init_timeout,
        )?;

        cdp_eval(
            &mut socket,
            &mut next_id,
            &format!("{mermaid_script}\n;true;"),
            false,
            cancel,
            init_timeout,
        )?;

        Ok(Self {
            socket,
            next_id,
            scale,
            theme: None,
            render_seq: 0,
            _guard: guard,
        })
    }

    fn render_blocks(
        &mut self,
        blocks: &[MermaidBlock],
        out_dir: &Path,
        theme: MermaidThemeId,
        scale: u8,
        cancel: &AtomicBool,
        output: &mut MermaidRenderOutput,
    ) -> Result<(), String> {
        let op_timeout = Duration::from_secs(25);
        if self.scale != scale {
            cdp_call(
                &mut self.socket,
                &mut self.next_id,
                "Emulation.setDeviceMetricsOverride",
                json!({
                    "width": 1600,
                    "height": 1200,
                    "deviceScaleFactor": scale,
                    "mobile": false
                }),
                cancel,
                op_timeout,
            )?;
            self.scale = scale;
        }

        if self.theme != Some(theme) {
            let init_cfg = json!({
                "startOnLoad": false,
                "theme": "base",
                "securityLevel": "loose",
                "themeVariables": theme_variables(theme),
                "flowchart": {
                    "htmlLabels": true,
                    "useMaxWidth": false,
                    "curve": "basis"
                }
            });
            cdp_eval(
                &mut self.socket,
                &mut self.next_id,
                &format!("window.mermaid.initialize({init_cfg}); true;"),
                false,
                cancel,
                op_timeout,
            )?;
            self.theme = Some(theme);
        }

        for block in blocks {
            if cancel.load(Ordering::Relaxed) {
                return Err(crate::tr_format!(
                    "用户已取消转换。",
                    "Conversion cancelled by user."
                ));
            }
            self.render_seq += 1;
            let dom_id = format!("{}-{}", block.id, self.render_seq);
            let code_json = serde_json::to_string(&block.code).map_err(|e| e.to_string())?;
            let id_json = serde_json::to_string(&dom_id).map_err(|e| e.to_string())?;
            let expr = format!(
                r#"(async () => {{
  try {{
    const {{ svg }} = await window.mermaid.render({id_json}, {code_json});
    const host = document.getElementById('c');
    host.innerHTML = svg;
    const el = host.querySelector('svg');
    if (!el) return {{ error: 'missing svg element' }};
    el.removeAttribute('style');
    if (el.viewBox && el.viewBox.baseVal && el.viewBox.baseVal.width > 0) {{
      el.setAttribute('width', el.viewBox.baseVal.width);
      el.setAttribute('height', el.viewBox.baseVal.height);
    }}
    await document.fonts.ready;
    const box = el.getBoundingClientRect();
    return {{
      width: Math.max(1, Math.ceil(box.width)),
      height: Math.max(1, Math.ceil(box.height))
    }};
  }} catch (err) {{
    return {{ error: err && err.message ? err.message : String(err) }};
  }}
}})()"#
            );

            let val = cdp_eval(
                &mut self.socket,
                &mut self.next_id,
                &expr,
                true,
                cancel,
                op_timeout,
            )?;
            if let Some(err_msg) = val.get("error").and_then(|v| v.as_str()) {
                output.warnings.push(crate::tr_format!(
                    "Mermaid 图表 {} 渲染失败（已回退为代码块）：{}",
                    "Mermaid diagram {} failed to render (kept as code block): {}",
                    block.id,
                    err_msg
                ));
                continue;
            }
            let width = val.get("width").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let height = val.get("height").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            if width == 0 || height == 0 {
                output.warnings.push(crate::tr_format!(
                    "Mermaid 图表 {} 尺寸无效（已回退为代码块）。",
                    "Mermaid diagram {} has invalid size (kept as code block).",
                    block.id
                ));
                continue;
            }

            let shot = cdp_call(
                &mut self.socket,
                &mut self.next_id,
                "Page.captureScreenshot",
                json!({
                    "format": "png",
                    "clip": {
                        "x": 0,
                        "y": 0,
                        "width": width,
                        "height": height,
                        "scale": 1
                    },
                    "captureBeyondViewport": true
                }),
                cancel,
                op_timeout,
            )?;
            let b64 = shot["data"]
                .as_str()
                .ok_or_else(|| "截图响应缺少 PNG 数据。".to_string())?;
            let png_bytes = decode_base64(b64)?;
            let file_name = format!("{}.png", block.id);
            let file_path = out_dir.join(&file_name);
            fs::write(&file_path, png_bytes).map_err(|e| e.to_string())?;

            output.rendered.insert(
                block.id.clone(),
                RenderedMermaid {
                    id: block.id.clone(),
                    file_name,
                    width,
                    height,
                    print_width_percent: print_width_percent(width, height),
                },
            );
        }
        Ok(())
    }
}

pub struct MermaidSession {
    browser_path: String,
    cached_script: Option<String>,
    active: Option<ActiveCdpSession>,
}

impl MermaidSession {
    pub fn new(browser_path: String) -> Self {
        Self {
            browser_path,
            cached_script: None,
            active: None,
        }
    }

    pub fn render(
        &mut self,
        blocks: &[MermaidBlock],
        out_dir: &Path,
        theme: MermaidThemeId,
        scale: u8,
        cancel: &AtomicBool,
    ) -> MermaidRenderOutput {
        let mut output = MermaidRenderOutput {
            rendered: HashMap::new(),
            warnings: Vec::new(),
        };
        if blocks.is_empty() {
            return output;
        }
        if cancel.load(Ordering::Relaxed) {
            output.warnings.push(crate::tr_format!(
                "Mermaid 渲染已取消。",
                "Mermaid rendering cancelled."
            ));
            return output;
        }
        if let Err(e) = fs::create_dir_all(out_dir) {
            output.warnings.push(crate::tr_format!(
                "无法创建 Mermaid 输出目录: {}",
                "Cannot create Mermaid output directory: {}",
                e
            ));
            return output;
        }

        let scale = scale.clamp(1, 4);
        if self.active.is_none() {
            let Some(browser) = resolve_browser_path(&self.browser_path) else {
                output.warnings.push(crate::tr_format!(
                    "未检测到 Edge 或 Chrome 浏览器，Mermaid 图表将保留为代码块。",
                    "Edge or Chrome browser not found; Mermaid diagrams were kept as code blocks."
                ));
                return output;
            };
            if self.cached_script.is_none() {
                match load_mermaid_script() {
                    Ok(s) => self.cached_script = Some(s),
                    Err(e) => {
                        output.warnings.push(crate::tr_format!(
                            "{} Mermaid 图表将保留为代码块。",
                            "{} Mermaid diagrams were kept as code blocks.",
                            e
                        ));
                        return output;
                    }
                }
            }
            let script = self.cached_script.as_deref().unwrap_or("");
            match ActiveCdpSession::start(&browser, script, scale, cancel) {
                Ok(session) => self.active = Some(session),
                Err(e) => {
                    output.warnings.push(crate::tr_format!(
                        "Mermaid 离屏渲染失败（已降级为代码块）：{}",
                        "Mermaid headless rendering failed (kept as code block): {}",
                        e
                    ));
                    return output;
                }
            }
        }

        if let Some(session) = self.active.as_mut()
            && let Err(e) =
                session.render_blocks(blocks, out_dir, theme, scale, cancel, &mut output)
        {
            self.active = None;
            output.warnings.push(crate::tr_format!(
                "Mermaid 离屏渲染失败（已降级为代码块）：{}",
                "Mermaid headless rendering failed (kept as code block): {}",
                e
            ));
        }
        output
    }
}

pub fn render_mermaid_diagrams(
    blocks: &[MermaidBlock],
    out_dir: &Path,
    theme: MermaidThemeId,
    scale: u8,
    browser_path: &str,
    cancel: &AtomicBool,
) -> MermaidRenderOutput {
    let mut session = MermaidSession::new(browser_path.to_string());
    session.render(blocks, out_dir, theme, scale, cancel)
}

fn read_devtools_port(
    stderr: std::process::ChildStderr,
    cancel: &AtomicBool,
) -> Result<u16, String> {
    let (tx, rx) = mpsc::channel::<Result<u16, String>>();
    std::thread::spawn(move || {
        let reader = BufReader::new(stderr);
        for line in reader.lines() {
            let Ok(line) = line else {
                break;
            };
            if let Some(idx) = line.find("ws://127.0.0.1:") {
                let rest = &line[idx + "ws://127.0.0.1:".len()..];
                let port_str: String = rest.chars().take_while(char::is_ascii_digit).collect();
                if let Ok(port) = port_str.parse::<u16>() {
                    let _ = tx.send(Ok(port));
                    return;
                }
            }
        }
        let _ = tx.send(Err("浏览器未输出 DevTools 调试端口。".into()));
    });

    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("用户已取消转换。".into());
        }
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(res) => return res,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if Instant::now() >= deadline {
                    return Err("等待无头浏览器启动超时。".into());
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err("无头浏览器意外退出。".into());
            }
        }
    }
}

fn http_request_local(method: &str, port: u16, path: &str) -> Result<String, String> {
    let mut stream =
        TcpStream::connect(("127.0.0.1", port)).map_err(|e| format!("连接本地 CDP 失败: {e}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|e| e.to_string())?;
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| e.to_string())?;

    let mut raw = Vec::new();
    let mut buf = [0u8; 4096];
    let header_end;
    loop {
        let n = stream.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            header_end = raw.windows(4).position(|w| w == b"\r\n\r\n");
            break;
        }
        raw.extend_from_slice(&buf[..n]);
        if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            header_end = Some(pos);
            break;
        }
    }

    let pos = header_end.ok_or_else(|| "无效的本地 HTTP 响应。".to_string())?;
    let headers = String::from_utf8_lossy(&raw[..pos]);
    let content_len = headers.lines().find_map(|line| {
        let (k, v) = line.split_once(':')?;
        k.trim()
            .eq_ignore_ascii_case("content-length")
            .then(|| v.trim().parse::<usize>().ok())
            .flatten()
    });

    let body_start = pos + 4;
    if let Some(len) = content_len {
        while raw.len() < body_start + len {
            let n = stream.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            raw.extend_from_slice(&buf[..n]);
        }
        let end = (body_start + len).min(raw.len());
        return Ok(String::from_utf8_lossy(&raw[body_start..end]).into_owned());
    }

    loop {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => raw.extend_from_slice(&buf[..n]),
            Err(_) => break,
        }
    }
    Ok(String::from_utf8_lossy(&raw[body_start..]).into_owned())
}

fn fetch_page_ws_url(port: u16, cancel: &AtomicBool) -> Result<String, String> {
    let mut last_err = String::new();
    for _ in 0..30 {
        if cancel.load(Ordering::Relaxed) {
            return Err("用户已取消转换。".into());
        }
        match http_request_local("GET", port, "/json/list") {
            Ok(body) => {
                if let Ok(Value::Array(items)) = serde_json::from_str::<Value>(&body) {
                    for item in items {
                        if item.get("type").and_then(|v| v.as_str()) == Some("page")
                            && let Some(ws) =
                                item.get("webSocketDebuggerUrl").and_then(|v| v.as_str())
                        {
                            return Ok(ws.to_string());
                        }
                    }
                }
            }
            Err(e) => last_err = e,
        }
        if let Ok(body) = http_request_local("PUT", port, "/json/new?about:blank")
            && let Ok(item) = serde_json::from_str::<Value>(&body)
            && let Some(ws) = item.get("webSocketDebuggerUrl").and_then(|v| v.as_str())
        {
            return Ok(ws.to_string());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err(if last_err.is_empty() {
        "未能获取无头浏览器页面调试地址。".into()
    } else {
        format!("未能获取无头浏览器页面调试地址: {last_err}")
    })
}

fn cdp_call(
    socket: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<TcpStream>>,
    next_id: &mut u64,
    method: &str,
    params: Value,
    cancel: &AtomicBool,
    timeout: Duration,
) -> Result<Value, String> {
    let id = *next_id;
    *next_id += 1;
    let payload = json!({ "id": id, "method": method, "params": params });
    socket
        .send(Message::Text(payload.to_string().into()))
        .map_err(|e| {
            crate::tr_format!("发送 CDP 请求失败: {}", "Failed to send CDP request: {}", e)
        })?;

    let deadline = Instant::now() + timeout;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(crate::tr_format!(
                "用户已取消转换。",
                "Conversion cancelled by user."
            ));
        }
        if Instant::now() >= deadline {
            return Err(crate::tr_format!(
                "等待 CDP {} 响应超时。",
                "Timed out waiting for CDP {}.",
                method
            ));
        }
        let msg = match socket.read() {
            Ok(msg) => msg,
            Err(tungstenite::Error::Io(ref e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                continue;
            }
            Err(e) => {
                return Err(crate::tr_format!(
                    "读取 CDP 响应失败: {}",
                    "Failed to read CDP response: {}",
                    e
                ));
            }
        };
        let text = match msg {
            Message::Text(t) => t,
            Message::Close(_) => {
                return Err(crate::tr_format!(
                    "CDP 连接已关闭。",
                    "CDP connection closed."
                ));
            }
            _ => continue,
        };
        let Ok(val) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        if val.get("id").and_then(|v| v.as_u64()) != Some(id) {
            continue;
        }
        if let Some(err) = val.get("error") {
            return Err(format!("CDP {method} error: {err}"));
        }
        return Ok(val.get("result").cloned().unwrap_or(Value::Null));
    }
}

fn cdp_eval(
    socket: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<TcpStream>>,
    next_id: &mut u64,
    expression: &str,
    await_promise: bool,
    cancel: &AtomicBool,
    timeout: Duration,
) -> Result<Value, String> {
    let res = cdp_call(
        socket,
        next_id,
        "Runtime.evaluate",
        json!({
            "expression": expression,
            "awaitPromise": await_promise,
            "returnByValue": true
        }),
        cancel,
        timeout,
    )?;
    if let Some(details) = res.get("exceptionDetails") {
        return Err(crate::tr_format!(
            "JS 执行异常: {}",
            "JavaScript evaluation error: {}",
            details
        ));
    }
    Ok(res["result"]["value"].clone())
}

pub fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !clean.len().is_multiple_of(4) {
        return Err("无效的 Base64 数据长度。".into());
    }
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    let (chunks, _) = clean.as_chunks::<4>();
    for chunk in chunks {
        let a = val(chunk[0]).ok_or_else(|| "无效的 Base64 字符。".to_string())?;
        let b = val(chunk[1]).ok_or_else(|| "无效的 Base64 字符。".to_string())?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = val(chunk[2]).ok_or_else(|| "无效的 Base64 字符。".to_string())?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3]).ok_or_else(|| "无效的 Base64 字符。".to_string())?;
                out.push((c << 6) | d);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_print_width_by_aspect_ratio() {
        assert_eq!(print_width_percent(531, 1004), 62);
        assert_eq!(print_width_percent(500, 450), 78);
        assert_eq!(print_width_percent(1304, 432), 100);
        assert_eq!(print_width_percent(0, 100), 100);
    }

    #[test]
    fn decodes_base64_cleanly() {
        assert_eq!(decode_base64("SGVsbG8=").unwrap(), b"Hello");
        assert_eq!(decode_base64("YWJj").unwrap(), b"abc");
        assert!(decode_base64("bad").is_err());
    }

    #[test]
    fn loads_bundled_mermaid_js_gz() {
        let script = load_mermaid_script().unwrap();
        assert!(script.len() > 100_000);
        assert!(script.contains("mermaid"));
    }

    #[test]
    fn degrades_gracefully_when_browser_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let blocks = vec![MermaidBlock {
            id: "mmd-1".into(),
            code: "graph TD; A-->B;".into(),
        }];
        let cancel = AtomicBool::new(false);
        let out = render_mermaid_diagrams(
            &blocks,
            tmp.path(),
            MermaidThemeId::FormalBlue,
            2,
            r"Z:\nonexistent\browser.exe",
            &cancel,
        );
        // Only assert graceful degradation if no system browser is found OR warnings handle it
        if resolve_browser_path("").is_none() {
            assert!(out.rendered.is_empty());
            assert!(!out.warnings.is_empty());
        }
    }
}
