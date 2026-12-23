# Um protocolo para todos os módulos?

**Veredicto: parcialmente necessário.** Já há contratos para chamar ferramentas, falar com agentes, mostrar resultados e pedir autorização. Falta responder, antes de começar: «Que versão desta peça vou usar, com que outras peças, e o que pode fazer neste projeto?» Recomendo começar por ler as competências e os agentes que já tens. Se essa lista resolver o problema, ficamos por aí.

Proposta de 20/12/2026 · R8.41 · para revisão. [Visão, §§1–9](visao-do-dono.md) · [Plano](plano-de-implementacao.md) · [Contrato proposto](../openspec/changes/archive/2026-12-22-module-protocol/specs/modules/composition/spec.md).

## 1. O teste que vale a pena fazer

No projeto A, tens um agente que prepara uma revisão semanal com a competência «Resumir decisões». Queres usá-lo no projeto B. Hoje podes voltar a escolher o agente e a competência. Como sabes se o resumo de sexta-feira usou as mesmas instruções? E se o agente ainda apontar para o cofre de A?

1. Escolhes a equipa em B. O Cortex mostra a versão da competência, a origem e a necessidade de ler decisões. Mostra também o que falta. Ainda não leu nenhuma nota.
2. Associas a pasta de B e autorizas a leitura **só nessa pasta**. Se não houver decisões acessíveis, a revisão para e explica porquê. Nunca procura em A por iniciativa própria.
3. O agente propõe o resumo. Uma regra de B exige a fonte de cada decisão. Falta uma: o rascunho fica por validar, com a regra e a referência em falta. Não se publica nada.
4. Ao corrigires a competência em A, B mantém a versão escolhida. Se a única cópia era uma pasta entretanto alterada, B avisa que a versão falta. Podes repô-la ou rever a alteração.

**Critério de êxito:** repetir o ensaio sem copiar instruções, sem abrir a pasta de A e conseguindo identificar a versão usada. Comparar com a escolha manual: contar passos, pedidos de autorização repetidos e erros de origem. Se a composição não poupar trabalho nem evitar erros, adiar os pacotes seguintes.

## 2. O que já comunica e onde acaba cada contrato

Inventário por fronteira. «Aplicação» na coluna de versão significa que os dois lados seguem a mesma compilação, sem negociação autónoma. Os caminhos `chat/` e `tools/` partem de `src-tauri/src/`; os nomes como `code/board` remetem para [OpenSpec](../openspec/specs/). As versões de ficheiros abaixo seguem [Formatos de dados](data-formats.md), que enumera os ficheiros de cada família. Um formato no disco não determina a versão de uma mensagem.

| Quem comunica | O que passa e versão | Quem limita; onde confirmar |
|---|---|---|
| Janela ↔ motor | `invoke` Tauri 2, argumentos e resposta/erro serializados; comandos gerados, tipos Rust → ts-rs → `ipc.ts`, versão da aplicação | Permissões Tauri por comando e validação no motor; [arquitetura](architecture.md), `handlers.rs`, `chat/commands/`, relatório 02 §1.6 |
| Turno → janela | `chat://event`, união `ChatEvent` com `type`, `conversationId` e campos por variante; aplicação | O motor emite; a janela separa conversas. Pode conter texto privado. `chat/base/events.rs`, `shell/main.ts` |
| Código → quadro por repositório | `chat_task_states` e `chat://code-task`: `CodeTaskStatus` com tarefa, atividade e última execução; aplicação | O quadro segue o estado; ações voltam aos comandos com aprovação. `chat/toolkit/code/task_runs.rs`, `code/board`, [aprovação](code-folder-approval.md) |
| Janela, terminal e rotinas ↔ executor | `liveRuns` 1: `run.json` com batimento, `events.jsonl` e `control.jsonl` com `v:1` por linha, controlo por `seq` | Executor escreve eventos; janela pede controlo; linhas seladas individualmente, retenção de um dia após o fim. [Execuções §2](execucoes-partilhadas.md), `agents/live-runs-control` |
| Motor ↔ núcleo | Chamadas e tipos Rust de `agent_loop`, `approval`, `verify`, `context`, `stuck`; aplicação | `cortex-kernel` decide sem executar efeitos; `chat/turn/engine` e `Host` fazem o trabalho. [Plano do núcleo](agent-kernel-plan.md), [roteiro](roadmap-agentes.md) |
| Modelo → motor → ferramenta | Nome, argumentos segundo esquema e resultado/erro; tipos da aplicação. Ferramentas internas e `Connector`/`Session` das Ligações têm caminhos próprios | `cortex-tools` fornece registo, exposição, âmbito de sessão e aprovação; o motor aplica também os limites do agente. `permissions/approval-risk`, `permissions/session-scope` |
| Ligações → servidor MCP | `rmcp`, JSON-RPC por stdio ou HTTP, descoberta e chamada de ferramentas; cliente usa `LATEST_WITH_INITIALIZE`; `connections` 1 | Servidor configurado, credenciais por destino e política por ferramenta. O cliente está em `tools/connectors/mcp.rs`, não se limita ao `toolkit`; `connections/catalog` |
| Ferramenta MCP → janela ↔ vista | Recurso `ui://` do mesmo servidor, HTML `text/html;profile=mcp-app`, JSON-RPC por `postMessage`, ponte `2026-01-26` | `iframe` isolado, CSP sem rede, visibilidade `app`, mesmo servidor, aprovação e 30 chamadas/minuto. `canvas/view-protocol.ts`, `connections/mcp-apps`, [09 §11](reports/09-artefactos.md), B12 |
| Miniaplicação local ↔ anfitrião | `cortexapp:` serve recursos locais; ponte `app-bridge.ts`, capacidades do artefacto v1 | Isolamento, política de conteúdo e concessão por versão; `artifacts/app-sandbox`, `chat/toolkit/canvas.rs`. Uma vista não recebe acesso geral ao motor |
| Outros clientes → Cortex | API local opcional: HTTP `/v1` (Chat, Responses, Messages, modelos, tarefas), compatibilidade Ollama `/api` e **servidor** `/mcp` JSON-RPC (`2025-06-18`, também `2025-03-26` e `2024-11-05`) | Chave da API, agentes como modelos sem ferramentas; iniciar tarefa é uma operação distinta. `chat/integrations/api_server/{mod,mcp}.rs`, `settings/local-api` |
| Motor ↔ serviços OpenAPI | `openapi.json` em cache → operação, parâmetros e `body`; contrato do serviço, `toolkit` 1 | GET/HEAD tratados como leitura; restantes passam pelo modo de aprovação. `chat/toolkit/openapi.rs` |
| Chat ↔ agente externo | Agent Client Protocol v1, JSON-RPC em stdio, `session/new`, `load` se disponível, pedido, atualizações e permissões. Programas de linha de comandos também têm adaptadores próprios | `chat/models/acp.rs` não oferece terminal nem ficheiros ao agente; o processo pode ter direitos próprios. `chat/turn/external_turn.rs`, `code/external-agents` |
| Motor ↔ modelos e multimédia | Mensagens, ferramentas, blocos em fluxo e ficheiros segundo cada fornecedor; `models` 1, registo do Decisor `v:1`; `llama-server` local gerido | Perfil, classificação, privacidade e destino antes do envio; `chat/models/`, `models/local-runtime`, [rede](network.md) |
| Aplicação ou cliente ↔ `cortex-speech` | Serviço opcional `/v1`: WAV por HTTP ou PCM por WebSocket, `partial`, `committed`, `final`, `done` | Local, autenticação bearer salvo verificação de estado; [serviço de voz](local-speech-service.md). É um executável |
| Pessoa/modelo → competência → armazém | Pasta `SKILL.md` com cabeçalho YAML e anexos, sem versão obrigatória; `use_skill` lê a pasta. R8.25 espelha o texto num artefacto `skill` v1 com origem e versões | Só as ativas e permitidas ao modelo; sem artefacto conta como `internal`. A gravação pode sobreviver à falha do espelho. `chat/automation/{skills,skill_manifest}.rs`, `artifacts/skills` |
| Conversa/rotina → agente → trabalhador | `agents.json`, configuração com instruções, modelo, ferramentas e orçamento; `delegate` abre conversa própria ligada à original; `automation` 1 | Lista reduzida, pedidos obrigatórios e orçamento. `chat/automation/agents.rs`, `chat/delegate-workers`, `agents/run-budget` |
| Pessoa, horário ou webhook → rotina | `tasks.json`, `workflows.json`, passos de receita e entrada da tarefa; `automation` 1 | Uma receita instrui o modelo; a execução mantém aprovações e pausas. `chat/automation/{tasks,workflows}.rs`, `agents/unattended-trust` |
| Motor ↔ comandos pessoais | `hooks.json`, evento JSON por entrada padrão, texto e código de saída; `toolkit` 1 | Comandos do utilizador na shell, até 60 s; `before_tool` pode vetar com 2. `chat/turn/hooks.rs`. Não são subscrições seguras para terceiros |
| Motor ↔ ferramenta criada | JavaScript, esquema de argumentos, estado e resumo aprovado → componente `script-tool` WIT; `toolkit` 1 | Candidata sem capacidades, promoção explícita, limites de memória, tempo e execução, WASI vazio. `chat/toolkit/script_tools/`, `cortex-sandbox` |
| Agente ↔ máquina ou pasta de Código | `machines` 1, tarefa e árvore de trabalho, comandos e ecrã RFB; aplicação | `cortex-machines`: isolamento, controlo humano e saída por proxy com domínios permitidos. `agents/machine-network`, `code/task-shell`, relatório 07 §6 |
| Projeto ↔ contexto | `projects.json`, instruções, decisões com estado e fontes, contexto de `AGENTS.md`; `conversations` 2 | A pessoa ativa decisões; as instruções orientam o modelo. `projects/decision-log`, `chat/toolkit/code.rs`. Não equivalem a validação determinística |
| Notas ↔ projeto e pesquisa | Markdown, propriedades YAML, etiquetas e ligações; sem esquema obrigatório da nota, associação em configuração local | `cortex-vault` limita a pasta, deteta conflitos e preserva bytes. `notes/vault-files`, `projects/project-vault`; associar não publica |
| Biblioteca ↔ recuperação | `library` 2: memórias, revisões, fontes, índices e vetores; consultas e resultados ordenados em Rust | `cortex-retrieval` ordena; `grounding` escolhe fontes e âmbito. `grounding/memory-retrieval`, `grounding/semantic-retrieval` |
| Produtores ↔ artefactos | `cortex-artifacts` valida `artifact.json` (`schemaVersion:1`); `cortex-store` guarda conteúdo, versões e `items.json` v1 | Classificação antes de mostrar ao modelo, origem e concessões por versão. [Esquema fechado](schemas/artifact-envelope-v1.schema.json), `artifacts/envelope`, `artifacts/classification` |
| Motor → medições e atividade | `activity` 1, `cortex-traces` SQLite `user_version` 1, leituras de páginas `v:1`, auditoria separada | Só o motor escreve estatísticas; base sem selagem, sem argumentos, respostas ou mensagens. `grounding/page-provenance`, `permissions/activity-log`, R8.9b |
| Arranque ↔ dados | `data-format.json` v1, `writtenBy` e mapa de versões; conversas com `schema:2`; cópias e `backup.json` | `cortex-store::data_folder` recusa versões futuras e formatos desconhecidos, repõe cópia se falhar. [Formatos](data-formats.md) |
| Preferências ↔ sistema | `settings` e `encryption` 1, preferências locais sem versão, segredos por nome fora do manifesto | Conta e dispositivo, `support::settings_file`, `core/prefs.ts`, `chat::secrets`; `settings/schema` |
| Exterior ↔ integrações | `integrations` 1; mensagens Slack, Discord e Telegram, correio IMAP/SMTP, calendários e feeds RSS/Atom, OPML, ligações `cortex://` | Serviços configurados e aprovações por canal; `cortex://new` preenche sem enviar. `chat/integrations/links.rs`, `connections/messenger-approvals`, `connections/feeds`, [rede](network.md) |
| Repositório → ambiente da tarefa | `cortex.json` e `.worktreeinclude` na cópia principal, comandos, portas e referências a ficheiros; aplicação | Aprovação por repositório e configuração; dados reservados fora do alcance das ferramentas. `code/environment` |
| Terminal → tarefa de Código | Opções, limites, códigos de saída e relatório da execução; aplicação | Execução sem janela isolada, aprovação total limitada ao contentor. `code/headless-runs`, [medições](medir-o-agente.md) |
| Dispositivo ↔ pasta sincronizada | Itens `.cortex` selados, `keycheck.json`, estado e conflitos por dispositivo; contrato de `chat/storage/sync.rs` | Pasta escolhida e frase de acesso. Excluir concessões locais da composição, mesmo quando se sincroniza um agente |
| Office ↔ galeria | DOCX, PPTX e XLSX → fonte editável e original no artefacto v1; exportação por tipo | Importação limitada, sem rede nem execução, rejeição de XML perigoso. `artifacts/office-import`, `artifacts/document-export` |
| Modelo → widget de resposta | Tipo e dados de um catálogo fechado, guardados na conversa de esquema 2 | Validação e apresentação nativa, sem código fornecido pelo modelo. `chat/answer-widgets` |
| Configuração → janela | Esquema Rust → `settings.ts`, `connector-catalog.json`, `catalog.json`, `glossary.json` e traduções; aplicação | Dados distribuídos com a aplicação; descrever uma Ligação não a ativa. `settings/schema`, `i18n/glossary`, [arquitetura](architecture.md) |
| Publicação → atualizador | `latest.json` e `preview.json`, versões por canal | Escolha da pessoa e restrições de Privado. `settings/updates`, [lançamentos](releasing.md). Não usar o atualizador para instalar módulos |

**Limite entre realidade e plano.** [Extensões X0–X10](extensoes.md) propõe `extension.json`, assinatura e mundos WIT. A ferramenta em WASM já existe; o pacote geral continua condicional. A ontologia R8.38, a fábrica, o agente mestre e «Aprende isto» são entradas de desenho ([visão §§1–8](visao-do-dono.md)). O [Hub §4.12](reports/10-hub-de-dados-e-conhecimento-partilhado.md) prevê colaboração futura. Nenhum destes planos é pré-requisito para inventariar duas peças locais.

### Cinco lacunas que justificam trabalho

1. **Identidade:** o título da competência, o identificador do agente e o da ferramenta servem fins diferentes. Falta distinguir duas origens com o mesmo nome.
2. **Compatibilidade:** uma versão no armazém permite recuperar conteúdo. Falta dizer qual a interface que o consumidor exige e fixar a escolha por projeto.
3. **Autoridade:** os controlos existem. Falta assegurar que juntar peças nunca soma os direitos das duas.
4. **Causalidade:** há origem no artefacto e medições no turno. Falta ligar pedido, versão executada, regra aplicada e resultado sem registar conteúdo privado.
5. **Observação:** o quadro, a conversa e as execuções já emitem eventos. Falta uma seleção comum de factos observáveis, com âmbito e regras para repetições.

## 3. O que aproveitar das normas e dos motores de jogos

Fontes consultadas em **20/12/2026**. As datas nos nomes das especificações identificam revisões. A versão publicada de uma norma pode ser mais recente do que a que a aplicação fala.

| Fonte | O que resolve | Escolha para o Cortex |
|---|---|---|
| [MCP 2026-07-28](https://modelcontextprotocol.io/specification/latest), [elicitação](https://modelcontextprotocol.io/specification/2026-07-28/client/elicitation.md), [Tasks](https://modelcontextprotocol.io/extensions/tasks/overview.md), [Apps](https://modelcontextprotocol.io/extensions/apps/overview.md) | Recursos identificados por URI, ferramentas, pedidos de informação à pessoa. A revisão consultada negoceia capacidades por pedido; Tasks acrescenta operações demoradas consultáveis e Apps apresenta vistas interativas | Manter nas Ligações. Um pedido de informação não autoriza uma ação. Negociar cada extensão; a ponte atual e o servidor local não demonstram suporte à revisão nova. Não duplicar `liveRuns` |
| [A2A 1.0](https://a2a-protocol.org/v1.0.0/specification/) | A ficha do agente anuncia interfaces e competências; mensagens com partes, tarefas com estado e artefactos de saída permitem delegar sem conhecer o interior do agente | Útil quando houver dois agentes independentes a cooperar. Traduzir então a saída para referências locais após validação. Uma ficha remota não dá confiança |
| [Agent Client Protocol](https://agentclientprotocol.com/protocol/overview) e [Agent Communication Protocol](https://agentcommunicationprotocol.dev/introduction/welcome) ([integração em A2A](https://www.ibm.com/think/topics/agent-communication-protocol)) | O primeiro liga editor e agente de programação por sessões JSON-RPC. O segundo tratava de mensagens e execuções entre agentes por HTTP e convergiu com A2A | Manter o primeiro para OpenCode, Vibe e equivalentes; escrever o nome por extenso nos adaptadores. Sem segundo cliente ACP |
| [WASI 0.3](https://wasi.dev/) e [Component Model/WIT](https://component-model.bytecodealliance.org/design/wit.html) | WIT descreve tipos, importações e exportações de um mundo; 0.3 acrescenta operações assíncronas com fluxos e resultados futuros | Bom limite para código isolado de X. O anfitrião escolhe as funções disponíveis. Uma nota não precisa de ser compilada |
| [OpenAPI 3.2.1](https://spec.openapis.org/oas/latest.html) e [AsyncAPI 3.1.0](https://www.asyncapi.com/docs/reference/specification/latest) | Operações HTTP e esquemas; canais, mensagens e operações de envio/receção, respetivamente | Reutilizar o importador HTTP no subconjunto suportado. Publicar AsyncAPI só se houver consumidores externos estáveis |
| [JSON-RPC 2.0](https://www.jsonrpc.org/specification) e [CloudEvents 1.0.2](https://github.com/cloudevents/spec/blob/v1.0.2/cloudevents/spec.md) | Um correlaciona pedido e resposta por `id`; o outro distingue ocorrências por `source` e `id` e identifica o tipo | Aproveitar os campos. Nenhum assegura permissões, ordem ou entrega única |
| [OCI Image Manifest](https://github.com/opencontainers/image-spec/blob/main/manifest.md), [Sigstore](https://docs.sigstore.dev/cosign/signing/other_types/), [in-toto](https://in-toto.io/), [SLSA 1.2](https://slsa.dev/spec/v1.2/provenance) | OCI identifica conteúdo e associa referências; Sigstore assina e permite verificar identidade; in-toto liga declarações a objetos; SLSA descreve quem construiu o quê e com que entradas | Guardar já origem e resumo do conteúdo. Na distribuição, verificar identidade esperada, assinatura e provas de construção. Uma assinatura válida não prova segurança. Adiar registos e serviços públicos |
| [VS Code](https://code.visualstudio.com/api/references/extension-manifest), [Obsidian](https://github.com/obsidianmd/obsidian-sample-plugin/blob/master/manifest.json), [Home Assistant](https://developers.home-assistant.io/docs/creating_integration_manifest/) | `package.json` separa `contributes` e ativação; `manifest.json` do Obsidian separa `id`, versão e `minAppVersion`; as integrações declaram domínio e dependências | Ler ofertas sem executar código, separar compatibilidade e versão, explicar dependências em falta. Evitar instalações implícitas |
| [Bevy: Plugin](https://docs.rs/bevy/latest/bevy/app/trait.Plugin.html) e [Event](https://docs.rs/bevy/latest/bevy/ecs/event/trait.Event.html) | Um plugin regista sistemas no ECS; observadores reagem a eventos, mensagens permitem processamento diferido | Copiar o registo explícito e distinguir reação de pedido. Uma revisão pode esperar dias por uma pessoa; um ciclo por fotograma e um mundo mutável partilhado pouco ajudam |
| [Unreal Modules](https://dev.epicgames.com/documentation/en-us/unreal-engine/unreal-engine-modules), [Godot GDExtension](https://docs.godotengine.org/en/stable/engine_details/engine_api/gdextension/gdextension_file.html) | Unreal separa dependências públicas e privadas em `Build.cs` e fases de carregamento. Godot declara símbolo de entrada, compatibilidade e bibliotecas por plataforma | Declarar só a interface pública, verificar antes de ativar. Carregar bibliotecas nativas de terceiros daria ao módulo os direitos do processo |

**Qual é a parte útil de um motor de jogos?** Poder perguntar «quem oferece pesquisa de notas?» e descobrir o que deixa de funcionar se desligarmos essa peça. Basta um grafo tipado: cada seta liga uma necessidade a uma oferta compatível. Uma pesquisa local em memória permite detetar ciclos e explicar dependências. Uma base de dados de grafos seria prematura.

Um sistema de **atores** daria a cada execução uma caixa de correio e um dono do estado. O executor já é o dono do seu registo. Só reconsideraria atores se medições mostrarem contenção ou ordens concorrentes perdidas. Um **barramento de eventos** permite vários leitores, mas acrescenta filas, repetições e risco de fuga. Começar com filtros locais sobre os emissores atuais. Nunca usar uma notificação como ordem para gastar dinheiro ou escrever ficheiros.

## 4. A peça, a escolha e a autorização

```mermaid
flowchart TD
  S[SKILL.md e agentes] --> A[Adaptadores de leitura]
  M[module.yaml opcional] --> A
  A --> C[Catálogo local]
  C --> P[Escolha e versão por projeto]
  P --> H[Motor do turno]
  H --> V[Validar pedido e regras do projeto]
  V --> G[Âmbito, aprovação, classificação e saída]
  G --> T[Ferramenta ou Ligação existente]
  T --> R[Validar resultado e destino]
  R --> H
  H --> E[Metadados do acontecimento]
  E --> J[Conversa]
  E --> Q[Quadro]
  E --> D[Medições locais]
```

As setas mostram responsabilidades. O texto da conversa continua no canal privado. O catálogo não executa ferramentas e as medições não controlam o turno.

### Uma pasta que se pode copiar

`SKILL.md` continua legível sozinho. Para uma equipa podes juntar `MODULE.md`, as definições dos agentes, exemplos e testes. Este seria o `module.yaml` da equipa do exemplo:

```yaml
schemaVersion: 1
id: local.equipa.revisao
kind: team
version: 1.2.0
entry: MODULE.md
provides:
  - capability: review.draft
    version: 1.0.0
    input: schemas/review-in.json
    output: schemas/review-out.json
requires:
  - { capability: decisions.summarize, major: 1, provider: local.skill.resumo }
  - { capability: notes.read, major: 1 }
permissions:
  - { action: notes.read, scope: project.vault }
tests:
  - { fixture: tests/sem-fonte.json, expect: missing_source }
provenance:
  origin: local
  sourceRef: artifact:rev1
compatibility:
  hostApi: 1
  platforms: [linux, macos, windows]
```

`provides` diz o que se pode pedir; `requires` diz de quem depende; `permissions` diz que acesso pretende. Pedir um resumo não dá acesso a todas as notas. A competência fornece instruções ao agente; é o motor que chama a leitura. Um `kind` distingue competência, agente, equipa, conhecimento, regras, componente, ambiente, modelo de projeto ou receita. Os adaptadores podem apresentar uma Ligação ou vista como referência sem empacotar o serviço.

**Uma só fonte para cada facto.** A versão semântica do pacote muda com o conteúdo. A versão da interface muda com o contrato. `schemaVersion` descreve o YAML; `hostApi` indica a interface do anfitrião. As versões do artefacto continuam no armazém. O manifesto pode indicar a origem declarada; o Cortex regista à parte a origem observada, quem aprovou (papel local), data, última verificação, contagem e último uso. Copiar a pasta nunca copia essa aprovação. Uma verificação falhada marca a versão e impede nova ativação automática. Ao fim de seis meses sem uso, propor arquivo, sem apagar.

### Instalar, escolher, substituir e desligar

1. **Ler.** Por iniciativa tua, inspecionar uma pasta local ou os registos já conhecidos. Sem descarregar dependências, executar testes, seguir referências externas ou alterar os originais. Uma importação nova fica inativa. Uma peça antiga sem YAML recebe uma descrição em memória.
2. **Resolver.** O catálogo local, separado por conta, aponta para versões existentes. O projeto fixa fornecedor, versão e resumo do conteúdo de cada dependência. Duas ofertas compatíveis exigem escolha. Uma dependência em falta, um ciclo ou um conflito mostram a cadeia problemática. Não há pesquisa remota.
3. **Autorizar.** Um cartão por combinação mostra as leituras, escritas e destinos concretos. Aprovar uma vez fixa o limite daquela combinação naquele projeto. Em cada chamada vale a interseção dos direitos de quem pede, de quem executa, do projeto e da sessão. Aplicam-se ainda as regras da ferramenta, do modelo e da máquina. Uma operação irreversível continua a poder exigir confirmação.
4. **Atualizar.** Mostrar diferenças e testes antes de mudar a escolha. Alterar conteúdo, descrição, esquema, destino ou dependência invalida a aprovação correspondente. Conservar a escolha anterior até a nova ser válida. Voltar atrás exige verificar de novo as permissões em vigor.
5. **Desligar.** Mostrar os dependentes, revogar os acessos e subscrições, parar novos pedidos e pedir cancelamento dos que decorrem. Desassociar de B mantém A e os ficheiros. Nunca repetir uma operação de efeito incerto.

**Sem rede por omissão.** Só uma ação explícita da pessoa para o destino configurado pode iniciar tráfego. `chat::egress` verifica destino e finalidade antes da saída; as exceções atuais de Privado para transferência de modelos e pesquisa configurada não se tornam direitos dos módulos. Segredos apenas por `chat::secrets` no anfitrião. Processos externos podem abrir ligações por conta própria: se o isolamento não garantir o limite pedido, recusar essa composição. O percurso nativo continua sujeito às suas próprias regras.

### Adaptadores, pela ordem do risco

| Peça existente ou prevista | Como entra | Limite a preservar |
|---|---|---|
| Competência e agente | Ler pasta e artefacto, ou configuração identificada do agente. Uma equipa referencia ambos | Manter `use_skill`, filtros de modelo, ferramentas e orçamento. Um identificador gerado localmente não prova autoria |
| Regras e conhecimento | Referenciar versão aceite do glossário, regras e fontes; notas do cofre são dados citáveis | Texto importado por «Aprende isto» só pode propor uma regra. A pessoa aceita antes de produzir efeitos |
| Rotina, receita, ambiente e modelo de projeto | Referir passos, horário, ambiente permitido ou pasta de modelo | A agenda continua a decidir quando iniciar; uma cópia não inicia tarefas nem instala programas |
| Projeto com objetivo | O agente mestre escolhe referências para as tarefas, associa o objetivo e pede provas de conclusão | A delegação reduz o âmbito. Cada tarefa conserva o responsável e os limites; a fábrica pode reutilizar o mesmo conjunto |
| Ligação, ferramenta e MCP App | Projetar o descritor da operação e a referência à vista associada | O servidor original, a visibilidade e a aprovação continuam obrigatórios. Uma vista não escolhe outro servidor |
| Extensão X e ferramenta WASM | Derivar a descrição de `extension.json` ou da ferramenta aprovada, incluindo o mundo e as capacidades | Sem segundo manifesto editável. Divergência bloqueia a composição. Manter assinatura quando exigida, resumo aprovado e isolamento |
| Artefacto e resultado | Referência à versão e à origem existente; anexo no conteúdo quando aplicável | Não acrescentar campos a `artifact.json` v1 nem esconder semântica no campo `extensions` |

### Onde entram as regras de R8.38

O anfitrião valida a forma do pedido, resolve as referências no projeto e aplica as regras aceites **antes do efeito**. Por exemplo, passar uma decisão a «aceite» requer uma fonte existente no mesmo projeto e a aprovação humana prevista. A regra devolve o identificador, o campo e a causa. Não pode conceder acesso. Revalidar após uma espera por aprovação. No regresso, validar o resultado e a sua classificação antes de o entregar ou promover. Uma falha posterior não desfaz um envio externo. Para escritas, separar proposta e confirmação sempre que possível.

Sem ontologia configurada, manter os controlos normais. Se faltar uma regra obrigatória declarada, a operação dependente fica suspensa. Medir no mesmo conjunto de casos com e sem regras: recusas corretas, falsos bloqueios e tempo. O proprietário escolhe se mantém as regras consultivas; as restrições de segurança são sempre obrigatórias.

## 5. Até onde ir e quando parar

| Pacote | Entrega pequena | Prova antes de avançar |
|---|---|---|
| R8.42 | Manifesto opcional e adaptadores de competências e agentes, só leitura | Comparar uma competência antiga, outra sem espelho e um agente antes e depois. Nenhum ficheiro alterado, processo iniciado ou acesso à rede |
| R8.43 | Catálogo local e escolhas por projeto | Dois projetos usam versões diferentes; faltar uma delas não seleciona outra. Recriar o índice preserva as escolhas |
| R8.44 | Uma chamada local de leitura com aprovação | O ensaio da revisão semanal impede a leitura cruzada, inclusive por delegação e após revogação |
| R8.45 | Projeção de eventos em paralelo com os canais atuais | Comparar o estado final do quadro e as contagens; reproduzir eventos repetidos e em falta sem repetir efeitos |
| R8.46 | Validação de pedidos e resultados com R8.38 | Regra obrigatória ausente ou violada impede a escrita; medir falsos bloqueios |
| R8.47 | Ensaio com uma receita e uma Ligação já configurada | Reutilizar o mesmo fornecedor sem alargar o acesso. Confirmar que Privado e as aprovações mantêm o comportamento |

Cada pacote tem revisão própria. Só avançar para o seguinte se a prova anterior revelar uma necessidade. Conservar os percursos atuais em Linux, macOS e Windows. Para recuar, desligar a composição, parar as subscrições e voltar aos leitores nativos. **Uma recusa nunca provoca uma segunda tentativa pelo percurso antigo.** A passagem a extensões, equipas remotas ou distribuição exige uma decisão separada.

### Dúvidas que podem virar definições avançadas

| Pergunta e risco | Valor recomendado | Quando rever |
|---|---|---|
| Mostrar todas as peças em todos os projetos pode revelar nomes privados? | Só as do projeto; procurar nas próprias peças locais por ação explícita e com filtro de classificação | Se a escolha repetida justificar favoritos por conta |
| Atualizar automaticamente pode alterar uma rotina? | Fixar a versão; avisar de alterações locais | Permitir apenas avisos adicionais se houver muitas versões |
| Durante quanto tempo vale o consentimento? | Por projeto e combinação exata até revogação; opção «só nesta sessão» | Usar a sessão em pastas temporárias |
| Guardar eventos pode reconstruir hábitos privados? | Só metadados em memória para a projeção; conservar os prazos das fontes | Permitir diagnóstico local temporário por ação explícita, sem conteúdo |
| Regras demasiado rígidas bloqueiam trabalho válido? | Regras novas em aviso até serem aceites como obrigatórias | Rever com os resultados do ensaio |
| Quando distribuir módulos? | Pasta local, sem loja, sincronização ou instalação em segundo plano | Voltar à assinatura e ao Hub quando houver uma segunda pessoa e uma origem a verificar |

Evitar um servidor por módulo, uma fila distribuída, um segundo gestor de segredos, um intérprete de regras por modelo e um formato universal para todos os ficheiros. Cada um introduziria mais um ponto de falha no ensaio de dois projetos.

## Technical appendix (English) — proposed interoperability profile

### Descriptor and binding

This is a local profile for adapters. It does not claim wire compatibility with every MCP version. No new listener is required. Keep Rust calls typed and use the following examples as future conformance fixtures.

- Parse a bounded JSON-compatible subset of YAML. Reject duplicate keys, aliases, custom tags, unknown v1 fields and unsupported kinds. Require the fields in §4; empty lists are valid. Resolve relative paths within a selected snapshot. Reject traversal, links escaping the root, case collisions and remote schema references on all platforms. Tests are data fixtures; importing never executes them.
- Use lowercase dotted IDs scoped to a trusted local origin. A claimed namespace cannot replace an installed provider. For legacy inputs, derive a local key from kind, native ID and source scope; preserve unknown origin and use a local revision when SemVer is absent. Never infer compatibility from a title. Explicit adapters alone can supply a typed interface for these records.
- Match capability name, requested major, local input/output schema contract, optional provider constraint, host API and platform. Check the dependency chain for cycles. Require explicit selection if multiple providers remain. Treat different bytes under the same origin, ID and version as a conflict. Pin the full resolved graph per account and project, independently of the rebuildable index.
- Compute a content digest over a deterministic snapshot of sorted relative names and length-prefixed file bytes, including descriptions, schemas, fixtures and supporting files. Exclude local usage and grant records. Recheck before dispatch and execute the checked snapshot. For a mutable remote tool, pin its local descriptor and destination; that cannot attest to server behavior.

### One call, two possible outcomes

Example at a JSON-RPC 2.0 adapter. `tools/call` uses the MCP request shape. The binding selects the tool. A host-side context binds request `q7` to the authenticated caller, account, project, run `r3`, provider revision, policy revision, deadline and cancellation handle. Never trust these attributes from tool arguments or forward private context as arbitrary MCP parameters.

```json
{"jsonrpc":"2.0","id":"q7","method":"tools/call","params":{"name":"notes_read","arguments":{"noteRef":"n4"}}}
```

```json
{"jsonrpc":"2.0","id":"q7","result":{"content":[{"type":"text","text":"Decision recorded."}]}}
```

```json
{"jsonrpc":"2.0","id":"q7","error":{"code":-32001,"message":"Project rule denied the request","data":{"rule":"source_required"}}}
```

Return exactly one result or error. This example denial is local, before invoking a provider. Preserve native MCP tool failures (`isError`) separately from JSON-RPC invalid parameters (`-32602`) and transport errors. Bound call depth, time, size and budget. Propagate cancellation to the owning executor. A timeout after dispatch means unknown outcome; query native state before offering a retry. The request ID correlates replies and does not guarantee idempotence. Notifications cannot request privileged work.

### One observation, several projections

CloudEvents 1.0 structured JSON example. The host generates identity, source and timestamps; extensions below are local. `source` denotes an opaque local producer instance. The trusted run context maps it to the pinned provider and project. A host-only correlation record links request, parent, revision, rule decision and resulting artifact reference where available. Leave missing links unknown.

```json
{
  "specversion": "1.0",
  "id": "e17",
  "source": "urn:cortex:producer:p2",
  "type": "cortex.tool.completed.v1",
  "subject": "task/t8",
  "time": "2026-12-20T14:00:00Z",
  "runid": "r3",
  "causationid": "q7",
  "seq": 17,
  "data": {"outcome": "ok", "durationMs": 43}
}
```

| Authoritative signal | Local type | Consumer rule |
|---|---|---|
| `ChatEvent::Started` | `cortex.turn.started.v1` | Correlate a turn; never copy text or reasoning chunks |
| Tool completion at the host | `cortex.tool.completed.v1` | Record timing and outcome once, including failures; do not write a second trace for a replay |
| `CodeTaskStatus` change | `cortex.task.changed.v1` | Refresh the authorized task from native state. A completed tool alone cannot mark a task done |
| Executor end record | `cortex.run.ended.v1` | Preserve native interrupted, cancelled and failed outcomes; avoid counting a mirrored window event twice |

Require an explicit `events.read` grant scoped to project, allowed types and subjects. Register a local filter for the run, recheck access on delivery, unsubscribe on close or revocation. No wildcard across projects. Deduplicate by `(source,id)`; reuse the original key on replay. Order `seq` only within a source and run. Use bounded queues; on a gap or overflow refresh a snapshot, never reissue a command. Unknown major types are skipped. Existing sealed logs retain their own schemas; projections add no durable payload log. No paths, prompts, note titles, credentials or raw model output in shared events. Stop projection for temporary sessions when their native privacy rules require it.
