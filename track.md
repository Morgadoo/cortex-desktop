# Acompanhamento

Diário de trabalho do projeto: o que está a ser feito agora, o que vem a seguir, o que já está feito e as notas que vão surgindo. É atualizado no fim de cada passo de trabalho.

- O objetivo está em [`goal.md`](goal.md).
- A lista completa de fases e pacotes está em [`docs/plano-de-implementacao.md`](docs/plano-de-implementacao.md).
- Este ficheiro é o registo do dia a dia. Quando um pacote fica feito, marca-se aqui e no plano.

**Estados:** ⏳ em curso · ⏭️ a seguir · ✅ feito · ⛔ bloqueado · 💬 à espera do dono

Última atualização: 2026-12-17

---

## Agora

| Estado | O quê | Onde | Notas |
|---|---|---|---|
| ⏳ | **R6** | branches `feat/<nome>` | R6.1 feita. R6.7 feita (assistente de 3 passos; apagar um agente apaga as suas tarefas agendadas, com opção para as manter). A decorrer: R6.2, R6.9, R6.10. Pacotes R8 nos intervalos (R8.3, R8.25). |
| ⏳ | **R5.1** | `scripts/pt-pt-test/` | Fica `[~]` até o dono correr o teste cego de PT-PT (C4). |
| ⏳ | **R5** | branches `feat/<nome>` | A começar. Na R5.7 (`decisor-core`) usar as notas da análise de `edgelesssys/privatemode-decisions` (MIT): os 9 erros de `AGENTS.md` e a calibração de `decisions/calibration.py`. O dono decidiu não integrar o Privatemode como fornecedor. |
| ⏳ | **R5.7 `decisor-core`** | `feat/decisor-core` | O Decisor em três níveis (heurísticas, modelo local no `llama-server` com probabilidades do primeiro token, Haiku 5.5), calibração a partir das correções e registo local cifrado. Ainda sem ligação ao encaminhamento nem às aprovações (R5.8, R5.9). Calibração portada de `privatemode-decisions` (MIT, aviso em `THIRD-PARTY-NOTICES.md`). |
| ⏳ | **R5.8 `decisor-routing`** | `feat/decisor-routing` | Automático (o antigo Auto) no seletor, encaminhado pelo Decisor: modo (Rápido, Equilibrado, Inteligente) e responder ou escalar, cada decisão no registo. Regra dura: com Privado, ou quando o Automático começa num modelo local, texto com dados pessoais (filtro de privacidade, ou modelo local com p ≥ 0,3) nunca vai para a cloud. O porquê junto à resposta (botão de informação no modo simples, etiqueta no avançado) e a correção "Devia ter usado" vai para o registo e reajusta a calibração. Dados de saúde só são apanhados com um modelo de decisão local a correr. |
| ⏳ | **R5.9 `decisor-approval-risk`** | `feat/decisor-approval-risk` | Pontuação de risco do Decisor nas aprovações: `max(porta base, Decisor)`, por isso só acrescenta pedidos; destrutivo pede sempre; sem nuvem, limite de 400 ms. O cartão diz a razão do Decisor e quando o chat leu conteúdo não confiável (seguimento da R3.12). Revisão de segurança no `design.md`. |
| ⏳ | **R5.10 `artifact-classification-policy`** | `feat/artifact-classification-policy` | A `classification` decide que modelos leem um artefacto: confidencial e restrito só modelos no computador. Uma porta (`chat/models/artifact_gate.rs`, o mesmo teste "corre aqui" do Privado da R5.8) em todos os caminhos: canvases do chat, menções `#` (agora por referência), caderno e decisões, `search_project`, `search_chats`, `read_chat`, consolidação, cartões, "Melhorar com IA", modelo de reserva. A vez passa para o modelo local mais próximo (motivo junto à resposta) ou deixa o artefacto de fora com uma frase; um chat que leu conteúdo confidencial fica confidencial. Predefinição `internal` com definição avançada. Capacidade `model` das aplicações pela ponte de mensagens: só Rápido, aprovada na primeira vez por versão, sujeita à classificação da app; `model`+Ligação recusado (B13, R6.10). Revisão de segurança no `design.md` (14 caminhos). |
| ⏳ | **R6.1 `containers-connection`** | `feat/containers-connection` | Crate `cortex-machines` (deteção do Podman/Docker pelo socket, pelo comando e pelo comando do anfitrião a partir de Flatpak/toolbox); `workbench.rs` usa-a sem mudar o comportamento; trait `Screen` em `computer.rs`; Ligação "Podman / Docker" só de estado em Ligações → Aplicações, com "Motor de contentores" nas opções avançadas. Verificado na app (toolbox): "Podman 6.2.1 · Pronto" pelo socket `/run/user/1000/podman/podman.sock`. Por decidir com o dono: o manifesto Flatpak não dá acesso ao Podman; a Ligação mostra o `flatpak override` que o dá. |
| ⏳ | **R6.2 `agent-machine-image`** | `feat/agent-machine-image` | Imagem da máquina do agente em `src-tauri/assets/desktop/` (Fedora 44, Xvnc 1280×800, openbox, Chromium, xdotool, `import`, utilizador `agent`, sem segredos); `toolkit/machines/image.rs`: etiqueta `localhost/cortex-desktop:<hash>` do Containerfile e dos ficheiros que copia, construção só a pedido e só se faltar, passos como eventos `chat://machine-image`; comandos `chat_machine_image_status`/`_build` para a R6.3. Verificado no Podman 6.2.1 do anfitrião: constrói (1,44 GB), arranca sem capacidades e sem rede, Xvnc escuta em 127.0.0.1:5900 e o Chromium abre. O Chromium precisa de `--no-sandbox` no contentor e de `GDK_DISABLE=gl`. |
| ⏳ | **CI completo no `master`** depois das fusões | GitHub Actions | É a rede de segurança: se ficar vermelho, corrigir já. |

## A seguir

1. ⏭️ Seguimentos da R3: passos da checklist que precisam de resposta em streaming, `multitask` e `adapt` por correr com modelo; o selo de modo ainda aparece no Chat (03 n.º 13); botão "enviar saída ao agente" para processos que o utilizador arranca; passos comuns de "parar o trabalho da tarefa" ainda duplicados entre arquivar e limpar; o quadro conta as alterações da última execução (edições à mão só aparecem depois da próxima).
2. ✅ Artefactos de teste dos agentes apagados da galeria do dono, com o acordo dele (6, 2026-12-16).
3. ⏭️ Seguimentos da R4: a citação `[notebook: …]` da pesquisa ainda não é clicável; `read_chat` com intervalo de mensagens e caixa de pesquisa na página do projeto ficaram fora; a jornada `projects` não cobre acrescentar uma decisão (perfil sem chaveiro não escreve no cofre).
4. ⏭️ Seguimentos da R5.2 (`llama-server-sidecar`): passo do pipeline de release que mete o `llama-server` fixado nos pacotes deb, rpm, macOS e Windows (até lá descarregam-no no primeiro uso); job object no Windows para não deixar o servidor órfão se a app for morta; os modelos por defeito da R5.1 entraram no catálogo na R5.4, com a guarda que não deixa o candle tentar carregá-los.
5. ⏭️ Seguimentos da R5.6 (`embeddings-harrier-reranker`): o GGUF do harrier fixado é uma conversão da comunidade (`mradermacher`, Q8_0); revisto na R5.4: nem a Microsoft nem o ggml-org publicam um GGUF, por isso fica, agora fixado também por revisão; os servidores de pesquisa correm só no processador (`--device none`) e a R5.5 decide se algum vai para a placa e quando descarregar os que estão parados; harrier e o reranker correram na app com um `llama-server` real (descargas verificadas, pesquisa em português); com o computador carregado o reranker leva ~10 s para 3 passagens no processador, por isso o conjunto que reordena (k×4) pode precisar de ser mais pequeno; a ordenação de ferramentas por significado (`handlers/ranking.rs`) não usa a instrução de consulta do harrier.
6. ⏭️ Seguimentos da R5.3 (`device-detection-startup-test`): a escada provisória do ecrã "Este computador consegue correr" foi substituída pela tabela hardware → modelos da R5.4; o teste mede só o dispositivo que o "Automático" escolhe (e o processador quando é uma placa integrada); a amostra de `vulkaninfo --summary` dos testes não foi capturada neste PC (não tem `vulkaninfo`); Windows e macOS sem verificação na app real.
7. ⏭️ Seguimentos da R5.10 (`artifact-classification-policy`): caminhos que a porta da classificação ainda não cobre: texto que o modelo escreve nas ferramentas das Ligações e dos conectores (um email, uma chamada MCP) depois de ler um artefacto confidencial (hoje só as regras de aprovação da R5.9 o travam); cópias feitas antes de reclassificar (a pasta do projeto, ficheiros exportados, cartões já gerados) ficam onde estão; os hooks do utilizador recebem o texto do turno sem passar pela porta. Resposta de um modelo local verificada só nos testes (na app só o caso sem modelo local).
8. ⏭️ Teste manual da R1.4 na app (duas sessões de código com pastas diferentes; worktree não mexe nas permissões globais).

## Feito

| Data | O quê | Onde |
|---|---|---|
| 2026-12-15 | Base estável: PRs #13 e #14 fundidos, alertas de dependências resolvidos, ambiente de desenvolvimento montado | `master` @ `836e100` |
| 2026-12-16 | Análise completa: 11 relatórios, síntese ilustrada, visão canónica, 46 decisões | `docs/reports/` (PR #15) |
| 2026-12-16 | Todas as recomendações de `DECISOES.md` aceites pelo dono | `docs/reports/DECISOES.md` |
| 2026-12-16 | Dados pessoais retirados das capturas e dos textos | PR #15 |
| 2026-12-16 | Dados de teste apagados da app (agente, projeto e conversas da auditoria) | — |
| 2026-12-16 | OpenSpec 2.4.1 configurado, com as regras do projeto e a telemetria desligada | PR #16 |
| 2026-12-16 | `goal.md`, `track.md` e plano de implementação | PR #21 |
| 2026-12-16 | Relatórios da análise fundidos | PR #15 |
| 2026-12-16 | OpenSpec configurado | PR #16 |
| 2026-12-16 | **R0 completa** (12 correções; testada na app) | PR #17 |
| 2026-12-16 | Especificação do envelope de artefactos v1 | PR #18 |
| 2026-12-16 | Propostas OpenSpec da fase R1 (7 alterações) | PR #19 |
| 2026-12-16 | CI só corre o que a alteração afeta | PR #20 |
| 2026-12-16 | Interface portuguesa com "tu" (319 frases) | PR #22 |
| 2026-12-16 | Velocidades dos modelos medidas neste PC (Rápido 39, Equilibrado 12, Inteligente 16 tok/s com CUDA) | PR #24 |
| 2026-12-16 | `artifact.json` e os 30 tipos na visão canónica | PR #25 |
| 2026-12-16 | CI do `master` deixa de se cancelar a si próprio | PR #26 |
| 2026-12-16 | **R1.4 permissões por sessão** (com revisão de segurança) | PR #27 |
| 2026-12-16 | **R1.5 edições pontuais nos canvas** (testada na app) | PR #28 |
| 2026-12-16 | **R1.6 crate `cortex-artifacts`** (envelope v1) | PR #30 |
| 2026-12-16 | **R1.1 medições de base** (turno 12,6 ms p95, 135 leituras; fotograma 12 ms p95) | PR #32 |
| 2026-12-16 | **R1.7 diagramas sem Internet, apps sem rede** | PR #34 |
| 2026-12-16 | **R1.8 registo das páginas lidas** | PR #35 |
| 2026-12-16 | **R1.3 streaming incremental** (fotograma 12 → 1 ms p95; barra lateral 1001 → 1 redesenho) | PR #37 |
| 2026-12-16 | **R2.4 perfis de modelo** (Rápido, Equilibrado, Inteligente, Privado) | PR #38 |
| 2026-12-16 | **R2.11 armazém de artefactos**, cifrado por defeito (B5) | PR #39 |
| 2026-12-16 | **R2.5 lista completa de modelos** | PR #41 |
| 2026-12-16 | **R2.1 esquema das definições** | PR #42 |
| 2026-12-16 | **R2.13 cabeçalho comum dos artefactos**, Aceitar e Desfazer; diagramas, código e imagens como artefactos | PR #43 |
| 2026-12-16 | **R2.9 boas-vindas em 4 passos** (chave validada sem gastar tokens) | PR #44 |
| 2026-12-16 | **R2.15 exportar para Word e PDF** (PDF só com caracteres da Europa ocidental) | PR #47 |
| 2026-12-16 | Teste instável do registo de assinaturas corrigido | PR #48 |
| 2026-12-16 | **R2.2 Definições em Básico (4 secções, 15 definições) e Avançado** | PR #49 |
| 2026-12-16 | **R2.14 editor de documentos** (Tiptap, fonte em Markdown) | PR #50 |
| 2026-12-16 | **R1.2 cache do estado do turno** (p95 12,6 → 2,3 ms; 135 → 0 leituras). **R1 completa.** | PR #52 |
| 2026-12-16 | **R2.8 centro Ligações** | PR #53 |
| 2026-12-16 | **R2.3 modo simples no chat** | PR #54 |
| 2026-12-16 | **R2.16 apresentações** (Marp, ecrã inteiro, PDF) | PR #55 |
| 2026-12-16 | R2.6 barra lateral por pilares | PR #59 |
| 2026-12-16 | R2.18 frases inteiras e plurais reais nas traduções | PR #60 |
| 2026-12-16 | Medição do turno no `master`: p95 2,50 ms com carga ≈12, 0 leituras nos turnos seguintes | PR #61 |
| 2026-12-16 | R2.10 Biblioteca numa página; "Chat"/"Novo chat" repostos (perdidos no rebase da R2.6) | PR #62 |
| 2026-12-16 | CI repete `apt-get update` quando um espelho falha | PR #58 |
| 2026-12-16 | R2.7 entrada Código pelas três vias do cânone | PR #64 |
| 2026-12-16 | R2.17 rodapé com nome e gasto, ecrã sem modelos, 4 sugestões, títulos na língua da interface | PR #65 |
| 2026-12-16 | R2.19 tokens de tipografia, contraste AA, foco visível, papéis e nomes acessíveis | PR #66 |
| 2026-12-16 | R2.12 galeria Artefactos na Biblioteca | PR #67 |
| 2026-12-16 | **R2 completa** (19 pacotes) | PRs #38–#67 |
| 2026-12-16 | R3.1 higiene dos worktrees (modo Ramo, remover com instantâneo); teste instável do `gh` falso corrigido | PR #69 |
| 2026-12-16 | Funções públicas em `chat` de volta abaixo de 400 | PR #70 |
| 2026-12-16 | R3.7 comentários por linha no diff, enviados ao agente | PR #71 |
| 2026-12-16 | R3.2 repositórios e tarefas de código (worktree na pasta da app, um só comando) | PR #72 |
| 2026-12-16 | R3.6 pontos de restauro da tarefa | PR #74 |
| 2026-12-16 | R3.3 barra lateral por repositório, com estados e fila | PR #75 |
| 2026-12-16 | R3.4 Código como espaço próprio; aprovações presas à sua conversa | PR #76 |
| 2026-12-16 | R3.5 ambiente por tarefa (portas, `.env` fora do que o modelo lê), com revisão de segurança; correção da R3.6 (índice copiado mantém a hora) | PR #77 |
| 2026-12-16 | R3.8 PR, CI, merge e limpeza segura a partir da tarefa | PR #78 |
| 2026-12-16 | R3.9 quadro de tarefas por repositório | PR #79 |
| 2026-12-16 | Arquivo OpenSpec de R3.3, R3.4, R3.5, R3.6, R3.8 e R3.9 (36 specs válidas) | este PR |
| 2026-12-16 | R3.11 entregáveis da tarefa como artefactos, "Copiar para o repositório" | PR #81 |
| 2026-12-16 | R3.10 tarefa feita por um agente externo, com retoma e custos reportados | PR #82 |
| 2026-12-16 | R3.12 jornada e2e do pilar Código (12/12); avisos legíveis, aprovação pedida uma só vez, "Edita sozinho" já não pergunta | PR #83 |
| 2026-12-16 | **R3 completa**; arquivo OpenSpec de R3.10–R3.12 (39 specs válidas) | este PR |

| 2026-12-16 | R4.1 página do projeto com abas | PR #86 |
| 2026-12-16 | R4.2 cartões por chat e partilha por chat | PR #87 |
| 2026-12-16 | Galeria com miniaturas, fila "Criar algo novo", grelha e lista | PR #88 |
| 2026-12-16 | R4.7 importar DOCX, PPTX e XLSX; modelos | PR #89 |
| 2026-12-16 | R4.5 pesquisa no projeto com citações clicáveis | PR #90 |
| 2026-12-16 | Listas nativas seguem o tema da app no Linux; ícone da bandeja segue o painel | PR #91 |
| 2026-12-16 | R4.3 caderno do projeto | PR #92 |
| 2026-12-16 | R4.8 Biblioteca por projeto | PR #93 |
| 2026-12-16 | R4.6 ficheiros do projeto, cópia em claro, fontes | PR #94 |
| 2026-12-16 | R4.4 registo de decisões, com retirada do que um chat partilhou | PR #95 |
| 2026-12-16 | **R4 completa**; arquivo OpenSpec das 9 mudanças (47 specs válidas) | este PR |

| 2026-12-17 | R5.2 `llama-server` gerido pela app | PR #98 |
| 2026-12-17 | R5.7 o Decisor | PR #99 |
| 2026-12-17 | R5.5 gestor de memória da placa | PR #100 |
| 2026-12-17 | R8.4 restos do Lumo | PR #101 |
| 2026-12-17 | R8.1 extras visuais fora | PR #102 |
| 2026-12-17 | R5.6 harrier e reranker | PR #103 |
| 2026-12-17 | R5.8 Automático encaminhado pelo Decisor | PR #104 |
| 2026-12-17 | R5.9 risco nas aprovações | PR #105 |
| 2026-12-17 | R5.3 deteção do dispositivo e teste inicial | PR #106 |
| 2026-12-17 | R8.13 feeds RSS/Atom | PR #107 |
| 2026-12-17 | R8.8 `media-extra` | PR #108 |
| 2026-12-17 | R5.10 classificação dos artefactos | PR #109 |
| 2026-12-17 | R6.1 Ligação Podman / Docker | PR #110 |
| 2026-12-17 | R5.4 tabela hardware → modelos | PR #111 |
| 2026-12-17 | **R5 completa** (R5.1 à espera do C4); arquivo OpenSpec das 14 mudanças (63 specs válidas) | este PR |

## Bloqueado ou à espera

| Estado | O quê | De quem depende | Bloqueia |
|---|---|---|---|
| 💬 | Testar os nomes "Artefactos" e "Receita de dados" com três pessoas não técnicas | Dono | R2 (só os nomes na interface) |
| 💬 | Teste cego dos modelos em português europeu (C4). O conjunto está pronto em [`scripts/pt-pt-test/`](scripts/pt-pt-test/README.md): 16 pedidos, script para qualquer servidor compatível com a OpenAI, folha baralhada e chave à parte. Até lá, os defeitos locais são provisórios (R5.1) | Dono | Defeito definitivo do modelo local em PT-PT |
| 💬 | Revogar a chave OAuth antiga da Google e fechar os alertas de segredos #1 e #2 | Dono | Nada no roteiro |
| 💬 | Equipa-piloto de 3 a 5 pessoas para o Hub | Dono | R11 |
| 💬 | Parecer jurídico sobre cópias de páginas de terceiros; condições de uso da API da DGEG | Dono | R10 (partilha de cópias); receitas de exemplo |

## Decisões tomadas pelo caminho

Decisões pequenas que não estavam em `DECISOES.md`. As de produto vão para lá; aqui ficam as de trabalho.

| Data | Decisão | Porquê |
|---|---|---|
| 2026-12-16 | **Sem migrações** até à primeira versão pública | O dono confirmou que ninguém usa a app ainda. |
| 2026-12-16 | O OpenSpec **não** é dependência do projeto; corre por `scripts/openspec.sh` com `npx` | Como dependência trazia uma versão do `tar` com três avisos de segurança graves. |
| 2026-12-16 | Os PRs são fundidos por mim logo depois das verificações locais, sem esperar pelo CI | Pedido explícito do dono para acelerar. |
| 2026-12-16 | Quadro branco e 3D ficam em R8 como pacotes opcionais (decisão B4) | Assumido até indicação em contrário. |
| 2026-12-16 | A persona programadora dos relatórios chama-se "Tiago" | Tinha o primeiro nome do dono; o repositório é público. |

## Notas e descobertas

Coisas que surgiram durante o trabalho e que convém não perder.

- **R8.25 (`feat/skills-manifest`):** cada gravação de uma competência regista-a também no armazém como artefacto `skill` (o `SKILL.md` como fonte, o envelope como manifesto), com a origem na proveniência (pessoa, assistente e chat, ficheiro ou ligação de onde veio). A pasta `skills/` continua a ser o que o runtime lê. A classificação vem da predefinição para novos artefactos e o portão de R5.10 aplica-se: `use_skill` recusa e a lista do prompt omite uma competência confidencial a um modelo na cloud. A galeria mostra as competências só na escolha "Competências" do filtro Tipo (em "Todos os tipos" continuam de fora); apagar fica em Competências. Sem migração: as competências antigas ganham manifesto na próxima gravação e até lá contam como `internal`.
- **R8.1 (`feat/remove-visual-extras`):** saíram o orbe e o fundo WebGL, os emoji Fluent e quatro interruptores; o `PlaceholderPage` já tinha saído com a Biblioteca (R4). Sem migração: quem tinha a pergunta rápida desligada volta a tê-la ligada até esvaziar o campo, e as pastas de emoji já descarregadas (`emoji/fluent-*` nos dados locais, cerca de 16 MB cada) ficam no disco sem uso.
- **R8.13 (`feat/rss-feeds-tool`):** ferramenta `feeds_read` (listar, ler, marcar como lido) e subscrições com importação e exportação OPML, em Ligações → Pesquisa web. O parser passou para `quick-xml` (já era dependência) e serve também o gatilho de feeds das tarefas. O conteúdo dos feeds conta como conteúdo web (porta de conteúdo não confiável, caracteres escondidos retirados). Só se pedem os endereços subscritos, quando se acrescenta um feed ou o assistente o lê. Opção avançada: marcar como lido ao ler (desligada).
- **R8.8 (`feat/feature-media-extra`):** a geração de vídeo e as animações ficam atrás da *feature* Cargo `media-extra`, desligada por defeito (02 §5.4). Sem ela, nem o modelo nem a janela as oferecem (ferramentas, agentes, fluxo "Image to video", campo "Video model"). A janela sabe que *features* o build tem por `window.cortexFeatures`. O CI corre o clippy com a *feature* sempre e os testes dela só quando `videogen.rs` ou `animation.rs` mudam. Um `video_model` guardado fica no ficheiro, sem uso.
- **NPU deste PC:** existe e o Linux reconhece-a, mas tem 13 TOPS (geração anterior). Não serve para o chat. Experiência possível depois de R7, só para transcrição de voz e embeddings.
- **Placa de 4 GB:** o chat local e a voz local não cabem ao mesmo tempo. Regra: um dono da placa de cada vez.
- **Runner de CI:** o job de Rust corre no runner próprio e é o mais lento; os outros três jobs acabam em um a dois minutos.
- **Pesquisa web:** a quota esgota-se depressa. Há um SearXNG local em `127.0.0.1:8888` (contentor `searxng-claude`; arrancar com `podman start searxng-claude` depois de reiniciar o PC).
- **App para testes:** corre num ecrã virtual dentro da toolbox `cortex-dev`; não tem microfone, por isso a voz não se consegue testar ali.
- **Conversa de teste que ficou:** "Perguntas de teste sobre a Revolução de 1974". O dono pediu para a deixar.
- **Licença do OpenSCAD:** falta confirmar se é "GPL-2.0 ou posterior" antes de o incluir (3D, R8).
- **Resto do Lumo no código:** retirado na R8.4 (`feat/lumo-leftovers`): o conector de email chama-se `email`, sai `proton-lumo://`, sai a migração do Lumo e os marcadores de dados passam a `CRTX…`. A atribuição (LICENSE, crédito no README) fica. Não há ficheiro NOTICE nem menção ao Lumo no Acerca de: pergunta legal para o dono.
- **Alerta Dependabot #53 (glib):** vem do GTK3 do Tauri e não se resolve deste lado.

## Regras de autonomia (2026-12-16, o dono está ausente até ao fim)

Perguntei antes de o dono sair e ele respondeu "podes, está tudo autorizado":

1. Fundo eu cada PR no `master`. **Desde 16/12, por ordem do dono, sem esperar pelo CI** ("temos de acelerar"): basta passarem as verificações locais; o CI do `master` é a rede de segurança.
2. Quando um passo depende do dono (testes com pessoas, voz com microfone, parecer jurídico), avanço com a recomendação de `DECISOES.md` e anoto aqui. Exceção: R11 (servidor do Hub) não avança sem a equipa-piloto.
3. Gateway `ai.novo3d.pt`: **só Sonnet, Haiku ou modelos mais baratos** (nunca Opus nem Fable). Tem também um modelo local, Qwen 3.8, mais lento, que se pode usar. Uso moderado: sem testes de carga.
4. Descargas de modelos só em pastas temporárias ou de cache do projeto, com o espaço registado aqui.
5. Não publico versões da app, não reescrevo histórico do git, não apago dados do dono.

- **O plano é maior do que o cânone.** Partido em pacotes, R1–R7 e R9–R12 somam 66 a 111 semanas de uma pessoa, contra 41 a 49 na visão canónica; R2 sozinha dá 12 a 20 semanas, contra 3 a 4. Medir depois de R1 e corrigir as durações do cânone se a razão se mantiver.
- **Conflitos dos relatórios com o cânone, resolvidos no plano:** o `bash` em contentor passou de R3 para `R6.9`, porque precisa da Ligação Podman; três itens que o relatório 09 punha em R0 foram para `R1.7` e `R2.14`; o ensaio-piloto de R11 começa depois de `R10.4`.
- **`CONTRIBUTING.md`, regra 9**, dizia que os formatos só mudam com migração. Foi alinhada com "sem migrações até à primeira versão pública".

- **Espaço em disco das compilações:** cada worktree com Rust compilado ocupa cerca de 58 GB (`src-tauri/target`). Há 546 GB livres. Regra: no máximo dois worktrees compilados ao mesmo tempo; apagar `src-tauri/target` de um worktree quando o seu PR é fundido.
- **`core.fileMode=false` neste repositório:** um script novo precisa de `git update-index --chmod=+x`; foi o que faltou a `scripts/openspec.sh` (corrigido no #16).
- **O CI tem um só runner próprio** (`cortex-desktop-ci`): os jobs dos vários PRs ficam em fila. O job de Rust demora 20 a 35 minutos, e o "Live" mais 13. O PR #20 resolve isto para os PRs seguintes. Os PRs de documentação já abertos (#15, #16, #18, #19) continuam à espera do CI completo: fundi-los sem o CI passar foi recusado pelas regras de segurança desta sessão, e eu não contorno isso.
- **Medições e compilações não se misturam:** enquanto o agente das medições corre, não lanço compilações novas, para não falsear os números do processador.

- **R0, o que ficou para depois:**
  - A interface em português ainda tratava o utilizador por "você": resolvido no branch `i18n/pt-tu` (Sonnet pelo gateway, revisto por mim; 14 propostas erradas descartadas, onde "seu" era de terceiros).
  - Os modelos servidos pelo gateway não estavam no catálogo e contavam como "não raciocinam". Resolvido em R5.1: usam a entrada do catálogo do fabricante com o mesmo id (Sonnet, Haiku, qwen3.8).
  - A OpenAI desliga `tts-1`, `tts-1-hd` e `gpt-4o-mini-tts` a 6/1/2027. A R0 deixou de adivinhar `tts-1`; o "ler em voz alta" com o fornecedor OpenAI deixa de funcionar nessa data. A voz local chega em R7.
  - A pílula de aprovação continua no Chat: os modos de aprovação controlam todas as ferramentas. Decidir em R2 (Básico/Avançado).
  - Os pedidos de pasta dos worktrees ainda vão para as permissões globais: resolve-se em `R1.4`.
- **Permissões guardadas pelo dono:** as definições têm uma pasta antiga gravada com `%20` (anterior à R0). Fica como está; a R0 só corrige escolhas novas.
- **Teste na app em Xvfb:** os atalhos globais e o seletor de pastas do GTK respondem mal sem gestor de janelas. Uma vez o texto foi parar ao chat e criou uma sessão de código por engano; parei-a e apaguei-a (está nos eliminados durante 30 dias).
- **Envelope v1, decisões minhas** (o dono delegou a revisão dos campos): ficheiro `artifact.json` (não `artefacto.json`, como dizia B3), ids UUIDv7, crate próprio `cortex-artifacts`. Atualizar a visão canónica e B3 depois de fundir o #15. B5 manda cifrar por defeito: aplicar em R2.

- **Falha da otimização do CI (corrigida no #26):** no `master`, um push só de documentação cancelava a corrida anterior e não corria nada; a R0 chegou ao `master` sem validação do CI. Agora cada push ao `master` corre até ao fim.
- **R1.4, a saber:** uma pasta de código escolhida antes da R1.4 tem de ser escolhida de novo ("This folder was not approved for Code chats."). As pastas acrescentadas a um chat só são verificadas quando entram, não a cada turno (são só de leitura). Os comandos da shell ainda correm no PC (contentor só mais tarde, C1). Foi também fechada uma falha antiga: um agente lia qualquer caminho ao partilhar ficheiros com outro.
- **Frases antigas por traduzir:** "Versão 2 of 2", "1 line added, 1 line removed" (histórico dos canvas). Juntar numa passagem de tradução.
- **Ecrã de testes partilhado:** a app só abre uma instância de cada vez; vários agentes a testar ao mesmo tempo atropelam-se. Testes na app passam a ser feitos um de cada vez.

- **Seguimentos da R1:** a viagem automática de desempenho precisa de `tauri-driver`, `WebKitWebDriver` e `dbus-launch` (não estão na toolbox). As apps ainda carregam scripts de três CDNs até haver bibliotecas próprias (R2/R8). `npm audit`: 3 avisos baixos do katex dentro do mermaid e do marp (resolve com marp-core 5 ou mermaid 12). Teste sem rede física, exportação SVG/PNG e tema escuro dos diagramas por fazer.

- **R2.11, a saber:** o armazém de artefactos é sempre cifrado (B5), mesmo com o interruptor global desligado; a app cria a chave no porta-chaves do sistema no primeiro arranque (já criou uma neste PC). Desligar o interruptor já não apaga a chave. Os blobs têm o nome do hash simples (não com chave, como dizia D7): quem tiver a pasta consegue confirmar se lá está um ficheiro que já conhece, mas não lê conteúdos.
- **Teste instável (resolvido no #48):** uma escrita atrasada do registo de assinaturas apagava o registo; agora é ignorada.
- **Dependências do `npm`:** depois de fundir algo que mexe no `package.json`, correr `npm ci --ignore-scripts` no checkout principal antes de copiar `node_modules` para worktrees novas.

- **Conflitos nas traduções:** os ficheiros `src-tauri/i18n/*.json` entram em conflito em quase todos os rebases; há um script que junta por chave e mantém os valores do `master` (indentação de um espaço). Depois tirar as chaves que já não estão no `catalog.json`.

- **Seguimentos da R2:** PDF com uma fonte incluída para escrever árabe e outros alfabetos (R2.15); confirmar o DOCX no Word/LibreOffice (ordem `<w:rPr/>`/`<w:ind>` do `docx-rs`); editor perde o histórico de desfazer ao recarregar a moldura (R2.14); pesquisa das Definições e do Ctrl+K só em inglês; caminhos SVG dos ícones entram no catálogo de traduções (já acontecia).
- **Depois de arquivar no OpenSpec:** escrever o `## Purpose` das especificações novas (o arquivo deixa "TBD"); há um script no scratchpad.

## Perguntas em aberto

- A licença do servidor do Hub (GPL-3.0 ou AGPL-3.0). Só é preciso decidir em R11.
