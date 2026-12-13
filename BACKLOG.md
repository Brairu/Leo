# BACKLOG — Leo (Rust Nativo Local)

- **R01 (Concluído):** Setup do projeto Rust (`Cargo.toml`, MSVC, `tiny-skia`, `ab_glyph`, `rusqlite`, `windows-sys`).
- **R02 (Concluído):** Núcleo cognitivo puro (`SNN`, `PAD`, `GOAP`, `CFG`, `PersonalityGenome`, `CognitiveEngine`), privacidade (`PrivacyGuard`, `redact_text`, `categorize_activity`) e persistência (`MemoryDb` SQLite WAL).
- **R03 (Concluído):** Porte 1:1 do avatar canônico de `Partes avulsas/leo/body/avatar.py` em `tiny-skia` (10 poses, 24 garras, 4 rodas, pálpebras recortadas, decorações, balão).
- **R04 (Concluído):** Host nativo Windows (`UpdateLayeredWindow`, 60/15 FPS, física de gravidade/quique, patrulha, System Tray, Chat nativo, menu de contexto, hotkeys globais).
- **R05 (Concluído):** Suíte de testes (`cargo test`), validação visual (`docs/screenshots/leo_rust_emocoes.png`) e build release (`target/release/leo.exe`).
- **R06 (Concluído):** Painel Monitor Neural (SNN 470 neurônios, Ollama + GGUF, Visão/OCR configurável, Casa de produção autônoma e Logs).
- **F1–F4 Nível Fácil (Concluído):** Envio por `Enter` + feedback `Bom (+)` / `Ruim (-)` com STDP, persistência binária de pesos SNN (`snn_weights`), extrator de fatos semânticos PT-BR (`facts`/`preferences`), ocultação automática em tela cheia e giro divertido com scroll do mouse.
- **M1–M4 Nível Médio (Concluído):** Pouso e patrulha sobre barras de título de janelas reais, integração com mídia do Windows via SMTC (`Windows.Media.Control`) + pulso rítmico, detector de blocos de texto 8×8 + Atenção 6D + Set-of-Mark (SoM) + detector de anomalias, busca híbrida `FTS5` + PolarMem (`HAS`/`NOT_HAS`) + Grafo de Mundo (`world_edges`) + consolidação no sono.
- **C1–C3 Nível Complexo (Concluído):** Molas Squash & Stretch + antena FABRIK + pool de partículas + Bolinha Física desktop (`LeoBolinhaWindowClass`), RL Double-DQN compacto em CPU (`8->16->16->5`) + Rede Bayesiana de disponibilidade, Assistente Seguro no Windows com confirmação explícita (`MessageBoxW`) e suíte autônoma de QA Win32 (`scripts/qa_ui_driver.ps1`).
