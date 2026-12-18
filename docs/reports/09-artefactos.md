# 09 — Artefactos: o que o Cortex produz, mostra, edita e guarda

> Este relatório segue a [visão canónica](VISAO-CANONICA.md). Resumo geral: [relatório principal](00-relatorio-principal.md).

Data: 2026-12-16. Segue os termos de [VISAO-CANONICA.md](VISAO-CANONICA.md) (quatro pilares Chat · Projetos · Código · Agentes; Ligações; Biblioteca; perfis de modelo; roteiro R0–R12; secção 7 sobre artefactos). O Hub de dados, que assenta neste armazém, está no [relatório 10](10-hub-de-dados-e-conhecimento-partilhado.md).

Este relatório responde a três perguntas do dono do produto:

1. O que conta como "artefacto" no Cortex?
2. Que tipos deve a app produzir, mostrar, editar e guardar?
3. Como é que os outros produtos tratam os artefactos e que funções lhes dão?

A resposta curta está na secção 1.

---

## 1. Resposta curta

**Tese: tipos diferentes, um só esquema.** Um documento, uma folha, um modelo 3D e uma competência mostram-se e editam-se de maneiras diferentes, mas descrevem-se todos com o mesmo envelope: identidade, tipo, fonte aberta, versões com hash, proveniência, dono, visibilidade e classificação. Com isso, o que uma pessoa cria sozinha já está organizado para, dentro de uma organização, ser centralizado, partilhado e transformado sem migração (secção 6).

**Definição.** Um artefacto é um resultado de trabalho que fica: tem identidade própria, um tipo, versões, uma forma de ser mostrado e um registo de quem o criou e onde. Não é uma mensagem de chat (que passa) nem um ficheiro anexado (que entra).

**Estado atual.** O Cortex já tem a base: três tipos de canvas (documento, aplicação, folha) com 50 versões, vista de alterações e restauro; diagramas Mermaid e diapositivos Marp desenhados nas respostas; imagens, vídeo e animações na pasta de trabalho do chat; um painel "Outputs" por chat e uma página "Resources". Falta: um armazém único, a ligação aos Projetos e aos Agentes, a exportação para Word, PowerPoint e PDF (só há Excel), a edição com formatação, as edições dirigidas do modelo, e vários tipos.

**Mercado.** O canvas genérico acabou: a OpenAI retirou o Canvas e a Anthropic congelou os artefactos antigos; os dois têm agora tipos com editor próprio (documentos, diapositivos, folhas, design, painéis, quadros brancos) numa biblioteca fora do chat. Os artefactos tornaram-se aplicações com armazenamento, modelo e conectores. Ninguém é local, ninguém usa formatos abertos como fonte, ninguém publica o esquema, e nenhum assistente tem visualizador 3D próprio.

**Proposta.** Quinze tipos numa lista fechada, em três vagas:

| Vaga | Tipos |
|---|---|
| Essencial | Documento · Folha de cálculo · Apresentação · Aplicação · Imagem · Diagrama · Código e ficheiros |
| A seguir | Quadro branco · Dados e gráficos · 3D e CAD · Página web e relatório · Áudio |
| Mais tarde | Vídeo e animação (já existe, falta integrar) · Notebook · Formulário |

Mapas mentais, cronologias, cartões de estudo, painéis, infografias e mapas são variantes (`subtype`) destes tipos, não tipos novos. Ao lado destes quinze há tipos internos (competências, agentes, fluxos, cadernos, decisões; secção 6.7) e os quatro tipos do Hub (`source`, `recipe`, `topic`, `entity`; [relatório 10](10-hub-de-dados-e-conhecimento-partilhado.md)).

A regra de formato é sempre a mesma: **a fonte é um formato aberto, em texto e comparável linha a linha; DOCX, PPTX, XLSX, PDF, STL e 3MF são formatos de entrada e de saída, nunca a verdade.**

**Índice.** 2 Hoje · 3 Mercado · 4 Formatos em ascensão · 5 Definição e tipos · 6 Esquema normalizado e organizações · 7 Quadro branco · 8 3D e CAD · 9 Onde vivem na aplicação · 10 Partilha · 11 Segurança das aplicações · 12 Compatibilidade com Office · 13 Histórias de utilizador · 14 Roteiro · 15 Decisões em aberto · 16 Por confirmar · 17 Fontes

---

## 2. O que o Cortex tem hoje

Lido no código a 2026-12-16 (ramo `master`, commit `836e100`).

### 2.1 Mapa do que existe

| Tipo | Como é criado | Fonte guardada | Onde fica no disco | Versões | Ver e editar | Exportar |
|---|---|---|---|---|---|---|
| Documento (canvas `document`) | Ferramenta `canvas` do modelo | Markdown | `chat/canvases/<id>.json` (um JSON por canvas, com todas as versões lá dentro) | Até 50, com autor (`assistant` ou `user`) e hora | Cartão na resposta; Preview/Código; editor de texto com pré-visualização ao lado e botão "melhorar"; histórico com "Changes" (diff por linhas) e "Restore" | Markdown (`.md`); copiar |
| Aplicação (canvas `app`) | Ferramenta `canvas` com `kind: app` | Um HTML completo, ou um pacote JSON `{"lumoAppFiles":[…]}` com até 40 ficheiros | O mesmo ficheiro JSON do canvas | Até 50 | Painel lateral com separadores e divisão em dois; Preview/Código; janela própria; página "Apps (Preview)" | `.html` único ou `.zip`; ligação de partilha na rede local com código QR |
| Folha (canvas `sheet`) | Ferramenta `canvas` com `kind: sheet` | CSV; várias folhas separadas por linhas `## Sheet: Nome` | O mesmo ficheiro JSON do canvas | Até 50 | Grelha editável na resposta, com separadores por folha e "Add a sheet" | XLSX (todas as folhas) ou CSV (só a primeira); copiar como CSV; "Open in Google Sheets" (via área de transferência) |
| Diagrama | Bloco ` ```mermaid ` numa resposta ou num documento | Texto Mermaid dentro do Markdown | Não tem identidade própria: vive na mensagem ou no canvas | As do canvas, se estiver num | Preview/Código no próprio bloco | SVG e PNG |
| Diapositivos | Bloco Markdown com `marp: true` no cabeçalho | Markdown Marp | Como o diagrama: vive na mensagem ou no canvas | As do canvas, se estiver num | Todos os diapositivos uns por baixo dos outros; Preview/Código | Nenhuma (nem PDF, nem PPTX, nem modo de apresentação) |
| Imagem | Ferramenta `generate_image` (OpenAI, xAI, Together, ou servidor local AUTOMATIC1111); edição com `reference` | PNG | `chat/sandbox/<chat>/images/` | Não | Na resposta; ampliar; separador no painel | "Save a copy" |
| Vídeo gerado | Ferramenta `generate_video` (xAI) | MP4 | `chat/sandbox/<chat>/videos/` | Não | Leitor na resposta (com conversão para Ogg Theora em Linux sem H.264) | "Save a copy" |
| Animação | Ferramenta `make_animation` (HyperFrames em HTML, ou ManimGX em Python) | Código-fonte em `animations/<nome>/`, vídeo em `videos/` | Pasta de trabalho do chat | Não (mas a fonte fica e pode ser alterada numa chamada seguinte) | Leitor na resposta | "Save a copy" |
| Ficheiros de código executado | Ferramenta `run_code` (Python, JavaScript, Bash; bubblewrap ou contentor Podman "workbench") | Qualquer ficheiro (CSV, PNG de gráfico, XLSX via openpyxl, `.blend`…) | `chat/sandbox/<chat>/` | Não | Painel "Outputs"; `.md` desenhado, `.csv` em tabela (500 linhas), resto como texto | "Save a copy" |
| Conversa | — | JSON cifrado | `chat/conversations/` | — | — | Markdown, JSON, página web única; ligação de partilha local |
| Gravação de ecrã | "Ensinar uma tarefa" | Capturas só em memória, viram um rascunho de competência | Não fica guardada | — | — | — |

Ficheiros principais: `src-tauri/src/chat/toolkit/canvas.rs`, `sheets.rs`, `outputs.rs`, `sandbox.rs`, `workbench.rs`; `src-tauri/src/chat/multimedia/media.rs`, `videogen.rs`, `animation.rs`; `src-tauri/src/chat/commands/canvases_commands.rs`, `exports_commands.rs`; `src-tauri/src/chat/integrations/share.rs`; `webview/pages/app/canvas/*.ts`, `webview/pages/app/pages/apps.ts`.

### 2.2 O "registo de artefactos" que já existe não é isto

`src-tauri/crates/cortex-traces/src/registry.rs` tem uma tabela `artifacts` em `chat/traces.db` com `kind`, `id`, `status`, `version`, `hash`, `provenance`, `critical`, `loaded`, `used`, `created_at`, `last_used`. Hoje só regista **o que o assistente fez para si próprio**: competências (`skill`) e ferramentas de script (`script_tool`). Serve o ciclo de vida (aprovar, reformar o que não é usado), não guarda conteúdo e a base de dados não é cifrada.

É um bom ponto de partida para o armazém único (já tem hash, versão, proveniência e contagem de uso), mas os canvases, as imagens e os ficheiros da pasta de trabalho não passam por lá. A secção 6.7 propõe como juntar os dois.

### 2.3 O que está bem

- **Versões e diff já funcionam** para os três tipos de canvas, com restauro que cria uma versão nova (não apaga nada).
- **O modelo vê as edições da pessoa**: o texto atual de cada canvas entra no prompt de sistema (até 12 000 caracteres por canvas).
- **As aplicações correm isoladas**: `iframe` com `sandbox="allow-scripts allow-forms allow-modals allow-popups"`, origem opaca, sem acesso ao IPC do Tauri, servidas por um esquema próprio (`cortexapp://`) com CSP.
- **Partilha sem cloud**: página servida na rede local com token de 128 bits, validade e código QR.
- **A fonte das animações fica guardada**, o que permite pedir alterações.
- **A imagem do contentor "workbench" já traz Blender, matplotlib, pandas e openpyxl**, o que abre caminho a 3D e a ficheiros de escritório feitos por código.

### 2.4 O que falta ou está a meio

| # | Falha | Consequência |
|---|---|---|
| 1 | Um canvas pertence a **um** chat (`conversation_id`); não há ligação a Projeto, Agente ou tarefa de código | Não aparece nos "Ficheiros" do projeto; um agente não entrega artefactos |
| 2 | Dois sítios de armazenamento sem relação (JSON de canvases e pasta de trabalho) e um terceiro registo só para competências | Imagens, vídeos e ficheiros não têm versões, título, nem proveniência |
| 3 | O modelo **reescreve o canvas inteiro** a cada alteração (a ferramenta pede "Send the complete text each time") | Lento e caro em documentos longos; os concorrentes fazem edições dirigidas |
| 4 | O canvas é cortado a 12 000 caracteres no prompt | Documentos longos são editados às cegas |
| 5 | Mermaid e Marp são carregados de `cdn.jsdelivr.net` em tempo de execução | Não funcionam sem Internet, o que contraria "local-first" |
| 6 | A CSP das aplicações tem `connect-src https:` | Uma aplicação pode enviar dados para qualquer servidor; não há permissões por aplicação |
| 7 | As aplicações não têm armazenamento (origem opaca), nem acesso ao modelo, nem às Ligações | Não dá para fazer uma lista de tarefas que se lembre, nem um painel com dados vivos |
| 8 | Diapositivos sem identidade, sem modo de apresentação e sem exportação | Não serve para apresentar nem para entregar |
| 9 | Exportação de documentos só em Markdown | Sem DOCX, PDF ou ODT (a app já **lê** DOCX, PPTX, ODT e ODP para as bibliotecas) |
| 10 | Folhas são CSV puro: sem fórmulas, formatos, larguras ou gráficos; a importação de Excel corta às 5 000 linhas e perde fórmulas | Serve para tabelas, não para folhas de cálculo a sério |
| 11 | Editor de documentos é uma caixa de texto Markdown | Quem não conhece Markdown não consegue formatar |
| 12 | Limite de 50 versões por canvas, guardadas por inteiro no mesmo JSON | Ficheiros grandes; versões antigas perdem-se sem aviso |
| 13 | A página global chama-se "Resources", a das aplicações "Apps (Preview)" e mistura "Documents and sheets" | Três nomes para a mesma ideia; nenhum deles é "Artefactos" |
| 14 | Sem tipos: quadro branco, 3D, gráfico de dados com especificação, áudio como artefacto, notebook, formulário | — |
| 15 | Textos da interface destes painéis estão em inglês no código ("Created an app", "Download as Markdown") | Depende das traduções de R0 |


---

## 3. Como o mercado trata os artefactos (dezembro de 2026)

Marcas de confiança usadas nesta secção e na seguinte: **[V]** verificado numa página oficial lida a 2026-12-16; **[P]** visto só num resultado de pesquisa, página não aberta; **[M]** de memória, não verificado hoje. A quota de pesquisa esgotou-se a meio, por isso a Microsoft e alguns pontos da Google e da OpenAI têm menos verificação. Tudo o que é [P] ou [M] e pesa numa decisão está na lista "Por confirmar" (secção 16).

### 3.1 Os quatro grandes

**Claude (Anthropic)**

- "Artifacts" passou a ser o nome de tudo o que fica. Os artefactos de chat anteriores a 2026-09-16 são "legacy": funcionam, mas já não se criam. [V]
- Tipos com editor próprio: **Docs** (texto rico colaborativo, com separadores e gráficos), **Slides**, **Design** (maquetes, protótipos, sistemas de design), **Data** (painéis com dados vivos), **Sheets** (beta), **Whiteboards** (beta, desde 2026-11-10), **Motion** (beta, animação em MP4). Mais páginas e aplicações HTML livres, Markdown, código, SVG, Mermaid e React. [V]
- Vivem num painel ao lado do chat e numa biblioteca própria. O Claude Code publica o resultado de uma sessão num endereço privado que se atualiza no mesmo sítio; cada publicação é uma versão, com restauro. [V]
- Edição: direta nos editores; selecionar texto e "Edit with Claude"; @Claude em comentários; cada alteração atribuída a uma pessoa ou ao Claude. Não há vista de diff documentada. [V]
- Aplicações: origem isolada com CSP estrita (seis CDN para scripts, sem outros pedidos de rede, sem servidor). Armazenamento pessoal ou partilhado (100 MB e 25 000 documentos por artefacto). Chamam o modelo de dentro (paga o plano de quem vê) e chamam conectores MCP com a conta de quem vê, com aprovação por pessoa; a página nunca vê credenciais. [V]
- Ficheiros reais (DOCX, PPTX, XLSX, PDF): escritos por código num contentor privado, guiado por Agent Skills (Word, Excel, PowerPoint, PDF); 30 MB por ficheiro. [V]
- Partilha: privado por omissão; papéis Leitor, Comentador, Contribuidor, Editor; ligação pública controlada pelo administrador; "Duplicar" para o próprio espaço. [V]
- Exportação: Docs → DOCX, PDF, MD, HTML, TXT, Google Docs; Slides → PPTX, PDF, Google Slides; Design → ZIP, PDF, PPTX, HTML, PNG; Motion → MP4. [V]
- **"Install as app"** (beta, 2026-11-24): um artefacto instala-se como aplicação de Mac ou Windows (não Linux), com ícone, janela própria, barra de menus, notificações e atalhos. Três níveis: o que faria num navegador; permissões de aplicação; acesso total ao computador (só para aplicações feitas pela própria pessoa ou pela sua organização). **A permissão vale só para a versão atual: cada atualização volta a perguntar.** Docs, Slides e Sheets não se instalam. [V]
- Tudo na cloud da Anthropic; não disponível em contas com retenção zero ou HIPAA. [V]

**ChatGPT (OpenAI)**

- O **Canvas foi retirado** (nota de 2026-05-28) e substituído por "blocos de escrita" e "blocos de código" na conversa, mais um editor em ecrã inteiro. [V]
- Superfícies novas: **Space** (substitui a Library: "casa de páginas, diapositivos, imagens e ficheiros"), **Pages** (2026-09-29, coeditadas, com modelos), **Slides** (2026-10-16), **Sites** (aplicações web completas) e **Work** (agente). [V]
- Outros tipos: documentos, folhas, PDF, pré-visualização HTML, LaTeX com PDF ao vivo, gráficos interativos, questionários, cartões de estudo, diagramas, imagens. Vídeo (Sora) [M].
- Edição: "anotações" — selecionar parte de uma pré-visualização e pedir uma alteração só ali — em código, Markdown, sites, documentos, folhas e apresentações. Não encontrei histórico de versões para Pages e Slides. [V]
- Sites: servidor a sério — base de dados de 10 GB por site, ficheiros, segredos, "Sign in with ChatGPT", ligações do visitante com aprovação, domínios próprios; "guardar versão" separado de "publicar"; o restauro cobre o código, não os dados. Um Site pode servir um servidor MCP. [V]
- Ficheiros reais: criados pelo agente "na cloud"; suplementos para Word, Excel, PowerPoint e Google Sheets editam no próprio programa. [V]
- "Plugins" (desde 2026-07-09) juntam competências, servidores MCP e interface; as ferramentas MCP devolvem recursos de interface. [V]
- Armazenamento na cloud com quotas por plano (500 MB a 100 GB). [V]

**Gemini e Gemini Notebook (Google)**

- **Canvas**: documentos (com LaTeX), código, aplicações, diapositivos. A partir de um documento: apresentação, visual à medida, aplicação, resumo em áudio, questionário, infografia, página web. [V]
- Edição direta com barra de ferramentas; selecionar e pedir; versão anterior e seguinte; "mostrar alterações recentes" no código. [V]
- Aplicações com funções do Gemini lá dentro (texto e imagem) e dados que persistem entre sessões e dispositivos. Quem tiver a ligação pública vê **e altera** os dados da aplicação. [V]
- Exportação para Google Docs, Google Slides, PDF e Colab. [V]
- O NotebookLM aparece nas páginas de ajuda como **Gemini Notebook**. O "Studio" produz resumos em áudio e em vídeo, mapas mentais, relatórios, cartões e questionários, infografias, apresentações, sites e banda desenhada. Rever uma apresentação gera um conjunto novo de diapositivos; o PPTX sai, segundo relatos, com os diapositivos como imagens. [V], [P] para o último ponto.

**Microsoft Copilot**

- A edição agêntica dentro do Word, Excel e PowerPoint ficou disponível para todos a 2026-04-22: ações em vários passos, revisíveis e reversíveis. No Word, o Copilot edita com o registo de alterações ligado. [V]
- Agentes de Word, Excel e PowerPoint no chat criam ficheiros novos; os agentes do Agent Builder geram ficheiros Office, gráficos e código com execução de código. [V]
- O Copilot Cowork assenta no Claude Cowork e aceita competências em `.md`, `.zip` ou `.skill`. [V]
- Tudo fica no OneDrive e no SharePoint, com permissões, etiquetas de sensibilidade e retenção do inquilino. [V]
- Pages, Create, Researcher/Analyst, App Builder: [M], nenhuma página lida.

### 3.2 Outros produtos comerciais

| Produto | O que faz com artefactos | Fonte |
|---|---|---|
| **Mistral (Canvas, "Vibe Work")** | Texto, tabelas, código e apresentações; pré-visualiza HTML, React, Mermaid e **Marp**. Edição direta, pedido sobre uma passagem selecionada, setas de versão, vista de alterações e restauro; vários canvases em separadores. Exporta PowerPoint, CSV/Excel, PDF, PNG, SVG, Markdown, HTML (sem DOCX). "Vibe Slides" (pago, pré-visualização) faz PPTX nativo com formas, tabelas e gráficos, e aceita modelos `.pptx`. | [V] |
| **Perplexity** | Chama-lhes "assets": documentos (DOCX, PDF), folhas (XLSX), apresentações (PPTX, HTML), aplicações (HTML). Painel lateral; edição só por novo pedido; versões por sessão. | [V] |
| **Manus** | Apresentações em PPTX nativo, PDF e "Web Slides", com notas do orador e modelos `.pptx`. Sites e aplicações com servidor gerido, base de dados, ficheiros, publicação, domínios e sincronização com o GitHub. "Manus Studio" trabalha numa pasta local. | [V], índice da documentação |
| **Genspark** | Diapositivos página a página num canvas; três formas de editar: selecionar um elemento e juntá-lo ao chat, desenhar anotações que ficam em fila, e editor manual. Exporta PDF e PPTX. | [V] |
| **v0, Bolt, Lovable, Replit** | A aplicação é o artefacto. Pacote igual em todos: base de dados gerida, autenticação, ficheiros, publicação, domínio, sincronização com o GitHub, histórico com reversão. O Replit também faz apresentações, visualizações, canvases de design e vídeos animados. | [V] índices; v0 só [P] |
| **Notion AI** | O artefacto é o próprio espaço: agentes criam e alteram páginas e bases de dados. Em 2026: edições sugeridas para aprovação, histórico de versões com autoria, competências em `SKILL.md`. | [V] |

### 3.3 Código aberto

| Produto (licença) | Artefactos | O que falta |
|---|---|---|
| **Open WebUI** (licença própria, com obrigação de manter a marca) | HTML, SVG e visualizações JS num `iframe` isolado ao lado do chat; Mermaid; seletor de versão por revisão do modelo. Código em Pyodide no navegador ou Jupyter. Notas com edição de uma seleção pelo modelo. | Edição direta de artefactos; partilha; histórico nas notas. [V] |
| **LibreChat** (MIT [M]) | React, HTML, SVG, Markdown e Mermaid em painel lateral, via Sandpack. O separador de código é editável e grava na mensagem. Interpretador de código como serviço à parte. | Partilha; edição de tipos não-código. [V] |
| **LobeHub** (licença comunitária própria) | Artefactos ao estilo do Claude desde 2024; "Pages" em Markdown com agente ao lado. | Estado de 2026 por confirmar. [V]/[P] |
| **Onyx** (edição comunitária MIT) | "Craft": agente com pasta de trabalho isolada por sessão; produz apresentações, relatórios, folhas, documentos, imagens e aplicações web; painel com Outputs, All Files e Apps; partilha Privado ou Organização. | Precisa de servidor. [V] |
| **AnythingLLM** (MIT) | Competência de geração de documentos (texto, PDF, Excel, Docx, PowerPoint) e de gráficos. | Sem painel de artefactos. [V] |
| **Jan** (Apache-2.0) | Desde a v0.8.3 (2026-06-24): HTML e SVG, experimental e desligado por omissão; origem opaca, rede bloqueada por CSP. | Sem edição, versões ou exportação. [V] |
| **big-AGI** (MIT) | Diagramas e gráficos automáticos; "Beam" compara modelos (não é um sistema de artefactos). | — [V] |
| **Kortix (ex-Suna)** (Elastic License 2.0, não é código aberto OSI) | Cada sessão tem um computador na cloud; os agentes constroem e alojam sites com versões e reversão. | Não é local. [V] |
| **OpenHands** (MIT) | Ficheiros na pasta de trabalho de um contentor por conversa. | Sem conceito de artefacto de documento. [V] |
| **Excalidraw** (MIT) | Quadro branco; no pacote aberto, Mermaid → formas editáveis. Texto-para-diagrama só no serviço alojado. Servidor MCP oficial que mostra diagramas dentro de clientes de chat. | — [V] |
| **tldraw** (licença própria, exige chave em produção) | Kit de agente: o modelo vê captura e formas simplificadas e edita por ações. "Make Real" arquivado em fevereiro de 2026. | Incompatível com GPL (secção 7). [V] |

### 3.4 Matriz de comparação

Legenda: ● tem · ◐ parcial ou em beta · ○ não tem · ? não confirmado.

| | Claude | ChatGPT | Gemini | Copilot | Mistral | Open WebUI | LibreChat | Onyx | **Cortex hoje** | **Cortex proposto** |
|---|---|---|---|---|---|---|---|---|---|---|
| Documento com editor próprio | ● | ● | ● | ● (Word) | ● | ◐ (Notas) | ○ | ◐ | ◐ (Markdown) | ● |
| Folha de cálculo | ◐ | ● | ◐ (Sheets) | ● (Excel) | ◐ | ○ | ○ | ● | ◐ (CSV) | ● |
| Apresentação | ● | ● | ● | ● (PowerPoint) | ● | ○ | ○ | ● | ◐ (Marp só a ver) | ● |
| Aplicação HTML | ● | ● (Sites) | ● | ? | ● | ● | ● | ● | ● | ● |
| Aplicação com armazenamento | ● | ● | ● | ? | ? | ○ | ○ | ? | ○ | ● |
| Aplicação chama o modelo | ● | ? | ● | ? | ? | ◐ | ○ | ? | ○ | ● |
| Aplicação chama conectores | ● | ● | ? | ? | ? | ○ | ○ | ○ | ○ | ● |
| Diagrama (Mermaid) | ● | ● | ● | ? | ● | ● | ● | ? | ● | ● |
| Quadro branco | ◐ | ○ | ? | ? | ○ | ○ | ○ | ○ | ○ | ● |
| Painel com dados vivos | ● | ◐ (Sites) | ◐ | ? | ? | ◐ | ○ | ● | ○ | ◐ |
| Imagem | ● | ● | ● | ● | ● | ● | ● | ● | ● | ● |
| Vídeo ou animação | ◐ | ● | ● | ? | ? | ○ | ○ | ○ | ● | ● |
| Resumo em áudio | ? | ? | ● | ● | ○ | ○ | ○ | ○ | ○ (só ler em voz alta) | ● |
| 3D e CAD com visualizador próprio | ○ | ○ | ○ | ○ | ○ | ○ | ○ | ○ | ○ | ● |
| Edição direta pela pessoa | ● | ● | ● | ● | ● | ○ | ◐ (código) | ? | ◐ | ● |
| Edição dirigida a uma seleção | ● | ● | ● | ● | ● | ◐ | ○ | ? | ○ (reescreve tudo) | ● |
| Histórico de versões | ● | ◐ | ● | ● | ● | ◐ | ◐ | ? | ● (50) | ● |
| Vista de diferenças | ○ | ○ | ◐ | ● (Word) | ● | ○ | ○ | ? | ● | ● |
| Biblioteca fora do chat | ● | ● | ◐ (Drive) | ● (OneDrive) | ? | ○ | ○ | ● | ◐ ("Resources") | ● |
| Exporta DOCX / PPTX / XLSX / PDF | ● | ● | ◐ (via Google) | ● | ◐ (sem DOCX) | ○ | ◐ | ● | ◐ (só XLSX) | ● |
| Partilha do artefacto sozinho | ● | ● | ● | ● | ● | ○ | ○ | ● | ◐ (rede local) | ● |
| Comentários e coedição | ● | ● | ◐ | ● | ? | ○ | ○ | ○ | ○ | mais tarde |
| Dados no computador da pessoa | ○ | ○ | ○ | ○ | ○ | ● | ● | ● | ● | ● |
| Formato-fonte aberto e legível | ○ | ○ | ○ | ◐ (OOXML) | ◐ (Marp) | ◐ | ◐ | ? | ● | ● |
| Esquema de metadados e proveniência publicado | ○ | ○ | ○ | ◐ (etiquetas M365) | ○ | ○ | ○ | ○ | ○ | ● |

Nota: as células dos produtos alheios resumem as secções 3.1 a 3.3. As de imagem, vídeo e áudio em Copilot, Open WebUI, LibreChat e Onyx vêm de memória ([M]).

### 3.5 O que tirar daqui

1. **O canvas genérico acabou; ganharam os tipos com editor próprio.** A OpenAI retirou o Canvas e a Anthropic congelou os artefactos antigos. Os dois passaram a ter Docs/Pages, Slides, Sheets, Design e Data como produtos distintos.
2. **A casa dos artefactos é uma biblioteca fora do chat** (Artifacts, Space, Drive, OneDrive). O chat é uma porta de entrada.
3. **Editar uma seleção é universal.** Todos os comerciais têm "seleciona e pede". O Cortex ainda reescreve o canvas inteiro.
4. **Três canais de edição**: conversa, seleção com pedido, e mão direta. Alguns juntam um quarto: anotar por cima e aplicar em lote (Genspark, Lovable).
5. **Os artefactos tornaram-se aplicações** com armazenamento, chamadas ao modelo e conectores, sempre com a identidade e a quota de quem vê e com aprovação por pessoa.
6. **Duas vias para ficheiros Office**: código numa caixa de areia guiado por competências (Claude, Onyx, AnythingLLM), ou agentes dentro do editor nativo (Microsoft, suplementos da OpenAI). PPTX nativo está a substituir a conversão a partir de HTML (Manus, Mistral).
7. **"Remisturar" copia o código, nunca os dados nem os segredos.**
8. **O diff é raro.** O Cortex e a Mistral têm; o Word tem o registo de alterações. É uma vantagem a manter.
9. **Ninguém é local-first.** Tudo fica na cloud do fornecedor, em formatos próprios, e os clientes regulados perdem estas funções. Entre os de código aberto, nenhum junta: edição direta de tipos não-código, edições dirigidas, biblioteca fora do chat, aplicações com modelo e ligações, e exportação Office sem servidor.
10. **Ninguém publica o esquema.** Nenhum produto visto documenta um formato aberto de metadados e proveniência dos seus artefactos. É aqui que o Cortex se pode distinguir: **tipos diferentes, um só esquema**, em ficheiros que a pessoa (ou a organização) possui.

---

## 4. Formatos em ascensão

O dono pediu para ver que formatos os produtos de IA estão a adotar cada vez mais. A tabela junta quem os lança, que formato está por baixo e o que o Cortex deve fazer. As marcas [V], [P] e [M] são as da secção 3.

### 4.1 Normas entre fornecedores (o que se consolidou em 2026)

| Norma | Estado | O que interessa ao Cortex |
|---|---|---|
| **MCP Apps** (extensão `io.modelcontextprotocol/ui`) | Estável desde 2026-01-26; na versão MCP 2026-07-28 é uma das extensões oficiais, ao lado de Tasks. Nasceu do MCP-UI e do Apps SDK da OpenAI. Clientes: Claude, ChatGPT, VS Code, Goose. [V]/[P] | **É a norma de facto para interface dentro do chat**: HTML num `iframe` isolado, com mensagens entre a página e o anfitrião. A caixa de areia das aplicações do Cortex deve falar este protocolo, para que uma Ligação MCP possa mostrar a sua interface e para que as aplicações do Cortex usem o mesmo canal. |
| **Agent Skills** (`SKILL.md` numa pasta com scripts e recursos) | Especificação em agentskills.io; doada à Agentic AI Foundation a 2026-10-22; adotada por ChatGPT, Cursor, GitHub Copilot, VS Code, Notion, Microsoft. [V]/[P] | O Cortex já guarda competências assim. Manter, e tratá-las como artefactos (secção 6.7). |
| **A2A 1.0** (Agent2Agent) | Um "Artifact" é o resultado de uma tarefa, composto por partes (texto, referência a ficheiro, dados estruturados). [V] | O envelope da secção 6 deve conseguir ser enviado como Artifact A2A: título, descrição, partes, metadados. |
| **A2UI 1.0** (Google) | Árvore de componentes em JSON, com desenhadores para Lit, Angular, React, Flutter e SwiftUI; Apache-2.0. [V] | Alternativa declarativa ao HTML livre: mais segura (sem código), menos expressiva. Observar; útil para formulários e cartões simples. |
| **AG-UI** (CopilotKit) | Transporte de eventos entre agente e interface, que leva A2UI. [P] | Observar. |
| **C2PA** (Content Credentials) | 2.3 publicada em janeiro de 2026; um guia oficial de julho fala em 2.4. [P] | Preservar e marcar (secção 6.2). |
| **JSON Canvas 1.0** | Especificação de 2024-03-11, MIT; adotada por Obsidian, Kinopio, Flowchart Fun e outros. [V] | Formato de troca dos quadros brancos (secção 7). |

### 4.2 Formatos de artefacto

| Formato | Quem o lança | Formato por baixo | Cortex |
|---|---|---|---|
| Interface gerada dentro da conversa (widgets) | Claude, ChatGPT (plugins), VS Code, Goose | MCP Apps: HTML em `iframe` | **Essencial** (como parte do tipo Aplicação) |
| Aplicações que chamam o modelo | Claude, Gemini Canvas [V]; Poe [M] | HTML + ponte para o anfitrião | **Essencial** |
| Documentos vivos coeditados por pessoa e modelo | Claude Docs, ChatGPT Pages, Gemini Canvas, Notion | Próprio; exportam DOCX, PDF, MD | **Essencial** (Documento com edição dirigida; coedição entre pessoas fica para mais tarde) |
| Painéis com dados vivos por conectores | Claude Data (geral desde 2026-11-10) [P]; ChatGPT Sites; Onyx Craft | HTML + conectores | **A seguir** (Aplicação com acesso a Ligações) |
| Artefactos de design (maquetes, protótipos) | Claude Design, Figma Make, Google Stitch [M], v0 [M], Canva [M] | HTML/React ou camadas Figma | **Mais tarde** (uma Aplicação HTML já cobre o protótipo; não fazer editor de design) |
| Explicadores e simulações interativas | Gemini (vista dinâmica) [P]; Claude e ChatGPT [M] | HTML/JS gerado | **Essencial** (é uma Aplicação com `subtype: explainer`) |
| Infografias | Gemini Notebook, Gemini Canvas [V] | Imagem ou HTML | **A seguir** (Imagem SVG ou Página) |
| Mapas mentais | Gemini Notebook [V]; Drawnix | Próprio; abertos: Markmap (Markdown), OPML, FreeMind | **A seguir** (Diagrama com `subtype: mindmap`, fonte Markdown/Mermaid) |
| Resumos em áudio e podcasts | Gemini Notebook, Gemini Canvas [V]; Copilot Notebooks [P] | Áudio; guião por baixo | **A seguir** (guião em Markdown + Kokoro pt-PT; alinha com R7) |
| Resumos em vídeo | Gemini Notebook [V]; Claude Motion [P] | MP4 | **Mais tarde** (a ferramenta `make_animation` já dá a base) |
| Vídeo curto gerado | Sora, Veo [M]; xAI (já no Cortex) | MP4 | **Mais tarde** (já existe; só falta ser artefacto) |
| Cartões de estudo e questionários | Gemini Notebook, Gemini Canvas, ChatGPT [V] | Próprio; abertos: CSV, Anki `.apkg` | **A seguir** (Dados com `subtype: flashcards` + aplicação-modelo para estudar; exporta CSV para o Anki) |
| Formulários e inquéritos | Vários [M] | JSON Schema | **Mais tarde** |
| Bases de dados e tabelas (tipo Notion ou Airtable) | Notion [V]; Airtable [M] | Próprio | **Não** como tipo novo: a Folha com esquema de colunas (Frictionless) cobre |
| Notebooks (código e resultado) | Colab, Deepnote, marimo [M] | `.ipynb` (JSON); marimo em `.py` | **Mais tarde** |
| Mapas e dados geográficos | [M] | GeoJSON + MapLibre | **Mais tarde** (Dados com `subtype: map`) |
| Cronologias e Gantt | Claude Whiteboards (cronologia) [V] | Mermaid `gantt`/`timeline` | **Essencial** de graça (já é Mermaid) |
| Calendários e planos | [M] | iCalendar `.ics` | **A seguir** como exportação de um plano; não é tipo |
| Rascunhos de email | Vários, via conectores | `.eml` ou rascunho na caixa | **Não** como artefacto: é uma ação de uma Ligação |
| Quadros brancos | Claude Whiteboards (beta) [V]; Miro, FigJam e Excalidraw via MCP [V] | Próprio; abertos: `.excalidraw`, JSON Canvas | **A seguir** (secção 7) |
| 3D e CAD | Nenhum assistente tem visualizador próprio; cenas three.js dentro de aplicações HTML | GLB, STL, 3MF; OpenSCAD | **A seguir** (secção 8) |
| Competências, agentes e fluxos partilháveis | Agent Skills (todos); plugins do Claude e do ChatGPT [V] | `SKILL.md`; JSON de fluxos | **Essencial** como tipos internos (secção 6.7) |
| Conjuntos de dados | [M] | CSV, Parquet; Croissant (JSON-LD) | **A seguir** (tipo Dados, descrito com Frictionless) |

### 4.3 Três tendências que mudam o desenho

1. **Do "código que se vê" para "tipos que se editam".** O mercado deixou de tratar tudo como HTML num painel. Para o Cortex: cada tipo essencial precisa do seu editor direto, mesmo simples.
2. **A interface dentro do chat tem norma (MCP Apps).** Não inventar um protocolo próprio entre a aplicação e o anfitrião.
3. **As competências viraram artefactos portáteis entre fornecedores.** O mesmo vai acontecer aos outros tipos; quem tiver um esquema aberto primeiro tem a vantagem.

---

## 5. Proposta: definição e tipos

### 5.1 Definição

> **Artefacto**: um resultado de trabalho durável, com **identidade** (um id que não muda), um **tipo** (de uma lista fechada), uma **fonte** num formato aberto, **versões**, um **desenhador** que o mostra, e **proveniência** (quem o criou, onde, a partir de quê).

O que **não** é um artefacto:

| Não é | Porquê | O que é |
|---|---|---|
| Uma mensagem de chat | Passa; não tem versões nem vida fora da conversa | Parte de um Chat |
| Um ficheiro anexado ou uma biblioteca de ficheiros | Entra, não sai; o Cortex não é o autor | Ficheiro de referência (pode ser **fonte** de um artefacto) |
| Um ficheiro solto na pasta de trabalho de um chat | É rascunho do código executado | Passa a artefacto quando é "guardado" (pela pessoa, ou pelo modelo ao entregá-lo) |
| Um ficheiro de um repositório | A verdade é o git | Código do Repositório |
| Uma exportação (o PDF, o DOCX) | É derivada e refaz-se | Exportação de um artefacto, registada no manifesto |
| Uma conversa | É a origem | Chat |

Teste rápido, para a equipa: **"A pessoa vai querer voltar a isto daqui a um mês, sem se lembrar do chat onde nasceu?"** Se sim, é um artefacto.

### 5.2 Mapa dos tipos

```mermaid
mindmap
  root(("Artefacto"))
    Texto
      Documento
      Apresentação
      Página web e relatório
      Código e ficheiros
    Números
      Folha de cálculo
      Dados e gráficos
      Notebook
    Visual
      Imagem
      Diagrama
      Quadro branco
      3D e CAD
    Tempo
      Áudio
      Vídeo e animação
    Interativo
      Aplicação
      Formulário
    Internos
      Competência
      Agente e fluxo
      Caderno e decisão
      Fonte, receita, tópico e entidade do Hub
```

### 5.3 Os tipos, um a um

Prioridade: **E** essencial · **S** a seguir · **T** mais tarde. Esforço: **P** pequeno (dias) · **M** médio (1 a 3 semanas) · **G** grande (mais de 3 semanas). As licenças foram lidas nos repositórios e registos a 2026-12-16, salvo indicação [M].

| Tipo (`type`) | Fonte canónica | Desenhador e editor | Como se edita | Importa | Exporta | Onde corre | Prio. | Esf. |
|---|---|---|---|---|---|---|---|---|
| **Documento** (`document`) | Markdown (CommonMark + tabelas, notas, fórmulas KaTeX) + `recursos/` | `marked` (já existe) para ver; **Tiptap** (núcleo MIT) como editor com formatação; alternativa Milkdown (MIT) | Pessoa: editor com formatação, sem ver Markdown. Modelo: operações por âncora de texto. Diff por linhas (existe) e por palavras | DOCX, ODT, HTML, PDF (texto), TXT | DOCX, ODT, EPUB (Pandoc, externo); PDF (**Typst**, Apache-2.0, crate Rust); HTML; MD | Webview; Typst em Rust; Pandoc em processo à parte | **E** | M |
| **Folha de cálculo** (`sheet`) | CSV por folha + `datapackage.json` (tipos) + `formulas.json` (fórmulas e formatos) | **IronCalc** (MIT ou Apache-2.0; motor em Rust, com WASM) para fórmulas; a grelha atual para tabelas simples. Alternativa: Univer (núcleo Apache-2.0, mas importação e exportação XLSX são pagas) | Pessoa: grelha. Modelo: `set_cells` por intervalo, `add_sheet`, `add_column`. Diff por célula | XLSX, XLS, ODS, CSV (`calamine`, já existe) | XLSX (`rust_xlsxwriter`, já existe), ODS, CSV | Rust e webview | **E** | M (com fórmulas: G) |
| **Apresentação** (`slides`) | Markdown Marp (`---` separa diapositivos; tema em CSS; notas do orador em comentários) | **marp-core** (MIT), incluído na app; modo de apresentação em ecrã inteiro | Pessoa: editar o texto de um diapositivo, reordenar, trocar de tema. Modelo: operações por diapositivo. Diff por diapositivo | PPTX, ODP (texto, imagens, notas) | PDF e HTML (Marp + impressão); PPTX editável (**PptxGenJS**, MIT); PPTX fiel (imagens) | Webview (`iframe`) | **E** | M |
| **Aplicação** (`app`) | Pasta de ficheiros HTML, CSS, JS (em vez do pacote JSON atual) + `capabilities` no manifesto | `iframe` isolado (existe) + ponte MCP Apps (secção 11) | Pessoa: ver o código (avançado). Modelo: operações por ficheiro, com substituição dirigida. Diff por ficheiro | ZIP, HTML único | HTML único, ZIP; artefacto completo | `iframe` isolado | **E** | M (ponte e permissões) |
| **Imagem** (`image`) | PNG, JPEG, WebP ou **SVG**; para as geradas, `prompt.json` (pedido, modelo, semente, imagem de referência) | `<img>`; SVG saneado com DOMPurify | Pessoa: recortar, rodar (mais tarde). Modelo: nova versão com a anterior como referência (existe como `reference`) | Qualquer imagem | PNG, JPEG, WebP, SVG, PDF | Webview; geração no fornecedor ou local | **E** | P |
| **Diagrama** (`diagram`) | Texto **Mermaid** (MIT); `subtype`: fluxograma, sequência, classes, Gantt, cronologia, mapa mental | Mermaid incluído na app. Alternativas: D2 (MPL-2.0, com WASM), Graphviz WASM (MIT) | Pessoa: fonte com pré-visualização ao lado. Modelo: reescreve (são textos curtos). Diff por linhas | Mermaid, texto | SVG, PNG (existe), PDF | `iframe` isolado | **E** | P |
| **Código e ficheiros** (`code`) | O próprio ficheiro de texto, com a linguagem no manifesto | Realce de sintaxe; **CodeMirror 6** (MIT) para editar | Pessoa: editor. Modelo: substituições dirigidas. Diff por linhas | Qualquer texto | O ficheiro; ZIP | Webview | **E** | P |
| **Quadro branco** (`whiteboard`) | `.excalidraw` (JSON) | **Excalidraw** (MIT), dentro do `iframe` | Pessoa: manipulação direta. Modelo: operações por id (secção 7). Diff por formas | `.excalidraw`, JSON Canvas, Mermaid | SVG, PNG, JSON Canvas | `iframe` isolado | **S** | M |
| **Dados e gráficos** (`data`) | Dados: CSV, JSON ou Parquet + `datapackage.json`. Gráfico: especificação **Vega-Lite** (BSD-3) em JSON, que aponta para os dados | Vega-Lite para gráficos; tabela para dados. Alternativa: ECharts (Apache-2.0) | Pessoa: trocar tipo de gráfico, eixos, filtro. Modelo: altera a especificação. Diff de JSON | CSV, JSON, Parquet, XLSX | SVG, PNG, CSV, HTML interativo | Webview; consultas grandes em Rust | **S** | M |
| **3D e CAD** (`model3d`) | **OpenSCAD** (`.scad`) com parâmetros no topo, quando é paramétrico; **GLB** quando é uma malha gerada | **three.js** (MIT) para ver; **OpenSCAD em WASM** para gerar (secção 8) | Pessoa: controlos dos parâmetros; fonte (avançado). Modelo: edita o `.scad`. Diff por linhas da fonte | STL, 3MF, OBJ, GLB, STEP (ver) | STL, 3MF, GLB, PNG; "Abrir no fatiador" | Web Worker no `iframe` | **S** | G |
| **Página web e relatório** (`page`) | HTML único e autocontido (sem scripts, ou só os da app) | `iframe` isolado, sem rede | Modelo reescreve secções; pessoa edita texto (mais tarde) | HTML | HTML, PDF | `iframe` isolado | **S** | P |
| **Áudio** (`audio`) | Guião em Markdown (a fonte) + áudio em Opus ou WAV (o derivado); gravações: o ficheiro | Leitor com forma de onda (**wavesurfer.js**, BSD-3) e guião ao lado | Pessoa: edita o guião e volta a gerar. Modelo: edita o guião | MP3, WAV, Opus, M4A | Opus, MP3, WAV; guião em MD | **Kokoro** pt-PT (Apache-2.0) local, ou fornecedor | **S** | M |
| **Vídeo e animação** (`video`) | Animação: o código-fonte (HTML ou Python, já guardado em `animations/`). Vídeo gerado: MP4 + `prompt.json` | Leitor (existe) | Modelo edita a fonte e volta a desenhar (existe) | MP4, WebM | MP4, WebM, GIF | HyperFrames, Manim, ffmpeg (externos, já usados) | **T** (integrar) | P |
| **Notebook** (`notebook`) | `.ipynb` (JSON, norma Jupyter) ou marimo `.py` | Células com resultado; **Pyodide** (MPL-2.0) ou o contentor "workbench" | Pessoa e modelo por célula. Diff por célula | `.ipynb`, `.py` | `.ipynb`, HTML, PDF | Pyodide no `iframe`, ou contentor | **T** | G |
| **Formulário** (`form`) | JSON Schema + esquema de interface | **JSON Forms** (MIT); respostas guardadas como Dados | Pessoa: campos. Modelo: edita o esquema | JSON Schema | HTML único, CSV das respostas | `iframe` isolado | **T** | M |

Variantes que **não** são tipos novos (usam `subtype`):

| Pedido | Tipo | `subtype` | Nota |
|---|---|---|---|
| Mapa mental | Diagrama | `mindmap` | Mermaid `mindmap`; exporta Markdown em tópicos e OPML |
| Cronologia, Gantt | Diagrama | `timeline`, `gantt` | Mermaid |
| Cartões de estudo, questionário | Dados | `flashcards`, `quiz` | CSV (frente, verso, etiquetas) + aplicação-modelo de estudo; exporta para o Anki |
| Infografia | Imagem (SVG) ou Página | `infographic` | — |
| Painel | Aplicação | `dashboard` | Com `connections` e hora da última atualização |
| Explicador interativo, simulação | Aplicação | `explainer` | — |
| Mapa | Dados | `map` | GeoJSON; desenhador MapLibre (mais tarde) |
| Plano com datas | Documento ou Diagrama | `plan` | Exporta `.ics` |
| Resumo em áudio, podcast | Áudio | `overview` | Deriva de outro artefacto |
| Relatório de execução de um agente | Documento | `run-report` | Com ligação à gravação |
| Gravação do ecrã do agente | Vídeo | `run-recording` | A partir de R6 |

### 5.4 Modelo de dados

```mermaid
classDiagram
  class Artefacto {
    +id: UUIDv7
    +type: Tipo
    +subtype: texto
    +title: texto
    +visibility: Visibilidade
    +classification: Classificacao
    +tags: lista
    +head: hash
  }
  class Versao {
    +n: inteiro
    +hash: sha256
    +parents: lista de hash
    +at: data
    +note: texto
  }
  class Blob {
    +hash: sha256
    +bytes: inteiro
    +mediaType: texto
  }
  class Autor {
    +kind: texto
    +id: texto
    +onBehalfOf: texto
  }
  class Origem {
    +chat: id
    +project: id
    +codeTaskId: id
    +agentRun: id
  }
  class Exportacao {
    +format: texto
    +fromVersion: hash
    +tool: texto
  }
  class Capacidades {
    +requested: lista
    +granted: lista
    +grantedForVersion: hash
  }
  class Medicoes {
    +loaded: inteiro
    +used: inteiro
    +lastUsed: data
    +status: texto
  }
  Artefacto "1" --> "1..*" Versao : tem
  Versao "1" --> "1..*" Blob : aponta para
  Versao "*" --> "1" Autor : feita por
  Artefacto "1" --> "1" Origem : nasceu em
  Artefacto "*" --> "*" Artefacto : derivado de
  Artefacto "1" --> "*" Exportacao : gerou
  Artefacto "1" --> "0..1" Capacidades : pede
  Artefacto "1" --> "1" Medicoes : medido em traces
```

`Medicoes` é a tabela `artifacts` que já existe em `cortex-traces`; o resto é o manifesto da secção 6.

### 5.5 Ciclo de vida

```mermaid
sequenceDiagram
  participant P as Pessoa
  participant C as Chat
  participant M as Modelo
  participant A as Armazém de artefactos
  participant D as Desenhador no painel
  participant X as Conversor

  P->>C: "Faz um plano de marketing"
  C->>M: pedido com contexto do projeto
  M->>A: criar artefacto (tipo documento, fonte Markdown)
  A-->>C: id e versão 1
  C->>D: abrir no painel lateral
  P->>D: edita um parágrafo à mão
  D->>A: gravar versão 2 (autor: pessoa)
  P->>D: seleciona uma secção e pede "encurta isto"
  D->>C: pedido com referência à seleção
  C->>M: fonte atual e seleção
  M->>A: operação dirigida (substituir intervalo)
  A-->>D: versão 3 e alterações
  D-->>P: mostra o diff com "Aceitar" e "Desfazer"
  P->>D: "Descarregar Word"
  D->>X: converter versão 3 para DOCX
  X->>A: registar exportação (derivada da versão 3)
  X-->>P: ficheiro DOCX
  P->>A: mover para o projeto e partilhar
```

---

## 6. Esquema normalizado e preparação para organizações

Esta é a tese central do relatório: **tipos diferentes, um só esquema.** Um documento, uma folha, um modelo 3D e uma competência são coisas muito diferentes de mostrar e de editar, mas descrevem-se todos da mesma maneira. Se essa descrição for igual desde o primeiro dia, o que uma pessoa cria sozinha no portátil já está organizado para, mais tarde, ser centralizado, partilhado e transformado dentro de uma organização, sem migração nem limpeza.

### 6.1 O envelope (manifesto) de um artefacto

Cada artefacto tem um ficheiro `artifact.json` com o mesmo esquema, seja qual for o tipo. O conteúdo fica ao lado, no formato aberto do tipo.

```json
{
  "$schema": "https://cortex.example/schemas/artifact/1.json",
  "schemaVersion": 1,
  "id": "0193c8a2-7b1e-7c44-9a53-2f6d1e8b4a10",
  "type": "document",
  "subtype": "report",
  "title": "Plano de marketing 2027",
  "description": "Plano anual da loja, com orçamento por canal.",
  "language": "pt-PT",
  "tags": ["marketing", "2027"],
  "source": {
    "path": "fonte/documento.md",
    "format": "markdown",
    "mediaType": "text/markdown",
    "entry": true
  },
  "assets": [
    { "path": "recursos/grafico-canais.svg", "mediaType": "image/svg+xml", "hash": "sha256:9f2c…" }
  ],
  "head": "sha256:4be1…",
  "versions": [
    {
      "n": 1,
      "hash": "sha256:a17d…",
      "parents": [],
      "at": "2026-12-16T10:02:11Z",
      "by": { "kind": "model", "id": "sonnet-5.5", "onBehalfOf": "user:local" },
      "note": "Primeira versão"
    },
    {
      "n": 2,
      "hash": "sha256:4be1…",
      "parents": ["sha256:a17d…"],
      "at": "2026-12-16T10:20:40Z",
      "by": { "kind": "user", "id": "user:local" },
      "note": "Corrigi o orçamento"
    }
  ],
  "provenance": {
    "createdBy": { "kind": "agent", "id": "agent:marketing", "model": "sonnet-5.5", "onBehalfOf": "user:local" },
    "origin": { "chat": "c-71f0…", "project": "p-loja", "codeTaskId": null, "agentRun": "run-88a1…" },
    "derivedFrom": [
      { "id": "0193c7ff-…", "version": "sha256:77aa…", "relation": "transformed", "tool": "pandoc 3.x" }
    ],
    "sources": [
      { "kind": "file", "ref": "upload:vendas-2026.xlsx", "hash": "sha256:c001…" },
      { "kind": "web", "ref": "https://exemplo.pt/estudo", "hash": "sha256:5d0e…", "retrievedAt": "2026-12-16T09:58:00Z", "sourceId": "0193c8a0-…" }
    ],
    "aiGenerated": "assisted"
  },
  "owner": "user:local",
  "visibility": "project",
  "permissions": [
    { "who": "group:marketing", "can": "edit" }
  ],
  "classification": "internal",
  "retention": { "until": null, "policy": "default" },
  "license": "CC-BY-4.0",
  "createdAt": "2026-12-16T10:02:11Z",
  "modifiedAt": "2026-12-16T10:20:40Z",
  "render": { "renderer": "markdown", "theme": "org:relatorio" },
  "exports": [
    { "format": "docx", "path": "exportacoes/plano-de-marketing.docx", "fromVersion": "sha256:4be1…", "tool": "pandoc 3.x", "at": "2026-12-16T10:25:00Z" }
  ],
  "capabilities": null,
  "extensions": {}
}
```

Regras do envelope:

| Campo | Regra |
|---|---|
| `id` | UUID versão 7 (RFC 9562): único, ordenável por data, gerado sem servidor. O código já usa a crate `uuid` (v4); passar a v7 não muda o formato. |
| `type` | Vocabulário controlado, fechado: `document`, `sheet`, `slides`, `app`, `image`, `diagram`, `code`, `whiteboard`, `data`, `model3d`, `page`, `audio`, `video`, `notebook`, `form`. Mais os tipos internos das secções 6.6 e 6.7 (`skill`, `tool`, `agent`, `workflow`, `memory`, `knowledge-page`, `instruction`, `project-notebook`, `decision`, `task-list`, `template`, `policy`) e os quatro tipos do Hub (`source`, `recipe`, `topic`, `entity`), definidos no [relatório 10](10-hub-de-dados-e-conhecimento-partilhado.md), secção 4.3. A lista fica fechada no esquema v1, antes de R2. Um tipo novo exige uma versão nova do esquema, exceto antes da primeira versão pública, por decisão registada na visão canónica (assim entrou `task-list`, a 18/12/2026). |
| `subtype` | Vocabulário aberto por tipo (por exemplo `report`, `letter`, `flashcards`, `timeline`, `map`). É assim que "cartões de estudo" ou "cronologia" existem sem criar tipos. |
| `source` | Um ficheiro de entrada e o seu formato canónico. Sempre um formato aberto. |
| `versions` | Lista só de acrescentar. Cada versão aponta para o hash do conteúdo e para a versão (ou versões) de que nasceu. Duas versões com o mesmo pai são um conflito visível, nunca uma substituição silenciosa. |
| `hash` | SHA-256 completo, com prefixo `sha256:`. O registo atual guarda 16 caracteres; passa a guardar o hash inteiro. |
| `provenance` | Quem criou (pessoa, agente, modelo), de onde (chat, projeto, tarefa de código, execução de agente), de que artefactos deriva e que fontes usou. Em `sources[]`, o campo opcional `sourceId` aponta para a Fonte do Hub (um artefacto `type: source`) e o `hash` para a cópia guardada em `blobs/sha256/`. |
| `visibility` | `private` · `project` · `organization`. Na interface: Privado · Projeto · Organização. "Equipa" não é um quarto valor: é `organization` com uma permissão de grupo (`group:<equipa>`), como no relatório 10, secção 5.1. |
| `classification` | `public` · `internal` · `confidential` · `restricted`. Liga aos perfis de modelo: um artefacto "confidencial" só pode ser enviado a modelos em **Privado (no computador)**, se a organização assim definir. |
| `capabilities` | Só para aplicações: o que a aplicação pediu e o que foi concedido (secção 11). |
| `extensions` | Espaço para campos próprios de uma organização, com prefixo. O Cortex guarda-os e não os interpreta. |

### 6.2 Normas a adotar em vez de inventar

| Norma | Para quê | Recomendação |
|---|---|---|
| **JSON Schema 2020-12** | Validar o envelope | **Adotar.** O esquema é publicado no repositório, com versão. |
| **schema.org `CreativeWork`** e **Dublin Core Terms** | Nomes e significado dos campos descritivos (título, descrição, língua, palavras-chave, licença, datas, criador) | **Adotar como mapeamento.** O envelope mantém nomes curtos em JSON; um `@context` JSON-LD publicado faz a correspondência (`title` → `schema:name`, `language` → `schema:inLanguage`, `derivedFrom` → `schema:isBasedOn`). |
| **W3C PROV** | Proveniência | **Adotar o modelo**, não a sintaxe: Entidade (artefacto e versão), Atividade (execução, transformação), Agente (pessoa, agente, modelo). `derivedFrom` = `prov:wasDerivedFrom`; `createdBy` = `prov:wasAttributedTo`. |
| **RO-Crate 1.2** (Recommendation, 2025-06-04) | Empacotar um conjunto de artefactos com metadados legíveis por outras ferramentas | **Adotar como formato de exportação.** "Exportar tudo" e "Exportar projeto" geram uma pasta ou ZIP com `ro-crate-metadata.json` criado a partir dos envelopes. Não usar como formato interno (JSON-LD é pesado para ler e escrever em cada gravação). |
| **Frictionless Data Package v2** (2024-06) | Descrever tabelas: colunas, tipos, dialeto CSV | **Adotar para os tipos Folha e Dados.** O ficheiro `datapackage.json` fica junto ao CSV. Resolve o problema atual de as colunas não terem tipo. |
| **JSON Canvas 1.0** | Quadros brancos | **Adotar como formato de troca**; ver secção 7. |
| **OpenDocument (ODF)** e OOXML | Troca com suites de escritório | **Só entrada e saída** (secção 12). |
| **C2PA (Content Credentials)** | Proveniência de imagem, áudio e vídeo gerados | **Preservar** as credenciais que vierem do fornecedor e **escrever** no ficheiro, à saída, o campo IPTC `digitalSourceType = trainedAlgorithmicMedia`. Assinar manifestos C2PA próprios fica para mais tarde: exige certificado numa lista de confiança. |
| **SPDX** | Licenças | **Adotar os identificadores** no campo `license` (`CC-BY-4.0`, `GPL-3.0-or-later`…). |
| **OCI artifacts** | Distribuir blobs por um registo | **Alinhar, não adotar já.** O armazém de blobs usa a mesma convenção (`blobs/sha256/`, com uma subpasta pelos dois primeiros caracteres do hash), para um dia se poder enviar para um registo OCI com ORAS sem converter nada. |
| **Agent Skills (`SKILL.md`)**, **`AGENTS.md`** | Competências e instruções de repositório | **Manter**: são o formato-fonte desses tipos internos (secção 6.7). |

### 6.3 Disposição no disco

Uma pasta por artefacto, legível por uma pessoa e amiga do git:

```text
artefactos/
  2026/
    plano-de-marketing-0193c8a2/
      artifact.json              manifesto (o envelope)
      fonte/
        documento.md            a versão atual, em texto simples
      recursos/
        grafico-canais.svg      imagens e anexos usados pela fonte
      exportacoes/
        plano-de-marketing.docx derivados; podem ser apagados e refeitos
      .versoes/
        0001.json  0002.json    registo de cada versão (hash, pais, autor, nota)
blobs/
  sha256/
    4b/4be1…                    conteúdo de cada versão, endereçado pelo hash
indice/
  artefactos.sqlite             índice de pesquisa; derivado, reconstruível
```

Decisões:

- **A pasta tem nome legível e estável**: `slug-do-título` mais 8 caracteres do id, fixado na criação. Mudar o título não muda a pasta (para não partir o git nem a sincronização).
- **A versão atual está sempre em claro em `fonte/`**, no formato do tipo. Quem abrir a pasta sem o Cortex consegue ler e usar o conteúdo.
- **As versões antigas são blobs endereçados pelo conteúdo.** Dois artefactos com o mesmo ficheiro ocupam espaço uma vez (deduplicação por hash). Blobs de texto são guardados inteiros (comprimidos), não como diferenças: é mais simples e mais seguro, e o diff calcula-se ao mostrar.
- **O índice é derivado.** Perdê-lo não perde nada; reconstrói-se a partir dos manifestos, como já acontece com `chat/index/`.
- **Cifra em repouso.** Com "Cifrar os dados neste computador" ligado, manifestos, fontes e blobs são selados como o resto (`cortex-store::at_rest`), e deixam de ser legíveis fora do Cortex. A pasta legível passa a ser uma escolha: "Guardar os artefactos deste projeto numa pasta à minha escolha (em claro)". É esta a opção que permite pôr um projeto num repositório git.
- **Num repositório git**, a pasta `.versoes/` e os blobs podem ser dispensados: o histórico é o do git. O manifesto regista então `"versioning": "git"`.

### 6.4 Do uso pessoal à organização

O mesmo armazém funciona em quatro modos, sem mudar o esquema:

| Modo | Onde ficam os artefactos | Identidade | Para quem |
|---|---|---|---|
| 1. Local | Pasta de dados do Cortex | `user:local` | Uma pessoa |
| 2. Pasta partilhada ou git | Pasta sincronizada (Syncthing, Nextcloud), repositório git | Nome configurado; no git, o autor do commit | Equipa pequena (é o Hub de equipa, R10) |
| 3. Armazenamento de objetos | Balde compatível com S3 (Garage, SeaweedFS, Ceph) | Chaves por pessoa | Organização sem servidor Cortex |
| 4. Servidor Cortex (mais tarde) | Servidor central com API | SSO por OIDC; grupos | Organização (é o Servidor do Hub, R11) |

O "servidor Cortex" do modo 4 e o "Servidor do Hub" do [relatório 10](10-hub-de-dados-e-conhecimento-partilhado.md) são o mesmo serviço, não dois. O exemplo de balde S3 deixou de ser o MinIO: o repositório foi arquivado a 2026-04-25 e remete para um produto proprietário (relatório 10, secção 2.4); o Garage (AGPL-3.0, um só binário) é a alternativa recomendada.

O que tem de estar pensado desde já, mesmo que só o modo 1 seja construído:

| Tema | Regra |
|---|---|
| **Interface de armazenamento** | Um único traço em Rust (`ArtifactStore`: `put_blob`, `get_blob`, `put_manifest`, `list`, `watch`) com uma implementação por modo. O resto da app não sabe em que modo está. |
| **Identidade** | Todos os campos de autor são identificadores com prefixo (`user:`, `agent:`, `model:`, `group:`). Em local é `user:local`; com SSO passa a `user:<emissor>#<sub>`. Ao aderir a uma organização, faz-se uma única reescrita de `user:local`. |
| **Permissões** | `visibility` mais a lista `permissions` (`view`, `comment`, `edit`, `manage`). Em local não são aplicadas, mas são gravadas. Na pasta partilhada também não há permissões por pessoa (quem tem a pasta lê tudo); só o servidor as verifica (relatório 10, secção 5.1). |
| **Conflitos** | Versões, nunca "o último a gravar ganha". Cada versão guarda os pais; duas cabeças mostram "Há duas versões desta folha. Qual queres manter?" com diff e opção de juntar. A sincronização atual (`chat/storage/sync.rs`) resolve por data e avisa; para artefactos passa a guardar as duas. |
| **Registo de auditoria** | Criar, ver, editar, exportar, partilhar e apagar ficam em `chat/audit/` (já existe, em JSONL mensal), com o id do artefacto e o hash da versão. |
| **Pesquisa** | Índice local por título, etiquetas, tipo, projeto, autor e texto da fonte; mais tarde, índice central. Os embeddings (harrier-oss-v1-0.6b) cobrem a pesquisa por sentido. |
| **Deduplicação e quotas** | Por hash, no armazém de blobs. Quotas por pessoa e por projeto contam bytes de blobs únicos. |
| **Residência dos dados** | A organização escolhe o armazém (e portanto o país). A `classification` decide se um artefacto pode sair para um modelo na cloud. |
| **Retenção e apagamento** | `retention.until` e política por tipo ou por etiqueta. Apagar deixa uma lápide (como a sincronização já faz), para a eliminação chegar a todos os dispositivos. |
| **Sem aprisionamento** | "Exportar tudo" gera um RO-Crate: as pastas tal como estão, mais `ro-crate-metadata.json`. Qualquer ferramenta lê as fontes; os metadados são legíveis por máquinas. |

### 6.5 Transformações

Como cada tipo tem uma fonte aberta, transformar é percorrer um grafo com um conversor por aresta. **Uma transformação cria sempre um artefacto novo (ou uma exportação) que regista "derivado de"**, com o hash da versão de origem e a ferramenta usada. Assim sabe-se que o PDF enviado ao cliente veio da versão 7 do documento, e que está desatualizado quando existir a versão 8.

```mermaid
flowchart LR
  MD["Documento (Markdown)"]
  SL["Apresentação (Markdown Marp)"]
  SH["Folha (CSV + esquema)"]
  DA["Dados (CSV, JSON, Parquet)"]
  CH["Gráfico (Vega-Lite)"]
  WB["Quadro branco (JSON)"]
  DG["Diagrama (Mermaid)"]
  CAD["CAD (OpenSCAD)"]
  M3["Malha 3D (GLB)"]
  IMG["Imagem (PNG, SVG)"]
  AU["Áudio (Opus, WAV)"]
  PG["Página (HTML único)"]
  DOCX["DOCX, ODT"]
  PDF["PDF"]
  PPTX["PPTX, ODP"]
  XLSX["XLSX, ODS"]
  STL["STL, 3MF"]

  MD -->|"Pandoc"| DOCX
  MD -->|"Typst"| PDF
  MD -->|"modelo: resumir em diapositivos"| SL
  MD -->|"modelo + Kokoro: resumo falado"| AU
  MD -->|"modelo de página"| PG
  DOCX -->|"Pandoc (importar)"| MD
  SL -->|"Marp"| PDF
  SL -->|"Marp ou PptxGenJS"| PPTX
  SH -->|"rust_xlsxwriter"| XLSX
  XLSX -->|"calamine (importar)"| SH
  SH --> DA
  DA -->|"modelo: escolher gráfico"| CH
  CH -->|"Vega"| IMG
  CH --> MD
  WB -->|"modelo: estruturar"| DG
  WB -->|"modelo: estruturar"| MD
  DG -->|"Mermaid"| IMG
  DG --> SL
  IMG --> MD
  IMG --> SL
  CAD -->|"OpenSCAD WASM"| STL
  CAD -->|"OpenSCAD WASM"| M3
  M3 -->|"three.js"| IMG
  PG -->|"imprimir da webview"| PDF
```

| Aresta | Conversor | Onde corre | Nota |
|---|---|---|---|
| Markdown → DOCX, ODT, EPUB | Pandoc (binário externo, GPL-2.0-or-later) | Processo à parte, descarregado na primeira utilização | Aceita um documento de referência para estilos (o modelo da organização) |
| Markdown → PDF | Typst (crate Rust, Apache-2.0) | Dentro da app | Sem LaTeX; modelos de página por organização |
| DOCX, ODT → Markdown | Pandoc | Processo à parte | A app já extrai texto de DOCX, PPTX, ODT e ODP; Pandoc preserva títulos, listas e tabelas |
| Marp → PDF, PPTX, HTML | marp-core (MIT) e impressão da webview; PPTX editável por PptxGenJS (MIT) | Webview | Ver limites na secção 12 |
| Folha → XLSX; XLSX, ODS → Folha | `rust_xlsxwriter`, `calamine` (já no projeto) | Dentro da app | — |
| Dados → Gráfico | O modelo escreve uma especificação Vega-Lite (BSD-3) | Webview | A especificação é a fonte; o PNG é derivado |
| Quadro → Diagrama, Documento | O modelo lê o JSON do quadro | — | Transformação por modelo: fica marcada `aiGenerated` |
| CAD → STL, 3MF, GLB | OpenSCAD em WebAssembly | Webview (Web Worker) | Ver secção 8 |
| Qualquer artefacto → resumo, resumo falado | Modelo e Kokoro (pt-PT) | Local ou cloud, conforme o perfil | O áudio regista de que versão nasceu |
| Qualquer formato de escritório, caso difícil | LibreOffice sem janela (`soffice --headless --convert-to`) | Só se já estiver instalado | Nunca incluído na app (centenas de MB) |

### 6.6 Modelos e normas da organização

Um pacote de organização é uma pasta (ou repositório git) com:

| Elemento | Exemplo | Efeito |
|---|---|---|
| **Modelos por tipo** | `modelos/documento/relatorio/` (documento de referência DOCX, modelo Typst), `modelos/apresentacao/marca/` (tema Marp em CSS) | "Novo documento" oferece os modelos da organização; as exportações saem com a marca |
| **Metadados obrigatórios** | `classification` e `tags` obrigatórios para `visibility: organization` | O Cortex pede-os antes de partilhar |
| **Convenção de nomes** | `{projeto}-{tipo}-{título}` | Aplicada aos nomes de exportação, não às pastas |
| **Vocabulário de etiquetas** | Lista fechada, com sinónimos | O campo de etiquetas sugere e valida |
| **Políticas por tipo** | "Aplicações não acedem a Ligações sem aprovação de um responsável"; "Artefactos `confidential` não saem para modelos na cloud"; "Exportar para fora exige `classification ≤ internal`" | Aplicadas pelo mesmo Decisor que já trata das aprovações |
| **Retenção** | "Gravações de agentes: 90 dias" | Limpeza automática com lápide |

O pacote é ele próprio um conjunto de artefactos (tipo `template` e `policy`), versionado e com proveniência. Em local, a pessoa pode ter o seu ("Os meus modelos"), na Biblioteca.

### 6.7 Um só esquema para tudo o que o Cortex guarda

O mesmo envelope descreve também o que hoje está espalhado por formatos próprios:

| O que é | Onde está hoje | Versões hoje | Com o envelope |
|---|---|---|---|
| Canvas (documento, aplicação, folha) | `chat/canvases/<id>.json`, versões dentro do ficheiro | 50, por inteiro | `type: document / app / sheet` |
| Ficheiros da pasta de trabalho | `chat/sandbox/<chat>/` | Nenhuma | Ficam onde estão; passam a artefacto quando a pessoa (ou o modelo) os "guarda como artefacto" |
| Competências | Pastas com `SKILL.md`; registo em `traces.db` (`kind = skill`) | Próprias | `type: skill`, fonte `SKILL.md` |
| Ferramentas de script | Registo em `traces.db` (`kind = script_tool`) | Próprias | `type: tool` |
| Agentes, fluxos | `chat/agents.json`, fluxos; versões em `chat/versions/<kind>/<id>/<hora>.json` (30, com versão "produção") | 30 | `type: agent`, `type: workflow`; a marca "produção" passa a ser um campo `channel` na versão |
| Memórias, páginas de conhecimento, instruções | JSON próprios; versões em `chat/versions/` | 30 | `type: memory`, `type: knowledge-page`, `type: instruction` (não `page`, que já é o tipo "Página web e relatório") |
| Fontes, receitas de dados, tópicos, entidades (R9 a R12) | Ainda não existem | — | `type: source`, `type: recipe`, `type: topic`, `type: entity`; definidos no [relatório 10](10-hub-de-dados-e-conhecimento-partilhado.md) e guardados neste mesmo armazém |
| Caderno do projeto, registo de decisões (R4) | Ainda não existe | — | `type: project-notebook`, `type: decision`; nascem já no esquema |
| Listas de tarefas (R4.9) | Uma por projeto e uma da pessoa, no armazém selado | Cada alteração é uma versão | `type: task-list`, interno (a galeria Artefactos não a lista). Fonte `source/tasks.json`: `tasks` (cada uma com `id`, `title`, `status` entre `proposed`, `open`, `done` e `declined`, `by` (a pessoa ou o Cortex, com o modelo), `createdAt` e `changedAt`, e, se houver, `note`, `due` (o dia), `remindAt`, `remindedAt`, `doneAt` e `source`, o chat de onde veio), `next` (o próximo passo, uma tarefa aberta que a pessoa escolheu), `suggestedNext` (o que o Cortex sugeriu, à espera da pessoa) e `state` (o estado do projeto). A origem é o projeto; a lista da pessoa não tem origem. Sem subtarefas, prioridades nem responsáveis |
| Conversas | `chat/conversations/*.json` (formato `SCHEMA = 2`) | — | **Fora.** Uma conversa não é um artefacto; é a origem de artefactos. Mantém o seu formato. |

Há hoje **três mecanismos de versões** (dentro do JSON do canvas; `cortex-store::versions`; o registo em `cortex-traces`) e **dois limites diferentes** (50 e 30). A proposta é ficar com um.

Relação com o que existe:

- **`cortex-traces::registry`** continua a ser o sítio das medições (carregado, usado, último uso, estado do ciclo de vida) e passa a ter uma linha por artefacto de qualquer tipo. Deixa de ser a fonte da versão e do hash: lê-os do manifesto. A coluna `provenance` (texto livre) é substituída pela proveniência do envelope.
- **`cortex-store`** ganha um módulo `artifacts` (manifesto, blobs, versões, índice) e o traço `ArtifactStore`. `versions.rs` passa a ser uma camada fina sobre ele.

Migração, por ordem de risco:

1. **Canvases** (R2): script único que lê cada `chat/canvases/<id>.json` e escreve pasta, manifesto e blobs. A origem é `origin.chat = conversation_id`; `createdBy` vem do autor da primeira versão. Os ficheiros antigos ficam na cópia de segurança diária.
2. **Registo em `traces.db`** (R2): acrescentar colunas `type` e `manifest_path`; manter `kind` e `id` como estão.
3. **Agentes, fluxos, ferramentas, memórias, páginas** (R4; a Biblioteca já existe desde R2): converter `chat/versions/` para blobs e manifestos.
4. **Competências** (R8): só acrescentar o manifesto ao lado do `SKILL.md`; o formato não muda.

Cada passo é reversível enquanto a cópia de segurança existir, e a app lê os dois formatos durante uma versão.

---

## 7. Quadro branco

O dono nomeou o quadro branco como tipo de artefacto. A proposta é tratá-lo como tipo de primeira classe, na vaga "a seguir".

### 7.1 O que existe

| Opção | Licença | Formato | Veredicto para uma app GPL-3.0 |
|---|---|---|---|
| **Excalidraw** (`@excalidraw/excalidraw`) | MIT [V] | `.excalidraw`: JSON simples com `elements[]`, `appState` e `files{}` | **Escolha.** Formas, setas ligadas, texto, mão livre e imagens. Converte Mermaid em formas editáveis. Exige React na webview (ver nota abaixo). |
| **JSON Canvas 1.0** | MIT [V] | `.canvas`: nós `text` (Markdown), `file`, `link`, `group`; arestas com lados e rótulo | **Formato de troca** e alternativa leve. Muito fácil para um modelo ler e escrever. Não tem formas livres nem desenho à mão. |
| **tldraw** | Licença própria: proíbe uso em produção sem chave; teste de 100 dias; licença de passatempo com marca de água; quem redistribui obriga os utilizadores a terem licença própria [V] | `.tldr` / `.tldraw` | **Não usar.** Estas restrições chocam com a GPL-3.0, que não admite restrições adicionais. |
| **Drawnix / Plait** | MIT [V] | `.drawnix` (JSON) | Alternativa: mapas mentais, fluxogramas, mão livre, Mermaid → fluxograma, Markdown → mapa mental. |
| **xyflow (React Flow)** | MIT [M] | — | Editor de nós para JSON Canvas, se se optar pela via leve. |
| **BlockSuite (edgeless)** | MPL-2.0 [V] | Próprio | Compatível, mas pesado. |

Produtos comerciais: o **Claude Whiteboards** (beta desde 2026-11-10) transforma conversa numa cronologia, agrupa notas de retrospetiva em temas e ações, deixa desenhar uma caixa à volta de uma zona para perguntar sobre ela, converte o quadro em documento ou apresentação e entrega a Lucid, Miro ou Zoho [V]. A **Miro** tem servidor MCP desde fevereiro de 2026 e agentes no quadro ("Sidekicks") [V]/[P]. O **Figma** lê e escreve no FigJam por MCP [V]. O ChatGPT não tem quadro próprio [P]. Microsoft Whiteboard, Mural, Freeform e Canva: por confirmar.

### 7.2 Proposta

- **Fonte canónica: `.excalidraw` (JSON).** É aberto, legível, comparável e cobre tudo o que um quadro precisa.
- **Troca: importar e exportar JSON Canvas `.canvas`** (para quem usa Obsidian) e exportar SVG e PNG.
- **Entrada do modelo: Mermaid.** Para grafos, o modelo escreve Mermaid e um motor de disposição coloca as formas; os modelos são fracos a escolher coordenadas.
- **Nota de arquitetura.** A webview do Cortex não usa nenhuma framework (só `marked`, `katex` e `dompurify`). O Excalidraw traz React. A forma de não contaminar a app é carregá-lo **dentro do `iframe` isolado dos artefactos**, como desenhador do tipo `whiteboard`, só quando um quadro é aberto. O mesmo vale para os outros desenhadores pesados (secção 9.4).

### 7.3 Como o modelo lê e edita um quadro

Não encontrei nenhum estudo comparativo publicado; isto resume o que o kit de agente do tldraw e o servidor MCP do Excalidraw fazem [V].

| Passo | Regra |
|---|---|
| **Ler** | Lista compacta de formas: `id`, tipo, caixa (x, y, largura, altura), texto, ligações. Detalhe completo só para as formas selecionadas ou em foco; as que estão fora da vista vão resumidas ("12 notas à direita"). Uma captura de ecrã, opcional, para modelos com visão (Equilibrado local tem). |
| **Escrever** | Operações com tipo e dirigidas por `id`: criar, alterar, apagar, mover, ligar, agrupar, alinhar, distribuir. Nunca reescrever o ficheiro inteiro. |
| **Validar** | Antes de aplicar: os ids existem, são únicos, os números são números. O erro volta ao modelo em texto, para ele corrigir. |
| **Coordenadas** | Números pequenos e arredondados, relativos a uma origem local. |
| **Dispor** | Conteúdo em grafo passa por um motor de disposição (o do Mermaid, ou ELK); o modelo decide a estrutura, não os píxeis. |
| **Apontar** | A pessoa seleciona uma zona ou deixa um comentário ancorado; é assim que diz "isto" e "aqui". O chat é mau para apontar. |

Cada lote de operações do modelo é uma versão do artefacto, com diff por formas (acrescentadas, alteradas, removidas).

### 7.4 Para que serve

| Uso | Exemplo |
|---|---|
| Chuva de ideias | "Põe aqui 20 ideias para a montra de Natal e agrupa-as por custo." |
| Esboço de arquitetura | No pilar Código: o modelo desenha os módulos de um repositório; a pessoa arrasta, corrige e pede "agora escreve o plano a partir disto". |
| Planear o trabalho dos agentes | Um quadro por Projeto com cartões por tarefa e por agente; o Decisor move os cartões de "a fazer" para "feito" e a pessoa vê o estado de relance. |
| Organizar notas | Colar notas de uma reunião; o modelo agrupa em temas e ações. |
| Mapa mental | A partir de um documento ou do Caderno do projeto. |
| Do esboço à aplicação | Desenhar um ecrã à mão e pedir "faz isto" (quadro → Aplicação, com "derivado de"). |

---

## 8. 3D e CAD

O domínio do dono sugere interesse em impressão 3D, por isso esta categoria é tratada a sério. É também onde o Cortex pode ter algo que nenhum assistente tem: **nenhum dos produtos vistos tem um visualizador próprio de STL, 3MF ou GLB**; o mais que fazem é correr uma cena three.js dentro de uma aplicação HTML [M].

### 8.1 Duas famílias, dois formatos-fonte

| | CAD como código (paramétrico) | Malha gerada (texto ou imagem → 3D) |
|---|---|---|
| Para quê | Peças funcionais: suportes, caixas, adaptadores, peças com medidas | Figuras, objetos orgânicos, decoração |
| Fonte | Texto (`.scad`), com parâmetros no topo | GLB + `prompt.json` |
| Editável | Sim: mudar um número e voltar a gerar | Não: só voltar a gerar |
| Comparável (diff) | Sim, linha a linha | Não |
| Imprimível à primeira | Quase sempre (com verificação) | Muitas vezes não: malhas abertas ou paredes finas, precisam de reparação [M] |
| Corre no computador | Sim, em WebAssembly | Só com placa gráfica grande, ou na cloud |

**A proposta assenta na primeira família.** A segunda entra como opção.

### 8.2 CAD como código: escolha do motor

| Motor | Licença | Corre na webview | Dá | Veredicto |
|---|---|---|---|---|
| **OpenSCAD** (WASM, motor Manifold) | GPL-2.0-or-later (com exceção para CGAL); o playground oficial declara "GPL v2 ou posterior, distribuído sob GPL v3" [V] | Sim | STL, 3MF, OFF. Não dá STEP [M] | **Escolha.** Mesma família de licença do Cortex; rápido (12 a 43 ms por reconstrução no teste abaixo); linguagem pequena, que os modelos conhecem bem; parâmetros no topo viram controlos |
| **build123d / CadQuery** sobre OCP | Apache-2.0; núcleo OpenCascade LGPL-2.1 [V]/[M] | Sim, via **OCP.wasm** em Pyodide (o autor diz que passa quase todos os testes do build123d) [V]; tamanho da transferência não medido | STEP, STL; arredondamentos e chanfros a sério | **Motor avançado, mais tarde.** Para quem precisa de STEP |
| **replicad** (JS sobre opencascade.js) | MIT; núcleo LGPL-2.1 [V] | Sim | STEP, STL | Alternativa ao anterior, sem Python |
| **JSCAD** | MIT [V] | Sim | STL | Alternativa leve |
| **manifold-3d** | Apache-2.0 [V] | Sim (WASM) | Operações booleanas com malha sempre fechada | Usar para **verificar** e reparar |
| **Zoo (KCL)** | Código MIT, mas o motor de geometria é um serviço alojado (a vista 3D é um vídeo transmitido) [V] | Não | — | **Não**: não é local |

Referência a estudar: **CADAM** (GPL-3.0) faz exatamente este circuito — modelo → OpenSCAD paramétrico em WASM → controlos → pré-visualização em three.js → STL, SCAD, DXF [V].

**O que diz o único teste comparativo encontrado** (ModelRift, 2026-09-12; seis execuções com Claude Opus 5, três peças, OpenSCAD contra CadQuery; os autores têm interesse comercial no OpenSCAD) [V]:

- As seis peças finais saíram limpas e imprimíveis nos dois motores.
- Falhas pelo caminho: 7 no OpenSCAD, 9 no CadQuery. **9 das 16 não foram assinaladas pela ferramenta.** O OpenSCAD falha em silêncio e tarde; o CadQuery falha cedo e com mensagens pouco úteis.
- OpenSCAD: menos tempo e menos tokens (297 mil contra 347 mil) e reconstrução cem vezes mais rápida.
- Conclusão que interessa ao Cortex: **a imagem não chega para o modelo se verificar. É preciso devolver-lhe números** — volume, caixa envolvente, se a malha está fechada, interferência entre peças, espessura mínima.

### 8.3 O circuito proposto

1. A pessoa pede: "um suporte de parede para um router de 180 × 120 × 30 mm, com dois furos para parafusos de 4 mm".
2. O modelo escreve `.scad` com os parâmetros no topo (`largura = 180; // [100:300]`).
3. O Cortex gera a malha num Web Worker, dentro do `iframe` isolado.
4. **Verificação automática**, devolvida ao modelo e mostrada à pessoa:

| Verificação | Como | Biblioteca |
|---|---|---|
| Malha fechada e sem arestas soltas | Contar arestas partilhadas por um número de faces diferente de dois | manifold-3d (Apache-2.0), ou conta própria |
| Dimensões e volume | Caixa envolvente e volume | three.js |
| Cabe na impressora | Caixa envolvente contra o perfil da impressora (definições) | — |
| Saliências sem apoio | Fração da área com a normal a mais de 45° para baixo | Conta própria |
| Espessura mínima de parede | Raios lançados para dentro | three-mesh-bvh (MIT) |
| Peças que têm de encaixar | Interseção entre as duas peças tem de ser vazia; folga medida | manifold-3d |

5. O painel mostra o modelo a rodar (three.js), os **controlos dos parâmetros** (modo simples) e a fonte (modo avançado), mais uma linha de estado: "180 × 120 × 34 mm · 41 cm³ · malha fechada · 2 zonas com saliência".
6. Alterar um controlo cria uma versão. Pedir "arredonda os cantos" é uma edição dirigida do `.scad`.
7. Exportar: **STL** (three.js), **3MF** (crate Rust `threemf`, licença 0BSD; o three.js só lê 3MF, não escreve [V]), GLB, PNG.
8. **"Abrir no fatiador"**: o Cortex grava o ficheiro e abre-o com o programa instalado (OrcaSlicer, PrusaSlicer, Bambu Studio, Cura), lançando o programa com o caminho do ficheiro, pelo "abrir com" do sistema. Os esquemas `orcaslicer://open?file=`, `prusaslicer://`, `bambustudio://` e `cura://` existem [V], mas foram feitos para descarregar de um endereço web; com ficheiros locais não está confirmado. Os fatiadores são AGPL-3.0 ou LGPL-3.0: lançá-los como programas à parte não levanta problemas de licença.

### 8.4 Ver ficheiros 3D que vêm de fora

| Formato | Ver | Biblioteca |
|---|---|---|
| STL, 3MF, OBJ, PLY, GLB/glTF | Sim | three.js (MIT), carregadores incluídos |
| STEP, IGES | Sim, mais tarde | occt-import-js (LGPL-2.1), como faz o Online3DViewer (MIT) |
| `.blend` | Não diretamente | O contentor "workbench" já tem o Blender: converte para GLB |

### 8.5 Malhas geradas por modelo (opcional)

| Gerador | Licença | Local? | Nota |
|---|---|---|---|
| Meshy (API) | Serviço na cloud | Não | Dá GLB, STL e 3MF; tem pontos de API para analisar e reparar a imprimibilidade [V] |
| Tripo (API) | Serviço na cloud | Não | GLB, OBJ, FBX; STL e 3MF por confirmar [V] |
| TRELLIS.2 (Microsoft) | MIT, mas depende de bibliotecas da NVIDIA com licença própria | 24 GB de memória gráfica ou mais [V] | Imagem → GLB |
| Hunyuan3D 2.0 / 2.1 (Tencent) | Licença comunitária que **exclui a União Europeia, o Reino Unido e a Coreia do Sul** [V] | 6 a 29 GB | **Não usar** (o dono está na UE) |
| SF3D, SPAR3D (Stability) | Licença comunitária, não é código aberto [V] | 6 a 10 GB | Evitar por omissão |
| TripoSR | MIT [V] | Pouca memória [M] | De 2024; qualidade mais fraca |

Regra: geradores de malha entram como **Ligações** (um serviço na cloud, ou um servidor local que a pessoa instala), nunca incluídos na app. O resultado é um artefacto `model3d` com fonte GLB, que passa pelas mesmas verificações antes de "Abrir no fatiador".

Também como Ligações MCP, para quem já usa esses programas: Blender (blender-mcp, GPL-3.0), FreeCAD (freecad-mcp, MIT), OpenSCAD (MIT) [V].

---

## 9. Onde vivem os artefactos na aplicação

### 9.1 Nos quatro pilares

| Pilar | Onde aparecem | Regras |
|---|---|---|
| **Chat** | Cartão na resposta; painel lateral; lista "Artefactos deste chat" (o atual painel "Outputs") | O chat é a origem (`origin.chat`). Apagar o chat não apaga os artefactos: a app pergunta "Queres guardar os 3 artefactos deste chat?" |
| **Projetos** | Separador **Ficheiros** do projeto, com dois grupos: "Artefactos" (feitos aqui) e "Ficheiros de referência" (trazidos de fora) | Um artefacto criado num chat do projeto pertence ao projeto (`origin.project`). Pode ser fixado no Caderno do projeto. Uma decisão do Registo de decisões pode apontar para a versão do artefacto que a fundamenta. |
| **Código** | "Entregáveis" de uma tarefa: relatório, diagrama de arquitetura, notas de revisão, capturas | Os ficheiros do repositório **não** são artefactos: a verdade deles é o git. Só é artefacto o que a tarefa produz fora da árvore de trabalho (`origin.codeTaskId`). Um artefacto pode ser copiado para o repositório por decisão da pessoa. |
| **Agentes** | "Resultados" de cada execução, na página do agente e na notificação de fim | `origin.agentRun`. Inclui o relatório da execução e, quando houver máquina (R6), a gravação do ecrã. Um agente agendado que refaz o mesmo relatório cria **versões** do mesmo artefacto, não artefactos novos. |

### 9.2 A galeria "Artefactos"

Um só sítio para tudo, em dois lugares:

- **Biblioteca → Artefactos**: tudo o que não pertence a um projeto, mais um interruptor "Mostrar também os dos projetos".
- **Projeto → Ficheiros**: os desse projeto.

Substitui as páginas atuais "Resources" e "Apps (Preview)". Filtros por tipo, projeto, origem (chat, agente, tarefa), autor, etiqueta e data; pesquisa por título e por conteúdo. Cada cartão mostra miniatura, título, tipo, "há 2 dias", e de onde veio ("do chat *Orçamento da loja*").

Ações em cada artefacto: Abrir · Continuar num chat novo · Duplicar · Exportar · Partilhar · Mover para um projeto · Ver histórico · Apagar.

Textos para a interface:

| Sítio | Texto |
|---|---|
| Galeria vazia | "Ainda não tens artefactos. Pede um documento, uma folha ou uma aplicação num chat e ele aparece aqui." |
| Cartão no chat | "Criei um documento" · "Atualizei a folha (versão 4)" |
| Apagar chat | "Este chat tem 3 artefactos. Queres guardá-los na Biblioteca?" |
| Versão em conflito | "Há duas versões desta folha. Qual queres manter?" |

### 9.3 Painel lateral

Mantém o que já existe (separadores, divisão em dois, janela própria) e acrescenta:

- **Cabeçalho igual para todos os tipos**: título editável · tipo · "Versão 4" (abre o histórico) · Ver/Fonte · Exportar · Partilhar · Abrir em janela.
- **Seleção → pedido**: selecionar texto, células, diapositivos ou formas mostra "Pedir alteração" e "Perguntar sobre isto". O pedido vai para o chat com a seleção anexada como referência (`artefacto#versão:intervalo`).
- **Alterações do modelo ficam visíveis**: depois de uma edição do modelo, o painel abre na vista de alterações, com "Aceitar" e "Desfazer".
- **Edição dirigida**: a ferramenta `canvas` ganha operações (`replace`, `insert`, `delete` por âncora de texto; `set_cells` por intervalo; operações por id nos quadros). Só reescreve tudo quando a pessoa pede "refaz".

### 9.4 Desenhadores carregados a pedido

A webview é leve e deve continuar a ser (R8, "Emagrecer"). Regra: **cada desenhador é um pacote que só é carregado quando um artefacto desse tipo é aberto, e corre dentro do `iframe` isolado.** Markdown, CSV, imagem e Mermaid são de base. Folha com fórmulas, quadro branco, 3D, gráficos e PDF são pacotes opcionais, incluídos na app ou descarregados na primeira utilização ("Para abrir modelos 3D, o Cortex precisa de 4 MB. Descarregar?").

Consequência imediata: Mermaid e Marp deixam de vir de `cdn.jsdelivr.net` e passam a vir da própria app, para funcionarem sem Internet.

### 9.5 Modo simples e modo avançado

| | Modo simples (por omissão) | Com "Mostrar opções avançadas" |
|---|---|---|
| Tipos no menu "Criar" | Documento · Apresentação · Folha · Aplicação · Imagem | Mais: Diagrama · Quadro branco · Dados e gráfico · 3D · Página · Código · Áudio |
| O que se vê | O resultado | Interruptor Ver/Fonte; ficheiros de uma aplicação |
| Versões | "Desfazer" e "Ver versões anteriores" | Histórico completo, diff, autor e modelo de cada versão, hash |
| Exportar | Um botão com o formato mais comum ("Descarregar Word", "Descarregar PowerPoint", "Descarregar Excel", "Descarregar PDF") | Todos os formatos, modelos de exportação, opções |
| Proveniência | "Criado no chat *X*" | Modelo usado, fontes, "derivado de", classificação, licença |
| Permissões de uma aplicação | Pergunta simples: "Esta aplicação quer usar o modelo. Deixar?" | Lista de permissões, quotas, registo de chamadas |
| Onde ficam | "Na tua Biblioteca" | Caminho da pasta; "Guardar numa pasta à minha escolha" |

Os tipos que não estão no menu simples existem na mesma: se a pessoa pedir "desenha um diagrama", o Cortex faz e mostra. O menu só esconde a entrada.

---

## 10. Partilha

Do mais simples ao mais largo:

| Nível | O que é | Estado |
|---|---|---|
| **Exportar um ficheiro** | Um DOCX, PDF, PPTX, XLSX, HTML único, PNG, STL… | Parcial hoje (MD, HTML, ZIP, XLSX, CSV, SVG, PNG) |
| **Exportar o artefacto** | A pasta do artefacto num ZIP (manifesto, fonte, recursos, versões). Outro Cortex importa-o com o histórico. | Novo |
| **Publicar na rede local** | O que já existe: página servida em `http://<este computador>:8485/s/<token>`, com validade e código QR. Passa a servir qualquer artefacto na sua vista (só de leitura). | Existe para chats e aplicações |
| **Pasta partilhada ou git** | O projeto guarda os artefactos numa pasta à escolha (modo 2 da secção 6.4). A pasta de equipa cifrada, com publicação explícita e descoberta, é o Hub de equipa (R10, relatório 10) | Novo |
| **Ligação para fora** | Publicar num servidor (o Servidor do Hub da organização, R11, ou um alojamento estático à escolha) | Mais tarde |

Regras, tiradas do mercado:

- **A partilha é um instantâneo do artefacto, sem o chat.** Atualizar a ligação é um ato explícito ("Atualizar a versão partilhada").
- **Duplicar copia a fonte, nunca os dados guardados pela aplicação nem as permissões concedidas.**
- **Quem abre uma aplicação partilhada volta a aprovar** o acesso ao modelo e às Ligações, com a sua própria conta.
- **Privado por omissão.** A `classification` pode bloquear a partilha. Publicar para a equipa ou para a organização é sempre um ato explícito ou uma política do projeto (visão canónica, secção 8).

---

## 11. Segurança das aplicações

Hoje as aplicações correm num `iframe` com origem opaca e CSP, sem acesso ao IPC. É uma boa base. Faltam quatro coisas: fechar a rede, dar armazenamento, dar acesso controlado ao modelo e às Ligações, e funcionar sem Internet.

### 11.1 Isolamento

| Medida | Hoje | Proposta |
|---|---|---|
| `iframe sandbox` | `allow-scripts allow-forms allow-modals allow-popups` | Tirar `allow-popups` por omissão (uma ligação abre no navegador do sistema, depois de a pessoa confirmar). Nunca `allow-same-origin`. |
| CSP `connect-src` | `https:` (qualquer servidor) | **`'none'` por omissão.** A rede passa pela ponte, com permissão por domínio. |
| CSP `script-src` | Três CDN + `unsafe-inline` + `unsafe-eval` | Bibliotecas comuns servidas pela própria app (`cortexapp://lib/…`), com versões fixas. CDN só com a permissão "Internet". |
| `img-src`, `media-src` | `https:` | Só `data:`, `blob:` e a própria app, por omissão (uma imagem remota também serve para tirar dados). |
| Origem | Uma por aplicação (opaca) | Manter. |
| Janela própria | A mesma caixa de areia | Manter. |

### 11.2 A ponte

A aplicação fala com o Cortex por `postMessage`, no formato da extensão **MCP Apps** (JSON-RPC entre a página e o anfitrião). O Cortex é o anfitrião e decide tudo. Capacidades:

| Capacidade | O que dá | Permissão | Limites por omissão |
|---|---|---|---|
| `storage` | Chave-valor e documentos JSON, guardados na pasta do artefacto (`dados/`), fora das versões | Concedida sem perguntar | 20 MB por aplicação |
| `model` | Pedir texto ao modelo (perfil Rápido por omissão) | Pergunta na primeira vez | 50 chamadas por hora; só perfis **Privado** se a classificação o exigir |
| `connections` | Chamar ferramentas de Ligações nomeadas no manifesto | Pergunta por Ligação; só leitura por omissão; escrita exige aprovação em cada chamada | Passa pelo Decisor |
| `files` | Ler um ficheiro que a pessoa escolhe; descarregar um ficheiro gerado | Um seletor de ficheiros por pedido | 30 MB |
| `network` | `fetch` para domínios nomeados | Pergunta por domínio | — |
| `artifacts` | Ler outro artefacto do mesmo projeto | Pergunta | Só leitura |
| `message` | Pôr texto na caixa de escrita do chat | A pessoa vê e envia | — |

Regras:

- **A aplicação declara o que quer** no campo `capabilities` do manifesto. O que não está declarado é recusado sem perguntar.
- **As credenciais nunca entram na caixa de areia.** A aplicação pede "lista os eventos de amanhã"; o Cortex chama a Ligação e devolve só o resultado.
- **Uma versão nova que peça mais permissões volta a perguntar.** As concedidas ficam ligadas ao hash da versão que as pediu.
- **Tudo fica no registo de auditoria** (aplicação, capacidade, hora, tamanho).
- **Texto que chega de Ligações é dado, não instrução.** Uma aplicação com `model` e `connections` ao mesmo tempo é o caso clássico de injeção de instruções; por omissão, as duas juntas exigem modo avançado.
- **Aplicações importadas de fora** (de um ZIP ou de outra pessoa) começam sem nenhuma permissão e com um aviso.
- **Política de organização** pode fechar capacidades por tipo (secção 6.6).

---

## 12. Compatibilidade com Office

**Estratégia: formatos abertos como verdade; DOCX, PPTX e XLSX como entrada e saída.** O Cortex não é um editor de Office e não tenta ser.

| | Verdade no Cortex | Entra | Sai | O que se perde |
|---|---|---|---|---|
| Documento | Markdown (com tabelas, notas de rodapé, fórmulas, imagens em `recursos/`) | DOCX, ODT, PDF (texto), HTML | DOCX, ODT, PDF, HTML, EPUB | À entrada: estilos à medida, caixas de texto, cabeçalhos e rodapés, alterações registadas e comentários (podem ir para um anexo). À saída: nada de essencial; o aspeto vem do modelo de exportação. |
| Apresentação | Markdown Marp (um diapositivo por `---`, tema em CSS) | PPTX, ODP (texto, imagens e notas, um diapositivo por secção) | PDF, HTML, PPTX | PPTX "fiel" sai com cada diapositivo como imagem (não editável). PPTX "editável" é gerado por código com caixas de texto e imagens a sério, com disposição mais simples que o tema. Animações e transições não existem. |
| Folha | CSV por folha + `datapackage.json` (tipos de coluna) + `formulas.json` (fórmulas e formatos por célula) | XLSX, XLS, ODS | XLSX, ODS, CSV | À entrada: macros, tabelas dinâmicas, gráficos embutidos, formatação condicional complexa. Fórmulas preservadas como texto; calculadas só se o motor as conhecer. |

Regras de ida e volta:

1. **Importar cria um artefacto novo e guarda o original** como recurso (`recursos/original.docx`), com hash. Nada se perde, mesmo que a conversão perca.
2. **A app diz o que não trouxe**: "Importei o texto, 3 tabelas e 5 imagens. Não importei: 2 comentários, o cabeçalho, as alterações registadas."
3. **Não há sincronização nos dois sentidos com um ficheiro Office.** Se a pessoa editar o DOCX exportado no Word, volta a importar; o Cortex mostra o diff em relação à versão de onde saiu a exportação (sabe qual foi, pelo hash).
4. **Para trabalho que tem de ficar em Office** (um modelo de proposta da empresa com 40 estilos), o caminho é outro: o ficheiro fica como está na pasta de trabalho e o modelo altera-o por código (`python-docx`, `openpyxl`, `python-pptx` no contentor), guiado por competências, como fazem o Claude e o Onyx. É um ficheiro, não um artefacto com editor; o envelope regista-o na mesma, com `source.format: docx`.
5. **Modelos da organização**: um DOCX de referência e um tema de diapositivos dão a marca às exportações (secção 6.6).
6. **LibreOffice**: usado só se já estiver instalado, para conversões difíceis (PPTX editável a partir de Marp, ODT ↔ DOCX fiel). Nunca incluído na app.

---

## 13. Histórias de utilizador

**Ana, estudante** (modo simples)

- Como Ana, quero pedir "faz-me um resumo do capítulo 4 com um esquema" e receber um **Documento** com um diagrama, para estudar e imprimir em PDF.
- Como Ana, quero transformar o resumo em **cartões de estudo** e estudá-los numa pequena aplicação que se lembra do que já sei, para rever antes do teste.
- Como Ana, quero ouvir o resumo no autocarro, por isso peço "lê-me isto como um resumo de 5 minutos" e recebo um **Áudio** em português.
- Como Ana, quero selecionar um parágrafo e pedir "explica isto de forma mais simples" sem o resto do documento mudar.
- Como Ana, quero descarregar o trabalho em **Word**, porque a professora pede `.docx`.

**Rui, dono de loja** (modo simples)

- Como Rui, quero uma **Folha** com as vendas do mês e os totais, que eu possa corrigir à mão e descarregar em **Excel** para o contabilista.
- Como Rui, quero uma **Aplicação** de orçamentos que guarde os meus preços e clientes de uma vez para a outra.
- Como Rui, quero um **cartaz** da promoção de Natal (Imagem) e a mesma arte em tamanho de Instagram.
- Como Rui, quero pedir uma **peça 3D** — "um suporte para etiquetas de preço com 60 × 40 mm" — ver o modelo a rodar, mudar a largura num controlo e abri-lo no programa da impressora.
- Como Rui, quero que o agente das encomendas me deixe todas as manhãs um **relatório** que é sempre o mesmo artefacto, com a versão de hoje e as dos outros dias.

**Marta, investigadora** (modo avançado)

- Como Marta, quero que cada **gráfico** guarde a especificação e os dados de onde veio, para o refazer quando os dados mudarem.
- Como Marta, quero ver em cada relatório **que fontes e que modelo** o produziram, e de que versão dos dados deriva.
- Como Marta, quero exportar um projeto inteiro num pacote com metadados (RO-Crate) para depositar com o artigo.
- Como Marta, quero um **quadro branco** onde colo as notas de 20 artigos e peço para as agrupar por método.
- Como Marta, quero marcar um conjunto de dados como **confidencial** e ter a certeza de que só os modelos em Privado (no computador) o leem.

**Tiago, programador** (pilar Código visível)

- Como Tiago, quero que uma tarefa de código me entregue, além do PR, um **diagrama de arquitetura** e um **relatório de revisão** como entregáveis ligados à tarefa.
- Como Tiago, quero abrir a **fonte** de qualquer artefacto, ver o diff entre versões e pôr a pasta de artefactos de um projeto num repositório git.
- Como Tiago, quero escrever uma peça em **OpenSCAD**, ver a pré-visualização ao lado, pedir "arredonda os cantos 2 mm" como edição dirigida e exportar **3MF**.
- Como Tiago, quero que uma aplicação minha chame o modelo e uma Ligação (o Git) com permissões que eu vejo e controlo.
- Como Tiago, quero esboçar a arquitetura num quadro e pedir "gera o plano de tarefas a partir disto".

**Sofia, analista** (modo avançado, numa organização)

- Como Sofia, quero um **painel** que lê as vendas pela Ligação à base de dados e mostra a hora da última atualização.
- Como Sofia, quero que a **Apresentação** mensal saia com o tema da empresa e em PowerPoint.
- Como Sofia, quero que todos os relatórios tenham **classificação, etiquetas e dono** obrigatórios antes de serem partilhados com a organização.
- Como Sofia, quero saber **de que versão da folha** saiu o PDF que enviei à direção, e ser avisada de que está desatualizado.
- Como Sofia, quero procurar "margem por canal" e encontrar a folha, o gráfico e a apresentação, de qualquer projeto a que tenho acesso.

---

## 14. Correspondência com o roteiro único

Os artefactos não criam fases próprias: cada peça entra na fase a que pertence e o que é pacote opcional fica em R8. As fases R9 a R12 são as do Hub ([relatório 10](10-hub-de-dados-e-conhecimento-partilhado.md)), que assenta neste armazém. Segue a nota "Artefactos no roteiro" da [visão canónica](VISAO-CANONICA.md) (secção 6): o envelope v1 e a lista fechada de tipos ficam decididos **antes de R2**; os tipos essenciais e a galeria entram em R2 a R4; os tipos "a seguir" entram depois de R4.

| Fase | O que entra de artefactos | Tipos tocados | Esforço |
|---|---|---|---|
| **R0** Correções rápidas | Traduzir os textos dos painéis de canvas, folha, aplicação e Outputs. Incluir Mermaid e Marp na app (deixar de os ir buscar à Internet). Fechar `connect-src` das aplicações para `'none'` por omissão. | Diagrama, Apresentação, Aplicação | P |
| **R1** Base | Edição dirigida na ferramenta `canvas` (operações em vez de reescrever tudo): menos tokens e respostas mais rápidas, que é o objetivo da fase. As permissões por sessão passam a cobrir as capacidades das aplicações. | Documento, Folha, Aplicação | M |
| **R2** Simples e avançado | **Armazém único e envelope v1**, com migração dos canvases. Galeria **Artefactos** na Biblioteca (substitui "Resources" e "Apps"). Menu "Criar" simples e avançado. Cabeçalho comum no painel. Editor de documentos com formatação. Exportar DOCX e PDF. Apresentação como tipo, com modo de apresentar e PDF. Imagem e Código como artefactos. | Documento, Folha, Apresentação, Aplicação, Imagem, Diagrama, Código | G |
| **R3** Código | Entregáveis de uma tarefa (`origin.codeTaskId`). "Copiar para o repositório". Diagramas de arquitetura. | Código, Diagrama, Documento | P |
| **R4** Projetos | Separador Ficheiros do projeto com os artefactos. Caderno do projeto e Registo de decisões nascem no envelope. "Guardar os artefactos numa pasta à minha escolha" (e git). Importar DOCX, PPTX, XLSX como artefactos. Modelos de documento e de apresentação. | Documento, Folha, Apresentação; tipos internos | M |
| **R5** Modelos | `classification` decide que perfis podem ler um artefacto (Privado ou cloud). Capacidade `model` das aplicações, com perfil Rápido por omissão. O Decisor aplica as políticas por tipo. | Aplicação | M |
| **R6** Agentes | Resultados de execução como artefactos com versões (`origin.agentRun`). Relatório e gravação da máquina. Capacidade `connections` das aplicações; painéis com dados vivos. Protocolo MCP Apps no anfitrião (interfaces de Ligações MCP no chat). | Aplicação (painel), Documento, Vídeo | M |
| **R7** Voz | Tipo **Áudio**: resumo falado de qualquer artefacto, com guião editável e Kokoro pt-PT. | Áudio | M |
| **R8** Emagrecer | Um só mecanismo de versões (apagar os outros dois). Desenhadores pesados como pacotes opcionais: **Quadro branco**, **3D e CAD**, folha com fórmulas (IronCalc), **Dados e gráficos**, Página, Notebook, Formulário. Manifesto nas competências. Exportar tudo como RO-Crate. | Quadro branco, 3D e CAD, Dados, Página, Notebook, Formulário | G (por pacotes) |
| **R9** Hub pessoal | Os tipos `source`, `recipe` e `topic` passam a ser guardados no armazém (modo 1, local). As citações de um artefacto apontam para a Fonte e para a cópia em `blobs/sha256/`. | Tipos do Hub; todos (citações) | ver relatório 10 |
| **R10** Hub de equipa | Modo 2 do armazém para equipas: pasta partilhada cifrada. "Publicar no Hub" um artefacto ou um caderno, com pré-visualização do que sai. O modo 3 (balde S3) serve de pasta de equipa. | Todos | ver relatório 10 |
| **R11** Servidor do Hub | Modo 4: o servidor Cortex com SSO e permissões por pessoa. Publicar para fora. | Todos | ver relatório 10 |
| **R12** Estrutura | O tipo `entity` e as relações. | Tipos do Hub | ver relatório 10 |
| Sem fase atribuída | Comentários e coedição; assinatura C2PA. | — | G |

Dependências: o armazém de R2 é pré-requisito de tudo o resto, incluindo o Hub (R9 a R12). O Quadro branco e o 3D (ambos em R8, como pacotes opcionais) só dependem do armazém e do `iframe`, por isso podem ser antecipados para logo a seguir a R4 se o dono quiser; o 3D é o candidato natural a ser puxado para a frente. O Áudio fica em R7 porque depende da voz.

---

## 15. Decisões em aberto para o dono

| # | Decisão | Recomendação |
|---|---|---|
| 1 | **Aceitar a definição e a lista fechada de 15 tipos** (mais os internos e os quatro do Hub: `source`, `recipe`, `topic`, `entity`)? | Sim, tudo já no esquema v1. Tudo o resto são `subtype`. |
| 2 | **Aceitar o envelope da secção 6.1 como esquema v1** e publicá-lo no repositório? | Sim; rever os nomes dos campos uma vez, antes de R2, porque depois custa a mudar. |
| 3 | **Nomes das chaves em inglês** (como o resto do código) ou em português? | Inglês nas chaves; português só na interface e nos nomes das pastas. |
| 4 | **Pasta legível contra cifra em repouso**: por omissão cifrado (como hoje) ou em claro? | Cifrado por omissão; em claro por projeto, por escolha. |
| 5 | **Editor de documentos**: Tiptap (formatação rica, mais peso) ou manter Markdown com barra de ferramentas? | Tiptap dentro do `iframe`, com Markdown como fonte. |
| 6 | **Folha com fórmulas**: IronCalc já em R2, ou ficar em CSV e adiar para R8? | Adiar: CSV com tipos chega para a Ana e o Rui; a Sofia precisa de fórmulas. |
| 7 | **Quadro branco**: Excalidraw (traz React, mas isolado no `iframe`) ou JSON Canvas com editor próprio e leve? E fica em R8 (pacote opcional) ou sobe para logo a seguir a R4? | Excalidraw; JSON Canvas como formato de troca. Subir se os Projetos precisarem dele para planear. |
| 8 | **3D**: fica em R8 ou sobe para logo a seguir a R4? | Subir, se a impressão 3D for um público-alvo: é o tipo que mais distingue o Cortex. |
| 9 | **Motor CAD**: só OpenSCAD, ou também build123d (STEP) desde o início? | Só OpenSCAD; build123d quando alguém pedir STEP. |
| 10 | **Pandoc**: descarregar na primeira exportação, ou escrever DOCX em Rust (`docx-rs`) sem dependência externa? | Começar com `docx-rs` para o caso simples; Pandoc como opção para ODT, EPUB e importação fiel. |
| 11 | **Aplicações com `model` e `connections` ao mesmo tempo**: permitir em modo simples? | Não; só em avançado, por causa da injeção de instruções. |
| 12 | **Adotar o protocolo MCP Apps** como ponte das aplicações do Cortex? | Sim: uma só caixa de areia para as aplicações próprias e para as interfaces de Ligações MCP. |
| 13 | **Limite de versões**: 50 (canvas) e 30 (resto) hoje. Passar a ilimitado com blobs deduplicados, ou manter um teto? | Sem teto por omissão; política de retenção por organização. |
| 14 | **Geradores de malha 3D**: oferecer uma Ligação à Meshy ou à Tripo, ou não tocar? | Não incluir; documentar como Ligação opcional. |
| 15 | **Modo organização**: há um cliente ou parceiro concreto que justifique desenhar já o servidor? | Não construir; garantir só que o esquema e o traço `ArtifactStore` o permitem. O servidor é o Servidor do Hub (R11) e só avança depois de um ensaio com uma equipa-piloto (relatório 10). |
| 16 | **Nome na interface**: "Artefactos" é claro para a Ana e o Rui? Alternativas: "Criações", "Trabalhos". | Testar com três pessoas antes de R2. |

---

## 16. Por confirmar

Não verificado em fonte primária a 2026-12-16, ou verificado só em parte:

**Mercado**

- Microsoft: Copilot Pages, Create, Researcher/Analyst, App Builder e Workflows (nenhuma página lida). Copilot Notebooks: os resultados de pesquisa indicam que geram Word, Excel, PowerPoint, mapas mentais e relatórios interativos (julho e outubro de 2026), mas as páginas não foram abertas. Microsoft Whiteboard com Copilot.
- ChatGPT: histórico de versões, comentários e exportação das Pages; estado atual do Sora; se um Site pode chamar o modelo de dentro; a retirada do Canvas foi lida nas notas de versão, mas a página de ajuda do Canvas dá erro 404.
- Claude: se existe vista de diff; interface de histórico e restauro em Docs, Slides e Sheets; as páginas oficiais contradizem-se sobre ligações públicas em artefactos com conectores; datas exatas de disponibilidade geral do Data.
- Gemini: Gems; Gemini no Workspace; exportação de tabelas para Sheets; data exata da mudança de nome NotebookLM → Gemini Notebook; PPTX do Notebook com diapositivos em imagem (só resultado de pesquisa).
- Mistral: se "Le Chat" mudou de nome para "Vibe Work" (é o que a documentação mostra). Perplexity: estado atual de Labs, Pages e Comet. Manus: repetição de sessões e folhas. Genspark: Sheets, Docs, Sparkpages, AI Drive. v0: nada lido diretamente. LobeHub: tipos de artefacto em 2026 e termos exatos da licença. LibreChat: licença (MIT de memória).
- Canva, Mural, Apple Freeform, Kuse, Flowith, Napkin, Heptabase, Scrintal, Poe: não verificados.
- Matriz da secção 3.4: as células de imagem, vídeo e áudio de Copilot, Open WebUI, LibreChat e Onyx vêm de memória.
- Secção 4.2: as linhas marcadas [M] (Stitch, v0, Sora e Veo no chat, Airtable, notebooks, mapas, `.ics`, Croissant).
- C2PA: a versão mais recente (2.3 confirmada; 2.4 e 2.5 referidas por fontes secundárias).

**Bibliotecas e licenças**

- OpenSCAD: a expressão "ou posterior" está na declaração do playground oficial e em várias fontes secundárias, mas o pacote npm `openscad-wasm` diz só "GPL-2.0". **Ler os cabeçalhos do código antes de incluir.** Se for "só GPL-2.0", não pode ser ligado a uma app GPL-3.0 (pode na mesma correr como processo à parte).
- OpenSCAD em WASM: exportação 3MF; tamanho do pacote.
- OCP.wasm: tamanho da transferência e tempo de arranque.
- Univer: que funções são do núcleo aberto e quais são pagas (a página de comparação não foi lida).
- IronCalc: leitura e escrita de XLSX (de memória); maturidade (versão 0.9).
- Tiptap: lista das extensões pagas.
- Pandoc: "ou posterior" (o ficheiro lido é o texto da GPLv2).
- LibreOffice: licença e tamanho (de memória). ffmpeg: licença conforme as opções de compilação (de memória).
- Esquemas de endereço dos fatiadores com ficheiros locais; sintaxe completa da linha de comandos; identificadores Flatpak.
- Licenças de Konva, Fabric.js, xyflow e draw.io (de memória).
- Excalidraw: ferramentas do servidor MCP oficial e como edita um diagrama existente.
- Nenhum estudo publicado que compare leitura de quadros por JSON e por captura de ecrã.
- O teste OpenSCAD contra CadQuery tem um agente por caso e autores com interesse comercial; os números do texto e da tabela não batem em dois sítios.

**Cortex**

- O comportamento em Windows e macOS do esquema `cortexapp://` com as alterações de CSP propostas não foi testado.
- O tamanho real que cada desenhador acrescenta à app não foi medido.
- A imagem do contentor "workbench" tem `openpyxl`, mas não tem `python-docx` nem `python-pptx`; a via "ficheiro Office alterado por código" (secção 12) exige acrescentá-los.

---

## 17. Fontes

Todas consultadas a 2026-12-16. A data entre parênteses é a da página, quando existe.

**Código do Cortex** (commit `836e100`)

- `src-tauri/src/chat/toolkit/canvas.rs`, `sheets.rs`, `outputs.rs`, `sandbox.rs`, `workbench.rs`
- `src-tauri/src/chat/multimedia/media.rs`, `videogen.rs`, `animation.rs`, `recorder.rs`, `video.rs`
- `src-tauri/src/chat/commands/canvases_commands.rs`, `exports_commands.rs`
- `src-tauri/src/chat/integrations/share.rs`, `src-tauri/src/chat/storage/sync.rs`
- `src-tauri/src/chat/turn/builtins/schemas.rs` (ferramenta `canvas`)
- `src-tauri/crates/cortex-traces/src/lib.rs`, `registry.rs`
- `src-tauri/crates/cortex-store/src/lib.rs`, `versions.rs`, `at_rest.rs`, `index.rs`, `backup.rs`
- `src-tauri/assets/workbench/Containerfile`
- `webview/pages/app/canvas/canvas.ts`, `sheet.ts`, `diagrams.ts`, `outputs.ts`, `versions.ts`, `share.ts`; `webview/pages/app/pages/apps.ts`
- `docs/screenshots/app-panel.png`

**Claude**

- https://support.claude.com/en/articles/9487310-what-are-artifacts-and-how-do-i-use-them
- https://support.claude.com/en/articles/9547008-share-artifacts
- https://support.claude.com/en/articles/12111783-create-and-edit-files-with-claude
- https://support.claude.com/en/articles/12512180-using-skills-in-claude
- https://support.claude.com/en/articles/16923645-get-started-with-claude-docs
- https://support.claude.com/en/articles/14729249-use-artifacts-in-claude-cowork
- https://code.claude.com/docs/en/artifacts.md
- https://claude.com/blog/artifacts-in-claude-code (2026-06-18)
- https://claude.com/changelog/claude-whiteboards-beta (2026-11-10)
- https://claude.com/resources/articles/install-as-app (2026-11-24)
- https://tollbit.theregister.com/a/5308988 (2026-11-10)

**OpenAI**

- https://help.openai.com/en/articles/6825453-chatgpt-release-notes (entradas de 2026-02 a 2026-12-14)
- https://help.openai.com/articles/20001339-creating-and-using-chatgpt-sites
- https://learn.chatgpt.com/docs/artifacts-viewer
- https://developers.openai.com/apps-sdk

**Google**

- https://support.google.com/gemini/answer/16047321 (Canvas)
- https://support.google.com/gemini/answer/15719111 (Deep Research)
- https://support.google.com/notebooklm/answer/16757456 (apresentações)
- https://github.com/google/A2UI

**Microsoft**

- https://www.microsoft.com/en-us/microsoft-365/blog/2026/04/22/copilots-agentic-capabilities-in-word-excel-and-powerpoint-are-generally-available/ (2026-04-22)
- https://www.microsoft.com/en-us/microsoft-365/blog/2026/03/09/powering-frontier-transformation-with-copilot-and-agents (2026-03-09)
- https://techcommunity.microsoft.com/blog/microsoft365copilotblog/what's-new-in-microsoft-365-copilot--july-2026/4538332
- Só resultado de pesquisa: https://techcommunity.microsoft.com/blog/microsoft-copilot-blog/whats-new-in-notebooks--october-2026/4559105

**Outros produtos**

- https://docs.mistral.ai/le-chat/content-creation/canvas · https://docs.mistral.ai/resources/release-notes/vibe-slides-public-preview
- https://www.perplexity.ai/help-center/en/articles/12528830-creating-assets-with-perplexity-overview.md
- https://manus.im/docs/features/slides.md · https://manus.im/docs/llms.txt
- https://www.genspark.ai/helpcenter/ai-slides
- https://docs.lovable.dev/llms.txt · https://support.bolt.new/llms.txt · https://docs.replit.com/llms.txt
- https://www.notion.com/releases (entradas até 2026-12-01)
- https://docs.openwebui.com/features/chat/code-execution · https://docs.openwebui.com/features/notes · https://github.com/open-webui/open-webui
- https://www.librechat.ai/docs/features/artifacts · https://www.librechat.ai/docs/features/code_interpreter
- https://lobehub.com/docs/usage/getting-started/page · https://github.com/lobehub/lobehub
- https://docs.onyx.app/overview/core_features/craft · https://github.com/onyx-dot-app/onyx
- https://docs.anythingllm.com/agent/usage/document-generation-agent
- https://www.jan.ai/changelog/2026-06-24-jan-v0.8.3 (2026-06-24)
- https://github.com/enricoros/big-AGI · https://github.com/kortix-ai/suna · https://github.com/OpenHands/OpenHands

**Quadros brancos**

- https://raw.githubusercontent.com/tldraw/tldraw/main/LICENSE.md · https://tldraw.dev/community/license · https://tldraw.dev/starter-kits/agent
- https://tldraw.dev/blog/tldraw-offline (2026-07-16) · https://tldraw.dev/blog/agents-cant-point (2026-08-11)
- https://github.com/excalidraw/excalidraw · https://plus.excalidraw.com/docs/sdk/codebase/json-schema · https://github.com/excalidraw/excalidraw-mcp
- https://jsoncanvas.org/spec/1.0/ (2024-03-11) · https://github.com/obsidianmd/jsoncanvas
- https://github.com/plait-board/drawnix · https://github.com/toeverything/blocksuite
- https://developers.miro.com/docs/miro-mcp · https://developers.figma.com/docs/figma-mcp-server/

**Normas**

- https://blog.modelcontextprotocol.io/posts/2026-07-28/ (MCP 2026-07-28)
- https://github.com/modelcontextprotocol/ext-apps (especificação `2026-01-26/apps.mdx`)
- https://a2a-protocol.org/latest/specification/
- https://agentskills.io/home
- https://www.researchobject.org/ro-crate/specification/1.2/ (2025-06-04)
- https://frictionlessdata.io/blog/2024/06/26/datapackage-v2-release/ (2024-06-26)
- https://spec.c2pa.org/specifications/specifications/2.3/specs/C2PA_Specification (2026-01)
- https://schema.org/CreativeWork · https://www.w3.org/TR/prov-o/ · https://www.dublincore.org/specifications/dublin-core/dcmi-terms/ · https://json-schema.org/draft/2020-12 · https://spdx.org/licenses/ (normas estáveis, citadas de memória)

**3D e CAD**

- https://modelrift.com/blog/cadquery-vs-openscad/ (2026-09-12)
- https://github.com/openscad/openscad-playground · https://github.com/Adam-CAD/CADAM
- https://github.com/yeicor/OCP.wasm · https://github.com/yeicor-3d/yet-another-cad-viewer
- https://github.com/elalish/manifold · https://github.com/kovacsv/Online3DViewer · https://github.com/KittyCAD/modeling-app
- https://github.com/Tencent-Hunyuan/Hunyuan3D-2.1 (licença) · https://github.com/microsoft/TRELLIS.2 · https://github.com/Stability-AI/stable-fast-3d
- https://docs.meshy.ai/en/api/image-to-3d · https://developers.tripo3d.ai/
- Código dos fatiadores: PrusaSlicer `src/slic3r/GUI/Downloader.cpp`; BambuStudio `src/slic3r/GUI/GUI_App.cpp`; OrcaSlicer `src/slic3r/GUI/Downloader.cpp`; Cura `cura/CuraApplication.py`

**Bibliotecas** (ficheiro de licença no repositório e campo de licença no npm ou crates.io)

- IronCalc, Univer (`README.md`), HyperFormula (`LICENSE.txt`: proprietária desde a 4.0.0, de 2026-12-02), Handsontable, Luckysheet (arquivado a 2025-10-30), SheetJS, `calamine`, `rust_xlsxwriter`
- Typst, Pandoc, `docx-rs`, mammoth, Tiptap, Milkdown, BlockNote, CodeMirror
- marp-core, marp-cli (`README.md`), PptxGenJS, reveal.js
- Mermaid, D2, Vega-Lite, ECharts, Pyodide, pdf.js, wavesurfer.js, Kokoro, JSON Forms
- three.js (ramo `dev`, pastas `examples/jsm/loaders` e `exporters`), three-mesh-bvh, `threemf`, `stl_io`, occt-import-js, replicad, JSCAD
- Remotion (licença própria: não usar), WebContainers (motor proprietário: não usar)
