# Auditoria do projeto `sunscreen` — 2026-12-22

CLI em Rust para scaffolding e orquestração de programas Solana (Anchor + Pinocchio).
Branch auditada: `Pantani/project-audit-2d043a` · ~17.814 LOC em 85 arquivos `src/`.

> **Status (PR #26):** o restante do relatório é o snapshot original da auditoria
> e é mantido como registro. Já foram resolvidos neste PR: **A1** (`chain deploy`
> agora retorna erro, exit 4), **A2** (`docs/site/book/` desversionado), **A4**
> (job `cargo audit` no CI), **A5** (`indexmap`/`once_cell` removidas), **A6**
> (validação de identificadores consolidada em `src/ident.rs`), **A7** (doc do
> gRPC corrigida) e **A8** (`docs.yml` pinado por SHA). **A3** (split de
> `scaffold.rs`/`chain.rs`) permanece em aberto.

---

## 1. Estado de saúde (snapshot)

| Gate | Resultado |
|------|-----------|
| `cargo build` | ✅ |
| `cargo fmt --check` | ✅ limpo |
| `cargo clippy --all-targets --all-features` | ✅ **0 avisos** (CI roda com `-D warnings`) |
| `cargo test` (default features) | ✅ **390 passaram / 0 falharam / 7 ignorados** (44 suites, ~12s) |
| `unwrap/expect/panic` em código de produção | ~14 sítios, todos protegidos por checagem prévia ou doc-comments |
| Segredos hardcoded | ✅ nenhum |
| Path traversal em recipes | ✅ guardado (`ensure_safe_recipe_path`) |

**Veredito geral:** base de código madura e disciplinada. Não há bugs críticos nem testes vermelhos. Os achados são, em ordem de impacto: **(1) um comando que finge sucesso**, **(2) higiene de repositório** (artefato gerado versionado), **(3) refatoração de dois arquivos gigantes**, e **(4) limpezas** (deps não usadas, CI, duplicação menor).

---

## 2. Achados por severidade

### 🔴 Média-alta — corrigir

**A1. `sunscreen chain deploy` é um no-op silencioso que retorna exit 0.**
`src/cli/chain.rs:110-122` — `ChainCmd::Deploy => stub("chain deploy")`, e `stub()` imprime `"{name}: TODO (Phase 2+)"` no stderr e retorna `Ok(0)`.
- Problema: para o usuário (e para qualquer script/CI que cheque o exit code) o comando **aparenta ter deployado com sucesso**. É o pior modo de falha de um stub.
- Agrava: existe um deploy **real e funcional** em outro caminho — o comando top-level `sunscreen deploy` (`src/cli/root.rs:159` → `onboarding::run_deploy`, `src/onboarding/deploy.rs`). Então há dois deploys: um que funciona e um que mente.
- `chain deploy` **não está documentado** no README (que lista todos os outros subcomandos de `chain`), mas continua exposto no enum clap.
- Opções (qualquer uma resolve): remover `Deploy` do `ChainCmd`; ou delegar para `onboarding::run_deploy`; ou, no mínimo, retornar exit ≠ 0 com `SunscreenError` de "não implementado".

### 🟡 Média — recomendado

**A2. Saída compilada do mdBook versionada no git (artefato gerado).**
`docs/site/book/` = **91 arquivos / 7,8 MB** rastreados (`git ls-files` confirma), incluindo FontAwesome, CSS, JS e HTML gerados.
- `docs.yml` **reconstrói o book do zero** (`mdbook build docs/site`) e faz deploy para o GitHub Pages em cada push na `main` — ou seja, o conteúdo versionado é **100% redundante**.
- Custo: ruído em diffs/PRs, inchaço do repo, risco de o HTML versionado divergir do fonte `.md`.
- Ação: `git rm -r --cached docs/site/book` + adicionar `/docs/site/book/` ao `.gitignore`.

**A3. Dois arquivos de CLI grandes demais — candidatos a split.**
- `src/cli/scaffold.rs` — **3.206 linhas**. Cada "noun" (`instruction`, `account`, `event`, `error`, `program`) tem um bloco próprio de ~300 linhas no padrão `run_X` / `run_X_in_workspace`. O padrão em si é bom (wrappers `_quiet` para composição de recipes + `_impl`/`_in_workspace` injetáveis para teste) — o problema é só o tamanho do arquivo único. Extrair `src/cli/scaffold/{instruction,account,event,error,program,recipes}.rs` deixaria cada um ~coeso.
- `src/cli/chain.rs` — **1.564 linhas** (`new`/`serve`/`build`/`doctor` + helpers de markers). Mesmo tratamento.
- Nota: a `cognitive_complexity = "deny"` já garante que **funções** individuais não são complexas; isto é puramente sobre fronteira de módulo/arquivo.

**A4. CI sem varredura de vulnerabilidades de dependências.**
Jobs em `ci.yml`: `fmt`, `clippy`, `test`, `cli-integration`, `feature-gates`, `build`, `bench`. **Nenhum `cargo audit` / `cargo deny`.** Para um CLI distribuído por Homebrew/Snap/APT, adicionar um job de advisories (RUSTSEC) é barato e vale a pena.

### 🟢 Baixa — limpeza

**A5. Dependências declaradas e nunca usadas.**
`indexmap` e `once_cell` estão no `Cargo.toml` (linhas 92-93) mas **zero referências** em `src/` (ou em qualquer `.rs`/`.toml` além do próprio manifesto e de um doc de agente). Determinismo de ordenação é feito com `BTreeMap`/`serde_json`, não `IndexMap`. Remover ambas.

**A6. Lógica de "primeira letra / capitalização" duplicada em 4 sítios.**
`src/bootstrap.rs:270`, `src/cli/scaffold.rs:1593` e `:2941`, `src/cli/chain.rs:1160` e `:1193` reimplementam `chars().next()...` manualmente. Como `heck` já é dependência (usada em 16 arquivos), centralizar num único helper (em `src/strings/` ou `templates/funcs.rs`) elimina a repetição e os `unwrap()`/`expect()` espalhados.

**A7. gRPC de plugin é placeholder, mas CLAUDE.md o descreve como "Phase 6 CLOSED … tonic gRPC".**
`src/plugin/grpc.rs` é explicitamente um contrato/adapter: `run_command()` sempre retorna erro ("start the supervised tonic endpoint before running commands") e **`tonic`/`prost` não estão no `Cargo.toml`**. O transporte stdio (`src/plugin/stdio.rs`) é o que de fato roda. Isso é uma decisão legítima (contrato primeiro), mas a documentação (CLAUDE.md, e convém checar README/docs) **superdeclara** a capacidade gRPC. Ajustar o texto para "contrato definido / implementação pendente".

**A8. `docs.yml` usa refs de action não fixados (`@v4`) enquanto `ci.yml` fixa por SHA.**
`ci.yml` fixa `actions/checkout`, `rust-cache`, etc. por SHA (boa prática). `docs.yml` usa `actions/checkout@v4`, `actions/cache@v4`, `upload-pages-artifact@v3`, `deploy-pages@v4`. Inconsistente; fixar por SHA também aqui fecha a lacuna de supply-chain.

---

## 3. Testes

- **Cobertura ampla e bem estruturada:** 400 funções de teste no total (`tests/` + inline), incluindo golden snapshots (`insta`), round-trip de rustfmt, compile-checks sobre workspaces gerados, e smokes de grupo de comandos rodando o binário real.
- **Os 7 `#[ignore]` são legítimos** — exigem toolchain pesada real (Anchor/Solana em `tests/integration_anchor.rs`; `pnpm install` em `tests/generate.rs:485`) e estão bem documentados. Além do `#[ignore]`, vários testes pesados ficam atrás de *env vars* e só "pulam" com uma mensagem quando elas não estão setadas (`SUNSCREEN_REAL_TOOLCHAIN`, `SUNSCREEN_COMPILE_TESTS`, `SUNSCREEN_FRONTEND_COMPILE_TESTS`, `SUNSCREEN_PINOCCHIO_SBF`, `SUNSCREEN_DIST`), orquestrados por `scripts/integration-heavy.sh`. **Risco:** testes gated tendem a apodrecer silenciosamente. Recomendo um workflow agendado (ou `workflow_dispatch`) que instale a toolchain real **e Node.js + pnpm** (necessários para o typecheck de frontend) e rode `scripts/integration-heavy.sh` com as flags acima em `1` — não basta `cargo test -- --ignored`, pois sem as env vars o typecheck de frontend apenas imprime "skipping" e passa.
- **`--no-default-features` é compilado mas não testado** no CI (job `feature-gates` só faz `cargo build`). Como os testes de onboarding são `cfg(feature = "onboarding")`, nenhum teste roda sem default features. Risco baixo, mas um `cargo test --no-default-features` fecharia o buraco.

---

## 4. O que pode ser **removido** (resumo acionável)

1. `indexmap` e `once_cell` do `Cargo.toml` (A5).
2. `docs/site/book/` do controle de versão (A2).
3. O stub `chain deploy` — ou o braço `Deploy` do enum, ou o próprio `fn stub` (A1).
4. Duplicação de helpers de capitalização → um único helper (A6).

## 5. O que está **bom** (não mexer)

- Tratamento de erro tipado com exit codes estáveis (`SunscreenError` + `next_step`), contrato NDJSON, modo `--json`/`--dry-run` consistente entre comandos.
- Fronteira de subprocesso injetável (`ProcessRunner`/`SubprocessRunner`) que torna runtime/deploy/pipeline testáveis sem shell real — arquitetura sólida.
- Guard de path traversal em recipes; ausência de segredos; clippy a `-D warnings` com `cognitive_complexity = deny`.
- Edição baseada em markers idempotente com detecção de drift.

---

## 6. Ordem sugerida de execução

1. **A1** (chain deploy mentindo exit 0) — é o único que afeta correção para o usuário final.
2. **A2** + **A5** — limpezas de 5 minutos, alto sinal.
3. **A4** / **A8** — endurecer CI (audit job + pinar `docs.yml`).
4. **A3** — split de `scaffold.rs`/`chain.rs` (refator mecânico, sem mudança de comportamento; apoiar nos golden tests existentes).
5. **A6** / **A7** — polimento e correção de documentação.

*Nenhum achado bloqueia a release 0.1.0 preview; A1 é o que eu corrigiria antes de divulgar `chain deploy` como existente.*
