# Plano de implementação — Cortex Desktop

**Criado a:** 16 de dezembro de 2026 · **Serve:** [`goal.md`](../goal.md) · **Fases fixadas por:** [`docs/reports/VISAO-CANONICA.md`](reports/VISAO-CANONICA.md) §6 · **Decisões:** [`docs/reports/DECISOES.md`](reports/DECISOES.md) · **Linha de chegada:** [`docs/versao-pessoal-1.md`](versao-pessoal-1.md)

## Como ler e atualizar este plano

- Cada fase R0–R15 está partida em **pacotes de trabalho**. Um pacote é **um branch, um pull request** e, a partir de R1, **uma alteração OpenSpec** com o mesmo nome (`openspec/changes/<nome>`). O nome em kebab-case serve para os três.
- Um pacote de cada vez, pela ordem dos marcos, respeitando dependências. A aplicação funciona após cada fusão.
- `[~]` inclui PR na fila e «fundido, falta prova». Indica o PR e o critério em falta. `[x]` exige fusão e prova na revisão indicada. Regista PR, revisão, teste de regressão, resultado na aplicação e limite conhecido. Distingue serviço simulado, hardware real e instalação distribuída.
- Por decisão do dono de 22/12, só conta o Linux. Uma verificação em macOS ou Windows que esteja em falta fica adiada e não impede `[x]`.
- A lista OpenSpec descreve a alteração. Incorpora as diferenças nas especificações canónicas antes de arquivar. Regista o fecho no [histórico](#registo-de-progresso).
- Um pacote maior do que L parte-se em dois na proposta OpenSpec; atualiza a tabela e a soma da fase.
- "A decidir na proposta" quer dizer que os relatórios deixaram o ponto em aberto: decide-se na proposta OpenSpec, não aqui. Se for decisão de produto, pergunta ao dono.
- Se este plano discordar da visão canónica, vale a visão canónica. Se ela estiver errada, corrige-a primeiro.

**Estados:** `[ ]` por fazer · `[~]` em curso · `[x]` feito (fundido e verificado) · `[!]` bloqueado

**Tamanhos:** S até dois dias, M até uma semana, L até duas. Não são prazos.

**Colunas:** *Origem* é a secção do relatório (por exemplo, `08 §7 f3` é a fase 3 do relatório 08). *Dep.* são os pacotes que têm de estar fundidos antes.

## Ordem dos marcos

Prioridade: uso pessoal em Linux. Esta sequência é a exceção à ordem de A1 e F4. Em C1, uma alternativa só serve com isolamento equivalente. Sem prova, a capacidade fica desligada. Para o §3 do cânone, medir acerto, latência e memória com a mesma amostra e hardware. Os modelos ficam no catálogo e nas [medições](modelos-locais-medicoes.md).

São 25 passos da revisão. Os passos 5 e 7 partilham o PR de R3.21. O passo 6 completa R3.20 (#185).

### Marco 1 — «Sei por que parou e posso continuar»

1. R13.4a `turn-limit-continue` — F10/F11. O motor guarda causa e tentativa; quadro, Hoje e Atividade usam o mesmo estado.
2. R13.4b `continue-turn` — Dois cliques criam uma só tentativa.
3. R13.4c `shared-turn-budget` — Reservar saldo antes de chamadas em paralelo. Avisar aos 80%.
4. R13.7a `verified-outcome` — Impedir sucesso por silêncio ou texto que imita ferramentas.
5. R3.21 `app-dogfood-fixes-1` — F3/F4. Dar contexto enquanto nasce a tarefa.

### Marco 2 — «O Cortex corrige o próprio código e eu consigo rever»

6. R3.20b `scoped-task-git` — Consultar o estado e as diferenças. Repor um ficheiro da tarefa.
7. R3.21 `app-dogfood-fixes-1` — Confirmar o commit pelo ramo e pelo hash curto.
8. R3.22 `key-aware-overlap` — F12. Reduzir alarmes falsos sem esconder conflitos.
9. R13.1b `repo-eval-cases` — Comparar alterações reais ao agente. Completar o executor existente.
10. R13.7b `attempt-check` — Verificar antes de declarar vitória. Primeiro recorte de R13.30.

### Marco 3 — «Posso delegar sem expor os meus dados»

11. R6.27b `machine-tool-boundary` — Fechar D5. Evitar que o agente use o computador errado.
12. R5.10b `confidential-outputs` — Impedir saídas indiretas.
13. R6.11b `audit-coverage` — Poder explicar o que saiu e porquê.
14. R13.8a `automatic-scope` — Aplicar uma só política antes de mudar a predefinição.
15. R13.8b `automatic-default` — Dar o mesmo comportamento a quem começa no Chat e em Código.
16. R2.24 `attachment-receipt` — Evitar que anexar já signifique enviar.

### Marco 4 — «Instalo no Linux, regresso amanhã e encontro o resultado certo»

17. R8.9b `registry-reads-manifest` — Fixar uma única versão antes da publicação.
18. R6.20a `run-output-origin` — Distinguir execuções e versões. Fechar o formato permanente.
19. R6.20b `open-run-output` — Chegar ao quinto resultado sem vasculhar a Biblioteca.
20. R4.5b `open-project-source` — Conferir o que outro chat decidiu.
21. R13.2 `eval-suite-everyday` — Detetar regressões na vida diária, incluindo as do modo simples.
22. V1.3L `linux-package-smoke` — Provar a instalação que se vai entregar.
23. V1.4 `v1-walkthrough` — Decidir se a candidata Linux pode ser publicada.

### Marco 5 — «O agente percebe o objetivo e aprende a parar a tempo»

24. R13.3 `dogfood-loop` — Formalizar o uso iniciado no pacote 5. Dar uma referência à avaliação do agente.
25. R13.19a `goal-and-proof` — Evitar trabalho errado antes de gastar o orçamento.

## Resumo das fases

| Fase | Objetivo numa linha | Depende de | Pacotes | Estado |
|---|---|---|---|---|
| Prep. | Relatórios, OpenSpec e medições prontos | — | 3 | `[x]` 3 de 3 |
| R0 Correções rápidas | Tirar os problemas visíveis que se resolvem num dia | — | 12 | `[x]` 12 de 12 |
| R1 Base | Turno e streaming rápidos; permissões por sessão; envelope v1 decidido | R0 | 14 | `[~]` 9 de 14; 1 em curso |
| R1 Base | Turno e streaming rápidos; permissões por sessão; envelope v1 decidido | R0 | 10 | `[~]` 9 de 10; 1 em curso |
| R2 Simples e avançado | Quatro pilares, Ligações, Biblioteca, Definições Básico/Avançado, boas-vindas, perfis, armazém de artefactos | R1 (com `R1.6`) | 32 | `[~]` 26 de 32; 2 em curso |
| R1 Base | Turno e streaming rápidos; permissões por sessão; envelope v1 decidido | R0 | 9 | `[x]` 9 de 9 |

| R2 Simples e avançado | Quatro pilares, Ligações, Biblioteca, Definições Básico/Avançado, boas-vindas, perfis, armazém de artefactos | R1 (com `R1.6`) | 33 | `[~]` 26 de 33; 3 em curso |
| G Vidro | Medir o efeito visual e o p95 | Movimento | 2 | `[x]` 2 de 2 |
| R3 Código | Repositório → tarefas com worktree → revisão → PR → merge → limpeza | R1.4, R2 | 37 | `[~]` 29 de 37; 3 em curso |
| R4 Projetos | Caderno do projeto, registo de decisões, pesquisa e página do projeto | R2 | 12 | `[~]` 11 de 12; 1 em curso |
| R5 Modelos | `llama-server`, teste inicial, perfis por hardware, Decisor | R2 (paralelo a R3/R4) | 19 | `[~]` 17 de 19 |
| R6 Agentes | Ligação Podman/Docker, uma máquina por agente, ecrã ao vivo | R1.4, R2 | 35 | `[~]` 23 de 35; 3 em curso |
| R7 Voz | Voz em camadas, em contínuo, com interrupção por voz | R5 (Decisor, `llama-server`, gestor da placa) | 16 | `[~]` 3 de 16; 3 em curso |
| R8 Emagrecer | Apagar ~6 500 linhas, ~13 000 opcionais, ligações de base, pacotes opcionais de artefactos | R2 (contínuo) | 38 | `[~]` 17 de 38; 2 em curso |
| R3 Código | Repositório → tarefas com worktree → revisão → PR → merge → limpeza | R1.4, R2 | 26 | `[~]` 16 de 26; 2 em curso |
| R4 Projetos | Caderno do projeto, registo de decisões, pesquisa e página do projeto | R2 | 12 | `[~]` 9 de 12; 1 em curso |
| R5 Modelos | `llama-server`, teste inicial, perfis por hardware, Decisor | R2 (paralelo a R3/R4) | 18 | `[~]` 16 de 18 |
| R6 Agentes | Ligação Podman/Docker, uma máquina por agente, ecrã ao vivo | R1.4, R2 | 35 | `[~]` 21 de 35; 4 em curso |
| R7 Voz | Voz em camadas, em contínuo, com interrupção por voz | R5 (Decisor, `llama-server`, gestor da placa) | 12 | `[~]` 1 de 12 |
| R8 Emagrecer | Apagar ~6 500 linhas, ~13 000 opcionais, ligações de base, pacotes opcionais de artefactos | R2 (contínuo) | 30 | `[~]` 11 de 30 |
| R8 Emagrecer | Apagar ~6 500 linhas, ~13 000 opcionais, ligações de base, artefactos opcionais e reutilização de módulos | R2 (contínuo) | 45 | `[~]` 18 de 45; 5 em curso |
| R8 Emagrecer | Apagar ~6 500 linhas, ~13 000 opcionais, ligações de base, pacotes opcionais de artefactos | R2 (contínuo) | 40 | `[~]` 17 de 40; 3 em curso |
| R8 Emagrecer | Apagar ~6 500 linhas, ~13 000 opcionais, ligações de base, pacotes opcionais de artefactos | R2 (contínuo) | 39 | `[~]` 17 de 39; 3 em curso |
| R9 Hub pessoal | Fontes, cópias por hash, validar e contestar, receitas, tópicos; tudo local | R2.11, R4, R5 | 17 | `[~]` 1 de 17 |
| R10 Hub de equipa | Pasta partilhada cifrada, publicação explícita, aviso de descoberta | R9 | 8 | `[ ]` 0 de 8 |
| R11 Servidor do Hub | PostgreSQL + pgvector, permissões, REST + MCP | R10 + ensaio-piloto + C17 | 11 | `[!]` 0 de 11 |
| R12 Estrutura | Entidades e relações propostas pela IA, confirmadas por pessoas | R9 | 5 | `[ ]` 0 de 5 |
| W Componentes de resposta | Dados validados e texto acessível | R2.11 | 2 | `[~]` 1 de 2 |
| V1 Versão pessoal 1 | Decidir se a candidata Linux pode ser publicada | Marco 4 | 5 | `[~]` 3 de 5; 1 em curso |
| R13 Agentes mais capazes | Medir, retomar e verificar cada tentativa | Por pacote | 41 | `[~]` 8 de 41; 3 em curso |
| R13 Agentes mais capazes | Medir, retomar e verificar cada tentativa | Por pacote | 40 | `[~]` 1 de 40; 1 em curso |
| R14 Computação remota | Distribuir trabalho se houver vantagem | R6.29 | 11 | `[ ]` 0 de 11 |
| R15 Fábrica de software | Verificar um objetivo do projeto a partir das Notas | Por pacote | 10 | `[~]` 0 de 10; 1 em curso |
| X Extensões | Instalar só com procura e isolamento comprovados | R8.10, V1.4 | 12 | `[ ]` 0 de 12 |

**Contagem (20/12):** 324 pacotes e 3 linhas de preparação. Das 327 linhas, 165 feitas, 18 em curso, 13 bloqueadas e 131 por fazer. Ver [totais por fase](#totais-por-fase).
**Contagem (20/12):** 289 pacotes e 3 linhas de preparação. Das 292 linhas, 128 feitas, 11 em curso, 10 bloqueadas e 143 por fazer. Ver [totais por fase](#totais-por-fase).
**Contagem (20/12):** 331 pacotes e 3 linhas de preparação. Das 334 linhas, 166 feitas, 21 em curso, 13 bloqueadas e 134 por fazer. Ver [totais por fase](#totais-por-fase).
**Contagem provisória (20/12):** aos totais de 19/12 somam-se 13 pacotes de R13 e R15. São 301 pacotes e 3 linhas de preparação. Das 304 linhas, 128 feitas, 11 em curso, 10 bloqueadas e 155 por fazer. Falta reconciliar os IDs repetidos e as contagens anteriores. Ver [totais por fase](#totais-por-fase).
**Contagem (20/12):** 329 pacotes e 3 linhas de preparação. Das 332 linhas, 165 feitas, 19 em curso, 13 bloqueadas e 135 por fazer. Ver [totais por fase](#totais-por-fase).
**Contagem (20/12):** 326 pacotes e 3 linhas de preparação. Das 329 linhas, 165 feitas, 19 em curso, 13 bloqueadas e 132 por fazer. Ver [totais por fase](#totais-por-fase).
**Contagem (20/12):** 325 pacotes e 3 linhas de preparação. Das 328 linhas, 165 feitas, 19 em curso, 13 bloqueadas e 131 por fazer. Ver [totais por fase](#totais-por-fase).

A decisão de publicar fica no fim do marco 4. O marco 5 pode continuar em privado. Sem etiqueta nem `updater` antes da decisão.

G2 fica adiado, fora da contagem. R14 e X são condicionais.

**Execuções partilhadas (18/12):** entraram R6.24 e R6.25 (registo e vista só de leitura das execuções de fora da janela, que podem entrar antes da v1) e R13.13–R13.18 (controlo e agentes externos, depois da v1); desenho em [`execucoes-partilhadas.md`](execucoes-partilhadas.md).

**O arnês Córtex (19/12):** entraram R13.19–R13.25 (contrato do objetivo, mudança de estratégia, melhor de N com verificação, modelo consultor, lições das execuções, a academia de tarefas e a alma dos agentes); visão e medições em [`cortex-arnes.md`](cortex-arnes.md).

## Caminho crítico

```mermaid
flowchart LR
    P["Preparação"] --> R0["R0 Correções rápidas"]
    R0 --> R1["R1 Base"]
    R1 --> ENV["R1.6 Envelope v1 e tipos"]
    ENV --> R2["R2 Simples e avançado"]
    R2 --> R3["R3 Código"]
    R2 --> R4["R4 Projetos"]
    R2 --> R5["R5 Modelos"]
    R1 -- "permissões por sessão (R1.4)" --> R6["R6 Agentes"]
    R2 --> R6
    R5 -- "Decisor (R5.7)" --> R7["R7 Voz"]
    R2 -. "contínuo" .-> R8["R8 Emagrecer"]
    R2 -- "armazém de artefactos (R2.11)" --> R9["R9 Hub pessoal"]
    R4 --> R9
    R5 --> R9
    R9 --> R10["R10 Hub de equipa"]
    R9 --> R12["R12 Estrutura"]
    R10 --> PIL{{"Ensaio-piloto de 4 semanas"}}
    PIL --> R11["R11 Servidor do Hub"]
    M1[Paragem e retoma] --> M2[Código] --> M3[Confiança] --> M4[Candidata Linux]
    M4 --> D{Publicar?}
    M4 --> M5[Uso privado]
    D -->|Sim| PUB[Publicação]
    R6 -. se R6.29 justificar .-> R14
    R8 -. se houver procura após V1 .-> X
```

R2.11 fornece o armazém a R9. R2.9 trata das boas-vindas.

---

## Preparação

| ID | O quê | Onde | Estado |
|---|---|---|---|
| P1 | Relatórios de análise 00–10, visão canónica e decisões | PR #15 | `[x]` |
| P2 | Configuração do OpenSpec | PR #16 | `[x]` |
| P3 | Medições dos modelos locais no PC do dono (decisão A8) | [05 §5.4](reports/05-modelos-locais.md), PR #24 | `[x]` |

---

## R0 — Correções rápidas

**Objetivo:** resolver o que se vê mal e se corrige depressa, sem mudar a estrutura. **Um só PR**, no branch `fix/r0-correcoes-rapidas`; sem OpenSpec.

**Feito quando:**
- Menus, diálogos e Ctrl+K leem-se nos temas claro e escuro, sem o fundo a atravessar.
- No tema claro, o texto secundário cumpre contraste AA.
- Ctrl+L deixou de ser atalho global; a pergunta rápida usa Ctrl+Alt+Espaço.
- Com a interface em português, não aparece "Accept edits", "New chat in…" nem "Ask me confidentially…"; `npm run check:i18n` passa.
- Escolher uma pasta no modo Código pede confirmação antes do acesso permanente, mostra o nome sem `%20` e recusa `.git`.
- Numa instalação nova, tokens e Depuração não aparecem até ligares "Mostrar opções avançadas".

| ID · nome | Entrega | Módulos principais | Origem | Tam. | Verificação | Est. |
|---|---|---|---|---|---|---|
| R0.1 `opaque-menus` | Menus, diálogos e painéis com opacidade ≥ 96 % | `webview/styles/app/ui/frosted-panels-see.css` | 03 §7.1; 04 Q1 | S | Capturas dos menus nos dois temas | `[x]` |
| R0.2 `light-theme-contrast` | Texto atenuado do tema claro em `#6b675f` | `webview/static/styles/tokens.css` | 04 Q6 | S | Captura no tema claro; contraste AA | `[x]` |
| R0.3 `quick-ask-shortcut` | Atalho por defeito Ctrl+Alt+Espaço; sem migração do valor antigo | `src-tauri/src/quick_ask/` | 03 §5 n.º 3 | S | Ctrl+L livre noutra app; o novo atalho abre a janela | `[x]` |
| R0.4 `quick-ask-placeholder` | Texto da janela de pergunta rápida traduzido, sem vestígio do Lumo | `src-tauri/src/quick_ask/`, `src-tauri/i18n/*.json` | 00 §11 n.º 10 | S | Abrir a janela em pt-PT | `[x]` |
| R0.5 `untranslated-strings` | As frases que ficavam em inglês passam pelo tradutor; "tu" em toda a interface | `scripts/ui-strings.mjs`, `src-tauri/i18n/*.json`, `webview/pages/app/chat/composer/` | 03 §5 n.º 4; 04 Q3–Q5 | S | `npm run check:i18n`; teste Rust das 5 línguas | `[x]` |
| R0.6 `decode-folder-names` | Descodificar nome e caminho da pasta; recusar `.git` | `webview/pages/app/chat/home-view.ts`, `webview/pages/app/chat/send.ts` | 03 §5 n.º 5 | S | Pasta com espaços mostra o nome certo; `.git` é recusada | `[x]` |
| R0.7 `confirm-folder-access` | Confirmação antes de uma pasta ganhar acesso permanente | `webview/pages/app/chat/home-view.ts` | 03 §5 n.º 5; 00 §4.3 | S | O diálogo aparece; cancelar não grava nada | `[x]` |
| R0.8 `hide-think-and-approval-pill` | «Pensar» só em modelos compatíveis. Pílula só em Código. | `webview/pages/app/chat/composer/composer.ts`, `modes.ts`, `core/state.ts` (`approvalNow`) | 03 §5 n.º 12–13; 04 Q2; auditoria R7, U3-08 | S | Sem raciocínio não aparece «Pensar». O Chat não mostra a pílula. Após R13.8b, um perfil novo usa Automático. Uma escolha guardada prevalece. | `[x]` |
| R0.9 `projects-share-chats-default` | Projetos novos partilham chats por defeito | `webview/pages/app/shell/projects.ts`, `src-tauri/crates/cortex-store/` | 00 §11 n.º 6; C2 | S | Criar projeto: partilha ligada | `[x]` |
| R0.10 `advanced-options-pref` | Preferência "Mostrar opções avançadas", desligada para todos; esconde tokens e Depuração | `webview/pages/app/core/prefs.ts`, `webview/pages/app/chat/chat-view.ts` | 03 §6; 00 §11 n.º 3 | S | Desligada: sem tokens nem Depuração; ligada: voltam | `[x]` |
| R0.11 `default-tts-model` | Trocar a voz por defeito `tts-1` (acaba a 6/1/2027) | `src-tauri/src/chat/multimedia/audio.rs` | 06 §9.1 f0; A2 | S | Teste do valor por defeito; "ler em voz alta" funciona | `[x]` |
| R0.12 `neutral-email-default` | Ligação de Email sem Proton Mail Bridge por defeito | `webview/pages/app/pages/email-setup.ts` | 03 §5 n.º 16 | S | Abrir a configuração de Email: valor neutro | `[x]` |
| R0.13 `ci-win-whisper` | Gerar as ligações do Whisper para a ABI nativa do Windows | `.github/workflows/ci.yml` | CI 654 | S | Clippy e compilação com `self-improvement` no Windows sem E0080 | `[~]` |



---

## R1 — Base

**Objetivo:** medir e corrigir o desempenho do turno e do streaming, passar as permissões para a sessão e fixar o envelope v1 dos artefactos.

**Feito quando:**
- Há medições de base registadas: tempo de montagem do prompt por turno e tempo de render por frame.
- Um turno não relê do disco o que não mudou (teste com contador de leituras).
- Numa resposta de 20 000 caracteres a barra lateral não é reconstruída durante o streaming e o render mantém-se estável.
- Dois chats com pastas diferentes não veem as pastas um do outro; criar um worktree não altera `filesystem_allowed_roots` global.
- O esquema do envelope v1 e a lista fechada de tipos estão no repositório, com testes.

| ID · nome | Entrega | Módulos principais | Origem | Dep. | Tam. | Verificação | Est. |
|---|---|---|---|---|---|---|---|
| R1.1 `perf-baseline` | Medição do turno e do render, com números de base escritos; fixa o orçamento de desempenho | `src-tauri/src/chat/turn/engine.rs`, `webview/pages/app/shell/main.ts`, `docs/` | 02 §5.4 f0, §1.7 | — | S | Números reproduzíveis com um comando documentado | `[x]` |
| R1.2 `turn-state-cache` | Cache de estado em `ChatState` com invalidação por escrita; resumo de projeto guardado no fim do turno | `src-tauri/src/chat/turn/engine.rs`, `src-tauri/crates/cortex-store/` | 02 §5.4 f1 | R1.1 | M | Teste: segundo turno sem leituras repetidas; editar instruções reflete-se no turno seguinte | `[x]` |
| R1.3 `incremental-streaming-render` | Só o último bloco de Markdown é redesenhado; barra lateral parada; tradução só em nós novos | `webview/pages/app/chat/chat-view.ts`, `webview/pages/app/shell/main.ts`, `webview/pages/app/core/i18n.ts` | 02 §5.4 f1, §1.7 | R1.1 | M | Teste `.test.ts` do render incremental; resposta longa na app | `[x]` |
| R1.4 `session-scope-permissions` | `Scope { roots, network, runtime }` por sessão no registo de ferramentas; raiz de ficheiros por conversa | `src-tauri/crates/cortex-tools/`, `src-tauri/src/tools/connectors/`, `webview/pages/app/chat/send.ts` | 02 §5.1 n.º 3, §5.2; 08 §7 f0 | — | M | Teste: sessão A não lê a raiz da sessão B; revisão de segurança | `[x]` fundido (#27); teste na app a 18/12 com duas tarefas de código, mais testes de integração sem modelo (`turn/tools/isolation_tests.rs`); a falha encontrada (um comando em segundo plano de uma tarefa escrevia no worktree de outra) corrigida no mesmo PR, o resto na R3.18 Prova na aplicação a 18/12: duas tarefas isoladas, sem alterar permissões globais. |
| R1.5 `canvas-targeted-edits` | A ferramenta `canvas` ganha operações (`replace`, `insert`, `delete` por âncora; `set_cells`) | `src-tauri/src/chat/toolkit/canvas.rs`, `sheets.rs` | 09 §14 R1, §9.3 | — | M | Testes das operações; mudar uma frase num documento longo sem o reescrever | `[x]` |
| R1.6 `artifact-envelope-v1` | **Envelope v1** (`artifact.json`, chaves em inglês) e **lista fechada de tipos**: 15, mais os internos e os 4 do Hub. Esquema JSON publicado e tipos Rust; sem interface | novo módulo `artifacts` em `src-tauri/crates/cortex-store/`, `docs/` | 09 §6.1, §5.2, §15 n.º 1–3; 10 §6.2 R2; B2, B3 | — | M | Testes de ida e volta e de validação contra o esquema; dono revê os nomes dos campos | `[x]` |
| R1.7 `app-sandbox-offline` | Mermaid e Marp vêm da app; `connect-src 'none'` por defeito nas aplicações | `webview/pages/app/canvas/`, `webview/static/` | 09 §14 R0, §2.4 n.º 5–6 | — | S | Sem rede: diagrama e diapositivos abrem; uma aplicação não consegue fazer `fetch` externo | `[x]` a auditoria de 18/12 viu scripts de três CDN e fontes da Google ainda permitidos; fechado no #158 (`APP_CSP` só com a app, bibliotecas incluídas) |
| R1.8 `page-read-provenance` | Endereço e data de cada página lida guardados num formato estável | `src-tauri/src/chat/grounding/reader.rs` | 10 §6.2 R1 | — | S | Teste do registo; ler uma página e ver o registo | `[x]` |
| R1.9 `activity-loaders` | Indicadores de atividade monocromáticos sobre a elipse da novo3d: Deriva por omissão em todas as esperas, mais Órbita, Sincronia, Matriz e Sigma à escolha (definição "Animação de carregamento"); contagem só depois de 10 s; esqueletos; ecrã de arranque; "Copiado" e Enviar ⇄ Parar | `webview/pages/app/ui/loader.ts`, `ui/activity.ts`, `webview/styles/app/ui/loaders.css`, `src-tauri/src/settings/schema.rs` | `ui-motion-report.md` §4, §5, §9 P3 | R1.1 | M | Testes da definição, do mapa estado → indicador e dos quadros parados; galeria em claro, escuro e vidro; `cortexPerf.replay({ parallel: 4 })` sem piorar o p95 | `[x]` #184. Ensaios com quatro conversas e galeria nos três temas. |
| R1.10 `perf-audit-1220` | Medir o arranque, a memória e as coleções grandes e corrigir os atrasos comprovados | Notas e Projetos | Auditoria de 20/12 | R1.1 | M | Comparar 5 000 notas e 200 projetos com os mesmos dados | `[~]` Índice e lista de projetos medidos; aguarda revisão. |
| R1.11 `chat-history-window` | Carregar e apresentar por partes o histórico de conversas longas | Chat e IPC | Auditoria de 20/12 | R1.10 | L | Abrir 500 mensagens, procurar, selecionar e voltar ao ponto de leitura | `[ ]` |
| R1.12 `chat-search-index` | Evitar reler todos os textos a cada pesquisa sem comprometer a privacidade | `cortex-store` | Auditoria de 20/12 | R1.10 | L | Comparar resultados, excertos e permissões em 1 000 conversas | `[ ]` |
| R1.13 `startup-deferred-work` | Adiar a inicialização das vistas secundárias | Arranque e webview | Auditoria de 20/12 | R1.10 | L | Medir até ao primeiro ecrã utilizável e testar a abertura direta de cada vista sem rede | `[ ]` |
| R1.14 `large-list-rendering` | Reutilizar as linhas inalteradas na Atividade e nos Projetos | Webview | Auditoria de 20/12 | R1.10 | M | Medir 200 linhas e verificar foco, ordenação e navegação por teclado | `[ ]` |
| R1.11 `chat-history-window` | Carregar e apresentar por partes o histórico de conversas longas | Chat e IPC | Auditoria de 20/12 | R1.10 | L | Abrir 500 mensagens, procurar, selecionar e voltar ao ponto de leitura | `[~]` Aguarda revisão e fusão. |


| R1.12 `chat-search-index` | Índice local dos títulos e das mensagens, atualizado ao guardar, mudar o título ou apagar uma conversa | `src-tauri/crates/cortex-store/src/index.rs` | Auditoria de desempenho de dezembro, § Search | R1.1 | L | Comparar resultados, ordem e privacidade; primeira pesquisa em 1000 conversas abaixo de 30 ms | `[x]` 4,98 ms no ensaio local. |
| R1.12 `chat-search-index` | Índice local dos títulos e das mensagens, atualizado ao guardar, mudar o título ou apagar uma conversa | `src-tauri/crates/cortex-store/src/index.rs` | Auditoria de desempenho de dezembro, § Search | R1.1 | L | Comparar resultados, ordem e privacidade; primeira pesquisa em 1000 conversas abaixo de 30 ms | `[x]` 4,89 ms no ensaio local. |

---

## R2 — Simples e avançado

**Objetivo:** reorganizar a app à volta dos quatro pilares, com Ligações, Biblioteca, Definições Básico/Avançado, boas-vindas e perfis de modelo, e criar o armazém único de artefactos.

**Feito quando:**
- Numa instalação nova, a barra lateral mostra Chat, Projetos e Agentes, com Ligações e Definições no fundo; Código aparece com "sou programador", ao abrir um repositório ou com as opções avançadas.
- As Definições básicas têm 4 secções e cerca de 15 definições.
- O seletor de modelo mostra Rápido · Equilibrado · Inteligente e o interruptor "Privado (no computador)"; "Ver todos os modelos" só no avançado.
- Não há conectores fora de Ligações, nem conhecimento fora da Biblioteca ou de um projeto.
- As boas-vindas levam um perfil vazio até ao primeiro chat em 4 passos, todos saltáveis.
- Um documento criado no chat aparece na galeria Artefactos, com versões e origem.

Ordem obrigatória (04 §6.4): `R2.4` antes de `R2.9`; `R2.2` e `R2.3` antes de `R2.6`.

| ID · nome | Entrega | Módulos principais | Origem | Dep. | Tam. | Verificação | Est. |
|---|---|---|---|---|---|---|---|
| R2.1 `settings-schema` | Definições declaradas num esquema (Rust → TypeScript), de onde saem o diálogo e o índice de pesquisa | `src-tauri/src/settings/`, `webview/pages/app/settings/index.ts` | 02 §5.4 f2, §5.2 | — | M | Teste: cada definição tem nível e secção; o diálogo abre igual | `[x]` |
| R2.2 `settings-basic-advanced` | Básico com Perfil, Aparência, Modelo, Privacidade e permissões; o resto em Avançado; voz dentro de "Modelo" (B8) | `webview/pages/app/settings/*.ts`, `webview/pages/app/core/prefs.ts` | 04 M2, §3.5; 03 §6; 02 §3.2 | R2.1 | M | Teste da contagem do Básico; capturas dos dois níveis | `[x]` |
| R2.3 `simple-mode-chat` | Modo simples no menu `+` (4 entradas e "Mais…"), no cabeçalho, nas ações por resposta e no menu ⋯; ferramentas recolhidas numa linha | `webview/pages/app/chat/composer/plus-menu.ts`, `chat-view.ts`, `turn-actions.ts`, `conversation-menu.ts` | 04 M3; 03 §5 n.º 6, 14 | R2.2 | M | Testes das listas por modo; Escape fecha o menu | `[x]` |
| R2.4 `model-profiles-picker` | Seletor por perfis de modelo, com o interruptor Privado e o mapa perfil → modelo da cloud | `webview/pages/app/chat/composer/pickers.ts`, `webview/pages/app/core/models.ts`, `src-tauri/src/chat/models/` | 04 M1, §4; 05 §7.1 | — | M | Teste do mapa; trocar de perfil muda o modelo usado | `[x]` |
| R2.5 `all-models-list` | "Ver todos os modelos": sem duplicados, versões datadas recolhidas, nome legível, ativo no topo | `webview/pages/app/chat/composer/pickers.ts` | 04 Q8; 03 §5 n.º 11 | R2.4 | S | Teste de deduplicação; captura da lista | `[x]` |
| R2.6 `pillar-sidebar` | Barra lateral por pilares; acaba o `state.mode` como modo de barra e o submenu Contexto | `webview/pages/app/shell/sidebar.ts`, `nav.ts`, `chat-list.ts`, `footer.ts`, `webview/pages/app/core/state.ts` | 04 L1, §3.2 | R2.2, R2.3 | L | Testes de navegação; passo novo em `e2e/user-journeys`; capturas | `[x]` |
| R2.7 `code-entry-visibility` | A entrada Código aparece pelas três vias do cânone; as ações "Mudar para…" do Ctrl+K seguem os pilares | `webview/pages/app/shell/search.ts`, `sidebar.ts` | Cânone §1; 04 L1 | R2.6 | S | Teste das três condições | `[x]` |
| R2.8 `connections-center` | Centro Ligações: conectores, calendários, pesquisa web, mensageiros e personalizadas (MCP, OpenAPI) saem das Definições; tipo "Hub" reservado | `webview/pages/app/pages/connectors.ts`, `webview/shared/connector-catalog.json`, `webview/pages/app/settings/permissions.ts`, `integrations.ts` | 04 M5, §3.4; 10 §6.2 R2 | R2.2 | L | Ligar um servidor MCP só a partir de Ligações; não há outro sítio | `[x]` |
| R2.9 `welcome-wizard` | Boas-vindas em 4 passos: onde trabalha, ligar um serviço (chave validada), perfil, "quase pronto" com "Sou programador" | novo `webview/pages/app/pages/welcome.ts`, `webview/pages/app/shell/main.ts`, `settings/providers.ts` | 04 M4, §3.8 | R2.4 | M | Perfil vazio (`HOME` de teste): percorrer e saltar; teste dos passos | `[x]` |
| R2.9a `welcome-compatible-server` | Escolher um servidor compatível com OpenAI no passo 2, verificar o endereço e a chave e escolher o modelo | `pages/welcome.ts`, `core/welcome.ts`, `chat/models/providers.rs` | 04 §3.8 e pedido de 21/12 | R2.9 | M | Perfil novo: primeiro chat no servidor escolhido, zero pedidos a outro serviço; recusa e mudança de destinatário | `[~]` CI do PR pendente; faltam macOS/Windows |
| R2.10 `library-page` | Biblioteca numa página: memórias, páginas, bibliotecas de ficheiros, instruções, competências, fluxos; separador "Fontes" reservado | `webview/pages/app/pages/knowledge.ts`, `libraries.ts`, `instructions.ts` | 04 L3; 03 §5 n.º 15; 10 §6.2 R2 | R2.6 | L | Todos os itens se encontram a partir da Biblioteca | `[x]` |
| R2.11 `artifact-store` | Armazém único com o envelope v1: `ArtifactStore`, blobs por hash, versões sem limite (C3), cifrado por defeito (B5). Substitui o armazenamento dos canvases | `src-tauri/crates/cortex-store/` (módulo `artifacts`), `src-tauri/src/chat/toolkit/canvas.rs`, `outputs.rs`, `src-tauri/crates/cortex-traces/src/registry.rs` | 09 §6.3, §5.4, §14 R2 | R1.6 | M | Testes de versões, deduplicação e cifra; criar e reabrir um documento | `[x]` |
| R2.12 `artifact-gallery` | Galeria Artefactos na Biblioteca (substitui "Resources" e "Apps"); menu "Criar" simples e avançado | `webview/pages/app/canvas/outputs.ts`, `webview/pages/app/pages/` | 09 §9.2, §9.5 | R2.10, R2.11 | M | Artefacto criado aparece na galeria com tipo e origem | `[x]` |
| R2.13 `artifact-panel-header` | Cabeçalho comum no painel (título, tipo, versão, Ver/Fonte, Exportar); alterações do modelo com "Aceitar" e "Desfazer"; Imagem, Diagrama e Código como artefactos | `webview/pages/app/canvas/` | 09 §9.3 | R2.11, R1.5 | M | Edição do modelo abre a vista de alterações; desfazer repõe a versão | `[x]` |
| R2.14 `document-editor` | Editor com formatação (Tiptap, Markdown como fonte, B9), dentro do `iframe`; textos dos painéis traduzidos | `webview/pages/app/canvas/` | 09 §15 n.º 5, §2.4 n.º 11 | R2.13 | M | Negrito e títulos sem escrever Markdown; a fonte fica em Markdown | `[x]` |
| R2.15 `document-export` | Exportar para Word com `docx-rs` (B10) e para PDF | `src-tauri/src/chat/toolkit/outputs.rs` | 09 §12, §15 n.º 10 | R2.11 | M | Teste do DOCX gerado; abrir no LibreOffice | `[x]` |
| R2.16 `presentation-artifact` | Apresentação como tipo (Marp), com modo de apresentar e PDF | `webview/pages/app/canvas/`, `src-tauri/src/chat/toolkit/` | 09 §14 R2, §2.4 n.º 8 | R2.13 | M | Criar, apresentar em ecrã inteiro, exportar | `[x]` |
| R2.17 `home-and-footer-polish` | Rodapé com nome e gasto; ecrã sem modelos com botão; 4 sugestões; títulos na língua da interface; "Aplicações" fora da navegação; capturas de `docs/screenshots/` refeitas | `webview/pages/app/chat/home-view.ts`, `shell/footer.ts`, `scripts/screenshot-pages.mjs` | 04 Q7, Q9–Q12, Q14 | R2.6 | S | Capturas novas | `[x]` |
| R2.18 `i18n-whole-sentences` | Frases inteiras com `{0}` em vez de concatenação; plurais com `Intl.PluralRules`; regra no verificador | `webview/pages/app/core/clock.ts`, `scripts/check-i18n.mjs` | 04 M7; 03 §5 n.º 22 | — | M | `npm run check:i18n` falha com concatenação; "1 ferramenta" certo | `[x]` |
| R2.19 `a11y-typography-tokens` | Tamanhos de letra por tokens; alvos ≥ 32 px; `role="menu"` e `aria-label` nos ícones | `webview/styles/app/**/*.css`, `webview/pages/app/ui/overlay.ts`, `ui.ts` | 04 M8 | — | M | Lint sem `font-size` em px; navegar os menus com teclado | `[x]` |
| R2.20 `ux-quick-fixes` | Bloqueio e ganhos rápidos da auditoria UX: o cartão do Privado oferece transferir um modelo quando não há nenhum; vidro que desfoca sempre, opaco onde o motor não desenha o desfoque; painel suave sob o texto com imagem de fundo; largura do chat normal ou inteira; plurais, datas e "Esvaziar"; "Eliminados recentemente" no básico com "Anular"; marca "Privado" no compositor; contraste AA; `dir="auto"` | `webview/pages/app/`, `webview/styles/app/`, `src-tauri/src/chat/models/` | auditoria UX 17/12 (U1-01, U1-04, U1-05, U1-14, U3-01, U3-07, U3-13, U3-17, U3-18); pedido do dono 17/12 | R2.18 | M | Capturas com e sem desfoque; `npm run check:i18n` | `[x]` |
| R2.21 `icon-set` | Ícones do Phosphor 2.1.1 (MIT), peso regular e preenchido no lugar selecionado e nos botões premidos; só os glifos usados são copiados; `spinner` e `pause`; mais ícones espelhados em direita-para-esquerda | `webview/pages/app/ui/icons.ts`, `ui/icon-glyphs.ts`, `scripts/vendor-icons.mjs` | pedido do dono 18/12 | R2.19 | M | Teste: cada nome de ícone usado existe; capturas | `[x]` |
| R2.22 `palette-and-stop` | Ctrl+K encontra conversas, projetos, agentes ("Correr agora" nas tarefas), páginas e definições, com ações (novo chat, projeto, agente, Privado, largura, tema); ordem: exata e prefixo, depois recentes, depois aproximada; teclado e leitor de ecrã; Esc para uma resposta, com ordem definida (menu, diálogo, paleta, campo, painel) e Esc duas vezes intacto | `webview/pages/app/shell/palette-*.ts`, `shell/search.ts`, `chat/esc-order.ts`, `chat/stop-on-esc.ts` | auditoria UX 17/12 (U2-11, U2-12) | R2.20 | M | Testes da ordem, das fontes, das ações e da ordem do Esc; correr um agente e parar uma resposta com Esc na app | `[x]` #154 |
| R2.23 `version-in-titlebar` | Versão na barra de título e em «Sobre o Cortex», onde se pode copiar; nas compilações de desenvolvimento, revisão curta e asterisco se houver alterações locais | `src-tauri/build.rs`, `src-tauri/src/main_window.rs`, `webview/pages/app/shell/about.ts` | pedido do dono 19/12 | — | S | Testes com e sem Git, com alterações locais e em versão publicada; conferir nos dois temas | `[x]` |
| R2.24 `attachment-receipt` | «O que vai ler?» Na ficha do anexo mostrar destinatário, representação e limites: texto parcial, imagem, transcrição ou referência. Preparar localmente; só transcrever fora da máquina com autorização. | `webview/pages/app/chat/composer/attachments.ts`, `chat/commands/voice_commands.rs`, `chat/models/egress.rs` | análise do Orca, 19/12 | R2.3, R4.7, R5.10b, R6.11b | M | Antes do envio vê-se quem recebe, se segue texto parcial, imagem, referência ou transcrição. Remover áudio dá zero pedidos. Mudar de chat durante a leitura não muda o destinatário. | `[~]` |
| R2.24a `fit-chat-images` | «Quero perguntar sobre esta captura sem a redimensionar à mão.» Otimizar uma cópia no computador. | `chat/composer/fit-image.ts`, `chat/turn/engine/request.rs` | teste de 21/12; 03 §3.2 | R2.3 | M | Colar, escolher e largar uma imagem de mais de 8 MiB. Confirmar no modelo de teste os mesmos bytes da pré-visualização. Se falhar, manter o rascunho sem iniciar uma resposta. | `[~]` |
| R2.24b `image-endpoint` | Um servidor de Chat compatível com OpenAI não garante geração de imagens. Pedir um modelo de imagem explícito e manter o rascunho quando faltar. | `chat/multimedia/media.rs`, `chat/composer/`, `chat/coderun.ts`, `settings/models.ts` | teste de 21/12, 04 §§1.3–1.5 | R2.3 | S | Sem modelo de imagem, o modo de criação não envia nada e abre a definição certa. Com modelo explícito, um erro 404 ou 405 não repete o pedido nem muda de servidor. Percurso Linux `image-endpoint` verificado com reinício. Faltam a integração com os recibos e a verificação no macOS e no Windows. | `[~]` |
| R2.25 `pdf-side-preview` | «Quero conferir a página da fatura.» Leitor local só de leitura, ajustado à largura; reter página na sessão. Sem scripts, endereços externos nem OCR automático. | `webview/pages/app/canvas/side-panel.ts`, `outputs.ts`, novo leitor isolado, `chat/commands/` | análise do Orca, 19/12 | R2.24, R1.7 | L | A página 3 mantém-se após mudar de painel; PDF digitalizado visível mesmo sem texto; ficheiro inválido ou acima do limite dá alternativa segura. Sem tráfego. | `[ ]` |
| R2.26 `visual-selection-note` | «Corrige esta zona.» Começar por imagem, com caixa ajustável e nota editável. Só enviar a seleção confirmada, sem acesso ao resto do ecrã. | `webview/pages/app/canvas/`, `webview/pages/app/chat/chat-view.ts`, `chat/toolkit/` | análise do Orca, 19/12 | R2.24, R1.5, R5.10, R8.9 | M | A mesma imagem na Biblioteca e na resposta admite a mesma nota; ampliar preserva a zona; versão alterada impede aplicação silenciosa; nota cancelada fica fora do pedido. | `[ ]` |
| R2.27 `document-selection-note` | «É esta parcela, aqui.» Reutilizar a nota no PDF e na folha, com página ou célula e versão. Mostrar a alteração através das versões atuais. | `webview/pages/app/canvas/sheet.ts`, leitor R2.25, `versions.ts`, `chat/toolkit/` | análise do Orca, 19/12 | R2.25, R2.26, R8.9 | M | Ao ordenar a folha, uma referência antiga não altera a nova B7; PDF mantém o original e gera proposta separada; não confundir anotação com prova de OCR. | `[ ]` |
| R2.28 `chat-organisation` | Manter os chats à vista depois de os associar a um projeto. Filtrar por projeto e organizar em grupos com nome e cor. | `chat-list.ts`, `chatspage.ts` | pedido do dono, 19/12; 04 §5.6 | R4.1 | M | Encontrar o mesmo chat em ambos os sítios; mudar de grupo por arrasto e por teclado sem alterar a partilha. | `[~]` #219. Testado em Linux nas duas vistas e nos dois temas. Falta validar o arrasto nativo e testar em macOS e Windows. |
| R2.29 `owner-ux-fixes-1219` | Sugerir Ligações uma só vez, ordenar a barra lateral por arrasto e os botões de navegação também pelo teclado, escolher o ícone e a cor do projeto e identificar o repositório em Código. | `webview/pages/app/` | pedido do dono 19/12 | R2.6, R2.21 | M | Testes da sugestão, da ordem e da sua reposição, da mudança de projeto, dos ícones e do nome do repositório. | `[x]` |
| R2.30 `settings-redesign` | Alinhar a navegação das Definições, escolher modelos do servidor e simplificar o catálogo e o progresso do Whisper. | `webview/pages/app/settings/`, `src-tauri/src/chat/` | pedido do dono 20/12 | R2.2, R2.5 | M | Testar a seleção, a pesquisa e o progresso. | `[x]` #227. Seleção, pesquisa e progresso verificados em Linux (`local-day`). |
| R2.31 `ui-polish` | Criar projetos a partir de chats, associar agentes a projetos, preservar o rascunho e sugerir ferramentas. Uniformizar as secções expansíveis. | `webview/pages/app/` | pedido do dono 20/12 | R2.28, R6.7 | M | Testes de criação, associação, rascunhos e sugestões. | `[~]` #244. Repetir o percurso com o serviço de segredos isolado. |
| R2.32 `chat-surface` | Mostrar o consumo de cada chat, agrupar ações e conversas por dia e manter a pergunta à vista sem tapar a resposta. | `chat/`, `chatspage.ts`, `i18n/` | teste de utilização de 20/12, 5, 17 e 18; F49–F51 | R2.28 | M | Testes de preços, contexto, menus, datas e pergunta afixada. | `[x]` |
| R2.32a `live-thinking` | Abrir «A pensar…» enquanto se espera e acompanhar o raciocínio que o fornecedor partilha. | `chat/live-turn.ts`, `chat/live-thinking.ts`, `core/state.ts`, `i18n/` | [pedido do dono de 21/12](reports/DECISOES.md#raciocínio-em-direto-21122026) | R2.32 | S | Abrir antes e depois do primeiro fragmento, manter o foco ao receber texto e confirmar uma resposta sem raciocínio partilhado. | `[~]` |
| R2.33 `onboarding-fit` | Recomendar modelos de conversa e ditado para este computador, identificar o fornecedor e reunir o Privado e os dados enviados em Privacidade. | `local_models/`, `webview/pages/app/` | ensaio 20/12, §6, §9 e §10 | R2.9, R5.3 | M | Testes das estimativas, da seleção e dos destinos. | `[~]` |
| R2.34 `wording-sweep` | Explicar o que fazem os botões, onde ficam as tarefas e a que ficheiros pode aceder cada agente. | `webview/pages/app/`, `i18n/` | teste de utilização de 20/12, 20; pacote H | R2.32 | M | Testes de mensagens, glossário e tratamento por «tu» nas traduções portuguesas. | `[x]` |
| R2.36 `code-highlight` | Realçar a sintaxe nos blocos de código, artefactos, pedidos de aprovação e alterações a ficheiros. | `chat/toolkit/highlight.rs`, `webview/pages/app/` | pedido de 20/12 | R2 | M | Testes de deteção, limites, cache e preservação do texto. | `[~]` |
| R2.38 `action-cards-v2` | Mostrar o cartão de calendário mesmo sem ligação e conservar o rascunho da nota sem cofre. Usar o Decider Flash, quando instalado, para reconhecer paráfrases e filtrar em lote notas, chats e ficheiros do cofre. | Compositor, Decisor e Notas | Visão §10; pedido de 20/12 | R2.37, R5.16 | M | Sem calendário, descarregar o `.ics` ou iniciar a ligação; criar o cofre sem perder texto. Num conjunto fixo, falhar menos paráfrases com o modelo e devolver só os documentos marcados como relevantes. | `[~]` |
| R2.37 `composer-action-cards` | Sugerir ações enquanto escreves, sem enviar o texto para fora do computador. | `decisor/`, `chat/composer/` | Visão do dono §10 | R5.13 | M | Medir a latência e os acertos em português e inglês e testar a confirmação. | `[~]` |
| R2.35 `gallery-fixes` | Unificar a atribuição de agentes, evitar repetições em Projetos e nas tarefas, mostrar custo e retoma e esclarecer a escolha de pasta e a revisão em Código. | `webview/`, `i18n/` | Galeria de 20/12 | R2.31, R2.32 | M | Testes de atribuição, retoma, preços, pastas e avisos. | `[~]` |
| G1 `glass-light` | Vidro com luz (versão 2 do protótipo, sem grão nem WebGL): luz ambiente parada a ~5 % atrás da coluna; aresta de luz junto ao ponteiro no compositor, menus e diálogos; luz de hover em linhas, cartões e botões discretos; anel de luz e auréola à volta do compositor enquanto a IA trabalha, parados em "Reduzidas" e sem composição, ausentes em "Desligadas", alto contraste e transparência reduzida. Sólido sem mudanças | `webview/static/styles/glass.css`, `tokens.css`, `webview/pages/app/ui/glass-light.ts`, `chat/composer/composer.ts` | estudo `glass-magic-proposal.md` (18/12), pacote G1; pedido do dono 18/12 | pacote de movimento (#172) | S | Testes de CSS, do ponteiro e de contraste AA no pior empilhamento; capturas antes/depois (vidro claro e escuro, sólido); p95 entre frames a transmitir não piora | `[x]` [Medições](../openspec/changes/glass-light/design.md): p95 25 e 22,5 ms antes; 19 e 19 ms depois. Dispersão entre ensaios: 19–39 ms. |
| G3 `glass-materials` | Materiais de vidro (ideias do Glassloom, MIT, sem GPUI nem código copiado): Transparente, Normal e Fosco e "Intensidade do vidro" no cartão Material (só com Vidro Líquido); contraste AA do texto sobre qualquer fundo (o fundo que a janela pinta é medido por células e o tom sobe até 4,5:1); bisel na aresta em vez de refração (o WebKitGTK não desenha `url()` em `backdrop-filter`); cabeçalho da folha de cálculo opaco em vez de um desfoque por coluna; vidro mais suave com a janela em segundo plano (eventos de foco do Tauri); "Reduzir transparência" em Legibilidade | `webview/pages/app/theme/glass-material.ts`, `glass-backdrop.ts`, `glass.ts`, `webview/static/styles/glass.css`, `tokens.css`, `webview/pages/app/settings/appearance.ts` | pedido do dono 18/12 (Glassloom); pacote G3 | G1 | M | Testes de AA em todos os materiais, intensidades, paletas e fundos; capturas antes/depois em 3 fundos difíceis; pior contraste antes/depois; p95 entre frames com 4 chats não piora | `[x]` [Medições](../openspec/changes/glass-materials/design.md): p95 sem imagem, 41 e 19 ms antes, 19 e 24 ms depois. Com imagem, 23,5 e 19,5 ms antes, 19,5 e 22 ms depois. |



---

## R3 — Código

**Objetivo:** um repositório com várias tarefas de código em paralelo, cada uma com worktree, branch e PR, do pedido ao merge e à limpeza.

**Feito quando:**
- Três tarefas correm em paralelo no mesmo repositório sem cruzarem ficheiros (jornada e2e).
- O quadro mostra as tarefas em "A trabalhar", "Precisa de ti" e "Para rever".
- Um comentário numa linha do diff volta ao agente e gera uma alteração.
- De uma tarefa abre-se o PR, vê-se o CI e faz-se o merge; a limpeza nunca apaga trabalho por guardar (teste).
- Criar uma tarefa é um só comando de backend; a interface não mexe em permissões.

| ID · nome | Entrega | Módulos principais | Origem | Dep. | Tam. | Verificação | Est. |
|---|---|---|---|---|---|---|---|
| R3.1 `worktree-hygiene` | Guardar `base_commit`, repositório e ramo na conversa; botão "Remover worktree"; modo "Ramo" nas Alterações (`diff base...HEAD`) | `src-tauri/src/chat/toolkit/code/workspace.rs`, `commands/code_commands.rs`, `webview/pages/app/chat/changes.ts` | 08 §7 f0 | R1.4 | S | Testes em `toolkit/code/tests.rs`; remover um worktree na app | `[x]` |
| R3.2 `code-task-entity` | Entidades Repositório e Tarefa (`code_task_id`); comandos `chat_repo_*` e `chat_task_create/list/archive/restore`; worktrees numa pasta da app; lista mínima | novo `src-tauri/src/chat/toolkit/code/tasks.rs`, `workspace.rs`, `commands/code_commands.rs`, `permissions/commands.toml` | 08 §5.2, §7 f3; 02 §5.1 n.º 2 | R3.1 | M | Testes com repositórios temporários; criar duas tarefas | `[x]` |
| R3.3 `code-task-sidebar` | Barra lateral agrupada por repositório, com selos de estado, eventos de estado, fila e limite de concorrência | `webview/pages/app/shell/chat-list.ts`, `sidebar.ts`, `core/state.ts` | 08 §7 f3, §5.4 | R3.2, R2.6 | M | Teste do agrupamento; estados mudam ao vivo | `[x]` |
| R3.4 `code-pillar-space` | Código como espaço próprio: início do pilar, rótulos humanos dos modos, cabeçalho só com "Alterações (n)" e "Terminal", ACP e importação de sessões aqui | `webview/pages/app/chat/home-view.ts`, `chat-view.ts`, `settings/models.ts`, `settings/profile.ts` | 04 L4; 03 §5 n.º 13, 17 | R3.2 | M | Capturas; título e pasta não ficam cortados | `[x]` |
| R3.5 `worktree-environment` | `cortex.json` e `.worktreeinclude`; portas reservadas por tarefa; ▶ Executar e Testes; `.env` copiado fora do que o modelo lê | novo `toolkit/code/environment.rs`, `toolkit/terminal.rs`, `webview/pages/app/chat/terminal.ts` | 08 §7 f4, §5.5 | R3.2 | M | Testes de portas e da lista de negação; duas tarefas correm sem colisão; revisão de segurança | `[x]` |
| R3.6 `task-checkpoints` | Pontos de restauro em `refs/cortex/…`, "Voltar aqui", reverter ficheiro ou bloco | novo `toolkit/code/checkpoints.rs`, `webview/pages/app/chat/changes.ts` | 08 §7 f5 | R3.2 | M | Teste de criar e restaurar; voltar atrás na app | `[x]` |
| R3.7 `line-comments-review` | Comentários por linha no diff do branch, enviados ao agente | `webview/pages/app/chat/changes.ts` | 08 §7 f5 | R3.1 | M | Comentar uma linha e ver o agente responder | `[x]` |
| R3.8 `task-pr-merge-cleanup` | PR com corpo gerado, sondagem do CI, "Corrigir CI", merge (`gh`, `glab` ou local), limpeza segura, reconciliação ao arrancar | `toolkit/code/pull_requests.rs`, `tasks.rs` | 08 §7 f5, §8 | R3.2 | L | Testes da limpeza com alterações por guardar e do estado "órfã"; PR real num repositório de teste | `[x]` |
| R3.9 `repo-task-board` | Quadro de tarefas do repositório | nova `webview/pages/app/pages/repo-board.ts` | 08 §5.4, §7 f5 | R3.3 | M | Teste das colunas; captura com 3 tarefas | `[x]` |
| R3.10 `external-agents-per-task` | ACP com retoma e `cwd` no worktree da tarefa; agente por tarefa; custos reportados | `src-tauri/src/chat/models/acp.rs`, `agent_cli.rs` | 08 §7 f6 | R3.2 | M | Tarefa com agente externo retoma após reiniciar | `[x]` |
| R3.11 `task-artifacts` | Entregáveis da tarefa como artefactos (`origin.codeTaskId`); "Copiar para o repositório" | módulo `artifacts`, `toolkit/code/` | 09 §14 R3 | R2.11, R3.2 | S | Um diagrama da tarefa aparece na galeria com a origem | `[x]` |
| R3.12 `code-pillar-e2e` | Jornada e2e do pilar: três tarefas em paralelo | `e2e/user-journeys/` | 02 §5.4 f3 | R3.8 | S | A jornada passa | `[x]` |
| R3.13 `acp-client-v1-complete` | Lista de agentes conhecidos posta em dia (`claude-agent-acp`, `gemini --acp`, Codex, goose, OpenCode, Qwen, Mistral Vibe); início de sessão do agente; planos e diffs do agente; "Permitir sempre" respeitado; rótulos que respeitam as marcas ("Claude Agent", não "Claude Code") | `src-tauri/src/chat/models/acp.rs`, `agent_cli.rs`, `docs/live-checks.md` | pedido do dono 17/12; relatório ACP | R3.10 | M | Um agente ACP real numa tarefa: início de sessão, plano e diff visíveis | `[x]` |
| R3.14 `acp-registry-catalog` | Catálogo de agentes do registo oficial ACP (npx, uvx ou binário com sha256), descarregado só quando a pessoa abre o catálogo; nada vem instalado; binários proprietários nunca são distribuídos | `src-tauri/src/chat/models/acp_registry.rs`, `webview/pages/app/pages/code-agents.ts` | pedido do dono 17/12; T3 Code | R3.13 | L | Instalar um agente do catálogo e usá-lo numa tarefa; sem rede até abrir o catálogo | `[~]` Ensaios com dados simulados; falta verificar uma tarefa real. |
| R3.15 `agent-provider-profile` | Fornecedor por agente: ambiente limpo, só as chaves do cofre que a pessoa der a esse agente, `llama-server` local quando o agente o aceita | `agent_process.rs`, `acp.rs` | pedido do dono 17/12 | R3.13 | M | Teste: o agente não vê variáveis da app nem outras chaves | `[~]` |
| R3.16 `default-agent-name` | Agente por defeito por repositório. O agente nativo chama-se «Cortex» nas cinco línguas | `webview/pages/app/chat/task-agent.ts` | pedido do dono 17/12; DECISOES F6 | R3.13 | S | «Executada por» [antes](screenshots/default-agent-name/before.png) e [depois](screenshots/default-agent-name/after.png) de guardar o agente do repositório | `[~]` aguarda revisão e integração; fora da versão pessoal 1 |
| R3.17 `code-run-in-worktree` | Numa tarefa de código, `run_code` corre no worktree como o `run` da Shell; o prompt manda correr os testes na pasta, nunca numa cópia; sem a bancada, os comandos sem rede correm com os programas do computador sob bubblewrap (definição avançada para o contentor simples); uma aprovação por tarefa; a revisão mostra ficheiros novos, apagados e renomeados por inteiro | `toolkit/code/`, `src-tauri/src/tools/connectors/bash.rs`, `chat/grants.json`, `webview/pages/app/pages/code*.ts` | auditoria UX 17/12 (U2-06, U2-13) | R6.9, R3.5 | M | Testes da pasta e da aprovação por tarefa; um ficheiro novo aparece inteiro na revisão | `[x]` |
| R3.18 `task-commands-always-sandboxed` | Com a Shell desligada, `run` e `terminal_start` correm na caixa de areia da tarefa, sem rede. | `src-tauri/crates/cortex-tools/src/registry/`, `src-tauri/src/chat/turn/tools.rs`, `toolkit/terminal.rs`, `webview/pages/app/settings/` | teste manual da R1.4 (18/12) | R1.4, R3.17 | M | Teste: perfil novo, a tarefa corre os testes sem ligar a Shell; um comando em segundo plano não escreve fora do worktree; revisão de segurança | `[x]` change `sandboxed-background`: o comando em segundo plano de uma tarefa corre na sandbox bubblewrap da tarefa (sem rede), com a aprovação do `run`; opção avançada "neste computador", que pergunta sempre e não tem "Permitir sempre"; o `run` em sandbox existe com a Shell desligada (a Shell passa a querer dizer "comandos neste computador"); nomes humanos das permissões em 5 línguas; testes em `isolation_tests.rs` e `background_tests.rs`, e na app a 18/12. Fica de fora a porta para abrir o servidor de desenvolvimento no navegador (a sandbox não tem rede; `pasta` poderia reencaminhar só uma porta local, mas não existe no toolbox nem no macOS/Windows): até lá, quem precisa escolhe "neste computador" |
| R3.18b `local-dev-port` | Só se houver procura: autorizar uma porta local da tarefa | Caixa de areia | Revisão de 19/12 | R3.18 | S | Sem autorização não abre. Outra porta e acessos externos são recusados. | `[ ]` |
| R3.19 `dogfood-fixes-1` | O que o primeiro teste de Cortex em Cortex mostrou: edições ambíguas recusadas com as linhas, pista quando o texto não aparece, excerto numerado ao editar, uma edição falhada nunca aparece como feita; leitura por linhas e pesquisa no conteúdo; o fim da saída dos comandos; um turno preso na mesma chamada falhada para; 200 passos, custo e tempo por turno numa tarefa; comandos só de leitura sem perguntar; um só interruptor da Shell; o worktree recebe `node_modules`/`target` em reflink; a tarefa mantém o modelo e mostra custo; prompt curto de código; cache do prompt | `cortex-kernel/src/stuck.rs`, `read_only.rs`, `tools/connectors/filesystem/`, `chat/turn/engine/`, `chat/toolkit/code/environment/seed.rs`, `webview/pages/app/chat/` | `.git/claude-tools/dogfood-1.md`, `harness-lessons.md` | R3.18 | M | Testes de cada ponto (casos adversariais no analisador); segundo teste em Cortex com mistral-5-nano e Opus, comparado com o primeiro | `[x]` change `dogfood-fixes-1`; resultados do segundo teste em `.git/claude-tools/dogfood-2.md` |
| R3.20 `code-sandbox-dev-tools` | Compilar, testar e fazer commits no ramo da tarefa sem rede, com as ferramentas instaladas e cópias independentes das dependências | `cortex-machines/src/task_shell/`, `chat/cli/headless_code.rs`, `toolkit/code/environment/`, `webview/pages/app/chat/code-tasks.ts` | teste de Cortex em Cortex (19/12) | R3.19 | M | Testes de Git, revisão de alterações, Cargo, isolamento da pasta pessoal e cópia de dependências; tarefa sem janela com modelo | `[x]` #185. F8: ferramentas instaladas. A procura de Git fica em R13.4d. |
| R3.20b `scoped-task-git` | Estado, diferenças e reposição por ficheiro na tarefa (F5). | Código | Revisão de 19/12 §5, 6 | R1.4, R3.6, R3.18, R3.20 | M | Repor só a ordenação indevida num worktree ligado. Preservar uma edição anterior, o outro ramo e o checkout principal. Recusar caminhos exteriores. Sem acesso geral ao Git do anfitrião. | `[x]` change `scoped-task-git`. Coberto pela R3.20; testes em `cortex-machines/src/task_shell/scoped_git_tests.rs`. |
| R3.21 `app-dogfood-fixes-1` | Mostrar a criação da tarefa e o recibo do commit (F3, F4, F6, F7). | Código | Revisão de 19/12 §5, 5 | R3.2, R3.8, R3.10 | S | «Cortex» não mostra a dica de agente externo. Num repositório lento há indicação imediata, sem segunda submissão. Falha mantém o pedido e permite tentar de novo. Mensagem proposta editável e legível. Confirmar mostra hash curto, ramo e «Abrir PR». Se falhar, preservar texto e diff. Nenhum push automático. Conferir o recibo com R3.20b no passo 7. | `[x]` #189. O percurso de Código verifica o progresso e o recibo com o hash e o ramo. |
| R3.22 `key-aware-overlap` | Afinar o aviso de R6.26: nos ficheiros de traduções e do catálogo que se juntam por chave, ignorar apenas alterações compatíveis | `chat/toolkit/code/overlaps.rs` | teste na app, 19/12 (F12) | R6.26 | S | Chaves independentes em ficheiros com fusão comprovada não avisam. Mesma chave incompatível, erros de leitura e ficheiro comum continuam a avisar. | `[x]` change `key-aware-overlap` |
| R3.23 `responsive-review` | «Cabe num telemóvel?» Oferecer largura estreita ou normal e uma nota sobre captura da página de teste autorizada. Sem SDK móvel. | `webview/pages/app/chat/devsite.ts`, `webview/pages/app/pages/agent-screen.ts`, navegador de R13.11 | análise do Orca, 19/12 | R13.11, R2.26, R6.12 | M | Duas larguras reproduzíveis; destino bloqueado continua bloqueado; a legenda diz «pré-visualização web» e nunca afirma ter testado iOS. | `[ ]` |
| R3.24 `worker-conversation-id` | Os subagentes do `delegate` deixam de falhar logo ao arrancar: a conversa temporária de cada um tem um id que cabe no limite do arquivo, e o que criam pertence ao chat que os lançou | `cortex-store/src/store.rs`, `chat/turn/subagents.rs`, `chat/toolkit/canvas.rs` | teste na app, 19/12 | R3.19 | S | Um subagente de um chat com id uuid chega ao modelo e entrega o relatório; o id do subagente é válido e leva ao chat de origem | `[x]` change `worker-conversation-id` |
| R3.26 `sandbox-cargo-home` | As tarefas de código encontram o Rust instalado com `CARGO_HOME` e `RUSTUP_HOME`, ou numa pasta pessoal ligada por atalho | `cortex-machines/src/task_shell/tools.rs` | teste na app, 19/12 (F19) | R3.20 | S | Teste: o Cargo e as toolchains fora da pasta pessoal são montados só para leitura | `[x]` change `sandbox-cargo-home` |
| R3.31 `run-experience` | Ver o modo, escolher o agente, acompanhar instruções e experimentar HTML na conversa | `chat/`, `turn/`, `canvas/` | teste na app, 20/12 (4–9, 12–14) | R3.13, R3.27 | M | Testes de aprovação, entrega, pré-visualização isolada e opções de Código | `[~]` change `run-experience` |
| R3.30 `dogfood-fixes-1219` | A primeira mensagem fica na tarefa, os estados dos subagentes são traduzidos e a compilação não enche a lista de alterações | `chat/composer/`, `subagents.rs`, `task_shell.rs`, `code/generated.rs`, `package.json` | teste na app, 19/12 (F23, F25, F26, F29) | R3.20, R3.21 | S | Testes: envio na fila, atividade traduzida, Cargo fora da pasta de trabalho, ficheiros versionados visíveis e validação sem rede | `[x]` change `dogfood-fixes-1219` |
| R3.36 `code-review-oneclick` | Rever e integrar uma tarefa de Código num clique, com mensagem editável e proteção das alterações por guardar | `chat/changes.ts`, `chat/task-pr.ts`, `toolkit/code/`, `i18n/` | teste na aplicação, 20/12 (4, 13 e 14) | R3.8 | M | Testes de integração local e remota, autoria e ações de revisão | `[x]` change `code-review-oneclick` |
| R3.32 `owner-test-fixes` | Saída do Bash legível, título após a saudação, texto do modelo intacto, permissões compactas, emojis, som e erros do fornecedor | `chat/`, `core/`, `settings/`, `i18n/`, `tokens.css` | teste na app, 20/12 (F37–F44) | R3.30 | S | Testes de saída, títulos, traduções, modo Automático, pré-visualização, tipos de letra e erro 404 | `[x]` change `owner-test-fixes` |
| R3.33 `agents-routines-fixes` | As rotinas executam a tarefa e mostram as ligações em falta. Aprovações, Email e página do agente mais simples | `engine/scheduled.rs`, `chat/approvals.ts`, `pages/` | teste na app, 20/12 (1, 2, 7, 8, 19) | R3.30 | S | Testes: execução sem nova rotina, ligações, destinatários e servidores. Falta a descrição do ponto 19 | `[~]` #236. Confirmar o ponto 19 na aplicação. |
| R3.34 `code-simplify` | No Código, as tarefas que precisam de ti aparecem primeiro e as concluídas ficam recolhidas | `chat/code-tasks.ts`, `pages/repo-board-model.ts`, `chat/home-view.ts` | pedido do dono, 20/12 | R3.3, R3.8 | S | Testes de agrupamento e mudança de estado; detalhes e opções de worktree a pedido | `[x]` change `code-simplify` |
| R3.35 `code-auto` | No modo Automático, as tarefas e conversas de Código trabalham na pasta autorizada sem interrupções. Podes escolher «Perguntar mais vezes» nas opções avançadas. | `approval/code_auto.rs`, `chat/turn/`, `settings/` | pedido do dono, 20/12 | R3.32 | M | Testes de comandos, modos, limites da pasta e sessões sem pedidos de autorização | `[~]` #239. Faltam macOS e Windows. |
| R3.37 `dogfood-fixes-3` | Aceitar worktrees ligados, confirmar pastas no arranque, concluir subagentes e orientar as verificações e o commit da tarefa | Código, Projetos | Ensaio F52, 20/12 | R3.30 | S | Testes com Git, eventos fora de ordem e navegação | `[~]` #240. Repetir F52 com um modelo real e confirmar o diálogo nativo. |
| R3.35 `code-auto` | No modo Automático, as tarefas e conversas de Código trabalham na pasta autorizada sem interrupções. Podes escolher «Perguntar mais vezes» nas opções avançadas. | `approval/code_auto.rs`, `chat/turn/`, `settings/` | pedido do dono, 20/12 | R3.32 | M | Testes de comandos, modos, limites da pasta e sessões sem pedidos de autorização | `[~]` change `code-auto` |
| R3.37 `dogfood-fixes-3` | Aceitar worktrees ligados, confirmar pastas no arranque, concluir subagentes e orientar as verificações e o commit da tarefa | Código, Projetos | Ensaio F52, 20/12 | R3.30 | S | Testes com Git, eventos fora de ordem e navegação | `[~]` change `dogfood-fixes-3` |
| R3.38 `test-hermetic-git` | Isolar os repositórios dos testes e usar uma pasta pessoal temporária nas provas de isolamento | Código, testes | Fugas nos testes, 20/12 | R3.37 | S | Repositórios dentro de outros e recusa de execução sem isolamento | `[~]` change `test-hermetic-git` |
| R3.29 `task-status-follows-repo` | O estado da tarefa acompanha a integração ou o fecho fora da aplicação | `code/task_status.rs`, `chat/code-status.ts`, `pages/repo-board.ts` | pedido do dono 19/12 (R8.5 ficou «Para rever» depois de integrada) | R3.8 | M | Testes com repositórios Git: integração direta, squash, rebase, ficheiros iguais e ramo apagado, com e sem acesso à origem | `[x]` change `task-status-follows-repo` |
| R3.28 `quiet-after-limit` | Ao atingir um limite, o turno termina sem pedir sugestões ao modelo nem enviar a mensagem seguinte da fila | `chat/turn-end.ts`, `chat/queue.ts`, `conversations_commands.rs` | revisão dos limites, 19/12 | R13.4a, R13.4c | S | Testes: a fila fica disponível para envio manual e não há sugestões; num turno normal, mantêm-se os dois comportamentos automáticos | `[x]` change `quiet-after-limit` |
| R3.27 `sandboxed-background-auto` | Em «Automático», os comandos em segundo plano na caixa de areia da tarefa correm sem perguntar, também nos subagentes | `chat/turn/subagents.rs`, `chat/turn/engine/` | teste na app, 19/12 (F20) | R3.18, R3.20 | S | Teste: o subagente herda o modo e o âmbito da tarefa; com pedido de rede, sem isolamento, em «Perguntar» ou perante uma ação irreversível, pede autorização | `[x]` change `sandboxed-background-auto` |
| R3.25 `long-answers-reach-model` | Uma resposta longa da pessoa a uma pergunta do `ask_user` chega inteira ao modelo, e uma nota de corte só manda usar `read_tool_output` quando o texto completo ficou guardado | `cortex-kernel/src/context.rs`, `chat/turn/engine/steps.rs`, `webview/pages/app/chat/approvals.ts` | teste na app, 19/12 | R3.19 | S | Uma resposta colada de 9000 caracteres chega inteira a todos os pedidos seguintes; cada nota com `read_tool_output` aponta para uma saída guardada | `[x]` change `long-answers-reach-model` |

F2 era do controlador de testes. F5 não cria uma fila. A espera pertence a R3.21. F1 fica em R4.10. As variantes de R3.10 são tarefas em paralelo, não a arena de modelos.

---

## R4 — Projetos

**Objetivo:** projetos que partilham conhecimento: caderno do projeto, registo de decisões, pesquisa no projeto e página do projeto.

**Feito quando:**
- Um chat novo responde certo sobre uma decisão tomada noutro chat do mesmo projeto (o caso "ficar em Alfama").
- A página do projeto tem as abas Caderno · Decisões · Ficheiros · Chats · Memórias e abre logo ao criar o projeto.
- Uma decisão nasce como proposta, aceita-se com um clique e pode ser substituída, sempre com a origem citada.
- O topo do chat diz o que está a usar ("A usar: instruções + 2 chats").
- A pesquisa no projeto devolve resultados com citação clicável.

| ID · nome | Entrega | Módulos principais | Origem | Dep. | Tam. | Verificação | Est. |
|---|---|---|---|---|---|---|---|
| R4.1 `project-page` | Página do projeto no lugar do diálogo: Chats, Ficheiros, Memórias e instruções à vista | nova `webview/pages/app/pages/project-home.ts`, `webview/pages/app/shell/projects.ts`, `main.ts` | 08 §4.4; 04 L2; 03 §5 n.º 9, 29 | R2.6 | M | Criar projeto abre a página; teste das abas | `[x]` |
| R4.2 `chat-cards` | Cartão-resumo incremental por chat, no lugar de `project_digest`; `Project.share_mode`; `share_with_project` por chat | `src-tauri/crates/cortex-store/src/store.rs`, `src-tauri/src/chat/turn/engine.rs` | 08 §4.2, §7 f1 | R1.2 | M | Teste do cartão incremental; excluir um chat da partilha | `[x]` |
| R4.3 `project-notebook` | Caderno do projeto (`notebook.md`) com histórico, consolidado em segundo plano; aba Caderno; vista de contexto; nasce no envelope | novo `src-tauri/src/chat/grounding/project_notebook.rs`, `turn/engine/prompt.rs`, `project-home.ts` | 08 §4.3, §7 f1; 09 §14 R4 | R4.1, R4.2, R2.11 | M | Teste do orçamento do prompt; o caderno atualiza depois de um chat | `[x]` |
| R4.4 `decision-log` | Registo de decisões com origem e estados; aba Decisões; caixa "Para rever" reutilizável pelo Hub | `src-tauri/src/chat/grounding/`, `project-home.ts` | 08 §7 f2; 10 §6.2 R4 | R4.3 | M | Teste dos estados; repetir o caso de Alfama | `[x]` |
| R4.5 `project-search` | Pesquisar no projeto com `search_project`. Abrir citações de mensagem. | `src-tauri/src/chat/turn/builtins/recall.rs`, `schemas.rs`, `base/tool_names.rs`, `grounding/retrieval.rs`, `src-tauri/crates/cortex-store/src/index.rs` | 08 §7 f0, f2 | R4.2 | M | Testes de ordenação e de âmbito; a citação abre a mensagem | `[x]` |
| R4.5b `open-project-source` | Conferir o que outro chat decidiu. | Projetos | Revisão de 19/12 §5, 20 | R4.3, R4.4, R4.5 | S | Uma decisão e uma secção do caderno abrem no ponto citado. Retirar a partilha elimina a recuperação. Fonte removida dá explicação e nunca abre outra. | `[x]` |
| R4.6 `project-files-artifacts` | Aba Ficheiros com os artefactos do projeto; "Guardar numa pasta à minha escolha" (em claro, serve para git); campo `fontes` no projeto | `project-home.ts`, módulo `artifacts` | 09 §14 R4, §6.3; 10 §6.2 R4 | R4.1, R2.11 | M | A pasta escolhida lê-se fora do Cortex; teste do modo em claro | `[x]` |
| R4.7 `office-import-templates` | Importar DOCX, PPTX e XLSX como artefactos; modelos de documento e de apresentação | `src-tauri/src/chat/toolkit/`, módulo `artifacts` | 09 §14 R4, §12 | R2.11 | M | Testes com ficheiros de exemplo; importar e editar | `[x]` |
| R4.8 `library-project-scope` | Âmbito "tudo / este projeto" na Biblioteca | `webview/pages/app/pages/knowledge.ts`, `libraries.ts` | 04 L3 | R2.10, R4.1 | S | O filtro mostra só o que é do projeto | `[x]` |
| R4.9 `project-tasks` | Tarefas e próximo passo no projeto (auditoria UX 17/12, U3-03 e U1-08; pedido do dono): tarefas com prazo e lembrete que só notifica, um próximo passo escolhido pela pessoa, estado do projeto (ativo, em pausa, concluído), aba Tarefas, "As tuas tarefas" fora de projetos, ferramentas `…_todo` com anular e propostas a aceitar, e as tarefas de hoje no ecrã Hoje | novo `src-tauri/src/chat/grounding/project_tasks.rs`, `turn/builtins/todos.rs`, `commands/project_task_commands.rs`, `webview/pages/app/pages/project-tasks.ts`, `core/tasks.ts`, `chat/todo-cards.ts` | auditoria UX 17/12 (U3-03, U1-08); 08 §4.4 | R4.1, R4.4, R6.22 | M | Testes do modelo, das ferramentas (anular, aprovação de apagar), das propostas e dos lembretes (uma vez, também depois de a app estar fechada; Privado); criar tarefas à mão e pelo chat na app | `[x]` #152 |
| R4.10 `project-code-repository` | Associar um projeto a um repositório de Código e abrir o respetivo quadro a partir da página do projeto, sem copiar tarefas nem alargar permissões | Projetos, `webview/pages/app/pages/repo-board.ts` | teste na app, 19/12 (F1) | R4.1, R4.9, R3.9, R1.4 | M | Reabrir o projeto leva ao repositório escolhido; desfazer a ligação mantém os ficheiros e as tarefas dos dois lados | `[x]` |
| R4.11 `project-code-agents` | Mudar de projeto, ver o resumo e abrir os seus repositórios e agentes. Filtrar Código e Agentes por projeto. | `project-home.ts`, `repo-board.ts`, `agents.ts` | pedido do dono, 19/12; 08 §4.4 | R4.10, R2.28, R3.13, R3.15, R3.16, R6.14 | L | Partir de uma decisão, escolher um de dois repositórios e rever a alteração do agente na tarefa certa. | `[~]` #228. Execução no Cortex e revisão por versão implementadas. Faltam os executores externos com controlo de permissões e a verificação em macOS e Windows. |
| R4.12 `repo-graph` | Criar um mapa local de ficheiros, símbolos e importações do repositório, para explorar à mão e consultar nas tarefas de Código. | Projetos e Código | Understand-Anything (KnowifyLab, MIT), 20/12; só a ideia, sem copiar código | R4.10 | L | Sem rede, a pessoa e a tarefa encontram os mesmos três ficheiros, símbolos e duas importações do repositório de teste. | `[ ]` |
| R4.13 `diff-impact` | Antes da revisão, usar o mapa para listar o que uma alteração pode afetar. | Código e revisão | Understand-Anything (KnowifyLab, MIT), 20/12; só a ideia, sem copiar código | R4.12 | M | Se A importar B e B importar C, o diff de um símbolo de C indica B e A e exclui D, independente. | `[ ]` |



---

## R5 — Modelos

**Objetivo:** `llama-server` incluído na app, deteção do dispositivo com teste inicial, perfis automáticos por hardware e o Decisor.

**Feito quando:**
- Numa instalação nova, "Privado (no computador)" funciona sem instalar o Ollama: a app descarrega e corre o modelo do perfil.
- O ecrã "Este computador consegue correr" mostra o resultado do teste inicial; "Automático" escolhe o dispositivo.
- Num computador sem placa gráfica, o perfil Inteligente usa a cloud ou diz "Não disponível neste computador".
- O Decisor encaminha um pedido e mostra o porquê; as decisões ficam registadas.
- Uma ação destrutiva pede sempre aprovação, diga o Decisor o que disser (teste).

| ID · nome | Entrega | Módulos principais | Origem | Dep. | Tam. | Verificação | Est. |
|---|---|---|---|---|---|---|---|
| R5.1 `local-model-defaults` | Fixar os modelos por defeito com as medições (P3) e o teste cego de PT-PT (C4) | `docs/`, `src-tauri/src/chat/models/local_models.rs` | 05 §9 ponto 6 | P3, dono | S | Tabela de medições no repositório; teste C4 por avaliação automática (juiz às cegas e contagem de marcas do Brasil), 17/12/2026 | `[x]` |
| R5.2 `llama-server-sidecar` | `llama-server` (Vulkan) como processo gerido pela app; ferramentas e visão; contexto ≥ 32K; empacotamento | `src-tauri/src/chat/models/local_models/server.rs`, `downloads.rs`, `flatpak/` | 05 §9 f1, §6.1; B6 | — | L | Teste do ciclo de vida; chat local com ferramenta | `[x]` |
| R5.3 `device-detection-startup-test` | Deteção de RAM, VRAM e placa; cadeia de recurso; teste curto; ecrã "Este computador consegue correr"; escolha manual no avançado | `src-tauri/src/chat/models/local_models/`, `webview/pages/app/settings/models.ts`, `welcome.ts` | 05 §6.2, §9 f2b | R5.2 | M | Testes da cadeia com hardware simulado; correr o teste na app | `[x]` |
| R5.4 `hardware-profile-catalog` | Perfis por hardware no lugar de `CATALOG`; `mmproj` com o Equilibrado; níveis de 4 e 8 GB | `src-tauri/src/chat/models/local_models.rs`, `webview/pages/app/core/models.ts` | 05 §7.2, §3.7, §9 f2 | R5.1, R5.3, R2.4 | M | Teste da tabela hardware → modelos; trocar para Privado | `[x]` |
| R5.5 `gpu-memory-manager` | Gestor de memória da placa: um dono de cada vez, descarrega antes de carregar | `src-tauri/src/chat/models/local_models/` | 05 §6.4 | R5.2 | M | Teste da regra; trocar de perfil sem ficar sem memória | `[x]` |
| R5.6 `embeddings-harrier-reranker` | Embeddings harrier-oss-v1-0.6b (dimensão guardada no índice, índice refeito) e Qwen3-Reranker-0.6B | `src-tauri/src/chat/grounding/embeddings.rs`, `retrieval.rs` | 05 §9 f3 | R5.2 | M | Teste da dimensão; pesquisa semântica em português | `[x]` |
| R5.7 `decisor-core` | O Decisor: `decide(state, questions) -> {option: prob}` em três níveis (heurísticas, Laya local, Haiku 5.5); interface de "pergunta de escolha"; registo das decisões | `src-tauri/src/chat/models/router.rs`, novo módulo do Decisor | 05 §4.5, §9 f4; 10 §6.2 R5 | R5.2 | M | Testes dos limiares e do recurso sem `/v1/systemone` | `[x]` |
| R5.8 `decisor-routing` | Decisor ligado ao encaminhamento: modo, responder ou escalar, bloqueio de escalada com dados sensíveis; o porquê na interface | `src-tauri/src/chat/models/router.rs`, `webview/pages/app/chat/` | 05 §4.5, §8.1 | R5.7 | M | Texto com dados pessoais não vai para a cloud (teste) | `[x]` |
| R5.9 `decisor-approval-risk` | Pontuação de risco nas aprovações: só pode tornar o pedido mais frequente | `src-tauri/crates/cortex-kernel/src/approval.rs` | 05 §4.5 | R5.7 | M | Teste: destrutivo pede sempre; revisão de segurança | `[x]` |
| R5.10 `artifact-classification-policy` | `classification` decide que perfis leem um artefacto; capacidade `model` das aplicações, com o perfil Rápido | módulo `artifacts`, `webview/pages/app/canvas/` | 09 §14 R5, §11.2 | R2.11, R5.8, R1.7 | M | Artefacto confidencial não chega a um modelo na cloud (teste) | `[x]` |
| R5.10b `confidential-outputs` | Impedir saídas indiretas. | Privacidade | Revisão de 19/12 §5, 12 | R5.10, R5.14, R5.15, R6.27b | M | Um marcador confidencial lido localmente não chega a email, MCP, hook, subagente remoto nem pesquisa. Um destino de teste confirma zero contactos proibidos. | `[~]` |
| R5.10c `routine-webhook-scope` (P0.1) | Impedir que o webhook de uma rotina leve texto que não é a resposta verificada dessa execução. | `turn/engine/scheduled.rs`, `automation/tasks/webhooks.rs`, `automation/run_results.rs` | Correção de confidencialidade, 21/12 | R5.10b, R6.20a, R13.4a | S | Um recetor local recebe a resposta só da execução verificada. Limite, falha ou execução ultrapassada enviam só o estado. Chat temporário, leitura confidencial ou identidade duvidosa dão zero pedidos. Um redirecionamento não repete o envio. | `[~]` |
| R5.11 `decisor-laya` | Ensaio com resultado negativo. Comparar Laya com o leitor de R5.7, sem impor a troca. | `src-tauri/src/chat/models/decisor/` | Cânone §3; 05; auditoria 2026-12-17 | R5.7 | M | Medir acerto e latência nas mesmas perguntas. | `[x]` medido: o Laya acerta 42 de 72 e a R5.7 64; por defeito fica o modelo local, o Laya é opção avançada (`docs/modelos-locais-medicoes.md`) #144. |
| R5.12 `bundle-llama-server` | Incluir o motor `llama-server` nos pacotes. Os pesos são obtidos à parte. | pipeline de release, `src-tauri/tauri.conf.json` | B6; seguimento da R5.2 | R5.2 | M | Motor incluído. Com pesos locais, resposta sem rede. Prova distribuída em V1.3L. | `[x]` |
| R5.13 `decisor-testset-check` | Ensaio escrito: linhas de base "só comprimento" e "só palavras" na medição; 68 casos novos com comprimento igual entre opções, de outro autor, nunca usados para ajustar; medir de novo Laya, leitor generativo e centróides sobre vetores do harrier; outros modelos de decisão | `docs/modelos-locais-medicoes.md`, `decisor/tests/measure.rs`, `decisor/testset-heldout.json`, `decisor/vectors.rs` | análise JEPA §2 n.º 1 e 3 | R5.11 | S | Nos casos novos, "só comprimento" fica no acaso; tabela das leituras com latência; decisão escrita sobre os centróides | `[x]` "só comprimento" 29 de 68 (acaso 26); leitor generativo 52, centróides 53, Laya 25; o defeito fica; os centróides passam no encaminhamento (31 de 32) e entram como opção avançada "Rápido (vetores)"; o Decider Flash v1.3 (fora da app) acertou 57 (#157) |
| R5.14 `vector-store-privacy` | Com o Privado ligado nada vai para um Qdrant fora deste computador; bibliotecas com classificação (uma confidencial nunca sai nem chega a um modelo na cloud); confirmação antes de copiar para um Qdrant noutro sítio; cada cópia no registo auditável | `grounding/embeddings/qdrant.rs`, `reach.rs`, `webview/pages/app/pages/libraries.ts` | auditoria independente 18/12 (C3) | R5.6, R5.10, R6.11 | M | Testes do Privado e das bibliotecas confidenciais; trocar para um Qdrant noutro sítio pede confirmação | `[x]` #155 |
| R5.15 `network-egress-inventory` | Inventário das saídas de rede (`docs/network.md`) com `scripts/check-network.py` no CI; mini-apps só com bibliotecas da app (sem CDN nem fontes da Google); sem procura de atualizações antes de a pessoa escolher; o Privado passa todas as ligações por uma porta única (`chat/models/egress.rs`) | `docs/network.md`, `scripts/check-network.py`, `chat/toolkit/canvas.rs`, `chat/models/egress.rs` | auditoria independente 18/12 (C4, M8, F3) | R1.7, R5.8 | M | Um destino novo no código faz falhar a verificação; primeiro arranque sem pedido ao servidor de atualizações | `[x]` #158, #159 |
| R5.16 `decider-flash-option` | Decider Flash v1.3 (Apache-2.0, 4B) como opção avançada do Decisor, nunca por defeito; descarregado só quando a pessoa o escolhe | `src-tauri/src/chat/models/decisor/`, `local_models/catalog.rs`, `webview/pages/app/settings/this-computer.ts` | R5.13; DECISOES F1 | R5.13 | S | Escolher a opção descarrega o modelo e o Decisor usa-o; o defeito não muda (teste) | `[~]` aguarda revisão e fusão |
| R5.17 `headless-local-models` | `cortex-desktop -p "Olá" --model local/<id>` corre um modelo embutido: a aplicação localiza a pasta dos modelos antes de executar os comandos sem janela | `src-tauri/src/app.rs`, `reporting.rs`, `tests/headless_local_models.rs` | V1.3 (encontrado ao escolher como conduzir a app no macOS) | R5.12 | S | `headless_local_models.rs`: resposta em `-p` com serviço llama simulado. Falta anexar prova com modelo e hardware reais. | `[x]` |
| R5.18 `harness-no-giveup` | O Código identifica a raiz e os ramos, pede uma única vez que se retome uma tarefa sem alterações nem justificação e limita os resultados das ferramentas | `toolkit/code.rs`, `turn/engine/`, `cortex-kernel`, `filesystem` | `harness-uplift-1` §3.5 e §5 | R13.1a | S | Testes com Git sem `main`, HEAD destacado, retoma única, registos longos e leitura por páginas | `[x]` |



---

## R6 — Agentes

**Objetivo:** Ligação Podman/Docker, primeira versão de uma máquina por agente e ecrã ao vivo com "Assumir controlo".

**Feito quando:**
- Ligações mostra "Podman … pronto" com um clique.
- Um agente abre o Chromium na sua máquina, pesquisa e preenche um formulário; nada toca no ecrã do teu computador.
- Vês o ecrã do agente ao vivo e "Assumir controlo" pausa o agente; Esc duas vezes para tudo.
- Não correm mais de 2 máquinas ativas ao mesmo tempo (C11).
- Criar um agente "que lê os emails todas as manhãs" oferece "Ligar Email" e o agendamento antes de guardar.

| ID · nome | Entrega | Módulos principais | Origem | Dep. | Tam. | Verificação | Est. |
|---|---|---|---|---|---|---|---|
| R6.1 `containers-connection` | Crate `cortex-machines` com a deteção tirada de `workbench.rs`; trait `Screen` em `computer.rs` sem mudar comportamento; Ligação "Podman / Docker" só de estado | novo `src-tauri/crates/cortex-machines/`, `src-tauri/src/chat/toolkit/workbench.rs`, `computer.rs`, novo `src-tauri/src/tools/connectors/containers.rs`, `webview/shared/connector-catalog.json` | 07 §7 F0, §6.9 | R2.8 | M | Testes atuais verdes; a Ligação mostra versão e estado | `[x]` |
| R6.2 `agent-machine-image` | Imagem da máquina (Xvnc, openbox, Chromium, xdotool), construída com etiqueta = hash | novo `src-tauri/assets/desktop/Containerfile`, `toolkit/machines/image.rs` | 07 §5.1, §7 F1; C7 | R6.1 | M | A imagem constrói e arranca; teste da etiqueta | `[x]` |
| R6.3 `agent-machine-lifecycle` | Uma máquina por agente: criar, iniciar, parar, destruir; `Agent.machine`; limite de 2; rede ligada/desligada; estado na página do agente | novo `toolkit/machines/` (`mod.rs`, `lifecycle.rs`), `src-tauri/src/chat/automation/agents.rs`, `commands/agents_commands.rs` | 07 §6.2, §7 F1; C11 | R6.2, R1.4 | M | Testes do gestor e do limite; criar e destruir na app | `[x]` |
| R6.4 `machine-computer-use` | `MachineScreen`; despacho de `computer` pelo alvo do agente; `Effects::InsideMachine`; o ecrã da máquina conta como fonte não confiável | `toolkit/computer.rs`, `src-tauri/src/chat/turn/tools.rs`, `src-tauri/crates/cortex-kernel/src/approval.rs`, `src-tauri/crates/cortex-tools/src/exposure.rs` | 07 §6.6, §7 F1, §8 | R6.3 | M | O agente clica só dentro da máquina; teste de exposição; revisão de segurança A heurística não prova intenção nem autoriza efeitos externos. Exigir R13.8a para ações de risco. | `[x]` |
| R6.5 `machine-live-screen` | Painel "Ecrã do agente" (noVNC, só ver), por WebSocket local com token por sessão | `toolkit/machines/stream.rs`, `cortex-machines/src/rfb.rs`, `webview/pages/app/pages/agentpanel.ts` | 07 §6.5, §8 | R6.4 | M | Ver o ecrã ao vivo; teste: sem token não há ligação; nada fora de `127.0.0.1` | `[x]` |
| R6.6 `machine-take-control` | "Assumir controlo", "Devolver", "Pausar"; o teu rato tem prioridade; Esc duas vezes; pausa de 3–5 s antes de ações irreversíveis; marcar onde vai clicar | `agentpanel.ts`, `cortex-machines/src/policy.rs` | Cânone §5; 07 §6.5 | R6.5 | M | Testes da política; assumir e devolver na app A heurística não prova intenção nem autoriza efeitos externos. Exigir R13.8a para ações de risco. | `[x]` |
| R6.7 `agent-create-wizard` | Criar agente em 3 passos (o que faz, a que precisa de aceder com botões "Ligar", quando); formulário completo em "Avançado"; correções do detalhe; modelos traduzidos | `webview/pages/app/pages/agents.ts`, `src-tauri/src/chat/automation/agents/templates.rs` | 03 §5 n.º 2, 18, 19; 04 M6 | R2.8 | M | Refazer o caso `ux-47`; teste da deteção de ligações em falta | `[x]` |
| R6.8 `agent-run-artifacts` | Resultados de uma execução como artefactos com versões (`origin.agentRun`), com relatório | `src-tauri/src/chat/automation/`, módulo `artifacts` | 09 §14 R6 | R2.11, R6.3 | M | O resultado aparece na galeria com a origem | `[x]` |
| R6.9 `task-bash-container` | O `bash` das tarefas de código corre em contentor Podman (C1): escrita só no worktree e caches, sem `$HOME`; bubblewrap como recurso | `src-tauri/src/tools/connectors/bash.rs`, `toolkit/sandbox.rs`, `cortex-machines` | 08 §5.5, §7 f6; 02 §5.4 f3 | R6.1, R3.2 | M | Teste: escrever fora do worktree falha; revisão de segurança | `[x]` |
| R6.10 `mcp-apps-bridge` | Protocolo MCP Apps no anfitrião (B12); capacidade `connections` das aplicações; `model` e `connections` juntos só no avançado (B13) | `webview/pages/app/canvas/`, `src-tauri/src/chat/toolkit/` | 09 §11.2, §14 R6 | R1.7, R5.10 | L | Testes das permissões da ponte; painel com dados vivos; revisão de segurança | `[x]` |
| R6.11 `audit-log` | Registo auditável de cada ação da IA: ferramentas e argumentos, rota e modelo, o que saiu para a cloud (fornecedor e o quê), aprovações (quem, quando, "permitir sempre" com lista e revogação), execuções dos agentes; cadeia de hashes, sempre cifrado, sem segredos nem conteúdo confidencial (só id e hash), vista na interface e exportação | `src-tauri/src/chat/storage/audit/`, `cortex-kernel/src/approval.rs`, `webview/pages/app/settings/` | Auditoria 2026-12-17 §7; 07 §6.8; 09 §6 | R5.9 | L | Testes da cadeia e da privacidade; ver e exportar na app | `[x]` |
| R6.11b `audit-coverage` | Poder explicar o que saiu e porquê. | Auditoria | Revisão de 19/12 §5, 13 | R6.11, R5.10b | M | Pedidos de voz, imagem, vídeo e vetores identificam destino e decisão sem conteúdo. Janela e CLI preservam a cadeia. Sem chave, mostrar indisponibilidade e bloquear o que exige recibo. | `[~]` |
| R6.12 `machine-domain-allowlist` | Rede das máquinas por lista de domínios aprovados, vazia no início (C8), no lugar do interruptor ligado/desligado da R6.3; proxy local, sem saída direta | `toolkit/machines/`, `cortex-machines` | C8; 07 §10, F3 | R6.3 | L | Teste: domínio fora da lista falha; revisão de segurança | `[x]` |
| R6.13 `machine-disk-snapshots` | Pontos de restauro do disco de uma máquina (Podman sem root), criar e voltar (C10) | `toolkit/machines/` | C10; 07 §10 | R6.3 | M | Criar, estragar e voltar na app | `[x]` |
| R6.14 `external-agent-governance` | Cada ferramenta de um agente externo (ACP) passa pelo registo auditável de R6.11; o Cortex oferece ficheiros e terminal ao agente, para que as ações passem pelas suas aprovações | `acp.rs`, `chat/base/approval.rs` | pedido do dono 17/12 | R6.11, R3.13 | L | Teste: uma escrita do agente externo aparece no registo e pede aprovação | `[ ]` |
| R6.15 `external-agent-container` | O próprio agente externo corre no contentor da tarefa (R6.9) | `agent_process.rs`, `cortex-machines` | pedido do dono 17/12 | R6.9, R6.14 | L | Teste: o agente externo não escreve fora do worktree | `[ ]` |
| R6.16 `assistant-connect` | Extensão opcional, ausente por defeito, só em opções avançadas: ligar um assistente externo já usado pela pessoa (Hermes, goose; OpenClaw com cuidado) por ACP | `acp.rs`, página de agentes | pedido do dono 17/12 | R6.14 | M | Ligar um assistente ACP real; o modo simples não muda | `[ ]` |
| R6.17 `assistant-migrate` | Extensão opcional: importar uma vez as skills (`SKILL.md`), a memória (`MEMORY.md`, como propostas a aceitar) e as instruções (`SOUL.md`, `AGENTS.md`) de outro assistente; nunca `.env` nem chaves | `knowledge`, `memory`, skills (R8.25) | pedido do dono 17/12 | R8.25 | M | Importar uma pasta de exemplo; nada de segredos entra | `[ ]` |
| R6.18 `agent-needs-you-list` | Uma lista única para agentes, execuções agendadas e tarefas de código: "Precisa de ti", "A trabalhar", "Feito" | `webview/pages/app/pages/`, `chat/automation/` | pedido do dono 17/12; Raycast Agents | R6.8 | M | Captura com os três grupos; uma aprovação pendente aparece em "Precisa de ti" | `[x]` |
| R6.19 `schedule-run-policy` | Agenda com "Correr agora", uma vez, de hora a hora, diária ou cron; uma execução falhada corre uma vez ao abrir; pausa e aviso quando precisa de aprovação | `chat/automation/tasks.rs` | pedido do dono 17/12; Raycast Agents | R6.8 | M | Teste: execução falhada corre uma só vez ao arrancar | `[x]` |
| R6.20 `run-outputs-bar` | Barra de cada execução: onde corre (computador ou máquina), modelo, esforço e resultados ao lado | `webview/pages/app/pages/agent*.ts` | pedido do dono 17/12; Raycast Agents | R6.8, R6.22 | S | Testar os dados em falta, a ordem e a separação dos resultados por execução. | `[x]` #171 e #188. Origem registada e lista expansível verificadas. A prova por versão cabe a R6.20a–b. |
| R6.20a `run-output-origin` | Distinguir execuções e versões. Fechar o formato permanente. | Armazém e esquema | Revisão de 19/12 §5, 18 | R13.4a, R8.9b, R6.8, V1.2 | M | Duas execuções do mesmo agente guardam local, modelo, esforço e versões exatas. Mudar o agente e expirar o registo temporário não altera o passado. Origem ausente fica explícita. | `[x]` #292, fundido como `448cca17`; CI do `master` `50958633538` verde. Em Linux, `routine-versions` recuperou as duas versões após reinício e recusou as duas ligações trocadas. Abertura por teclado em R6.20b. |
| R6.20b `open-run-output` | Chegar ao quinto resultado sem vasculhar a Biblioteca. | Hoje e Biblioteca | Revisão de 19/12 §5, 19 | R6.20a, R6.22 | S | «Mais» lista só a execução escolhida. O relatório usa o subtipo. Só com teclado, abrir a versão certa entre dois títulos iguais, voltar ao mesmo foco e repetir após reinício. | `[~]` pronto para revisão, por fundir. Em Linux, a jornada `open-run-output` chegou por teclado ao quinto resultado, entre dois ficheiros com o mesmo nome, antes e depois de reiniciar. Os ensaios em macOS e Windows ficam adiados pela decisão do dono de 22/12. |
| R6.21 `needs-you-messenger` | Aprovar ou recusar um pedido do agente pelo mensageiro (Telegram), com o mesmo registo | `integrations/`, `chat/base/approval.rs` | pedido do dono 17/12; Raycast Agents | R6.11 | M | Aprovação na aplicação com API Telegram simulada. Anexar prova com o serviço real quando disponível. | `[x]` #138. |
| R6.22 `today-home` | Ecrã "Hoje" no novo chat: "Precisa de ti" (modelo de R6.18), execuções e lembretes de hoje e eventos do calendário (só cópias locais), projetos ativos com "Continuar", resultados recentes; estados vazios que ensinam; secções opcionais em Aparência (avançado) | `webview/pages/app/pages/today*.ts`, `chat/home-view.ts`, `grounding/calendar/copies.rs` | pedido do dono / auditoria UX 17/12 (U3-02) | R6.18 | M | Testes do modelo e das cópias; capturas vazio e com dados, claro e escuro, pt e outra língua | `[x]` |
| R6.23 `ux-unattended-trust` | Confiar numa execução sem estar a ver: a agenda que pausa para aprovação pede em vez de recusar (código, comandos de fundo, ferramentas "perguntar primeiro"); uma execução falhada diz que falhou e porquê; o "Avançado" do assistente leva a agenda, as ligações e o modelo, e o agente só recebe as ferramentas das suas ligações; o compositor mostra e usa o modelo do agente; "Custo desconhecido" em vez de $0; textos do Telegram coerentes e chamadas à espera no presente | `chat/automation/`, `webview/pages/app/pages/agent*.ts`, `webview/pages/app/chat/` | auditoria UX 17/12 (U2-01–U2-05, U2-08, U2-09, U2-17) | R6.19, R6.21 | M | Testes da pausa e da falha; capturas do assistente e do compositor F11: testar a interrupção antes da primeira edição em R13.4a. | `[x]` fundido (#147); a falha vista pela auditoria de 18/12 (uma execução que pára antes do turno ficava "A trabalhar" para sempre) corrigida em `run-end-and-canon`: cada saída regista o fim, o arranque fecha as execuções que ficaram "running", o Hoje mostra a falha, e os erros dizem numa frase o que aconteceu e o que fazer (C6, C7) |
| R6.24 `live-runs-registry` | Registo de execuções em `chat/live-runs/<id>/` (formato `liveRuns` v1): `run.json` atómico com batimento e `events.jsonl` selado linha a linha, escritos pelo `-p`, pelo chat do terminal e pelo código sem janela; `--no-record`; a app a abrir deixa de apagar a conversa de um `-p` vivo. Desenho: [`execucoes-partilhadas.md`](execucoes-partilhadas.md) | novo `chat/automation/live_runs/`, `chat/cli/`, `turn/headless_host.rs`, `cortex-store::at_rest`, `data-formats.md` | pedido do dono 18/12 | — | M | Testes com dois processos na mesma pasta; PID reutilizado dá "Interrompida"; pasta trancada não regista e o `-p` corre Testar `-p --code --keep`, `--no-record` e pasta bloqueada. A avaliação descartável continua separada. | `[~]` #184. Falta comprovar o percurso completo com `-p --code --keep`. |
| R6.25 `live-runs-view` | A app lê o registo e mostra as execuções de fora ao vivo: Atividade com ícone de origem, distintivo dos Agentes, tira "A correr agora" no Hoje, execução aberta só de leitura; definição avançada "Mostrar execuções de fora da app" (ligada) | `chat/automation/live_runs/`, `webview/pages/app/pages/activity*.ts`, `today*.ts`, `chat/live-turn.ts` | pedido do dono 18/12 | R6.24, R6.18 | S | Comparar a CPU em repouso com zero e cinco execuções. Confirmar a origem e a atualização sem recarregar. | `[~]` #184. Falta medir a CPU em repouso. |
| R6.26 `parallel-work-clarity` | Várias tarefas ao mesmo tempo, claras: um só vocabulário (Na fila, A trabalhar, Precisa de ti, Para rever, Concluída, Interrompida) com dicas em todos os emblemas; a tarefa fica "Precisa de ti" enquanto houver um cartão aberto, qualquer que seja a verificação que pediu, e o cartão não é recusado por mudar de vista; aviso quando uma tarefa em segundo plano fica à espera; cada chat guarda o seu modelo e o seu modo; Atividade com "Para rever" à parte; nomes de ramos com acentos transliterados; o pensamento em bruto fechado; aviso quando duas tarefas mudam o mesmo ficheiro | `chat/toolkit/code/task_runs.rs`, `tools/approvals.rs`, `support/names.rs`, `chat/toolkit/code/overlaps.rs`, `webview/pages/app/core/work-state.ts`, `webview/pages/app/pages/activity*.ts`, `repo-board*.ts` | demonstração paralela do dono 18/12 (4 tarefas e uma rotina) | R6.18, R3.19 | M | Testes do estado, das contas de cartões e dos nomes; jornada e2e `parallel` em CI; demonstração repetida com capturas e vídeo F11: testar a interrupção antes da primeira edição em R13.4a. | `[x]` |
| R6.27 `agent-computer-ux` | O computador do agente fácil e de confiança: orçamento que vale também para modelos da gateway (preço do fabricante pelo id base, preço próprio nas opções avançadas, estimativa alta quando não há preço, dita na página), o turno pára no limite do mês; o assistente oferece "Este agente tem o seu próprio computador" com o Podman pronto (ou "Ligar o Podman") e a página do agente cria a máquina; o ecrã ao vivo ao lado dos passos no chat; um cartão para vários sites; uma rotina sem ninguém salta o site, põe-no no relatório e pergunta uma vez no fim ("Numa rotina, esperar por mim" nas opções avançadas); o agente da máquina fala na língua da interface; nome sugerido limpo | `chat/models/pricing.rs`, `chat/turn/engine/`, `chat/turn/tools/on_machine.rs`, `chat/automation/`, `webview/pages/app/pages/agent*.ts`, `webview/pages/app/chat/machine-screen*.ts` | demo do computador do agente 18/12 (pedido do dono: mais perto do Grok Bot, mas privado) | R6.4, R6.5, R6.12, R6.19 | M | Testes do preço, do limite numa execução, do cartão agrupado, da rotina que salta, do relatório e da língua; capturas e vídeo na app real | `[x]` #182. O assistente indica onde correm as ferramentas. Isolamento em R6.27b. |
| R6.27b `machine-tool-boundary` | Fechar D5. Evitar que o agente use o computador errado. | `toolkit/machines/` | Revisão de 19/12 §5, 11 | R6.4, R6.12, R6.27 | M | Web e Ficheiros usam a máquina ou ficam indisponíveis com motivo. Um ficheiro só do anfitrião e um domínio recusado são inacessíveis mesmo após reinício. | `[x]` |
| R6.28 `machine-image-ownership` | Apagar só as imagens antigas da máquina construídas por esta instalação | `toolkit/machines/image.rs` | 07 §5.1; falha de 18/12 | R6.2 | S | Teste: a imagem de outra instalação fica | `[x]` |
| R6.29 `compute-baseline` | Medir localmente o custo de criar um jogo e um filme, em separado e em paralelo: tempo, CPU, memória, GPU e processos responsáveis | `e2e/` | estudo de computação remota, 19/12 | R3.3, R6.26 | S | É possível comparar jogo e filme isolados e simultâneos e identificar os processos responsáveis. | `[ ]` |
| R6.30 `drop-to-draft` | Largar um ficheiro no agente abre um rascunho com o destinatário identificado; «Usar com…» faz o mesmo por teclado, sem iniciar a rotina. | `webview/pages/app/pages/agents.ts`, `project-files.ts`, `webview/pages/app/chat/composer/` | análise do Orca, 19/12 | R2.24, R6.7, R1.4 | M | Dois agentes com nomes parecidos recebem apenas o rascunho escolhido; remover não copia, envia ou concede uma pasta; teclado equivalente. | `[x]` |
| R6.31 `home-activity-days` | Calendário de atividade no Hoje e no resumo do projeto. Abrir os chats, as tarefas, as integrações de código e as execuções de um dia. | `today-model.ts`, `today.ts`, `chat/storage/` | pedido do dono, 19/12; Raycast Agents | R6.22, R4.11 | M | Escolher terça-feira, abrir o resultado e voltar ao mesmo dia sem rede nem contagens repetidas. | `[~]` Implementado no Hoje e na página do projeto. Verificado em Linux. Faltam macOS, Windows e a integração no resumo de R4.11. |
| R6.31 `home-activity-days` | Calendário de atividade no Hoje e no resumo do projeto. Abrir os chats, as tarefas, as integrações de código e as execuções de um dia. | `today-model.ts`, `today.ts`, `chat/storage/` | pedido do dono, 19/12; Raycast Agents | R6.22, R4.11 | M | Escolher terça-feira, abrir o resultado e voltar ao mesmo dia sem rede nem contagens repetidas. | `[~]` #222. Verificado em Linux. Confirmar o resumo de #228 e testar em macOS e Windows. |
| R6.32 `visual-lists` | Calendário com resultados por baixo, projetos em lista ou cartões, ícones redondos dos agentes e vistas da Atividade. | `pages/`, `ui/` | pedido do dono, 20/12 | R6.18, R6.31 | P | Mudar de vista e voltar à escolha guardada. Escolher um dia sem deslocar as datas. | `[~]` Verificado com dados de exemplo no WebKitGTK em Linux. Faltam macOS, Windows e a integração. |



**R6 (20/12):** R6.14–R6.17 são opcionais. R6.20 inclui a barra e os dados registados (#171 e #188). Faltam a prova por versão e a abertura em R6.20a–b, o ensaio com `--keep` em R6.24 e a medição de CPU em R6.25.

**Referências de 19/12:** anexos R2.24–R2.27, ditado R7.11, rascunho R6.30, recibos R13.29, prova R13.30, pré-visualização R3.23 e reposição X11. R6.28 protege imagens de outras instalações (`chat/toolkit/machines/image.rs:404`). A medição remota é R6.29.

**Fora de R6, sem fase no cânone (a decidir com o dono):** do F2 do relatório 07 ficam fora o Docker completo, a pausa por inatividade, o replay e o orçamento em horas; do F3, o intermediário de credenciais. A lista de domínios (C8, com o proxy de F3) e os pontos de restauro do disco (C10) já estão feitos em R6.12 e R6.13: a máquina nasce sem rede e só chega, pelo proxy da app, aos domínios que a pessoa aprova. A "gravação da máquina" (09 R6) depende do replay e fica de fora.

---

## R7 — Voz

**Objetivo:** voz em cinco camadas, com fala e escuta em contínuo e interrupção por voz; menos de 800 ms até à primeira palavra.

**Feito quando:**
- A página de diagnóstico mostra p50 e p95 por etapa, e o p50 do fim da fala ao primeiro áudio fica abaixo de 800 ms no PC do dono.
- Começas a falar e o Cortex cala-se.
- Uma pergunta que precisa de ferramenta tem resposta falada imediata e o resultado chega depois.
- Sem microfone, a app diz "Não encontrámos um microfone" e não finge ouvir.
- Ao entrar no modo de voz, o perfil Rápido passa para o processador (C5).

| ID · nome | Entrega | Módulos principais | Origem | Dep. | Tam. | Verificação | Est. |
|---|---|---|---|---|---|---|---|
| R7.0 `tts-default-replace` | Trocar a voz por defeito `tts-1` (acaba a 6/1/2027) pelo sucessor atual do fornecedor, com voz pt-PT; urgente, antes do resto da R7 (A2) | `src-tauri/src/chat/multimedia/audio.rs`, definições de voz | A2; 06 | — | S | "Ler em voz alta" funciona com o novo modelo; teste do nome do modelo | `[x]` |
| R7.1 `voice-sentence-streaming` | Falar frase a frase; estado "a agir"; pausa de 1300 para ~700 ms; verificar o microfone | `webview/pages/app/voice/reply.ts`, `voice.ts`, `dictation.ts` | 06 §9.1 f0; 03 §5 n.º 20 | — | M | Teste do `speakable()` incremental; primeiro áudio mais cedo | `[x]` |
| R7.2 `voice-latency-metrics` | Tempos por turno e página de diagnóstico com p50 e p95 | `webview/pages/app/voice/latency.ts`, `webview/pages/app/settings/voice-diagnostics.ts` | 06 §9.3 | R7.1 | S | A página mostra valores reais | `[x]` |
| R7.3 `voice-session-backend` | Sessão de voz em Rust: AudioWorklet → PCM → Rust; Silero VAD e Smart Turn (`ort`); comandos `voice_session_*`; `voice.ts` passa a cliente | novo `src-tauri/src/voice/` (`mod.rs`, `session.rs`, `vad.rs`, `turn.rs`), `voice_commands.rs`, `webview/pages/app/voice/dictation.ts`, `voice.ts` | 06 §9.1 f1, §9.2 | R7.2 | L | Testes do VAD e do turno com áudio gravado; conversa por voz como antes | `[ ]` |
| R7.4 `streaming-stt` | Fala para texto em contínuo: Nemotron 3.5 local e um motor na cloud | `multimedia/audio.rs` (`transcribe_stream`), `models/local_models.rs` | 06 §9.1 f1, §4.3 | R7.3 | M | Legenda parcial enquanto falas; teste com frases pt-PT | `[ ]` |
| R7.5 `streaming-tts` | Texto para fala em contínuo: Kokoro pt-PT local e cloud; reprodução com corte imediato | `multimedia/audio.rs` (`speak_stream`), `webview/pages/app/voice/audio.ts` | 06 §9.1 f1, §5.2 | R7.3 | M | Teste da fila de reprodução; voz pt-PT local | `[ ]` |
| R7.6 `voice-fast-layer` | Conversa rápida (Qwen3.5-2B sempre quente) e decisão pelo Decisor; confirmações curtas; a placa muda de dono | novo `src-tauri/src/voice/fast.rs`, `router.rs` | 06 §9.1 f2, §8 | R7.4, R7.5, R5.2, R5.5, R5.7 | M | Testes dos limiares; medir menos de 800 ms | `[ ]` |
| R7.7 `voice-async-reasoning` | Raciocínio e ação em fundo pelo motor de turno; "resumo falável"; cartões de ação | `src-tauri/src/chat/turn/engine/runner.rs`, `subagents.rs`, `deferred.rs`, `voice.ts` | 06 §9.1 f3, §8.3 | R7.6 | M | Pergunta com ferramenta: resposta imediata e resultado depois | `[ ]` |
| R7.8 `voice-barge-in` | Interrupção por voz com cancelamento de eco (PipeWire), limiar adaptativo, cancelamento coordenado, Esc duas vezes | `src-tauri/src/voice/session.rs`, `voice.ts` | 06 §9.1 f3, §9.4 | R7.7 | M | Com altifalantes, a voz do Cortex não se interrompe a si própria; dono testa com microfone | `[ ]` |
| R7.9 `voice-settings-presets` | Predefinições Local, Híbrido, Nuvem e Mínimo; voz pt-PT; sensibilidade da interrupção | `webview/pages/app/settings/audio.ts` | 06 §8.5–8.6, §9.2; B8 | R7.6 | S | Trocar de predefinição muda os motores | `[ ]` |
| R7.10 `audio-artifact` | Tipo Áudio: resumo falado de um artefacto, com guião editável e Kokoro pt-PT | módulo `artifacts`, `webview/pages/app/canvas/` | 09 §14 R7 | R7.5, R2.11 | M | Gerar e reouvir; o guião edita-se | `[ ]` |
| R7.11 `dictation-retry` | «Não me obrigues a ditar outra vez.» Teste curto, inserir no cursor e repetir após uma falha. Áudio só em memória até descartar, mudar de conversa ou expirar. Opção de manter premido. Não depende da conversa contínua de R7.4. | `webview/pages/app/chat/composer/dictation.ts`, `webview/pages/app/voice/live.ts`, `chat/multimedia/audio.rs` | análise do Orca, 19/12 | R2.1, R5.15 | M | Falhar e repetir insere uma vez, conserva o rascunho, não envia por defeito, apaga a gravação ao cancelar; ensaio pt-PT com nomes e montantes. | `[ ]` |
| R7.12 `speech-model-choice` | Escolher o modelo local para o ditado e a conversa por voz ou deixar a escolha à memória disponível. Decidir como disponibilizar Whisper Q5, Parakeet e Qwen3-ASR nos pacotes normais, incluindo os que desativem `local-models` (já ativa por predefinição no Cargo). | `chat/models/local_models/`, `chat/multimedia/audio.rs`, `webview/pages/app/settings/speech.ts` | pedido do dono, 19–20/12 | R7.4, R5.4 | M | Numa instalação normal, confirmar os três modelos e comparar a mesma frase em português europeu sem guardar o áudio. Cada modelo e dispositivo mostra texto, tempo e fator de tempo real. A escolha mantém-se após reiniciar. | `[~]` #214. Falta verificar a aceleração e a escolha alternativa do dispositivo. |
| R7.13 `local-speech-service` | Serviço local de transcrição para o ditado, o modo de voz e outras aplicações. Ajustar `audio_ctx` à duração do excerto nas pré-visualizações rápidas e usar a janela completa no fim para evitar duplicações. | `crates/cortex-speech`, `webview/pages/app/voice/` | medições de 19–20/12 | R7.4 | L | Primeiras palavras em cerca de um segundo e atualizações a cada 300–500 ms. Na gravação de 14,8 s, confirmar as duas janelas e exatamente cinco repetições na transcrição final. | `[~]` #225. Confirmar a distribuição do executável e a latência em CPU. |
| R7.16 `speech-vulkan-devices` | Verificar primeiro a GPU no anfitrião: o erro NVIDIA Xid 79 anterior ao arranque da aplicação não se resolve com mais privilégios no contentor. | Vulkan e serviço de voz | [decisão de 21/12](reports/DECISOES.md#ditado-partilhado-21122026) | R7.12, R7.13 | S | Com a GPU operacional no anfitrião, comparar os dispositivos Vulkan dentro e fora da toolbox. Confirmar no registo o dispositivo usado em cada ensaio e comparar a mesma gravação na CPU e em cada GPU, a frio e a quente, antes de escolher. | `[ ]` |
| R7.14 `dictation-feedback` | Ditado no Chat: texto no cursor, forma de onda, aviso de silêncio, escolha da entrada e Whisper local à primeira utilização | `chat/composer/dictation.ts`, `voice/dictation.ts`, `multimedia/audio.rs`, `models/local_models/` | relato de 19/12; 06 §9.1 | R8.7 | M | Mantém as repetições; Parar guarda o texto, Enter envia e Esc cancela só o ditado. Se o fornecedor falhar, tenta o modelo local | `[x]` |
| R7.15 `dictation-v3` | Ditado local com modelo em memória, pré-carregamento e texto provisório por frase | `models/local_models/`, `chat/composer/`, `voice/` | pedido de 20/12 | R7.14 | M | Compilações de desenvolvimento e distribuição com `local-models` e Vulkan no Linux. Parar só transcreve a frase em aberto; Enviar aguarda a transcrição | `[~]` #241. Faltam medições com áudio de referência e pesos locais. |
| R7.17 `hex-client` | Escolher o Hex local para o ditado nas opções avançadas, mantendo o Whisper por defeito | `multimedia/audio/`, `settings/audio.ts` | pedido do dono de 21/12 | R7.11 | S | Confirmar com áudio sintético que só o adaptador local recebe o WAV e que os redirecionamentos falham. | `[~]` Aguarda revisão. |



---

## R8 — Emagrecer (contínuo)

**Exceção de 20/12:** a pedido do responsável, antecipamos a R8.18. A primeira fase das Notas começa agora (R8.30–R8.36, V-N1–V-N7). Segue-se o quadro nativo em JSON Canvas na segunda fase; o Excalidraw mantém-se na R8.20 (C14).

**Ordem (auditoria de 2026-12-17):** primeiro os cortes e as funcionalidades opcionais (R8a: R8.2, R8.5, R8.6, R8.9, R8.10, R8.28); as ligações e os tipos novos (R8b: R8.14–R8.24, R8.26) só depois de R9, para não tirarem tempo a R7 e R9–R12. **Versão pessoal 1 (18/12):** de R8a só a R8.9 entra antes da v1, porque muda dados em disco; as outras não mudam o que a pessoa vê e ficam para depois.

**Objetivo:** apagar cerca de 6 500 linhas, pôr cerca de 13 000 em funcionalidades opcionais, acrescentar ligações de base e os pacotes opcionais de artefactos. Os pacotes não têm ordem entre blocos: encaixam nos intervalos das outras fases, depois de R2.

**Feito quando:**
- O código listado em 02 §4.3 como "a apagar" já não existe, e `check-layers.py` e os testes passam.
- O build simples compila sem `self-improvement`, `chat-platforms`, `local-models` e `media-extra`.
- Não há ficheiros a mencionar "lumo" fora da documentação histórica.
- Cada ligação nova liga-se a partir de Ligações e pede aprovação para escrever.
- Um desenhador opcional só é carregado quando abres um artefacto desse tipo.

| ID · nome | Entrega | Módulos principais | Origem | Dep. | Tam. | Verificação | Est. |
|---|---|---|---|---|---|---|---|
| R8.1 `remove-visual-extras` | Apagar orbe e fundo WebGL, emoji Fluent, `PlaceholderPage` e os interruptores redundantes | `webview/pages/app/theme/orbgl.ts`, `backdropgl.ts`, `src-tauri/src/chat/ui/`, `pages/connectors.ts` | 02 §4.3, §5.3; A3 | — | S | Testes verdes; capturas sem regressão | `[x]` |
| R8.1b `restore-visual-shaders` | Repor o orbe de vidro na conversa por voz e o fundo animado opcional em Aparência | `webview/pages/app/theme/`, `voice/voice.ts` | A3 revista a 19/12 | R8.1 | S | Orbe simples sem WebGL ou com movimento reduzido; fundo desligado por defeito, até 30 fps e em pausa sem foco | `[x]` |
| R8.2 `remove-markets-arena` | Apagar mercado de agentes, catálogo de competências, importação de plugins, arena, widget web e Hex | `webview/pages/app/pages/agent-market.ts`, `src-tauri/src/chat/models/arena.rs`, `multimedia/hex.rs`, `integrations/api_server/` | 02 §4.3; A3 | R3.10 decidido | M | Testes verdes; nenhuma entrada órfã | `[x]` |
| R8.3 `merge-functions-into-hooks` | Functions juntam-se a Hooks; ferramentas próprias juntam-se a script tools ou MCP | `src-tauri/src/chat/toolkit/custom_tools.rs`, `turn/` | 02 §4.3 | — | S | Um hook faz o que uma Function fazia (teste) | `[x]` |
| R8.4 `lumo-leftovers` | `proton_mail` passa a `email`; sai o alias `proton-lumo://` e as restantes menções | `src-tauri/src/chat/integrations/links.rs`, `src-tauri/src/tools/connectors/` | 02 §5.1 n.º 4, §5.3; 00 §11 n.º 10 | — | S | `grep -ri lumo` só encontra documentação | `[x]` |
| R8.5 `feature-self-improvement` | Auto-melhoria atrás da feature `self-improvement`, desligada | `src-tauri/src/chat/automation/`, `src-tauri/Cargo.toml` | 02 §5.4 f7; A4 | — | M | CI compila com e sem a feature | `[x]` |
| R8.6 `feature-chat-platforms` | Slack, Discord e Telegram atrás de `chat-platforms` | `src-tauri/src/chat/integrations/` | 02 §5.4 f7; A4 | R2.8 | M | CI com e sem; Ligações esconde-as sem a feature | `[ ]` |
| R8.7 `feature-local-models` | Motor embutido (candle) atrás de `local-models`; fica só para o Whisper | `src-tauri/src/chat/models/local_models/` | 02 §5.4 f7; cânone §3 | R5.4 | M | CI com e sem; ditado local funciona | `[x]` |
| R8.8 `feature-media-extra` | Geração de vídeo e animações atrás de `media-extra` | `src-tauri/src/chat/multimedia/videogen.rs`, `animation.rs` | 02 §4.3, §5.4 f7 | — | S | CI com e sem | `[x]` |
| R8.9 `single-version-mechanism` | Versões do conteúdo no armazém. O contador paralelo fica para R8.9b. | `src-tauri/crates/cortex-store/`, `src-tauri/src/chat/automation/` | 09 §14 R8 | R2.11 | M | Testes de versões; restaurar uma versão antiga | `[x]` |
| R8.9b `registry-reads-manifest` | O registo `cortex-traces` deixa de contar versões e guardar hashes das ferramentas e competências: lê-os do manifesto do armazém (sobra de R8.9) | `src-tauri/crates/cortex-traces/src/registry.rs`, `src-tauri/src/chat/toolkit/script_tools/` | 09 §6.7 | R8.9 | S | Editar, promover, restaurar e reabrir uma ferramenta e uma competência. Registo e armazém mostram os mesmos identificadores e hashes, mesmo após reconstruir o índice. | `[x]` |
| R8.10 `unify-tool-mechanisms` | Juntar os 4 mecanismos de ferramentas numa só base (Ligações); quais ficam: a decidir na proposta | `src-tauri/src/chat/toolkit/`, `src-tauri/src/tools/` | 10 §6.2 R8; 02 §4.4 | R8.3 | L | Testes do registo; **necessário antes de `R9.7`** | `[ ]` |
| R8.11 `email-presets` | Botões Gmail, Outlook, iCloud e Outro, com servidores preenchidos | `webview/pages/app/pages/email-setup.ts` | 03 §5 n.º 16 | R2.8 | S | Escolher um botão preenche os campos | `[x]` |
| R8.12 `catalog-homeassistant-gitea` | Entradas de catálogo para Home Assistant, Gitea e Forgejo; confirmar os endereços antes | `webview/shared/connector-catalog.json` | 07 §9 | R2.8 | S | Catálogo de Home Assistant, Gitea e Forgejo. Teste com cofre simulado. Falta a ligação a servidores reais. | `[x]` |
| R8.13 `rss-feeds-tool` | Ferramenta `feeds_read` e subscrições OPML | `src-tauri/src/chat/automation/tasks/feeds.rs` | 07 §9 | — | S | Teste do parser; ler um feed no chat | `[x]` |
| R8.14 `caldav-carddav-write` | CalDAV e CardDAV com leitura e escrita; escrever pede aprovação | `src-tauri/src/chat/grounding/calendar.rs`, `src-tauri/src/tools/connectors/` | 07 §9 | R2.8 | L | Testes contra Radicale; criar um evento com aprovação | `[ ]` |
| R8.15 `ssh-connection` | Ligação SSH com anfitriões permitidos e comandos com aprovação; a chave nunca é lida pelo Cortex | `src-tauri/src/tools/connectors/` | 07 §9 | R1.4 | L | Teste da lista de anfitriões; revisão de segurança | `[ ]` |
| R8.16 `database-connection` | SQLite e Postgres, só leitura por defeito; escrita com aprovação | `src-tauri/src/tools/connectors/` | 07 §9 | R2.8 | L | Teste: `DELETE` recusado no modo seguro; revisão de segurança | `[ ]` |
| R8.17 `nextcloud-connection` | Ficheiros WebDAV, com calendário e contactos reaproveitados | `src-tauri/src/tools/connectors/` | 07 §9 | R8.14 | L | Listar e ler ficheiros de um Nextcloud de teste | `[ ]` |
| R8.18 `notes-vault-connection` | Notas: pasta Markdown partilhada com o Obsidian (R8.30–R8.36) | `src-tauri/crates/cortex-vault/` | 07 §9 | — | M | Teste das ligações de entrada; pesquisar numa pasta de notas | `[~]` #231, #238 e #243. Faltam R8.35–36 e a prova no Obsidian. |
| R8.19 `matrix-connection` | Matrix como canal e como ferramenta; se passar de L, partir na proposta | `src-tauri/src/chat/integrations/` | 07 §9 | R8.6 | L | Falar com um agente a partir de uma sala de teste | `[ ]` |
| R8.20 `whiteboard-artifact` | Quadro branco (Excalidraw, C14), pacote opcional | `webview/pages/app/canvas/` | 09 §7, §14 R8; B4 | R2.13 | L | Só carrega ao abrir; o modelo edita por id | `[ ]` |
| R8.21 `cad-3d-artifact` | 3D e CAD (OpenSCAD em WebAssembly, C12): parâmetros, verificação da malha, "Abrir no fatiador" | `webview/pages/app/canvas/` | 09 §8, §14 R8; B4 | R2.13, licença E3 | L | Gerar uma peça, mudar um parâmetro, exportar STL | `[ ]` |
| R8.22 `data-charts-artifact` | Dados e gráficos | `webview/pages/app/canvas/` | 09 §14 R8; 10 §6.2 R8 | R2.13 | L | Gráfico a partir de um CSV; a especificação é a fonte | `[ ]` |
| R8.23 `page-artifact` | Tipo Página | `webview/pages/app/canvas/` | 09 §14 R8 | R2.13 | M | Criar e exportar uma página | `[ ]` |
| R8.24 `sheet-formulas` | Folha com fórmulas (IronCalc), pacote opcional (B11) | `src-tauri/src/chat/toolkit/sheets.rs`, `webview/pages/app/canvas/` | 09 §14 R8 | R2.13 | L | Fórmulas recalculam; exportar XLSX mantém-nas | `[ ]` |
| R8.25 `skills-manifest` | Competências com manifesto no envelope | `src-tauri/src/chat/automation/` | 09 §14 R8, §6.7 | R2.11 | S | Uma competência aparece no armazém com origem | `[x]` |
| R8.26 `ro-crate-export` | Exportar tudo como RO-Crate | módulo `artifacts` | 09 §14 R8, §6.2 | R2.11 | M | Teste do pacote; abrir fora do Cortex | `[ ]` |
| R8.27 `domains-reorg` | Reorganizar `chat/` em `domains/` por pilar. **Série:** um PR por pasta (`domains-reorg-<pasta>`), cada um só com movimentos | `src-tauri/src/chat/`, `scripts/check-layers.py` | 02 §5.2, §5.4 f7 | R3, R4, R6 | L | `check-layers.py` adaptado passa Série: estimar e verificar cada movimento em separado. | `[ ]` |
| R8.28 `split-knowledge-commands` | Partir `knowledge_commands.rs` por domínio | `src-tauri/src/chat/commands/` | 02 §5.1 n.º 5 | — | M | `generate-commands.py --check` passa | `[ ]` |
| R8.29 `design-system-doc` | Sistema de design documentado: tokens, componentes, tom pt-PT e glossário das 5 línguas | `docs/design-system.md`, `scripts/design-system/`, `scripts/translate_ui.py` | 04 L5 | R2.19 | M | O documento existe e o glossário é usado pelo tradutor | `[~]` |
| R8.30 `vault-core` | V-N1: ler notas, propriedades, etiquetas e ligações | `src-tauri/crates/cortex-vault/` | R8.18 | — | M | Indexar sem alterar a pasta; testar referências ambíguas | `[x]` #231. Índice e resolução de referências testados numa pasta temporária. |
| R8.31 `vault-files-safe` | V-N2: detetar alterações externas e guardar em segurança | `src-tauri/crates/cortex-vault/` | R8.18 | R8.30 | M | Preservar os restantes bytes e devolver ambas as versões em conflito | `[x]` #231. Testados os conflitos e a preservação dos restantes bytes. |
| R8.32 `vault-notes-page` | V-N3: Notas na Biblioteca, árvore, pesquisa rápida e CodeMirror 6 | `webview/pages/app/pages/` | R8.18 | R8.31 | L | Editar e reabrir no Obsidian nas cinco línguas | `[~]` #238. Falta reabrir no Obsidian nas cinco línguas. |
| R8.33 `vault-panels` | V-N4: ligações de entrada, índice, propriedades e etiquetas | `webview/pages/app/pages/` | R8.18 | R8.32 | M | Alterar uma única linha de YAML | `[x]` |
| R8.34 `vault-daily-templates` | V-N5: nota diária e modelos de nota | `webview/pages/app/pages/` | R8.18 | R8.32 | S | Respeitar a pasta e o formato da data | `[x]` |
| R8.35 `vault-assistant` | V-N6: pesquisa, citações e edições pelo assistente. Ler notas longas por páginas. Conservar o histórico de anulação durante sete dias, mesmo após reiniciar (prazo nas opções avançadas). | `src-tauri/src/chat/`, Definições | R8.18; decisão de 20/12 | R8.32 | M | Com relógio simulado, confirmar que o histórico expira aos sete dias. Ensaio manual em Privado: clicar numa citação da última página, anular a edição após reiniciar e confirmar na captura de rede que não houve tráfego externo. | `[~]` Falta o ensaio manual. |
| R8.36 `project-vault` | V-N7: associar uma pasta ou subpasta a um projeto | `src-tauri/src/chat/grounding/` | R8.18 | R8.35 | S | Pesquisar e desligar sem apagar ficheiros | `[~]` |
| R8.35a `vault-cache-detach` | Ao desassociar o cofre, apagar por predefinição os índices e vetores em cache, com opção de os conservar. | Notas e Projetos | decisão de 20/12 | R8.35, R8.36 | S | Desassociar duas vezes, com e sem a opção. Só ficam índices e vetores quando se pede; os ficheiros originais ficam intactos em ambos os casos. | `[ ]` |
| R8.37 `notebook-into-vault` | Passar o Caderno para as Notas do projeto | `src-tauri/src/chat/grounding/` | Visão §5 | R8.36 | M | Preservar versões, usar as notas no contexto e importar as alterações ao desassociar o cofre | `[x]` |
| R8.40 `module-protocol` | [Proposta de reutilização de módulos](protocolo-de-modulos.md): inventário, normas e limites | `docs/`, OpenSpec | Visão §9 | R8.25 | S | Rever o ensaio de dois projetos e validar o contrato | `[~]` Aguarda revisão |
| R8.41 `module-manifest` | Ler `module.yaml`, competências e agentes existentes | `chat/base/`, `chat/automation/` | Protocolo §4 | R8.40 | S | Sem manifesto, preservar origem, classificação e ficheiros; sem rede | `[ ]` |
| R8.42 `module-bindings` | Catálogo local e versões fixadas por projeto | `chat/storage/` | Protocolo §4 | R8.41 | M | Dois projetos, duas versões; recusar ciclos e escolhas ambíguas | `[ ]` |
| R8.43 `module-read` | Autorizar uma leitura local entre módulos | `chat/turn/`, `cortex-tools` | Protocolo §1 | R8.42, R8.36 | M | Recusar acesso cruzado, alterado ou revogado | `[ ]` |
| R8.44 `module-events` | Relacionar o turno, as medições e o quadro | `chat/base/`, `chat/turn/` | Protocolo, apêndice | R8.43 | M | Repetir eventos sem duplicar efeitos nem expor texto | `[ ]` |
| R8.45 `module-rules` | Aplicar regras aceites ao pedido e ao resultado, quando disponível a ontologia da visão §3 | `chat/turn/` | Protocolo §4 | R8.44 | M | Impedir uma escrita sem fonte e medir falsos bloqueios | `[ ]` |
| R8.46 `module-recipe` | Ensaiar uma receita com uma Ligação configurada | `chat/automation/`, `tools/` | Protocolo §5 | R8.45 | M | Manter Privado e as aprovações ao reutilizar a receita | `[ ]` |
| R8.41 `module-protocol` | [Proposta de reutilização de módulos](protocolo-de-modulos.md): inventário, normas e limites | `docs/`, OpenSpec | Visão §9 | R8.25 | S | Rever o ensaio de dois projetos e validar o contrato | `[~]` Aguarda revisão |
| R8.47 `module-recipe` | Ensaiar uma receita com uma Ligação configurada | `chat/automation/`, `tools/` | Protocolo §5 | R8.46 | M | Manter Privado e as aprovações ao reutilizar a receita | `[ ]` |
| R8.38 `project-glossary-rules` | Glossário, notas tipadas e verificação de regras do projeto | `cortex-vault`, `chat/`, `webview/` | Visão §3 | R8.31 | M | Verificar as mesmas infrações no separador Regras e com `rules_check` | `[~]` |
| R8.39 `project-rule-hooks` | Verificar as regras antes e depois de cada ferramenta no núcleo | `chat/turn/` | Visão §3 | R8.38 | M | Impedir uma ação inválida e explicar o resultado ao agente | `[ ]` |
| R8.40 `video-analysis-skill` | Analisar vídeos e guardar uma nota com ligações aos momentos citados | `src-tauri/src/chat/multimedia/` | Visão do dono §6 | R7, R8.32 | M | Pedir autorização, preferir legendas e transcrever localmente quando faltam | `[~]` |
| R8.38a `project-rules-vault` | Substituir a autorização do seletor de pasta do glossário e das regras pela associação do cofre ao projeto de R8.36, única fonte de autorização. | Projetos, Glossário e Regras | Visão §3; decisão de 20/12 | R8.36, R8.38 | S | Associar A, trocar por B e desassociar. Glossário e regras só leem A, depois só B e por fim nenhum, sem voltar a pedir a pasta. | `[x]` |
| R8.48 `vault-claims` | Extrair afirmações das notas do cofre com a passagem de origem para as poder verificar e citar. | `cortex-vault`, Notas | Understand-Anything (KnowifyLab, MIT), 20/12; só a ideia, sem copiar código | R8.35 | M | Com duas notas contraditórias, abrir cada citação no trecho certo e rejeitar uma terceira afirmação sem fonte. | `[ ]` |



---

## R9 — Hub pessoal

**Objetivo:** registo de fontes, cópias do conteúdo por hash, validar e contestar, receitas de dados e tópicos; tudo local.

**Feito quando:**
- Cada página lida num chat aparece em Biblioteca → Fontes, com endereço, data e cópia do conteúdo.
- Uma citação abre a cópia guardada, não só o endereço.
- "Validar" e "Contestar" ficam com nome e data; uma fonte cujo conteúdo mudou pede revalidação.
- Uma receita `http-json` corre, passa o seu teste e produz um conjunto de dados, sem credenciais no ficheiro.
- O modelo usa `hub_search` antes da web e não consegue validar nem publicar (teste).

| ID · nome | Entrega | Módulos principais | Origem | Dep. | Tam. | Verificação | Est. |
|---|---|---|---|---|---|---|---|
| R9.1 `hub-prototype-checks` | Dois ensaios: o Decisor a classificar tópicos em português, e o custo de reconstruir o estado com dezenas de milhares de eventos | `docs/` | 10 §8.1 n.º 18–19 | R5.7 | S | Resultados escritos; se falharem, rever R9 com o dono | `[ ]` |
| R9.2 `hub-crate-sources` | Crate `cortex-hub` sobre o `ArtifactStore` (tipos, diário de eventos, estado em SQLite); Fonte criada em cada leitura, com original e texto por hash | novo `src-tauri/crates/cortex-hub/`, `src-tauri/src/chat/grounding/reader.rs`, novo `grounding/hub/` | 10 §6.3, §6.4, §4.3–4.4 | R2.11, R1.8, R9.1 | L | Testes do diário e do estado; ler uma página cria a Fonte | `[ ]` |
| R9.3 `library-sources-tab` | Biblioteca → Fontes: níveis de confiança, "Validar" e "Contestar" com nome e data, caducidade | `webview/pages/app/pages/libraries.ts`, novo `hub.ts`, novo `commands/hub_commands.rs` | 10 §4.5, §6.3 | R9.2, R2.10 | M | Teste dos níveis; validar e contestar na app | `[ ]` |
| R9.4 `citations-to-sources` | Citações com hash, endereço e data; bibliotecas e páginas de conhecimento passam a referir Fontes; a cache de pré-visualizações lê do armazém | `grounding/libraries.rs`, `knowledge.rs`, `preview.rs` | 10 §6.4, §6.5 | R9.2 | M | A citação abre a cópia; teste do hash comum | `[ ]` |
| R9.5 `hub-search-tools` | `hub_search` e `hub_get_source`; a pesquisa procura no Hub antes da web; instrução no prompt e marca de "texto de terceiros" | `grounding/search.rs`, `search_all.rs`, `embeddings.rs`, novo `turn/builtins/hub.rs`, `schemas.rs`, `base/tool_names.rs`, `turn/engine/prompt.rs` | 10 §4.10, §6.4, §5.5 | R9.2, R5.6 | M | Teste: o resultado traz o nível de confiança; revisão de segurança (injeção) | `[ ]` |
| R9.6 `hub-topics` | Tópicos propostos pelo Decisor e confirmados com um clique, na caixa "Para rever" | `grounding/hub/`, `hub.ts` | 10 §4.6, §6.3 | R9.3, R5.7, R4.4 | M | Proposta aparece e confirma-se; nada confirmado sem pessoa (teste) | `[ ]` |
| R9.7 `data-recipes-http` | Receita de dados `http-json` com teste; `hub_run_recipe` com âmbito limitado; nunca traz credenciais | `cortex-hub`, `grounding/hub/`, `turn/builtins/hub.rs` | 10 §4.7, §6.6 | R9.2, R1.4, R8.10 | M | Teste da receita e do âmbito; revisão de segurança | `[ ]` |
| R9.8 `data-recipes-more` | Receitas `http-csv`, `sparql` e `ckan`; `hub_propose` | `cortex-hub`, `turn/builtins/hub.rs` | 10 §6.3 | R9.7 | M | Um teste por tipo | `[ ]` |
| R9.9 `recipe-schedule` | Agenda das receitas e frescura dos dados | `src-tauri/src/chat/automation/tasks.rs` | 10 §4.7, §6.4 | R9.7 | S | Uma receita agendada atualiza o conjunto de dados | `[ ]` |
| R9.10 `example-recipes` | Receitas de exemplo (DGEG, legislação da UE, dados.gov.pt), só depois de confirmadas as condições de uso (C21, E1) | `src-tauri/assets/` (a decidir na proposta) | 10 §4.13, §8.1 n.º 6, 11–12 | R9.8, dono | S | Cada exemplo passa o seu teste | `[!]` |
| R9.11 `local-ocr-model` | Modelo de OCR local LightOnOCR-3-0.8B (Apache-2.0; GGUF com `--mmproj` no `llama-server` já fixado), descarregado quando a pessoa o pede | `chat/models/local_models/catalog.rs`, `grounding/libraries/reading.rs` | pedido do dono 17/12; relatório LightOn | R5.5 | M | Uma carta em português com tabela lida sem erros, offline; tempo por página medido | `[ ]` |
| R9.12 `scanned-pdf-ocr` | PDFs digitalizados e imagens passam a ser lidos (hoje são recusados ou saltados) | `grounding/libraries/reading.rs`, `folders.rs`, `commands/libraries_commands.rs` | relatório LightOn | R9.11 | M | Um PDF digitalizado entra numa biblioteca e é citado | `[ ]` |
| R9.13 `page-citations` | Citações com o número da página | `grounding/libraries.rs` (`Passage`) | relatório LightOn | R9.4 | M | Uma citação abre a página certa | `[ ]` |
| R9.14 `extract-fields` | Extrair campos com um esquema, com a página de onde veio cada valor | `turn/builtins/`, `grounding/` | relatório LightOn | R9.12, R9.13 | M | Extrair os campos de uma fatura de exemplo | `[ ]` |
| R9.15 `late-interaction-check` | Ensaio escrito: mLateOn contra o harrier atual, em português | `docs/` | relatório LightOn | R5.6, R9.16 | S | Relatório com números | `[ ]` |
| R9.16 `retrieval-self-test` | Teste de recuperação sem etiquetas: títulos contra as passagens da sua secção, nos documentos do próprio utilizador; dá R@10 e a margem; serve a R9.15 e qualquer troca de modelo | `src-tauri/src/chat/grounding/` (testes), `docs/` | análise JEPA de 18/12, §2 n.º 2 e 4 | R5.6 | S | Nos relatórios do projeto, separa o harrier de um modelo pior (na análise: 45,9 contra 29,7) | `[x]` #156 |
| R9.17 `vectors-8bit` | Guardar os vetores das passagens a 8 bits (um quarto do espaço); só depois da primeira versão pública, com migração | `grounding/embeddings.rs`, `space.rs` | análise JEPA, §2 n.º 8; medido na R9.16 | R9.16, primeira versão pública | S | O autoteste da R9.16 não perde mais de 0,5 pontos de R@10 Só após publicação. Ensaiar a migração de uma cópia e comparar a recuperação. | `[ ]` medido na R9.16: sem perda; espera pela primeira versão pública |



---

## R10 — Hub de equipa

**Objetivo:** pasta partilhada cifrada, publicação explícita e aviso de descoberta.

**Feito quando:**
- Dois computadores com a mesma pasta de equipa veem as mesmas fontes publicadas, e a pasta não se lê sem a chave.
- Nada sai do computador sem "Publicar no Hub", que mostra antes o que vai sair.
- No primeiro turno de um chat aparece o aviso de descoberta, com "Usar neste chat"; mostra quem publicou, nunca quem pesquisou.
- Um evento com assinatura inválida é rejeitado (teste).
- O registo de atividade mostra os eventos do Hub.

| ID · nome | Entrega | Módulos principais | Origem | Dep. | Tam. | Verificação | Est. |
|---|---|---|---|---|---|---|---|
| R10.1 `team-folder-sync` | Modo "pasta de equipa" cifrada, com diário de eventos por dispositivo e descarga a pedido; antes, testar Syncthing e Nextcloud com muitos ficheiros pequenos | `src-tauri/src/chat/storage/sync.rs`, `cortex-hub` | 10 §4.11, §6.3, §8.1 n.º 20 | R9 | L | Testes de fusão de diários e de conflitos; dois perfis na mesma pasta | `[ ]` |
| R10.2 `hub-identity-signing` | Identidade por chaves e eventos assinados | `cortex-hub`, `src-tauri/src/chat/storage/` | 10 §6.3, §6.4 | R10.1 | M | Teste: assinatura inválida rejeitada; revisão de segurança | `[ ]` |
| R10.3 `publish-to-hub` | "Publicar no Hub" com pré-visualização; política por projeto, por adesão (C15); filtro de privacidade; eventos no registo de atividade | `src-tauri/crates/cortex-kernel/src/privacy.rs`, `storage/audit.rs`, `hub_commands.rs`, `hub.ts` | 10 §4.9, §5.2, §6.3 | R10.2, R5.8 | L | Teste: sem ação da pessoa nada é publicado; revisão de segurança; parecer E2 antes de partilhar cópias | `[ ]` |
| R10.4 `discovery-notice` | Aviso de descoberta no primeiro turno e "Usar neste chat" | `grounding/hub/`, `webview/pages/app/chat/` | 10 §4.8 | R10.3 | M | Teste: o aviso nunca revela quem pesquisou | `[ ]` |
| R10.5 `library-shared-tab` | Biblioteca → Partilhado e caixa "Para rever" partilhada | `webview/pages/app/pages/libraries.ts`, `hub.ts` | 10 §6.3 | R10.3 | M | Uma proposta de um colega aparece para rever | `[ ]` |
| R10.6 `topic-page` | Página de tópico: fontes, conjuntos de dados, receitas e artefactos | `hub.ts` | 10 §4.8, §6.3 | R10.4 | M | Captura da página com conteúdo de duas pessoas | `[ ]` |
| R10.7 `hub-local-api` | Ferramentas e recursos do Hub na API local | `src-tauri/src/chat/integrations/api_server/mcp.rs`, `mod.rs` | 10 §4.12, §6.4 | R9.5 | M | Um cliente MCP externo pesquisa no Hub | `[ ]` |
| R10.8 `zotero-connection` | Ligação Zotero: ler bibliotecas de grupo (C22) | `src-tauri/src/tools/connectors/`, `webview/shared/connector-catalog.json` | 10 §6.3, §8.1 n.º 10 | R2.8, R9.2 | M | Importar uma biblioteca de grupo como Fontes | `[ ]` |



---

## R11 — Servidor do Hub `[!]`

**Bloqueada** até haver ensaio-piloto com resultado positivo (C16) e a licença do servidor decidida (C17).

**Objetivo:** o mesmo crate em modo servidor, com PostgreSQL + pgvector, permissões e REST + MCP.

**Feito quando:**
- Um servidor de teste arranca com PostgreSQL e pgvector e recebe o que uma app publica.
- Uma pessoa sem permissão não lê um registo privado de outra (teste da API).
- Validar para a organização exige duas pessoas (C19).
- Um cliente MCP externo pesquisa no servidor.
- Apagar um registo é verificável e a exportação DCAT valida.

| ID · nome | Entrega | Módulos principais | Origem | Dep. | Tam. | Verificação | Est. |
|---|---|---|---|---|---|---|---|
| R11.1 `hub-server-mode` | `cortex-hub` em modo servidor, com PostgreSQL (C18), pgvector e armazenamento de objetos | `src-tauri/crates/cortex-hub/`, `src-tauri/src/chat/cli/headless.rs` | 10 §6.3, §6.4 | R10, ensaio, C17 | L | Testes de integração com PostgreSQL em contentor | `[!]` |
| R11.2 `hub-server-auth-roles` | Início de sessão da organização, papéis e permissões por pessoa; validação por duas pessoas | `cortex-hub` | 10 §5.1, §6.3 | R11.1 | L | Testes de permissões; revisão de segurança | `[!]` |
| R11.3 `hub-rest-api` | API REST | `cortex-hub` | 10 §4.12 | R11.2 | L | Testes de contrato | `[!]` |
| R11.4 `hub-mcp-server` | Servidor MCP do Hub | `cortex-hub` | 10 §4.12 | R11.2 | M | Cliente MCP externo pesquisa e lê | `[!]` |
| R11.5 `hub-recipe-scheduler` | Agendador central de receitas | `cortex-hub` | 10 §6.3 | R11.1 | M | Uma receita corre no servidor à hora marcada | `[!]` |
| R11.6 `hub-verifiable-deletion` | Apagamento verificável | `cortex-hub` | 10 §5.2, §6.3 | R11.2 | M | Teste: depois de apagar, o conteúdo não se recupera | `[!]` |
| R11.7 `hub-dcat-export` | Exportação DCAT | `cortex-hub` | 10 §2.6, §6.3 | R11.3 | M | O ficheiro passa num validador DCAT | `[!]` |
| R11.8 `hub-server-connection` | Ligações → Hub: a app liga-se ao servidor (modo 4 do armazém) | `webview/pages/app/pages/connectors.ts`, módulo `artifacts` | 09 §6.4; 10 §0 | R11.3 | M | Publicar da app para o servidor de teste | `[!]` |
| R11.9 `hub-shared-agents` | Mercado de agentes e catálogo de competências da organização: partilhar agentes e competências entre utilizadores do servidor, com revisão e versões. Reaproveita o código removido em 14e2cb14 (R8.2) | `cortex-hub`, `webview/pages/app/pages/` | DECISOES A3b (19/12) | R11.3, R8.9b | L | Publicar um agente num servidor de teste e instalá-lo noutra conta | `[!]` |
| R11.10 `hub-plugin-import` | Importação de plugins para a organização (pacotes revistos pelo administrador); reaproveita o código removido em 14e2cb14 | `cortex-hub` | DECISOES A3b (19/12) | R11.9 | M | Importar um plugin de teste com aprovação do administrador | `[!]` |
| R11.11 `hub-website-widget` | Widget de chat para sites: um balão de conversa no site da organização, respondido por um agente do servidor; chave própria, origens permitidas, histórico limitado. Reaproveita f9f6d677 | `cortex-hub` | DECISOES A3b (19/12) | R11.3 | M | O widget responde numa página de teste com origem permitida e recusa outra | `[!]` |



---

## R12 — Estrutura

**Objetivo:** entidades e relações propostas pela IA e confirmadas por pessoas.

**Feito quando:**
- O Hub propõe entidades e só passam a confirmadas com um clique de uma pessoa.
- Dois registos da mesma entidade fundem-se, e a fusão desfaz-se.
- Cada relação mostra a evidência (a fonte e a passagem).
- A pesquisa encontra um resultado ligado por um salto.

| ID · nome | Entrega | Módulos principais | Origem | Dep. | Tam. | Verificação | Est. |
|---|---|---|---|---|---|---|---|
| R12.1 `hub-entities` | Tipo `entity` com identificadores externos, proposto → confirmado | `cortex-hub`, `grounding/hub/`, `hub.ts` | 10 §6.3, §4.3 | R9 | M | Teste: nada confirmado sem pessoa | `[ ]` |
| R12.2 `entity-merge` | Fusão de duplicados, reversível | `cortex-hub` | 10 §6.3, §4.6 | R12.1 | M | Teste de fundir e desfazer | `[ ]` |
| R12.3 `hub-relations` | Relações com evidência; um facto com fonte pode ser promovido a relação proposta | `cortex-hub`, `grounding/memory.rs` | 10 §6.3, §6.5 | R12.1 | M | A relação mostra a passagem | `[ ]` |
| R12.4 `one-hop-search` | A pesquisa expande-se por um salto | `grounding/hub/`, `grounding/search.rs` | 10 §6.3 | R12.3 | M | Teste de ordenação com e sem expansão | `[ ]` |
| R12.5 `eurovoc-topics` | Correspondência de tópicos com o EuroVoc | `cortex-hub` | 10 §6.3 | R9.6 | M | Um tópico mostra o termo EuroVoc | `[ ]` |



---

## W — Widgets nas respostas

**Objetivo:** gráficos, temporizadores, relógios e números-chave dentro de uma resposta, desenhados pela app a partir de poucos parâmetros que o modelo preenche, sem HTML do modelo nem `iframe`. Origem: estudo dos widgets de 18/12 (`answer-widgets-proposal.md`, secções 2–5) e o princípio do dono "simples para pessoas normais".

**Feito quando:**
- "mostra um gráfico das vendas: jan 10, fev 14, mar 9" desenha um gráfico de barras na resposta, nos temas claro e escuro e no vidro.
- "põe um temporizador de 5 minutos" mostra um temporizador que conta, pausa e avisa no fim.
- Um chat antigo abre igual; o leitor de ecrã, o Copiar e a exportação em Markdown leem o widget como texto.

| ID · nome | Entrega | Módulos principais | Origem | Dep. | Tam. | Verificação | Est. |
|---|---|---|---|---|---|---|---|
| W1 `answer-widgets-core` | Ferramenta `show(kind, params)` com o catálogo na descrição (cerca de 200 tokens), validada em Rust com tipos fechados; tipos gráfico (barras, linhas, circular), temporizador, relógio, contagem decrescente e números-chave; o modelo lê uma linha; guardado como `Part::Tool` mais uma lista opcional `widgets`, sem mudar o formato; desenho nativo com texto alternativo, Copiar e exportação; definição avançada "Widgets nas respostas" | `src-tauri/src/chat/toolkit/widgets.rs`, `turn/engine/steps.rs`, `cortex-store`, `webview/pages/app/chat/widgets/`, `webview/styles/app/chat/answer-widgets.css` | estudo dos widgets 18/12 §2–5 | R2.11, `motion-and-streaming` | M | Testes do esquema, da validação, de um chat antigo e do desenho de cada tipo; passo `[mock:widget]` em `everyday`; os dois pedidos com claude-haiku-5-5; +203 tokens por pedido, 0 desligado. Validar em Rust e TypeScript. Reabrir por conta, conversa e chamada, com texto acessível e sem repetir efeitos. | `[x]` #175, revisão `dad1e7d2`. |
| W2 `answer-widgets-data` | Tipos que precisam de dados: mapa (OpenStreetMap, com a rede só depois de autorizada), meteorologia (Open-Meteo), eventos (calendários ligados) e contacto; "Guardar como artefacto" Só avançar com casos de uso medidos. | `src-tauri/src/chat/toolkit/widgets.rs`, `webview/pages/app/chat/widgets/`, `integrations/` | estudo dos widgets 18/12 §3, §6 | W1, R2.8 | M | Cada tipo com teste e captura; sem rede nem ligação, o widget diz porquê numa frase | `[ ]` |

---

## Versão pessoal 1

**Objetivo:** decidir se a candidata pessoal Linux pode ser publicada. Usar os critérios 17–23 do marco 4. A infraestrutura não prova a instalação.

**Feito quando:**
- A CI do `master` passa, incluindo as jornadas de V1.1.
- AppImage e Flatpak passam V1.3L. Os certificados de outras plataformas não bloqueiam Linux.
- A instalação distribuída inclui o motor. Com pesos locais, o Privado responde sem rede.
- Uma pessoa sem conhecimentos técnicos percorre a app num perfil novo sem ficar presa.

| ID · nome | Entrega | Módulos principais | Origem | Dep. | Tam. | Verificação | Est. |
|---|---|---|---|---|---|---|---|
| V1.1 `e2e-in-ci` | As jornadas de `e2e/user-journeys/` correm no CI, num ecrã virtual, com um perfil de teste; uma jornada partida faz falhar o CI | `.github/workflows/ci.yml`, `e2e/` | auditoria independente 18/12 (R5, recomendação 9) | — | M | Partir um passo de propósito faz o CI falhar | `[x]` |
| V1.2 `data-migrations` | Versão de formato em cada ficheiro e base de dados guardados; passos de migração com teste; uma pasta de antes da v1 (beta `v0.6.0-beta.3`) vai para uma cópia ao lado e a app começa limpa, com aviso; última revisão dos campos do envelope v1 | `src-tauri/crates/cortex-store/`, `src-tauri/src/settings/`, `CONTRIBUTING.md` regra 9 | DECISOES F2; risco 3 e 4 deste plano | R8.9, R8.9b | M | Teste com uma pasta de dados da beta e outra da v1; nada se perde Rever o formato final após R8.9b. Registar a origem por versão em R6.20a. | `[x]` |
| V1.3 `release-smoke-windows-macos` | Infraestrutura de construção e arranque dos instaladores, sem publicação. | `.github/workflows/smoke.yml`, `e2e/release-smoke/`, `docs/releasing.md` | auditoria independente 18/12 (F4) | R5.12 | M | Fluxo de CI e guiões de arranque disponíveis. A execução Linux fica em V1.3L. | `[x]` |
| V1.3L `linux-package-smoke` | Provar a instalação que se vai entregar. | CI e pacotes Linux | Revisão de 19/12 §5, 22 | V1.1, V1.2, V1.3, R5.12, R8.9b, R6.20a, R6.20b, R4.5b, R13.2 | M | AppImage e Flatpak da revisão candidata, perfil limpo. Sem pesos, instrução honesta. Depois de obter o modelo, desligar rede, reiniciar e obter resposta real. Pasta beta preservada, formato futuro recusado, recuperação ensaiada. Guardar resultados por pacote. | `[ ]` |
| V1.4 `v1-walkthrough` | Percurso de uma pessoa não técnica num perfil novo (ou guião equivalente), as correções que dele saírem, `changelog.md` e as notas da versão | `docs/`, `changelog.md` | auditoria independente 18/12 (F7); princípio do dono 18/12 | V1.1, V1.2, V1.3L, R1.4, R6.22, R6.20b, R13.2 | S | Pessoa sem orientação técnica, perfil novo, pt-PT, modo simples. Repetir o percurso, incluindo rotina falhada e reinício. De Hoje até ao quinto resultado certo em menos de dez minutos, só com teclado. Registar dúvidas, corrigir, repetir, conferir notas, CI e assinatura. | `[~]` #184: [percurso anterior](v1-percurso.md) com modelos de teste. Falta repetir na candidata, incluindo o ensaio Orca. |



---

## R13 — Agentes mais capazes

**Objetivo:** que os agentes, as rotinas e o chat façam mais com modelos baratos e locais, digam a verdade sobre o que fizeram e aprendam com a pessoa, medidos em cada passo. Desenho, ordem e o que muda na visão: [`roadmap-agentes.md`](roadmap-agentes.md).

**Feito quando:**
- As 15 tarefas de código e as 15 do dia a dia correm sem janela, com Haiku 5.5 e `local/mistral-5-nano`, e cada pacote mostra o antes e o depois.
- Um agente não diz "feito" sem verificar, e uma rotina com dúvidas diz porquê.
- Uma pessoa com 500 memórias tem pedidos do mesmo tamanho que uma com 20.
- O Hoje propõe até 3 coisas por dia e nada muda sem um clique.

| ID · nome | Entrega | Módulos principais | Origem | Dep. | Tam. | Verificação | Est. |
|---|---|---|---|---|---|---|---|
| R13.1a `eval-suite-code` | Executor de código isolado e relatório por tentativa. | `src-tauri/src/chat/cli/headless.rs`, `headless_host.rs`, `chat/automation/evals.rs` | estudo dos arneses §5; dogfood 1 | R3.19 | M | Correr a avaliação descartável. Registar passos, custo, tempo e diferenças. | `[x]` #181. Casos e `--test` em R13.1b. |
| R13.1b `repo-eval-cases` | Comparar alterações reais ao agente. Completar o executor existente. | `e2e/harness-bench/` | Revisão de 19/12 §5, 9 | R13.1a, R13.7a, R3.20b | M | `--test` corre isolado, por comando definido pelo avaliador. Quinze casos históricos fixados, diff, código de saída, custo e falhas por tentativa. Duas repetições por modelo autorizado; identificar explicitamente rondas em falta. | `[~]` Executor e quinze casos provados no Linux, à espera de integração. Faltam as rondas com modelos reais. |
| R13.2 `eval-suite-everyday` | Executor da aplicação com o formato de relatório de R13.1a. Incluir anexo e rotina. | `chat/automation/evals.rs`, `e2e/` | roadmap-agentes §3.0 | R13.1b, R13.8b, R2.24, R6.20b, R4.5b | M | Quinze casos no CI verificam estado guardado, com serviço simulado. Incluir falha de rotina, custo, origem, teclado, Privado e cofre de teste. Repetir uma amostra com modelo local real. | `[ ]` |
| R13.3 `dogfood-loop` | Usar a aplicação no próprio repositório. Comparar código e jornadas antes e depois. | `docs/`, `CONTRIBUTING.md` | memória "Dogfood Cortex"; auditoria F7 | R13.1b, R13.2 | S | Duas semanas em `track.md`, um pacote S por semana feito na aplicação, resultados antes/depois e falhas graves com ID. Reservar casos inéditos e publicar custo por sucesso. | `[ ]` O ensaio externo não prova a rotina semanal. |
| R13.4a `turn-limit-continue` | Guardar causa e tentativa. Mostrar «Continuar». Somar subagentes e cache (F10/F11). | Motor, Hoje e Atividade | Revisão de 19/12 §5, 1 | R3.19, R6.23, R6.26 | M | Forçar custo, saldo mensal, tempo e passos antes da primeira edição. Após reinício, o limite aparece uma vez em «Precisa de ti», com causa e valor na conversa. Uma falha fica «Interrompida». Distinguir cancelamento e aprovação. Confirmar «Continuar» e a soma de subagentes e cache. | `[~]` #195 e `turn-limit-details`. Quatro limites verificados no Linux com modelo simulado, sem retoma automática. Faltam a integração da correção e a CI após a fusão. |
| R13.4b `continue-turn` | Dois cliques em «Continuar» criam uma só tentativa. | Motor e Chat | Revisão de 19/12 §5, 2 | R13.4a, R3.6 | M | «Continuar» mostra o novo teto. Dois cliques criam uma única tentativa no mesmo worktree, com contexto e alterações. Saldo esgotado impede nova cobrança. Um envio anterior não se repete. | `[x]` `continue-turn` verificado localmente. |
| R13.4c `shared-turn-budget` | Reservar saldo antes de chamadas em paralelo. Avisar aos 80%. | Motor | Revisão de 19/12 §5, 3 | R13.4a, R13.4b | M | Repetir F10 com preços fixos e dois filhos. A soma é visível, há aviso aos 80%, a reserva trava chamadas sem saldo e a paragem não exige resposta paga. Mostrar excessos reais. | `[x]` `shared-turn-budget`. No teste com dois filhos e teto de 1 dólar, o turno parou em 1,20 (4 chamadas). |
| R13.4d `context-budget` | Condensar a tempo. Limitar saídas, preservar o prefixo da cache e pôr ferramentas raras no fim. | Motor | F8 | R13.1b, R13.2 | M | Exceder a janela e retomar. Procurar Git. Não aumentar o pedido «Olá». | `[ ]` |
| R13.4e `harness-uplift-1` | Reduzir as leituras repetidas, agrupar alterações e verificar o trabalho antes de terminar uma tarefa de código sem acompanhamento. | `cortex-kernel`, `chat/turn/engine/`, `chat/cli/` | estudo dos arneses, 19/12 | R13.1a | M | O modelo pode condensar o turno a partir dos 75% da janela. A revisão é opcional. Faltam as últimas medições. | `[~]` #223 e #235. A quota interrompeu as últimas medições. |
| R13.4f `harness-uplift-2` | Medir R5.17 com `gpt-6-luna`. Ensaiar um perfil de Código mais leve, encurtar a exploração e o fecho e limitar o tempo de raciocínio de cada chamada. | Motor e `e2e/harness-bench/` | ensaio de 20/12 | R13.4e, R5.17 | M | Simular uma chamada que excede o limite e confirmar a interrupção. Nos mesmos casos e com o mesmo orçamento, conservar apenas alterações que aumentem o número de tarefas resolvidas ou reduzam o custo por tarefa resolvida. | `[~]` Em curso noutro ramo; faltam os resultados comparativos. |
| R13.4 `harness-everywhere` | Primeira parte feita na R13.4a: limites e «Continuar» nas tarefas de código. Falta levar o detetor de «preso» e o orçamento com «Continuar» aos chats, agentes e rotinas; condensação por tamanho absoluto e ao erro de janela excedida; esquemas curtos com sinónimos; erros com a pista seguinte; ferramentas a pedido sempre no fim da lista | `src-tauri/crates/cortex-kernel/src/agent_loop.rs`, `context.rs`, `chat/turn/engine/`, `chat/turn/deferred.rs` | estudo dos arneses T5, T7, T9, T11 | R3.19, R13.1a | M | R13.2 antes e depois; o pedido de um "Olá" não cresce (teste M4) | `[~]` |
| R13.5 `memory-retrieval` | Núcleo pequeno de memórias sempre presente; o resto recuperado por vetores e por `recall`; origem de cada memória; substituir em vez de apagar; migração de `memories.json` | `chat/grounding/memory.rs`, `embeddings.rs`, página Conhecimento | 08 §3.B | V1.2, R4.4 | M | Teste com 500 memórias: o pedido fica abaixo de um teto; a memória certa é recuperada; migração testada | `[x]` `memory-retrieval` |
| R13.6 `learn-from-corrections` | Edições, recusas com motivo, "não, prefiro…", desfazer e dispensas geram propostas na caixa "Para rever" (modelo local); nada muda sem um clique; definição para desligar | `chat/automation/learning.rs`, `grounding/`, `webview/pages/app/` | roadmap-agentes §3.4 | R13.5 | M | Três correções reais dão três propostas certas; recusar não muda nada | `[ ]` |
| R13.7a `verified-outcome` | Impedir sucesso por silêncio ou texto que imita ferramentas. | Motor | Revisão de 19/12 §5, 4 | R13.4a, R6.8 | M | Resposta vazia, pseudochamada, teste falhado e teste ausente não dão sucesso verificado. Um pedido só de leitura pode terminar sem diff. A rotina indica o que falta. | `[x]` `verified-outcome` |
| R13.7b `attempt-check` | Verificar antes de declarar vitória. Primeiro recorte de R13.30. | Revisão | Revisão de 19/12 §5, 10 | R13.7a, R13.1b | M | Na revisão aparecem critério, comando, resultado e ficheiro da tentativa. Uma correção adicional cabe no mesmo teto. Alterar o teste de referência não dá vitória. Uma resposta antiga não substitui a atual. | `[ ]` |
| R13.8a `automatic-scope` | Aplicar uma só política antes de mudar a predefinição. | Aprovações | Revisão de 19/12 §5, 14 | R3.20b, R6.27b, R5.10b, R6.11b, R5.9 | M | Vinte passos reversíveis dentro do âmbito sem cartão. Testar rede, publicação, pagamento, apagamento, intenção enganadora e isolamento ausente. Sem confirmação não há efeito externo. Revogar corta o acesso seguinte. | `[ ]` |
| R13.8b `automatic-default` | Dar o mesmo comportamento a quem começa no Chat e em Código. | Chat e Código | Revisão de 19/12 §5, 15 | R13.8a, R0.8 | S | Perfil novo usa Automático nos dois. Uma escolha guardada mantém-se. O modo simples explica o âmbito sem jargão; a rotina sem resposta não autoriza. | `[ ]` |
| R13.9 `step-routing` | No perfil Automático, cada passo vai primeiro para o local quando a classe foi medida como suficiente; sobe para Haiku ou Sonnet quando o detetor dispara, a verificação falha ou a classe é difícil; nunca com conteúdo confidencial nem no Privado (aí pergunta); a barra da execução diz porquê | `chat/turn/engine/routing.rs`, `chat/models/`, `webview/pages/app/pages/agent*.ts` | 05 §8.1; roadmap-agentes §3.6 | R13.2, R13.4c, R5.7 | M | Teste: com o Privado, nada sobe; R13.2 mostra custo menor com a mesma taxa de acerto | `[ ]` |
| R13.10 `today-proactive` | Até 3 sugestões por manhã com motivo (tarefa atrasada, reunião a preparar, decisão parada), feitas em segundo plano pelo modelo local com orçamento fixo; Aceitar ou Dispensar; definições "Sugestões no Hoje" e "Usar a cloud para as sugestões" | `webview/pages/app/pages/today*.ts`, `chat/automation/` | decisão de 17/12 (agente pessoal); roadmap-agentes §3.5 | R6.22, R13.6, R13.9 | M | Nada é enviado nem marcado sem aceitar; captura do Hoje com sugestões; o custo de CPU em segundo plano medido | `[ ]` |
| R13.11 `agent-browser-local` | Chromium sem janela gerido pela app, perfil próprio vazio, por CDP; lista de domínios por proxy da R6.12; ecrã ao vivo e "Assumir controlo"; ensaio curto contra o Cua antes de construir | `src-tauri/src/tools/connectors/browser/`, `toolkit/machines/proxy.rs` | 07 §4, §6; roadmap-agentes §3.9 | R6.12, R13.4c | L | Só se houver procura: em Linux sem Podman, confirmar o isolamento de ficheiros, perfil e rede. | `[ ]` |
| R13.12 `parallel-code-variants` | As "N variantes" da R3.10: N tarefas de código sobre o mesmo pedido, cada uma no seu worktree, comparadas na revisão; os subagentes do chat ficam só de leitura | `chat/toolkit/code/`, `webview/pages/app/pages/code*.ts` | 08 §2; R3.10 | R3.19, R13.1b | M | Duas variantes lado a lado sem conflitos; a revisão compara | `[ ]` |
| R13.13 `live-runs-control` | Parar, dar indicações, pôr em fila e aprovar uma execução de fora a partir da app (`control.jsonl`); a primeira resposta ganha, no terminal ou na app; `-p --ask`; aviso do sistema | `chat/automation/live_runs/`, `base/remote_approval.rs`, `chat/cli/` | [`execucoes-partilhadas.md`](execucoes-partilhadas.md) §2.5 | R6.24, R6.25, R6.21 | M | Duas respostas ao mesmo tempo dão uma decisão; o que pergunta sempre pergunta; revisão de segurança | `[x]` |
| R13.14 `run-handoff` | `/app` no chat do terminal; "Continuar na app" para uma execução de código sem janela guardada com `--keep` | `chat/cli/`, `chat/toolkit/code/` | execucoes-partilhadas §5 | R6.25 | S | Um chat do terminal continua na janela sem perder mensagens | `[ ]` |
| R13.15 `external-claude-code-hooks` | Opcional, avançado: *hooks* do Claude Code (`cortex-desktop hook claude-code`) para acompanhar e aprovar as sessões do terminal na app; ligar e desligar com diferença e reposição | `chat/cli/`, `chat/automation/live_runs/`, Ligações | execucoes-partilhadas §3 | R13.13 | M | Sessão real vista e aprovada na app; desligar repõe o ficheiro; revisão de segurança | `[ ]` |
| R13.16 `external-transcript-watch` | Opcional: ler ao vivo as transcrições do Claude Code e do Codex, só acompanhamento, ferramenta a ferramenta | `chat/storage/coding_import.rs`, `live_runs.rs` | execucoes-partilhadas §3 | R6.25 | S | Desligado, nenhum ficheiro de outra ferramenta é aberto | `[ ]` |
| R13.17 `cortex-attach` | Os turnos da janela escrevem o registo de eventos; `cortex-desktop attach <id>` segue, dá indicações e aprova no terminal | `chat/cli/`, `turn/host.rs` | execucoes-partilhadas §5 | R13.13 | S | Um turno da app seguido e aprovado no terminal | `[ ]` |
| R13.18 `acp-in-terminal` | `cortex-desktop code --agent acp/<nome>`: um agente ACP no terminal, com registo e controlo pela app | `chat/cli/`, `models/acp.rs` | execucoes-partilhadas §5 | R13.13, R6.14 | M | Um agente ACP de teste parado e aprovado a partir da app | `[ ]` |
| R13.19a `goal-and-proof` | Clarificar o objetivo e exigir prova numa amostra curta. | Motor | Revisão de 19/12 §5, 25 | R13.7b, R13.2, R13.3 | M | Em casos reservados, resolve o claro sem perguntar, esclarece o ambíguo, contesta a premissa falsa com razão e escolhe a técnica. Mostrar prova ou indicar o que falta. Menos falsos sucessos sem mais perguntas nos pedidos claros. | `[ ]` |
| R13.19 `goal-contract` | O agente pergunta que problema a pessoa quer resolver. Se o pedido assentar num erro ou desperdiçar trabalho, explica porquê e propõe uma alternativa. Decide como resolver o problema e justifica a escolha, sem se contentar com uma resposta mediana. Antes de começar, escreve o contrato do objetivo: o que é "feito", como se verifica, o que não se toca; um cartão mostra-o; em Automático segue | `chat/turn/`, `chat/toolkit/code/` | cortex-arnes §5; pedido do dono, 19/12 | R13.19a, R13.24 | M | Menos "feito" falso na academia (R13.24); perante um pedido desnecessário, o agente identifica o problema e justifica uma solução mais simples | `[ ]` |
| R13.20 `strategy-switch` | Detetor de não-convergência (testes a falhar da mesma forma, chamadas sem progresso): reler o enunciado, isolar o 1.º teste, voltar ao último ponto bom | `chat/turn/limits.rs`, `steps.rs` | cortex-arnes §3 | R13.4c, R13.24 | M | Execuções que chegam ao limite: −50% na academia | `[ ]` |
| R13.21 `best-of-n-verified` | Esforço Alto/Máximo: 2–4 tentativas em paralelo, cada uma no seu worktree ou contentor; a verificação escolhe; a interface mostra uma só tarefa | `chat/toolkit/code/`, `chat/automation/` | cortex-arnes §3 | R13.12, R13.19, R13.30, R13.24 | L | Diferença entre "uma tentativa" e "pelo menos uma" reduzida a metade | `[ ]` |
| R13.22 `consultant-model` | Um modelo mais forte só no plano, num impasse e na revisão final; escolhido em Definições | `chat/turn/`, `models/` | cortex-arnes §3 | R13.9 | M | +5 pontos com ≤15% dos tokens no consultor | `[ ]` |
| R13.23 `run-lessons` | No fim de cada execução, uma lição curta por tipo de tarefa vai para "Para rever"; aprovada, entra nas competências | `chat/automation/`, `skills/` | cortex-arnes §3 | R13.6 | M | Segunda execução de uma tarefa parecida mais curta | `[ ]` |
| R13.24 `harness-gym` | A academia: 30 TB + 15 DeepSWE + 15 do dia a dia, sorteadas e fixas, a cada pacote do arnês, com o Pi + Oppi como referência e um gráfico por ronda | `e2e/harness-bench/`, `docs/medir-o-agente.md` | cortex-arnes §5 | R13.1b, R13.2 | M | Nenhum pacote do arnês entra se a academia piorar | `[ ]` |
| R13.25 `agent-soul` | Instruções de um agente em três partes: `alma.md` (voz e valores fixos do agente, escrita pela pessoa; o agente só propõe mudanças), `retrato.md` (gerado pelas medições) e `licoes.md` (aprovadas); os subagentes herdam a alma; a app mostra qual está ativa. Os valores da pessoa ficam numa camada própria; o raciocínio mantém-se rigoroso, sem ruído nem influência da formulação da pergunta | `chat/automation/agents.rs`, `turn/engine/prompt.rs` | cortex-arnes §7; pedido do dono, 19/12 | R13.23, R13.24 | M | Um teste da academia em que só se passa fazendo batota não passa com a alma ativa; na academia de R13.24, a mesma pergunta com enquadramentos diferentes dá a mesma resposta | `[ ]` |
| R13.26 `local-control-api` | Uma API sobre um socket local, desligada por defeito em Ligações, com um token e permissões por cliente. Criar tarefas, enviar mensagens, ler estado e respostas e parar pelo núcleo de R13.13. O mesmo núcleo recebe aprovações e recusas de cartões exclusivamente da pessoa, na app ou no terminal de R13.17 | Ligações, `chat/automation/live_runs/`, `chat/cli/` | pedido do dono, 19/12 | R2.8, R3.2, R13.13, R13.17, R13.29 | L | Desligada não abre o socket; recusa tokens revogados e operações fora do âmbito; nenhum cliente externo consegue responder a um cartão | `[ ]` |
| R13.27 `control-mcp` | Expor a API local por `cortex-desktop mcp` para o Claude Code, o Codex e o OpenCode, sem ferramentas de aprovação ou recusa Apenas adaptar a API de R13.26. | `chat/cli/`, servidor MCP | pedido do dono, 19/12 | R13.26 | M | Um cliente cria uma tarefa, envia uma mensagem, lê a resposta e para a execução; um cartão fica à espera da pessoa | `[ ]` |
| R13.28 `control-acp` | Depois do MCP, servir o Cortex como agente ACP a editores através da mesma API. É o sentido inverso de R13.18 Apenas adaptar a API de R13.26. | `chat/cli/`, `models/acp.rs` | pedido do dono, 19/12 | R13.26, R13.18 | M | O editor inicia e interrompe uma sessão; não pode decidir cartões nem contornar as permissões do cliente | `[ ]` |
| R13.29 `run-delivery-receipts` | «A minha indicação chegou?» Complementar o controlo de R13.13 com recibos para instruções e fila: pendente, recebida, expirada. Sem repetir efeitos por perda de ligação. | `chat/automation/live_runs/` previsto, `chat/cli/`, `webview/pages/app/pages/activity.ts` | análise do Orca, 19/12 | R6.24, R6.25, R13.13 | M | Fechar a janela entre envio e resposta não duplica o pedido; tentativa antiga não recebe a instrução nova; processo morto fica assinalado. | `[ ]` |
| R13.30 `attempt-evidence` | «Qual das tentativas resolveu o problema?» Mostrar na revisão o critério, teste, resultado e ficheiro de cada tentativa. Sem quadro adicional. Usar a mesma prova na escolha de R13.21. Reutilizar R13.7b nas variantes de R13.12. | `chat/toolkit/code/task_runs.rs`, `deliverables.rs`, `webview/pages/app/pages/repo-board.ts` | análise do Orca, 19/12 | R13.7b, R13.12, R6.26 | M | Um teste terminado com falhas aparece como falha de verificação; a resposta tardia de outra variante não muda o vencedor. | `[ ]` |
| R13.32 `keep-going-by-default` | Avisar e continuar por predefinição nos turnos interativos. Permitir «Parar e perguntar» nas opções avançadas. | `chat/turn/engine/`, `chat/toolkit/code/task_runs.rs`, `settings/task-limits.ts` | decisão do dono 19/12 | R13.4a, R13.4c, R3.28 | M | Há avisos sucessivos e um teto de passos. As rotinas e os orçamentos mensais e partilhados mantêm a paragem. | `[x]` |
| R13.33 `loop-guard-v2` | Avisar o modelo e parar a tarefa se repetir ações ou sequências, deixar de avançar ou só anunciar o que vai fazer. | `cortex-kernel/src/stuck.rs`, `chat/turn/engine/`, `cortex-traces` | pedido do dono 19/12; doom_loop do OpenCode; detetor do OpenHands | R13.4a | M | À terceira leitura igual há um aviso no registo; à sexta, a tarefa para com o motivo e «Continuar». A leitura de resultados em crescimento prossegue. | `[x]` |
| R13.34 `observation-bound-actions` | Exigir a observação que justifica cada ação e confirmar o alvo, a versão e a validade antes de agir. | Motor e ferramentas | NOCA 2, R15.0 | R6.11 | M | Alterar o ficheiro ou deixar expirar a leitura impede a escrita até nova observação. | `[ ]` |
| R13.35 `uncertain-outcomes` | Guardar a intenção e o identificador da operação. Consultar o resultado antes de repetir. | Motor e registo de ações | NOCA 3, R15.0 | R13.34 | L | Perder a resposta e reiniciar cria um só recurso. Se o resultado continuar incerto, perguntar à pessoa. | `[ ]` |
| R13.36 `exact-call-audit` | Auditar se a chamada executada coincide com a aprovada na aplicação, no terminal e por delegação. Corrigir desvios. | Aprovações e ferramentas | NOCA 4, R15.0 | R6.11 | M | Mudar argumentos, destino, pasta, versão ou permissões exige nova aprovação. Recusar a segunda utilização. | `[ ]` |
| R13.37 `visual-goal-check` | Avaliar formas simples com referência local fixa e capturas reais por tentativa. | Agentes e revisão | [Proposta de 21/12](reports/DECISOES.md#prova-visual-21122026) | R13.7b, R13.19a, R13.30 | M | Um verificador independente mede a IoU da silhueta (meta provisória ≥ 90%), aponta diferenças e testa a escada numa vista reservada. Rejeita a referência colada ao fundo e conserva a melhor revisão. | `[ ]` |
| R13.38 `cortex-benchmark` | Desenhar o piloto do Cortex Benchmark com verificação independente. | [harness-bench](../e2e/harness-bench/) | [Proposta de 21/12](cortex-benchmark.md) | R13.37, R13.1a, R13.2, R13.24 | M | Rever 18 contratos em seis domínios, testes reservados, limites e modelo de relatório para três repetições por tarefa. | `[ ]` |
| R13.38a `progressive-bench` | Calibrar a dificuldade com 18 tarefas JSON fixas, três níveis por domínio. | `e2e/cortex-benchmark/` | Aprovação do dono em 21/12/2026 | — | — | Avaliar sem rede os 18 casos, incluindo respostas em falta. Exigir IoU ≥ 90 % em cada máscara e todas as restrições funcionais em 2D e 3D. Nos outros quatro domínios, exigir resultados exatos. | `[~]` |

**Ordem:** seguir os marcos. Fora deles, R13.9 antes de R13.10. Medir as metas comparativas de R13.19 e R13.20 com R13.24.

---

## R14 — Computação remota

Primeiro medir na própria máquina (R6.29). Depois da versão pessoal 1, limitar a carga local antes de enviar trabalho para outro computador. Começar por uma compilação em Linux; só avançar para a escolha automática do destino depois de testar a recuperação e a revogação do acesso.

| ID · nome | Entrega | Módulos principais | Origem | Dep. | Tam. | Verificação | Est. |
|---|---|---|---|---|---|---|---|
| R14.1 `compute-admission` | Só avançar se R6.29 demonstrar vantagem. Pôr os trabalhos em fila por projeto e reservar CPU, memória e GPU dentro de um orçamento comum à app e ao terminal | `chat/toolkit/compute/` | estudo de computação remota, 19/12 | R3.5, V1.4, R6.29 | L | Dois projetos alternam, aplicação e CLI respeitam o orçamento e cancelar liberta a reserva. | `[ ]` |
| R14.2 `compute-project-policy` | Definir por projeto o que pode sair e para onde; mostrar o destino no cartão e registar a decisão. Rever a autorização antes de cada envio | `models/egress.rs`, Projetos, `docs/network.md` | estudo de computação remota, 19/12 | R1.4, R5.10, R5.14, R5.15, R6.11 | M | Privado e só local impedem qualquer contacto, incluindo após espera, mudança de modo ou falha. | `[ ]` |
| R14.3 `compute-input-manifest` | Preparar uma cópia só com os ficheiros escolhidos e verificar o manifesto à ida e na importação dos resultados | `chat/toolkit/code/`, armazém de artefactos | estudo de computação remota, 19/12 | R14.2, R3.5, R2.11 | L | Inclui alterações selecionadas, rejeita segredos conhecidos, caminhos inseguros e ficheiros divergentes do manifesto. | `[ ]` |
| R14.4 `compute-worker-linux` | Executar compilações num serviço Linux associado manualmente, com o transporte SSH de R8.15 e os limites de R14.1 | `src-tauri/crates/cortex-compute/` | estudo de computação remota, 19/12 | R14.1–R14.3, R6.9, R8.15 | L | Uma compilação autorizada corre isolada com limites efetivos; recusa se não os conseguir impor. | `[ ]` |
| R14.5 `compute-job-recovery` | Guardar o identificador, o estado e os eventos de cada trabalho para o retomar sem o voltar a lançar | `chat/automation/`, `cortex-compute` | estudo de computação remota, 19/12 | R14.4, R6.24, R6.25 | L | Perder a ligação após aceitação e voltar apresenta um único resultado; cancelar termina descendentes. | `[ ]` |
| R14.6 `compute-device-pairing` | Instalar e associar o executor Linux com um convite de utilização única; confirmar a identidade e permitir revogar o acesso | Ligações, instalador Linux | estudo de computação remota, 19/12 | R14.5, R8.15 | L | Reutilizar o convite ou mudar de identidade falha; revogar corta a sessão aberta e impede a religação após uma quebra de rede. | `[ ]` |
| R14.7 `compute-placement` | Escolher o destino por projeto ou tarefa, comparar a espera e o tempo de transferência e mostrar a escolha na Atividade | Projetos, Atividade, `chat/toolkit/compute/` | estudo de computação remota, 19/12 | R14.6, R6.26 | L | Explica a escolha, preserva destino fixo e impede dois clientes de reservarem a mesma GPU. | `[ ]` |
| R14.8 `compute-blender-frames` | Distribuir a renderização de fotogramas do Blender e reunir os resultados na barra da execução | `cortex-compute`, artefactos de R6.8 | estudo de computação remota, 19/12 | R14.7, R6.8 | L | Verifica versão, dispositivo, cena e dependências; deteta textura ausente e repete apenas fotogramas inválidos. | `[ ]` |
| R14.9 `remote-run-control` | Levar os comandos e cartões de R13.13 e R13.17 à app ligada a outro computador, com o núcleo de R13.26 e decisões reservadas à pessoa | `chat/automation/live_runs/`, Atividade | estudo de computação remota, 19/12 | R13.13, R13.17, R13.26, R13.29, R14.6 | L | A primeira resposta válida vence mesmo após religação; não repete decisão irreversível. Controlar o agente não autoriza uma compilação. | `[ ]` |
| R14.10 `remote-native-agent` | Manter uma sessão do agente nativo no executor, independente da app que a iniciou | `chat/turn/`, `cortex-compute` | estudo de computação remota, 19/12 | R14.9, R13.1b | L | Usa credenciais próprias, continua com portátil desligado e espera por cartão quando necessário. | `[ ]` |
| R14.11 `remote-routine-owner` | Atribuir a um único executor a agenda pessoal de R6.19, sem a confundir com a agenda do Hub de R11.5 | `chat/automation/`, `cortex-compute` | estudo de computação remota, 19/12 | R14.10, R6.19 | L | Uma rotina dispara uma vez, mesmo com a aplicação aberta nos dois computadores. | `[ ]` |



---

## R15 — Fábrica de software

Começar pela travessia entre duas regiões, com o dono a orientar o ensaio local. R15.1–4 não dependem da computação remota. Antes de permitir escritas autónomas, verificar R13.34–36. Ver a [análise do cenário](software-factory.md).

| ID · nome | Entrega | Módulos principais | Origem | Dep. | Tam. | Verificação | Est. |
|---|---|---|---|---|---|---|---|
| R15.0 `factory-gap` | Comparar os nove passos com o código e propor a ordem dos trabalhos. | `docs/software-factory.md` | pedido do dono, 20/12 | — | S | Conferir referências, dependências e IDs. | `[~]` Falta revisão e integração. |
| R15.1 `project-charter` | Registar a descrição, o objetivo, as provas e as versões de Rust e Bevy numa decisão do projeto. | Projetos e decisões | R15.0 §1, 7 | R4.4, R4.10 | M | Impedir o arranque com um motor incompatível. | `[ ]` |
| R15.2 `vision-snapshot` | Fixar a versão da nota principal, das notas ligadas e das decisões. | Notas e Projetos | R15.0 §3, 5 | R15.1, R8.36 | M | Dois agentes leem a mesma versão; um terceiro sem acesso não a recebe. | `[ ]` |
| R15.3 `goal-inbox` | Reunir perguntas, tarefas bloqueadas e progresso verificado na Atividade. | Atividade e tarefas | R15.0 §6 | R15.1, R6.18, R4.9 | M | Após reiniciar, responder desbloqueia apenas a tarefa certa. | `[ ]` |
| R15.4 `playtest-proof` | Compilar, testar a travessia pela API do jogo e guardar a prova por versão. | Código, rotinas e revisão | R15.0 §9 | R15.2, R15.3, R3.17, R13.7b | L | Reproduzir a falha, recusar prova antiga, corrigir e guardar a lição revista. | `[ ]` |
| R15.5 `research-drafts` | Propor notas de pesquisa com fontes e distinguir ficção de factos. | Pesquisa e Notas | R15.0 §2 | R15.2, R13.34, R13.35, R13.36 | M | Atualizar as fontes sem substituir as edições do dono. | `[ ]` |
| R15.6 `vision-rules` | Validar regiões, ligações e eventos nas notas e no jogo. | Notas e verificador | R15.0 §5 | R15.4 | M | Assinalar uma quinta região e identificar a passagem em falta no jogo. | `[ ]` |
| R15.7 `specialist-teams` | Atribuir ferramentas, memória e entregas às equipas do projeto. | Agentes e organigrama | R15.0 §4 | R4.11, R15.4, R13.34, R13.35, R13.36 | L | Passar um terreno de teste ao motor sem abrir cadernos privados. | `[ ]` |
| R15.8 `project-master` | Dar ao agente mestre a coordenação das etapas e provas dentro do projeto. | Projetos, Agentes e verificador | visão do dono §4 | R15.6, R15.7, R13.19, R13.20, R13.23 | L | À terceira falha mudar o plano. Perante um bloqueio, perguntar e retomar até obter prova. | `[ ]` |
| R15.9 `reuse-kit` | Escolher competências, modelos e componentes com versão, origem e licença. | Biblioteca e Projetos | R15.0 §8 | R15.4, R8.25, R5.10 | M | Testar a simulação de água sem rede, após desligar o projeto de origem. | `[ ]` |
| R15.10 `ontology-control` | Medir o efeito da ontologia do cofre: fazer as mesmas perguntas ao mesmo modelo, com a ontologia e sem ela (grupo de controlo). | Notas e verificador | NVIDIA `auto-ontology-eval`, 20/12 | R8.38, R15.6 | M | Fixar a versão das notas e a chave de respostas. Um verificador determinístico volta a pontuar as respostas guardadas e reproduz os dois totais de acertos e a diferença. | `[ ]` |

---

## X — Extensões (condicional)

**Objetivo:** que uma pessoa peça ao assistente uma capacidade que o Cortex não tem e a instale em segurança, e que quem programa a escreva à mão, tudo na caixa de areia WASM. Desenho, ameaças e comparação: [`extensoes.md`](extensoes.md).

**Feito quando:**
- "Faz-me uma extensão que…" dá uma extensão testada na caixa de areia, com pré-visualização e um cartão de capacidades em linguagem simples.
- As script tools antigas migraram e são extensões de uma ferramenta.
- Uma extensão com rede não sai com o Privado ligado e diz porquê.
- Um ficheiro `.cortex-ext` de outra pessoa mostra as capacidades antes de instalar e nada corre antes de Instalar.

| ID · nome | Entrega | Módulos principais | Origem | Dep. | Tam. | Verificação | Est. |
|---|---|---|---|---|---|---|---|
| X0 `extension-format-note` | Nota sobre o formato das extensões. | `docs/data-formats.md` | extensoes §12 | — | S | O esquema do envelope v1 aceita o `subtype` (verificado a 18/12) | `[ ]` |
| X1 `extension-package-and-store` | Manifesto v1 com esquema gerado; pacote no armazém como `tool`/`extension`; concessões seladas à parte; Ligações → Extensões; migração das script tools | `src-tauri/crates/cortex-sandbox/`, `chat/toolkit/script_tools/`, módulo `artifacts`, `webview/pages/app/pages/connectors.ts` | extensoes §3, §11 | V1.4, R8.10 | M | Uma script tool de antes migra e corre igual (hash e assinatura); desinstalar apaga o armazenamento; teste da migração | `[ ]` |
| X2 `extension-world-v1` | Mundo `cortex:extension@1.0.0` (rede, ficheiros, armazenamento, notificações, definições, estado da UI); uma pasta WIT por versão; capacidade verificada em cada chamada; `Purpose::Extension` na porta de saída | `cortex-sandbox/wasm/wit/`, `cortex-sandbox/src/`, `chat/models/egress.rs` | extensoes §5 | X1 | M | Um teste por função com e sem capacidade; quota; o Privado bloqueia; `check-network.py`; revisão de segurança | `[ ]` |
| X3 `extension-widgets` | `kind` das extensões no `show`, com `layout` dos blocos do W1 e dados de `widget-data`; nenhum código da extensão na página | `chat/toolkit/widgets/`, `webview/pages/app/chat/widgets/` | extensoes §4.2 | X2, W1 | M | Um `layout` com HTML é recusado; tokens medidos (teste M4); jornada e2e | `[ ]` |
| X4 `extension-panel` | Painel em `iframe` com a `APP_CSP`; métodos `ext/*` na ponte | `webview/pages/app/canvas/app-bridge.ts`, `chat/toolkit/canvas.rs` | extensoes §4.3 | X2, R6.10 | M | O painel não faz pedidos de rede; métodos sem capacidade recusados; capturas em claro, escuro e vidro | `[ ]` |
| X5 `extension-triggers` | Gatilhos como rotinas com origem; `on-trigger`; regras sem supervisão | `chat/automation/tasks.rs`, `base/scheduled_runs.rs` | extensoes §4.5 | X2, R6.19 | S | A rotina aparece na Atividade, falha com motivo e pausa para aprovação | `[ ]` |
| X6 `extension-authoring` | `create_extension`, `test_extension` com *fixtures*, cartão de pré-visualização e instalação; três exemplos; `cortex-desktop ext test\|pack` | `chat/turn/builtins/`, `turn/deferred.rs`, `chat/cli/` | extensoes §8 | X3, X5, R3.19 | M | 5 pedidos do conjunto de avaliação passam com Haiku 5.5; medido com Sonnet 5.5 e o local; uma execução sem supervisão nunca instala | `[ ]` |
| X7 `extension-share-file` | Ficheiro `.cortex-ext` com assinatura Ed25519 do autor, chave fixada, cartão de importação com capacidades a zero, diferença de capacidades ao atualizar; sem atualização remota | `cortex-sandbox/`, `chat/toolkit/`, Ligações → Extensões | extensoes §9 | X1, X2 | M | Pacote adulterado e outra chave recusados; nada corre antes de Instalar; revisão de segurança | `[ ]` |
| X8 `extension-rust-template` | Modelo de projeto Rust contra o WIT, documentação e um exemplo compilado no CI | `docs/`, `examples/` | extensoes §6 | X2 | S | O exemplo compila e passa `ext test` no CI | `[ ]` |
| X9 `extension-python-runtime` | Runtime Python partilhado, descarregado a pedido, que recebe o script como texto | `cortex-sandbox/` | extensoes §6 | X2; procura no dogfood (Q-X3) | L | Tamanho e arranque medidos; um exemplo corre | `[ ]` só com procura |
| X10 `extension-catalogue` | Catálogo curado num repositório público revisto, consultado só a pedido; atualizações nunca automáticas | Ligações → Extensões | extensoes §9 | X7; decisão do dono (Q-X2) | M | — | `[!]` |
| X11 `extension-rollback` | «A atualização estragou o painel.» Desativar, comparar acesso e repor versão local já verificada; reavaliar concessões. Reutilizar os cartões de X6 e X7, sem depender de X10. | `src-tauri/crates/cortex-sandbox/`, `cortex-store`, Ligações → Extensões | análise do Orca, 19/12 | X1, X2, X6, X7, R8.9 | M | Pacote adulterado recusado, capacidade revogada continua revogada e estado incompatível é preservado em cópia. Sem consulta remota. Reutilizar os cartões de X6 e X7. Nunca repor concessões revogadas. | `[ ]` |

**Ordem:** R8.10 → X1 → X2. X3 requer W1. W2 não bloqueia a instalação. Atualizar `docs/extensoes.md` para X0–X11.

---

## Trilhos transversais

Verifica cada trilho em todos os PR.

**Sem migrações, até à versão pessoal 1.** A app não tem utilizadores: até à [versão pessoal 1](versao-pessoal-1.md), os formatos em disco e as definições podem mudar livremente e os pacotes substituem em vez de migrar. A beta `v0.6.0-beta.3` é uma versão de teste, sem caminho de atualização (decisão F2). A partir da v1, um formato muda só com migração (V1.2).

### T1 — Envelope v1 e lista de tipos
Estado a 18/12 (auditoria independente): cada caixa diz o que é verdade hoje.
- [x] `R1.6` fundido antes do primeiro pacote de R2.
- [x] O dono reviu os nomes dos campos (B3) e a lista de 15 tipos, mais os internos e os 4 do Hub (B2). *Revisto por delegação do dono (`track.md`), não por ele.*
- [x] Qualquer coisa nova que a app guarde (caderno, decisão, competência, fonte) nasce no envelope. *Caderno, decisões, competências, resultados das execuções e tarefas.*
- [x] Um tipo novo é um `subtype`, não um valor novo de `type`; mudar a lista é mudar primeiro o cânone. *O #152 pôs `task-list` como `type` interno sem passar pelo cânone; `run-end-and-canon` acertou o cânone (31 tipos, `task-list` descrito no relatório 09 §6.7, decisão na visão canónica §7).*
- [ ] Onde ficam os campos próprios do Hub (`extensions` com prefixo `hub:`): a decidir na proposta de `R9.2`. *R9.2 por fazer.*
- [x] R6.20a: esquema e `docs/data-formats.md` alinhados com a origem por versão; ausência de origem testada e integração verificada no #292.

### T2 — Traduções nas 5 línguas
- [~] Nenhuma frase nova fora do catálogo: `npm run i18n:catalog`, depois `scripts/translate_ui.py`. *Imposto pelo `check:i18n`, mas a auditoria ainda viu frases em inglês na app (C8).*
- [x] `npm run check:i18n` e o teste Rust de todas as línguas passam.
- [~] Português europeu, "tu", termos do cânone §2. *O "tu" está; os termos não: "conversa", "sessão" e "conector" ainda aparecem no `pt.json` (auditoria R1).*
- [x] Frases inteiras com `{0}`, sem concatenação (regra automática a partir de `R2.18`).
- [ ] Modelos de agentes e fluxos incluídos têm tradução humana. *Traduzidos por modelo, sem revisão humana.*
- [ ] Guardar prova em pt-PT dos avisos, da retoma e do percurso V1.4.

### T3 — Orçamento de desempenho
- [x] `R1.1` fixa os números de base e os limites; ficam escritos em `docs/`.
- [x] Um turno não faz leituras repetidas do disco. *R1.2.*
- [x] O streaming não reconstrói a barra lateral nem o Markdown inteiro. *R1.3.*
- [ ] Voz: menos de 800 ms do fim da fala ao primeiro áudio (medido por `R7.2`). *Falta medir com voz real.*
- [ ] Um desenhador pesado só é carregado quando o artefacto é aberto. *Por verificar; os desenhadores opcionais da R8 ainda não existem.*
- [x] Um pacote que piore um número de base explica porquê no PR. *`measure-plan.py --check` corre no CI. Falta o tempo até à primeira palavra no Privado (auditoria F6).*

### T4 — Revisão de segurança
Obrigatória em tudo o que corre comandos, abre rede ou deixa um modelo agir (marcado "revisão de segurança" nas tabelas).
- [x] O que age passa pela porta única de aprovação; ações irreversíveis pedem confirmação.
- [x] Permissões calculadas por sessão ou agente, nunca das definições globais. *R1.4 testada na app a 18/12 e coberta por `turn/tools/isolation_tests.rs`; desde a R3.18 os comandos em segundo plano das tarefas correm na sandbox da tarefa.*
- [x] O que vem de fora (páginas, ecrã da máquina, texto de fontes) conta como não confiável.
- [x] Chaves e segredos ficam no cofre: nunca em prompts, registos, receitas ou dentro de uma máquina.
- [x] O Decisor só pode tornar uma aprovação mais frequente. *Teste da R5.9.*
- [x] Nenhuma chamada de rede a algo que não configuraste; sem telemetria. *Desde o #155 e o #158, com `scripts/check-network.py` no CI. Canal de atualizações: nada novo nele até à versão pessoal 1 (decisão F2).*
- [~] Correr `/security-review` no branch e pôr o resultado no PR. *Feito nos pacotes marcados com revisão de segurança; não está registado em todos.*

### T5 — Testes
- [~] `ci-rust-cleanup`: isolar as sondagens aos motores de contentores nos perfis temporários das jornadas. Falta confirmar a remoção dos perfis no CI de Linux.
- [~] `ci-sherpa-link` — Voltar a ligar a biblioteca estática do Sherpa após o restauro da cache no CI de Linux. *Falta confirmar no CI com a cache reposta.*
- [ ] Exercitar paragem, retoma, anexo e rotina falhada. Abrir o quinto resultado com o teclado após reinício.
- [x] Lógica nova na interface (listas por modo, mapas, filtros, estados) traz um `.test.ts`. *90 ficheiros `.test.ts` a 18/12.*
- [x] Um fluxo novo num pilar traz um passo em `e2e/user-journeys/`. *Desde a V1.1, o CI corre `run.sh ci` (primeiro arranque, dia a dia, Projetos e Código sem modelo) contra um modelo de teste local; uma jornada partida faz falhar o CI.*
- [x] Rust novo traz testes ao lado; o código de tarefas usa repositórios temporários (`toolkit/code/tests.rs`).
- [x] Os comandos ficam finos; a lógica testa-se na camada de baixo.
- [x] Nunca enfraqueças um teste para o fazer passar.
- [~] Antes de marcar `[x]`: verificações de `CONTRIBUTING.md`, e a app real aberta nos temas claro e escuro, com capturas no PR. *Quem verifica na app é quem escreveu o pacote; a R0.8 e a R6.23 estavam `[x]` sem o estarem (auditoria R5).*

### T6 — Documentação
- [x] `docs/architecture.md` atualizado quando nasce um crate, uma pasta ou um formato em disco.
- [x] Alteração OpenSpec arquivada depois da fusão.
- [~] Estado e registo de progresso deste plano atualizados no mesmo dia. *A auditoria de 18/12 encontrou o plano atrasado (C5); posto em dia a 18/12.*
- [x] Uma decisão nova do dono entra em `DECISOES.md`; um termo novo entra primeiro no cânone.

### T7 — Notas de versão
- [ ] Cada PR com efeito visível acrescenta uma linha em `changelog.md`. *O `changelog.md` quase não mudou desde 16/12.*
- [ ] No fim de cada fase, revê a secção e diz o que mudou de sítio.
- [ ] Conferir as notas da candidata com as jornadas e os limites de cada pacote Linux.
- [x] Publicar uma versão é decisão do dono; antes, revê a regra "sem migrações". *Revista a 18/12 (F2): a beta `v0.6.0-beta.3` (22/11) é de teste e não se migra; a versão pessoal 1 é a primeira migrada; nada novo no canal `updater` antes dela. Publicar a v1 continua a ser decisão do dono.*

---

## Totais por fase

Contar cada linha uma vez. G2 não entra. A preparação não tem tamanho. R8.27 conta como uma série; estimar cada movimento à parte. Medir o tempo desde o pedido até à aceitação, incluindo a espera pela CI.

**A acrescentar às contagens provisórias (20/12):** R2 (+1 M), R4 (+1 M, +1 L), R7 (+1 S), R8 (+2 S, +1 M), R13 (+1 M em curso) e R15 (+1 M). São nove pacotes, oito por fazer. As cinco linhas revistas mantêm o tamanho e o estado.

| Fase | S | M | L | Feitas | Em curso | Bloqueadas | Por fazer | Total |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Preparação | 0 | 0 | 0 | 3 | 0 | 0 | 0 | 3 |
| R0 | 12 | 0 | 0 | 12 | 0 | 0 | 0 | 12 |
| R1 | 3 | 8 | 3 | 9 | 1 | 0 | 4 | 14 |
| R2 | 4 | 24 | 4 | 26 | 2 | 0 | 4 | 32 |
| R1 | 3 | 6 | 0 | 9 | 0 | 0 | 0 | 9 |

| R2 | 4 | 25 | 4 | 26 | 3 | 0 | 4 | 33 |
| G | 1 | 1 | 0 | 2 | 0 | 0 | 0 | 2 |
| R3 | 17 | 18 | 2 | 29 | 3 | 0 | 5 | 37 |
| R4 | 2 | 9 | 1 | 11 | 1 | 0 | 0 | 12 |
| R5 | 5 | 13 | 1 | 17 | 0 | 0 | 2 | 19 |
| R6 | 5 | 25 | 5 | 23 | 3 | 0 | 9 | 35 |
| R7 | 3 | 11 | 2 | 3 | 3 | 0 | 10 | 16 |
| R8 | 12 | 14 | 12 | 17 | 2 | 0 | 19 | 38 |
| R3 | 7 | 17 | 2 | 16 | 2 | 0 | 8 | 26 |
| R4 | 2 | 9 | 1 | 9 | 1 | 0 | 2 | 12 |
| R5 | 4 | 13 | 1 | 16 | 0 | 0 | 2 | 18 |
| R6 | 5 | 25 | 5 | 21 | 4 | 0 | 10 | 35 |
| R7 | 3 | 8 | 1 | 1 | 0 | 0 | 11 | 12 |
| R8 | 9 | 10 | 11 | 11 | 0 | 0 | 19 | 30 |
| R8 | 14 | 19 | 12 | 18 | 5 | 0 | 22 | 45 |
| R8 | 12 | 16 | 12 | 17 | 3 | 0 | 20 | 40 |
| R8 | 12 | 15 | 12 | 17 | 3 | 0 | 19 | 39 |
| R9 | 6 | 10 | 1 | 1 | 0 | 1 | 15 | 17 |
| R10 | 0 | 6 | 2 | 0 | 0 | 0 | 8 | 8 |
| R11 | 0 | 7 | 4 | 0 | 0 | 11 | 0 | 11 |
| R12 | 0 | 5 | 0 | 0 | 0 | 0 | 5 | 5 |
| W | 0 | 2 | 0 | 1 | 0 | 0 | 1 | 2 |
| V1 | 1 | 4 | 0 | 3 | 1 | 0 | 1 | 5 |
| R13 | 5 | 33 | 3 | 8 | 3 | 0 | 30 | 41 |
| R13 | 5 | 31 | 4 | 1 | 1 | 0 | 38 | 40 |
| R14 | 0 | 1 | 10 | 0 | 0 | 0 | 11 | 11 |
| R15 | 1 | 6 | 3 | 0 | 1 | 0 | 9 | 10 |
| X | 3 | 8 | 1 | 0 | 0 | 1 | 11 | 12 |
| Total | 79 | 197 | 48 | 165 | 18 | 13 | 131 | 327 |
| Total | 65 | 179 | 45 | 128 | 11 | 10 | 143 | 292 |
| Total | 81 | 202 | 48 | 166 | 21 | 13 | 134 | 334 |
| Total | 66 | 186 | 49 | 128 | 11 | 10 | 155 | 304 |
| Total | 79 | 199 | 51 | 165 | 19 | 13 | 135 | 332 |
| Total | 79 | 199 | 48 | 165 | 19 | 13 | 132 | 329 |
| Total | 79 | 198 | 48 | 165 | 19 | 13 | 131 | 328 |

A verificação do quadro deve recusar IDs repetidos, dependências inexistentes, ciclos e somas divergentes. `scripts/measure-plan.py` mede o código, não este quadro.

---


## Riscos do plano

| # | Risco | O que fazer |
|---|---|---|
| 1 | A espera pela CI atrasa a entrega | Medir por pacote o tempo entre o pedido e a aceitação, incluindo essa espera |
| 2 | R2 mexe em toda a navegação e a interface tem poucos testes | Ordem fixa (`R2.2`, `R2.3`, depois `R2.6`); regra T5; capturas em cada PR |
| 3 | O envelope v1 fica mal e custa a mudar | `R1.6` sem interface, revisto pelo dono; rever os campos outra vez antes da primeira versão pública |
| 4 | "Sem migrações" cria dívida no dia da primeira versão pública | Regra escrita nos trilhos; revisão obrigatória em T7 |
| 5 | Dependências nativas (`llama-server`, `ort`, `parakeet-rs`) complicam o Flatpak e os instaladores | Testar o empacotamento dentro de `R5.2` e `R7.3`, não no fim |
| 6 | Máquinas e tarefas correm comandos: fuga do contentor, injeção a partir de páginas, exfiltração | Trilho T4; máquina sem rede até haver o proxy; ecrã como fonte não confiável (`R6.4`) |
| 7 | A placa de 4 GB não chega para chat e voz, e as medições (P3) podem contrariar os modelos do cânone | `R5.1` antes de fixar defeitos; `R5.5` antes de R7; recurso automático ao processador |
| 8 | O Hub (R9–R12) pode não provar valor, e tem pendências legais | `R9.1` antes de construir; ensaio com critério de paragem; R11 bloqueada; E1 e E2 antes de `R9.10` e `R10.3` |

---

## O que depende do dono

> **18/12/2026:** o dono delegou as decisões pendentes no responsável, com um princípio: uma app simples para pessoas normais, com tudo o resto nas opções avançadas. As decisões F1–F6 estão em [`DECISOES.md`](reports/DECISOES.md) §F e aqui marcadas `[x]`.
>
> **Dono ausente (16/12/2026), com tudo autorizado.** Enquanto não voltar, cada linha abaixo segue a recomendação de [`DECISOES.md`](reports/DECISOES.md) ou o valor por defeito escrito na última coluna, e a escolha fica registada em [`track.md`](../track.md). As exceções são R11, que não avança sem a equipa-piloto, e o que `goal.md` manda sempre perguntar (publicar uma versão, apagar dados do dono, reescrever histórico, custos novos).

| O quê | Bloqueia | Estado ou valor por defeito |
|---|---|---|
| Fundir o PR #15 (relatórios) e o PR #16 (OpenSpec) | R1 | `[x]` |
| Acabar as medições dos modelos locais (A8) | `R5.1` | `[x]` |
| Rever os nomes dos campos do envelope v1 | `R1.6`, logo R2 | Enquanto o dono não responde: revejo eu numa alteração OpenSpec à parte e sigo |
| Testar "Artefactos" e "Receita de dados" com três pessoas não técnicas (B7) | `R2.12`; `R9.7` | Enquanto o dono não responde: ficam os nomes recomendados; mudar é só tradução |
| Decidir a duração de R2 ou o que desliza para R3/R4 | R2 | Enquanto o dono não responde: R2 completa, sem cortes; não há data marcada |
| Decidir o que fazer com "N variantes", dado que a arena é apagada (A3) | `R3.10`, `R8.2` | Enquanto o dono não responde: "N variantes" passa a N tarefas de código em paralelo, sem a arena |
| Teste cego de português europeu dos modelos (C4) | `R5.1`, `R5.4` | **Feito a 17/12/2026, por avaliação automática** (o dono delegou): Equilibrado = Gemma 4 12B, Qwen3.5-9B como alternativa; ver `docs/modelos-locais-medicoes.md` |
| Dar fase a F2 e F3 do relatório 07 (snapshots C10, lista de domínios C8, Docker completo) | Depois de R6 | Enquanto o dono não responde: ficam fora de R0–R12; registadas como trabalho futuro |
| Testar a voz com microfone e altifalantes | `R7.8`, fecho de R7 | Enquanto o dono não responde: testes com ficheiros de áudio; R7 fecha com "falta teste com microfone" |
| B4: confirmar que Quadro branco e 3D ficam em R8, ou subi-los | Ordem de `R8.20` e `R8.21` | assumido R8 |
| Confirmar a licença do OpenSCAD (E3; pode ser feito por quem implementa) | `R8.21` | Faço eu ao chegar a `R8.21` |
| Confirmar as condições de uso da DGEG e das outras fontes públicas (E1, C21) | `R9.10` | Enquanto o dono não responde: as receitas de exemplo usam fontes com licença aberta explícita |
| Parecer jurídico sobre partilhar cópias de páginas de terceiros (E2) | `R10.3` | Enquanto o dono não responde: a equipa partilha só a referência e o hash, não a cópia |
| Arranjar a equipa-piloto de 3 a 5 pessoas, por quatro semanas | R11 | `[ ]` |
| Decidir a licença do servidor: GPL-3.0 ou AGPL-3.0 (C17) | R11 | `[ ]` |
| Revogar a chave antiga da Google e fechar os alertas de segredos (D1) | Nenhuma fase; fazer já | `[x]` feito a 17/12 (`DECISOES.md`) |
| Nome do agente de código nativo ("Cortex Code" já é da Snowflake no registo ACP) | `R3.16` | `[x]` decidido a 18/12 (F6): "Cortex", como a app já mostra |
| Autorizar custos novos (modelos na cloud para testes, serviços pagos) | Quando surgir | — |
| Publicar uma versão da app | Quando surgir; rever antes "sem migrações" | — |
| A beta pública `v0.6.0-beta.3` e o seu canal de atualizações contra a regra "sem migrações": retirar o canal ou fixar a versão a partir da qual há migrações (auditoria F2) | A primeira versão pública; quem já instalou a beta | `[x]` decidido a 18/12 (F2): versão de teste, sem migração; a v1 é a primeira migrada; nada novo no canal `updater` antes dela; o aviso nas notas da beta fica com o responsável |
| Voltar a exigir o CI verde para fundir (auditoria, recomendação 2; muda a regra de autonomia n.º 1) | Todas as fusões | `[x]` decidido a 18/12 (F3): cada fusão espera por Rust, Webview, macOS e Windows |
| Definir a "versão pessoal 1": lista fechada do que entra e do que fica de fora (auditoria F1) | Ordem de R6 a R12 | `[x]` decidido a 18/12 (F4): [`versao-pessoal-1.md`](versao-pessoal-1.md) |
| Decider Flash como Decisor por defeito (acertou 57 de 68 na R5.13, contra 52 do modelo local; mais 3,8 GB de RAM) | R5.11, R5.13 | `[x]` decidido a 18/12 (F1): não; fica o defeito leve; opção avançada em R5.16, depois da v1 |
| Reescrever o histórico do git (o nome do gateway em 2 commits antigos) | Só se o repositório for promovido | `[x]` decidido a 18/12 (F5): não se reescreve; o anfitrião não é segredo e nunca entrou uma chave; fica a verificação de privacidade do diff antes de fundir |
| O nome "Cortex" | Nome público da app | `[ ]` |
| Certificados para assinar o programa no macOS (Apple Developer ID) e no Windows (custo novo) | Bloqueio 5 da versão pessoal 1 | `[ ]` enquanto o dono não responde: as atualizações continuam assinadas e a página de transferência explica o primeiro arranque |
| Extensões: a caixa de areia e as extensões ficam no núcleo, só a aprendizagem sozinha fica atrás da *feature* `self-improvement` (muda o âmbito de A4 e da R8.5) (Q-X1, [`extensoes.md`](extensoes.md) §2) | X1, R8.5 | `[ ]` enquanto o dono não responde: sim |
| Extensões: catálogo curado, mais tarde (Q-X2); Python como língua (Q-X3) | X10, X9 | `[ ]` enquanto o dono não responde: não; só o ficheiro assinado e o JavaScript, com Rust por modelo |
| Mudar o cânone e o `goal.md` depois da v1: nomes dos modelos fora do cânone, o agente corre no computador por defeito com a máquina como opção avançada, voz simples antes da voz em contínuo, R12 fora do roteiro ativo, durações corrigidas (Q-A1–Q-A3, [`roadmap-agentes.md`](roadmap-agentes.md) §2) | Alteração do cânone depois da v1 | `[ ]` enquanto o dono não responde: sim, numa alteração própria depois da v1 |

---

## Registo de progresso

| Data | Pacote | O que mudou | PR |
|---|---|---|---|
| 2026-12-16 | R0 (12 pacotes) | Correções rápidas; testada na app | #17 |
| 2026-12-16 | R1.4 | Permissões por sessão; teste manual na app por fazer | #27 |
| 2026-12-16 | R1.5 | Edições pontuais nos canvas; testada na app | #28 |
| 2026-12-16 | R1.1 | Medições de base; metas para R1.2 e R1.3 | #32 |
| 2026-12-16 | R1.7 | Diagramas sem Internet; apps sem rede | #34 |
| 2026-12-16 | R1.8 | Registo das páginas lidas | #35 |
| 2026-12-16 | R1.3 | Streaming incremental; metas cumpridas | #37 |
| 2026-12-16 | R2.4 | Perfis de modelo | #38 |
| 2026-12-16 | R2.11 | Armazém de artefactos cifrado | #39 |
| 2026-12-16 | R2.5 | Lista completa de modelos | #41 |
| 2026-12-16 | R2.1 | Esquema das definições | #42 |
| 2026-12-16 | R2.13 | Cabeçalho comum dos artefactos; Aceitar e Desfazer | #43 |
| 2026-12-16 | R2.9 | Boas-vindas em 4 passos | #44 |
| 2026-12-16 | R2.15 | Exportar para Word e PDF | #47 |
| 2026-12-16 | R2.2 | Definições em Básico e Avançado | #49 |
| 2026-12-16 | R2.14 | Editor de documentos (Tiptap) | #50 |
| 2026-12-16 | R1.2 | Cache do estado do turno; **R1 completa** | #52 |
| 2026-12-16 | R2.8 | Centro Ligações | #53 |
| 2026-12-16 | R2.3 | Modo simples no chat | #54 |
| 2026-12-16 | R2.16 | Apresentações | #55 |
| 2026-12-16 | R1.6 | Envelope v1: especificação e crate `cortex-artifacts` | #18, #30 |
| 2026-12-16 | R3 (12 pacotes) | Pilar Código: tarefas com worktree, ambiente, pontos de restauro, revisão, PR/CI/merge/limpeza, quadro, agentes externos, artefactos da tarefa; jornada e2e `code` passa 12/12 na app real; **R3 completa** | #69–#83 |
| 2026-12-16 | R4 (8 pacotes) | Pilar Projetos: página do projeto, cartões por chat, caderno, registo de decisões com retirada, pesquisa com citações, ficheiros e cópia em claro, importação Office e modelos, Biblioteca por projeto; jornada e2e `projects` passa 13/13; caso "decisão noutro chat" verificado na app; **R4 completa**. Fora do plano: galeria com miniaturas (#88), listas nativas no tema escuro (#91) | #86–#95 |
| 2026-12-17 | R5 (9 pacotes; R5.1 fica `[~]` até ao teste cego C4) | Modelos locais e o Decisor: `llama-server` gerido pela app, deteção do dispositivo e teste inicial, tabela hardware → modelos com ficheiros fixados, gestor da placa, harrier e reranker, Decisor com encaminhamento Automático, risco nas aprovações, classificação dos artefactos; verificado na app real (o 0.8B descarregado respondeu num computador simulado de 4 GB; artefacto confidencial deixado de fora de um pedido à cloud); **R5 completa** | #98–#100, #103–#106, #109, #111 |
| 2026-12-17 | R8.1, R8.4, R8.8, R8.13 | Orbe e fundos WebGL e emoji Fluent fora; restos do Lumo; vídeo e animações atrás de `media-extra`; feeds RSS/Atom com OPML (verificado na app) | #102, #101, #108, #107 |
| 2026-12-17 | R6.1 | Crate `cortex-machines` e a Ligação "Podman / Docker" (verificada na app: "Podman 6.2.1 · Pronto") | #110 |
| 2026-12-17 | Auditoria de alinhamento | Estado posto em dia (R6.2, R6.3, R6.7, R6.9, R6.10, R8.3, R8.7, R8.11, R8.25 fundidos); R1.4 volta a `[~]` até ao teste na app; novos pacotes R5.11 (Laya), R5.12 (`llama-server` nos pacotes, B6), R6.11 (registo auditável), R6.12 (lista de domínios, C8), R6.13 (snapshots, C10), R7.0 (troca do `tts-1`, A2); R8 partida em R8a e R8b | este PR |
| 2026-12-17 | Pedidos do dono: agentes externos e OCR | Novos pacotes R3.13–R3.16 (agentes externos por ACP, catálogo do registo, fornecedor por agente, nome do agente nativo), R6.14–R6.17 (governo dos agentes externos; ligar e migrar assistentes como extensões desligadas por defeito) e R9.11–R9.15 (OCR local com LightOnOCR, PDFs digitalizados, citações por página, extração de campos, ensaio mLateOn) | este PR |
| 2026-12-17 | Decisão do dono: primeiro o pessoal | O foco fica no agente pessoal local, que ajuda a gerir os projetos do dia a dia. O servidor (R10, R11) fica para depois de o pessoal estar estável; a visão do dono fica registada em `DECISOES.md`. Novos pacotes R6.18–R6.21, inspirados no Raycast | este PR |
| 2026-12-17 | R5.1 (C4), R6.4, R6.5, R6.6, R6.8, R6.11, R7.0, R8.12 e correções | A máquina do agente: o agente usa o computador só dentro dela, o ecrã ao vivo (só ver), assumir e devolver o controlo com pausa antes de ações irreversíveis; resultados das execuções como artefactos com versões; registo auditável cifrado com cadeia de hashes; voz por defeito trocada do `tts-1`; Equilibrado = Gemma 4 12B depois do teste cego C4; Home Assistant, Gitea e Forgejo no catálogo; aviso GPL; modelos de imagem e ditado retirados trocados; leitura de imagens no Privado; avisos do Windows | #123–#126, #128–#130, #132–#136 |
| 2026-12-18 | R2.20, R2.21, R3.17, R5.11, R6.12, R6.13, R6.18, R6.19, R6.21, R6.22, R6.23, R8.2 | Fundidos: aprovação pelo mensageiro (#138), regras das agendas com pausa para aprovação (#139), polimento da interface dos agentes, fora do plano (#140), mercado, arena, widget web e Hex apagados (#141), lista Atividade "Precisa de ti / A trabalhar / Terminado" (#142), rede das máquinas por lista de domínios com proxy (#143), Laya como opção avançada do Decisor (#144), correções rápidas da auditoria UX (#145), ecrã "Hoje" (#146), confiança nas execuções sem supervisão (#147), testes no worktree da tarefa (#148), ícones Phosphor (#149), pontos de restauro do disco das máquinas (#150). Decisões do dono: primeiro o pessoal; ícones Phosphor e não Heroicons, pela cobertura (94 de 94 contra 77 de 94) e pelo estado preenchido; vidro que desfoca sempre, opaco onde o motor não desfoca; Laya opcional, com o modelo local por defeito. Em R6 falta R6.14–R6.17 (opcionais) e R6.20 | #138–#150 |
| 2026-12-18 | R2.22, R4.9, R5.13, R5.14, R5.15, R9.16; auditoria independente | Fundidos: tarefas e próximo passo nos projetos (#152), paleta Ctrl+K e Esc para parar uma resposta (#154), Qdrant e bibliotecas confidenciais no Privado (#155), autoteste de recuperação (#156), medição justa do Decisor com casos de outro autor (#157), inventário das saídas de rede, mini-apps sem CDN, atualizações só por escolha e Privado com porta única (#158, #159); o #153 pôs o CI do `master` verde outra vez nos três sistemas. Auditoria independente (só leitura): produto no caminho certo, processo a fundir mais depressa do que verifica; das 8 linhas "feito" confrontadas, R0.8 e R6.23 não se confirmaram (voltam a `[~]`), R1.4 estava incoerente com a fase, R4.9 e D1 desatualizados, R6.11 com o caminho errado; trilhos T1–T7 marcados pela primeira vez. Decisões do dono por tomar: a beta pública e as migrações, o CI antes de fundir, a "versão pessoal 1", o histórico do git, o nome "Cortex" e o Decider Flash como Decisor por defeito. 108 de 187 linhas feitas | #152–#159 |
| 2026-12-18 | `today-and-privado` (auditoria de 18/12: M1, C9, C10, M4, M7) | O Hoje mostra as tarefas por fazer (primeiro as de hoje e as atrasadas), quantas tarefas tem cada projeto ativo e uma secção "Amanhã" com rotinas e tarefas de amanhã; com o Privado ligado, o compositor diz que modelo local responde ou "Sem modelo local" com a transferência; desligar o Privado já não envia (opção avançada para "Desligar e enviar para …"); um pedido leva só as ferramentas principais e carrega as outras quando precisa (opção avançada para enviar todas); sugestões de rotinas por perfil, a pessoal com resumo da manhã, contas e prazos, planear a semana, tempo e leitura | #163 |
| 2026-12-18 | Decisões F1–F6 e versão pessoal 1 | O dono delegou as decisões pendentes, com o princípio "simples para pessoas normais, tudo o resto nas opções avançadas". Decidido: o Decider Flash não é o defeito (R5.16, opção avançada, depois da v1); a beta `v0.6.0-beta.3` é de teste, sem migração, e nada novo no canal `updater` até à v1; o CI passa antes de cada fusão; não se reescreve o histórico do git; o agente de código nativo chama-se "Cortex" (já era o nome mostrado; a R3.16 deixa de estar bloqueada). Escrita a [versão pessoal 1](versao-pessoal-1.md), com os pacotes novos V1.1–V1.4. Fundido antes: `today-and-privado` (#163). Saiu a linha repetida da R0.8; a R0 fica `[x]`. 110 de 192 linhas feitas | este PR |
| 2026-12-18 | R1.4 teste na app; **R1 completa** | Duas tarefas de código em repositórios diferentes: a tarefa A não lê nem lista a pasta da B; o `run` em sandbox (bubblewrap) recusa escrever na B, no repositório e na pasta pessoal; "Permitir sempre" na A fica só na A e as definições globais não mudam. Falha encontrada e corrigida: o `terminal_start` de uma tarefa corria no computador e, em "Faz tudo", podia escrever no worktree de outra tarefa sem perguntar; agora pergunta sempre e diz porquê, e uma execução agendada nunca o arranca. Testes de integração sem modelo para as quatro propriedades. Novo pacote R3.18 | este PR |
| 2026-12-18 | V1.1 `e2e-in-ci` | As jornadas correm no CI (job "User journeys", Linux), contra um modelo de teste local compatível com OpenAI (`mock_model.py`: sem rede nem custo) e um porta-chaves só da corrida. Duas jornadas novas cobrem a v1: `first-run` (boas-vindas sem jargão, local ou serviço, a chave verificada, o primeiro chat respondido) e `everyday` (o Privado não envia nada e a mensagem espera, a tarefa de um projeto no Hoje, uma rotina que falha diz que falhou, um documento abre na Biblioteca). `projects` estava desatualizada (separador Tarefas) e foi corrigida. Encontrado e corrigido: as boas-vindas apagavam o endereço do serviço ao guardar a chave, e o chat ia para outro sítio. Uma jornada partida de propósito faz falhar a corrida; as quatro passam em cerca de 80 s depois da compilação. Falta ver a primeira corrida no GitHub. 111 de 192 linhas feitas | #167 |
| 2026-12-18 | R3.18 `sandboxed-background` | Numa tarefa de código, os comandos em segundo plano do modelo correm na sandbox bubblewrap da tarefa (só o worktree pode mudar, sem pasta pessoal nem rede) com a mesma aprovação do `run`: um sim vale para os comandos seguintes da tarefa, e "Permitir sempre" fica guardado na tarefa. Opção avançada "Comandos em segundo plano nas tarefas de código: neste computador", que pergunta sempre e já não mostra "Permitir sempre". Com a Shell desligada (o defeito num perfil novo), a tarefa tem o `run` em sandbox; a Shell fica a querer dizer "comandos neste computador". As permissões nas Definições têm nomes humanos em 5 línguas; o selo "Falhou" e o estado no painel Terminal traduzidos. Testado na app com `local/mistral-5-nano`: o servidor em segundo plano corre na sandbox, a escrita fora do worktree falha e dentro funciona, e "Permitir sempre" dispensa o cartão seguinte. Fica de fora a porta do servidor de desenvolvimento | #170 |
| 2026-12-18 | Desenho das extensões e roteiro dos agentes | Escritos [`extensoes.md`](extensoes.md) (extensões assinadas sobre a caixa de areia WASM: ferramentas, widget declarativo, painel em `iframe`, armazenamento, gatilhos por rotinas, WIT versionado; partilha só por ficheiro assinado, sem catálogo nem atualização remota, como pede a R8.2) e [`roadmap-agentes.md`](roadmap-agentes.md) (releitura crítica da visão e o que mudar; agentes mais capazes medidos com um conjunto de avaliação e o dogfood). Novas fases R13 (12 pacotes) e X (11), todas depois da v1; três perguntas ao dono. Só documentação | este PR |
| 2026-12-18 | Desenho das execuções partilhadas | Escrito [`execucoes-partilhadas.md`](execucoes-partilhadas.md): o que corre fora da janela (`-p`, chat do terminal, código sem janela, avaliações, agentes externos) escreve num registo de ficheiros em `chat/live-runs/`, que a app lê ao vivo e pelo qual comanda (parar, indicações, aprovações com a primeira resposta a ganhar); Claude Code por *hooks* (acompanhar e aprovar) ou pela transcrição (só acompanhar). Encontrada uma falha: a app, ao abrir, apaga a conversa temporária de um `-p` a meio. Novos pacotes R6.24, R6.25 (podem entrar antes da v1, só de leitura) e R13.13–R13.18 | este PR |
| 2026-12-18 | W1 `answer-widgets-core` | Ferramenta `show` com gráfico, temporizador, relógio, contagem decrescente e números-chave, desenhados pela app na resposta (SVG, sem `iframe`), nos dois temas e no vidro, com texto para o leitor de ecrã, o Copiar e a exportação; o modelo lê uma linha; o chat guarda o estado do temporizador sem mudar o formato; definição avançada para desligar. Custo: +203 tokens por pedido, 0 desligado; o prompt de sistema não muda. Testado com claude-haiku-5-5 | — |
| 2026-12-19 | Visão do arnês Córtex | Escrito [`cortex-arnes.md`](cortex-arnes.md): o arnês mexe 20 pontos num modelo na tabela pública; o Cortex passou de 60% para 83% no piloto do Terminal-Bench (Pi + Oppi 77%) e resolve as 10 tarefas pelo menos uma vez em 3 tentativas. Camadas do Córtex, alavancas por ganho, limites que não mudam. Novos pacotes R13.19–R13.24 | este PR |
| 2026-12-19 | R2.23 `version-in-titlebar` | A barra de título mostra a versão do Cortex. Nas compilações de desenvolvimento com Git, acrescenta a revisão curta e um asterisco se houver alterações locais. Em «Sobre o Cortex» podes selecionar e copiar o mesmo texto. | #184 |
| 2026-12-19 | R6.28 | Cada instalação marca as imagens que constrói no Podman e só apaga as suas imagens antigas. Ficam a imagem atual, as de outras instalações e as que não têm marca. | #184 |
| 2026-12-19 | V1.4 `v1-walkthrough` | Feito o [percurso](v1-percurso.md) em perfis novos com modelos de teste. Aos dois guiões da V1.1 juntou-se `local-day`: o Privado mostra quem responde, o chat local recebe resposta e as quatro secções das Definições abrem sem opções avançadas. Corrigido o caminho para Modelo e simplificada a criação de rotinas. Atualizado o `changelog.md` e escritas as [notas da versão](notas-v1.md), com o aviso sobre os dados da beta | #184 |
| 2026-12-19 | R5.17 — Modelos sem janela | A aplicação passa a localizar os modelos embutidos antes de executar os comandos sem janela. Em Linux, o teste de `-p` com o Privado ligado confirmou a resposta de um `llama-server` simulado, sem descarregar pesos | #184 |
| 2026-12-19 | R3.20 `code-sandbox-dev-tools` | As tarefas sem janela passam a ter um ramo `cortex/…`. Em Linux, a sandbox bubblewrap dá acesso só de leitura às ferramentas e à cache do Cargo; os comandos em primeiro plano podem fazer commits apenas no ramo da tarefa. A cópia de dependências para o worktree pode desligar-se em Avançado, por repositório. Testes com Git e Cargo sem rede | #185 |
| 2026-12-19 | R3.20 `code-sandbox-dev-tools` | Após a revisão de segurança, cada comando em primeiro plano usa um repositório Git temporário. O Cortex verifica os objetos e o histórico antes de atualizar o ramo da tarefa e recria o índice. Respeita as exclusões pessoais, deixa de copiar `target` e apaga o ramo das tarefas sem janela, salvo com `--keep` | #185 |
| 2026-12-19 | R3.20 `code-sandbox-dev-tools` | Após a segunda revisão de segurança, o Cortex usa os atributos Git da base, recusa alterações a submódulos e a `.gitattributes` e impede a entrada de ficheiros gerados ou ignorados no ramo da tarefa. Para os comandos em segundo plano antes da revisão e do commit e limita o espaço do Git temporário na cache da aplicação | #185 |
| 2026-12-19 | R3.20 `code-sandbox-dev-tools` | Na terceira revisão, o ramo da tarefa só pode avançar. A lista de alterações preserva os nomes dos ficheiros e mostra os erros do Git. Consultá-la mantém os comandos em execução; antes de um commit, PR, push ou merge, o Cortex espera até dez segundos que parem. O restauro de partes de ficheiros usa um índice temporário. A CI exige testes com bubblewrap | #185 |
| 2026-12-19 | W1 `answer-widgets-core` | Só os temporizadores confirmados podem tocar. Os controlos ficam disponíveis logo que o chat guarda o widget, mesmo que a resposta continue. A pausa mantém-se ao reabrir o chat, sem afetar outras conversas com o mesmo identificador de chamada. Se não for possível guardar a alteração, a app avisa. | #175 |
| 2026-12-19 | W1 `answer-widgets-core` | Se o ficheiro da conversa estiver danificado, a app recupera-o ao guardar a cópia em memória. Ao refazer uma resposta, um novo temporizador já não herda a pausa nem a hora de início de uma chamada removida. A app guarda as alterações sem bloquear a janela e liberta o estado dos widgets que saem da página. | #175 |
| 2026-12-19 | W1 `answer-widgets-core` | Ramo atualizado com as alterações de `master`. A opção dos widgets mantém-se no Perfil, com as secções das definições em `schema/types.rs`. A jornada `everyday` continua a verificar o gráfico ao reabrir o chat. | #175 |
| 2026-12-19 | R6.20 `run-outputs-bar` | Na página do agente, cada conversa mostra onde começou a execução, com que modelo e com que esforço. Os dados que não ficaram registados não aparecem. A partir do quinto resultado, podes ver os restantes na mesma linha, também com o teclado. | #188 |
| 2026-12-19 | R3.24 `worker-conversation-id` | Cada subagente do `delegate` falhava sem dar nenhum passo, porque o id da sua conversa temporária tinha 76 caracteres e o arquivo só aceita 64. O id passa a ser curto e a apontar para o chat de origem, a quem pertencem os artefactos do subagente | #192 |
| 2026-12-19 | R3.26 `sandbox-cargo-home` | Dentro da caixa de areia, as tarefas de código encontram o Rust instalado noutra pasta através de `CARGO_HOME` e `RUSTUP_HOME`. | #194 |
| 2026-12-19 | R13.4a `turn-limit-continue` | Primeira parte da R13.4. O limite de custo por omissão fica em 2 dólares por turno, agora com o preço certo e «Continuar». A conta inclui os subagentes e as leituras da cache. Ao atingir um limite, a tarefa fica em «Precisa de ti» e mostra «Continuar» ou, se esgotaste o orçamento mensal, a ligação ao agente. | #195 |
| 2026-12-19 | R3.25 `long-answers-reach-model` | Uma resposta de cerca de 9000 caracteres a uma pergunta do `ask_user` chegava cortada ao modelo depois de outras ferramentas correrem, com uma nota a pedir `read_tool_output` para um id que nunca foi guardado. A resposta da pessoa passa a ir sempre inteira, como uma mensagem, e o campo de resposta guarda as quebras de linha | #196 |
| 2026-12-19 | R3.22 `key-aware-overlap` | O painel Alterações deixa de avisar quando duas tarefas acrescentam traduções ou entradas de catálogo independentes. Mantém o aviso se houver alterações incompatíveis na mesma chave, se não conseguir ler o JSON ou se o ficheiro for de outro tipo. | #197 |
| 2026-12-19 | R13.4c `shared-turn-budget` | Os subagentes do `delegate` partilham o que resta ao turno, em dinheiro e tempo, e cada chamada deles soma logo ao total do pai, que se vê a crescer. Sem saldo, nenhuma chamada começa, nem o resumo: o turno acaba com uma resposta fixa, o aviso do limite e «Continuar». Há um aviso aos 80% do teto, e o aviso do limite mostra o gasto real quando passa do teto | #198 |
| 2026-12-19 | R3.28 `quiet-after-limit` | Quando um turno atinge o limite de custo, de tempo ou de passos ou esgota o orçamento mensal, a app deixa de pedir sugestões ao modelo. As mensagens ficam na fila até decidires enviá-las. | #199 |
| 2026-12-19 | R3.27 `sandboxed-background-auto` | Os subagentes herdavam a pasta da tarefa, mas usavam sempre «Perguntar». Passam a herdar o modo e o âmbito da tarefa. Em «Automático», iniciar um comando em segundo plano na caixa de areia dispensa o cartão, salvo se pedir rede ou for difícil de desfazer. Fora da caixa de areia continua a ser necessária autorização. | #200 |
| 2026-12-19 | R3.27 `sandboxed-background-auto` | Os subagentes herdavam a pasta da tarefa, mas usavam sempre «Perguntar». Passam a herdar o modo e o âmbito da tarefa. Em «Automático», iniciar um comando em segundo plano na caixa de areia dispensa o cartão, salvo se pedir rede ou for difícil de desfazer. Fora da caixa de areia continua a ser necessária autorização. Os comandos que um subagente inicia aparecem no Terminal da tarefa e param quando ele termina. | #200 |
| 2026-12-19 | R13.7a `verified-outcome` | Uma resposta vazia, um mero anúncio, uma chamada de ferramenta escrita como texto ou testes que falharam depois de alterar código deixam a tarefa em «Precisa de ti». Código alterado sem testes fica «Para rever», com a nota «Não foi executado nenhum teste»; documentação e configuração não precisam de testes. Fechos como «Diz-me se precisares de mais alguma coisa» e JSON que não nomeia uma ferramenta não contam como anúncio nem como chamada. Uma consulta pode terminar sem alterações. A rotina e o relatório do agente indicam o que falta. No modo `-p`, sai com 4 nos casos que precisam de ti e com 0 (`untested`) quando só faltam testes. | #201 |
| 2026-12-19 | R3.20b `scoped-task-git` | A R3.20 já cobria o Git da tarefa. Novos testes com bubblewrap provam que um comando vê o estado e as diferenças só da sua tarefa e repõe só a ordenação indevida ou um ficheiro inteiro. A edição anterior, o outro ramo e o checkout principal ficam intactos. Caminhos exteriores e o Git do anfitrião ficam fora de alcance. | #202 |
| 2026-12-19 | R8.9b `registry-reads-manifest` | O registo lê no manifesto do armazém o número de versões de cada ferramenta e competência, o identificador da versão atual e o respetivo hash. Os valores coincidem depois de editar, promover, restaurar e reabrir, mesmo quando é preciso reconstruir o índice. | #204 |
| 2026-12-19 | R2.28, R4.11, R6.31 `ux-organisation-design` | `[x]` Análise e propostas OpenSpec: o chat continua à vista quando o associas a um projeto, o resumo reúne tarefas, código e agentes e o Hoje permite procurar trabalho por dia. Os três pacotes aguardam implementação e prova na aplicação. | #207 |
| 2026-12-19 | R3.30 `dogfood-fixes-1219` | A conversa abre antes de atualizar a lista, mesmo com a tarefa na fila. Os estados dos subagentes aparecem na língua da interface. O Cargo compila na cache da tarefa e «Alterações» omite os resultados da compilação sem esconder edições em ficheiros versionados. O OpenSpec vem com as dependências de desenvolvimento e valida sem rede. | #208 |
| 2026-12-19 | R13.32 `keep-going-by-default` | Por predefinição, a tarefa avisa aos 200 passos e aos 2 dólares e continua, sem limite de tempo. O aviso repete-se a cada múltiplo. Ao fim de cinco chamadas iguais seguidas, o assistente recebe uma indicação para mudar de abordagem. O turno para, no máximo, ao atingir cinco vezes o limite de passos ou 1000 passos. Nas opções avançadas podes escolher «Parar e perguntar». As rotinas e os orçamentos mensais e partilhados mantêm a paragem. | #209 |
| 2026-12-19 | R4.5b `open-project-source` | Ao clicares numa citação, o projeto abre e destaca a decisão ou a secção do caderno. Se a fonte desapareceu ou há mais de uma com o mesmo título, a app avisa-te sem abrir outra. Quando retiras a partilha de um chat, a pesquisa e o contexto dos outros chats deixam logo de usar o que veio dele. | #210 |
| 2026-12-19 | R8.1b `restore-visual-shaders` | O orbe de vidro volta a reagir à voz e às ações. Em Aparência, «Fundo animado» ativa a Nebulosa. O fundo para quando a janela fica oculta ou perde o foco. Mantêm-se os restantes cortes de R8.1. | #211 |
| 2026-12-19 | R3.13 `acp-client-v1-complete` | O Cortex reconhece sete agentes ACP e pede o início de sessão quando o agente o exige. A tarefa mostra os passos do plano e as diferenças nos ficheiros. «Permitir sempre» fica guardado para a mesma ação do agente nesta conversa e pode ser revogado em Privacidade. | #212 |
| 2026-12-19 | R2.29 `owner-ux-fixes-1219` | A sugestão de Ligações aparece no máximo uma vez. Já podes arrastar conversas, itens afixados e projetos na barra lateral e escolher o ícone e a cor do projeto. Código mostra o projeto quando a pasta coincide com uma fonte única; caso contrário, usa o nome do repositório remoto ou da pasta. | #213 |
| 2026-12-19 | R2.29 `owner-ux-fixes-1219` | Podes mudar a ordem dos botões de navegação da barra lateral por arrasto ou com Alt+↑/↓, dentro de cada grupo. A ordem fica guardada neste dispositivo. Para voltar à ordem inicial dos dois grupos, clica num botão com o botão direito do rato e escolhe «Repor ordem». | #213 |
| 2026-12-19 | R7.12 `speech-model-choice` | Com `local-models`, podes comparar Whisper, Parakeet e Qwen3-ASR com uma frase gravada em memória e escolher o modelo para o ditado e a conversa por voz. Falta medir a aceleração no portátil de referência. | #214 |
| 2026-12-19 | R4.10 `project-code-repository` | Na página do projeto, podes escolher um repositório já adicionado em Código e abrir o respetivo quadro. O projeto guarda a escolha sem ganhar acesso aos ficheiros. Escolher «Nenhum» desfaz a ligação e mantém os ficheiros e as tarefas dos dois lados. | #215 |
| 2026-12-20 | R6.27b `machine-tool-boundary` | O assistente e a página do agente explicam por que razão a Web e os Ficheiros do anfitrião ficam indisponíveis quando o agente tem máquina própria. O agente usa o navegador e os ficheiros da máquina através do ecrã. Mesmo depois de reiniciar a aplicação, as ferramentas do anfitrião não dão acesso a um ficheiro local nem a um domínio recusado. | #216 |
| 2026-12-20 | R7.1 `voice-sentence-streaming` | A conversa por voz lê cada frase assim que fica pronta e regista o tempo até ao primeiro som. Ao usar ferramentas, mostra «A agir» e avisa uma vez por turno. A pausa predefinida passa para 700 ms. Após três segundos sem sinal, podes escolher outro microfone. | #217 |
| 2026-12-20 | R3.29 `task-status-follows-repo` | Ao abrir o quadro ou a lista, a aplicação verifica se o trabalho já chegou ao ramo predefinido, mesmo por outro ramo, por squash ou por rebase. A tarefa passa de «Para rever» a «Integrada», com data e commit abreviado. Se o ramo desaparecer ou o pedido de integração for fechado sem integração, fica «Fechada». As tarefas arquivadas mantêm o estado. | #218 |
| 2026-12-20 | R2.28 `chat-organisation` | Ao associares um chat a um projeto, continuas a encontrá-lo em Chat. Podes filtrar por projeto e mover chats entre grupos pessoais com o rato ou o teclado, sem alterar a partilha. | #219 |
| 2026-12-20 | R7.14 `dictation-feedback` | O ditado mostra o nível do som e o texto provisório. Ao fim de três segundos de silêncio, podes escolher outro microfone. O Chat transfere e verifica o Whisper na primeira utilização e tenta a transcrição local se o fornecedor falhar. | #220 |
| 2026-12-20 | R7.14 `dictation-feedback` | O texto aparece no cursor e é corrigido à medida que falas, sem apagar frases repetidas. A forma de onda ocupa a barra da mensagem. Podes parar para rever o texto, enviar com Enter ou cancelar com Esc sem perder o que escreveste. | #220 |
| 2026-12-20 | R7.14 `dictation-feedback` | O ditado usa o modelo e o dispositivo escolhidos em R7.12. Se ainda não houver um modelo instalado, o Chat transfere o Whisper Turbo Q5 ou o Small Q5 conforme o computador, nas versões com `local-models`. | #220 |
| 2026-12-20 | R13.33 `loop-guard-v2` | O detetor avisa o modelo e regista o aviso. Se a repetição persistir, a tarefa para ao fim de 6 ações iguais, 18 passos em ciclo, 80 passos sem progresso ou 4 anúncios seguidos sem usar ferramentas. A conversa explica o motivo e permite retomar com «Continuar». | #221 |
| 2026-12-20 | R6.31 `home-activity-days` | No Hoje e em Atividade no projeto, podes escolher um dia, abrir um chat, uma tarefa, uma integração ou uma execução e voltar à data escolhida. O histórico é local, começa com a primeira atividade registada e guarda até 366 dias. | #222. Testes de datas e privacidade. Em Linux, a tarefa abre pelo teclado e Voltar repõe o foco no dia escolhido. |
| 2026-12-20 | R13.4e `harness-uplift-1` | O agente lê o ficheiro de uma vez e pode aplicar várias alterações numa chamada. Só os resultados das ferramentas contam para o corte em lote. Aos 75% da janela, o modelo pode condensar o turno (`--fold-at`). A revisão das alterações só corre com `--review`. Mantêm-se os avisos de orçamento, a paragem por repetição e a vigilância do espaço em disco. | #223 e #235 |
| 2026-12-20 | R13.4b `continue-turn` | Antes de continuares, vês os novos limites. O botão fica logo indisponível e mostra «A continuar…». Mesmo que carregues duas vezes ou uses duas janelas, o motor só retoma o turno uma vez por paragem. | #224. Testes de duplo clique, pedidos simultâneos, repetição tardia e saldo esgotado. |
| 2026-12-19 | R7.13 `local-speech-service` | `[~]` O ditado e o modo de voz podem usar um serviço local com autenticação. A transcrição conserva as frases repetidas. Falta confirmar a aceleração e a distribuição dos modelos. | medição de 19/12 |
| 2026-12-20 | R7.13 `local-speech-service` | O serviço respeita a escolha do modelo e do dispositivo de R7.12 e usa os ficheiros Whisper Q5 já instalados. O Parakeet e o Qwen3-ASR continuam a correr no Cortex. | este PR |
| 2026-12-20 | R7.13 `local-speech-service` | `[~]` O serviço usa placas gráficas integradas via Vulkan e indica o dispositivo escolhido. O ditado espera por um segundo de fala e evita repetir o fim da frase. Falta medir a latência em direto e confirmar a distribuição do executável. | ensaio de 20/12 |
| 2026-12-20 | R7.13 `local-speech-service` | `[~]` Ao terminar o ditado, o serviço ignora restos de áudio demasiado curtos ou silenciosos e evita repetir palavras semelhantes às últimas. O intervalo entre pré-visualizações tem em conta o tempo de transcrição. Falta repetir o ensaio com o modelo real. | novo ensaio de 20/12 |
| 2026-12-20 | R7.13 `local-speech-service` | `[~]` Em três ensaios seguidos com o modelo já carregado em Vulkan, o ditado conservou as cinco repetições, contou até dez e terminou sem acrescentar palavras. O serviço já não corta a última frase numa pausa de 120 ms. Em CPU, a transcrição continua atrasada. | gravação de 14,8 s |
| 2026-12-20 | R3.31 `owner-test-fixes` | O Chat usa o modo Automático por predefinição, resume o código nos pedidos de autorização e mostra os erros abaixo da saída do Bash. O primeiro pedido após uma saudação dá nome à conversa. A tradução preserva o texto do modelo. A aplicação procura tipos de letra com emojis a cores, identifica a notificação sonora e explica o erro 404 do fornecedor. | este PR |
| 2026-12-20 | R3.32 `owner-test-fixes` | O Chat usa o modo Automático por predefinição, resume o código nos pedidos de autorização e mostra os erros abaixo da saída do Bash. O primeiro pedido após uma saudação dá nome à conversa. A tradução preserva o texto do modelo. A aplicação procura tipos de letra com emojis a cores, identifica a notificação sonora e explica o erro 404 do fornecedor. | este PR |
| 2026-12-20 | R2.30 `settings-redesign` | Nas Definições, os botões ocupam a largura da coluna. Em Modelo, podes pedir a lista ao servidor compatível com OpenAI e assinalar os modelos a adicionar. Os servidores locais ficam à vista e os fornecedores externos ficam recolhidos. O catálogo mostra primeiro as recomendações e permite pesquisar. Um anel indica o progresso da transferência do Whisper. | Testes de seleção, pesquisa e progresso; temas claro e escuro em Linux. |
| 2026-12-20 | R4.11 `project-code-agents` | No Resumo, podes abrir os pedidos pendentes, as tarefas e os chats do projeto. Podes criar uma tarefa a partir de uma decisão, escolher o repositório e delegar o trabalho num agente do projeto. Se o ramo mudar depois da revisão, tens de rever a nova versão antes de a integrar. | Em curso |
| 2026-12-20 | R2.32 `chat-surface` | Vês os mesmos tokens no cabeçalho e nos detalhes. Se faltar o preço, podes defini-lo. Os chats aparecem por dia e podes anular a mudança de projeto. A pergunta fica acima da resposta. O assistente sabe em que sistema e idioma usas o Cortex. | Testes de consumo, menus, datas, apresentação e contexto do sistema. Revisão do tratamento por «tu». |
| 2026-12-20 | R8.30 / R8.31 `notes-vault-core` | Antecipámos as Notas (R8.18). O índice fica fora da pasta. Ao guardar, o Cortex altera apenas o trecho escolhido e devolve as duas versões se o ficheiro tiver mudado. | Testes com uma pasta temporária. |
| 2026-12-20 | R13.5 `memory-retrieval` | O Chat mantém até quatro factos presentes e procura outros quatro por palavras e vetores locais. Com `recall`, pode consultar os restantes. Quando corriges um facto, podes ver a versão anterior e a sua origem. A migração de `memories.json` guarda uma cópia antes de começar. | Testes com 500 memórias, isolamento e migração. |
| 2026-12-20 | R13.13 `live-runs-control` | Na Atividade podes parar e orientar execuções do terminal e pôr mensagens em fila no chat. Com `-p --ask`, recebes um aviso e podes responder na app ou no terminal. Só conta a primeira resposta válida. Sem resposta, a ação é recusada. | este ramo |
| 2026-12-20 | R3.33 `agents-routines-fixes` | Podes rever a tarefa que se repete, ligar o que falta e consultar os detalhes antes de aprovar. O Email preenche os servidores e a criação da máquina passa para Avançado. | Falta confirmar o ponto 19 do teste na app. |
| 2026-12-20 | R3.31 `code-simplify` | No Código, vês quantas tarefas precisam de ti, estão a correr, aguardam revisão ou terminaram. Podes abrir cada linha para consultar o ramo e a data. A escolha do worktree passa para Avançado. | este PR |
| 2026-12-20 | R3.34 `code-simplify` | No Código, vês quantas tarefas precisam de ti, estão a correr, aguardam revisão ou terminaram. Podes abrir cada linha para consultar o ramo e a data. A escolha do worktree passa para Avançado. | este PR |
| 2026-12-20 | R8.32 `vault-notes-page` | Na Biblioteca, podes abrir uma pasta do Obsidian ou criar um cofre. Usa Ctrl+O para procurar notas. Se o ficheiro mudar no disco, vês um aviso antes de guardar. | Testes do editor e de gravação numa pasta temporária. Falta confirmar no Obsidian. |
| 2026-12-20 | R3.35 `code-auto` | O modo Automático permite editar, testar e criar commits na pasta de Código, mesmo sem isolamento. Pede autorização para operações de risco e mostra as decisões automáticas na conversa. | Testes da política e da execução de ferramentas. |
| 2026-12-20 | R3.37 `dogfood-fixes-3` | Podes confirmar uma pasta no arranque, criar tarefas a partir de um worktree ligado e adicionar um repositório no projeto. O Código abre na página inicial e podes pedir as verificações no menu da tarefa. | Testes com Git, subagentes e navegação. |
| 2026-12-20 | R7.15 `dictation-v3` | O microfone indica quando o modelo está pronto e em que dispositivo. As palavras provisórias aparecem a esbatido e cada pausa fixa a frase. Podes manter o modelo carregado ou libertá-lo após dez minutos de inatividade. Faltam medições com voz real. |
| 2026-12-20 | R7.15 `dictation-v3` | O ditado por frases mantém o serviço de voz local opcional. Se o serviço falhar, o Cortex usa a gravação completa. O envio aguarda o texto final. |
| 2026-12-20 | R5.18 `harness-no-giveup` | Na aplicação e no terminal, o Código identifica o ramo de base sem presumir que existe `main`. Se a tarefa terminar sem alterações nem justificação, pede uma única vez que se retome o trabalho. Lê ficheiros por páginas e conserva o início e o fim das saídas longas. | neste ramo |
| 2026-12-20 | R8.33 / R8.34 `vault-panels` | Nas Notas, podes seguir menções, saltar para um título, editar propriedades e filtrar por etiqueta. A nota de hoje usa a pasta, a data e o modelo que escolheste no Obsidian. | Testes de edição de uma só linha de YAML, de datas e de criação numa pasta temporária. |
| 2026-12-20 | R2.30 `ui-polish` | Podes criar um projeto ao associar um chat, criar agentes no projeto ou associá-los a vários projetos. Voltar de Avançado conserva o texto e a descrição sugere ferramentas. A Atividade mostra o dia fora da grelha do calendário. | Testes do nome, do rascunho e das sugestões. Verificação no WebKit nos temas claro e escuro. Vários repositórios em R4.11. |
| 2026-12-20 | R2.31 `ui-polish` | Podes criar um projeto ao associar um chat, criar agentes no projeto ou associá-los a vários projetos. Voltar de Avançado conserva o texto e a descrição sugere ferramentas. A Atividade mostra o dia fora da grelha do calendário. | Testes do nome, do rascunho e das sugestões. Verificação no WebKit nos temas claro e escuro. Vários repositórios em R4.11. |
| 2026-12-20 | R2.31 `ui-polish` | Os projetos criados no Chat ou em Projetos começam sem repositórios nem agentes atribuídos. Podes associar um agente a vários projetos sem mudar o projeto que lhe pode delegar tarefas. | Integração com R4.11. Mantêm-se os percursos de troca de projeto, de criação de agentes e de abertura do quadro. |
| 2026-12-20 | R2.31 `ui-polish` | Se mudares a descrição do agente em Avançado, a rotina deixa de usar o texto da tarefa anterior. | Integração com R3.33. Teste de regressão ao voltar a Avançado. |
| 2026-12-20 | R3.35 `code-review-oneclick` | A revisão mostra os ficheiros, as linhas alteradas e as verificações. Podes pedir alterações ou integrar num clique. Se houver trabalho por guardar, o Código sugere uma mensagem editável e explica como identifica o autor quando o Git não o indica. | este PR |
| 2026-12-20 | R3.36 `code-review-oneclick` | A revisão mostra os ficheiros, as linhas alteradas e as verificações. Podes pedir alterações ou integrar num clique. Se houver trabalho por guardar, o Código sugere uma mensagem editável e explica como identifica o autor quando o Git não o indica. | este PR |
| 2026-12-19 | R8.5 `feature-self-improvement` | A auto-melhoria só fica disponível com `--features self-improvement`. Sem a feature não há interruptores de aprendizagem, reflexão automática, propostas, revisão semanal, avaliações noturnas nem poda automática. As avaliações manuais e a caixa de areia continuam disponíveis. | este PR |
| 2026-12-19 | R8.5 `feature-self-improvement` | A CI verifica as duas compilações também no macOS e no Windows. Sem a *feature*, a Biblioteca deixa de anunciar a remoção automática e a descrição do modelo revisor refere apenas ferramentas e competências. Alterar um interruptor mantém as datas da última revisão e da última avaliação, para não repetir trabalho. | este PR |
| 2026-12-20 | R8.5 `feature-self-improvement` | A aprendizagem automática usa o novo registo de competências. Com ou sem a *feature*, os turnos interativos mantêm os avisos de R13.32 e a proteção contra repetições de R13.33. | este PR |
| 2026-12-20 | R8.5 `feature-self-improvement` | Com ou sem a *feature*, o motor verifica se ainda podes continuar o turno e indica como corrigir o erro 404 do fornecedor ao retomar a conversa. | este PR |
| 2026-12-20 | R8.5 `feature-self-improvement` | Ao preparar as instruções do modelo, o motor continua a distinguir as tarefas de Código das sessões normais, com ou sem a *feature*. | este PR |
| 2026-12-20 | R6.30 `drop-to-draft` | Largar um ficheiro num agente ou escolher «Usar com…» por teclado abre um rascunho com o nome do agente. Cada agente tem o seu rascunho. Podes retirar o ficheiro sem o copiar, enviar ou dar acesso à pasta. A rotina não arranca. | este PR |
| 2026-12-20 | R2.32 `onboarding-fit` | Nas boas-vindas, podes transferir um modelo recomendado, ligar um fornecedor ou decidir mais tarde. O catálogo estima a velocidade. Em Privacidade, vês o que cada serviço pode receber e podes ativar o Privado. | neste ramo |
| 2026-12-20 | R2.33 `onboarding-fit` | Nas boas-vindas, podes transferir um modelo recomendado, ligar um fornecedor ou decidir mais tarde. O catálogo estima a velocidade. Em Privacidade, vês o que cada serviço pode receber e podes ativar o Privado. | neste ramo |
| 2026-12-20 | R2.33 `onboarding-fit` | Ao escolheres «Ver todos» nas boas-vindas, podes pesquisar o catálogo por categoria sem perder de vista os modelos recomendados. As transferências mostram o mesmo indicador de progresso que nas Definições. | neste ramo |
| 2026-12-20 | R7.13 `local-speech-service` | O serviço respeita a escolha do modelo e do dispositivo de R7.12 e usa os ficheiros Whisper Q5 já instalados. O Parakeet e o Qwen3-ASR continuam a correr no Cortex. | #225 |
| 2026-12-20 | R7.13 `local-speech-service` | `[~]` O serviço usa placas gráficas integradas via Vulkan e indica o dispositivo escolhido. O ditado espera por um segundo de fala e evita repetir o fim da frase. Falta medir a latência em direto e confirmar a distribuição do executável. | #225. Ensaio de 20/12 |
| 2026-12-20 | R7.13 `local-speech-service` | `[~]` Ao terminar o ditado, o serviço ignora restos de áudio demasiado curtos ou silenciosos e evita repetir palavras semelhantes às últimas. O intervalo entre pré-visualizações tem em conta o tempo de transcrição. Falta repetir o ensaio com o modelo real. | #225. Novo ensaio de 20/12 |
| 2026-12-20 | R7.13 `local-speech-service` | `[~]` Em três ensaios seguidos com o modelo já carregado em Vulkan, o ditado conservou as cinco repetições, contou até dez e terminou sem acrescentar palavras. O serviço já não corta a última frase numa pausa de 120 ms. Em CPU, a transcrição continua atrasada. | #225. Gravação de 14,8 s |
| 2026-12-20 | R3.32 `owner-test-fixes` | O Chat usa o modo Automático por predefinição, resume o código nos pedidos de autorização e mostra os erros abaixo da saída do Bash. O primeiro pedido após uma saudação dá nome à conversa. A tradução preserva o texto do modelo. A aplicação procura tipos de letra com emojis a cores, identifica a notificação sonora e explica o erro 404 do fornecedor. | #226 |
| 2026-12-20 | R2.30 `settings-redesign` | Nas Definições, os botões ocupam a largura da coluna. Em Modelo, podes pedir a lista ao servidor compatível com OpenAI e assinalar os modelos a adicionar. Os servidores locais ficam à vista e os fornecedores externos ficam recolhidos. O catálogo mostra primeiro as recomendações e permite pesquisar. Um anel indica o progresso da transferência do Whisper. | #227. Testes de seleção, pesquisa e progresso; temas claro e escuro em Linux. |
| 2026-12-20 | R4.11 `project-code-agents` | No Resumo, podes abrir os pedidos pendentes, as tarefas e os chats do projeto. Podes criar uma tarefa a partir de uma decisão, escolher o repositório e delegar o trabalho num agente do projeto. Se o ramo mudar depois da revisão, tens de rever a nova versão antes de a integrar. | #228. Em curso |
| 2026-12-20 | R2.32 `chat-surface` | Vês os mesmos tokens no cabeçalho e nos detalhes. Se faltar o preço, podes defini-lo. Os chats aparecem por dia e podes anular a mudança de projeto. A pergunta fica acima da resposta. O assistente sabe em que sistema e idioma usas o Cortex. | #229. Testes de consumo, menus, datas, apresentação e contexto do sistema. Revisão do tratamento por «tu». |
| 2026-12-20 | R8.30 / R8.31 `notes-vault-core` | Antecipámos as Notas (R8.18). O índice fica fora da pasta. Ao guardar, o Cortex altera apenas o trecho escolhido e devolve as duas versões se o ficheiro tiver mudado. | #231. Testes com uma pasta temporária. |
| 2026-12-20 | R13.5 `memory-retrieval` | O Chat mantém até quatro factos presentes e procura outros quatro por palavras e vetores locais. Com `recall`, pode consultar os restantes. Quando corriges um facto, podes ver a versão anterior e a sua origem. A migração de `memories.json` guarda uma cópia antes de começar. | #233. Testes com 500 memórias, isolamento e migração. |
| 2026-12-20 | R13.13 `live-runs-control` | Na Atividade podes parar e orientar execuções do terminal e pôr mensagens em fila no chat. Com `-p --ask`, recebes um aviso e podes responder na app ou no terminal. Só conta a primeira resposta válida. Sem resposta, a ação é recusada. | #234 |
| 2026-12-20 | R3.33 `agents-routines-fixes` | Podes rever a tarefa que se repete, ligar o que falta e consultar os detalhes antes de aprovar. O Email preenche os servidores e a criação da máquina passa para Avançado. | #236. Falta confirmar o ponto 19 do teste na app. |
| 2026-12-20 | R3.34 `code-simplify` | No Código, vês quantas tarefas precisam de ti, estão a correr, aguardam revisão ou terminaram. Podes abrir cada linha para consultar o ramo e a data. A escolha do worktree passa para Avançado. | #237 |
| 2026-12-20 | R8.32 `vault-notes-page` | Na Biblioteca, podes abrir uma pasta do Obsidian ou criar um cofre. Usa Ctrl+O para procurar notas. Se o ficheiro mudar no disco, vês um aviso antes de guardar. | #238. Testes do editor e de gravação numa pasta temporária. Falta confirmar no Obsidian. |
| 2026-12-20 | R3.35 `code-auto` | O modo Automático permite editar, testar e criar commits na pasta de Código, mesmo sem isolamento. Pede autorização para operações de risco e mostra as decisões automáticas na conversa. | #239. Testes da política e da execução de ferramentas. |
| 2026-12-20 | R3.37 `dogfood-fixes-3` | Podes confirmar uma pasta no arranque, criar tarefas a partir de um worktree ligado e adicionar um repositório no projeto. O Código abre na página inicial e podes pedir as verificações no menu da tarefa. | #240. Testes com Git, subagentes e navegação. |
| 2026-12-20 | R7.15 `dictation-v3` | O microfone indica quando o modelo está pronto e em que dispositivo. As palavras provisórias aparecem a esbatido e cada pausa fixa a frase. Podes manter o modelo carregado ou libertá-lo após dez minutos de inatividade. Faltam medições com voz real. | #241 |
| 2026-12-20 | R7.15 `dictation-v3` | O ditado por frases mantém o serviço de voz local opcional. Se o serviço falhar, o Cortex usa a gravação completa. O envio aguarda o texto final. | #241 |
| 2026-12-20 | R5.18 `harness-no-giveup` | Na aplicação e no terminal, o Código identifica o ramo de base sem presumir que existe `main`. Se a tarefa terminar sem alterações nem justificação, pede uma única vez que se retome o trabalho. Lê ficheiros por páginas e conserva o início e o fim das saídas longas. | #242 |
| 2026-12-20 | R8.33 / R8.34 `vault-panels` | Nas Notas, podes seguir menções, saltar para um título, editar propriedades e filtrar por etiqueta. A nota de hoje usa a pasta, a data e o modelo que escolheste no Obsidian. | #243. Testes de edição de uma só linha de YAML, de datas e de criação numa pasta temporária. |
| 2026-12-20 | R2.31 `ui-polish` | Podes criar um projeto ao associar um chat, criar agentes no projeto ou associá-los a vários projetos. Voltar de Avançado conserva o texto e a descrição sugere ferramentas. A Atividade mostra o dia fora da grelha do calendário. | #244. Testes do nome, do rascunho e das sugestões. Verificação no WebKit nos temas claro e escuro. Vários repositórios em R4.11. |
| 2026-12-20 | R2.31 `ui-polish` | Os projetos criados no Chat ou em Projetos começam sem repositórios nem agentes atribuídos. Podes associar um agente a vários projetos sem mudar o projeto que lhe pode delegar tarefas. | #244. Integração com R4.11. Mantêm-se os percursos de troca de projeto, de criação de agentes e de abertura do quadro. |
| 2026-12-20 | R2.31 `ui-polish` | Se mudares a descrição do agente em Avançado, a rotina deixa de usar o texto da tarefa anterior. | #244. Integração com R3.33. Teste de regressão ao voltar a Avançado. |
| 2026-12-19 | R1.9, R3.21, R6.20 | Ensaios dos indicadores com quatro conversas, progresso e recibo no percurso de Código e dados de cada execução na barra de resultados. | #184, #189, #188 |
| 2026-12-20 | R2.30, R8.30–31 | Verificadas a escolha de modelos em Linux e a leitura e gravação segura de notas em pastas temporárias. A prova no Obsidian fica em R8.32. | #227, #231 |
| 2026-12-20 | `plan-sync-1220` | Arquivadas 72 alterações fundidas até ao #244. Corrigidos os IDs repetidos e as dependências. Das 327 linhas, 165 estão feitas, 18 em curso, 13 bloqueadas e 131 por fazer. | `docs/plan-sync-1220` |
| 2026-12-20 | R6.32 `visual-lists` | No Hoje, os resultados aparecem abaixo do mês. Podes ordenar e pesquisar projetos, escolher o ícone e a cor de cada agente e ver a Atividade em lista, cartões ou quadro Kanban. | Testes de estrutura, pesquisa, ordenação, ícones e agrupamento por estado. Capturas em português nos temas claro e escuro. |
| 2026-12-20 | R6.32 `visual-lists` após R4.11 | A lista conta os agentes associados e considera a atividade de todos os repositórios do projeto. | Teste com dois repositórios e uma tarefa atribuída a outro projeto. |
| 2026-12-20 | R3.38 `test-hermetic-git` | Os testes de Código deixam intactos os ramos e os worktrees do repositório que contém a pasta temporária. As provas de escrita usam uma pasta pessoal descartável e só correm com isolamento. | Comparação dos ramos e worktrees antes e depois de criar uma tarefa e teste sem isolamento disponível. |
| 2026-12-20 | R8.35 `vault-assistant` e R8.36 `project-vault` | Podes pesquisar notas na conversa, abrir a passagem citada e anular edições do assistente. No projeto, podes associar uma pasta ou subpasta e desassociá-la sem apagar ficheiros. | — |
| 2026-12-20 | R2.34 `wording-sweep` | No Código, podes escolher uma pasta separada e ver o que fica guardado quando retiras uma tarefa da lista. O chat chama «mensagem» ao que escreves. | Glossário e testes de linguagem simples e de tratamento por «tu». |
| 2026-12-20 | R3.31 `run-experience` | Podes escolher o modo no Chat e em Código, ver quando uma instrução chega e experimentar HTML ao lado da conversa. Em Código, escolhes o agente junto ao modelo e encontras a opção de worktree em Avançado. O modo Automático pede ao revisor que avalie os comandos e as alterações. | Testes da interface e ensaio com dados de exemplo no WebKit em Linux. Falta validar na aplicação completa. |
| 2026-12-20 | R8.35 `vault-assistant` e R8.36 `project-vault` | Podes pesquisar notas na conversa, abrir a passagem citada e anular edições do assistente. No projeto, podes associar uma pasta ou subpasta e desassociá-la sem apagar ficheiros. | — |
| 2026-12-20 | R8.37 `notebook-into-vault` | Ao associares um cofre, as páginas do Caderno passam para as Notas do projeto. O histórico fica guardado e as conversas usam as notas atuais. | — |
| 2026-12-20 | R8.40 `module-protocol` | Proposta para reutilizar competências e agentes entre projetos sem partilhar permissões. R8.41–R8.46 por decidir. Recontadas as linhas de R8. | — |
| 2026-12-20 | R8.41 `module-protocol` | Proposta para reutilizar competências e agentes entre projetos sem partilhar permissões. R8.42–R8.47 por decidir. Recontadas as linhas de R8. | — |
| 2026-12-20 | R15.0 `factory-gap` | Comparados os nove passos da [fábrica de software](software-factory.md) com o código. Propostos o ensaio local da travessia, o agente mestre e três controlos da NOCA em R13.34–36. | A aguardar revisão |
| 2026-12-20 | R1.10 `perf-audit-1220` | A abertura de uma pasta com 5 000 notas passou de 989 para 58 ms. Os Projetos agrupam as conversas uma vez por atualização. R1.11–14 ficam por fazer. | Medianas com dados de teste, comparação do índice gravado e testes de atribuição de tarefas. |
| 2026-12-20 | R8.38 `project-glossary-rules` | Glossário e regras verificáveis no projeto. As decisões mantêm-se no separador Regras. | Verificação a pedido; automatização prevista na R8.39. |
| 2026-12-20 | R5.16 `decider-flash-option` | Nas opções avançadas do Decisor, podes escolher o Decider Flash v1.3. Só é transferido se confirmares. Se faltar ou falhar, decide o modelo de chat local, que continua a ser a opção por defeito. | — |
| 2026-12-20 | R1.11 `chat-history-window` | Ao abrires uma conversa longa, vês primeiro as mensagens mais recentes. As anteriores aparecem quando sobes na conversa ou procuras uma mensagem. | Percurso com 500 mensagens e medições em `docs/performance.md`. |
| 2026-12-20 | R2.36 `code-highlight` | O código aparece logo e ganha cor quando fica visível. Podes desativar «Realçar código» em Definições → Aparência. | neste ramo |
| 2026-12-20 | R1.12 `chat-search-index` | A primeira pesquisa em 1000 conversas passou de 184,56 para 4,98 ms. Enquanto o índice é reconstruído, a pesquisa continua a percorrer os textos. | `docs/performance.md` |
| 2026-12-20 | R1.12 `chat-search-index` | A primeira pesquisa em 1000 conversas passou de 184,56 para 4,89 ms. Enquanto o índice é reconstruído, a pesquisa continua a percorrer os textos. | `docs/performance.md` |
| 2026-12-20 | R8.40 `video-analysis-skill` | Análise de vídeo com autorização antes da descarga, legendas ou transcrição local, fotogramas opcionais e nota no cofre com ligações aos momentos citados. | Em revisão. |
| 2026-12-20 | `plan-backlog` | `[~]` Registadas as decisões sobre cartões, Notas e voz, as três ideias do Understand-Anything e os ensaios do arnês e da ontologia. | Nove pacotes novos, oito por fazer e R13.4f em curso noutro ramo. Aguarda revisão. |
| 2026-12-20 | R2.37 `composer-action-cards` | Enquanto escreves, o Chat sugere ações no computador. Podes rever os campos, dispensar a sugestão com Esc ou enviar a mensagem como habitualmente. | Testes de colisões, 135 frases em português e inglês e medição do percentil 95. |
| 2026-12-20 | R0.13 `ci-win-whisper` | No Windows, a CI gera as ligações do Whisper para a ABI do MSVC e mantém as verificações de tamanho. | Falta confirmar as duas compilações na CI do Windows. |
| 2026-12-20 | T5 `ci-rust-cleanup` | Na execução 656, só o passo «The journeys» falhou por falta de permissões ao remover um perfil. O isolamento aplica-se apenas a esse passo. Os testes de Rust mantêm o ambiente original e os erros de limpeza continuam a fazer falhar o CI. | neste ramo |
| 2026-12-20 | T5 `ci-sherpa-link` | Após repor a cache, o CI de Linux volta a determinar o caminho das bibliotecas do Sherpa e descarta a extração se faltar a biblioteca estática da API C ou se estiver vazia. | Falta confirmar no CI após a falha na execução 656. |
| 2026-12-20 | R2.35 `gallery-fixes` | O editor e o separador Agentes usam o mesmo projeto. Código pede uma pasta antes do envio. O chat distingue o custo da resposta do total da conversa. | Em curso. Falta repetir o percurso da galeria. |
| 2026-12-20 | R4.12 `repo-graph` | [~] Ao criares uma tarefa em Código, podes pesquisar ficheiros, símbolos e importações no mapa local do repositório e juntar até cinco referências ao rascunho. | Validado na aplicação Linux; aguarda integração. |
| 2026-12-20 | R8.37 `vault-detach-edits` | Ao desassociares o cofre, as alterações feitas nas páginas do Caderno ficam guardadas numa nova versão. Os ficheiros originais mantêm-se no cofre. | Em caso de conflito, o cofre continua associado. |
| 2026-12-21 | R2.38 `action-cards-v2` e `card-flash` | `[~]` Podes guardar o evento em `.ics` ou ligar um calendário. Ao criares o cofre, a nota conserva o texto mesmo que mudes o nome. | Flash local: 7/8 paráfrases contra 0/8 e três decisões de relevância corretas. Aguarda CI e integração no ramo principal. |
| 2026-12-21 | R7.13 `local-speech-service`, R7.16 `speech-vulkan-devices` | `[~]` Registada a visão de um só motor Hex sem ligação à Internet para o Cortex e o OpenCode, com o microfone no anfitrião e os controlos no painel do GNOME. | R7.16 pendente: verificar o anfitrião após o erro NVIDIA Xid 79 e comparar CPU e GPU a frio e a quente. |
| 2026-12-21 | R3.14 `acp-registry-catalog` | Em Código, o registo ACP só é consultado quando abres o catálogo. Confirmas cada agente e o Cortex verifica o SHA-256 dos binários antes de os guardar. | Dados simulados; aguarda revisão e verificação com um agente real. |
| 2026-12-21 | R7.2 `voice-latency-metrics` | No diagnóstico avançado de voz podes consultar o p50, o p95 e o número de amostras por etapa, do fim da fala ao primeiro som. Podes limpar as medições, que ficam apenas em memória. | Testes sintéticos e capturas de ecrã. |
| 2026-12-21 | R3.16 `default-agent-name` | Nas ações do repositório podes escolher quem executa as novas tarefas. Se o agente não estiver disponível, aparece o Cortex. | A escolha para uma tarefa prevalece sem alterar a preferência do repositório. |
| 2026-12-21 | R8.38a `project-rules-vault` | O glossário e as regras usam a pasta das Notas do projeto. Ao desassociá-la, deixas de poder consultar o glossário, verificar regras e converter decisões em notas. | Os ficheiros mantêm-se na pasta. |
| 2026-12-21 | R5.10b `confidential-outputs` | Após uma leitura confidencial, a janela e a CLI bloqueiam o envio por email, MCP, pesquisa e hooks. Os subagentes locais herdam a restrição. | Testes com marcadores sintéticos e destinos simulados. Em verificação. |
| 2026-12-21 | R2.24 `attachment-receipt` | Antes de enviares, a ficha indica quem recebe o anexo, em que formato e com que limites. A leitura é local e a transcrição fora do computador exige autorização. | Em verificação no ramo. |
| 2026-12-21 | R6.11b `audit-coverage` | Antes de enviar voz, imagens, vídeo ou vetores, o Cortex regista o destino e a decisão sem guardar o conteúdo. Se não conseguir guardar o recibo cifrado, bloqueia o pedido. | Testado localmente com a proteção de saídas confidenciais, os anexos e o Hex. Falta a CI. |
| 2026-12-21 | R7.17 `hex-client` | Podes escolher o Hex nas opções avançadas de ditado. O Cortex confirma que o serviço local oferece `whisper-1` antes de enviar o áudio e não recorre à nuvem se o serviço falhar. | Adaptador simulado e áudio sintético. |
| 2026-12-22 | R5.10c `routine-webhook-scope` | O webhook de uma rotina só recebe a resposta final quando a execução foi verificada e relida. Nos outros casos seguros recebe apenas como terminou. Chats temporários ou confidenciais não enviam nada. | Testado em Linux com um recetor local. Falta a integração. macOS e Windows adiados por decisão do dono de 22/12. |
