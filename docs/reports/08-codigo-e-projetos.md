# 08 — Código e Projetos: conhecimento partilhado e tarefas paralelas em worktrees

> Relatório de investigação e proposta de desenho. Data: 2026-12-15.
> Âmbito: (1) Projetos com conhecimento partilhado entre chats; (2) Repositórios em que cada chat é
> uma tarefa de código com a sua própria *worktree* e ramo git, a trabalhar em paralelo, com
> revisão, testes, PR e *merge*.
> Nenhum código foi alterado para este relatório.
>
> Este relatório segue a [visão canónica](VISAO-CANONICA.md). Resumo geral: [relatório principal](00-relatorio-principal.md).

## Índice

1. [Resumo executivo](#1-resumo-executivo)
2. [Estado atual no Cortex Desktop](#2-estado-atual-no-cortex-desktop)
3. [Como a concorrência o faz (dezembro de 2026)](#3-como-a-concorrência-o-faz-dezembro-de-2026)
4. [Desenho proposto (1): Projetos com conhecimento partilhado](#4-desenho-proposto-1-projetos-com-conhecimento-partilhado)
5. [Desenho proposto (2): Repositórios com tarefas em worktrees](#5-desenho-proposto-2-repositórios-com-tarefas-em-worktrees)
6. [Histórias de utilizador e casos de uso](#6-histórias-de-utilizador-e-casos-de-uso)
7. [Plano de implementação por fases](#7-plano-de-implementação-por-fases)
8. [Riscos e mitigações](#8-riscos-e-mitigações)
9. [Fontes](#9-fontes)

---

## 1. Resumo executivo

- **Projetos (chat)**: já existe partilha entre chats (`share_chats`), mas é só um excerto de 400
  caracteres da última resposta dos 8 chats mais recentes. As páginas de conhecimento não têm âmbito
  de projeto e `search_chats` pesquisa todo o histórico. Proposta: um **cartão incremental por chat**,
  um **caderno do projeto** consolidado em segundo plano, um **registo de decisões** (proposta →
  aceite → substituída), memória isolada por projeto, `search_project` com citações e uma **página do
  projeto** (Caderno / Decisões / Ficheiros / Chats / Memórias). É o mesmo padrão a que chegaram o
  Claude Projects, o ChatGPT (*project-only memory*), o Perplexity Brain e o texto da Anthropic
  sobre "dreaming".
- **Código**: já existem *worktree* opcional, *diff*, commit, PR com estado da CI, terminal, modos de
  aprovação (incluindo Plano) e agentes ACP/CLI. Faltam as entidades **Repositório** e **Tarefa**
  (chat + worktree + ramo + PR + estado), o *diff* do ramo inteiro, *checkpoints*, a preparação do
  ambiente (`.worktreeinclude`, *setup*, portas), o *merge* e a limpeza. Proposta: barra lateral
  agrupada por repositório, com *badges* de atenção, um quadro Kanban, revisão com comentários
  enviados ao agente e o ciclo completo nova tarefa → PR → *merge* → limpeza, alinhado com o Claude
  Code, o Codex, o Grok Build (ex-Cursor), o Kilo e o Conductor.
- **Plano** em 7 fases (0–6), a começar por uma "fase 0" de higiene que se faz em poucos dias.

---

## 2. Estado atual no Cortex Desktop

### 2.1 Projetos (modo Work)

| Aspeto | Implementação | Ficheiros |
|---|---|---|
| Modelo de dados | `Project { id, name, instructions, tone, icon, library_id, share_chats }`, guardado numa lista única em `chat/projects.json`. | `src-tauri/crates/cortex-store/src/store.rs` (l. 329–362) |
| Ligação chat → projeto | `Conversation.project_id: Option<String>`; mover um chat é um `update` com `projectId`. | `store.rs` (l. 63+), `src-tauri/src/chat/commands/conversations_commands.rs` (l. 79) |
| Comandos | `chat_list_projects`, `chat_save_project`, `chat_delete_project` (os chats ficam sem projeto). | `src-tauri/src/chat/commands/knowledge_commands.rs` (l. 173–207) |
| Ficheiros do projeto | Uma *Library* criada a pedido (`chat_project_library`), pesquisada com `search_library` (BM25 + embeddings opcionais com RRF). | `src-tauri/src/chat/commands/libraries_commands.rs` (l. 423), `src-tauri/src/chat/grounding/libraries.rs`, `grounding/embeddings.rs` |
| Instruções no prompt | Secção ESSENTIAL "project": nome, instruções e indicação da biblioteca. | `src-tauri/src/chat/turn/engine/prompt.rs` (`project_text`, l. 204) |
| **Partilha entre chats** | Opção `share_chats` ("Use other chats as context"). Quando ligada, `project_digest` junta **os 8 chats mais recentes** do projeto, cada um com título, data e **os primeiros 400 caracteres da última resposta do assistente**. Entra como secção OPTIONAL ("project's other chats"), a primeira a ser cortada quando a janela aperta. | `src-tauri/crates/cortex-store/src/store/rendering.rs` (`project_digest`, l. 159), `src-tauri/src/chat/turn/engine.rs` (l. 587), `turn/engine/prompt.rs` (l. 100) |
| Memórias | Factos (`remember`) com `scope` `project:<id>` ou `agent:<id>`; `applies()` filtra-os por projeto. O modelo decide quando usar âmbito de projeto. | `src-tauri/src/chat/grounding/memory.rs` (l. 189–200), `turn/builtins/recall.rs` (l. 23) |
| Páginas de conhecimento | Globais (sem âmbito de projeto); BM25 sobre título e corpo. | `src-tauri/src/chat/grounding/knowledge.rs` |
| Pesquisa noutros chats | `search_chats` / `read_chat` existem mas pesquisam **todo** o histórico (índice de texto), sem filtro de projeto. | `turn/builtins/recall.rs` (l. 139), `cortex-store/src/index.rs` (`search_chats`, l. 365) |
| Resumo por chat | Só o resumo de **compactação** (`Conversation.summary`), criado quando a conversa enche a janela; não é um resumo pensado para ser lido por outros chats. | `cortex-kernel/src/context.rs` (`Summary`) |
| UI | Lista de projetos na barra lateral com os seus chats por baixo; menu Renomear / Definições / Apagar; modal "Project settings" (nome, ícone, tom, instruções, ficheiros, interruptor de partilha). A "página" do projeto é hoje a vista *home* com "New chat in X". | `webview/pages/app/shell/projects.ts`, `webview/pages/app/chat/home-view.ts` |

**Diagnóstico.** A partilha entre chats existe mas é rudimentar: um excerto do *fim* de cada chat
(não um resumo), limitado a 8 chats, sem decisões, sem citações, sem pesquisa restrita ao projeto,
sem nada que o utilizador possa ver ou corrigir. As páginas de conhecimento, que seriam o lugar
natural de um "caderno do projeto", não têm âmbito de projeto. Não há página própria do projeto.

### 2.2 Modo Code

| Aspeto | Implementação | Ficheiros |
|---|---|---|
| Sessão | Um chat com `workdir: Some(pasta)`; a barra lateral mostra "Sessions" numa lista plana (filtrada por `Boolean(c.workdir)`), **sem agrupamento por repositório**. | `cortex-store/src/store.rs` (`workdir`), `webview/pages/app/shell/chat-list.ts` (l. 75–81) |
| Contexto do repositório | `code::prompt(dir)`: ramo, `git status` (até 30 linhas), 5 commits recentes, regra "não fazer commit/push sem pedir" e o primeiro ficheiro encontrado entre `AGENTS.md`, `CLAUDE.md`, `.github/copilot-instructions.md`, `VIBE.md` (até 10 000 caracteres). | `src-tauri/src/chat/toolkit/code.rs` |
| Painel Changes | `git diff HEAD` + não seguidos; lista com +/−, *diff* unificado/lado a lado, "Commit all", "Pull request", estado do PR (`gh`/`glab`: estado, revisão, *checks*). **Só mostra alterações não confirmadas** — depois de um commit, o trabalho do ramo desaparece do painel. Sem comentários por linha, sem aceitar/rejeitar por ficheiro ou *hunk*. | `toolkit/code/workspace.rs` (`changes`, `commit`), `toolkit/code/pull_requests.rs`, `webview/pages/app/chat/changes.ts` |
| PR | `open_pull_request`: se está no ramo por omissão cria `ai/<slug>`, faz `push -u`, tenta `gh pr create --fill`, depois `glab mr create`, senão devolve a página de comparação (GitHub, GitLab, Bitbucket, Codeberg, Gitea, Forgejo). Sem *merge* a partir da app. | `toolkit/code/pull_requests.rs` (l. 318) |
| **Worktrees** | Existe! Caixa "In a new worktree, on its own branch" no ecrã inicial do Code. `create_worktree` faz `git worktree add -b cortex/<slug> ../<repo>-<slug>` a partir do HEAD atual; a pasta é acrescentada a `filesystem_allowed_roots` e passa a ser o `workdir` da sessão. **Não se guarda** o repositório de origem, o ramo/commit base nem qualquer estado; **não há limpeza** (`git worktree remove`/`prune`), nem *setup* (dependências, `.env`, portas), nem vista de tarefas paralelas. | `toolkit/code/workspace.rs` (l. 204–271), `commands/code_commands.rs` (`chat_create_worktree`), `webview/pages/app/chat/send.ts` (l. 36–48), `chat/home-view.ts` (l. 60–72), teste `toolkit/code/tests.rs` (l. 298) |
| Terminal | Comandos em segundo plano por sessão (servidores de desenvolvimento, *watchers*), *ring buffer* de 64 000 caracteres, máx. 8 em simultâneo **no total**; o modelo usa `terminal_start/read/stop`. Sem atribuição de portas. | `src-tauri/src/chat/toolkit/terminal.rs` |
| Ferramentas de edição/shell | Conectores `filesystem` e `bash` limitados às raízes permitidas (`filesystem_allowed_roots`) e ao `cwd`; o `bash` corre no anfitrião (sem *bubblewrap*). O `run_code` do chat usa *bubblewrap* quando disponível, mas não é o caminho de edição do Code. | `src-tauri/src/tools/connectors/bash.rs`, `tools/connectors/filesystem.rs`, `chat/toolkit/sandbox.rs` |
| Aprovações | `ApprovalMode`: Ask, AcceptEdits, **Plan** (recusa alterações), Auto (com juiz de risco), Unattended, Autonomous; comandos destrutivos pedem sempre confirmação. *Hooks* antes/depois de ferramentas. | `src-tauri/crates/cortex-kernel/src/approval.rs`, `docs/feature-parity.md` §9, §12 |
| Subagentes | `delegate`: até 5 trabalhadores concorrentes, **só leitura**, 8 passos, relatório ≤ 6 000 caracteres. | `src-tauri/src/chat/turn/subagents.rs` |
| Back ends de agentes de código | `agent_cli` (Claude Code, Codex, Gemini CLI como processo não interativo por turno, no `workdir`); `acp` (Agent Client Protocol: `session/new` com `cwd` em cada turno, *stream* de mensagens, pedidos de permissão → cartões de aprovação). Ambos reenviam a conversa como prompt em cada turno (não retomam a sessão do agente). | `src-tauri/src/chat/models/agent_cli.rs`, `models/acp.rs` |
| Checkpoints | Não existem para ficheiros (os `partials` são de respostas parciais; `versions` são de agentes/workflows). Desfazer = git manual. | `cortex-store/src/partials.rs`, `versions.rs` |
| Custos | `UsageTotals { input_tokens, output_tokens, cost, context_tokens }` por conversa; diálogo de uso por modelo/projeto/dia. | `cortex-kernel/src/context.rs` (l. 45), `webview/pages/app/shell/usage.ts` |
| Importação | Sessões de Claude Code e Codex importadas como chats de Code. | `src-tauri/src/chat/storage/coding_import.rs` |

**Diagnóstico.** As peças estão quase todas presentes (worktree, diff, commit, PR, estado de CI,
terminal, aprovações, plano, ACP), mas soltas: não há a entidade **repositório**
nem a entidade **tarefa** que liga chat ↔ worktree ↔ ramo ↔ PR ↔ estado. Por isso não é possível
ver "o que está a correr neste repositório", rever o ramo inteiro (só o não confirmado), fazer
*merge*, nem limpar.

---

## 3. Como a concorrência o faz (dezembro de 2026)

> Pesquisa web feita a 2026-12-15. "?" = não verificado nas fontes. Vários produtos mudaram em 2026
> e isso afeta a comparação:
> - O Cursor foi comprado pela SpaceX/xAI e chama-se agora **Grok Build** (nov. 2026).
> - O **Conductor** vai para a Meta: a versão *cloud* fechou a 20/11/2026 e o suporte local
>   mantém-se até ao início de 2027.
> - O **Roo Code** fechou (mai. 2026); continua como o *fork* Zoo Code.
> - O **Crystal** foi descontinuado e substituído pelo Nimbalyst.
> - A empresa por trás do **Vibe Kanban** fechou; o projeto é mantido pela comunidade, só local.
> - O "Copilot coding agent" chama-se agora **Copilot cloud agent**.
> - A **app Codex** foi integrada na app de *desktop* do ChatGPT (jul. 2026).
> - O Le Chat chama-se agora **Vibe** (mai. 2026).
> - O **Aider** parece estar só em manutenção.

### 3.A Agentes de código em paralelo

| Ferramenta | Isolamento | Onde ficam as worktrees / ramo | Preparação e ficheiros ignorados | Portas | UI de sessões | Revisão → PR → merge | Checkpoints | Plano | Sandbox | Contexto | Subagentes | Custo |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| **Claude Code** (CLI, *desktop*, web) | worktree; VM na nuvem | `<repo>/.claude/worktrees/<nome>`, ramo `worktree-<nome>`; base `fresh` (remoto) ou `head` | `.worktreeinclude` (sintaxe gitignore); *hooks* `WorktreeCreate/Remove` | `.claude/launch.json` com `autoPort` (variável `PORT`) | *Agent view*: Pinned / Ready for review / Needs input / Working / Completed; *badges* de PR com cor; notificações; *desktop* com barra lateral, vista dividida, janelas destacáveis | Comentários por linha enviados em lote; `/code-review`; CI no cartão; "Auto-fix"; "Merge when ready" (auto-merge); arquivar ao integrar | `/rewind`: código, conversa ou ambos (últimos 100) | Sim | bubblewrap (Linux) / Seatbelt, opcional; "não é uma fronteira de segurança" | CLAUDE.md, `.claude/rules/` | Sim; `isolation: worktree` por subagente; equipas experimentais | `/usage` (estimativa em $), `--max-budget-usd` |
| **Codex** (app no ChatGPT *desktop*, CLI, nuvem) | worktree; nuvem | `$CODEX_HOME/worktrees`, HEAD destacado; "Hand off" local ↔ worktree | `.codex/` com *setup* por SO; `.worktreeinclude`; "Actions" na barra superior | ? | *Threads* na barra lateral; automatizações em worktrees de fundo | Painel de revisão: comentários por linha, *stage*/reverter por *hunk* ou ficheiro, commit, push, PR (`gh`) | *Snapshot* antes de apagar a worktree; reabrir restaura | ? | Seatbelt / bubblewrap / Windows; `read-only`, `workspace-write`, `full-access` | AGENTS.md | Sim | ? |
| **Cursor → Grok Build** | worktree; VM na nuvem; SSH | `~/.grok/worktrees/<repo>/<nome>` (TUI) | `.cursor/worktrees.json` (`setup-worktree[-unix/-windows]`, `$ROOT_WORKTREE_PATH`) | ? | *Agents Window* (locais e na nuvem; Slack/GitHub/Linear) | `/apply-worktree`, PR; `/best-of-n` por modelo | ? | ? | ? | ? | ? | ? |
| **Copilot cloud agent** | VM do Actions | ramo `copilot/…`, PR sempre em rascunho | `copilot-setup-steps.yml` | n/a | Mission Control / separador Agents (vários repositórios) | Comentários `@copilot` iniciam nova sessão; *logs* ao vivo por commit | — | Sim (aprovar o plano primeiro) | *Firewall* com lista de permissões | `agents.md` | Agentes personalizados | ? |
| **Google Jules** | VM efémera | n/a | *Setup script* validado + *snapshot* do ambiente | n/a | Lista de tarefas, notificações do navegador | Ramo/PR | — | Sim ("Give me a plan") | VM | AGENTS.md | ? | — |
| **Mistral Vibe** (CLI 2.x, *desktop*, Code Mode) | worktree; *sandbox* remoto | `$VIBE_HOME/worktrees`; guarda as 15 mais recentes | ? | ? | *Desktop*/web | Code Mode termina num PR | ? | Agente próprio (TOML) | ? | AGENTS.md (hierárquico) | Sim (até 32 em simultâneo) | ? |
| **Conductor** | worktree | ? | Scripts `setup` / `run` / `archive`; `CONDUCTOR_ROOT_PATH` para copiar `.env` | **10 portas por workspace** (`CONDUCTOR_PORT`…+9); `run` concorrente ou não | App Mac | Revisão e merge | ? | ? | — | n/a (corre Claude Code / Codex) | n/a | ? |
| **Kilo Code** (Agent Manager) | worktree | `.kilo/worktrees/`, prefixo opcional | `.kilo/setup-script` (`WORKTREE_PATH`, `REPO_PATH`); copia `.env*` automaticamente | ? | Agent Manager com *badges* de PR | *Diff* por âmbito (Branch / Staged / Unstaged / Session); comentários para o agente ou para o PR; merge/squash/rebase; `/update-from-base`; até 4 versões paralelas | ? | ? | `/sandbox` por worktree | ? | Sim | ? |
| **Zed** | worktree opcional por *thread* | Seletor na barra de título; HEAD destacado | *Hook* `create_worktree` | ? | Barra de *threads* agrupada por projeto (estado, agente) | Via git | Arquivar guarda o estado git e remove a worktree; restaurar repõe | ? | ? | ? | Agentes externos via ACP | ? |
| **Cline** (+ Cline Kanban) | worktree por cartão | ? | ? | ? | Quadro Kanban; cartões encadeados | Auto-commit / auto-PR | Sim | Plan / Act | ? | ? | ? | ? |
| **Sculptor** (Imbue) | contentor Docker | n/a | Ambiente do contentor | ? | App | *Merge* com conflitos devolvidos ao agente; *Pairing mode* sincroniza com o checkout local | — | ? | Contentor | ? | ? | ? |
| **OpenHands** | Docker ou *sandbox* remoto | ? | ? | Aviso de colisão de portas com rede do anfitrião | Agent Canvas | ? | ? | ? | Contentor | ? | ? | ? |
| **Claude Squad** | tmux + worktree | ? | — | — | Lista na TUI | Commit/push (`c`, `s`) | — | — | — | n/a | — | — |
| **Nimbalyst** (sucessor do Crystal) | worktree | ? | ? | ? | Kanban de sessões Claude Code / Codex | ? | ? | ? | ? | n/a | ? | ? |
| **Vibe Kanban** | worktree | ? | ? | Servidor de desenvolvimento por workspace | Kanban | Comentários por linha, PR com descrição gerada, merge, pré-visualização no navegador | ? | ? | — | n/a | n/a | ? |
| **Aider** | nenhum (commits) | — | — | — | CLI | Auto-commit por edição | `/undo` | Modo *architect* | — | Ficheiro de convenções | — | ? |
| **Cortex (hoje)** | worktree opcional | `../<repo>-<slug>`, ramo `cortex/<slug>` | — | — | Lista plana "Sessions" | *Diff* do não confirmado, commit, PR, estado da CI | — | Sim (`ApprovalMode::Plan`) | bubblewrap só no `run_code` | AGENTS.md / CLAUDE.md / VIBE.md | Só leitura (5) | Sim (`UsageTotals.cost`) |

**Padrões que convergem** (e que o desenho da secção 5 adota):

1. **Uma worktree por tarefa** é o isolamento local por omissão; contentores ou VMs ficam para a
   nuvem (Sculptor, OpenHands, Jules, Copilot).
2. **As worktrees ficam numa pasta da ferramenta**: dentro do repositório (`.claude/worktrees`,
   `.kilo/worktrees`) ou na pasta da app (`$CODEX_HOME/worktrees`, `$VIBE_HOME/worktrees`). Os ramos
   têm nome automático ou começam com HEAD destacado. Ninguém as cria ao lado do repositório, como
   o Cortex faz hoje.
3. **Copiar ficheiros ignorados**: o `.worktreeinclude` é hoje comum ao Claude Code e ao Codex; as
   outras ferramentas usam um script que recebe o caminho da raiz (`ROOT_WORKTREE_PATH`,
   `CONDUCTOR_ROOT_PATH`, `REPO_PATH`).
4. **Scripts de *setup*/*run*/*archive* versionados** numa pasta com ponto, com variantes por SO.
5. **Portas explícitas**: um bloco de portas por workspace (Conductor, 10) ou uma porta livre
   automática exposta em `PORT` (Claude Code). A pré-visualização num navegador integrado está a
   tornar-se padrão.
6. **Limpeza com limite e arquivo**: guardar as N mais recentes (Codex 15, Vibe 15, Cursor 25) e
   fazer um *snapshot* antes de apagar, para poder restaurar (Codex, Zed). Mas cuidado: o Cursor
   apaga worktrees com alterações por guardar, enquanto o Claude Code e o Vibe as saltam.
7. **Lista ou quadro agrupado pelo que pede atenção**: A trabalhar / Precisa de ti / Para rever /
   Concluído / Falhou, com notificações.
8. **Cores dos *badges* de PR**: amarelo = pendente ou a falhar, verde = passou, roxo = integrado,
   cinzento = rascunho ou fechado.
9. **Revisão dentro da app**: *diff* contra a base, comentários por linha enviados em lote ao agente,
   PR, "auto-fix" da CI e dos comentários, *merge*/auto-merge.
10. **Permissões em poucos níveis** (pedir, aceitar edições, plano, classificador, sem limites) sobre
    um *sandbox* do SO (bubblewrap/Seatbelt) com escrita limitada à worktree e rede controlada.
11. **Best-of-N**: o mesmo pedido em vários modelos, em worktrees paralelas, para comparar.
12. **AGENTS.md é o padrão de facto**; aprovar o plano antes de mexer está em quase todas.

### 3.B Projetos com memória partilhada (chat)

| Produto | Ficheiros / instruções | Recordar outros chats | Estilo de memória | Ver/editar | Isolamento |
|---|---|---|---|---|---|
| **ChatGPT Projects** | Sim (5–40 ficheiros por plano) / sim, sobrepõem-se às globais | Sim, implícito ("reference chat history" dentro do projeto) | Resumo automático + lista explícita de *saved memories*; painel "Sources" mostra o que influenciou a resposta | Parcial (o resumo automático não se edita item a item) | Modo *project-only* escolhido na criação; obrigatório em projetos partilhados |
| **Claude Projects** | Sim; modo RAG automático quando o conhecimento excede a janela (até ~10×) / sim | **Ferramenta visível** de pesquisa em chats, com citações e ligações, limitada ao projeto atual | Notas por tópico escritas durante a conversa + reorganização em segundo plano (junta duplicados, move o obsoleto para "History", guarda 30 dias) | Sim, cada tópico | Memória própria por projeto + interruptor "Use account memory" |
| **Mistral Le Chat** | Projetos com tom/instruções/ficheiros; *Libraries* reutilizáveis (até 15 GB no Pro) | Interruptor para usar outros chats como contexto | *Memories* (lista; agora "legacy") → *Knowledge* no Vibe Work (editado via chat) | Sim (Memories) | Um chat pertence a um só projeto |
| **Perplexity Projects** (ex-Spaces, jul. 2026) | Instruções (8 000 car.), ficheiros, ligações, sistema de ficheiros partilhado | "Brain": grafo de contexto → wiki consolidada de noite | Automático, inferido | Não documentado | Memória pessoal de cada membro fica privada |
| **Gemini notebooks** (abr. 2026) + NotebookLM | Fontes (até 600), sincronizadas com o NotebookLM | "Notebook memory" com histórico ligado | Os chats tornam-se fontes escolhidas pelo utilizador | Escolha das fontes | Por *notebook* |
| **NotebookLM / Copilot Notebooks** | Só fontes curadas (Copilot: até 300, ligadas "ao vivo") | Nenhum / limitado | Notas fixadas que se promovem a fonte | n/a | Só fontes |

Padrões de investigação e *open source* relevantes:

- **Letta/MemGPT**: memória *core* (sempre no contexto, editável pelo agente), *recall* (conversa
  bruta pesquisável) e *archival*; agentes *sleep-time* reescrevem a memória partilhada enquanto o
  agente principal está inativo.
- **mem0**: extração de factos + decisão ADD/UPDATE/DELETE/NOOP; versões recentes preferem só ADD
  (menos erros destrutivos, mais acumulação).
- **Zep/Graphiti**: arestas bitemporais (`valid_at`/`invalid_at`); uma contradição *invalida* o
  facto antigo em vez de o apagar; cada facto aponta para o episódio de origem; pesquisa híbrida.
- **LangMem**: memória semântica, episódica e procedimental; escrita no "caminho quente" ou por um
  gestor em segundo plano.
- **Anthropic, "The components of agent memory" (nov. 2026)**: transcrições → notas → wiki →
  pequena camada injetada; escrever depressa na sessão e consolidar *offline* ("dreaming"); pesquisa
  + wiki 61 % vs 53 % só pesquisa, com ~20 k tokens a menos por pergunta; manter a camada injetada
  pequena (o Claude Code carrega só as primeiras 200 linhas / 25 KB do índice de memória).

**Conclusões para o Cortex**: (1) separar conhecimento curado (ficheiros, instruções), memória
derivada (cartões, decisões, caderno) e transcrições (verdade de base); (2) uma camada injetada
pequena e tudo o resto por ferramenta visível com citações; (3) consolidação em segundo plano com
*diff* revisível; (4) substituir em vez de apagar; (5) isolamento por projeto por omissão;
(6) tudo legível pelo utilizador (Markdown/JSON) e índices como cache reconstruível — o que encaixa
no `cortex-store` atual.

---

## 4. Desenho proposto (1): Projetos com conhecimento partilhado

### 4.1 Princípios

1. **Camadas, do mais barato ao mais caro**: instruções (sempre) → caderno do projeto (sempre,
   curto) → decisões abertas/ativas (sempre) → memórias do projeto (as relevantes) → pesquisa nos
   chats irmãos e ficheiros (a pedido, por ferramenta).
2. **Automático mas visível e editável**: tudo o que a app escreve sobre o projeto aparece na página
   do projeto, com a origem (chat e mensagem), e o utilizador pode corrigir, fixar ou apagar.
3. **Isolamento por omissão**: o que é do projeto não sai do projeto (memórias, pesquisa de chats,
   caderno); o que é global entra no projeto só se o utilizador o permitir (como o
   *project-only memory* do ChatGPT).
4. **Local-first**: tudo em ficheiros JSON/Markdown na pasta de dados; embeddings opcionais (já
   existe infraestrutura em `grounding/embeddings.rs`); funciona com BM25 apenas.

### 4.2 Modelo de dados

Novos campos em `Project` (retrocompatíveis, `#[serde(default)]`) e novos ficheiros por projeto em
`chat/projects/<id>/`:

```mermaid
classDiagram
    class Project {
      +String id
      +String name
      +String instructions
      +String tone
      +String icon
      +Option~String~ library_id
      +ShareMode share_mode
      +MemoryIsolation memory
      +Vec~String~ pinned_files
      +Option~String~ repo_id
    }
    class Conversation {
      +String id
      +Option~String~ project_id
      +Option~String~ code_task_id
      +bool share_with_project
    }
    class ChatCard {
      +String conversation_id
      +String title
      +String summary
      +Vec~String~ topics
      +Vec~String~ open_questions
      +usize covers_upto
      +DateTime updated_at
    }
    class Notebook {
      +String markdown
      +Vec~Revision~ history
      +String last_writer
    }
    class Decision {
      +String id
      +String title
      +String statement
      +String rationale
      +DecisionStatus status
      +Option~String~ supersedes
      +SourceRef source
      +DateTime decided_at
    }
    class ProjectMemory {
      +String id
      +String text
      +String scope
      +SourceRef source
      +Option~DateTime~ valid_until
    }
    class SourceRef {
      +String conversation_id
      +usize message_index
    }
    class Library {
      +String id
      +Vec~Document~ documents
    }
    Project "1" --> "*" Conversation
    Project "1" --> "1" Notebook
    Project "1" --> "*" Decision
    Project "1" --> "*" ProjectMemory
    Project "1" --> "0..1" Library
    Conversation "1" --> "0..1" ChatCard
    Decision --> SourceRef
    ProjectMemory --> SourceRef
```

Valores: `share_mode` = `off` | `digest` (só cartões e caderno) | `full` (também pesquisa nas
mensagens dos chats irmãos); `memory` = `project_only` | `global_and_project`;
`DecisionStatus` = `proposed` | `accepted` | `superseded` | `rejected`; `ChatCard.covers_upto` é o
índice da última mensagem já resumida; `code_task_id` liga o chat a uma tarefa de código (secção 5).

Ficheiros: `chat/projects/<id>/notebook.md`, `notebook.history/<ts>.md`, `decisions.json`,
`cards/<conversation_id>.json`. As memórias continuam em `memory.rs` (com `scope =
project:<id>`), acrescentando `source` (conversa + índice), como o `conversation` que já existe
em `Filing`.

### 4.3 Como o conhecimento circula

```mermaid
flowchart LR
    subgraph Chat A
      A1[mensagens] --> A2[fim de turno / inatividade]
    end
    A2 -->|"resumidor (modelo barato ou local)"| C[ChatCard A]
    A2 -->|extração| D[Decisões propostas]
    A2 -->|extração| M[Memórias do projeto]
    C --> N[Caderno do projeto<br/>consolidação periódica]
    D -->|"utilizador aceita / auto se confiança alta"| DL[Registo de decisões]
    subgraph Chat B novo
      P[Prompt de sistema]
    end
    N -->|"sempre, ≤ 1 500 tokens"| P
    DL -->|"decisões aceites, ≤ 800 tokens"| P
    M -->|"relevantes à mensagem"| P
    C -->|"índice de cartões (título + 1 linha)"| P
    B2[ferramentas] -->|"search_project / read_chat"| A1
    P --> B2
```

1. **Cartão por chat** (`ChatCard`): gerado incrementalmente quando o chat fica inativo (p. ex.
   2 minutos após o fim de um turno) ou ao ser arquivado, só sobre as mensagens após
   `covers_upto`. Usa o modelo "utilitário" (o mesmo dos títulos) ou um modelo local; nunca bloqueia
   o turno. Substitui o atual `project_digest` (excerto de 400 caracteres).
2. **Extração de decisões e factos**: no mesmo passo, o resumidor devolve JSON com `decisions[]` e
   `facts[]`, cada um com o índice da mensagem de origem. As decisões ficam `proposed` e aparecem
   na página do projeto com "Aceitar / Editar / Rejeitar"; as que o utilizador escreveu
   explicitamente ("decidimos X") podem ser aceites automaticamente. Uma nova decisão sobre o
   mesmo tema marca a anterior como `superseded` (padrão ADR; evita contradições).
3. **Caderno do projeto**: documento Markdown vivo (secções sugeridas: Objetivo, Estado atual,
   Pessoas e papéis, Glossário, Próximos passos, Perguntas em aberto). É reescrito por
   **consolidação** (a partir dos cartões novos + decisões aceites) no máximo uma vez por hora ou a
   pedido ("Atualizar caderno"), mostrando um *diff* antes de gravar quando o utilizador editou à
   mão desde a última versão. O utilizador pode bloquear secções.
4. **No prompt de cada chat do projeto** (em `turn/engine/prompt.rs`): caderno (ESSENTIAL até um
   orçamento), decisões aceites (USEFUL), índice dos chats irmãos — título + uma linha (OPTIONAL),
   memórias do projeto relevantes (já existe). Assim, mesmo sem ferramentas, um chat novo "sabe" o
   que os outros fizeram.
5. **Recuperação a pedido**: `search_project` (nova) pesquisa, só dentro do projeto, cartões,
   mensagens dos chats irmãos (índice existente em `cortex-store/src/index.rs` com filtro
   `project_id`), caderno, decisões e biblioteca, com fusão BM25 + embeddings (reutilizar a RRF de
   `grounding/embeddings.rs`). `read_chat` passa a aceitar um intervalo de mensagens. As respostas
   citam a origem ("do chat *Orçamento Q3*, 12/11") com ligação clicável.
6. **Isolamento**: num projeto com `memory = project_only`, as memórias globais e as páginas de
   conhecimento globais não entram, e o que é aprendido fica com `scope = project:<id>`;
   `search_chats` dentro de um projeto passa a filtrar por projeto. Um chat pode sair da partilha
   (`share_with_project = false`).

### 4.4 UI — página do projeto

Substitui a vista *home* genérica por uma página de projeto com o compositor no topo:

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ 📁 Lançamento App v2                         [Definições] [Partilha: total ▾]  │
│ ┌──────────────────────────────────────────────────────────────────────────┐ │
│ │  Novo chat neste projeto…                                    [Enviar]      │ │
│ └──────────────────────────────────────────────────────────────────────────┘ │
│ [Caderno] [Decisões 4 • 2 propostas] [Ficheiros 12] [Chats 9] [Memórias 7]   │
├──────────────────────────────────────────────────────────────────────────────┤
│ CADERNO  (atualizado há 1 h por Cortex · ver histórico · editar)              │
│ ## Objetivo  …                                                                │
│ ## Estado atual  …                                                            │
│ ## Próximos passos  - [ ] …                                                   │
├───────────────────────────────┬──────────────────────────────────────────────┤
│ DECISÕES                      │ CHATS                                         │
│ ✔ Usar Postgres (12/11) ↗chat │ ● Orçamento Q3 — "Fechado em 42 k€…" 2 h      │
│ ? Mudar para pnpm  [Aceitar]  │ ○ Plano de marketing — "Três canais…"  ontem  │
│ ✖ Electron (substituída)      │   [Excluir da partilha]                       │
└───────────────────────────────┴──────────────────────────────────────────────┘
```

- **Caderno**: Markdown editável (reutilizar o editor de páginas de conhecimento,
  `webview/pages/app/pages/knowledge.ts`), histórico de versões e "quem escreveu". O caderno e as
  decisões nascem no envelope de artefactos ([relatório 09](09-artefactos.md), secção 6.7) e o caderno pode ser
  publicado no Hub por decisão do autor ([relatório 10](10-hub-de-dados-e-conhecimento-partilhado.md), secção 4.9).
- **Decisões**: lista com estado, origem e cadeia de substituição.
- **Ficheiros**: a biblioteca do projeto + ficheiros fixados (sempre no contexto, se pequenos).
  Com os artefactos, a aba passa a ter dois grupos, "Artefactos" (feitos no projeto) e "Ficheiros de
  referência" ([relatório 09](09-artefactos.md), secção 9.1). As "Fontes do projeto" e a política de publicação
  no Hub estão no [relatório 10](10-hub-de-dados-e-conhecimento-partilhado.md), secção 4.2.
- **Chats**: cartões com o resumo; ícone de "partilhado/excluído".
- **Memórias**: as `project:<id>`, editáveis.
- No chat, um **indicador "Contexto do projeto"** (na vista de contexto já existente,
  `prompt_parts`) mostra o que entrou: caderno, n decisões, n memórias, n chats.

---

## 5. Desenho proposto (2): Repositórios com tarefas em worktrees

### 5.1 Conceitos

- **Repositório**: uma pasta git escolhida pelo utilizador. É a unidade do pilar Código. Tem definições:
  ramo base, *scripts* de preparação/execução/arquivo, ficheiros a copiar, intervalo de portas,
  modelo/agente por omissão, modo de aprovação por omissão.
- **Tarefa**: a unidade de trabalho paralelo = um chat + uma worktree + um ramo (+ um PR). É o
  "*workspace*" do Conductor, a "*task*" do Codex/Jules, o "*agent*" do Cursor.
- **Execução** (*run*): um turno do agente dentro da tarefa (com custo, duração e estado).

Um repositório é também um `Project` (reutiliza o caderno, as decisões e a partilha da
secção 4): as tarefas de um repositório partilham o mesmo caderno ("como se corre isto",
"convenções descobertas") — o equivalente gerido do `AGENTS.md`, com a opção de o propor como
alteração ao próprio `AGENTS.md`.

### 5.2 Modelo de dados

```mermaid
erDiagram
    REPO ||--o{ TASK : contem
    REPO ||--|| PROJECT : "é um"
    REPO ||--o| REPO_SETUP : configura
    TASK ||--|| CONVERSATION : "conversa da tarefa"
    TASK ||--o| WORKTREE : "trabalha em"
    TASK ||--o| PULL_REQUEST : abre
    TASK ||--o{ CHECKPOINT : guarda
    TASK ||--o{ RUN : executa
    TASK ||--o{ REVIEW_COMMENT : recebe
    WORKTREE ||--o{ PORT_LEASE : reserva

    REPO {
      string id PK
      string project_id FK
      string root_path
      string default_branch
      string remote_url
      string forge "github|gitlab|gitea|none"
      string worktrees_dir "~/.local/share/cortex/worktrees/<repo>"
    }
    REPO_SETUP {
      string setup_script "ex.: npm ci"
      string run_script "ex.: npm run dev -- --port $CORTEX_PORT"
      string archive_script
      string copy_globs ".env*, .vscode/settings.json"
      int port_base
      int ports_per_task
      string default_agent "cortex|acp:claude-code|acp:codex|cli:..."
      string default_approval "ask|accept_edits|plan|auto"
    }
    TASK {
      string id PK
      string repo_id FK
      string conversation_id FK
      string title
      string status "draft|setting_up|running|needs_input|ready_for_review|changes_requested|pr_open|merged|archived|failed"
      string base_branch
      string base_commit
      string branch "cortex/<slug>"
      string agent
      datetime created_at
      datetime updated_at
    }
    WORKTREE {
      string task_id FK
      string path
      bool setup_ok
      string setup_log
      datetime last_used
    }
    PULL_REQUEST {
      string task_id FK
      int number
      string url
      string state "draft|open|merged|closed"
      string review "approved|changes requested|review required"
      string checks_summary
    }
    CHECKPOINT {
      string id PK
      string task_id FK
      int message_index
      string git_ref "refs/cortex/checkpoints/<task>/<n>"
      string label
    }
    RUN {
      string id PK
      string task_id FK
      datetime started
      int duration_ms
      int input_tokens
      int output_tokens
      float cost
      string outcome
    }
    REVIEW_COMMENT {
      string id PK
      string task_id FK
      string path
      int line
      string body
      bool sent_to_agent
      bool resolved
    }
    PORT_LEASE {
      string task_id FK
      int port
    }
```

Decisões de modelo:

- `Conversation` ganha `code_task_id: Option<String>`. O nome é este, e não `task_id`, porque
  `task_id` já existe para as tarefas agendadas (`cortex-store/src/store.rs` l. 83). O `workdir` continua a ser a fonte de verdade da pasta.
- Ficheiros: `chat/repos.json` e `chat/repos/<repo_id>/tasks/<task_id>.json`.
- **Worktrees fora do repositório e fora das pastas do utilizador**: hoje ficam ao lado do repo
  (`../<repo>-<slug>`), o que polui a pasta de projetos. Proposta: `<dados da app>/worktrees/<repo>/<slug>`
  (como Conductor, Codex app e Claude Code, que usam uma pasta própria), com a opção
  `.worktrees/` dentro do repo (ignorada via `.git/info/exclude`).
- **Checkpoints** sem tocar no ramo: antes de cada turno que edita, `git stash create` (ou
  `write-tree` com um índice temporário, incluindo não seguidos) e guardar o *commit* em
  `refs/cortex/checkpoints/<task>/<n>`. "Voltar a aqui" repõe a árvore e trunca a conversa (como o
  `/rewind` do Claude Code e os *checkpoints* do Cline/Cursor). Os *refs* morrem com a tarefa.

### 5.3 Ciclo de vida de uma tarefa

```mermaid
stateDiagram-v2
    [*] --> Rascunho: nova tarefa (título + prompt)
    Rascunho --> APreparar: iniciar
    APreparar --> AFalhar: setup falhou
    AFalhar --> APreparar: tentar de novo
    APreparar --> ATrabalhar: worktree + ramo + setup ok
    ATrabalhar --> PrecisaDeTi: aprovação / pergunta
    PrecisaDeTi --> ATrabalhar: respondido
    ATrabalhar --> ParaRever: turno terminou com alterações
    ParaRever --> ATrabalhar: comentários enviados ao agente
    ParaRever --> PRAberto: criar PR (push + gh/glab)
    PRAberto --> ATrabalhar: CI falhou / revisão pede alterações
    PRAberto --> Integrado: merge (app ou forja)
    ParaRever --> Integrado: merge local (squash/rebase) sem PR
    Integrado --> Arquivada: limpar worktree (ramo mantido ou apagado)
    ParaRever --> Arquivada: descartar
    Arquivada --> ATrabalhar: restaurar (recria worktree a partir do ramo)
    Arquivada --> [*]
```

```mermaid
sequenceDiagram
    autonumber
    actor U as Utilizador
    participant UI as Webview (repo board)
    participant RT as Rust (code::tasks)
    participant G as git
    participant ENV as setup (scripts, portas, .env)
    participant AG as Agente (motor Cortex / ACP / CLI)
    participant F as Forja (gh / glab)

    U->>UI: Nova tarefa "Adicionar login OAuth"
    UI->>RT: chat_task_create(repo, título, prompt, agente)
    RT->>G: fetch (opcional) + worktree add -b cortex/login-oauth DIR BASE
    RT->>ENV: copiar ficheiros (.env*), reservar portas, correr setup_script
    ENV-->>RT: log + ok
    RT-->>UI: evento task_status(running)
    RT->>AG: turno no workdir = worktree (AGENTS.md, caderno do repo)
    loop cada passo que edita
      RT->>G: checkpoint (refs/cortex/checkpoints/…)
      AG->>RT: editar / correr comando
      RT-->>UI: aprovação, se o modo pedir (badge "precisa de ti")
    end
    AG-->>RT: fim de turno
    RT->>G: diff base...HEAD + não confirmados
    RT-->>UI: task_status(ready_for_review) + notificação
    U->>UI: rever diff, comentar linhas, "Correr testes"
    UI->>RT: chat_task_run(test_script) no terminal da tarefa
    U->>UI: "Enviar comentários ao agente"
    UI->>AG: novo turno com os comentários (ficheiro:linha)
    AG-->>RT: correções
    U->>UI: Criar PR
    RT->>G: commit (mensagem gerada) + push -u
    RT->>F: gh pr create --base BASE --head cortex/login-oauth
    F-->>RT: URL, nº
    loop sondagem / foco na janela
      RT->>F: gh pr view --json state,reviewDecision,statusCheckRollup
    end
    F-->>UI: CI falhou → "Corrigir com o agente" (passa o log)
    U->>UI: Merge (squash)
    RT->>F: gh pr merge --squash --delete-branch
    RT->>ENV: archive_script, libertar portas
    RT->>G: worktree remove + (opcional) branch -D
    RT-->>UI: task_status(archived)
```

Pormenores do ciclo:

1. **Criação**: o nome do ramo vem do título (já existe `branch_name`/`create_worktree`); base =
   ramo por omissão do remoto atualizado (opção "a partir do meu HEAD atual"). Guardar
   `base_commit` para o *diff* do ramo.
2. **Preparação do ambiente** (inspirado em `conductor.json`, `.cursor/worktrees.json` e nos
   *local environments* do Codex): ficheiro `cortex.json` (ou `.cortex/worktree.json`) versionável
   no repo **e** definições locais por repo:
   - `setup`: comandos (`npm ci`, `uv sync`, `cargo fetch`), com registo visível;
   - `copy`: *globs* de ficheiros ignorados a copiar do checkout principal (`.env*`,
     `config/local.*`) — **copiados, nunca lidos pelo modelo** a não ser que o utilizador permita;
   - `ports`: N portas por tarefa a partir de uma base, expostas como `CORTEX_PORT`,
     `CORTEX_PORT_1…` no ambiente do terminal e do agente; o painel Terminal mostra "abrir
     localhost:4103";
   - `run`: comando do botão ▶ "Executar" (servidor de desenvolvimento);
   - `archive`: limpeza (parar contentores, apagar bases de dados de teste).
   Compatibilidade: ler também o **`.worktreeinclude`** (o formato comum ao Claude Code e ao Codex)
   e oferecer importar `.cursor/worktrees.json`, `conductor.json` e `.claude/launch.json`, para
   que um repositório já preparado para outras ferramentas funcione sem configuração.
   Partilha de dependências: sugerir `pnpm`/`uv`/`sccache` (caches globais) e, para Node, opção de
   *hardlink*/`cp --reflink` de `node_modules` quando o *lockfile* é igual.
3. **Trabalho**: o motor do Cortex (ferramentas `filesystem`/`bash` com raiz = worktree) ou um
   agente ACP/CLI com `cwd` = worktree. Limite de tarefas a correr em simultâneo (p. ex. 4,
   configurável) com fila — o `MAX_RUNNING = 8` do terminal passa a ser por tarefa.
4. **Revisão**: o painel Changes ganha o modo **"Ramo"** (`git diff <base_commit>...HEAD` + não
   confirmados), além de "Não confirmado" e "Último turno" (*diff* entre *checkpoints*).
   Comentários por linha que se enviam ao agente em lote (como o Conductor, Cursor e Codex);
   "Reverter ficheiro/hunk"; "Marcar como revisto" por ficheiro.
5. **Testes**: botão "Testes" que corre o `test` do `cortex.json` (ou deteta `npm test`,
   `cargo test`, `pytest`) no terminal da tarefa; resultado como *badge*; "Corrigir com o agente"
   envia a saída.
6. **PR**: commit com mensagem gerada a partir do *diff* + título da tarefa; `push`; `gh pr create`
   com corpo gerado (resumo, testes corridos, ligação "feito com Cortex"); estado e *checks* (já
   existe `pr_status`), sondado com *backoff* e ao ganhar foco.
7. **Merge**: `gh pr merge --squash|--merge|--rebase` (ou `glab mr merge`), ou *merge* local para
   repositórios sem forja. Antes, verificar conflitos com a base (`git merge-tree`) e oferecer
   "Atualizar a partir da base" (rebase feito pelo agente, com *checkpoint* antes).
8. **Limpeza**: ao integrar ou descartar, correr `archive`, libertar portas,
   `git worktree remove` e `git worktree prune`; o chat fica arquivado e pesquisável; "Restaurar"
   recria a worktree a partir do ramo (se ainda existir). Antes de remover, guardar um *snapshot*
   (commit em `refs/cortex/archive/<task>`) das alterações por confirmar, como o Codex e o Zed, para
   que restaurar seja sempre possível. **Nunca apagar automaticamente uma worktree com alterações
   por guardar ou por enviar** (o Cursor faz isso; o Claude Code e o Vibe não). Manter as N tarefas
   arquivadas mais recentes (por omissão 15) e limpar periodicamente as worktrees órfãs.

### 5.4 UI

**Barra lateral (pilar Código)**: em vez de "Sessions" plano, **repositórios** como grupos, com as
tarefas por baixo e um *badge* de estado:

```
CÓDIGO
 ▾ cortex-desktop                     ⟳ 2  ● 1  ✓ 1
     ⟳ Adicionar login OAuth          a trabalhar · 3 min · $0,41
     ● Corrigir crash no tray         precisa de ti
     ✓ Traduções pt-PT                para rever · +120 −14
     ⇡ Atualizar Tauri               PR #15 · CI ✓ · aprovado
 ▸ site-pessoal                       1
 + Adicionar repositório
```

Cores dos *badges* de PR iguais às do Claude Code e do Kilo, já habituais para quem usa essas
ferramentas: amarelo = CI pendente ou a falhar, verde = passou, roxo = integrado, cinzento =
rascunho ou fechado.

**Quadro do repositório** (página do repo): alternância **Lista | Quadro**. O quadro tem colunas
*A preparar/A trabalhar*, *Precisa de ti*, *Para rever*, *PR aberto*, *Integrado* (estilo Vibe
Kanban/Codex). Cada cartão: título, ramo, agente/modelo, tempo, custo, `+/−`, *badges* de testes e
CI, e ações rápidas (Abrir, Parar, Rever, Criar PR, Arquivar). No topo: "Nova tarefa" (com
"Executar N variantes" opcional: o mesmo prompt em 2–3 agentes/modelos, como o *best-of-N* do
Codex/Cursor, comparando *diffs* lado a lado — reutiliza `models/arena.rs`), caderno do repo, e
definições do ambiente.

**Vista de tarefa** (o chat atual de Code, alargado): cabeçalho com ramo → base, estado, portas e
botões *Executar*, *Testes*, *Rever*, *Criar PR*/*Merge*, *Abrir no editor*/*terminal externo*;
painéis existentes (Files, Changes, Terminal, Debug) mais **Checkpoints** (linha do tempo com
"voltar aqui") e **Plano** (o `update_plan` como lista de passos viva).

**Notificações**: quando uma tarefa passa a *precisa de ti* ou *para rever* (já existe
`unread` e `notify`), notificação do sistema e contagem no ícone do tabuleiro.

**Custos**: por execução e acumulado por tarefa e repositório (já existe `UsageTotals.cost`);
para agentes ACP/CLI, mostrar o que o agente reportar ou "não medido".

### 5.5 Segurança e isolamento

- Raízes permitidas por tarefa (a worktree) em vez de acrescentar cada worktree a
  `filesystem_allowed_roots` globais (hoje `send.ts` l. 40 acumula-as para sempre).
- Opção de correr o `bash` da tarefa num contentor Podman, a mesma tecnologia das máquinas dos
  agentes (relatório 07, `cortex-machines`): escrita só na worktree e em caches, rede configurável,
  sem `$HOME`. É o análogo do *sandbox* do Codex (Landlock/seccomp) e do Claude Code (bubblewrap no
  Linux), mas com uma só tecnologia de isolamento para Código e Agentes. O *bubblewrap* continua a
  servir o `run_code` do chat e fica como recurso quando não há Podman nem Docker.
- `.env` copiados ficam fora do que o modelo lê por omissão (lista de negação no conector
  `filesystem`), e nunca entram em *prompts* nem registos.
- `push`, `merge`, `branch -D` e `worktree remove` com alterações não confirmadas pedem sempre
  confirmação (já há a lista de comandos difíceis de desfazer).

---

## 6. Histórias de utilizador e casos de uso

### Projetos (conversa)

| # | História | Critério de aceitação |
|---|---|---|
| P1 | Como utilizador, quero que um chat novo no projeto saiba o que se decidiu noutros chats, sem eu repetir. | O prompt inclui o caderno e as decisões aceites; a vista de contexto mostra-o; perguntar "o que decidimos sobre X?" responde com citação do chat de origem. |
| P2 | Quero ver e corrigir o que a app "sabe" do projeto. | Caderno editável com histórico; decisões com Aceitar/Editar/Rejeitar; memórias do projeto editáveis. |
| P3 | Quero que um chat pessoal dentro do projeto não seja partilhado. | Interruptor "Excluir da partilha" por chat; o seu cartão e mensagens deixam de entrar no caderno e na pesquisa. |
| P4 | Quero que as memórias deste cliente não apareçam noutros projetos. | `memory = project_only`; testes garantem que `applies()`/`search_chats` não cruzam projetos. |
| P5 | Quero fixar o documento de requisitos para que esteja sempre presente. | Ficheiros fixados entram no prompt (até um orçamento) ou, se grandes, como resumo + pesquisa. |
| P6 | Quero perguntar "em que chat falámos do orçamento de março?". | `search_project` devolve chats e mensagens com ligação. |

### Código

| # | História | Critério de aceitação |
|---|---|---|
| C1 | Como programador, adiciono um repositório e lanço três tarefas em paralelo sem que se pisem. | Três worktrees e ramos distintos; o checkout principal fica intacto; cada uma com portas próprias. |
| C2 | Quero que cada worktree já arranque com `.env` e dependências. | `copy` e `setup` correm com registo visível; falha → estado *falhou* com "tentar de novo". |
| C3 | Quero ver num relance o que precisa de mim. | *Badges* na barra lateral e coluna "Precisa de ti"; notificação. |
| C4 | Quero rever o ramo inteiro, comentar linhas e mandar o agente corrigir. | Modo "Ramo" no Changes; comentários em lote enviados como um turno. |
| C5 | Quero desfazer o último passo do agente. | Linha do tempo de *checkpoints*; "Voltar aqui" repõe ficheiros e conversa. |
| C6 | Quero criar o PR, ver a CI e fazer *merge* sem sair da app. | PR via `gh/glab`; *checks* atualizados; botão *Merge* com estratégia; limpeza automática. |
| C7 | Quero comparar duas abordagens (Claude Code vs. motor Cortex). | "Executar 2 variantes" → duas tarefas irmãs; *diff* lado a lado; escolher uma arquiva a outra. |
| C8 | Quero planear antes de mexer. | Tarefa começa em modo Plano; o plano aprovado passa a lista de passos e o modo muda para Accept edits. |
| C9 | Quero saber quanto custou cada tarefa. | Custo por execução e total no cartão e na página do repositório. |
| C10 | Quero recuperar uma tarefa arquivada. | "Restaurar" recria a worktree a partir do ramo. |

---

## 7. Plano de implementação por fases

**Correspondência com o roteiro único**

| Fase deste relatório | Fase do roteiro único |
|---|---|
| 0. Higiene | R1 (raiz de ficheiros por conversa = permissões por sessão) e início de R3 |
| 3. Repositórios e tarefas | R3 |
| 4. Ambiente por worktree | R3 |
| 5. Revisão, checkpoints, PR e merge | R3 |
| 6. Agentes externos e variantes | Fim de R3; o `bash` em contentor usa a ligação Podman/Docker de R6 |
| 1. Projeto com caderno | R4 |
| 2. Decisões e pesquisa do projeto | R4 |

| Fase | Conteúdo | Módulos a tocar | Esforço |
|---|---|---|---|
| **0. Higiene** (rápida) | Guardar `base_commit`, repo de origem e ramo na conversa ao criar worktree; botão "Remover worktree"; deixar de acumular worktrees em `filesystem_allowed_roots` (raiz por conversa); modo "Ramo" no Changes (`diff base...HEAD`); `search_chats` filtrado por projeto quando o chat está num projeto. | `toolkit/code/workspace.rs`, `commands/code_commands.rs`, `webview/pages/app/chat/send.ts`, `chat/changes.ts`, `turn/builtins/recall.rs`, `cortex-store/src/index.rs` | S |
| **1. Projeto com caderno** | `ChatCard` incremental (modelo utilitário/local), substituir `project_digest`; `notebook.md` com histórico; `Project.share_mode`, `memory`; `share_with_project` por chat; página do projeto (Caderno, Chats, Ficheiros, Memórias); vista de contexto. | `cortex-store/src/store.rs` + `store/rendering.rs`, novo `grounding/project_notebook.rs`, `turn/engine.rs`, `turn/engine/prompt.rs`, `grounding/memory.rs`, `commands/knowledge_commands.rs`, `webview/pages/app/shell/projects.ts`, nova `webview/pages/app/pages/project-home.ts` | M |
| **2. Decisões e pesquisa do projeto** | Extração de decisões/factos com origem; `decisions.json` com estados e substituição; `search_project` (cartões + mensagens + caderno + biblioteca, BM25 + embeddings RRF); citações clicáveis. | `turn/builtins/recall.rs` + `schemas.rs`, `base/tool_names.rs`, `grounding/retrieval.rs`, `grounding/embeddings.rs`, `cortex-store/src/index.rs`, `project-home.ts` | M |
| **3. Repositórios e tarefas** | Entidades `Repo`/`Task` e ficheiros; comandos `chat_repo_*`, `chat_task_create/list/archive/restore`; worktrees em pasta da app; barra lateral agrupada por repo com *badges*; eventos de estado; fila e limite de concorrência. | novo `toolkit/code/tasks.rs`, `toolkit/code/workspace.rs`, `commands/code_commands.rs`, `handlers.rs`, `permissions/commands.toml`, `webview/pages/app/shell/chat-list.ts`, `shell/sidebar.ts`, `core/state.ts` | L |
| **4. Ambiente por worktree** | `cortex.json` (setup/run/archive/copy/ports/test); reserva de portas; cópia de ficheiros ignorados; registo do setup; ▶ Executar e Testes no cabeçalho; `MAX_RUNNING` por tarefa. | novo `toolkit/code/environment.rs`, `toolkit/terminal.rs`, `chat/terminal.ts`, `chat/chat-view.ts` | M |
| **5. Revisão, checkpoints, PR e merge** | *Checkpoints* em `refs/cortex/…` e "Voltar aqui"; comentários por linha enviados ao agente; reverter ficheiro/*hunk*; PR com corpo gerado; sondagem de CI; "Corrigir CI"; *merge* (`gh pr merge`/`glab mr merge`/local); limpeza automática; quadro Kanban. | novo `toolkit/code/checkpoints.rs`, `toolkit/code/pull_requests.rs`, `chat/changes.ts`, nova `webview/pages/app/pages/repo-board.ts` | L |
| **6. Agentes externos e variantes** | ACP com `session/load`/retoma e `cwd` = worktree por tarefa; agente por tarefa; "N variantes" via `arena.rs`; custos reportados pelos agentes; contentor Podman opcional para o `bash` da tarefa. | `models/acp.rs`, `models/agent_cli.rs`, `models/arena.rs`, `tools/connectors/bash.rs`, `toolkit/sandbox.rs` | M–L |

Ordem no roteiro único: 0 → 3 → 4 → 5 → 6 (R3, Código) e depois 1 → 2 (R4, Projetos). O código é o
maior diferenciador e a fase 0 já desbloqueia o uso real de worktrees. A ordem que este relatório
propunha antes, 0 → 3 → 1 → 4 → 5 → 2 → 6, intercalava o caderno (fase 1) logo a seguir à fase 3,
para as tarefas do repositório o reaproveitarem; continua a ser possível, porque R3 e R4 não
dependem um do outro.
Cada fase deve trazer testes em `toolkit/code/tests.rs` (repositórios temporários, como o teste de
worktrees existente) e uma linha em `docs/feature-parity.md`.

---

## 8. Riscos e mitigações

| Risco | Impacto | Mitigação |
|---|---|---|
| Disco e tempo de *setup* com muitas worktrees (`node_modules`, `target/`). | Alto | Limite de tarefas ativas; limpeza ao integrar; caches partilhadas (pnpm, uv, sccache); `cp --reflink`; aviso de espaço. |
| Colisão de portas, bases de dados ou serviços entre tarefas. | Médio | Reserva de portas por tarefa, variáveis `CORTEX_PORT*`; `archive` para limpar; documentação do padrão. |
| Fuga de segredos (`.env` copiado lido pelo modelo ou enviado a um fornecedor). | Alto | Cópia sem leitura; lista de negação no `filesystem`; nunca em *prompts*/registos; confirmação explícita. |
| Conflitos de *merge* entre tarefas paralelas no mesmo código. | Médio | Aviso de sobreposição de ficheiros entre tarefas abertas; `merge-tree` antes do *merge*; rebase assistido com *checkpoint*. |
| Resumos/decisões errados contaminam todos os chats do projeto ("envenenamento" da memória). | Alto | Decisões `proposed` até aceitação; origem sempre citada; caderno com histórico e *diff*; exclusão por chat; validade temporal (`valid_until`, `superseded`). |
| Custo e latência da sumarização automática. | Médio | Incremental (`covers_upto`), modelo utilitário ou local, só em inatividade, limites diários; desligável por projeto. |
| Prompt inchado com caderno + decisões + memórias. | Médio | Orçamentos por secção no `Prompt::fit` existente; secções OPTIONAL primeiro a sair; vista de contexto. |
| Agentes externos (ACP/CLI) com permissões e *sandbox* próprios, fora do controlo do Cortex. | Médio | Mostrar claramente "permissões do agente X"; forçar `cwd` = worktree; recomendar o modo de *sandbox* do próprio agente. |
| Divergência do estado (tarefa diz "PR aberto" mas foi fechado na forja; worktree apagada à mão). | Baixo | Reconciliação ao arrancar e ao focar: `git worktree list --porcelain`, `gh pr view`; estados "órfã". |
| Dependência de `gh`/`glab` autenticados. | Baixo | Já há *fallback* para a página de comparação; *merge* local para repos sem forja. |
| Complexidade de UI (dois modos de projeto). | Médio | Mesmo `Project` para ambos; a página do projeto ganha separadores de código quando há `repo_id`. |

---

## 9. Fontes

**Agentes de código**
- Claude Code: https://code.claude.com/docs/en/worktrees · https://code.claude.com/docs/en/desktop · https://code.claude.com/docs/en/agent-view · https://code.claude.com/docs/en/checkpointing · https://code.claude.com/docs/en/sandboxing · https://code.claude.com/docs/en/costs · https://claude.com/blog/claude-code-desktop-redesign
- Codex: https://learn.chatgpt.com/docs/environments/git-worktrees · https://learn.chatgpt.com/docs/environments/local-environment · https://learn.chatgpt.com/docs/sandboxing · https://developers.openai.com/codex/app/review · https://thenewstack.io/openais-codex-is-now-on-windows/
- Cursor / Grok Build: https://cursor.com/changelog/3-0 · https://docs.grok.com/build/agents-window/configuration/worktrees · https://testingcatalog.com/cursor-becomes-grok-build-with-a-rewritten-agents-window
- GitHub Copilot: https://docs.github.com/en/copilot/how-tos/use-copilot-agents/cloud-agent/review-copilot-prs · https://github.blog/ai-and-ml/github-copilot/how-to-orchestrate-agents-using-mission-control/ · https://github.blog/changelog/2026-04-01-research-plan-and-code-with-copilot-cloud-agent
- Jules: https://jules.google/docs/ · https://jules.google/docs/environment/
- Mistral Vibe: https://mistral.ai/en/news/mistral-vibe-2-0 · https://docs.mistral.ai/vibe/code/cli/agents · https://www.mistral.ai/news/vibe-agent
- Conductor: https://www.conductor.build/docs/reference/scripts · https://techcrunch.com/2026/11/04/meta-acquires-ai-coding-startup-conductor/
- Kilo Code: https://kilo.ai/docs/automate/agent-manager · Cline: https://docs.cline.bot
- Zed: https://zed.dev/docs/ai/parallel-agents.md · https://zed.dev/blog/terminal-threads
- Crystal/Nimbalyst: https://github.com/stravu/crystal · Claude Squad: https://github.com/smtg-ai/claude-squad · Sculptor: https://imbue.com/sculptor/ · OpenHands: https://docs.openhands.dev/openhands/usage/sandboxes/docker.md · Aider: https://aider.chat/docs/git.html · Vibe Kanban: https://github.com/BloopAI/vibe-kanban · Roo Code: https://roocode.com/blog/sunsetting-roo-code-extension-cloud-and-router

**Memória de projeto**
- ChatGPT: https://help.openai.com/en/articles/10169521 · https://help.openai.com/en/articles/8590148-memory-in-chatgpt
- Claude: https://support.claude.com/en/articles/9517075-claude-projects · https://support.claude.com/en/articles/11473015-retrieval-augmented-generation-rag-for-projects · https://support.claude.com/en/articles/11817273 · https://anthropic.com/engineering/components-of-agent-memory
- Mistral: https://docs.mistral.ai/le-chat/knowledge-integrations/projects · https://docs.mistral.ai/le-chat/knowledge-integrations/libraries · https://docs.mistral.ai/le-chat/knowledge-integrations/memories
- Perplexity: https://intercom.help/perplexity-ai/en/articles/10352961-what-are-spaces · https://alphasignal.ai/news/perplexity-rebuilds-projects-with-brain-memory-to-beat-stateless-ai-agents (fonte secundária)
- Gemini/NotebookLM: https://support.google.com/gemini/answer/16972047 · https://blog.google/innovation-and-ai/products/gemini-app/notebooks-gemini-notebooklm/
- Microsoft: https://support.microsoft.com/en-us/microsoft-365-copilot/how-microsoft-365-copilot-notebooks-works
- Letta: https://letta.com/blog/sleep-time-compute · mem0: https://arxiv.org/html/2504.19413v1 · Graphiti: https://github.com/getzep/graphiti · LangMem: https://langchain-ai.github.io/langmem/concepts/conceptual_guide

Ressalvas: os pormenores do Perplexity Brain vêm de fontes secundárias; a página "Knowledge" da
Mistral devolveu 404; a configuração do Conductor está descrita de formas diferentes em páginas
diferentes; os pormenores de *sandbox*, *checkpoints* e custos do Grok Build, Zed e OpenHands não
foram verificados.
