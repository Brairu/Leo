# AGENTS.md — Leo v2

> Constituição do projeto. Estas regras são inegociáveis e prevalecem sobre qualquer prompt de tarefa.
> Idioma dos documentos e dos comentários de código: **português**.

## 1. Arquitetura e Stack Fixa

- **Execução 100% local no PC:** binário nativo único (`leo.exe`), **sem servidor HTTP/WebSocket e sem PWA**.
- **Linguagem:** Rust (edition 2021, toolchain `stable-x86_64-pc-windows-msvc`).
- **Renderização 2D:** `tiny-skia` + `ab_glyph` sobre janela transparente nativa Win32 (`UpdateLayeredWindow`).
- **Persistência:** SQLite embarcado via `rusqlite` (`bundled`, WAL, `synchronous = NORMAL`, `busy_timeout = 5000`).
- **Qualidade:** `cargo test`, `cargo clippy --all-targets`, `cargo build --release`.

## 2. Fronteiras Arquiteturais

- `src/brain/`, `src/perception/` e `src/storage/` **nunca** importam `windows_sys` nem APIs Win32. Toda lógica de domínio é portável e testável sem janela gráfica.
- `src/avatar/` renderiza apenas sobre `tiny_skia::Pixmap` (fiel ao modelo canônico de `Partes avulsas/leo/body/avatar.py`).
- Todo acesso ao sistema operacional Windows (`CreateWindowExW`, `UpdateLayeredWindow`, `Shell_NotifyIconW`, `RegisterHotKey`, `GetForegroundWindow`) fica isolado em `src/desktop/win32.rs`.

## 3. Privacidade e Segurança (não negociáveis)

- Visão/leitura de janela começa **pausada** (`PrivacyGuard.vision_paused = true`, opt-in).
- `PrivacyGuard` bloqueia bancos, gerenciadores de senha, navegação anônima e mensageiros privados antes de qualquer leitura.
- Títulos de janela brutos nunca são persistidos; `redact_text` mascara CPF, CNPJ, cartões válidos (Luhn), JWT, chaves de API, e-mails e parâmetros sensíveis antes de qualquer gravação no SQLite.

## 4. Legado

- `Leo Antigo/` e `Partes avulsas/` são **referência histórica** (somente leitura): nunca editar essas pastas.
