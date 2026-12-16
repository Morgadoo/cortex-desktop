# 03 — Testes de UX e casos de uso

**Data:** 15 de dezembro de 2026 · **Versão testada:** Cortex 0.6.0-beta.3 (build de debug) · **Modelo:** `claude-sonnet-5-5` por gateway compatível com OpenAI

> Este relatório segue a [visão canónica](VISAO-CANONICA.md). Resumo geral: [relatório principal](00-relatorio-principal.md).

## 1. Resumo

O Cortex já faz bem o essencial. As respostas chegam rápido e em bom português. O modo Código corrigiu um bug real em cerca de 10 s e mostrou o diff. O agente gerado a partir de uma frase saiu com instruções muito boas. O problema não está no que a aplicação faz, mas em quanto mostra ao mesmo tempo. Um utilizador comum depara-se logo com:

- **Demasiadas escolhas no sítio errado.** O botão `+` do compositor tem 15 entradas, 10 delas com submenus. O separador "Contexto" da barra lateral abre 8 subpáginas, algumas sobrepostas (Conhecimento ou Bibliotecas? Competências ou Fluxos de trabalho? "Agentes" aparece aqui e também como separador principal). As Definições têm 6 secções, mas cerca de 60 definições com nome e ~170 controlos contados no ecrã (os relatórios 02 e 04 contam 200 a 230 no código; ver 3.11). No mesmo ecrã estão o "Nome" do utilizador e "Agentes ACP", "Hooks", "Functions", "OpenAPI", temperatura e top‑p, bots de Slack/Discord/Telegram e "Vim keys".
- **Jargão técnico à vista**: "tokens" no cabeçalho de cada conversa, "worktree", "Accept edits", "servidor MCP", "Depuração" na barra do modo Código, "Modelo de reserva", "Segredos do cofre", "Reporta a", "webhook", "IMAP/SMTP/STARTTLS".
- **Tradução incompleta e inconsistente.** Há dezenas de textos em inglês ("New chat in …", "Accept edits", "AGENT PROGRAMS", "Weekly", "Scheduled/Paused/Done", "Details", "and 2 more", "Composer's model", "MODIFIED", "Ask me confidentially…"). Os fluxos de trabalho incluídos misturam as duas línguas ("Leu the notes", "next passo"). A forma de tratamento oscila entre "tu" e "você" (a visão canónica fixa "tu").
- **Problemas visuais graves de legibilidade.** Menus, modais, paleta Ctrl+K e o cabeçalho fixo são translúcidos (78–80 % de opacidade). Sem desfoque, o texto de trás aparece por baixo do da frente, e um diff chega a aparecer duplicado.
- **Becos sem saída.** O agente "lê os meus emails" é criado sem ligação ao conector Email e sem agendamento, embora o pedido dissesse "todas as manhãs". Quando o utilizador lhe pede os emails, o próprio modelo responde "liga uma ferramenta de email, se tiveres essa opção", e a aplicação não oferece um botão para o fazer.
- **Um atalho global perigoso.** A "pergunta rápida" usa **Ctrl+L**, o atalho universal de "ir para endereço" nos navegadores e nos diálogos de ficheiros GTK. Durante o teste, Ctrl+L dentro do diálogo "Selecionar pasta" abriu a janela de pesquisa do Cortex por cima.

A recomendação principal é introduzir um **modo Simples por omissão**. Este modo mostra 3 controlos no compositor, 3 pilares na barra lateral (Chat, Projetos e Agentes; Código aparece para quem programa) e 4 secções nas definições. O resto fica atrás do interruptor "Mostrar opções avançadas" (ver secção 6).

## 2. Método

- A aplicação correu num display virtual X `:99` (1440×900) dentro da toolbox `cortex-dev` e foi controlada com `xdotool`. Capturas com `import`, anotações com ImageMagick (retângulos vermelhos).
- O percurso foi feito como um utilizador novo: primeiro sem ler documentação, depois com tarefas concretas.
- Foram enviados 7 pedidos reais ao modelo (resumo escolar, correção de bug, rascunho de agente, 2 conversas num projeto, perguntas sobre um anexo, pedido ao agente de email).
- As definições foram contadas na interface e confirmadas no código (`webview/pages/app/settings/*.ts`, índice `SETTINGS_INDEX` em `index.ts`).
- **Limitações:** sem gestor de janelas nem compositor. As janelas não têm decoração, e o `backdrop-filter` (desfoque) pode não ser desenhado neste ambiente, o que agrava a translucidez. Mesmo assim, os painéis estão de facto definidos a 72–80 % de opacidade em `webview/styles/app/ui/frosted-panels-see.css`, e qualquer máquina sem aceleração ou com "reduzir transparência" verá o mesmo. Não existe microfone, por isso a voz só foi vista na interface.

## 3. Percurso por área

### 3.1 Ecrã inicial e barra lateral

![Ecrã inicial](images/ux-01-home-novo-chat.png)

- **Bom:** saudação limpa, sugestões úteis, um compositor central.
- A barra lateral tem 3 separadores de topo (Trabalho / Código / Agentes) e, dentro de Trabalho, mais 4 entradas: Novo Chat, Aplicações, Contexto, Agendado. O selo "Pré-visualizar" ao lado de "Aplicações" parece um botão ("pré-visualizar" é um verbo). Deve dizer "Beta".
- O título "Boa noite. Pronto quando quiser" não tem ponto final e não usa o nome do utilizador, porque o perfil está vazio. O rodapé mostra "Você / OpenAI": o fornecedor aparece no lugar do nome.
- O banner "O modo de trabalho funciona melhor com as suas aplicações ligadas" ocupa a melhor posição, logo acima do compositor, em todas as conversas novas. O ícone muda (M, S) sem explicação.
- Os títulos automáticos ficam em inglês quando a mensagem é curta ("Greeting and offer of help", "Repo and project analysis review").
- O menu de contexto do botão direito é o do WebKit ("Back / Forward / Stop / Inspeccionar Elemento"). Deve ser desativado em builds de lançamento.

### 3.2 Compositor: anexos, modos, raciocínio e modelo

![Menu + com 15 entradas](images/ux-02-menu-anexos.png)

O botão `+` abre **15 entradas**: Carregar ficheiros, Ficheiros recentes ›, Melhorar prompt, Pastas ›, Competências ›, Conhecimento ›, Conectores ›, Projetos ›, Bibliotecas ›, Fluxos de trabalho ›, Outros chats ›, Canvas, Criar uma imagem, Ferramentas ›, Repor entrada. Os submenus abrem só com o rato a passar por cima, e o tooltip "Adicionar" tapa a entrada "Canvas". A tecla Escape não fechou o menu quando o submenu "Outros chats" tinha o foco no campo de pesquisa. O submenu "Ferramentas" tem 12 interruptores, um por grupo de `TOOL_GROUPS` em `chat/send.ts` (Pesquisa na Web, Geração de vídeo, Animações, Subagentes, "Enviar mensagem aos a…" cortado, Agendar tarefas…), todos ligados.

![Modo Auto](images/ux-04-menu-modo-auto.png)

O botão **"Auto"** abre os modos de permissão: Auto, "Accept edits" (por traduzir), Plano, Perguntar. No modo Trabalho, para quem só conversa, estes modos não têm significado. O menu é translúcido e o título "Boa noite…" atravessa as opções.

![Rápido / Pensar](images/ux-05-menu-rapido-pensar.png)

O seletor **Rápido / Pensar** oferece "Pensar" com a descrição "Este modelo não raciocina; as respostas mantêm-se iguais". É uma opção que não faz nada e deve ficar oculta quando o modelo não a suporta.

![Seletor de modelo](images/ux-06-menu-modelo.png)

O **seletor de modelo** lista dezenas de modelos do gateway ("Daybreak Blue", "GPT‑4.1" duas vezes, "GPT‑4o (2024‑08‑06)"…), com o selo "reasoning" em inglês. O modelo ativo não aparece no topo: só se encontra pesquisando "claude". Aparece também agrupado em "OPENAI", porque o fornecedor é o gateway. O grupo "AGENT PROGRAMS" está por traduzir.

Também no compositor:

- Há dois ícones quase iguais lado a lado: ondas (conversa por voz) e microfone (ditado). Sem rótulo, a diferença só aparece no tooltip.
- O texto de ajuda durante a resposta, "Orientar a tarefa: Enter envia agora, Alt+Enter coloca-a em fila para depois", é jargão de agentes.

### 3.3 Conversa

![Resposta com cabeçalho sobreposto](images/ux-08-chat-resposta-estudante.png)

- **Bom:** a resposta é bem formatada, as perguntas de seguimento são relevantes e o título é gerado em português.
- **Problema de layout:** o cabeçalho fixo (título + "14k tokens") e a "prompt fixa" (a pergunta repetida no topo) são translúcidos. O texto da resposta passa por baixo e fica ilegível ("Fotossíntese – resumo em 5 pontos" sobreposto ao título). O mesmo acontece em `ux-12`, `ux-29` e `ux-47`.
- **"14k tokens"** no cabeçalho de cada conversa não diz nada a um utilizador comum. Uma pergunta de uma linha gasta 14 mil tokens, e a do projeto chegou a **138k tokens**. Isto mostra um *prompt* de sistema e um conjunto de ferramentas muito pesados.
- A barra de ações por baixo da resposta tem 9 ícones sem rótulo (gosto, não gosto, repetir, copiar, guardar, editar, traduzir?, ⚡, ler em voz alta).

### 3.4 Paleta Ctrl+K

![Paleta](images/ux-09-paleta-ctrl-k.png)

É útil e completa (ações, mudar de modo com Ctrl+Shift+1/2/3, ir para cada página). Mas o fundo translúcido deixa o texto da conversa misturar-se com as opções. Deveria também listar as conversas recentes antes das ações.

### 3.5 Modo Código

![Pasta com nome codificado](images/ux-10-codigo-inicio.png)

- A pasta herdada de uma sessão anterior, uma pasta com espaços e acentos no nome, aparece como **"Exemplos%20Pre%C3%A7os"** (nome de exemplo): o URL não foi descodificado. O caminho fica gravado assim nas permissões (ver `ux-33`) e provavelmente não corresponde a nenhuma pasta real.
- "Num novo worktree, no seu próprio ramo" é jargão de git na página inicial.
- O seletor de pasta aceitou uma subpasta `.git` como pasta de trabalho (erro meu ao navegar, mas sem qualquer aviso do Cortex).
- **Escolher uma pasta dá ao assistente acesso de leitura e escrita permanente, sem avisar.** Cada pasta escolhida foi adicionada a Definições › Permissões › Ficheiros, incluindo a `.git` (ver `ux-33`).

![Bug corrigido](images/ux-12-codigo-bug-corrigido.png)

- **Bom:** encontrou o `+ 1` a mais, editou o ficheiro, correu `python3 calc.py`, avisou do caso da lista vazia e disse "Não fiz commit". O título da sessão foi traduzido ("Correção do bug na função média").
- Rótulos meio em inglês: "3 ficheiro lookups", "Input and result".
- No cabeçalho, o nome da pasta parte-se em duas linhas ("demo-/repo") e o título fica cortado ("Correção do bug na funç"). O motivo é haver ali 4 botões (Ficheiros, Terminal, Alterações, Depuração) mais tokens, tarefas, fixar e partilhar.

![Painel Alterações](images/ux-13-codigo-painel-alteracoes.png)

O painel **Alterações** é um modal translúcido: o diff aparece duas vezes, sobreposto ao diff da conversa. "MODIFIED" e "…pull request" estão em inglês. O campo "Mensagem de con…" está cortado, e "Confirmar tudo" traduz *commit* de forma ambígua (soa a "aceitar tudo"). Seria mais claro "Guardar versão (commit)".

![Depuração](images/ux-14-codigo-depuracao-na-barra.png)

O painel **Depuração** (ID de sessão, tokens in/out, mensagens `user/assistant toolcall`, "Copiar histórico como JSON") está na barra principal. É útil para quem desenvolve o Cortex, mas não para quem o usa. Deve ir para o menu "⋯" ou para o modo avançado.

### 3.6 Agentes

![Página Agentes](images/ux-15-agentes-inicio.png)

- O título usa "tu" ("Os teus agentes") e o texto de baixo usa "você" ("Crie um…").
- O interruptor "Encaminhar novas conversas para agentes — … Uma pergunta rápida ao modelo rápido decide" aparece antes de existir qualquer agente.
- Aparece a secção "Organização" vazia.
- Todos os modelos prontos estão em inglês ("News Briefer", "File Assistant", "Writer", "Calendar Assistant", "Data Analyst"), com descrições em inglês e mistura "CSV ficheiros".

![Rascunho do agente](images/ux-17-agente-rascunho.png)

- **Muito bom:** a partir de uma frase ("Tenho uma pequena loja online. Todas as manhãs lê os meus emails…") gerou nome, título e instruções detalhadas e prudentes ("Nunca envies uma resposta sem aprovação explícita").
- O botão inicial chama-se "Agente em rascunho". É uma tradução literal de "Draft agent" e lê-se como um substantivo; deveria ser "Criar rascunho". Depois aparecem dois botões quase iguais: "Rever e guardar" e "Rever".

![Formulário do agente](images/ux-19-agente-formulario-avancado.png)
![Fim do formulário](images/ux-20-agente-formulario-fim.png)

"Rever e guardar" abre um formulário com cerca de **20 campos**:

- Nome, Título, Avatar (o emoji aparece como um quadrado vazio), Descrição, "Reporta a", Instruções, Modelo, Modelo de reserva, Orçamento mensal (USD).
- 17 ferramentas em etiquetas de 3 estados (`TOOL_CHOICES` em `pages/agents.ts`), Pensar mais, Internet para o código, Lembrete em cada turno, Sugestões de início, Bibliotecas, Segredos do cofre, Membros do grupo e Como funcionam os membros.
- As sugestões de exemplo estão em inglês ("Summarise this week's notes").
- **Nenhuma ferramenta de email foi selecionada**, apesar de ser o objetivo do agente.

![Detalhe do agente](images/ux-22-agente-detalhe.png)

- O botão principal "Conversar com Assistente de Loja" sai do ecrã e cria uma barra de deslocamento horizontal.
- O cartão de modelo diz "Composer's model" (em inglês).
- O título fica entre parênteses retos: "[Gestor de Email]".
- O estado "Inativo" aparece num selo verde.
- O agendamento ficou por criar ("Agendado — Adicionar"), embora a frase pedisse "todas as manhãs".

![Agendar](images/ux-23-agendar-tarefa.png)

"Agendado › Adicionar" abre "Nova tarefa":

- O campo Instruções vem vazio, sem aproveitar as instruções do agente, e o título sugerido é "Notícias semanais de IA".
- "Repetir: Weekly" está em inglês.
- Há um campo "Avisar um webhook quando terminar".
- O ícone de "Executar como" aparece como um quadrado vazio.

### 3.7 Projetos

![Projeto novo](images/ux-25-projeto-pagina.png)

- Criar um projeto é rápido (só pede o nome), mas depois de guardar não acontece nada visível. É preciso clicar no projeto.
- A página do projeto é apenas um chat novo com o título **"New chat in Viagem a Lisboa"** (em inglês). Não há página do projeto com ficheiros, instruções e conversas.
- A lista "Conversas" continua a mostrar as conversas globais por baixo.

![Definições do projeto](images/ux-28-projeto-definicoes.png)

- As instruções, os ficheiros e a opção **"Usar outros chats como contexto"** (desligada por omissão) estão escondidas em "⋯ › Definições do projeto".
- O tooltip do "⋯" diz "More" e tapa a primeira opção do menu.
- O ícone aparece como um quadrado vazio.
- O projeto criou, sem avisar, uma biblioteca "Viagem a Lisboa ficheiros 0" em Contexto › Bibliotecas.

![Ferramentas verbosas](images/ux-29-projeto-chat-ferramentas-verbosas.png)

Um pedido simples ("sugere 3 restaurantes baratos") encheu o ecrã com 10 resultados de pesquisa, uma visita ao TripAdvisor, "and 2 more", "Details" e "1 search · 1 page", tudo em inglês. Gastou **138k tokens**. Para um utilizador comum, isto deveria estar recolhido numa linha: "Pesquisou 10 fontes ›".

![Contexto partilhado](images/ux-30-projeto-contexto-partilhado.png)

O contexto partilhado funciona em parte. O 2.º chat sabia o orçamento (das instruções) e que se falou de Alfama. Mas o resumo perdeu a decisão "Decidimos ficar em Alfama", e o assistente respondeu "ainda não escolheram o bairro". A única pista do que foi usado é a linha "Pesquisar conversas ›". Não há um indicador do tipo "a usar 1 conversa e as instruções deste projeto".

### 3.8 Contexto (Competências, Agentes, Conhecimento, Conectores, Bibliotecas, Fluxos, Recursos, Instruções)

![Contexto expandido](images/ux-36-contexto.png)

Clicar em "Contexto" expande **8 subentradas**, que empurram os Projetos e as Conversas para fora do ecrã. "Agentes" aparece aqui e como separador principal. "Conhecimento" (memória) e "Bibliotecas" (documentos) têm nomes que um utilizador não distingue.

![Conectores](images/ux-37-conectores.png)

- O botão principal da página é "Adicionar servidor MCP".
- Os nomes estão em inglês ("Filesystem", "Shell") e há erros de concordância: "1 ferramentas", "3 ativado", "O teu 4".
- O Email aparece como "Requer configuração", mas nenhum agente aponta para ele.

![Email](images/ux-38-conector-email-configurar.png)

A configuração de email abre com o fornecedor **"Proton Mail Bridge (este dispositivo)"** por omissão (herança do Lumo). Pede servidor IMAP, porta 1143, STARTTLS, servidor SMTP, porta 1025… Um pequeno empresário com Gmail ou Outlook não saberá preencher. Faltam fornecedores predefinidos (Gmail, Outlook, iCloud) que preencham estes campos automaticamente.

![Conhecimento](images/ux-40-conhecimento.png)

A página "Conhecimento" mistura memória pessoal com funções de programador: "Correr as minhas avaliações diariamente", "Casos de avaliação", "Os agentes aprendem competências". Duas descrições estão em inglês ("Once a week, a background review…", "Once a day, the suites in the evals folder…").

![Fluxos de trabalho](images/ux-41-fluxos-trabalho.png)

Os fluxos incluídos ("Research brief", "Meeting notes to actions", "Review my changes") estão em inglês com palavras portuguesas trocadas ("fonted brief", "next passo", "Leu the notes", "fontes"). "Competências" e "Fluxos de trabalho" resolvem problemas parecidos e um utilizador não sabe qual usar.

### 3.9 Agendado

![Agendado](images/ux-44-agendado.png)

- Separadores em inglês: "Scheduled 0 / Paused 0 / Done 0".
- Erros de concordância: "Todos os Segunda-feira às 05:30" em vez de "Todas as segundas-feiras às 05:30".
- As 4 sugestões são todas sobre "indústria de IA", pouco relevantes para a maioria das pessoas.

### 3.10 Voz e pergunta rápida

![Voz](images/ux-45-voz.png)

- A conversa por voz mostra a esfera e "A ouvir… pare quando tiver terminado" **sem existir microfone**, sem qualquer aviso.
- Ao fim de 5 s aparece um aviso vazio (caixa branca sem texto) no fundo do ecrã.
- O tooltip "Conversa por voz: fale sem usar as mãos" fica preso.

![Pergunta rápida](images/ux-27-janela-pesquisa-rapida.png)

A janela de pergunta rápida está em inglês ("Ask me confidentially…", texto herdado do Lumo) e tem um fundo preto retangular à volta da pílula quando não há compositor. Abre com **Ctrl+L**, um atalho global que entra em conflito com o Ctrl+L dos navegadores e dos diálogos de ficheiros: durante o teste, abriu-se por cima do diálogo "Selecionar pasta".

### 3.11 Definições

![Permissões](images/ux-33-definicoes-permissoes.png)

Contagem (interface + `SETTINGS_INDEX`):

| Secção | Definições com nome (pesquisáveis) | Exemplos |
|---|---|---|
| Perfil | 9 | Nome, Ficheiros carregados, Os teus dados, Ligações partilhadas, Encriptar, **Sincronizar entre dispositivos**, Importar sessões de código, Cópias de segurança, Registo de atividade |
| Fornecedores e modelos | 8 | 12+ fornecedores em acordeão, Modelo de reserva, Pesquisa na Web, **Pesquisa semântica (embeddings, reranker, Qdrant)**, **Agentes ACP**, Modelos integrados, **Extração de documentos (Tika/Docling)**, Imagens e voz |
| Áudio | 6 | Ditado, Leitura em voz alta, Conversa por voz, **Palavra de ativação**, Ditado em qualquer app, **Cor da esfera de voz** |
| Permissões | 11 | Ficheiros, Terminal (ligado por omissão), **Funções, Hooks, OpenAPI, MCP**, Uso do computador, Filtro de privacidade, Cofre, Calendários |
| Geral | 19 | Atalho rápido, Arranque, Notificações, Seguimentos, Autocompletar, Canal de atualizações, **Slack, Discord, Telegram, API local**, **Temperatura/top‑p/max tokens**, **Teclas Vim**, Relógio |
| Aparência | 6 | Idioma, Tema, Cor de destaque, Fundo, Legibilidade, **Material (vidro)**, Emoji |
| **Total** | **~60 definições, ~170 controlos de formulário e ~40 interruptores** | |

A contagem de controlos depende do método. Esta foi feita no ecrã. O relatório 02 conta por tipo de controlo no código e chega a mais de 200 (43 interruptores, cerca de 30 listas, cerca de 120 campos e 11 atalhos). O relatório 04 soma cartão a cartão e chega a cerca de 230. Os três concordam em 6 secções, cerca de 45 cartões e cerca de 60 definições com nome (58 entradas em `SETTINGS_INDEX`).

Problemas encontrados:

- **Não há separação básico/avançado.** "Nome" está na mesma lista que "Agentes ACP".
- A pesquisa nas definições encontra termos em inglês, porque as palavras-chave do índice estão em inglês.
- "Navegador do Open links in Cortex" mistura as duas línguas (ver Geral).
- "Permitir comandos de shell" vem **ligado** por omissão para todos.
- Na lista de pastas autorizadas, remover uma pasta é imediato, sem confirmação nem anular.

## 4. Casos de uso testados

### 4.1 Estudante pede um resumo e treina para o teste
- **Persona:** aluna do 10.º ano, primeira vez na aplicação.
- **Objetivo:** resumo da fotossíntese em 5 pontos; depois, perguntas sobre os apontamentos dela (`apontamentos.txt`).
- **Passos:** Novo Chat → escrever → Enter (`ux-08`). Novo Chat → `+` → Carregar ficheiros → pedir 3 perguntas.
- **Correu bem:** respostas corretas, adequadas à idade, bem formatadas, com perguntas de seguimento úteis ("faz-me perguntas de treino"). O anexo foi lido de imediato e o título gerado em português.
- **Correu mal:** o cabeçalho translúcido tapa o início da resposta ao fazer scroll; "14k tokens" no topo sem explicação; o chip do anexo diz "5 lines"; o menu `+` tem 15 opções para encontrar "Carregar ficheiros" (felizmente é a primeira). Nenhum sinal de que arrastar o ficheiro também funciona.

### 4.2 Programador quer corrigir um bug num repositório
- **Persona:** dev júnior com um script Python (`calc.py`, `media()` com `+ 1` a mais).
- **Passos:** separador Código → clicar no chip da pasta → diálogo GTK → escolher `demo-repo` → "A função media em calc.py dá o resultado errado. Corrige o bug e mostra o diff."
- **Correu bem:** diagnóstico correto em ~10 s, diff em linha, execução de verificação, aviso honesto sobre a lista vazia e sem commit automático.
- **Correu mal:** o nome da pasta anterior aparece codificado (`%20`); escolher a pasta adiciona-a às permissões permanentes sem aviso; a `.git` foi aceite como pasta; o modal Alterações é ilegível (translúcido); "Depuração" está na barra principal; o cabeçalho fica cortado. O diálogo de pasta não abre no último repositório usado.

### 4.3 Pequeno empresário quer um agente que vigie os emails
- **Persona:** dono de uma loja online, não técnico.
- **Passos:** Agentes → Novo agente → descrever numa frase → "Agente em rascunho" → "Rever e guardar" → "Criar agente" → "Conversar com Assistente de Loja" → "Vê os meus emails de hoje".
- **Correu bem:** o rascunho é excelente (instruções claras, regras de segurança, tom adequado).
- **Correu mal:** **o agente não funciona.**
  - Não tem acesso ao email e não ficou agendado, apesar de o pedido dizer "todas as manhãs".
  - O formulário de revisão tem ~20 campos técnicos e nenhum aviso de que falta ligar o email.
  - Na conversa, o modelo admite "Não consigo ver os teus emails… liga uma ferramenta de email, se tiveres essa opção", e a interface não oferece o botão "Ligar email".
  - Quando chega ao conector Email, o utilizador encontra campos IMAP/SMTP do Proton Mail Bridge.
  - Resultado: beco sem saída para esta persona.

![Agente sem acesso ao email](images/ux-47-agente-sem-email.png)

### 4.4 Projeto com vários chats que partilham conhecimento
- **Persona:** casal a planear uma viagem.
- **Passos:** `+` em Projetos → "Viagem a Lisboa" → abrir o projeto → ⋯ → Definições do projeto → escrever instruções e ligar "Usar outros chats como contexto" → chat 1 ("Decidimos ficar em Alfama. Sugere 3 restaurantes…") → chat 2 ("Em que bairro vamos ficar e qual é o orçamento?").
- **Correu bem:** as instruções do projeto foram usadas (orçamento de 600 €, 2 pessoas, maio); o 2.º chat foi buscar o 1.º.
- **Correu mal:**
  - A opção essencial está desligada por omissão e escondida num menu "⋯".
  - O resumo partilhado perdeu a decisão "ficar em Alfama", e o assistente respondeu o contrário.
  - O 1.º chat fez uma pesquisa web longa e muito visível (138k tokens) para uma pergunta simples.
  - A página do projeto diz "New chat in …".

### 4.5 Utilizador que só quer conversar por voz (só interface)
- **Passos:** ícone de ondas no compositor.
- **Correu mal:** sem microfone, a aplicação finge estar "A ouvir…" e mostra um aviso vazio. Não diz "Não foi encontrado nenhum microfone".

## 5. Lista priorizada de problemas

| # | Sev. | Onde | Problema | Proposta concreta |
|---|---|---|---|---|
| 1 | **Alta** | Menus, modais, Ctrl+K, cabeçalho e prompt fixa (`frosted-panels-see.css`) | Fundos a 72–80 % de opacidade; sem desfoque o texto mistura-se (ux‑04, 08, 09, 13, 17) | Opacidade ≥ 96 % por omissão; "vidro" só como opção em Aparência, com `@supports (backdrop-filter)` e respeito por `prefers-reduced-transparency` |
| 2 | **Alta** | Agentes → criação | Agente criado sem as ferramentas nem o agendamento que a frase pede | No rascunho, detetar "email/calendário/todas as manhãs" e mostrar cartões "Ligar Email ›" e "Agendar todos os dias às 8:00 ✓" antes de guardar; na conversa, quando falta uma ferramenta, mostrar um botão "Ligar email" |
| 3 | **Alta** | Atalho de pergunta rápida | **Ctrl+L** global colide com navegadores e diálogos de ficheiros | Mudar para Super+Espaço ou Ctrl+Alt+Espaço e desativar por omissão até o utilizador o ligar |
| 4 | **Alta** | Toda a interface | Tradução incompleta: "New chat in…", "Accept edits", "AGENT PROGRAMS", "Weekly", "Scheduled/Paused/Done", "Details", "and N more", "N lines", "MODIFIED", "Composer's model", "More", "Ask me confidentially…", modelos de agentes, fluxos meio traduzidos | Passar todas as strings por i18n; teste de CI que falha quando uma chave pt-PT falta; os fluxos e agentes incluídos precisam de tradução humana, não de substituição palavra a palavra |
| 5 | **Alta** | Modo Código → escolher pasta | Concede leitura/escrita permanente sem aviso; aceita `.git`; caminhos com `%20` | Mostrar "O Cortex vai poder ler e editar `demo-repo`. [Só esta sessão] [Sempre]"; recusar `.git`; descodificar URI (`decodeURIComponent`) antes de gravar |
| 6 | **Alta** | Compositor `+` | 15 entradas, 10 submenus, Escape não fecha | Modo simples: "Adicionar ficheiro", "Adicionar pasta", "Usar um projeto", "Mais…". O resto vai para "Mais…" ou para o `/` |
| 7 | Média | Cabeçalho de conversa | "14k tokens" sempre visível | Esconder no modo simples; mostrar só ao passar o rato ou no painel de detalhes; avisar apenas perto do limite ("Esta conversa está a ficar longa") |
| 8 | Média | Definições | ~60 definições / 170 controlos sem nível | Dividir em Básico (Perfil, Aparência, Modelo, Privacidade e permissões) e "Avançado" (o resto), ver secção 6 |
| 9 | Média | Projetos | Sem página de projeto; partilha de contexto desligada e escondida | Página do projeto com as abas Caderno · Decisões · Ficheiros · Chats · Memórias (relatório 08 §4.4) e as instruções à vista; "Partilhar memória entre chats" **ligado** por omissão e visível; mostrar "A usar: instruções + 2 chats" no topo do chat |
| 10 | Média | Projetos → memória | O resumo de outro chat perdeu uma decisão explícita | Gerar resumos com extração de "decisões e factos" (lista), não só um título; permitir editar o resumo. É o caderno do projeto e o registo de decisões do relatório 08 |
| 11 | Média | Seletor de modelo | Lista longa e bruta do gateway, duplicados, ativo não está no topo, agrupado em "OPENAI" | Por omissão, mostrar só os três perfis de modelo (Rápido · Equilibrado · Inteligente) e o interruptor "Privado (no computador)". Em "Ver todos os modelos": mostrar primeiro "Favoritos/Recentes" e o ativo; esconder snapshots datados; deduplicar; renomear grupo para o nome do fornecedor configurado ("Gateway") |
| 12 | Média | Rápido/Pensar | "Pensar" oferecido para modelo que não raciocina | Esconder o seletor quando `reasoning=false` |
| 13 | Média | Modos Auto/Accept edits/Plano/Perguntar | Visíveis no modo Trabalho sem utilidade clara | No Chat, esconder; no Código, usar rótulos humanos: "Faz tudo", "Pergunta antes de editar", "Só planeia" |
| 14 | Média | Chat → ferramentas | Resultados de pesquisa, páginas e "Details" expandidos e em inglês | Recolhido por omissão: "Pesquisou 10 fontes · visitou 1 página ›" |
| 15 | Média | Barra lateral → Contexto | 8 subentradas, duplica "Agentes", empurra Projetos | Renomear para "Biblioteca" e abrir numa página com cartões; tirar "Agentes" e "Conectores" (que passam para Ligações); juntar "Conhecimento" (memória) a "Instruções" como "Memória e preferências"; "Fluxos" dentro de "Competências" |
| 16 | Média | Conector Email | Proton Mail Bridge por omissão; IMAP/SMTP manuais | Botões Gmail / Outlook / iCloud / Outro; preencher servidores e portas; explicar "palavra-passe de aplicação" |
| 17 | Média | Modo Código → barra | Depuração, Terminal, Ficheiros, Alterações e tokens: título e pasta cortados | Manter "Alterações (n)" e "Terminal"; mover Ficheiros e Depuração para "⋯" |
| 18 | Média | Agentes → formulário | ~20 campos (Modelo de reserva, Orçamento USD, Cofre, Membros do grupo, Reporta a…) | Mostrar Nome, O que faz, Ferramentas (em linguagem simples) e Quando corre; o resto em "Avançado ▸" |
| 19 | Média | Detalhe do agente | Botão principal fora do ecrã; "Composer's model"; "Inativo" a verde | Botão em largura máxima ou só "Conversar"; "Modelo da conversa"; selo cinzento para "Inativo" |
| 20 | Média | Voz | Sem microfone finge "A ouvir…"; aviso vazio | Verificar o dispositivo antes; mensagem "Não encontrámos um microfone. [Definições de áudio]" |
| 21 | Baixa | Tratamento | Mistura "tu" e "você" ("Os teus agentes" / "Crie um") | Usar "tu" em toda a interface, como fixa a visão canónica, e aplicar no glossário |
| 22 | Baixa | Plurais/concordância | "1 ferramentas", "3 ativado", "Todos os Segunda-feira", "Crie um … competência", "O que deve fazer Assistente de Loja?" | Usar `Intl.PluralRules` e testes de strings |
| 23 | Baixa | Ícones/emoji | Avatar do agente, ícone de projeto e "Executar como" aparecem como quadrados vazios | Incluir a fonte de emoji ou usar SVG próprios |
| 24 | Baixa | Selo "Pré-visualizar" | Parece um botão | "Beta" |
| 25 | Baixa | Menu do botão direito | Menu do WebKit (Back/Forward/Inspeccionar) | Desativar em builds de lançamento |
| 26 | Baixa | Placeholder durante a resposta | "Orientar a tarefa: Enter envia agora, Alt+Enter…" | "Escreve para acrescentar algo à tarefa" |
| 27 | Baixa | Banner "Ligar aplicações" | Ocupa sempre o topo do compositor | Mostrar uma vez; depois só em "Descobrir mais" |
| 28 | Baixa | Tarefas sugeridas | Todas sobre "indústria de IA" | Sugestões variadas (lembrete diário, resumo de emails, notícias locais) |
| 29 | Baixa | Projeto criado | Nada acontece após "Guardar" | Abrir logo a página do projeto |

## 6. Proposta "modo simples vs. avançado"

Um interruptor único, "Mostrar opções avançadas", nas Definições, no menu do perfil e em Ctrl+K. Fica **desligado** na primeira instalação. Quando está desligado:

### Barra lateral
| Simples (por omissão) | Avançado (ou dentro de "Mais") |
|---|---|
| Novo chat | Aplicações (Beta) |
| Pesquisar (Ctrl+K) | **Biblioteca**: memórias, páginas, bibliotecas de ficheiros, instruções, competências, fluxos |
| Pilares **Chat**, **Projetos** e **Agentes** (lista + "Criar agente") | Pilar **Código** sempre visível |
| Chats recentes | Agendado como página própria (no simples vive dentro de cada agente) |
| **Ligações** e **Definições** no fundo | Vista em grelha/lista dos chats |

Os separadores Trabalho / Código / Agentes dão lugar aos quatro pilares fixos **Chat · Projetos · Código · Agentes** (relatório 04 §3). No modo simples a barra lateral mostra três: Chat, Projetos e Agentes. O pilar Código existe sempre; só a entrada fica escondida até a pessoa dizer "sou programador" nas boas-vindas, abrir um repositório ou ligar "Mostrar opções avançadas".

### Compositor
| Simples | Avançado |
|---|---|
| `+` → Adicionar ficheiros · Adicionar pasta · Usar projeto · Mais… | Competências, Conhecimento, Ligações, Bibliotecas, Fluxos, Outros chats, Canvas, Ferramentas (interruptores), Melhorar prompt, Repor entrada |
| Perfil de modelo: Rápido · Equilibrado · Inteligente, com o interruptor "Privado (no computador)" | "Ver todos os modelos" (lista completa), Comparar modelos, Gerir fornecedores |
| Microfone (um só botão; manter premido = ditado; clicar = conversa) | Dois botões separados |
| — | Auto / Accept edits / Plano / Perguntar (só no Código) |
| "Pensar" só se o modelo suportar | Rápido/Pensar sempre |

### Conversa
- **Simples:** sem contador de tokens; ferramentas recolhidas numa linha; 4 ações visíveis por resposta (copiar, repetir, gosto/não gosto, ⋯).
- **Avançado:** tokens, Depuração, todas as ações, detalhes das ferramentas expandidos.

### Agentes
- **Simples:** assistente em 3 passos: "O que deve fazer?" → "Precisa de acesso a…" (cartões Email, Calendário, Web, Ficheiros, com botão Ligar) → "Quando?" (Só quando eu pedir / Todos os dias às… / Todas as semanas…). Guardar.
- **Avançado:** formulário completo (modelo de reserva, orçamento, cofre, membros, "reporta a", lembrete por turno, encaminhamento automático).

### Definições
| Básico (4 secções) | Avançado |
|---|---|
| **Perfil:** nome, idioma, tom | Sincronização, encriptação, importação de sessões, registo de atividade |
| **Aparência:** tema, cor, tamanho do texto | Material/vidro, paleta de fundo, estilo de emoji |
| **Modelo:** fornecedor ativo + chave + modelo predefinido | Restantes 11 fornecedores, modelo de reserva, pesquisa semântica, ACP, extração de documentos, modelos integrados |
| **Privacidade e permissões:** pastas autorizadas, "pedir antes de executar comandos" (ligado), filtro de dados pessoais | Hooks, Funções, OpenAPI, MCP, uso do computador, cofre |
| — | Geral: Slack/Discord/Telegram, API local, temperatura/top‑p, teclas Vim, canal de atualizações |
| — | Áudio: palavra de ativação, cor da esfera, ditado global |

Com isto, um utilizador novo passa a ver cerca de 15 definições em vez de 60.

## 7. Quick wins (≤ 1 dia cada)

**Correspondência com o roteiro único**

| Neste relatório | Fase do roteiro único |
|---|---|
| Quick wins 1 a 6 (opacidade, Ctrl+L, traduções, pasta do modo Código, "Pensar" e modos, tokens e Depuração) | R0 |
| Quick wins 7 a 12 (ferramentas recolhidas, projeto, botões do agente, selos, microfone, email) | R0 se houver tempo; senão R2 (7, 10), R4 (8), R6 (9), R7 (11) e R8 (12) |
| Secção 6, modo simples e avançado, e problemas 6 a 8, 11 a 15 e 17 | R2 |
| Problemas 9 e 10 (página e memória do projeto) | R4 |
| Problemas 2, 18 e 19 (criação e detalhe do agente) | R6 |
| Problema 20 (voz) | R7 |
| Problema 16 (email) | R8 (ligações de base) |

1. Subir a opacidade de `.menu`, `.flyout`, `.sticky-prompt`, `.modal` e do cabeçalho para ≥ 96 % (uma alteração em `frosted-panels-see.css`). Resolve os problemas de legibilidade de ux‑04, 08, 09, 12, 13, 17 e 29.
2. Mudar o atalho de pergunta rápida de Ctrl+L para Ctrl+Alt+Espaço.
3. Traduzir as ~25 strings em inglês listadas no problema 4 e corrigir os plurais (problema 22).
4. `decodeURIComponent` no nome e caminho da pasta do modo Código; recusar pastas `.git`.
5. Esconder "Pensar" quando o modelo não raciocina; esconder Auto/Accept edits/Plano/Perguntar no modo Trabalho.
6. Esconder "N tokens" e "Depuração" por omissão.
7. Recolher os blocos de ferramentas ("Pesquisou 10 fontes ›").
8. "Usar outros chats como contexto" ligado por omissão nos projetos novos; abrir o projeto logo após criar.
9. Botão do agente: "Agente em rascunho" → "Criar rascunho"; remover o botão "Rever" duplicado; corrigir o botão principal que sai do ecrã no detalhe.
10. Selo "Pré-visualizar" → "Beta"; tooltip "More" → "Mais"; desativar o menu de contexto do WebKit.
11. Voz: verificar o microfone antes de mostrar "A ouvir…" e corrigir o aviso vazio.
12. Gmail/Outlook como predefinições no conector Email, no lugar do Proton Mail Bridge.

---

*Dados de teste criados durante a sessão (podem ser apagados):* o agente "Assistente de Loja", o projeto "Viagem a Lisboa" (com 2 conversas e a biblioteca "Viagem a Lisboa ficheiros"), as conversas "Resumo curto sobre a fotossíntese", "Perguntas de teste sobre a Revolução de 1974" e "Correção do bug na função média". As pastas de teste adicionadas às permissões foram removidas.
