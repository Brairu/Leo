# Arquitetura — Leo v2 (Rust Nativo Local)

Aplicação desktop 100% local em Rust, compilada em executável único (`leo.exe`), sem servidor HTTP/WebSocket.

## 1. Estrutura de Pastas

```text
Leo remake/
├── Cargo.toml                  Manifesto Rust (binário `leo` + lib `leo`)
├── AGENTS.md                   Constituição do projeto
├── DESIGN.md                   Tokens visuais
├── README.md                   Como compilar, testar e usar
├── BACKLOG.md                  Histórico e entregas
├── STATE.json                  Estado atual do projeto
├── src/
│   ├── main.rs                 Entrypoint nativo Windows (`leo.exe`)
│   ├── lib.rs                  Módulos públicos da biblioteca
│   ├── brain/                  Núcleo cognitivo puro (sem Win32)
│   │   ├── snn.rs              SNN 470 neurônios (120/250/100) + STDP + elegibilidade
│   │   ├── pad.rs              Modelo PAD homeostático + 7 emoções + histerese 1,5 s
│   │   ├── goap.rs             Planejador GOAP determinístico com busca BFS
│   │   ├── cfg.rs              Gerador de fala offline em português
│   │   ├── genome.rs           PersonalityGenome (4 genes + cooldown 60 s)
│   │   └── engine.rs           CognitiveEngine integrando SNN + PAD + GOAP + CFG + Genome
│   ├── perception/             Privacidade e categorização (sem Win32)
│   │   ├── privacy.rs          PrivacyGuard, Luhn, redact_text (LGPD)
│   │   └── window.rs           categorize_activity (sem título bruto)
│   ├── storage/                Persistência local SQLite
│   │   └── db.rs               MemoryDb (`rusqlite` bundled, WAL)
│   ├── avatar/                 Renderizador vetorial 2D (`tiny-skia` + `ab_glyph`)
│   │   ├── renderer.rs         LeoAvatar 1:1 de `Partes avulsas/leo/body/avatar.py`
│   │   └── bubble.rs           Balão de pensamento flutuante
│   └── desktop/                Host nativo Windows
│       └── win32.rs            Janela layered, tray, chat, balão, menu e hotkeys
├── tests/
│   └── leo_tests.rs            Suíte completa de testes unitários e geração de preview
├── docs/
│   ├── ARCHITECTURE.md         Este arquivo
│   ├── UI_SPEC.md              Poses, física e interações do avatar
│   └── screenshots/            Capturas de validação visual (`leo_rust_emocoes.png`)
├── Leo Antigo/                 Referência histórica (somente leitura)
└── Partes avulsas/             Referência histórica (somente leitura)
```

## 2. Persistência

- Banco SQLite em `%LOCALAPPDATA%\LeoOrganism\leo-rs\leo.db` com `WAL`, `synchronous = NORMAL`, `busy_timeout = 5000`.
- Tabelas: `meta`, `genome` (singleton `id = 1`), `episodic`.
- Toda memória passa por `redact_text()` antes do `INSERT`.
