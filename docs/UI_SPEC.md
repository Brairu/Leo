# UI & Física Spec — Leo v2 (Rust Nativo)

## 1. Avatar Desktop (`src/avatar/renderer.rs`)

Porte fiel (1:1) do robô canônico de `Partes avulsas/leo/body/avatar.py` em `tiny-skia`:

- **Dimensão:** `160×180` sobre janela transparente (`WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`), atualizada via `UpdateLayeredWindow`.
- **Cadência:** 60 FPS (16 ms) em `Active`, 15 FPS (66 ms) em `ModoCasa` / `Sleeping`.
- **Componentes:** sombra radial, esteira com **24 garras** no perímetro real + **4 rodas** com 3 raios giratórios (movidos por `moved_px` real sem patinar), chassi com LED de energia, pescoço telescópico de 2 segmentos com juntas e cabeça binocular.
- **10 Poses Oculares:** `Neutro`, `Feliz` (sparkles), `Curioso`, `Bravo`, `Assustado` (gota de suor), `Triste` (lágrima), `Dormindo` (Zzz), `Travesso`, `Foco` e `Carregado`, com pálpebras inclinadas/elípticas recortadas no círculo da lente e interpolação exponencial `1 - exp(-dt * 9)`.
- **Cansaço e Reações:** energia < 35% abaixa pálpebras e pescoço; clique cutuca (`poke`); olhar segue o cursor até 260 px ou faz sacadas ociosas.

## 2. Interações e Janelas (`src/desktop/win32.rs`)

- **Clique simples:** cutuca/interage com o Leo e mostra balão em PT-BR.
- **Arrastar:** muda para pose `Carregado`; ao soltar no ar, cai com gravidade e quica suavemente até o chão da área de trabalho.
- **Clique duplo:** abre a janela nativa de Chat (`Enviar`, `Carinho`, `Cutucar`).
- **Clique direito:** menu de contexto (`Conversar`, `Dar Carinho`, `Cutucar`, `Modo Casa/Ativo`, `Pausar/Retomar Visão`, `Ver Status e Memórias`, `Trazer para o Canto`, `Sair`).
- **System Tray:** ícone na bandeja com tooltip de emoção/modo.
- **Atalhos globais:** `Ctrl+Alt+Shift+P` (pausar/retomar visão) e `Ctrl+Alt+Shift+B` (salvar e sair).
- **Balão de pensamento:** exibido acima do avatar (nunca em `ModoCasa`), fecha ao clicar ou após timeout.
