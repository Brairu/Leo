# Contribuindo para o Leo v2

Este repositório é privado e todas as alterações na branch `main` passam por **Pull Request** com revisão e aprovação obrigatória de `@Brairu`.

## Como colaborar

1. Clone o repositório e verifique que os testes passam:

```powershell
cargo test
```

2. Crie uma branch para a sua tarefa (nunca envie direto para `main`):

```powershell
git checkout -b feat/minha-melhoria
```

3. Implemente sua mudança respeitando as regras de [AGENTS.md](AGENTS.md) e valide antes de subir:

```powershell
cargo test
cargo clippy --all-targets
```

4. Faça commit, envie sua branch e abra um **Pull Request** para `main` aguardando a aprovação de `@Brairu`:

```powershell
git push -u origin feat/minha-melhoria
```
