---
colors:
  bg: "#0E1014"
  surface: "#171B22"
  border: "#262C36"
  text: "#F1F5F9"
  text-muted: "#94A3B8"
  accent: "#38BDF8"
  success: "#34D399"
  warning: "#FBBF24"
  danger: "#F87171"
typography:
  family: "system-ui, -apple-system, 'Segoe UI', sans-serif"
  numeric: "ui-monospace, 'Cascadia Mono', Consolas, monospace"
spacing: "4px, 8px, 12px, 16px, 24px, 32px"
radii: "8px (cards), 12px (painéis), 999px (pílulas)"
motion: "150ms (hover e click), 250ms (transição de card), 400ms (entrada de banner)"
---

# DESIGN.md — Sistema visual do Leo v2

Este arquivo é a fonte única de verdade para cor, tipografia, espaçamento, raios e movimento. `docs/UI_SPEC.md` consulta estes tokens e mantém física, poses e matriz de estados; `mobile/src/tokens.css` e as constantes de cor do desktop replicam os valores. Não há geração de tokens em runtime, e nenhum cliente inventa um valor fora desta tabela.

## 1. Cores

Cada token tem uma função. `--bg` é o fundo da PWA e do painel; `--surface` separa cards, barras e balões; `--border` desenha a divisória de 1 px; `--text` e `--text-muted` distinguem informação primária de metadado; `--accent` marca foco, link e PAD; `--success`, `--warning` e `--danger` comunicam estado, nunca decoração.

Use uma cor de destaque por tela. Se um elemento não tem estado semântico, ele não recebe cor semântica. Texto sobre `--surface` usa `--text` ou `--text-muted` com contraste mínimo de 4,5:1; a cor de destaque pode acompanhar o texto, nunca substituí-lo.

As cores das sete emoções do avatar (`feliz`, `curioso`, `travesso`, `calmo`, `bravo`, `triste`, `neutro`) ficam na tabela de `docs/UI_SPEC.md` §2. Elas são extensões semânticas destes tokens, não uma paleta paralela.

## 2. Tipografia

A família é a do sistema: `system-ui, -apple-system, "Segoe UI", sans-serif`. Números de telemetria, scores, datas e identificadores usam a monoespaçada para alinhamento e leitura. Não importe fontes externas nem defina família nova por componente.

A hierarquia vem de peso, tamanho e espaçamento entre linhas, não de cor. Corpo legível a partir de 16 px, entrelinha entre 1,5 e 1,7, coluna de leitura entre 60 e 75 caracteres. Rótulos técnicos curtos ficam em monoespaçada.

## 3. Espaçamento

A escala é `4, 8, 12, 16, 24, 32 px`. Cards têm padding interno mínimo de 24 px. Use múltiplos da escala em vez de valores avulsos; um ajuste pontual de 2 px não cria uma nova escala. Espaço vazio separa seções — borda e sombra não substituem hierarquia.

## 4. Raios e superfícies

Cards usam `8 px`, painéis `12 px`. A forma de pílula (`999 px`) fica restrita a pílulas de status e ao label de PAD. Botões e etiquetas comuns não viram pílula por padrão. Separe superfícies com borda de 1 px na cor `--border`; reserve sombra para elemento que flutua de verdade, como modal ou popover.

## 5. Movimento

`150 ms` para hover e click, `250 ms` para transição de card, `400 ms` para entrada de banner, com easing `cubic-bezier(.2,.8,.2,1)`. Movimento comunica causa e efeito: o elemento responde à ação do usuário ou a uma mudança de estado do contrato. Com `prefers-reduced-motion`, desative pulso e transições longas e mantenha a mudança de cor como único feedback. Nenhuma animação dispara I/O, OCR ou inferência na thread principal da interface.

## 6. Proibições de AI slop

Não produza o visual genérico de modelo de linguagem:

- Gradiente roxo/azul, brilho neon, fundo escuro com halo decorativo.
- Glassmorphism com `backdrop-blur` sem contraste garantido.
- Pílula em todo botão, tag e badge; sombra grande, difusa ou colorida em cada card.
- Três cards idênticos com ícone colorido e texto vago; hero com gradiente; eyebrow em todo título.
- Indicador "Ao vivo" falso, selo `✨`, gráfico de rosca com total no centro, arco-íris em gráfico, barra colorida decorativa na borda do card.
- Menu lateral de enfeite, filtro que não filtra, busca que não busca, `Lorem Ipsum`, texto legível gerado dentro de imagem.
- Scroll horizontal em 320 px e quebra de layout em 360–767 px.

Em código, as mesmas proibições valem para `TODO`, `pass` silencioso, `except Exception: pass`, mock ou dado falso em produção, função vazia e loop sem limite. Controle só existe se estiver ligado a uma ação real do contrato; texto só existe se descrever um estado real.
