# Relatório 02 — Arquitetura e funcionalidades do Cortex Desktop

2026-12-15 · ramo `master`, commit `836e100` · auditoria só de leitura (nenhum código alterado)

> Este relatório segue a [visão canónica](VISAO-CANONICA.md). Resumo geral: [relatório principal](00-relatorio-principal.md).

**Nota de termos.** "Code", "Work", "sessão", "Connectors" e "workbench" são os nomes que estão hoje no código e na interface em inglês, e aparecem aqui quando descrevo o que existe. Nas propostas valem os termos canónicos: pilar **Código**, pilar **Chat**, **tarefa** (de código), **repositório**, **Ligações**, **máquina** do agente e **Decisor**.

**Como foi feito.** Li o README, `docs/architecture.md`, `docs/feature-parity.md`,
`docs/codebase-improvements.md` e o respetivo plano, `docs/agent-kernel-plan.md`,
`docs/review-coverage.md` e o `changelog.md`. Depois li o código: os cabeçalhos `//!` de todos os
módulos de `src-tauri/src/chat/`, os ficheiros-chave de cada pilar e as páginas e definições de
`webview/pages/app/`. Os números vêm de `git ls-files | xargs wc -l`, `grep -c` e pequenos scripts
Python (não há `cloc`, `tokei` nem `scc` instalados). Contam só ficheiros versionados. "Linhas"
são linhas físicas, com comentários incluídos.

**Visão de referência (do dono).** Uma "fábrica de software" com quatro pilares:

1. **Chat**: conversa normal.
2. **Projetos**: vários chats que partilham conhecimento e veem a informação uns dos outros.
3. **Código** (o modo "Code" da app atual): agente de programação ao estilo Claude Code ou Mistral Vibe. Um projeto é um
   repositório, e cada chat trabalha num PR diferente, em paralelo, com git worktrees.
4. **Agentes**: agentes autónomos, cada um no seu contentor ou VM, com uso do computador, browser
   e aplicações.

Por cima de tudo, conectores para os serviços que o utilizador usa.

---

## 0. Sumário executivo

- **A app é muito larga e pouco funda nos pilares da visão.** `feature-parity.md` conta
  315 linhas "Done" e 0 "Missing", e `review-coverage.md` conta 211/223 feitas. Mas o pilar
  **Código** tem só cerca de **1 570 linhas de Rust** (`toolkit/code*`, `toolkit/terminal.rs`) e o
  pilar **Projetos** menos de **500**. Só as funcionalidades de auto-melhoria (evals, ciclo de
  vida, aprendizagem, ferramentas escritas pelo agente com sandbox WASM) somam cerca de
  **8 900 linhas**. O mercado de agentes, o catálogo de skills e a importação de plugins somam
  mais **2 100**.
- **Worktrees existem, mas só a meio.** Ao criar uma sessão Code, uma caixa "In a new worktree"
  chama `git worktree add` (`chat/toolkit/code/workspace.rs:207`). Não há listagem, remoção,
  `prune`, merge nem vista de sessões paralelas. A pasta do worktree é acrescentada às **raízes
  globais** do conector de ficheiros a partir do **frontend** (`webview/pages/app/chat/send.ts:40-42`).
  Nunca é retirada e dá a todas as sessões acesso a todos os worktrees.
- **Os projetos partilham pouco.** Um `Project` (`crates/cortex-store/src/store.rs:332`) tem nome,
  instruções, tom, ícone, uma biblioteca e `share_chats`, que vem desligado por omissão. Com
  `share_chats` ligado, o "conhecimento partilhado" é um resumo refeito **a cada turno**:
  as 8 conversas mais recentes do projeto, cada uma reduzida aos primeiros 400 caracteres da
  última resposta (`store/rendering.rs:159`). Não há base de conhecimento do projeto nem
  pesquisa semântica entre os chats do projeto. Projetos e sessões Code são mundos separados
  (`shell/chat-list.ts:77`).
- **Os agentes não têm o seu próprio computador.** Têm muita configuração: persona, modelo e
  modelo de reserva, políticas de ferramentas, orçamento, caderno, organização hierárquica,
  tarefas agendadas, Slack, Discord e Telegram. Mas o isolamento só existe para o `run_code`,
  num contentor Podman **efémero por execução** com uma pasta *home* persistente
  (`toolkit/workbench.rs`). O uso do computador (`toolkit/computer.rs`) controla o **ecrã real
  do utilizador** com xdotool/ydotool. O browser é o Chrome do utilizador, com um perfil por
  agente. O conector `bash` corre **sem sandbox** no anfitrião.
- **Os conectores são uma boa base técnica com um catálogo quase vazio.** O registo, as
  aprovações e o MCP com OAuth estão sólidos (cerca de 15 000 linhas em `src-tauri/src/tools` e
  `crates/cortex-tools`). O catálogo tem **3 servidores MCP em destaque** (Chrome DevTools,
  Grafana, Open Targets) e 3 conectores nativos (ficheiros, shell, e-mail). Não há um clique
  para GitHub, GitLab, Google, Microsoft 365, Notion, Jira ou Linear.
- **Há demasiadas definições.** O diálogo tem 6 secções, cerca de 45 cartões e **58 entradas**
  no índice de pesquisa (`settings/index.ts:25`), ou seja, cerca de 60 definições com nome. Os
  controlos são cerca de 43 interruptores, 30 listas de escolha e 120 campos, mais 11 atalhos:
  mais de 200 (o relatório 03 contou cerca de 170 no ecrã e o 04 cerca de 230 por cartão; ver 3.1). A isto juntam-se definições espalhadas
  pelas páginas de Agentes, Conhecimento e Aprendizagem e por cada chat. Pelo menos
  **15 definições são duplicadas ou dispensáveis** (secção 3).
- **Conceitos sobrepostos.** "Agente" tem 5 significados. Há 11 mecanismos de extensão e
  3 sandboxes, e 9 sítios onde o conhecimento é guardado (secção 4.4).
- **A saúde do código é boa linha a linha.** As camadas são verificadas em CI. Há 805 testes
  Rust, nenhum ficheiro de produção com mais de 1 000 linhas e 9 *statics* justificados. A
  interface tem **57 testes para cerca de 26 000 linhas**, e os comandos IPC têm 3.
- **Desempenho.** Cada turno relê e decifra cerca de 10 ficheiros JSON e reabre até 8 conversas
  completas (`turn/engine.rs:530-592`). Durante o streaming, a interface reconstrói **a barra
  lateral inteira e o Markdown completo da resposta viva a cada frame**
  (`shell/main.ts:195`, `chat/chat-view.ts:350`), e por cima corre a tradução por
  `MutationObserver` (`core/i18n.ts`).
- **Recomendação central.** Reorganizar por **domínio** (Workspace/Repos, Sessões, Agentes,
  Conhecimento, Conectores, Plataforma) em vez de por camada técnica. Pôr cerca de 13 000
  linhas de funcionalidades periféricas atrás de *features* ou plugins e apagar cerca de 6 500.
  Investir o que sobra em worktrees com ciclo de vida, conhecimento de projeto e um *runtime*
  de agente num contentor com ecrã virtual.

---

## 1. Mapa da arquitetura atual

### 1.1 Componentes e fluxo de dados

```mermaid
flowchart LR
  subgraph UI["webview/ (TypeScript, sem framework, esbuild)"]
    shell["shell/ main, sidebar, search, projects"]
    chatui["chat/ chat-view, composer, transcript, live-turn, changes, terminal"]
    pages["pages/ agents, tasks, connectors, knowledge, libraries, skills, workflows, apps"]
    settings["settings/ 6 secções"]
    core["core/ api.ts, call.ts, state.ts, prefs.ts, i18n.ts, generated/ipc.ts"]
    other["quick ask, dictate, record (janelas próprias)"]
  end

  subgraph APP["src-tauri/src (crate da app)"]
    ipc["handlers.rs (gerado), 311 comandos"]
    subgraph CHAT["chat/ (motor, em camadas)"]
      L3["3: commands/, cli/, integrations/"]
      L2["2: turn/ (engine, host, builtins, subagents, hooks), automation/ (agents, org, tasks, skills, workflows, evals, lifecycle)"]
      L1["1: models/, grounding/, toolkit/, multimedia/, ui/"]
      L0["0: base/, storage/"]
    end
    tools["tools/ conectores: filesystem, bash, browser, MCP, email; aprovações; keychain"]
    winmods["janelas, tray, updater, quick_ask, dictation, inapp_browser, reset"]
  end

  subgraph CRATES["src-tauri/crates (sem Tauri)"]
    kernel["cortex-kernel: loop, aprovação, contexto, prompt, privacidade, evals"]
    store["cortex-store: conversas, índice, backups, versões, encriptação"]
    ctools["cortex-tools: contrato de conector, registo, exposição, credenciais"]
    traces["cortex-traces: SQLite de execuções"]
    sandbox["cortex-sandbox: wasmtime + Boa JS"]
    retr["cortex-retrieval: BM25"]
  end

  subgraph EXT["Exterior"]
    prov["Fornecedores LLM via rig (15) / Ollama / llama.cpp"]
    local["Modelos embutidos (candle): Qwen2, Whisper, BERT"]
    mcp["Servidores MCP / OpenAPI"]
    podman["Podman workbench / bubblewrap"]
    os["Ecrã, rato, teclado (computer use), Chrome do utilizador"]
    chatapps["Slack / Discord / Telegram"]
    apicli["Clientes da API local (OpenAI, Anthropic, Ollama, MCP)"]
    disk[("~/.config/.../chat/*.json, conversations/, index/, traces.sqlite")]
    kc[("Keychain do SO")]
  end

  UI -- "invoke(comando)" --> ipc --> L3
  L3 --> L2 --> L1 --> L0
  L2 -- "chat://event (stream)" --> UI
  L2 --> kernel
  L0 --> store --> disk
  L2 --> traces --> disk
  L2 --> tools --> ctools
  tools --> mcp
  tools --> kc
  L1 --> prov
  L1 --> local
  L1 --> podman
  L1 --> os
  L2 --> sandbox
  L1 --> retr
  L3 --> chatapps
  apicli --> L3
```

### 1.2 Um turno, do composer ao disco

```mermaid
sequenceDiagram
  participant C as Composer (send.ts)
  participant I as IPC chat_send
  participant E as turn/engine.rs
  participant P as prompt (engine/prompt.rs + kernel)
  participant M as Modelo (rig)
  participant R as runner (engine/runner.rs)
  participant T as Conectores / builtins / handlers
  participant S as cortex-store + traces
  C->>I: texto, modelo, modo, projectId, workdir, agentId
  I->>E: TurnRequest
  E->>S: load conversa, projects.json, instructions, memories, knowledge, skills, canvases, libraries, project_digest (até 8 conversas)
  E->>P: secções com orçamento (fit à janela)
  loop até não haver chamadas a ferramentas
    E->>M: stream
    M-->>C: chat://event text/reasoning (cada token)
    M->>R: tool calls
    R->>R: política, aprovação (cartão na UI), hooks, privacidade
    R->>T: chamada
    T-->>R: resultado (longo vai para tool-outputs/)
  end
  E->>S: grava conversa, backup diário, trace, título, reflexão
  E-->>C: done → refreshConversations + renderTranscript
```

### 1.3 As camadas do motor (`src-tauri/src/chat/`)

`scripts/check-layers.py` aplica a regra das camadas em CI, e a lista de exceções está vazia.

| Camada | Pasta | Ficheiros | Linhas | Papel |
|---|---|---|---|---|
| 0 | `base/` | 5 | 381 | eventos, nomes de ferramentas, aprovação |
| 0 | `storage/` | 11 | 2 722 | sync, vault, importações, uploads, auditoria |
| 1 | `models/` | 16 | 4 636 | fornecedores, router Auto, modelos embutidos, ACP, CLIs de agentes, arena |
| 1 | `grounding/` | 19 | 6 549 | memórias, páginas, bibliotecas, embeddings/Qdrant, pesquisa web, leitor, calendários |
| 1 | `toolkit/` | 26 | 10 576 | sandbox, workbench, script tools, OpenAPI, computer use, browser, code, canvases, folhas |
| 1 | `multimedia/` | 8 | 3 561 | imagens, voz, vídeo, animação, gravação, Hex |
| 1 | `ui/` | 3 | 625 | idioma da UI, pacote de emoji Fluent |
| 2 | `turn/` | 36 | 10 624 | motor do turno, handlers, subagentes, hooks, functions, ferramentas diferidas |
| 2 | `automation/` | 27 | 9 511 | agentes, org, tarefas, workflows, skills, plugins, mercado, evals, ciclo de vida |
| 3 | `commands/` (+`commands.rs`) | 18 | 5 201 | 285 comandos IPC |
| 3 | `cli/` | 4 | 1 538 | `-p`, `chat`, `config` |
| 3 | `integrations/` | 14 | 3 989 | API local (OpenAI, Anthropic, Ollama, Responses, MCP, widget), Slack, Discord, Telegram, partilha |
| — | `state.rs` | 1 | 298 | turnos em curso |
| | **Total `chat/`** | **189** | **≈60 200** | |

### 1.4 Dimensões

**Totais (ficheiros versionados).**

| Área | Linhas | Notas |
|---|---|---|
| Rust, crate da app (`src-tauri/src`) | 74 506 | |
| Rust, crates (`src-tauri/crates/*`) | 15 707 | kernel 2 348 · store 3 681 · tools 6 531 · sandbox 1 930 · traces 1 028 · retrieval 189 |
| **Rust total** | **90 213** | ≈24 400 são testes (11 574 em ficheiros `tests.rs` e 12 831 em módulos `#[cfg(test)]`): **≈65 800 de produção** |
| TypeScript (`webview/`) | 26 572 | 709 são testes; `pages/app/` tem 25 900 linhas em 139 ficheiros |
| CSS | 2 457 | 59 ficheiros em `webview/styles/app/`, mais `static/styles/` |
| Scripts, e2e, extensão | 1 742 + 734 + 191 | |
| Traduções | 2 569 *strings* × 5 línguas | `src-tauri/i18n/catalog.json`, traduzidas por modelo |
| Dependências | 918 crates no `Cargo.lock`; 4 + 4 pacotes npm | |

**Interface por pasta (`webview/pages/app/`).**

| Pasta | Ficheiros | Linhas |
|---|---|---|
| `chat/` (+ `composer/` 2 174) | 43 | 7 596 |
| `pages/` | 18 | 5 084 |
| `settings/` | 11 | 4 100 |
| `core/` | 18 | 2 164 |
| `ui/` | 14 | 1 779 |
| `canvas/` | 7 | 1 650 |
| `shell/` | 9 | 1 525 |
| `voice/` | 10 | 1 109 |
| `theme/` | 5 | 1 066 |

**Peso de cada pilar no código (produção, aproximado).**

| Pilar | Rust | TS | Onde |
|---|---|---|---|
| Chat (motor, histórico, composer) | ≈16 000 | ≈9 500 | `turn/`, `cortex-store`, `cortex-kernel`, `chat/`, `shell/` |
| Projetos | ≈150 | 172 | `Project` em `cortex-store/src/store.rs`, `project_digest`, `shell/projects.ts` |
| Código | ≈1 570 (+870 ACP/CLIs, +480 importação) | ≈800 | `toolkit/code*`, `toolkit/terminal.rs`, `chat/changes.ts`, `terminal.ts`, `coderun.ts` |
| Agentes | ≈6 500 | ≈1 700 | `automation/agents*`, `org.rs`, `tasks*`, `turn/subagents.rs`, `toolkit/{workbench,computer,webpage}.rs`, `pages/agents.ts`, `agentpanel.ts`, `tasks.ts` |
| Conectores e ferramentas | ≈15 200 (com testes) | ≈1 300 | `src-tauri/src/tools/`, `crates/cortex-tools`, `pages/connectors.ts`, `settings/permissions.ts` |
| Auto-melhoria (evals, ciclo de vida, aprendizagem, script tools, WASM) | ≈8 900 | ≈500 | `automation/{evals,lifecycle,learning}*`, `toolkit/script_tools/`, `toolkit/proposals.rs`, `cortex-sandbox`, kernel `evals.rs`/`lifecycle.rs` |

**Maiores ficheiros (testes incluídos, porque também têm de ser mantidos).**

| Ficheiro | Linhas | Nota |
|---|---|---|
| `chat/turn/engine/turn_tests.rs` | 1 726 | testes |
| `chat/toolkit/script_tools/tests.rs` | 1 536 | testes de uma funcionalidade periférica |
| `crates/cortex-tools/src/registry/tests.rs` | 1 236 | testes |
| `chat/toolkit/sandbox.rs` | 997 | bubblewrap, Podman e local num só ficheiro |
| `chat/automation/skills.rs` | 988 | |
| `chat/automation/tasks.rs` | 983 | |
| `chat/automation/plugins.rs` | 958 | importar plugins Claude (candidato a sair) |
| `chat/integrations/api_server/mod.rs` | 920 | |
| `chat/grounding/libraries.rs` | 920 | |
| `chat/turn/engine.rs` | 904 | centro de gravidade |
| `chat/multimedia/media.rs` | 896 | |
| `chat/storage/sync.rs` | 883 | sync encriptado próprio |
| `chat/toolkit/webpage.rs` | 877 | browser real |
| `chat/automation/evals.rs` | 859 | |
| `tools/connectors/mcp.rs` | 776 | |
| `webview/pages/app/pages/agents.ts` | 723 | maior ficheiro TS |
| `webview/pages/app/chat/turn-actions.ts` | 720 | |
| `webview/pages/app/pages/tasks.ts` | 698 | |
| `webview/pages/app/settings/permissions.ts` | 665 | |

### 1.5 Pontos quentes de dependências

**Internas, em Rust** (número de referências `crate::chat::<módulo>`):

| Módulo | Referências | Leitura |
|---|---|---|
| `commands` | 287 | quase tudo vem de `handlers.rs`, que é gerado; é normal |
| `at_rest` | 176 | todas as leituras passam pela encriptação; é bom que exista um único caminho, mas cada leitura custa (1.7) |
| `store` | 99 | |
| `error` | 93 | |
| `script_tools` | **87** | as ferramentas escritas pelo agente infiltram-se em muitos sítios (prompt, runner, ciclo de vida, evals, nomes); são caras de manter para o valor que dão |
| `traces` | 78 | a atribuição de traces está espalhada pelo motor (`engine.rs:557-574`) |
| `providers`, `agents`, `skills`, `libraries`, `memory` | 70, 69, 64, 60, 59 | |

- `commands/knowledge_commands.rs` tem **48 comandos** e mistura memórias, páginas, instruções,
  projetos, skills, plugins, aprendizagem e o registo de artefactos. É o ficheiro de comandos
  "saco de gatos".
- 29 ficheiros de `chat/` importam `crate::tools::`. Os conectores concretos continuam na crate
  da app.

**Internas, em TS.** Os módulos mais importados são `ui/h` (76), `ui/overlay` (63), `ui/icons` e
`core/call` (59 cada), `ui/ui` (52), `core/api` (51) e `core/state` (49). `state.ts` é um
singleton global mutável que todas as vistas leem e alteram.

**Externas, as mais pesadas.** `candle-*` e `tokenizers` (modelos embutidos), `wasmtime` e
`wasmtime-wasi` (sandbox de script tools), `tauri` com 8 plugins, `rig-core`, `rmcp` fixado em
`=3.12.0`, `axum` (API local e partilha), `lettre` com `async-imap` e `aws-lc-rs` (compila C),
`scraper`, `calamine` com `rust_xlsxwriter`, e `rusqlite` (traces). Candle e wasmtime são os
grandes contribuintes para o tempo de compilação e o tamanho do binário, e servem
funcionalidades secundárias à visão.

### 1.6 Superfície IPC e janelas

- **311 comandos `#[tauri::command]`**: 285 no chat e o resto em reset, browser integrado,
  ditado, janelas e tray. Os que têm mais comandos são `knowledge` (48), `agents` (28),
  `settings` (27), `conversations` (25), `tools` (25) e `code` (24). As permissões são geradas
  por `scripts/generate-commands.py` e verificadas por `src-tauri/tests/ipc_surface.rs`.
- **Janelas.** A janela principal tem os modos Work, Code e Agents. Há ainda o Quick ask
  (`static/search.html`), o ditado (`dictate.html`), a gravação (`record.html`), o browser
  integrado e um chat em janela própria (`__CORTEX_SOLO_CHAT`).
- **CLI.** `cortex-desktop -p`, `cortex-desktop chat` e `cortex-desktop config`, todos em
  `chat/cli/`.
- **API local.** Endpoints compatíveis com OpenAI, Anthropic, Ollama e Responses, um endpoint
  MCP e um widget web (`chat/integrations/api_server/`).

### 1.7 Desempenho: o que se vê no código

1. **Cada turno volta a ler o estado do disco.** `turn/engine.rs:530-592` carrega, a cada turno,
   `projects.json`, `instructions.json`, `memories.json`, `knowledge.json`, a lista de skills, os
   canvases e as bibliotecas, todos selados por `at_rest`. Com `share_chats` ligado, chama ainda
   `project_digest`, que percorre o índice e faz parse de até 8 conversas completas. Não há
   cache com invalidação.
2. **Durante o streaming, a interface redesenha tudo a cada frame.** Cada token chama
   `changed()`, que agrupa os eventos por `requestAnimationFrame`. A seguir, `renderSidebar()` e
   `renderMain()` correm (`shell/main.ts:195`), e `ChatView.update()` faz
   `clear(liveSlot, renderLiveTurn(...))` (`chat/chat-view.ts:350`), que volta a converter
   **todo** o Markdown da resposta. Numa resposta longa, o custo é O(n²). A barra lateral é
   reconstruída 60 vezes por segundo sem ter mudado.
3. **A tradução da UI corre sobre o DOM** (`core/i18n.ts`): um `MutationObserver` substitui o
   texto dos nós. Somado ao ponto 2, corre sobre cada nó recriado em cada frame.
4. **Pontos positivos.** O índice de conversas (`cortex-store/src/index.rs`) só volta a ler
   ficheiros alterados. A barra lateral mostra 30 chats. Há compactação de contexto aos 60% da
   janela, e as ferramentas passam a carregar a pedido a partir de cerca de 30.

---

## 2. Inventário de funcionalidades

A maturidade é avaliada **face à visão dos quatro pilares**, não face à tabela de paridade:

- **Completa**: funciona de ponta a ponta, com testes ou verificação ao vivo documentada.
- **Parcial**: existe, mas falta uma parte essencial para o uso pretendido.
- **Stub**: há esqueleto, texto de ecrã ou dados, mas a funcionalidade real não existe.

A coluna "UI" diz como o utilizador lá chega.

### 2.1 Pilar 1 — Chat (modo Work)

| Funcionalidade | Onde vive | Maturidade | UI |
|---|---|---|---|
| Chat com streaming, raciocínio, Stop, retomar resposta cortada | `chat/turn/engine.rs`, `engine/steps.rs`, `cortex-kernel/src/agent_loop.rs`; `webview/.../chat/chat-view.ts`, `live-turn.ts`, `transcript.ts` | Completa | Ecrã inicial → escrever; Ctrl+N |
| Modos de aprovação Auto / Aceitar edições / Plano / Perguntar | `cortex-kernel/src/approval.rs`, `chat/base/approval.rs`, `chat/approvals.ts` | Completa | Menu de modo no composer; Shift+Tab |
| Rápido / Pensar, modelo por chat, `@modelo`, Auto (router) | `models/router.rs`, `chat/chat-settings.ts`, `composer/pickers.ts` | Completa | Composer → modelo; menu do chat → Chat settings |
| Steering (Enter) e fila (Alt+Enter) persistente | `commands/conversations_commands.rs`, `chat/queue.ts` | Completa | Composer enquanto corre |
| Comandos `/` (10) e skills, `{{variáveis}}`, melhorar prompt (Ctrl+E), autocompletar | `composer/menus.ts`, `suggestions.ts`, `chat/promptvars.ts`, `improve.ts` | Completa | `/` no composer; + → Improve prompt |
| Sugestões de seguimento | `commands/conversations_commands.rs` (`chat_follow_ups`) | Completa | Depois de cada resposta (Definições → Geral) |
| Ramos, editar, versões de respostas, comparar versões, apagar trocas | `cortex-store/src/store/editing.rs`, `versions.rs`; `chat/turn-actions.ts` | Completa | Ações por mensagem |
| Comparar 2–3 modelos, arena cega, leaderboard Elo | `chat/compare-view.ts`, `models/arena.rs` | Completa (periférica) | Seletor de modelos; `/leaderboard` |
| Pesquisa global Ctrl+K e paleta de comandos; modo de pesquisa (Onyx) | `shell/search.ts`, `grounding/search_all.rs` | Completa | Ctrl+K; Ctrl+Shift+F |
| Fixar, arquivar, etiquetas, filtros, ordenação, vista em cartões | `shell/chat-list.ts`, `pages/chatspage.ts` | Completa | Barra lateral; página Chats |
| Chats temporários | `cortex-store`, `send.ts` | Completa | Botão "fantasma" no ecrã inicial |
| Contexto: compactação, limpeza de resultados, vista de contexto | `turn/engine/compaction.rs`, `cortex-kernel/src/context.rs` | Completa | `/context`; medidor no cabeçalho |
| Canvases com versões, folhas de cálculo (Excel), Mermaid, Marp, mini-apps em sandbox | `toolkit/canvas.rs`, `sheets.rs`, `webview/.../canvas/` | Completa | + → Canvas; painel lateral; página Apps (Preview). Evolução proposta no [relatório 09](09-artefactos.md) |
| Exportar (MD, JSON, HTML, PDF, imagem), importar ChatGPT/Claude | `commands/exports_commands.rs`, `storage/import.rs` | Completa | Menu do chat; Definições → Perfil |
| Partilha por link na LAN, com QR | `integrations/share.rs` | Completa (alcance limitado) | Menu do chat → Partilhar |
| Pesquisa profunda com subagentes | `turn/subagents.rs` | Completa | Ferramenta `delegate`; passos expansíveis |

### 2.2 Pilar 2 — Projetos

| Funcionalidade | Onde vive | Maturidade | UI |
|---|---|---|---|
| Criar projeto (nome, ícone, tom, instruções) | `cortex-store/src/store.rs:332`, `shell/projects.ts` | Completa | Barra lateral → Projects → + |
| Ficheiros do projeto como biblioteca | `Project.library_id`, `commands/knowledge_commands.rs` (`chat_project_library`) | Completa | Definições do projeto → ficheiros |
| "Os chats veem-se uns aos outros" (`share_chats`) | `store/rendering.rs:159` (`project_digest`), `turn/engine/prompt.rs:100` | **Parcial**: 8 chats × 400 caracteres da última resposta, desligado por omissão, recalculado a cada turno | Interruptor nas definições do projeto |
| Factos com âmbito de projeto (`project:<id>`) | `grounding/memory.rs:36,189` | Parcial: só quando o modelo decide gravar | Página Conhecimento |
| `search_chats` com filtro de projeto | `turn/builtins/recall.rs:24,164` | Parcial: substring exata, sem semântica | Implícito (ferramenta do modelo) |
| Base de conhecimento do projeto (decisões, glossário, estado) | — | **Inexistente** | — |
| Projeto = repositório; sessões Code dentro do projeto | — (Code filtra `!c.projectId`, `shell/chat-list.ts:77`) | **Inexistente** | — |
| Painel do projeto (chats, ficheiros, tarefas, agentes) | só a lista de chats em `shell/projects.ts:37` | Stub | Clicar no projeto → ecrã inicial do projeto |

### 2.3 Pilar 3 — Código (modo Code na app atual)

| Funcionalidade | Onde vive | Maturidade | UI |
|---|---|---|---|
| Sessão ligada a uma pasta; `AGENTS.md`/`CLAUDE.md`/`VIBE.md` no prompt; ramo e `git status` | `toolkit/code.rs:13-25` | Completa | Modo Code (Ctrl+Shift+2) → escolher pasta |
| Painéis Ficheiros, Alterações (diff unificado ou lado a lado), Terminal (comandos em segundo plano), Debug | `toolkit/code/workspace.rs`, `toolkit/terminal.rs`; `chat/changes.ts`, `terminal.ts` | Completa | Botões no cabeçalho do chat |
| Commit; abrir PR/MR (gh, glab); estado do PR e CI | `toolkit/code/workspace.rs:180-201`, `code/pull_requests.rs` | Completa (hosts desconhecidos: manual) | Painel Alterações |
| Worktree por sessão nova | `toolkit/code/workspace.rs:207-271`; UI `chat/home-view.ts:60-71`, `send.ts:36-46` | **Parcial**: só cria. Não lista, remove, faz `prune` nem merge; a pasta fica ao lado do repositório; a permissão vai para as raízes globais | Caixa "In a new worktree" no ecrã inicial do Code |
| Sessões paralelas | turnos concorrentes já suportados (`chat/state.rs`, jornada e2e `multitask.py`) | Parcial: não há vista de sessões, PRs ou estados | Barra lateral (lista simples) |
| Executar blocos de código das respostas | `chat/coderun.ts`, `toolkit/sandbox.rs` | Completa | Botão Run nos blocos |
| Agentes de programação externos como "modelos" (Claude Code, Codex, Gemini CLI, ACP) | `models/agent_cli.rs`, `models/acp.rs` | Parcial: Claude Code verificado; Codex e Gemini só contra *stand-ins* | Seletor de modelos; Definições → Fornecedores → ACP |
| Importar sessões do Claude Code ou Codex | `storage/coding_import.rs` | Completa | Definições → Perfil |
| Hooks antes e depois das ferramentas | `turn/hooks.rs` | Completa | Definições → Permissões → Hooks |
| Isolamento da sessão (FS e shell só no worktree) | — (`tools/connectors/filesystem.rs:23` e `bash.rs:54` usam raízes globais; bash sem sandbox) | **Inexistente** | — |
| Ciclo de CI (esperar pelos checks, corrigir, voltar a fazer push), revisão do diff com comentários, índice de símbolos/LSP | — | Inexistente | — |
| "Extensions" no modo Code | `shell/sidebar.ts:151` (é a página Connectors com outro nome) | Duplicado | Barra lateral do Code |

### 2.4 Pilar 4 — Agentes

| Funcionalidade | Onde vive | Maturidade | UI |
|---|---|---|---|
| Agente: persona, modelo e modelo de reserva, Think, ferramentas permitidas/perguntar/bloqueadas, skills, bibliotecas, segredos, lembrete, *starters* | `automation/agents.rs:20-92`; `pages/agents.ts`, `agentpanel.ts` | Completa | Modo Agents (Ctrl+Shift+3) → New agent / All agents |
| Rascunho de agente a partir de uma frase | `automation/agents/drafting.rs` | Completa | "Draft agent" |
| Caderno próprio, orçamento mensal, gastos | `agents/notebook.rs`, `agents/budget.rs` | Completa | Página do agente |
| Equipas, grupos, organização hierárquica (`reports_to`, `manage_agents`), mensagens entre agentes | `agents/team.rs`, `automation/org.rs`, `turn/engine/routing.rs` | Completa (sobredimensionada para uso pessoal) | Página do agente → membros / gestão |
| Tarefas agendadas: hora, cron, pasta, RSS, webhook de saída; calendário de execuções | `automation/tasks*.rs`, `src-tauri/src/schedules.rs`; `pages/tasks.ts` | Completa | Scheduled (Work e Agents) |
| Contentor por agente | `toolkit/workbench.rs` (Podman, imagem local, `--userns=keep-id`, GPU por CDI) | **Parcial**: contentor **por execução de `run_code`**, com *home* persistente; só Linux; o shell, o browser e o computer use ficam fora | Definições → Permissões → Agent workbench; página do agente → Reset |
| Browser com sessão própria | `toolkit/webpage.rs` (`browser_view`, `browser_act`) | Parcial: Chrome do utilizador com perfil por agente, no anfitrião | Página do agente → "Open the browser" |
| Uso do computador | `toolkit/computer.rs` | **Parcial face à visão**: controla o **ecrã real** (xdotool, grim, cliclick); não dá para paralelizar; só X11 verificado | Definições → Permissões → Computer use |
| Ensinar uma tarefa gravando-a | `multimedia/recorder.rs`, `webview/pages/record.ts` | Completa (periférica) | Pílula Recording |
| Alcançar agentes por Slack, Discord, Telegram | `integrations/{slack,discord,telegram,platform}.rs` | Parcial: testado só contra *stand-ins* | Definições → Geral |
| Mercado de agentes da comunidade, pacotes de agente | `automation/agent_market.rs`, `agents/bundles.rs`; `pages/agent-market.ts` | Completa (periférica) | Agents → mercado |
| Execução longa com estado (pausa/retoma, fila de trabalho, caixa de entrada, vista ao vivo do ecrã do agente) | — | **Inexistente** | — |

### 2.5 Transversais

**Conhecimento.**

| Funcionalidade | Onde vive | Maturidade | UI |
|---|---|---|---|
| Factos (memória) com categorias, importância, confiança e âmbito | `grounding/memory.rs` | Completa | Context → Knowledge → Facts |
| Páginas de conhecimento | `grounding/knowledge.rs` | Completa | Context → Knowledge → Pages |
| Bibliotecas: BM25 + embeddings, reranking, Qdrant opcional, pastas espelhadas, OCR, Tika/Docling, arquivos, páginas web | `grounding/libraries*.rs`, `embeddings*.rs`, `extraction.rs`, `cortex-retrieval` | Completa | Context → Libraries; `#` no composer |
| Pesquisa web (sem chave, SearXNG, Brave, Tavily), leitor, favicons, cartões | `grounding/search.rs`, `reader.rs`, `preview.rs`, `favicon.rs` | Completa | Automático; Definições → Fornecedores → Web search |
| Instruções globais | `cortex-store` (`instructions.json`) | Completa | Context → Instructions |
| Skills (com ficheiros, versões, catálogos), workflows (versões, produção, aprovação) | `automation/skills.rs`, `skill_catalog.rs`, `workflows.rs` | Completa | Context → Skills / Workflows; `/` |
| Aprendizagem automática, revisão semanal, evals diários, ciclo de vida, `propose_change` | `automation/{learning,lifecycle,evals}*`, `toolkit/proposals.rs` | Completa (periférica, cara) | Knowledge → Learning |
| Calendários e contactos (ICS/VCF) | `grounding/calendar.rs` | Completa | Definições → Permissões |

**Conectores e ferramentas.**

| Funcionalidade | Onde vive | Maturidade | UI |
|---|---|---|---|
| Registo de conectores, políticas, aprovações, exposição *fail-closed*, keychain | `crates/cortex-tools`, `src-tauri/src/tools/` | Completa | Context → Connectors |
| MCP (stdio, HTTP, OAuth, cache, vetting), carregamento diferido acima de cerca de 30 ferramentas | `tools/connectors/mcp*`, `turn/deferred.rs` | Completa | Connectors → Add; Definições → Permissões → MCP servers (duplicado) |
| E-mail IMAP/SMTP (id `proton_mail`) | `tools/connectors/email*` | Completa | Connectors → Email |
| Servidores OpenAPI, ferramentas próprias (scripts), Functions (filtros/pipes), script tools escritas pelo agente (WASM) | `toolkit/openapi.rs`, `custom_tools.rs`, `turn/functions.rs`, `toolkit/script_tools/`, `cortex-sandbox` | Completa, mas **4 mecanismos sobrepostos** | Definições → Permissões e Ferramentas |
| Catálogo de conectores | `webview/shared/connector-catalog.json` (3 nativos + 3 MCP) | **Stub face à visão** | Connectors → Catalog |
| Conectores indexados numa biblioteca | `grounding/libraries/connectors.rs` | Completa | Libraries → de um conector |
| Vault de segredos por agente; filtro de dados pessoais | `storage/vault.rs`, `cortex-kernel/src/privacy.rs` | Completa | Definições → Permissões |

**Automação.** Está descrita no pilar Agentes: tarefas, gatilhos, webhooks, workflows e hooks.

**Voz.**

| Funcionalidade | Onde vive | Maturidade | UI |
|---|---|---|---|
| Ditado, ler em voz alta, conversa por voz (VAD, pausa), orb animado | `multimedia/audio.rs`, `media.rs`; `webview/.../voice/`, `theme/orbgl.ts` | Completa | Microfone no composer; `/voice` |
| Wake word, "ditado em qualquer sítio" (atalho global), Hex como motor | `voice/wakeword.ts`, `src-tauri/src/dictation.rs`, `multimedia/hex.rs` | Completa (periférica) | Definições → Áudio |
| Whisper embutido | `models/local_models/speech.rs` | Completa | Definições → Fornecedores → Built-in models |

**Multimédia.** Geração e edição de imagem (`media.rs`; edição *parcial* segundo a paridade),
vídeo (`videogen.rs`, testado só contra *stand-in*), animações HyperFrames/Manim
(`animation.rs`) e vídeo como anexo (`video.rs`). Chega-se lá por + → Create an image ou pelas
ferramentas do modelo.

**Modelos.** 15 fornecedores rig mais compatíveis com OpenAI (`models/providers.rs`), modelos
embutidos em candle (CPU), servidor local de modelos com fila, modelo de reserva, modelo revisor e
Auto (rápido/forte). Ficam em Definições → Fornecedores e modelos.

**Dados e plataforma.** Encriptação em repouso (`storage/at_rest.rs`, `cortex-store/src/at_rest.rs`),
backups diários e lixo de 30 dias, deteção de danos, sync encriptado por pasta
(`storage/sync.rs`), registo de atividade (`storage/audit.rs`), diagnóstico sem conteúdo,
atualizações com canal stable ou preview, migração do Lumo (`rename_migration.rs`). Estão em
Definições → Perfil e Geral.

**Integrações.** API local (OpenAI, Anthropic, Ollama, Responses, MCP, widget), ligações
`cortex://` (e `proton-lumo://`), extensão de browser (`extension/`, 191 linhas) e CLI.

**Aparência.** Tema, cor de destaque, fundo e paleta, backdrop WebGL com véu, material "Liquid
Glass", emoji Fluent (pacote descarregável), legibilidade (tamanho do texto, zoom, contraste,
movimento), RTL e 5 línguas. Ficam em Definições → Aparência.

**Código morto encontrado.** `PlaceholderPage` e o mapa `PLACEHOLDERS`
(`webview/pages/app/pages/connectors.ts:346-411`). Todas as páginas já têm classe própria
(`shell/main.ts:90-111`), e os textos estão desatualizados ("Agents are not available yet",
"Memory is not available yet"). Também `Schedule::plan` em `src-tauri/src/schedules.rs`, que só
os testes compilam.

---

## 3. Definições visíveis ao utilizador: contagem e triagem

### 3.1 Contagem

| Fonte | Contagem |
|---|---|
| Secções do diálogo (`settings/index.ts:15`) | 6: Perfil, Fornecedores e modelos, Áudio, Permissões, Geral, Aparência |
| Entradas no índice de pesquisa (`SETTINGS_INDEX`) | **58** |
| Cartões com título (`h3`) nos ficheiros `settings/*.ts` | ≈45 |
| Interruptores (`switchInput`) | **43** (general 12, integrations 8, permissions 8, audio 6, appearance 3, tools 3, outros 3) |
| Listas de escolha (`select`) | ≈30 |
| Campos de texto e número | ≈120 (models 35, permissions 21, tools 16, audio 15, …) |
| Áreas de texto | 6 |
| Atalhos reconfiguráveis (`core/shortcuts.ts`) | 11 |
| Preferências locais `cortex.*` (`core/prefs.ts`) | 14, mais 3 internas |
| Ficheiros de definições ou estado no backend (`chat/*.json`) | ≈28 |
| Fora do diálogo | página do agente (≈20 campos, 17 interruptores de ferramentas), definições do chat (modelo, temperatura, top-p, tokens, instruções), projeto (5), Conhecimento (4 interruptores), Aprendizagem (5) |

No total são **mais de 200 controlos** só no diálogo de definições.

Os outros relatórios dão números diferentes para a mesma coisa porque contam de outra maneira. O
relatório 03 contou no ecrã cerca de 60 definições com nome, 170 controlos de formulário e 40
interruptores. O relatório 04 somou os controlos cartão a cartão e chegou a cerca de 230, porque
conta 4 campos por cada um dos 15 fornecedores. O intervalo fiável é, por isso, **170 a 230
controlos para cerca de 60 definições com nome**, em 6 secções e cerca de 45 cartões.

### 3.2 Triagem (proposta para os modos "simples" e "avançado")

**Essenciais (modo simples, cerca de 15).** Na interface ficam no nível **Básico**, arrumadas nas
4 secções da visão canónica: Perfil, Aparência, Modelo, Privacidade e permissões.

| Definição | Hoje em |
|---|---|
| Nome e "sobre mim" | Perfil |
| Fornecedor, chave e modelo predefinido | Fornecedores |
| Modelos embutidos (descarregar um modelo) | Fornecedores |
| Tema e idioma | Aparência |
| Pastas a que o assistente acede e permissão de escrita | Permissões → Files |
| Terminal ligado ou desligado | Permissões → Terminal |
| Voz: um único "motor de voz" (fala para texto e texto para fala) | Áudio + Fornecedores (hoje duplicado) |
| Notificar quando a resposta estiver pronta | Geral |
| Iniciar com o sistema, atalho do Quick ask | Geral |
| Exportar e importar os meus dados; lixo | Perfil |
| Encriptar dados | Perfil |
| Procurar atualizações | Geral |

**Avançadas (modo avançado, cerca de 35).** Modelo de reserva, modelo revisor e Auto (juntar
num cartão "Modelos de apoio"). Pesquisa semântica, embeddings, reranker e Qdrant. Extração
Tika/Docling. Agentes ACP. Imagens e vídeo. Motor de pesquisa web. Servidores MCP. OpenAPI. As
suas ferramentas. Functions. Hooks. Vault. Computer use. Workbench. Ferramentas sempre
permitidas. Filtro de privacidade. Calendários. Registo de atividade. Armazenamento e backups.
Sync. Modo de upload. Links partilhados. Importar sessões de código. Predefinições de
temperatura, top-p e tokens. API local. Slack, Discord e Telegram. Canal de atualização e
diagnóstico. Atalhos. Teclas Vim. Autocompletar. Sugestões de seguimento. Wake word. Ditado em
qualquer sítio. Pausa da conversa por voz. Legibilidade.

**Duplicadas ou removíveis (pelo menos 15).**

| Definição | Problema | Proposta |
|---|---|---|
| "Enable quick ask" + "Quick ask shortcut" (`settings/general.ts:41-50`) | duas linhas para uma coisa | um campo de atalho; vazio desliga |
| "Settings shortcut" (interruptor do Ctrl+,) | duplica o cartão "Keyboard shortcuts" | remover |
| "Play a sound with it" | subordinada à notificação | juntar à notificação |
| "Follow answers as they stream" | comportamento esperado | remover; usar o comportamento padrão de rolagem |
| "Clock" (12h/24h/auto) | o sistema já define | remover; seguir o sistema |
| "Servidores MCP" em Permissões | duplica a página Connectors | ficar só em Connectors |
| "OpenAPI" e "Calendários e contactos" em Permissões | são conectores | mover para Connectors |
| "Images, video and voice" em Fornecedores | sobrepõe-se a Áudio (fala para texto e texto para fala) | um único sítio para a voz |
| "Extensions" (barra lateral do Code) | é a página Connectors com outro nome | um único nome |
| "Material" (Liquid Glass), "Backdrop" + "Veil" | estética, com custo de GPU (`theme/backdropgl.ts`) | remover ou fixar um valor |
| "Accent colour" + "Background and palette" | dois cartões para cor | um seletor de tema |
| "Emoji style" (pacote Fluent, `ui/emoji_pack.rs`) | descarga e código próprio para estética | remover; usar o emoji do sistema |
| "Voice orb colour" (em Áudio) | estética no sítio errado | remover |
| "Functions" vs "Hooks" vs "Your tools" | três formas de correr código do utilizador | juntar em Hooks + Tools |
| "Defaults for every chat" vs definições por chat vs modelo do agente | três níveis de temperatura e tokens | manter só por chat ou agente, no modo avançado |
| "New chats are temporary" | caso raro | manter só o botão "fantasma" |

---

## 4. Análise de lacunas face aos quatro pilares

### 4.1 Tabela de lacunas

| Pilar | O que existe | O que falta | Sobredimensionado ou duplicado |
|---|---|---|---|
| **Chat** | Praticamente tudo o que Open WebUI, LibreChat e LobeHub oferecem | Pouco: desempenho do streaming (1.7) | arena e leaderboard, emoji, *backdrop* e orb WebGL, sugestões e autocompletar (custam pedidos), 10 comandos `/` mais paleta mais Ctrl+Shift+F |
| **Projetos** | Instruções, tom, biblioteca, factos `project:<id>`, resumo de 8 chats | **Conhecimento partilhado a sério**: resumos persistentes por chat, gerados no fim de cada turno e guardados; páginas do projeto mantidas pelo agente (decisões, glossário, estado); pesquisa semântica nos chats do projeto; vista "o que os outros chats sabem". Painel do projeto. **Projeto do tipo repositório** | — |
| **Código** | Sessão por pasta, contexto git, painéis, commit, PR, criação de worktree, CLIs externas | **Entidade Repositório** com as suas sessões; **ciclo de vida do worktree** (criar no backend, listar, ver estado e diff face à base, rebase/merge, remover e `prune`, limpar a permissão); **permissões por sessão** (FS e shell limitados ao worktree, shell em contentor); quadro de sessões e PRs em paralelo com estado (a correr, à espera de aprovação, CI vermelho, pronto); ciclo de CI; revisão do diff linha a linha; portas por worktree para servidores de desenvolvimento; deteção de conflitos entre worktrees | ACP + CLIs de agentes + importação de sessões (3 formas de "outro agente de código") |
| **Agentes** | Definição rica, orçamento, caderno, tarefas, org, canais, *home* Podman | **Máquina por agente**: contentor ou VM de longa duração com ecrã virtual (Xvnc, como detalha o relatório 07) e noVNC para ver ao vivo; browser e apps **dentro** do contentor; computer use apontado a esse ecrã e não ao do utilizador; fila de trabalhos, pausa e retoma, *checkpoints*; quotas de CPU, memória e disco; rede por agente com lista de domínios | organização hierárquica, grupos, mercado, pacotes, gravação para ensinar; Slack, Discord e Telegram (três canais) |
| **Conectores** | Registo, MCP com OAuth, OpenAPI, e-mail, indexação em bibliotecas | **Catálogo curado** com um clique (GitHub, GitLab, Google Drive/Calendar/Gmail, Microsoft 365, Notion, Slack, Jira, Linear, CalDAV/CardDAV), estado de saúde, **eventos como gatilhos** de agentes | 4 mecanismos de ferramentas (OpenAPI, ferramentas próprias, Functions, script tools) |

### 4.2 Respostas diretas às perguntas da visão

- **Worktrees por chat?** Sim, mas só a criação, e por opção numa caixa. Não há nada depois
  disso: o worktree e o ramo `cortex/<slug>` ficam para sempre, e a raiz fica nas permissões
  globais.
- **Conhecimento do projeto partilhado entre chats?** Fraco: um resumo truncado, desligado por
  omissão e recalculado a cada turno. Os factos com âmbito de projeto dependem de o modelo
  decidir chamar `remember`.
- **Contentor por agente?** Só para o `run_code` (Podman, Linux). Browser, shell e computer use
  correm no anfitrião. Para a visão "cada agente na sua VM" falta o componente central.
- **Computer use?** Existe, mas sobre o ambiente de trabalho real. Com dois agentes, ou com o
  utilizador a trabalhar ao mesmo tempo, entra em conflito.

### 4.3 O que está a mais face à visão

Funcionalidades que vieram da corrida à paridade com 6 apps e que não servem nenhum dos quatro
pilares (as linhas são aproximadas):

| Bloco | Linhas | Proposta |
|---|---|---|
| Pacote de emoji Fluent (`ui/emoji_pack.rs`, `ui/emoji*.ts`) | 798 | remover |
| Orb e *backdrop* WebGL (`theme/orbgl.ts`, `backdropgl.ts`) | 568 | remover ou simplificar para CSS |
| Animações HyperFrames/Manim (`multimedia/animation.rs`) | 342 | plugin opcional |
| Geração de vídeo (`multimedia/videogen.rs`) | 393 | plugin opcional |
| Hex como motor de ditado (`multimedia/hex.rs`) | 701 | remover (há Whisper embutido e OpenAI-compatível) |
| Gravação para ensinar (`multimedia/recorder.rs` + UI) | 493 | congelar e depois reavaliar como parte do runtime de agente |
| Widget web (`api_server/widget.rs`) | 162 | remover |
| Mercado de agentes, catálogo de skills, importação de plugins Claude | 2 125 | remover ou plugin |
| Functions (filtros e pipes) | 337 | juntar a Hooks |
| Ferramentas próprias (`custom_tools.rs`) | 370 | juntar a script tools ou MCP |
| Arena e leaderboard | 128 + UI | remover |
| `PlaceholderPage` | ≈65 | apagar |
| **Subtotal a apagar ou juntar** | **≈6 500** | |
| Slack, Discord e Telegram | 1 474 | *feature* `chat-platforms` |
| Modelos embutidos (candle) | 2 658 | *feature* `local-models` (pesa no binário e na compilação) |
| Auto-melhoria (evals, ciclo de vida, aprendizagem, propostas, script tools, WASM) | ≈8 900 | *feature* `self-improvement`, desligada por omissão |
| **Subtotal atrás de *features*** | **≈13 000** | |

### 4.4 Conceitos sobrepostos (uma fonte de complexidade para o utilizador)

- **"Agente"** quer dizer 5 coisas: persona configurada (`automation/agents.rs`), subagente
  (`turn/subagents.rs`), agente ACP (`models/acp.rs`), CLI de agente (`models/agent_cli.rs`) e
  membro de uma organização (`automation/org.rs`). Há ainda o modo "Agents" e a página "Agents"
  em Context.
- **Onde se guarda conhecimento**: instruções, instruções de projeto, factos, páginas,
  bibliotecas, caderno do agente, skills, workflows, canvases/outputs. São 9 sítios.
  O [relatório 10](10-hub-de-dados-e-conhecimento-partilhado.md) (secção 6.5) mostra como os 9 passam a um só armazém; os canvases e
  outputs passam a Artefactos ([relatório 09](09-artefactos.md)).
- **Extensões**: MCP, OpenAPI, ferramentas próprias, script tools, Functions, Hooks, plugins,
  skills, workflows, ACP, CLIs. São 11.
- **Sandboxes**: bubblewrap, Podman workbench e WASM (wasmtime + Boa). A isto juntam-se o bash
  e os hooks no anfitrião, sem sandbox.
- **Modelos de apoio**: reserva, revisor, Auto rápido e Auto forte, router e arena.

---

## 5. Melhorias estruturais

### 5.1 Diagnóstico

1. **As fronteiras são técnicas, não de domínio.** As camadas `grounding/toolkit/automation`
   impedem ciclos, e isso é bom. Mas espalham cada pilar: o Code está em `toolkit/code*`,
   `toolkit/terminal.rs`, `models/agent_cli.rs`, `models/acp.rs`, `storage/coding_import.rs`,
   `commands/code_commands.rs`, `chat/{changes,terminal,coderun,home-view,send}.ts`. Ninguém é
   dono do pilar.
2. **Há lógica de negócio na interface.** `send.ts:36-46` cria o worktree e altera
   `filesystem_allowed_roots`. `home-view.ts:213` faz o mesmo ao escolher uma pasta. Isto devia
   ser um único comando de backend (`chat_task_create`, no desenho do relatório 08).
3. **As permissões são globais.** As raízes do conector de ficheiros e do bash vêm das
   definições da conta (`accounts/<UserID>/settings.json`), não da sessão nem do agente. Isso
   impede o paralelismo seguro de que os pilares 3 e 4 precisam.
4. **Há restos herdados.** O modelo `accounts/<UserID>/` existe para um único perfil local
   (`account.rs:1-3`). Há o id `proton_mail`, as ligações `proton-lumo://`
   (`integrations/links.rs`) e 18 ficheiros que ainda mencionam "lumo" fora da documentação.
5. **Há ficheiros "saco de gatos".** `commands/knowledge_commands.rs` tem 48 comandos.
   `settings/permissions.ts` (665 linhas) mistura ficheiros, terminal, MCP, OpenAPI, vault,
   calendários, privacidade e workbench.
6. **Os testes estão desequilibrados.** O Rust tem 805 testes, concentrados em `tools` (121),
   `cortex-tools` (97), `toolkit` (91) e `automation` (88). Os comandos têm 3, as integrações
   19, e a interface 57 (19 ficheiros `.test.ts`, cerca de 700 linhas) para cerca de 26 000
   linhas. Há 3 jornadas e2e. Não há testes de interface para os pilares Code e Agentes.
7. **Desempenho.** Ver 1.7: o estado é relido a cada turno, o ecrã é redesenhado por inteiro a
   cada frame e a tradução corre por `MutationObserver`.
8. **A documentação mede a largura, não a profundidade.** `feature-parity.md` (100 KB) e
   `review-coverage.md` dão 0 lacunas, mas medem as funcionalidades das apps de referência, não
   os quatro pilares. Recomendo um documento de pilares com critérios de aceitação.

### 5.2 Estrutura-alvo proposta

```mermaid
flowchart TB
  subgraph UI2["webview/ (por pilar)"]
    ushell["shell/ (navegação: Chat · Projetos · Código · Agentes)"]
    uchat["pillars/chat"]
    uproj["pillars/projects (painel, conhecimento)"]
    ucode["pillars/code (repos, quadro de sessões, diff, PR)"]
    uagents["pillars/agents (lista, runtime ao vivo, tarefas)"]
    uknow["knowledge/ (factos, páginas, bibliotecas)"]
    uconn["connectors/ (catálogo, contas)"]
    uset["settings/ (gerado de um esquema: simples / avançado)"]
  end

  subgraph CORE["crates sem Tauri"]
    k["cortex-kernel (loop, contexto, prompt, aprovação)"]
    s["cortex-store (conversas, projetos, repos, sessões, cache de estado)"]
    t["cortex-tools (contrato, registo, políticas POR SESSÃO/AGENTE)"]
    rt["cortex-machines (NOVO: bubblewrap, Podman, VM; ecrã virtual; computer use dentro da máquina)"]
    kn["cortex-knowledge (retrieval, embeddings, conhecimento de projeto)"]
    tr["cortex-traces"]
  end

  subgraph APP2["src-tauri/src/domains"]
    ws["workspace/ (projetos, repositórios, worktrees com ciclo de vida)"]
    se["sessions/ (chat, code: turno, compaction, subagentes)"]
    ag["agents/ (definição, runs, agenda, orçamento)"]
    co["connectors/ (MCP, OpenAPI, e-mail, catálogo, OAuth, eventos)"]
    pl["platform/ (modelos, voz, media, sync, encriptação)"]
    sf["surfaces/ (IPC por domínio, CLI, API local)"]
  end

  subgraph OPT["features opcionais (Cargo features / plugins)"]
    o1["local-models"]
    o2["self-improvement (evals, lifecycle, script tools, WASM)"]
    o3["chat-platforms (Slack, Discord, Telegram)"]
    o4["media-extra (vídeo, animação)"]
  end

  UI2 -- IPC tipado --> sf
  sf --> ws & se & ag & co & pl
  se --> k
  ag --> rt
  se --> rt
  ws --> s
  se --> kn
  co --> t
  k --> tr
  OPT -.-> APP2
```

Os princípios por trás:

- Um domínio é dono do backend, dos comandos e da interface do seu pilar.
- As permissões são calculadas por sessão ou agente (`Scope { roots, network, runtime }`) e não
  lidas das definições globais.
- O `cortex-machines` (o nome que o relatório 07 dá a esta crate; numa versão anterior deste
  relatório chamava-se `cortex-runtime`) junta os três sandboxes e acrescenta a máquina do agente.
  O `bash` das tarefas de código corre na mesma tecnologia de contentor (Podman), para haver uma
  só tecnologia de isolamento para Código e Agentes.
- As definições são declaradas uma vez, num esquema, e daí saem o diálogo, o índice de pesquisa,
  `cortex-desktop config` e os modos simples e avançado.

### 5.3 O que apagar já (baixo risco)

- `PlaceholderPage` e `PLACEHOLDERS` (`pages/connectors.ts:346-411`).
- Os interruptores "Settings shortcut", "Enable quick ask" (juntar ao campo), "Clock" e "Follow
  answers as they stream".
- O widget web, o leaderboard da arena, o pacote de emoji Fluent e o Hex (ver 4.3).
- O alias `proton-lumo://`, se o dono aceitar quebrar ligações antigas. O `proton_mail` passa a
  `email` com uma migração.

### 5.4 Roteiro de refatoração por fases

**Correspondência com o roteiro único**

| Fase deste relatório | Fase do roteiro único |
|---|---|
| 0. Congelar e medir | R0 (apagar código morto) e início de R1 (medir) |
| 1. Desempenho de base | R1 |
| 2. Definições simples e avançadas | R2 |
| 3. Domínio Workspace e Código | R1 (permissões por sessão) e R3 |
| 4. Conhecimento de projeto | R4 |
| 5. Máquina do agente | R6 |
| 6. Ligações | R2 (centro Ligações) e R8 (mais ligações de base) |
| 7. Emagrecer | R8 |

O R5 (Modelos) e o R7 (Voz) não têm fase própria neste relatório: estão nos relatórios 05 e 06.
As durações abaixo são as estimativas desta auditoria; as do roteiro único estão no
[relatório principal](00-relatorio-principal.md) §11.

| Fase | Duração indicativa | Conteúdo | Critério de saída |
|---|---|---|---|
| **0. Congelar e medir** | 1 semana | Parar novas funcionalidades de paridade. Medir o tempo de montagem do prompt por turno e o tempo de render por frame. Apagar o código morto (5.3). Documento de pilares com critérios de aceitação | métricas de base registadas |
| **1. Desempenho de base** | 1–2 semanas | Cache de estado em `ChatState` com invalidação por escrita (projetos, instruções, memórias, páginas, skills, bibliotecas). Resumo de projeto persistido, gerado no fim do turno. Streaming incremental (só o último bloco de Markdown, sem redesenhar a barra lateral se nada mudou). Tradução só em nós novos | turno sem I/O redundante; render estável numa resposta de 20 000 caracteres |
| **2. Definições simples e avançadas** | 2 semanas | Esquema declarativo de definições (Rust → ts-rs). Juntar e eliminar as 15+ da secção 3.2. Mover MCP, OpenAPI e calendários para Ligações. Um só sítio para a voz | nível Básico com cerca de 15 definições em 4 secções |
| **3. Domínio Workspace e Código** | 3–4 semanas | Entidade `Repo` ligada a um `Project` (`Project.repo_id`, como no relatório 08). Comando `chat_task_create` no backend. Worktrees com ciclo de vida completo. `Scope` por tarefa no registo de ferramentas (`cortex-tools`). Bash da tarefa num contentor Podman, a mesma tecnologia das máquinas dos agentes (o bubblewrap fica só para o `run_code` do chat). Quadro de tarefas e PRs. Testes e2e do pilar | 3 tarefas em paralelo no mesmo repositório, sem cruzarem ficheiros |
| **4. Conhecimento de projeto** | 2–3 semanas | Resumos por chat guardados. Páginas do projeto mantidas pelo agente. Pesquisa híbrida limitada ao projeto. Vista "o projeto sabe…" | um chat novo responde sobre decisões de outro chat do mesmo projeto |
| **5. Máquina do agente** | 4–6 semanas | `cortex-machines` com um contentor Podman de longa duração por agente, com Xvnc, openbox e Chromium, ecrã ao vivo por noVNC, apps dentro, e computer use apontado ao ecrã virtual. Fila de *runs*, pausa e retoma, quotas | 2 agentes a usar o "computador" ao mesmo tempo, com o utilizador a trabalhar |
| **6. Ligações** | 2–3 semanas | Catálogo curado com OAuth de um clique, saúde da ligação, eventos como gatilhos de tarefas | os 10 serviços mais usados ligam-se em menos de 1 minuto |
| **7. Emagrecer** | contínua | *Features* `local-models`, `self-improvement`, `chat-platforms` e `media-extra`, desligadas no build simples. Reorganizar `chat/` em `domains/` por pilar (5.2), uma pasta de cada vez, com `check-layers.py` adaptado. Partir `knowledge_commands.rs` por domínio | binário e compilação mais pequenos; cada pilar com um dono |

---

## 6. Inspirações: o que manter e o que largar

| Fonte | O que trouxe (segundo `feature-parity.md` e o código) | Manter | Largar ou rever |
|---|---|---|---|
| **Lumo Desktop (Proton)** — base do fork | Shell Tauri, tray, Quick ask, updater, diálogos, registo de conectores, MCP, keychain, aprovações, conector de e-mail, motor de agendamento, `accounts/<id>` | shell, registo de conectores e aprovações (sólidos e testados), keychain | modelo de contas (`account.rs`), nomes `proton_mail` e `proton-lumo://`, `Schedule::plan` só para testes |
| **Mistral Vibe (Work + Code)** — referência de design | Alternância Work/Code, páginas Context, menu +, modos de aprovação, Rápido/Pensar, páginas de conhecimento, browser integrado, worktrees, terminal, Alterações | a arquitetura de informação do Code (painéis, modos, `AGENTS.md`), as aprovações explicadas | a alternância de 3 modos (substituir pelos 4 pilares); "Context" como gaveta de 7 páginas |
| **Open WebUI** | Functions, OpenAPI, arena, RAG configurável, comandos `/`, `#`, variáveis, sugestões, autocompletar, muitos parâmetros | RAG híbrido, OpenAPI (como conector), `#` para contexto | Functions (juntar a Hooks), arena, excesso de afinações visíveis |
| **LibreChat** | Ramos e *fork*, marcadores, i18n e RTL, mercado de agentes, fila de mensagens | ramos, fila, i18n | mercado de agentes |
| **LobeHub** | Grupos de agentes, mercado de agentes e skills, emoji Fluent, categorias de memória, construtor de agentes conversacional | construtor por conversa, categorias de memória | emoji Fluent, mercados, grupos (juntar com subagentes) |
| **Onyx** | Conectores indexados, modo de pesquisa, pesquisa profunda, router Auto, extensão de browser, widget | conectores indexados em bibliotecas, pesquisa profunda | widget, extensão (opcional) |
| **Osaurus** | API local, modelos embutidos, sync, vault, "VM por agente", ditado em qualquer sítio, wake word, calendários | **a ideia de VM por agente** (concretizá-la a sério, fase 5), vault, API local (simplificada) | wake word, endpoints Ollama e Responses (ficar com OpenAI e MCP), calendários por ficheiro (passar a conector CalDAV) |
| **OpenBot / open.bot / grok-bot** | Força de trabalho de agentes, orçamento, organização, gravação para ensinar, Slack e Telegram, registo de auditoria, políticas por agente | orçamento, políticas allow/ask/block, auditoria, caderno | hierarquia organizacional, gravação, 3 canais de chat (escolher um, se algum) |
| **Claude Code** | Hooks, modos, `CLAUDE.md`/`AGENTS.md`, importação de plugins e sessões | hooks, modos, ficheiros de instruções | importação de plugins (958 linhas) |
| **xAI / Grok** | Barra translúcida, geração de imagem e vídeo como ferramenta | geração de imagem | geração de vídeo no núcleo |
| **HyperFrames / ManimGX, Apple Liquid Glass, T3 Code** | Animações como código, material de vidro, sistema de design | o sistema de design com tokens (`static/styles/tokens.css`) | animações (plugin), Liquid Glass |

**Leitura geral.** As inspirações foram somadas funcionalidade a funcionalidade, sem
subtrair nada. Para chegar à fábrica de software, o Cortex deve ficar com o núcleo do Lumo
(shell e conectores), com a arquitetura de informação do Vibe Code e com a ideia de "VM por
agente" do Osaurus e do Grok, e deixar cair a maior parte dos extras de LobeHub, Open WebUI e
OpenBot que não servem nenhum pilar.
