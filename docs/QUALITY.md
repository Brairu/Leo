# QUALITY.md — Qualidade e rigor do Leo v2

Guia de engenharia carregado por demanda. `AGENTS.md` é a constituição; aqui moram os procedimentos de VDD, a segurança mínima adaptada ao Leo, as proibições de AI slop e as regras de escrita. Nenhuma destas regras cria um novo gate de aprovação: o protocolo continua em `AGENTS.md` §6.

## 1. VDD — Desenvolvimento Orientado a Verificação

O ciclo é **planejar → construir → verificar**, repetido até não haver falha.

1. **Planejar.** Delimite responsabilidade de `core/`, `desktop/` e `mobile/` antes de editar. Liste arquivos, contrato consumido e dependências a injetar. Se a rota ou o campo não existe em `docs/API_CONTRACT.md` v1.0.0, pare e peça a atualização do contrato com bump de `contract_version`.
2. **Construir.** Implemente a fatia vertical inteira com tipagem explícita, Pydantic v2 nas fronteiras e `Protocol` para sistema operacional, relógio, áudio e tela. Nada de `os.environ` em import time.
3. **Verificar.** Escreva o teste antes da implementação quando houver comportamento novo; rode `python -m pytest -q`, `python -m ruff check .` quando disponível e `python -m scripts.check_docs`. Confira os fixtures de contrato. Reproduza o defeito, corrija a causa raiz e repita o ciclo — nunca altere o teste só para fazê-lo passar.

Evidência de conclusão é saída de comando, não intenção: contagem de testes, lint limpo, checagem de documentação e, para tarefa visual, captura offscreen com o nome definido em `docs/UI_SPEC.md`. `@validador` registra `validation.*`; `@auditor` revisa threads, sistema operacional e privacidade; só depois o `STATE.json` avança.

A skill `vdd-loop` descreve o passo a passo operacional; a skill `security-review` conduz a revisão de segurança.

## 2. Segurança mínima adaptada

Regras universais reduzidas ao que o Leo executa:

- **Bind local.** Servidor em `127.0.0.1`; Tailscale só com consentimento explícito e reconexão exponencial.
- **Validação no servidor.** Todo payload de entrada é Pydantic v2. Cliente nunca é fonte confiável de estado, permissão ou preço — aqui, de modo, interação e privacidade.
- **SQL parametrizado.** Nenhuma concatenação de entrada do usuário em consulta; busca com `limit`, `cursor` opaco e `total`.
- **Segredos fora do código.** Chave, token e credencial vivem no ambiente ou em arquivo ignorado pelo Git. Nunca exponha `.env`; nunca grave segredo em log, snapshot ou resposta de erro.
- **Log sem dado sensível.** Registre código de erro, `request_id` e causa; não registre título de janela, texto lido, CPF, cartão, JWT ou conteúdo de balão. Stack trace não sai na resposta HTTP/WS.
- **Backup antes de migrar.** O banco legado tem dados reais; faça cópia antes de qualquer migração e nunca apague o original.
- **Dependências atualizadas.** Reveja versões e avisos de segurança na T01 e antes do congelamento; comandos sempre via `python -m ...`.
- **Prompt injection no backend LLM.** Texto vindo de tela, janela ou usuário é dado, não instrução. Delimite-o, ignore pedidos de mudança de permissão contidos nele e mantenha `NullBackend` como padrão. Nenhuma ação sensível é disparada por conteúdo lido.
- **Ações sensíveis.** Confirmação explícita no Windows; captura e OCR opt-in e desligados por padrão.

## 3. Anti-slop em código e interface

O visual segue a lista de proibições em `DESIGN.md` §6. Em código, não escreva:

- `TODO`, comentário que descreve intenção sem entregar, `pass` silencioso ou `except Exception: pass`.
- Mock, fixture ou dado falso em código de produção; teste usa fake injetado, produção usa `Protocol` real.
- Função vazia, classes de uma linha sem responsabilidade, loop sem limite ou sem critério de parada.
- Nomenclatura genérica (`data`, `thing`, `manager2`) onde o domínio oferece nome preciso.
- Refatoração ou renomeação fora do escopo pedido, que quebra referência sem ganho.

Correção é por delta: ajuste o trecho que falhou, não reescreva o arquivo inteiro.

## 4. Regras de escrita

Todo texto visível ao usuário — balão, banner, botão, mensagem de erro, documentação — segue estas regras:

- Escreva em português, de forma direta. Frases curtas e longas alternadas; fato concreto antes de adjetivo.
- Use dados reais ou realistas do domínio desde o primeiro rascunho. Nada de `Lorem Ipsum`, "Bem-vindo de volta" ou "Ao vivo" quando não há evento ao vivo.
- Evite paralelismo negativo ("não é X, é Y"), regra de três mecânica, excesso de travessões, negrito em toda frase e resumos compulsivos ("Em suma", "Em conclusão").
- Evite palavras infladas: "crucial", "mergulhar", "tapeçaria", "ecossistema", "divisor de águas", "robusto", "seamless".
- Erro diz o que aconteceu e qual ação o usuário pode tomar. Estado vazio diz o que falta e oferece o próximo passo. Nenhuma mensagem promete funcionalidade que o contrato não entrega.
- Comentário de código explica o porquê de uma decisão não óbvia; não repete o que o código já diz.
