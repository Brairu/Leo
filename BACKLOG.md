# BACKLOG — Leo v2 (Rust Nativo Local)

- **R01 (Concluído):** Setup do projeto Rust (`Cargo.toml`, MSVC, `tiny-skia`, `ab_glyph`, `rusqlite`, `windows-sys`).
- **R02 (Concluído):** Núcleo cognitivo puro (`SNN`, `PAD`, `GOAP`, `CFG`, `PersonalityGenome`, `CognitiveEngine`), privacidade (`PrivacyGuard`, `redact_text`, `categorize_activity`) e persistência (`MemoryDb` SQLite WAL).
- **R03 (Concluído):** Porte 1:1 do avatar canônico de `Partes avulsas/leo/body/avatar.py` em `tiny-skia` (10 poses, 24 garras, 4 rodas, pálpebras recortadas, decorações, balão).
- **R04 (Concluído):** Host nativo Windows (`UpdateLayeredWindow`, 60/15 FPS, física de gravidade/quique, patrulha, System Tray, Chat nativo, menu de contexto, hotkeys globais).
- **R05 (Concluído):** Suíte de testes (`cargo test`), validação visual (`docs/screenshots/leo_rust_emocoes.png`), remoção do modo cliente-servidor e build release (`target/release/leo.exe`).
