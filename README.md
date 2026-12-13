# Leo — Mascote de Desktop Nativo em Rust

Aplicação desktop 100% local para Windows (`leo.exe`), **sem servidor HTTP/WebSocket e sem navegador**.

## Recursos principais

- **Avatar 2D procedural em `tiny-skia`:** robô de esteiras com 10 poses oculares, 24 garras no perímetro real, molas *Squash & Stretch*, antena sensorial por cinemática inversa (FABRIK), pool de partículas, giro com scroll do mouse, ocultação automática em tela cheia, pouso sobre barras de título de janelas reais e **Bolinha Física** interativa.
- **Monitor Neural (`Clique direito > Abrir Monitor Neural`):**
  - **SNN ao vivo (470 neurônios):** 120 entradas, 250 interneurônios e 100 saídas com STDP assimétrico, traços de elegibilidade ligados aos botões `Bom (+)` / `Ruim (-)` do Chat e persistência binária de pesos no SQLite.
  - **IA local, RL e Rede Bayesiana:** Ollama (`num_gpu: 0`) ou pasta de arquivos `.gguf` com fallback CFG offline, agente Double-DQN compacto em CPU (`8->16->16->5`) e Rede Bayesiana para estimar foco, frustração e disponibilidade antes de falas espontâneas.
  - **Visão, Atenção 6D & OCR (`Windows.Media.Ocr`):** detecção de blocos de texto, ancoragem Set-of-Mark (`#1..#6`), curiosidade ativa por erro de predição, detecção de anomalias na tela e redação LGPD (`PrivacyGuard`, opt-in pausado por padrão).
  - **Memória verificável e sono:** busca híbrida SQLite `FTS5` (BM25), PolarMem (`HAS`/`NOT_HAS`), Grafo de Mundo (`world_edges`), extração de fatos em português e consolidação automática durante o sono.
  - **Casa & Assistente Seguro:** produção autônoma de arquivos `.txt`, `.md` e `.py` no tédio, além de resumo, organização de pasta e abertura de apps autorizados mediante confirmação explícita.
  - **Mídia do Windows (SMTC):** detecção de reprodução via `Windows.Media.Control` com reação rítmica sutil e controles Play/Pause/Próxima.
  - **Logs em tempo real:** filtráveis por categoria e gravados com redação automática em `%LOCALAPPDATA%\LeoOrganism\leo-rs\leo.log` (ou `LEO_DATA_DIR`).

## Como compilar e executar

```powershell
cargo run --release
```

Ou execute diretamente o binário compilado em `target\release\leo.exe`.

## Testes e verificação

```powershell
cargo test
cargo clippy --all-targets
powershell -ExecutionPolicy Bypass -File scripts/qa_ui_driver.ps1 -ExePath target\release\leo.exe -TestChatFeedback -TestPerch -TestBall -TestRestartPersistence
```
