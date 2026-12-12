# COMPLIANCE.md — Privacidade e acessibilidade do Leo v2

Guia carregado por demanda para tarefas que tocam dado pessoal, captura de tela, leitura de janela ou interface. `AGENTS.md` §4 é a regra não negociável; aqui estão os detalhes operacionais de LGPD e WCAG AA. Campos que dependem de decisão jurídica real ficam marcados como **pendente** — nenhum dado legal, depoimento ou prazo foi inventado.

## 1. LGPD — dados pessoais

| Exigência | Aplicação no Leo v2 |
|---|---|
| Minimização | Coletar apenas o necessário para o estado do organismo. Categoria de atividade no lugar de título de janela; resumo no lugar de texto integral de tela. |
| Base legal e finalidade | **Pendente de decisão do controlador.** Registrar a base invocada e a finalidade antes de qualquer operação real com dados de terceiros. |
| Consentimento e opt-in | Captura, OCR e leitura de tela exigem `LEO_VISION_OPT_IN` / `LEO_READ_SCREEN` e consentimento do usuário; padrão desligado. `PrivacyGuard` roda antes de qualquer captura. |
| Negação e revogação | `POST /privacy/vision` e o hotkey `Ctrl+Alt+Shift+P` pausam a visão imediatamente; o estado reflete `health.vision_paused`. Desligar a captura não apaga dado já persistido — a exclusão segue o canal abaixo. |
| Não persistir dado bruto | Nunca gravar título de janela bruto, texto lido de tela, segredo (CPF/CNPJ/cartão com Luhn, JWT, chave, 2FA, PIX) nem conteúdo de mensageiro ou navegação anônima. `PrivacyGuard` e `redact_text` vêm antes da escrita. |
| Retenção | **Pendente de decisão do controlador.** Definir prazo por tipo de memória antes da primeira persistência real; hoje o projeto não possui política de retenção publicada. |
| Segurança | Servidor em loopback, SQL parametrizado, segredos fora do código, log sem dado sensível, backup antes de migrar o banco legado. |
| Direitos do titular | Confirmação, acesso, correção, anonimização, exclusão e portabilidade devem ser atendidos pelo canal de atendimento. **Pendente:** endereço do canal e prazo de resposta. |
| Incidentes | Registrar o evento, conter o acesso e comunicar ao controlador. **Pendente:** fluxo de notificação e responsável. |
| Transferência | Sem envio externo de estado, captura ou memória sem autorização explícita. Tailscale apenas com consentimento. |
| Registro de operações | **Pendente:** manter registro das operações de tratamento quando houver operação real com dados de terceiros. |

Nada nesta tarefa cria dados pessoais reais. Os testes usam apenas fixtures sintéticas.

## 2. WCAG AA — acessibilidade

- **Semântica.** Controle nativo com função real: botão é `<button>`, link é `<a>`; nenhum `<div>` clicável. Cada campo de formulário tem rótulo associado e erro ligado por `aria-describedby`.
- **Texto alternativo.** Ícone que comunica informação tem `aria-label`; ícone decorativo é escondido de leitores de tela. Imagem com texto relevante repete o texto em HTML, nunca gerado dentro da imagem.
- **Contraste.** Mínimo de 4,5:1 para texto normal e 3:1 para texto grande e borda de controle ativo, medido sobre a superfície real. As cores de `--text`, `--text-muted` e `--accent` em `DESIGN.md` não são exceção: valide sobre `--bg` e `--surface`.
- **Teclado.** Toda ação alcançável por ponteiro é alcançável por teclado, em ordem lógica, sem armadilha de foco. Foco visível com `--accent` e espessura perceptível.
- **Movimento.** `prefers-reduced-motion` desativa pulso e transição longa; a mudança de estado continua visível por cor e texto.
- **Alvos.** Área de toque mínima de 44 × 44 px na PWA e nos controles do painel desktop. Espaçamento entre alvos evita clique ambíguo.
- **Status.** `aria-live="polite"` no status e no banner de desconexão; `aria-valuenow` nas barras de PAD; `aria-disabled="true"` com explicação nos botões bloqueados. Nenhuma atualização silenciosa de dado importante.
- **Tempo.** O banner de reconexão mostra o contador e o último `sequence`; estado antigo exibe timestamp da última leitura e nunca é apresentado como fresco.
- **Idioma.** Conteúdo em português com `lang="pt-BR"` na PWA; abreviações e códigos técnicos mantidos quando são identificadores do contrato.

Verificação: capturas dos quatro estados em `docs/screenshots/`, inspeção de foco por teclado e medição de contraste nas superfícies reais antes de declarar acabamento visual.
