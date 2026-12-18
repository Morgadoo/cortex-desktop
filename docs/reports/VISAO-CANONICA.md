# Visão canónica — decisões que todos os relatórios seguem

Este ficheiro fixa os termos e as decisões comuns. Quando um relatório diz outra coisa, vale o que está aqui.

## 1. Estrutura do produto

- **Quatro pilares:** **Chat · Projetos · Código · Agentes**. É esta a ordem e são estes os nomes.
- **Modo simples (por defeito):** a barra lateral mostra Chat, Projetos e Agentes. **Código** aparece quando a pessoa diz "sou programador" nas boas-vindas, quando abre um repositório, ou quando liga "Mostrar opções avançadas". O pilar existe sempre; só a entrada fica escondida.
- **Ligações:** o único sítio para conectores (MCP, OpenAPI, email, calendário, Git, Podman/Docker, plataformas de chat). Na interface diz-se "Ligações"; "conector" fica para texto técnico.
- **Biblioteca:** o único sítio para conhecimento fora de um projeto (memórias, páginas, bibliotecas de ficheiros, instruções, competências, fluxos).
- **Definições:** **Básico** (4 secções: Perfil, Aparência, Modelo, Privacidade e permissões; cerca de 15 definições) e **Avançado**. Um interruptor global "Mostrar opções avançadas", desligado na primeira instalação.
- **Boas-vindas:** assistente de 4 passos no primeiro arranque.

## 2. Termos

| Termo canónico | Significa | Não usar |
|---|---|---|
| Chat | Uma conversa | Conversa/Work/Trabalho como nome do pilar |
| Projeto | Grupo de chats com caderno, decisões e ficheiros partilhados | Espaço, workspace |
| Caderno do projeto | Resumo vivo do projeto, consolidado em segundo plano | Notebook do projeto, digest |
| Registo de decisões | Decisões proposta → aceite → substituída, com origem | Decisions log |
| Repositório | Um projeto de código | Projeto de código, workspace |
| Tarefa (de código) | Chat + worktree + branch + PR + estado; campo `code_task_id` | Sessão, task_id |
| Agente | Assistente autónomo com instruções, ligações, agenda e máquina | (os outros 4 sentidos passam a "subagente", "agente externo (ACP)", "modo agente" eliminado, "persona") |
| Cortex (agente de código) | O agente de código nativo, que corre uma tarefa de código quando a pessoa não escolhe um agente externo (decisão F6, 18/12/2026) | Cortex Code (é um produto da Snowflake) |
| Máquina (do agente) | Contentor ou VM dedicada com ecrã, browser e apps | Ambiente, sandbox, environment |
| Decisor | Modelo de decisão (tipo Jev) que encaminha, aprova e escala | Router, classificador (em texto para o utilizador) |
| Perfil de modelo | Rápido · Equilibrado · Inteligente, cada um na cloud ou **Privado (no computador)** | "Mais inteligente", tiers |
| Tratamento | "tu" em toda a interface | você |

## 3. Modelos

- **Perfis na interface:** Rápido · Equilibrado · Inteligente. "Privado (no computador)" é um interruptor que troca os três para modelos locais. "Ver todos os modelos" fica no modo avançado.
- **Locais para este PC:** Rápido = Qwen3.5-4B; Equilibrado (com visão) = Qwen3.5-9B; Inteligente = Gemma 4 26B-A4B; embeddings = harrier-oss-v1-0.6b; Decisor = Laya-multilingual.
- **Cloud (gateway):** Rápido = Haiku 5.5; Equilibrado = Sonnet 5.5; Inteligente = Opus 5.5; Fable 5.2 só em "Ver todos".
- **Motor local:** `llama-server` (Vulkan) incluído na app; Ollama e LM Studio como fornecedores externos; candle só para Whisper.
- **Computadores fracos (8 GB, sem placa gráfica):** Rápido = Qwen3.5-2B; Equilibrado = Qwen3.5-4B; Inteligente = cloud ou "Não disponível neste computador". Com 4 GB: Rápido = Qwen3.5-0.8B.
- **Dispositivo:** "Automático" por defeito, por esta ordem: placa gráfica dedicada, placa integrada (só se o teste inicial mostrar ganho), processador, que funciona sempre. A escolha manual fica no modo avançado. Um teste curto no primeiro arranque diz o que o computador consegue correr.
- **Um dono da placa gráfica de cada vez:** no modo de voz, a placa fica com a transcrição e o modelo de conversa rápida, e o perfil Rápido passa para o processador.
- **NPU:** experimental, depois de R7, só para tarefas de fundo (transcrição de voz, embeddings). Nunca para o chat. A NPU deste PC tem 13 TOPS (geração 37xx).
- **Decisor:** Laya local primeiro, Kev-4B para dúvidas, Haiku 5.5 na cloud. É o mesmo Decisor no chat, na voz, nas aprovações e nos agentes.

## 4. Voz

- Cinco camadas: Fala · Conversa rápida · Decisão · Raciocínio · Ação. É proposta do Cortex; o Skydive é um modelo único.
- Local: Nemotron 3.5 ASR Streaming 0.6B (fala para texto), Kokoro pt-PT (texto para fala), Qwen3.5-2B (conversa rápida), Decisor = o da secção 3.
- Objetivo: menos de 800 ms até à primeira palavra. Interrupção por voz.

## 5. Agentes e máquinas

- Uma máquina por agente, em Podman (Docker compatível), com Xvnc, openbox e Chromium. Ecrã ao vivo e "Assumir controlo".
- Regras tiradas do Skydive: o rato do utilizador tem prioridade, Esc duas vezes para parar, pausa de 3 a 5 s antes de ações irreversíveis, marcar onde vai clicar.
- A tarefa de código pode correr o `bash` na mesma tecnologia de contentor (uma só tecnologia de isolamento para Código e Agentes).

## 6. Roteiro único

| Fase | Nome | Conteúdo | Duração |
|---|---|---|---|
| R0 | Correções rápidas | Opacidade, traduções, Ctrl+L, `tts-1`, tokens escondidos, aviso de permissões | 1 semana |
| R1 | Base | Medir e corrigir o desempenho do turno e do streaming; permissões por sessão | 2 semanas |
| R2 | Simples e avançado | Navegação dos 4 pilares, Ligações, Biblioteca, Definições Básico/Avançado, boas-vindas, perfis de modelo | 3–4 semanas |
| R3 | Código | Repositórios, tarefas com worktree, revisão, PR, merge, limpeza | 4–5 semanas |
| R4 | Projetos | Caderno do projeto, registo de decisões, pesquisa no projeto, página do projeto | 3–4 semanas |
| R5 | Modelos | `llama-server`, deteção do dispositivo e teste inicial, perfis automáticos por hardware, Decisor | 3–4 semanas |
| R6 | Agentes | Ligação Podman/Docker, máquina por agente (primeira versão), ecrã ao vivo | 3–4 semanas |
| R7 | Voz | Voz em camadas, fala e escuta em contínuo, interrupção por voz | 4–5 semanas |
| R8 | Emagrecer | Apagar cerca de 6 500 linhas, pôr cerca de 13 000 em funcionalidades opcionais, mais ligações de base | contínuo |
| R9 | Hub pessoal | Registo de fontes, cópias do conteúdo por hash, validar e contestar, receitas de dados, tópicos; tudo local | 3–4 semanas |
| R10 | Hub de equipa | Pasta partilhada cifrada, publicação explícita, aviso de descoberta | 4–5 semanas |
| R11 | Servidor do Hub | PostgreSQL + pgvector, permissões, REST + MCP; só depois de um ensaio com uma equipa-piloto | 6–8 semanas |
| R12 | Estrutura | Entidades e relações propostas pela IA e confirmadas por pessoas | 3–4 semanas |

R3 e R4 podem correr em paralelo com R5. R6 depende das permissões por sessão de R1. R7 depende do Decisor de R5.

**Artefactos no roteiro:** o envelope v1 e a lista fechada de tipos ficam decididos antes de R2. Os tipos essenciais (Documento, Folha, Apresentação, Aplicação, Imagem, Diagrama, Código) e a galeria entram em R2 a R4; os tipos "a seguir" (Quadro branco, Dados e gráficos, 3D e CAD, Página, Áudio) entram depois, conforme o relatório 09. O Hub (R9 a R12) assenta no armazém de artefactos.

## 7. Artefactos e esquema normalizado

- **Artefacto:** qualquer produto de trabalho duradouro, com identidade, tipo, versões, origem e um visualizador. Distingue-se de uma mensagem de chat e de um ficheiro anexado como entrada.
- **Tipos diferentes, um só esquema.** Todos os artefactos partilham o mesmo envelope (manifesto): identificador estável, tipo de um vocabulário controlado, formato de origem aberto, versões com hash, origem (quem, que modelo, que chat, projeto ou tarefa, de que artefactos deriva), dono e visibilidade (privado, projeto, organização), etiquetas e classificação.
- **Formatos abertos como verdade.** O formato de origem é aberto, de texto e comparável (diff). DOCX, PPTX e XLSX são formatos de importação e exportação.
- **Pronto para organizações.** A mesma estrutura serve uma pessoa no seu computador, uma pasta partilhada ou um servidor central: os dados já estão organizados, podem ser centralizados, partilhados e transformados de um tipo noutro com a origem registada.
- **O mesmo envelope descreve o resto:** competências, agentes, fluxos, cadernos de projeto e decisões.
- **Fixado a 16/12/2026:** o manifesto chama-se `artifact.json` e segue o esquema [`docs/schemas/artifact-envelope-v1.schema.json`](../schemas/artifact-envelope-v1.schema.json): ids UUIDv7 e uma lista fechada de 31 tipos (15 do utilizador, 12 internos, 4 do Hub). Uma variante é um `subtype`, nunca um tipo novo.
- **Lista de tarefas (`task-list`), 18/12/2026:** o 12.º tipo interno, para as tarefas de um projeto e as da própria pessoa (R4.9). Entrou na v1 por decisão registada aqui, porque a v1 ainda não foi publicada; depois da primeira versão pública, um tipo novo exige uma versão nova do esquema. Descrição e campos no [relatório 09](09-artefactos.md), secção 6.7.
- Detalhes no [relatório 09](09-artefactos.md).

## 8. Hub de dados e conhecimento partilhado

- **Ideia:** o trabalho de uma pessoa contribui para o trabalho das outras. Fontes já encontradas e validadas, conjuntos de dados, formas de obter dados e artefactos ficam num **Hub** que a IA ajuda a estruturar e a organizar.
- **Termos:** Hub (o sistema), Fonte validada, Receita de dados (forma reutilizável de obter dados), Tópico, Entidade.
- **Privado por defeito.** Publicar no Hub é uma decisão explícita ou uma política do projeto.
- **A IA propõe, as pessoas confirmam** (proposto → confirmado), como no registo de decisões.
- **Evolução por etapas:** pessoal → equipa → organização, sempre com o mesmo esquema de artefactos (secção 7) e com normas abertas.
- A opção técnica recomendada e as alternativas estão no [relatório 10](10-hub-de-dados-e-conhecimento-partilhado.md).
