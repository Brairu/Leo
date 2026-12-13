# UI & Física Spec — Leo (Rust Nativo)

## 1. Avatar Desktop (`src/avatar/renderer.rs` e `src/avatar/effects.rs`)

Porte fiel (1:1) do robô canônico de `Partes avulsas/leo/body/avatar.py` em `tiny-skia`:

- **Dimensão:** `160×180` sobre janela transparente (`WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`), atualizada via `UpdateLayeredWindow`.
- **Cadência:** 60 FPS (16 ms) em `Active`, 15 FPS (66 ms) em `ModoCasa` / `Sleeping`.
- **Componentes:** sombra radial, esteira com **24 garras** no perímetro real + **4 rodas** com 3 raios giratórios (movidos por `moved_px` real sem patinar), chassi com LED de energia, pescoço telescópico de 2 segmentos com juntas, cabeça binocular e antena sensorial articulada por **FABRIK** de 2 segmentos.
- **10 Poses Oculares:** `Neutro`, `Feliz` (sparkles), `Curioso`, `Bravo`, `Assustado` (gota de suor), `Triste` (lágrima), `Dormindo` (Zzz), `Travesso`, `Foco` e `Carregado`, com pálpebras inclinadas/elípticas recortadas no círculo da lente e interpolação exponencial `1 - exp(-dt * 9)`.
- **Corpo Procedural & Reações:** energia < 35% abaixa pálpebras e pescoço; clique cutuca (`poke` + faíscas); carinho emite corações; aterrissagem aplica mola **Squash & Stretch**; `WM_MOUSEWHEEL` gira a cabeça suavemente; música via Windows SMTC aplica pulso rítmico sutil e notas musicais.

## 2. Interações, Física e Janelas (`src/desktop/`)

- **Clique simples / Arraste / Soltar:** cutuca ou entra em `Carregado`; ao soltar sobre a barra de título de janelas reais (quando ativado), pousa e patrulha sobre ela, caindo com gravidade quando a janela fecha/minimiza.
- **Ocultação em Tela Cheia:** oculta avatar e balão automaticamente enquanto um app ocupa 100% do monitor.
- **Bolinha Física (`src/desktop/ball_win.rs`):** janela transparente interativa (`44×44`) arremessável pelo usuário e chutada pelo Leo.
- **Chat Nativo (`LeoChatWindowClass`):** envio por `Enter` ou botão `Enviar`, além de `Carinho`, `Cutucar`, `Bom (+)` e `Ruim (-)` conectados ao STDP da SNN e ao Double-DQN.
- **Monitor Neural (`src/desktop/monitor_win.rs`):** canvas da SNN (470 neurônios), 5 impulsos manuais e 4 abas (`Telemetria & IA`, `Visão & OCR` com Set-of-Mark `#1..#6`, `Casa & Produção` com Assistente Seguro e `Logs`).
- **System Tray e Atalhos:** ícone na bandeja + atalhos globais `Ctrl+Alt+Shift+P` (pausar/retomar visão) e `Ctrl+Alt+Shift+B` (salvar e sair).
