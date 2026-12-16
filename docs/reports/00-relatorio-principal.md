# Cortex Desktop — Relatório principal de análise

**Data:** 16 de dezembro de 2026 · **Base analisada:** `master` @ `836e100` · **Âmbito:** toda a app (código, documentação, interface ao vivo), mercado de modelos e ferramentas de dezembro de 2026.

Este é o relatório de visão geral. Os termos e as decisões comuns a todos os relatórios estão fixados na [visão canónica](VISAO-CANONICA.md); quando um relatório diz outra coisa, vale o que lá está. Os detalhes, as fontes e os caminhos de código estão nos relatórios por área:

| # | Relatório | Pergunta a que responde |
|---|---|---|
| 01 | [Visão do produto e casos de uso](01-visao-e-casos-de-uso.md) | Para quem é a app, e como é que cada pessoa a deve usar? |
| 02 | [Arquitetura e funcionalidades](02-arquitetura-e-funcionalidades.md) | O que existe, onde está no código, o que falta e o que sobra? |
| 03 | [Testes de UX e casos de uso](03-ux-testes-e-casos-de-uso.md) | O que acontece quando uma pessoa real usa a app hoje? (31 capturas) |
| 04 | [Design e simplificação](04-design-e-simplificacao.md) | Como mostrar menos sem perder poder? (6 wireframes) |
| 05 | [Modelos locais e de decisão](05-modelos-locais.md) | Que modelos usar neste PC e como reduzir a escolha? |
| 06 | [Voz e agente de voz](06-voz-e-agente-de-voz.md) | Como ter um modo de voz rápido, por camadas, inspirado no Skydive? |
| 07 | [Agentes, computer use e conectores](07-agentes-computer-use-e-conectores.md) | Como dar a cada agente a sua máquina (Podman/Docker)? |
| 08 | [Código e projetos](08-codigo-e-projetos.md) | Como fazer projetos com conhecimento partilhado e código com worktrees? |
| 09 | [Artefactos](09-artefactos.md) | O que a app produz, mostra, edita e guarda, e com que esquema comum? |
| 10 | [Hub de dados e conhecimento partilhado](10-hub-de-dados-e-conhecimento-partilhado.md) | Como é que o trabalho de uma pessoa serve as outras, com fontes validadas e receitas de dados? |

---

## 1. Resumo em dez linhas

1. **A base técnica é boa; o produto está largo demais.** São 90 mil linhas de Rust bem testadas (805 testes), com camadas verificadas em CI. A documentação conta 315 funcionalidades "feitas". Mas os quatro pilares da visão são os mais finos: o modo Código tem cerca de 1 600 linhas e os Projetos menos de 500. Só a auto-melhoria (evals, aprendizagem, ferramentas que o agente escreve) tem cerca de 9 000.
2. **Um utilizador simples vê tudo ao mesmo tempo.** Há cerca de 20 controlos na barra lateral antes do primeiro chat, 15 entradas (10 com submenu) no botão `+` e cerca de 60 definições com nome nas Definições, com 170 a 230 controlos conforme o método de contagem. O compositor mostra-lhe o modo de aprovação, o nível de raciocínio e o nome técnico do modelo.
3. **Os mesmos conceitos aparecem em vários sítios.** Os conectores aparecem em cerca de 9 lugares e "Agente" tem 5 significados. Há 11 mecanismos de extensão e o conhecimento fica guardado em 9 sítios.
4. **Problemas visíveis que se resolvem depressa:** menus translúcidos com texto ilegível, textos em inglês ("Accept edits", "New chat in…"), contador de tokens sempre à vista, e Ctrl+L global a colidir com outras apps.
5. **Os projetos partilham pouco:** os 400 primeiros caracteres da última resposta dos 8 chats mais recentes. A opção vem desligada. No teste ao vivo, o segundo chat contradisse uma decisão tomada no primeiro.
6. **No modo Código, os worktrees só se criam.** Não se listam nem se limpam, e não há fusão nem uma vista de tarefas em paralelo. Cada worktree ganha acesso global e permanente a ficheiros. O `bash` corre sem sandbox.
7. **Os agentes não têm computador próprio.** O computer use controla o ecrã real do utilizador. O Podman já está instalado e pronto neste PC, por isso dar uma máquina a cada agente é a peça que falta.
8. **Os modelos locais estão desatualizados.** O motor embutido só carrega famílias antigas (Qwen2.5/Qwen3) e só usa o processador. A proposta é juntar à app o `llama-server` (Vulkan) com três perfis (Rápido, Equilibrado, Inteligente) escolhidos automaticamente pelo hardware, mais embeddings e Decisor sem pergunta.
9. **A voz é por turnos e lenta:** 4 a 15 s até à primeira palavra, sem interrupção por voz. Além disso, a voz por defeito (`tts-1`) **deixa de funcionar a 6 de janeiro de 2027**.
10. **Recomendação:** reorganizar a app à volta de **Chat · Projetos · Código · Agentes**, com um centro **Ligações**, uma **Biblioteca** e definições **Básico/Avançado**. Investir a fundo nesses quatro pilares e pôr o resto atrás de "Avançado" ou de funcionalidades opcionais.

---

## 2. A visão: uma fábrica de software pessoal

O objetivo é que uma pessoa faça tudo a partir de uma só app: conversar, organizar trabalho em projetos, programar com agentes em paralelo e delegar tarefas a agentes autónomos que têm o seu próprio computador. Tudo isto ligado às ferramentas que a pessoa já usa.

```mermaid
flowchart TB
    U([Utilizador]) --> C[Chat<br/>pergunta e resposta]
    U --> P[Projetos<br/>vários chats, um caderno partilhado]
    U --> K[Código<br/>repositório → tarefas → worktrees → PR]
    U --> A[Agentes<br/>cada um com a sua máquina e agenda]

    subgraph NC["Núcleo comum"]
      M["Modelos<br/>perfis: Rápido · Equilibrado · Inteligente<br/>na cloud ou Privado (no computador)"]
      D["Decisor<br/>modelo de decisão tipo Jev: encaminha, aprova, escala"]
      KN["Conhecimento<br/>caderno do projeto · registo de decisões · Biblioteca"]
      L[Ligações<br/>Podman/Docker · Git · Email · Calendário · MCP]
      V[Voz<br/>fala ↔ texto em contínuo]
    end

    C & P & K & A --> D --> M
    C & P & K & A --> KN
    K & A --> L
    V -.-> C & A
```

Cada pilar tem um papel claro:

| Pilar | Para quem | Unidade de trabalho | Hoje | Alvo |
|---|---|---|---|---|
| **Chat** | Todos | Chat (uma conversa) | Maduro, mas sobrecarregado de opções | Simples por defeito, com o resto em "Mais" |
| **Projetos** | Quem trabalha um tema durante semanas | Projeto = chats + caderno + decisões + ficheiros | Resumo de 400 caracteres, desligado | Caderno do projeto automático, registo de decisões, pesquisa dentro do projeto ([08](08-codigo-e-projetos.md) §4) |
| **Código** | Programadores | Repositório → tarefa → worktree → PR | Sessão numa pasta, worktree só criado | Quadro de tarefas, worktree gerido, revisão de diff, PR e merge, limpeza segura ([08](08-codigo-e-projetos.md) §5) |
| **Agentes** | Quem quer delegar | Agente = instruções + máquina + agenda + ligações | Muita configuração, sem máquina própria | Uma máquina Podman por agente, ecrã ao vivo com "Assumir controlo" ([07](07-agentes-computer-use-e-conectores.md) §6) |

---

## 3. O que está bem e deve ficar

- **O núcleo:** um único ciclo de agente e uma única porta de aprovação para todos os caminhos (janela, terminal, agendamentos, API local). As camadas são verificadas por `scripts/check-layers.py`. Os dados são locais, em JSON documentado, e as chaves ficam no keychain.
- **As respostas** foram rápidas e corretas nos testes. Um bug foi corrigido em cerca de 10 s, com diff e verificação. O rascunho de agente a partir de uma frase ficou excelente, e os anexos foram lidos de imediato ([03](03-ux-testes-e-casos-de-uso.md) §4).
- **A segurança:** aprovações que explicam o porquê, deteção de exposição a injeção de prompts, cofre, registo de auditoria e o contentor Podman endurecido do `run_code`.
- **A tradução:** o português é europeu e cobre 100% do catálogo. Os problemas são de texto que não chega ao tradutor, não de tradução em falta.

---

## 4. Os grandes problemas

### 4.1 Demasiado à vista e repetido

![O menu de modo: "Accept edits" por traduzir e menu translúcido](images/ux-04-menu-modo-auto.png)

*O menu de modo no ecrã inicial: escolhas técnicas (Auto/Accept edits/Plano/Perguntar) num chat normal, texto por traduzir e o fundo a ver-se através do menu.*

- O botão `+` do compositor tem 15 entradas, 10 delas com submenu ([03](03-ux-testes-e-casos-de-uso.md), `ux-02`).
- As Definições têm 6 secções, cerca de 45 cartões e cerca de 60 definições com nome (58 entradas no índice de pesquisa). Os controlos são entre 170 e 230: o relatório 03 contou cerca de 170 no ecrã, o 02 mais de 200 por tipo de controlo no código e o 04 cerca de 230 por cartão. "Nome" aparece ao lado de hooks, temperatura e teclas Vim ([02](02-arquitetura-e-funcionalidades.md) §3, [04](04-design-e-simplificacao.md) §1).
- Conectores, Agentes e Agendado aparecem em vários sítios. Conhecimento, Bibliotecas, Recursos e Instruções são quatro páginas para uma ideia.

**Proposta:** um interruptor "Mostrar opções avançadas", desligado na primeira instalação. Com ele desligado, as Definições mostram só o **Básico**, com 4 secções (Perfil, Aparência, Modelo, Privacidade e permissões), e um utilizador novo vê cerca de 15 definições em vez de 60. A barra lateral mostra Chat, Projetos e Agentes; a entrada Código aparece quando a pessoa diz "sou programador" nas boas-vindas, abre um repositório ou liga as opções avançadas ([03](03-ux-testes-e-casos-de-uso.md) §6, [04](04-design-e-simplificacao.md) §3).

![Definições Básico vs Avançado](images/wire-04-definicoes-basico-avancado.png)

*Os wireframes foram desenhados antes da visão canónica: este ainda mostra 6 secções no Básico e "Privado" como quarto perfil. Vale o texto (ver [04](04-design-e-simplificacao.md) §5).*

### 4.2 Escolher modelo é técnico

O seletor mostra IDs como `claude-sonnet-5-5`, com duplicados e etiquetas em inglês. **Proposta:** escolher pela intenção com três perfis de modelo (Rápido · Equilibrado · Inteligente) e um interruptor "Privado (no computador)" que troca os três para modelos locais. "Ver todos os modelos" fica no modo avançado ([04](04-design-e-simplificacao.md) §4, [05](05-modelos-locais.md) §7).

![Seletor de modelo por intenção](images/wire-03-seletor-modelo.png)


### 4.3 Promessas que não se cumprem

- **O agente "que lê os emails todas as manhãs"** é criado sem ferramenta de email e sem agendamento. O próprio modelo diz ao utilizador para "ligar uma ferramenta de email", e não há botão para isso ([03](03-ux-testes-e-casos-de-uso.md), `ux-47`).
- **A memória partilhada do projeto** perdeu a decisão "ficar em Alfama", e o segundo chat respondeu o contrário (`ux-30`).
- **Escolher uma pasta no modo Código** dá acesso permanente de leitura e escrita, sem aviso (`ux-33`).

### 4.4 Desempenho

- Cada turno relê e decifra cerca de 10 ficheiros e reabre até 8 conversas (`turn/engine.rs:530-592`).
- Durante o streaming, a interface reconstrói a barra lateral e todo o Markdown da resposta a cada frame (`shell/main.ts:195`, `chat-view.ts:350`).

Isto vai notar-se em históricos longos ([02](02-arquitetura-e-funcionalidades.md) §5).

---

## 5. Modelos: menos escolha, melhor escolha

**Hardware deste PC:** Core Ultra 7 265H (16 threads, com NPU), 30 GB de RAM, RTX 500 Ada com 4 GB e Arc 140T.

| Perfil mostrado ao utilizador | Modelo local recomendado | Onde corre | Velocidade medida (16/12/2026) |
|---|---|---|---|
| Rápido | Qwen3.5-4B | Inteiro na RTX 500 (contexto de 8K) | 39 tok/s |
| Equilibrado + Visão | Qwen3.5-9B | GPU (CUDA) + CPU | 12 tok/s (só CPU: 8) |
| Inteligente | Gemma 4 26B-A4B (MoE) | CPU, com a atenção na GPU (CUDA) | 16 tok/s (só CPU: 12) |
| (automático) Embeddings | harrier-oss-v1-0.6b | CPU/GPU | — |
| (automático) Decisor | Laya-multilingual (0,45 GB) | CPU/NPU | ms |

- **Medições:** llama.cpp b12977, Q4_K_M, `llama-bench` com 3 repetições ([05 §5.4](05-modelos-locais.md)). No processador, usar 6 a 8 threads: com 16, a geração cai para um terço. Com Vulkan, dividir o modelo entre a placa e o processador é mais lento do que o processador sozinho, por isso Equilibrado e Inteligente pedem o build CUDA numa placa NVIDIA. O Arc 140T gera à velocidade do processador, mas lê o prompt 4 a 5 vezes mais depressa.
- **Cloud (gateway):** Rápido = Haiku 5.5, Equilibrado = Sonnet 5.5, Inteligente = Opus 5.5. O Fable 5.2 fica só em "Ver todos os modelos".
- **Decisor:** Laya local primeiro, Kev-4B para as dúvidas e Haiku 5.5 na cloud. É o mesmo Decisor no chat, na voz, nas aprovações e nos agentes.
- **Português europeu:** o AMALIA-9B é o único modelo feito para PT-PT. É preciso um pequeno teste antes de escolher o modelo por defeito.
- **Motor:** juntar à app o `llama-server` com Vulkan (NVIDIA, Intel e AMD num binário), manter Ollama e LM Studio como opções e usar o candle só para o Whisper ([05](05-modelos-locais.md) §6–7).
- **Computadores fracos** (8 GB, sem placa gráfica): Rápido = Qwen3.5-2B, Equilibrado = Qwen3.5-4B, e o perfil Inteligente usa a cloud ou aparece como "Não disponível neste computador" ([05](05-modelos-locais.md) §3.7).
- **Dispositivo:** "Automático" por defeito (placa dedicada, depois a integrada, depois o processador, que funciona sempre), com um teste curto no primeiro arranque. A escolha manual fica no modo avançado ([05](05-modelos-locais.md) §6.2).
- **NPU deste PC:** tem 13 TOPS e não serve para o chat. Fica como experiência depois de R7, para transcrição de voz e embeddings em fundo ([05](05-modelos-locais.md) §6.3).
- **Placa de 4 GB:** um dono de cada vez. No modo de voz, a placa fica com a transcrição e o modelo de conversa rápida, e o perfil Rápido passa para o processador ([05](05-modelos-locais.md) §6.4).

### O Decisor (modelo de decisão, tipo Jev)

Os "modelos de decisão" (Artificial Analysis Decision Index) escolhem uma opção de uma lista fixa e dão a probabilidade de cada uma, numa só chamada rápida e barata. No Cortex, um modelo destes é o **Decisor**:

```mermaid
flowchart LR
    I[Pedido] --> J{Decisor<br/>tipo Jev}
    J -- "responder já (p>0.8)" --> F[Modelo rápido local]
    J -- "precisa de ferramenta" --> T[Ferramenta / ligação]
    J -- "difícil ou incerto" --> R[Modelo de raciocínio na cloud]
    J -- "ação de risco" --> C[Pedir confirmação]
    J -- "dados sensíveis" --> L[Fica local]
```

Também serve para escolher o modo (chat/código/agente), pontuar o risco de aprovações e extrair campos de documentos. Há limiares propostos em [05](05-modelos-locais.md) §4.5.

> **Por confirmar:** o fabricante (TypeSafe AI), o preço e a velocidade do Jev vêm de pesquisa feita depois de a quota de pesquisa web acabar. As pontuações do índice v2.1 não se conseguiram ler (a página precisa de JavaScript).

---

## 6. Voz: de turnos para conversa contínua

**Hoje:** espera 1,3 s de silêncio → transcreve tudo → espera a resposta inteira (incluindo ferramentas) → sintetiza tudo → toca. São 4 a 15 s até à primeira palavra.

**O Skydive da OpenAI** (14/12/2026) mostrou o caminho para o computer use por voz. Recebe vídeo contínuo do ecrã e áudio em contínuo, começa a agir enquanto a pessoa ainda fala, dá prioridade ao rato do utilizador, faz uma pausa antes de ações irreversíveis e desenha no ecrã onde vai clicar. É **um único modelo**, sem camadas separadas, e ainda não tem API nem está disponível na UE.

**Proposta para o Cortex: cinco camadas** que dão o mesmo efeito com modelos que temos hoje. O objetivo é menos de 800 ms até à primeira palavra ([06](06-voz-e-agente-de-voz.md) §8):

```mermaid
flowchart LR
    MIC[Microfone] --> S1[1 · Fala<br/>Silero VAD + Smart Turn<br/>STT em contínuo]
    S1 --> S2[2 · Conversa rápida<br/>modelo pequeno local<br/>responde logo]
    S1 --> S3[3 · Decisão<br/>o Decisor]
    S3 --> S4[4 · Raciocínio<br/>modelo grande, em fundo]
    S3 --> S5[5 · Ação<br/>ferramentas · agentes · computer use]
    S4 --> S2
    S5 --> S2
    S2 --> TTS[TTS em contínuo<br/>frase a frase] --> SPK[Altifalante]
    SPK -. interrupção por voz .-> S1
```

| Peça | Local (este PC) | Cloud |
|---|---|---|
| Fala → texto | Nemotron 3.5 ASR Streaming 0.6B (pt-PT) | ElevenLabs Scribe v3 Live, Soniox, Speechmatics |
| Texto → fala | Kokoro pt-PT (voz de Lisboa); alternativa: Chatterbox pt-PT | Azure (vozes pt-PT nativas), ElevenLabs |
| Conversa rápida | Qwen3.5-2B (alternativa: Gemma 4 E2B) | Haiku 5.5 |
| Decisão | O Decisor: Laya, com Kev-4B para as dúvidas | Haiku 5.5 |

**Urgente:** substituir o `tts-1` por defeito em `audio.rs` antes de 6/1/2027.

---

## 7. Agentes com máquina própria

**O que o Grok Bot da xAI faz e o que o Cua (o "Koala") permite em open source:** cada agente trabalha num computador próprio, com ecrã, browser e apps. Neste PC já há Podman 6.2.1 sem root com o socket ativo, KVM e QEMU.

```mermaid
sequenceDiagram
    participant U as Utilizador
    participant C as Cortex
    participant P as Podman
    participant M as Máquina do agente<br/>(Xvnc + Chromium)
    U->>C: "Ligar Podman" (1 clique)
    C->>P: deteta o socket
    U->>C: cria agente "Pesquisa de preços"
    C->>P: cria contentor do agente (limites de CPU/RAM/rede)
    loop tarefa
      C->>M: vê o ecrã (frames VNC em contínuo)
      C->>M: clica / escreve / usa ferramentas
      C-->>U: ecrã ao vivo no painel lateral
    end
    U->>C: "Assumir controlo" (o rato do utilizador tem prioridade)
    C->>M: pausa antes de ações irreversíveis
```

**Fases próprias do relatório 07 ([07](07-agentes-computer-use-e-conectores.md) §7).** No roteiro único (§11), F0 e F1 são a fase R6; F2 e F3 vêm depois de R6:

| Fase | Conteúdo | Duração |
|---|---|---|
| F0 | Preparação | 3–5 dias |
| F1 | Primeira versão com uma máquina por agente | 2–3 semanas |
| F2 | Snapshots, Docker, replay | 3–4 semanas |
| F3 | Proxy de domínios, intermediário de credenciais, modelo de grounding local | 4–6 semanas |

**Ligações de base em falta:** Podman/Docker, CalDAV/CardDAV com escrita, SSH, Home Assistant, Nextcloud, Matrix e bases de dados. Git e RSS precisam de passar a ligações completas.

---

## 8. Projetos e Código

![Vista de projeto com conhecimento partilhado](images/wire-06-projeto-conhecimento.png)


- **Projetos:** cada chat ganha um cartão-resumo automático. O projeto tem um **caderno** consolidado em segundo plano e um **registo de decisões** (proposta → aceite → substituída), sempre com a origem citada, mais uma pesquisa limitada ao projeto e uma página inicial com abas ([08](08-codigo-e-projetos.md) §4).
- **Código:** um repositório tem várias **tarefas**, e cada tarefa é um chat com o seu worktree, branch e PR. O quadro de tarefas mostra o que está "A trabalhar", "Precisa de ti" e "Para rever". O `bash` de cada tarefa fica limitado ao seu worktree e pode correr num contentor Podman, a mesma tecnologia das máquinas dos agentes. Há também:
  - um `cortex.json` / `.worktreeinclude` para preparar cada worktree (dependências, `.env`, portas);
  - pontos de restauro, diff do branch inteiro e comentários por linha que voltam ao agente;
  - PR, merge e limpeza que nunca apaga trabalho por guardar ([08](08-codigo-e-projetos.md) §5).

---

## 9. Artefactos: tipos diferentes, um só esquema

Um **artefacto** é um resultado de trabalho que fica: tem identidade, tipo, versões, origem e um visualizador. Não é uma mensagem de chat nem um ficheiro anexado ([09](09-artefactos.md) §5).

- **Hoje:** três tipos de canvas (documento, aplicação, folha) com 50 versões e vista de alterações, mais Mermaid, Marp, imagens e vídeo. Não há um armazém único nem ligação aos Projetos e aos Agentes; só se exporta Excel; o modelo reescreve o canvas inteiro a cada alteração ([09](09-artefactos.md) §2).
- **Mercado:** o canvas genérico acabou. Claude e ChatGPT passaram a tipos com editor próprio, numa biblioteca fora do chat. Nenhum é local, nenhum usa formatos abertos como fonte, nenhum publica o esquema e nenhum tem visualizador 3D próprio ([09](09-artefactos.md) §3).
- **Proposta:** quinze tipos numa lista fechada, em três vagas. Essenciais: Documento, Folha, Apresentação, Aplicação, Imagem, Diagrama, Código. A seguir: Quadro branco, Dados e gráficos, 3D e CAD, Página, Áudio. Mais tarde: Vídeo, Notebook, Formulário. O resto são variantes (`subtype`).
- **Um só envelope** (`artefacto.json`) para todos: id estável, tipo, fonte num formato aberto, versões com hash, origem (quem, que modelo, que chat, projeto ou tarefa, de que deriva), dono, visibilidade (Privado · Projeto · Organização) e classificação. O mesmo envelope descreve competências, agentes, fluxos, cadernos e decisões ([09](09-artefactos.md) §6).
- **Formatos abertos como verdade:** Markdown, CSV, Marp, Mermaid, OpenSCAD. DOCX, PPTX, XLSX, PDF, STL e 3MF são só entrada e saída.
- **Onde vivem:** uma galeria **Artefactos** na Biblioteca (substitui "Resources" e "Apps") e a aba Ficheiros de cada projeto. No painel: edição dirigida a uma seleção, diff com "Aceitar" e "Desfazer" ([09](09-artefactos.md) §9).
- **Aplicações mais seguras e mais capazes:** rede fechada por defeito, e uma ponte no formato MCP Apps com permissões para armazenamento, modelo e Ligações ([09](09-artefactos.md) §11).
- **3D e CAD:** OpenSCAD em WebAssembly, controlos dos parâmetros, verificação da malha e "Abrir no fatiador". É o tipo que mais distingue o Cortex ([09](09-artefactos.md) §8).
- **Quatro modos, o mesmo esquema:** 1 local, 2 pasta partilhada ou git, 3 balde S3 (Garage), 4 servidor. Só o modo 1 se constrói já.

---

## 10. Hub de dados e conhecimento partilhado

A ideia: o trabalho de uma pessoa serve as outras. As fontes já confirmadas, as cópias do que foi lido, os dados recolhidos e a forma de os voltar a recolher ficam num **Hub** que a IA ajuda a organizar ([10](10-hub-de-dados-e-conhecimento-partilhado.md) §1).

- **Não há um sistema de código aberto que sirva de Hub.** O DataHub é um inventário de tabelas para equipas de dados. Zotero, CKAN e Wikibase cobrem uma parte cada um e entram como Ligações ([10](10-hub-de-dados-e-conhecimento-partilhado.md) §2).
- **Proposta:** um Hub do próprio Cortex, guardado no armazém de artefactos, com quatro tipos novos no mesmo envelope: Fonte (`source`), Receita de dados (`recipe`), Tópico (`topic`) e Entidade (`entity`).
- **Três etapas, o mesmo formato:** Hub pessoal (R9, tudo local), Hub de equipa (R10, pasta partilhada cifrada com diário de eventos por dispositivo) e Servidor do Hub (R11, PostgreSQL + pgvector, permissões, REST + MCP). O servidor é o "servidor Cortex" do relatório 09, e só se constrói depois de um ensaio com uma equipa-piloto. Entidades e relações ficam para R12 ([10](10-hub-de-dados-e-conhecimento-partilhado.md) §3).
- **Confiança das fontes em quatro níveis:** Oficial · Validada · Usada · Contestada. A validação tem sempre nome e data, caduca, e uma mudança de conteúdo pede revalidação ([10](10-hub-de-dados-e-conhecimento-partilhado.md) §4.5).
- **Receitas de dados:** ficheiros declarativos com teste e agenda (por exemplo, os preços dos combustíveis da DGEG). Nunca trazem credenciais.
- **Descoberta:** "3 colegas já trabalharam nisto: 12 fontes validadas, 2 conjuntos de dados, 1 receita. [Usar neste chat]". Mostra quem publicou, nunca quem pesquisou.
- **Privado por defeito.** Publicar é opt-in por projeto. A IA propõe e as pessoas confirmam. O modelo não pode validar nem publicar.
- **Na interface não há um quinto pilar:** Biblioteca → Fontes e Partilhado, Ligações → Hub.
- **Riscos:** "agregar nos bastidores" choca com o RGPD; uma fonte errada e "validada" contamina o trabalho de todos; o valor depende de haver equipas a usar o Cortex ([10](10-hub-de-dados-e-conhecimento-partilhado.md) §5).

---

## 11. Roteiro proposto

O roteiro único tem treze fases, R0 a R12. R0 a R8 tratam da app; R9 a R12 são o Hub. É o mesmo da [visão canónica](VISAO-CANONICA.md) §6. Cada relatório de área mantém as suas fases detalhadas e abre o seu plano com uma tabela "Correspondência com o roteiro único".

| Fase | Nome | Conteúdo | Duração |
|---|---|---|---|
| R0 | Correções rápidas | Opacidade, traduções, Ctrl+L, `tts-1`, tokens escondidos, aviso de permissões | 1 semana |
| R1 | Base | Medir e corrigir o desempenho do turno e do streaming; permissões por sessão | 2 semanas |
| R2 | Simples e avançado | Navegação dos 4 pilares, Ligações, Biblioteca, Definições Básico/Avançado, boas-vindas, perfis de modelo | 3–4 semanas |
| R3 | Código | Repositórios, tarefas com worktree, revisão, PR, merge, limpeza | 4–5 semanas |
| R4 | Projetos | Caderno do projeto, registo de decisões, pesquisa no projeto, página do projeto | 3–4 semanas |
| R5 | Modelos | `llama-server`, perfis automáticos por hardware, Decisor | 3–4 semanas |
| R6 | Agentes | Ligação Podman/Docker, máquina por agente (primeira versão), ecrã ao vivo | 3–4 semanas |
| R7 | Voz | Voz em camadas, fala e escuta em contínuo, interrupção por voz | 4–5 semanas |
| R8 | Emagrecer | Apagar cerca de 6 500 linhas, pôr cerca de 13 000 em funcionalidades opcionais, mais ligações de base | contínuo |
| R9 | Hub pessoal | Registo de fontes, cópias do conteúdo por hash, validar e contestar, receitas de dados, tópicos; tudo local | 3–4 semanas |
| R10 | Hub de equipa | Pasta partilhada cifrada, publicação explícita, aviso de descoberta | 4–5 semanas |
| R11 | Servidor do Hub | PostgreSQL + pgvector, permissões, REST + MCP; só depois de um ensaio com uma equipa-piloto | 6–8 semanas |
| R12 | Estrutura | Entidades e relações propostas pela IA e confirmadas por pessoas | 3–4 semanas |

R3 e R4 podem correr em paralelo com R5. R6 depende das permissões por sessão de R1. R7 depende do Decisor de R5. R9 depende do armazém de artefactos (R2), de R4 e de R5; R10 depende de R9; R11 depende de R10 e do ensaio; R12 depende de R9.

**Artefactos no roteiro.** Os artefactos não têm fase própria. O envelope v1 e a lista fechada de tipos ficam decididos antes de R2. Os tipos essenciais e a galeria entram em R2 a R4. Os tipos "a seguir" entram depois: o Áudio com a voz (R7); o Quadro branco, os Dados e gráficos, o 3D e CAD e a Página como pacotes opcionais em R8, com a opção de antecipar o 3D e o Quadro branco ([09](09-artefactos.md) §14).

O calendário abaixo é uma leitura possível destas dependências, com a duração máxima de cada fase:

```mermaid
gantt
    dateFormat  YYYY-MM-DD
    title Roteiro único do Cortex (R0 a R12)
    section Já
    R0 Correções rápidas          :r0, 2026-12-17, 7d
    section Base
    R1 Base                       :r1, after r0, 14d
    R2 Simples e avançado         :r2, after r1, 28d
    section Pilares
    R3 Código                     :r3, after r2, 35d
    R4 Projetos                   :r4, after r3, 28d
    R5 Modelos                    :r5, after r2, 28d
    R6 Agentes                    :r6, after r4, 28d
    R7 Voz                        :r7, after r5, 35d
    section Contínuo
    R8 Emagrecer                  :r8, after r2, 126d
    section Hub
    R9 Hub pessoal                :r9, after r6 r7, 28d
    R10 Hub de equipa             :r10, after r9, 35d
    R11 Servidor do Hub (só após ensaio) :r11, after r10, 56d
    R12 Estrutura                 :r12, after r10, 28d
```

### R0 e outras correções rápidas (até um dia cada)

Os itens 1 a 5 e 7 são o R0. Os outros são do mesmo tamanho e entram na fase indicada entre parênteses, ou já em R0 se houver tempo.

1. Subir a opacidade dos menus e modais para 96% ou mais (`webview/styles/app/ui/frosted-panels-see.css`).
2. Passar "Auto", "Accept edits", "reasoning", "New chat in…" e os estados das tarefas pelo tradutor (`scripts/ui-strings.mjs`), e unificar o tratamento por "tu".
3. Esconder o contador de tokens e o painel Depuração fora do modo avançado.
4. Mudar o atalho global de pergunta rápida de Ctrl+L para Ctrl+Alt+Espaço, desligado até o utilizador o ativar.
5. Trocar a voz por defeito `tts-1` (desativada a 6/1/2027).
6. Ligar `share_chats` por defeito nos projetos novos e mostrá-lo na página do projeto (R4).
7. Avisar e pedir confirmação quando uma pasta do modo Código ganha acesso permanente. Descodificar caminhos com `%20`.
8. Mostrar "Pensar" só quando o modelo o suporta (R2).
9. Contraste do texto secundário no tema claro: usar `#6b675f` (R2).
10. Retirar vestígios do Lumo (`proton_mail` por defeito no email, "Ask me confidentially…", `proton-lumo://`) (R8).

---

## 12. Decisões que ficam contigo

1. **Prioridade entre pilares.** A minha proposta é Código e Projetos primeiro, porque já têm base e são onde trabalhas, e Agentes com máquina a seguir. É a ordem do roteiro: R3 e R4 antes de R6.
2. **Cortes:** aceitar apagar o WebGL, os mercados, a arena, o emoji Fluent, a importação de plugins e as Functions (cerca de 6 500 linhas)? E pôr a auto-melhoria, os modelos embutidos e as plataformas de chat atrás de funcionalidades opcionais?
3. **Motor local:** incluir o `llama-server` na app, o que aumenta o tamanho do pacote, ou exigir Ollama?
4. **Dados de teste e privacidade dos relatórios:** a UX deixou na app o agente "Assistente de Loja", o projeto "Viagem a Lisboa" e 3 conversas. As capturas que mostravam um projeto pessoal do utilizador e um caminho local foram limpas a 2026-12-16 (decisão A6 aceite).
5. **Esquema de artefactos:** aceitar a lista fechada de 15 tipos (mais os internos e os quatro do Hub) e o envelope v1, com chaves em inglês? Tem de ficar decidido antes de R2, porque depois custa a mudar ([09](09-artefactos.md) §15).
6. **3D e Quadro branco:** ficam em R8 como pacotes opcionais, ou sobem para logo a seguir a R4? O 3D é o tipo que mais distingue o Cortex, se a impressão 3D for um público-alvo.
7. **Nome "Artefactos":** é claro para quem não é técnico? As alternativas são "Criações" e "Trabalhos"; convém testar com três pessoas antes de R2. O mesmo vale para "Receita de dados".
8. **Editor e exportação de documentos:** Tiptap com Markdown como fonte, ou Markdown com barra de ferramentas? DOCX escrito em Rust para o caso simples, com Pandoc como opção?
9. **Publicar no Hub:** opt-in por projeto, como proposto, ou opt-out? A proposta mantém "privado por defeito" ([10](10-hub-de-dados-e-conhecimento-partilhado.md) §4.9).
10. **Servidor do Hub (R11):** entra já no roteiro, ou fica dependente do ensaio com 3 a 5 pessoas durante quatro semanas? E a licença do servidor: GPL-3.0 como a app, ou AGPL-3.0?
11. **Quem valida para a organização:** duas pessoas, ou um curador? E a estruturação pode usar modelos na cloud, ou só locais?

## 13. Limitações desta análise

- **Medições:** as velocidades dos modelos neste PC são estimativas pela largura de banda, não medições. A maioria dos benchmarks é do próprio fabricante.
- **Pesquisa web:** a quota acabou a meio da pesquisa de modelos. A partir daí, os dados foram confirmados diretamente no Hugging Face e nas páginas oficiais.
- **Testes de UX:** correram num ecrã virtual (Xvfb), sem microfone, por isso a voz só foi vista e não testada. A translucidez pode parecer pior aqui do que num compositor com desfoque real.
- **Notícias do mercado de 2026 por confirmar:** o Cursor passou a "Grok Build", o Conductor foi para a Meta e o Roo Code fechou.
- **Artefactos ([09](09-artefactos.md) §16):** a quota de pesquisa acabou a meio, por isso a Microsoft e alguns pontos da Google e da OpenAI têm menos verificação. A licença do OpenSCAD em WASM ("GPL-2.0" ou "ou posterior") tem de ser lida no código antes de o incluir. O tamanho que cada desenhador acrescenta à app não foi medido. O único teste OpenSCAD contra CadQuery é de autores com interesse comercial.
- **Hub ([10](10-hub-de-dados-e-conhecimento-partilhado.md) §8.1):** as durações e os custos são estimativas sem medição. A API de preços da DGEG responde mas não está documentada. Guardar e partilhar cópias de páginas de terceiros numa organização precisa de parecer jurídico (RGPD e direitos de autor). A qualidade do Decisor a classificar tópicos em português e o comportamento do Syncthing com muitos ficheiros pequenos precisam de teste.
- **Diagramas:** os 36 blocos Mermaid dos relatórios passaram no parser do Mermaid 12.4.1, mas não foram desenhados. O GitHub pode usar outra versão e mostrar diferenças de aspeto.
