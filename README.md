# Leo v2 — Mascote de Desktop Nativo em Rust

Aplicação desktop 100% local para Windows (`leo.exe`), **sem servidor e sem navegador**.

## Recursos Principais

- **Avatar 2D em `tiny-skia`:** robô de esteiras com 10 poses oculares, 24 garras no perímetro real, olhar seguindo o cursor, física de gravidade/quique e balão de pensamento.
- **Monitor Neural (`Clique direito > Abrir Monitor Neural`):**
  - **SNN ao vivo:** 470 neurônios pulsando (120 entradas ciano, 250 interneurônios dourado, 100 saídas magenta) + injetor manual de impulsos (`Carinho`, `Assustar`, `Alimentar`, `Forçar Tédio`, `Repreender`).
  - **IA Local (Ollama & Pasta GGUF):** seleção de modelos do Ollama ou arquivos `.gguf` locais (com fallback CFG offline), alimentada por contexto completo (visão/OCR, humor PAD, necessidades, genoma, memórias e chat).
  - **Visão & OCR nativo (`Windows.Media.Ocr`):** preview ao vivo do quadrado de visão, texto extraído com redação LGPD (`PrivacyGuard`), tamanho do quadrado e intervalo de troca de interesse em *ticks* configuráveis.
  - **Casa & Produção Autônoma:** escolha uma pasta onde o Leo cria arquivos `.txt`, `.md` ou `.py` sozinho quando fica entediado.
  - **Logs em tempo real:** filtráveis por categoria e gravados em `%LOCALAPPDATA%\LeoOrganism\leo-rs\leo.log`.

## Como compilar e executar

```powershell
cargo run --release
```

Ou execute diretamente o binário compilado:

```powershell
.\target\release\leo.exe
```

## Testes

```powershell
cargo test
```
