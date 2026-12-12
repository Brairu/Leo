//! Suporte configurável a IA local: Ollama, pasta de modelos `.gguf` e fallback CFG.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LlmBackendKind {
    #[default]
    OfflineCfg,
    Ollama,
    GgufFolder,
}

impl LlmBackendKind {
    pub fn label(self) -> &'static str {
        match self {
            LlmBackendKind::OfflineCfg => "Offline (CFG)",
            LlmBackendKind::Ollama => "Ollama (HTTP local)",
            LlmBackendKind::GgufFolder => "Pasta GGUF local",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfig {
    pub backend: LlmBackendKind,
    pub ollama_url: String,
    pub ollama_model: String,
    pub gguf_dir: String,
    pub gguf_file: String,
    pub llama_cli_path: String,
    pub timeout_secs: u64,
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            backend: LlmBackendKind::OfflineCfg,
            ollama_url: "http://127.0.0.1:11434".to_string(),
            ollama_model: String::new(),
            gguf_dir: default_gguf_dir(),
            gguf_file: String::new(),
            llama_cli_path: String::new(),
            timeout_secs: 90,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LlmResponse {
    pub text: String,
    pub source: String,
    pub elapsed_ms: u64,
    pub used_fallback: bool,
    pub error: Option<String>,
}

/// Detecta pasta padrão de modelos GGUF caso exista localmente (`Leo Antigo/models`).
pub fn default_gguf_dir() -> String {
    let candidate = Path::new("Leo Antigo").join("models");
    if candidate.is_dir() {
        return candidate.to_string_lossy().into_owned();
    }
    String::new()
}

/// Consulta modelos disponíveis no servidor Ollama local (`GET /api/tags`).
pub fn list_ollama_models(base_url: &str) -> Result<Vec<String>, String> {
    let base = base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err("URL do Ollama vazia".to_string());
    }
    let url = format!("{base}/api/tags");
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(3))
        .build();
    let resp = agent
        .get(&url)
        .call()
        .map_err(|e| format!("Falha ao conectar em {url}: {e}"))?;
    let json: Value = resp
        .into_json()
        .map_err(|e| format!("Resposta JSON inválida do Ollama: {e}"))?;

    let mut models = Vec::new();
    if let Some(arr) = json.get("models").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(name) = item.get("name").and_then(|v| v.as_str()) {
                models.push(name.to_string());
            }
        }
    }
    models.sort();
    Ok(models)
}

/// Varre uma pasta (profundidade até 2) por arquivos `.gguf`.
pub fn scan_gguf_models(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    scan_gguf_rec(dir, 0, &mut found);
    found.sort();
    found
}

fn scan_gguf_rec(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 2 || !dir.is_dir() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_gguf_rec(&path, depth + 1, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("gguf"))
        {
            out.push(path);
        }
    }
}

/// Executa geração com o backend configurado (`Ollama` ou `GgufFolder`).
pub fn generate_reply(config: &LlmConfig, prompt: &str) -> Result<LlmResponse, String> {
    let start = Instant::now();
    match config.backend {
        LlmBackendKind::OfflineCfg => Err("Modo Offline (CFG) selecionado".to_string()),
        LlmBackendKind::Ollama => {
            let model = config.ollama_model.trim();
            if model.is_empty() {
                return Err("Nenhum modelo Ollama selecionado".to_string());
            }
            let base = config.ollama_url.trim().trim_end_matches('/');
            let url = format!("{base}/api/generate");
            let body = serde_json::json!({
                "model": model,
                "prompt": prompt,
                "stream": false,
                "options": {
                    "num_gpu": 0,
                    "num_ctx": 2048,
                    "num_predict": 260,
                    "temperature": 0.7
                }
            });
            let agent = ureq::AgentBuilder::new()
                .timeout(Duration::from_secs(config.timeout_secs.max(10)))
                .build();
            let resp = agent
                .post(&url)
                .send_json(body)
                .map_err(|e| format!("Erro Ollama ({model}): {e}"))?;
            let json: Value = resp
                .into_json()
                .map_err(|e| format!("JSON inválido do Ollama: {e}"))?;
            let text = json
                .get("response")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if text.is_empty() {
                return Err("Ollama retornou resposta vazia".to_string());
            }
            Ok(LlmResponse {
                text,
                source: format!("Ollama ({model})"),
                elapsed_ms: start.elapsed().as_millis() as u64,
                used_fallback: false,
                error: None,
            })
        }
        LlmBackendKind::GgufFolder => {
            let gguf_path = resolve_gguf_path(config)?;
            let text = run_gguf_inference(&gguf_path, &config.llama_cli_path, prompt)?;
            let name = gguf_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("modelo.gguf");
            Ok(LlmResponse {
                text,
                source: format!("GGUF ({name})"),
                elapsed_ms: start.elapsed().as_millis() as u64,
                used_fallback: false,
                error: None,
            })
        }
    }
}

fn resolve_gguf_path(config: &LlmConfig) -> Result<PathBuf, String> {
    let raw = config.gguf_file.trim();
    if raw.is_empty() {
        return Err("Nenhum arquivo .gguf selecionado".to_string());
    }
    let direct = PathBuf::from(raw);
    if direct.is_file() {
        return Ok(direct);
    }
    let joined = Path::new(config.gguf_dir.trim()).join(raw);
    if joined.is_file() {
        return Ok(joined);
    }
    Err(format!("Arquivo GGUF não encontrado: {raw}"))
}

fn find_llama_cli(configured: &str) -> Option<PathBuf> {
    let trimmed = configured.trim();
    if !trimmed.is_empty() {
        let p = PathBuf::from(trimmed);
        if p.is_file() {
            return Some(p);
        }
    }
    for candidate in &["llama-cli.exe", "llama.exe", "llama-cli"] {
        if let Ok(status) = new_hidden_cmd(candidate).arg("--version").output() {
            if status.status.success() {
                return Some(PathBuf::from(candidate));
            }
        }
    }
    None
}

fn find_python_with_llama_cpp() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from(r".venv\Scripts\python.exe"),
        PathBuf::from("python.exe"),
        PathBuf::from("python"),
    ];
    for py in candidates {
        if py.to_string_lossy().contains('\\') && !py.is_file() {
            continue;
        }
        if let Ok(out) = new_hidden_cmd(&py)
            .args(["-c", "import llama_cpp"])
            .output()
        {
            if out.status.success() {
                return Some(py);
            }
        }
    }
    None
}

fn new_hidden_cmd<S: AsRef<std::ffi::OsStr>>(program: S) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn run_gguf_inference(gguf_path: &Path, llama_cli_path: &str, prompt: &str) -> Result<String, String> {
    if let Some(cli) = find_llama_cli(llama_cli_path) {
        let out = new_hidden_cmd(&cli)
            .args([
                "-m",
                &gguf_path.to_string_lossy(),
                "-p",
                prompt,
                "-n",
                "240",
                "--ctx-size",
                "2048",
                "--no-display-prompt",
            ])
            .output()
            .map_err(|e| format!("Falha ao executar llama-cli: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!("llama-cli falhou: {}", err.trim()));
        }
        let txt = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if txt.is_empty() {
            return Err("llama-cli retornou saída vazia".to_string());
        }
        return Ok(txt);
    }

    if let Some(py) = find_python_with_llama_cpp() {
        let script = r#"
import sys
from llama_cpp import Llama
model_path = sys.argv[1]
prompt = sys.stdin.read()
llm = Llama(model_path=model_path, n_ctx=2048, n_threads=4, use_mmap=True, verbose=False)
res = llm(prompt, max_tokens=240, temperature=0.7, stop=["[MENSAGEM", "\nUsuário:"])
print(res["choices"][0]["text"].strip())
"#;
        let mut child = new_hidden_cmd(&py)
            .args(["-c", script, &gguf_path.to_string_lossy()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Falha ao iniciar runtime llama_cpp: {e}"))?;

        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(prompt.as_bytes());
        }
        let out = child
            .wait_with_output()
            .map_err(|e| format!("Erro aguardando inferência GGUF: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!("Runtime GGUF falhou: {}", err.trim()));
        }
        let txt = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if txt.is_empty() {
            return Err("Runtime GGUF retornou saída vazia".to_string());
        }
        return Ok(txt);
    }

    Err("Nenhum executor GGUF encontrado (informe o caminho de llama-cli.exe ou use Ollama)".to_string())
}
