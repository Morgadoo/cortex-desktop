# 04 · Design e simplificação do Cortex Desktop

> Relatório de produto/UX sobre a arquitetura de informação e o design visual da interface (`webview/`).
> Objetivo do dono do projeto: um Cortex mais humano e intuitivo. Quem usa pela primeira vez não pode ficar perdido entre opções. As funcionalidades para utilizadores avançados ficam, mas escondidas atrás de **revelação progressiva**.
> Referências: Mistral Le Chat/Vibe, Claude desktop, ChatGPT e Proton Lumo (de onde o Cortex é um fork).
>
> Este relatório segue a [visão canónica](VISAO-CANONICA.md). Resumo geral: [relatório principal](00-relatorio-principal.md).
>
> Método: leitura do código (`webview/pages/**`, `webview/shared/**`, `webview/styles/**`, `webview/static/**`), dos catálogos de tradução (`src-tauri/i18n/*.json`) e das capturas em `docs/screenshots/`. Usei também, só como evidência, as capturas `images/ux-*.png` que a sessão paralela de testes guardou nesta pasta. Não interagi com a aplicação em execução. Os números de opções são contagens no código (controlos interativos por cartão) e devem ser lidos como aproximados (≈).

---

## Sumário executivo

1. **Há demasiados pontos de entrada para os mesmos conceitos.** "Conectores" aparece em cerca de 9 sítios (lista em 1.6): Contexto → Conectores, "Extensões" no modo Código, o menu +, Definições → Permissões → Servidores MCP, OpenAPI e Calendários, Telegram, Slack e Discord em Geral, e ainda a sugestão e o banner do ecrã inicial. "Agentes" aparece no seletor de modo **e** no submenu Contexto. Conhecimento, Bibliotecas, Recursos e Instruções são quatro páginas para uma ideia só: "o que o assistente sabe".
2. **A caixa de texto obriga a decidir 3 coisas técnicas antes da primeira pergunta:** o modo de aprovação (Auto / Accept edits / Plano / Perguntar, mesmo em Trabalho, onde quase não há ações), o nível de raciocínio (Rápido / Pensar…) e o modelo, mostrado pelo ID técnico (`claude-sonnet-5-5`). O seletor de modelos é uma lista plana por fornecedor, com duplicados e versões datadas (`GPT-4o (2024-08-06)`).
3. **As Definições têm 6 secções, ≈45 cartões e ≈230 controlos** (soma por cartão em 1.5; o relatório 03 contou ≈170 no ecrã e o 02 mais de 200 por tipo de controlo), para cerca de 60 definições com nome, sem separar o básico do avançado. "Fornecedores e modelos" sozinha tem 15 cartões de fornecedor e mais 9 painéis técnicos (embeddings, Qdrant, reranking, ACP, Tika/Docling). "Geral" mistura "Iniciar com o sistema" com tokens de bots do Slack e a API local.
4. **Não há boas-vindas na primeira utilização.** Quem abre a aplicação pela primeira vez vê "Adicione uma chave de API ou um servidor local para começar a conversar".
5. **O sistema de design é sólido na base:** tokens únicos em `tokens.css`, escalas de tipo, espaço e raio, um anel de foco global e um tema claro/escuro coerente. Tem, no entanto, três problemas visíveis: (a) por omissão, menus e diálogos são translúcidos e o texto de trás lê-se através deles (ver `ux-02`, `ux-04`, `ux-17`); (b) o texto secundário do tema claro falha o contraste AA (3,3–3,7:1); (c) 58 tamanhos de letra em píxeis fixos fora da escala.
6. **A tradução para português é de Portugal e está quase completa** (2569/2569 entradas). Há, porém, falhas de sistema: o extrator ignora `name:`, por isso "Auto" e "Accept edits" ficam em inglês; frases construídas por concatenação ("Ready for a session in " + pasta); modelos de agentes em inglês. Há também inconsistências de registo ("Os teus agentes" ao lado de "Escreva…") e de terminologia ("Novo Chat" / "Conversa temporária"; "Canvas" / "tela"; "Pré-visualizar" usado como etiqueta).

**Proposta:** quatro pilares fixos (**Chat, Projetos, Código, Agentes**; no modo simples a entrada Código fica escondida até fazer falta), um hub único de **Ligações**, uma **Biblioteca** para o conhecimento fora dos projetos, Definições com dois níveis (**Básico** / **Avançado**), um seletor por intenção com três perfis de modelo (**Rápido · Equilibrado · Inteligente**) e um interruptor **Privado (no computador)**, com "Ver todos os modelos" no modo avançado, e um **assistente de boas-vindas** de 4 passos. A maior parte reorganiza o que já existe. O router "Auto" (modelo rápido + forte) já é a base técnica dos perfis.

Neste relatório, "nível" quer dizer o **perfil de modelo** da visão canónica.

---

## 1. Inventário da navegação

### 1.1 Barra lateral (`shell/sidebar.ts`, `shell/nav.ts`, `shell/projects.ts`, `shell/chat-list.ts`, `shell/footer.ts`)

| Zona | Modo Trabalho | Modo Código | Modo Agentes |
|---|---|---|---|
| Topo | Menu ≡ · Recolher barra · Voltar · Avançar · Pesquisar (5 ícones) | igual | igual |
| Seletor de modo | Trabalho / Código / Agentes | igual | igual |
| Ações | + Novo Chat · Aplicações *(Pré-visualizar)* · Contexto ▸ · Agendado | + Nova Sessão · Contexto ▸ · Extensões | + Novo agente · Todos os agentes · Agendado |
| Submenu "Contexto" | Competências · Agentes · Conhecimento · Conectores · Bibliotecas · Fluxos de trabalho · Recursos · Instruções (diálogo) | igual | — |
| Listas | Projetos (+) · Fixadas · Conversas (vista grelha/lista, agrupadas por data) | idem (sessões) | Agentes (organigrama) + até 4 execuções por agente |
| Rodapé | Avatar · nome ("Você") · **fornecedor do modelo** ("OpenAI", "xAI (Grok)") | igual | igual |

Antes da primeira conversa há **≈20 controlos** com o submenu Contexto aberto. O ChatGPT e o Claude mostram 3 a 5.

Problemas:
- **"Modos" que mudam a barra inteira.** Trabalho, Código e Agentes reescrevem a navegação, e o utilizador perde a orientação: em Agentes desaparecem os projetos e as conversas.
- **Duplicação:** "Agentes" é modo **e** página do Contexto. "Agendado" aparece em Trabalho e em Agentes. "Conectores" chama-se "Extensões" em Código.
- **"Contexto"** é jargão de modelos de linguagem (janela de contexto) e esconde 8 destinos sem hierarquia.
- **"Aplicações (Pré-visualizar)"** é navegação principal para uma funcionalidade experimental.
- O rodapé mostra o fornecedor técnico em vez de algo útil para a pessoa (plano, gasto do mês).
- Títulos de conversa gerados em inglês numa interface em português ("Greeting and offer of help", `ux-01-home-novo-chat`, `ux-25`).

### 1.2 Barras de topo

**Cabeçalho da conversa** (`chat/chat-view.ts → renderHeader`), até 11 elementos:
título (menu) · Ficheiros · Terminal · Alterações (git) · Depuração · medidor de tokens/custo · Índice da conversa · Marcadores · Resultados · Fixar · Partilhar/exportar.
Para quem não programa, só o título, o Partilhar e talvez o Fixar fazem sentido. O medidor de tokens ("13k tokens") está sempre visível no cabeçalho.

**Ações por resposta** (`chat/turn-actions.ts`): gosto · não gosto · regenerar · copiar · marcador · editar · traduzir · ações ⚡ · ler em voz alta (9 ícones sem rótulo), mais versões, ramificar, dobrar e comparar.

### 1.3 Menus

| Menu | Ficheiro | Entradas |
|---|---|---|
| Menu da app (≡) | `shell/sidebar.ts → openAppMenu` | Nova conversa · Pesquisar conversas e ações · Pesquisar tudo · Definições · Novidades · Procurar atualizações · Acerca · Sair (8) |
| Menu do utilizador | `shell/footer.ts` | Definições · Fornecedores e modelos · Permissões · Novidades · Uso do mês · Tema claro/escuro/sistema (≈8) |
| Menu da conversa (⋯) | `chat/conversation-menu.ts` | Renomear · Fixar · Mover para projeto · Ramificar · Continuar com agente · Selecionar mensagens · Exportar MD · Copiar link · Abrir ao lado · Nova janela · Imprimir/PDF · Exportar imagem · Exportar JSON · Definições da conversa · Marcar como não lida · Etiquetas · Arquivar · Eliminar (**18**) |
| Paleta Ctrl+K | `shell/search.ts` | conversas + ações (incl. "Switch to Work/Code/Agents") |
| Comandos "/" | `chat/composer/composer.ts → SLASH_COMMANDS` | /new /temporary /model /voice /fork /context /settings /export /leaderboard /clear (10) + modelos, agentes e competências |

### 1.4 Controlos da caixa de texto (`chat/composer/*`)

Barra inferior (`composer.ts → renderBar`): **+** · **pílula de modo** · **nível de raciocínio** · **modelo** · expandir · conversa por voz · microfone/enviar (7 controlos).

| Controlo | Opções | Observações |
|---|---|---|
| Menu **+** (`plus-menu.ts`) | Carregar ficheiros · Ficheiros recentes ▸ · Melhorar prompt · Pastas ▸ · Competências ▸ · Conhecimento ▸ · Conectores ▸ · Projetos ▸ · Bibliotecas ▸ · Fluxos de trabalho ▸ · Outros chats ▸ · Canvas · Criar uma imagem · Ferramentas ▸ · Repor entrada (**15**, 10 com submenu) | O submenu Ferramentas tem 12 interruptores todos ligados (Pesquisa na Web, Geração de imagens, Geração de vídeo, Animações, Navegador, Canvas, Executar código, Subagentes, Enviar mensagem aos agentes, Agendar tarefas…), ver `plus-menu.ts → tools`; menu + em `ux-02` |
| **Modo** (`MODES`) | Auto · Accept edits · Plano · Perguntar (teclas 1–4, Shift+Tab) | Conceito de agente de código, mostrado também no Chat. "Auto" e "Accept edits" **não estão traduzidos** (`ux-04`) |
| **Nível de raciocínio** (`SPEED_NAMES`) | Rápido · Pensar um pouco · Pensar · Pensar com mais afinco | Compete com o seletor de modelo: duas formas de pedir "mais inteligência" |
| **Modelo** (`pickers.ts → openModelPicker`) | Lista agrupada por fornecedor + pesquisa + "Comparar modelos…" + "Gerir fornecedores" | Mostra o ID técnico na barra; só uma etiqueta, "reasoning" (em inglês); sem custo, sem indicação de local/privado; duplicados e versões datadas (`ux-06`) |
| Conversa temporária | ícone fantasma no canto | Só ícone; o significado não é óbvio |

### 1.5 Definições (`settings/index.ts`)

**Tabela por secção**

| Secção (hoje) | Grupo | Cartões | Opções (≈) | Classificação global |
|---|---|---|---|---|
| Perfil | Definições gerais | 8 (perfil, ficheiros carregados, os seus dados, encriptação, sincronização, links partilhados, registo de atividade, armazenamento e cópias/apagados recentemente) | 22 | Misto: dividir entre **Perfil** e **Privacidade e permissões**, com o que não é essencial atrás do Avançado |
| Fornecedores e modelos | Definições gerais | 15 cartões de fornecedor + 9 (reserva, revisor, Auto, modelos integrados, imagens/vídeo/voz, extração de documentos, agentes ACP, pesquisa na web, pesquisa semântica) | 85 (15×4 + 25) | **Essencial** só "ligar serviço" e "nível por omissão"; o resto é **Avançado/Programador** |
| Áudio | Definições gerais | 5 (voz para texto, texto para voz, conversa por voz, palavra de ativação, ditado em qualquer lado) + cor do orbe | 18 | Essencial (voz) + Avançado |
| Permissões | Definições da aplicação | 13 (ficheiros, filtro de privacidade, terminal, bancada dos agentes, uso do computador, as suas ferramentas, funções, sempre permitidas, MCP, calendários e contactos, hooks, cofre, OpenAPI) | 40 | Maioritariamente **Avançado/Programador**; MCP, calendários e OpenAPI → **Ligações** |
| Geral | Definições da aplicação | 12 interruptores + predefinições de geração + API local/widget + Telegram + Slack + Discord + diagnóstico + atalhos + repor | 50 | **Remover ou fundir**: partir em Notificações, Atalhos, Ligações, Programador |
| Aparência | Definições da aplicação | 8 (idioma, tema, legibilidade, material, emoji, cor de destaque, fundo e paleta, pano de fundo/véu) | 14 | Essencial (idioma, tema, legibilidade, destaque) + Avançado |
| **Total** | | **≈45 cartões** | **≈230** | |

**Tabela por cartão (classificação proposta)**

Os destinos usam as 4 secções do Básico da visão canónica (Perfil, Aparência, Modelo, Privacidade e permissões). Um cartão classificado como Avançado ou Programador só aparece com "Mostrar opções avançadas" ligado.

| Secção atual | Cartão / opção | Classificação | Destino proposto |
|---|---|---|---|
| Perfil | O seu perfil (nome, sobre si, instruções, tom) | Essencial | Perfil |
| Perfil | Os seus dados: exportar / importar / apagar | Essencial | Privacidade e permissões |
| Perfil | Importar sessões do Claude Code/Codex | Programador | Código → menu da lista de sessões |
| Perfil | Ficheiros carregados | Avançado | Privacidade e permissões |
| Perfil | Encriptar dados neste computador | Avançado | Privacidade e permissões |
| Perfil | Sincronizar entre dispositivos | Avançado | Perfil |
| Perfil | Links partilhados | Avançado | Privacidade e permissões |
| Perfil | Registo de atividade | Programador | Avançado → Atualizações e diagnóstico |
| Perfil | Armazenamento e cópias / Apagados recentemente | Avançado | Privacidade e permissões (e "Apagados recentemente" no fim da lista de conversas) |
| Fornecedores | 15 cartões de fornecedor (chave, URL base, ativado, modelos) | Essencial (chave) / Avançado (URL base, lista de modelos) | Modelo → "Serviços ligados" (só os ligados; "+ Ligar outro serviço") |
| Fornecedores | Modelo de reserva | Avançado | Modelo → Segurança das respostas |
| Fornecedores | Modelo revisor | Avançado | Modelo → Segurança das respostas |
| Fornecedores | Modelo Auto (rápido/forte) | Remover ou fundir | Fundir em "Que modelo usa cada nível" |
| Fornecedores | Modelos integrados (locais) | Essencial | Modelo → No computador (privado) |
| Fornecedores | Imagens, vídeo e voz | Avançado (a parte de voz duplica Áudio) | Imagem e vídeo em Modelo (avançado); voz em Modelo → Voz |
| Fornecedores | Extração de documentos (Tika, Docling) | Programador | Avançado → Pesquisa e documentos |
| Fornecedores | Agentes ACP | Programador | Código (definições da sessão) |
| Fornecedores | Pesquisa na web (SearXNG, Brave, Tavily) | Avançado (deve funcionar sem configuração) | Ligações → Pesquisa na web |
| Fornecedores | Pesquisa semântica (embeddings, Qdrant, reranking) | Programador | Avançado → Pesquisa e documentos (por omissão: integrado, ligado) |
| Áudio | Voz para texto | Essencial (idioma) / Avançado (motor) | Modelo → Voz |
| Áudio | Texto para voz | Essencial (voz) / Avançado (fornecedor) | Modelo → Voz |
| Áudio | Conversa por voz (pausas, silêncio) | Avançado | Avançado → Voz |
| Áudio | Palavra de ativação "Hey Cortex" | Avançado | Avançado → Voz |
| Áudio | Ditado em qualquer lado | Avançado | Avançado → Voz |
| Áudio | Cor do orbe de voz | Remover ou fundir | Aparência (segue a cor de destaque) |
| Permissões | Ficheiros: pastas + permitir edição | Essencial | Privacidade e permissões → "Pastas que o assistente pode ler" |
| Permissões | Filtro de privacidade (PII) | Essencial (ligado por omissão) | Privacidade e permissões |
| Permissões | Terminal | Avançado | Avançado → Ferramentas e acesso (ativado ao abrir Código) |
| Permissões | Bancada dos agentes | Avançado | Avançado → Agentes e automação |
| Permissões | Uso do computador | Avançado | Avançado → Ferramentas e acesso |
| Permissões | Ferramentas sempre permitidas | Avançado | Avançado → Ferramentas e acesso |
| Permissões | As suas ferramentas (Python/JS) | Programador | Programador → Ferramentas próprias |
| Permissões | Funções (inlet/outlet/pipes) | Programador | Programador → Hooks e funções |
| Permissões | Hooks | Programador | Programador → Hooks e funções |
| Permissões | Servidores MCP | Remover ou fundir | **Ligações** → "Personalizada (MCP)" |
| Permissões | Calendários e contactos | Remover ou fundir | **Ligações** |
| Permissões | Servidores de ferramentas API (OpenAPI) | Programador / fundir | **Ligações** → "Personalizada (OpenAPI)" |
| Permissões | Cofre (segredos) | Avançado | Avançado → Agentes e automação |
| Geral | Pergunta rápida (atalho global) + ativar | Avançado | Atalhos e teclado |
| Geral | Atalho das definições | Remover | Ctrl+, sempre ativo |
| Geral | Iniciar com o sistema | Essencial | Perfil → Notificações e arranque |
| Geral | Notificar quando a resposta está pronta + som | Essencial | Perfil → Notificações e arranque |
| Geral | Seguir respostas enquanto são escritas | Remover | Comportamento inteligente (seguir só se o utilizador está no fim) |
| Geral | Sugerir perguntas seguintes | Essencial | Perfil → Preferências de conversa |
| Geral | Abrir links no browser do Cortex | Avançado | Avançado |
| Geral | Relógio 12/24 h | Remover | Seguir a região do sistema (manter só na pesquisa) |
| Geral | Teclas Vim | Programador | Atalhos e teclado |
| Geral | Autocompletar ao escrever | Avançado | Preferências de conversa (avançado) |
| Geral | Conversas novas são temporárias | Avançado | Privacidade e permissões |
| Geral | Predefinições de geração (temperatura, máx. de tokens, top-p) | Programador | Modelo → Parâmetros de geração (recolhido) |
| Geral | API local + widget | Programador | Programador → API local |
| Geral | Telegram · Slack · Discord | Remover ou fundir | **Ligações** → Mensageiros (para falar com agentes) |
| Geral | Atualizações (canal, verificar) e diagnóstico | Avançado | Avançado → Atualizações |
| Geral | Atalhos de teclado | Avançado | Atalhos e teclado |
| Geral | Repor ferramentas e conectores | Avançado | Avançado → "Zona de perigo" no fim |
| Aparência | Idioma | Essencial | Aparência |
| Aparência | Tema | Essencial | Aparência |
| Aparência | Legibilidade (tamanho, zoom, contraste, movimento) | Essencial | Aparência |
| Aparência | Cor de destaque | Essencial | Aparência |
| Aparência | Material (vidro/sólido) | Avançado | Aparência → avançado (por omissão **sólido**, ver 2.6) |
| Aparência | Emoji (Fluent/sistema) | Remover ou fundir | Aparência → avançado |
| Aparência | Fundo e paleta / pano de fundo / véu | Avançado | Aparência → avançado |

### 1.6 Onde aparece cada conceito (duplicações)

| Conceito | Sítios onde aparece hoje |
|---|---|
| Conectores/ferramentas externas | Contexto → Conectores · "Extensões" (Código) · + → Conectores · Definições → Permissões → MCP · Permissões → OpenAPI · Permissões → Calendários · Geral → Telegram/Slack/Discord · sugestão "Ligue as suas aplicações" · banner "O modo de trabalho funciona melhor com…" |
| O que o assistente sabe | Contexto → Conhecimento · Bibliotecas · Recursos · Instruções (diálogo) · + → Conhecimento / Bibliotecas / Outros chats · Definições do projeto → Ficheiros · Perfil → Ficheiros carregados |
| Escolher inteligência | Seletor de modelo · Nível de raciocínio · Modelo "Auto" · Definições → Modelo Auto · `/model` |
| Agentes | Seletor de modo · Contexto → Agentes · menu ⋯ da conversa "Continuar com agente" · `/` "Conversar com um agente" |
| Agendamentos | Agendado (Trabalho) · Agendado (Agentes) · Ferramentas → Agendar tarefas |
| Permissões/aprovação | Pílula de modo · Definições → Permissões · Ferramentas sempre permitidas · interruptores de ferramentas no + |

---

## 2. Revisão do sistema de design

### 2.1 Cores
- **Ponto forte:** `webview/static/styles/tokens.css` é a única fonte de cor, com tokens semânticos (`--bg`, `--bg-elevated`, `--text-secondary`, `--accent`, `--danger`…) e paletas trocáveis em tempo real (`theme/appearance.ts`). Não encontrei cores hexadecimais fora dos tokens nas folhas da app.
- O destaque teal (`#2dd4bf` escuro / `#0f766e` claro) é calmo e distingue o Cortex do roxo do Lumo. Ainda assim, há paletas e cores de destaque alternativas (as capturas `ux-*` mostram laranja) e **as capturas em `docs/screenshots/` estão desatualizadas** (título "Lumo", roxo).
- Há tokens a mais para casos isolados (`--banner-app-bg`, `--glass-sample-*`, `--status-merged`…). Não é grave, mas conviria separar "tokens de sistema" de "tokens de componente".

### 2.2 Tipografia
- A escala existe (`--fs-2xs` 11 px … `--fs-3xl` 30 px) e há 192 usos de `var(--fs-*)`, mas também **58 `font-size` em px fixos** (13 px ×14, 12 px ×11, 11 px ×7, **12,5 px ×5**, 10 px, 9 px). Valores como 12,5 px e 9 px fogem à escala e ficam ilegíveis com o zoom baixo.
- Família: pilha de sistema com Inter. Coerente com Claude/Le Chat. No Linux cai em Cantarell/Noto, o que é aceitável.
- A saudação "Boa noite. Pronto quando quiser" é grande e bem hierarquizada. As descrições das definições (`small.muted`) são longas e em letra pequena.

### 2.3 Espaçamento, raios e elevação
- As escalas `--space-1..8` (4 a 32 px), `--radius-xs..xl` e as sombras estão bem definidas. Os componentes base (`ui/ui.ts`: `button`, `iconButton`, `chip`, `switchInput`, `segmented`, `tabs`, `card`, `field`, `emptyState`, `pageHeader`) são reutilizados nas páginas novas.
- Inconsistência: as páginas antigas (`projects.ts`, `chat-settings.ts`) montam botões à mão com `class: 'btn btn-secondary'` em vez de `button()`. As Definições usam `card()` + `row()`, mas cada cartão inventa o seu layout interno.

### 2.4 Componentes e consistência
- **Capitalização:** "Novo Chat" / "Novo chat" / "Nova Sessão" (title case vindo do inglês). Em português usa-se só maiúscula inicial.
- **Ícones sem rótulo:** 209 `title:` contra 42 `aria-label`. As barras de ações (9 ícones por resposta, 11 no cabeçalho) dependem de tooltips que não aparecem com o teclado nem no toque.
- **Etiquetas de estado:** "Preview" é usado como etiqueta, mas foi traduzido como verbo ("Pré-visualizar").
- **Menus profundos:** o + tem 10 submenus; os submenus abrem sobre o conteúdo e sobrepõem-se à caixa de texto (`ux-02`).

### 2.5 Claro/escuro e material
- Os dois temas estão completos e bem calibrados. O escuro tem bom contraste: texto secundário 8,2:1 e texto atenuado 5,2:1.
- **Problema principal:** o material por omissão é **"glass"** (`theme/appearance.ts → storedMaterial()` devolve `'glass'` sem preferência guardada). Os menus ficam 80 % opacos (`styles/app/ui/frosted-panels-see.css`: `.menu{background:color-mix(… 80%, transparent)}`) e o desfoque é desligado quando há um menu dentro de um popover (`.popover:has(.menu, .flyout){backdrop-filter:none}`). No WebKitGTK sem compositor, o resultado é o que se vê em `ux-02`, `ux-04` e `ux-17`: **o texto por trás lê-se através dos menus e diálogos** ("Boa noite. Pronto quando quiser" a atravessar o menu Modo). É um problema de legibilidade sério.
  → Pôr **sólido por omissão** no Linux, ou opacidade ≥ 96 % sempre que `backdrop-filter` não esteja disponível (`@supports not (backdrop-filter: blur(1px))`).

### 2.6 Acessibilidade
| Verificação | Resultado |
|---|---|
| Contraste, escuro: texto atenuado `#8f8f97` em `--bg` | 5,24:1 ✅ (4,45:1 em `--bg-input` ⚠️ para letra pequena) |
| Contraste, claro: texto atenuado `#85817a` em `--bg` / barra lateral / bolha | **3,71 / 3,43 / 3,31:1 ❌** (AA pede 4,5:1). Proposta: `#6b675f` → 5,39 / 4,99 / 4,81:1 |
| Destaque claro `#0f766e` (texto e botão) | 5,24:1 e 5,47:1 ✅ |
| Foco | Anel global `:focus-visible` com `--focus-ring` ✅. `outline:0` no textarea da caixa de texto (compensado pelo contorno da caixa) |
| Teclado | Ctrl+K, Ctrl+N, Shift+Tab (modo), 1–4 no menu de modo, setas nos menus "/" ✅. Faltam atalhos visíveis para o seletor de modelo e "Ver todos" |
| Leitores de ecrã | Botões só com ícone usam `title`; `aria-live` na legenda de ditado ✅; faltam `role="menu"`/`menuitem` nos popovers (16 `role:` em toda a app) |
| Movimento | `prefers-reduced-motion` e modo de alto contraste existem (`reduce-motion-settings.css`) ✅ |
| Tamanho dos alvos | `icon-btn small` e `tiny` (≈24 px) abaixo dos 32 px recomendados para rato e toque |

### 2.7 Qualidade da tradução (i18n)
Idiomas com catálogo: **pt, es, fr, de, ar** (+ inglês de origem). Mecanismo: `core/i18n.ts` substitui texto do catálogo `src-tauri/i18n/catalog.json` (2569 entradas), extraído por `scripts/ui-strings.mjs`.

- **Cobertura pt:** 2569/2569 (100 % do catálogo). Variante: **português europeu**, coerente (103× "ficheiro", 44× "definições", 15× "utilizador", 9× "palavra-passe"; quase sem formas do Brasil).
- **Texto que escapa ao catálogo (fica em inglês):**
  - `scripts/ui-strings.mjs` trata `name` como propriedade de código (`CODE_PROPS`), por isso **"Auto"** e **"Accept edits"** (`MODES[…].name`) não são extraídos e aparecem em inglês no menu Modo (`ux-04`).
  - A etiqueta `reasoning` no seletor de modelos (`ux-06`).
  - Tooltips do tema `light` / `dark` / `system` (`footer.ts`, `title: t`).
  - Frases montadas por concatenação: `'Ready for a session in ' + pasta + '?'` (`home-view.ts`), `` `${part}, ${name}. Ready when you are` `` (`core/clock.ts`). A ordem das palavras não se adapta à língua.
  - Modelos de agentes vindos do Rust ("News Briefer", "File Assistant", e as descrições: `src-tauri/src/chat/automation/agents/templates.rs`, ver `ux-17`).
  - Título do ecrã inicial de um projeto: "New chat in Viagem a Lisboa" aparece em inglês (`ux-25`), embora o catálogo tenha `{0}New chat in {1}` → "{0}Nova conversa em {1}". Provavelmente o modelo não casa quando `{0}` (o ícone do projeto) está vazio: há que rever o matcher de `core/i18n.ts` para espaços vazios.
  - Títulos de conversas gerados pelo modelo em inglês.
- **Catálogo com lixo:** 131 entradas iguais ao inglês incluem classes CSS (`btn btn-primary`), chaves de `localStorage` (`cortex.backdropImage`), `curl …`, código Python e media queries. Os tradutores perdem tempo e corre-se o risco de "traduzir" código.
- **Registo inconsistente:** ≈28 frases em **tu** ("Os teus agentes", "Descreve a imagem que queres…", "De volta às tuas conversas") contra ≈166 em tratamento formal ("Escreva / para acesso rápido", "Verifique as respostas"). É preciso escolher um. A visão canónica fixa **"tu"** em toda a interface ("Escreve…", "Os teus chats"), o que obriga a rever as ≈166 frases formais.
- **Terminologia instável:**
  | Inglês | Hoje | Recomendado |
  |---|---|---|
  | Chat / New chat | "Chat", "Novo Chat", mas "Conversa temporária" | **Chat**, "Novo chat", "Chat temporário" (termo canónico; "conversa" fica para texto corrido) |
  | Canvas | "Canvas" e "tela" | **Documento** (ou "Tela", mas só um dos dois) |
  | Preview (etiqueta) | "Pré-visualizar" | **Beta** / "Pré-visualização" |
  | Scheduled | "Agendado" | **Tarefas agendadas** |
  | Think harder | "Pensar com mais afinco" | **Pensar a fundo** |
  | Draft agent | "Agente em rascunho" | **Criar rascunho** |
  | You | "Você" | **Eu** (na conversa) / nome do utilizador |
  | Prompt / Improve prompt | "Melhorar prompt" | **Melhorar o pedido** |
  | Worktree | "worktree" | "cópia de trabalho (git worktree)", só em Código |
  | Embeddings | "Incorporações" | "pesquisa por significado" (simples) / "embeddings" (programador) |

### 2.8 Tom e jargão
O texto em inglês é, em geral, **humano e explicativo**: as descrições dizem o que cada opção faz e quanto custa ("Each takes one short extra request to the model"). O problema não é o tom, é **a exposição**. Termos técnicos aparecem a quem não precisa deles:

| Termo | Onde aparece a um utilizador comum | Proposta |
|---|---|---|
| MCP | Definições → Permissões; menu Conectores; "Extensões" | Esconder em Ligações → "Personalizada" |
| OpenAPI | Definições → Permissões (título do cartão) | Programador |
| ACP | Definições → Fornecedores | Código |
| Embeddings, vetores, Qdrant, reranking | Definições → Fornecedores → Pesquisa semântica | "Pesquisa por significado: ligada" + avançado |
| Temperatura, top-p, tokens | Definições → Geral; Definições da conversa; medidor no cabeçalho | Avançado; o medidor mostra "conversa longa" em vez de "13k tokens" |
| Tika, Docling, OCR | Definições → Extração de documentos | Programador |
| Hooks, Funções (inlet/outlet/pipes) | Definições → Permissões | Programador |
| "API key", "base URL", "servidor local" | Ecrã inicial sem modelos ("Adicione uma chave de API ou um servidor local…") | Assistente de boas-vindas |
| "Accept edits", "Plan" | Caixa de texto do Chat | Só em Código e Agentes |
| "BM25" | não aparece na interface ✅ | — |

---

## 3. Nova arquitetura de informação

### 3.1 Princípios
1. **Destinos, não modos.** A navegação de topo nunca muda; o conteúdo ajusta-se ao destino.
2. **Um sítio para cada coisa.** Cada conceito tem uma casa e, no máximo, um atalho contextual.
3. **Simples por omissão, completo quando pedido.** Opções avançadas recolhidas, nunca apagadas.
4. **Palavras de pessoas.** O nome técnico fica em letra pequena ou no modo avançado.
5. **Predefinições inteligentes** em vez de perguntas.

### 3.2 Mapa proposto

```mermaid
flowchart LR
  subgraph Topo["Navegação fixa (barra lateral)"]
    N[+ Novo chat]
    C[Chat]
    P[Projetos]
    K["Código (entrada escondida no modo simples)"]
    A[Agentes]
  end
  subgraph Fundo["Fundo da barra"]
    L[Ligações]
    D[Definições]
    U[Perfil · uso do mês]
  end
  subgraph Bib["Biblioteca (avançado ou quando há conteúdo)"]
    KN[Conhecimento<br/>memórias + páginas + ficheiros + instruções]
    SK[Competências]
    WF[Fluxos de trabalho]
    AP[Artefactos<br/>inclui as apps criadas]
  end
  C --> Recentes[Chats recentes]
  P --> PV[Página do projeto<br/>caderno · decisões · ficheiros · chats · memórias]
  K --> SS[Repositórios e tarefas<br/>ficheiros · terminal · alterações]
  A --> EQ[Equipa · execuções · agendamentos · máquina]
  L --> L1[Apps: email, calendário, Git, Podman/Docker, Drive…]
  L --> L2[Pesquisa na web]
  L --> L3[Mensageiros: Telegram, Slack, Discord]
  L --> L4[Personalizada: MCP, OpenAPI]
  D --> DB[Básico]
  D --> DA[Avançado]
```

| Hoje | Proposta |
|---|---|
| Seletor Trabalho / Código / Agentes | Pilares **Chat · Projetos · Código · Agentes** como destinos |
| Contexto ▸ (8 itens) | **Biblioteca ▸** (4 itens, só em modo avançado ou quando o utilizador já tem lá conteúdo). É o único sítio para conhecimento fora de um projeto |
| Conhecimento + Bibliotecas + Recursos + Instruções | **Conhecimento** com filtros (Memória · Documentos · Instruções · Resultados), também por projeto |
| Conectores · Extensões · MCP · Calendários · OpenAPI · Telegram/Slack/Discord | **Ligações** (hub único) |
| Aplicações *(Pré-visualizar)* | Biblioteca → Artefactos (fora da navegação principal). As apps criadas são um dos tipos da galeria única de Artefactos, que também substitui "Recursos" ([relatório 09](09-artefactos.md), secção 9.2). O Hub acrescenta à Biblioteca "Fontes" e "Partilhado" ([relatório 10](10-hub-de-dados-e-conhecimento-partilhado.md), secção 4.2) |
| Agendado ×2 | Agentes → Agendamentos, dentro de cada agente |
| Definições do projeto (diálogo) | **Página do projeto** (wireframe 06) |

### 3.3 Os quatro pilares
- **Chat:** conversa geral. A caixa de texto tem: +, Web, perfil de modelo, microfone/enviar. Sem pílula de modo.
- **Projetos:** lugares com conhecimento partilhado: instruções, ficheiros, caderno do projeto, registo de decisões, memórias, ligações e agentes do projeto. A página do projeto tem as abas Caderno · Decisões · Ficheiros · Chats · Memórias (relatório 08 §4.4). Cada chat novo num projeto herda tudo isto.
- **Código:** escolher repositório → tarefas, cada uma com o seu worktree, branch e PR (relatório 08 §5). Aqui sim: modo de aprovação (Auto/Aceitar edições/Planear/Perguntar), ficheiros, terminal, alterações, depuração, worktree e agentes ACP.
- **Agentes:** equipa, criação por descrição, execuções, agendamentos, orçamento. O editor de agente (hoje com cerca de 20 campos, incluindo "Reporta a", "Lembrete em cada turno", "Segredos do cofre", "Membros do grupo") passa a ter **Básico** (nome, o que faz, quando corre, ferramentas) e **Avançado** (o resto).

### 3.4 Hub "Ligações"
Uma página só, com quatro separadores. Cada ligação mostra o estado (ligada / requer sessão / erro), e a barra lateral mostra um indicador quando há erro.

| Separador | Conteúdo hoje disperso | Fonte no código |
|---|---|---|
| **Apps** | Catálogo de conectores (email, calendário, Git/GitHub, Podman/Docker, Drive…) e calendários/contactos | `pages/connectors.ts`, `shared/connector-catalog.json`, `settings/permissions.ts → calendarCard`, `pages/email-setup.ts` |
| **Pesquisa na web** | SearXNG/Brave/Tavily (por omissão: integrada, sem chave) | `settings/models.ts → searchCard` |
| **Mensageiros** | Telegram, Slack, Discord (falar com os agentes fora do Cortex) | `settings/integrations.ts` |
| **Personalizada** *(avançado)* | Servidores MCP, ferramentas OpenAPI, API local | `settings/permissions.ts → mcpCard, openApiCard`, `settings/integrations.ts → apiServerCard` |

Cada ligação também se gere a partir do + da caixa de texto ("Usar nesta conversa"), sem duplicar a configuração.

### 3.5 Definições: Básico e Avançado

O Básico tem as 4 secções da visão canónica e cerca de 15 definições. O que não cabe nelas passa para o Avançado.

| Básico (sempre visível, 4 secções) | Conteúdo |
|---|---|
| Perfil | Nome, sobre ti, instruções e tom; notificar quando a resposta está pronta; iniciar com o sistema |
| Aparência | Idioma, tema, tamanho de letra, cor de destaque |
| Modelo | Perfil por omissão (Rápido · Equilibrado · Inteligente) e interruptor "Privado (no computador)"; serviço ligado e chave; voz (ditado e voz de leitura) |
| Privacidade e permissões | Pastas que o assistente pode ler e editar; pedir antes de executar comandos; filtro de dados pessoais; exportar/apagar os meus dados |

Passam para o Avançado, dentro da mesma secção: sincronização, encriptação, links partilhados, apagados recentemente, chats temporários por omissão, sugestões de perguntas seguintes, imagens e os restantes serviços.

| Avançado (interruptor "Mostrar opções avançadas") | Conteúdo |
|---|---|
| Ferramentas e acesso | Terminal, uso do computador, ferramentas sempre permitidas, abrir links no Cortex |
| Pesquisa e documentos | Pesquisa por significado (embeddings, Qdrant, reranking), extração de documentos |
| Agentes e automação | Bancada dos agentes, cofre, encaminhar conversas para agentes |
| Atalhos e teclado | Pergunta rápida, ditado em qualquer lado, teclas Vim, atalhos |
| Atualizações | Canal, verificação, diagnóstico, registo de atividade, zona de perigo (repor) |
| *Programador* | Ferramentas próprias, hooks e funções, API local e widget, parâmetros de geração |

Regras (wireframe 04):
- Um interruptor global **"Mostrar opções avançadas"**, desligado na primeira instalação, no fundo da navegação das Definições (persistido em `core/prefs.ts`). Cada secção básica tem ainda **"Mostrar opções avançadas desta secção"** no fim.
- A **pesquisa encontra tudo**, mesmo em modo simples, e abre o resultado avançado sem mudar o modo global (o `SETTINGS_INDEX` já existe).
- Os cartões avançados aparecem **recolhidos (▸)** com um resumo do estado ("3 de 15 ligados", "2 instalados").

### 3.6 Interruptor "modo simples / modo avançado"
Recomendo **um interruptor global**, "Mostrar opções avançadas" (nas Definições, no menu do perfil e em Ctrl+K), que controla:

| Elemento | Simples | Avançado |
|---|---|---|
| Barra lateral | Chat, Projetos e Agentes + Recentes. A entrada Código aparece quando a pessoa diz "sou programador" nas boas-vindas ou abre um repositório | + Código sempre, Biblioteca, Fixadas, voltar/avançar |
| Caixa de texto | +, Web, perfil de modelo, microfone | + expandir, conversa por voz, "/" com modelos |
| Menu + | Adicionar ficheiros · Adicionar pasta · Usar projeto · Mais… (4 entradas, como no relatório 03; Ficheiros recentes, Criar imagem e Ligações ficam em "Mais…") | + Competências, Conhecimento, Bibliotecas, Fluxos, Outros chats, Canvas, Ferramentas, Melhorar pedido |
| Cabeçalho da conversa | Título · Partilhar · ⋯ | + tokens/custo, índice, marcadores, resultados |
| Ações por resposta | Copiar · Regenerar · 👍/👎 · ⋯ (o resto no ⋯) | Todos os ícones |
| Menu ⋯ da conversa | Renomear · Fixar · Mover para projeto · Partilhar/exportar ▸ · Arquivar · Eliminar | 18 entradas |
| Definições | Básico | Básico + Avançado |

Além do interruptor, há **descoberta gradual**: um item avançado aparece sozinho quando o utilizador já o usou. Por exemplo, "Competências" surge na Biblioteca depois de criar a primeira. Em Código e Agentes, as opções de agente aparecem sempre, porque é para isso que a pessoa lá foi.

### 3.7 Predefinições inteligentes
| Decisão | Hoje | Predefinição proposta |
|---|---|---|
| Modo de aprovação no Chat | "Auto" visível | Escondido; "Perguntar" para ações irreversíveis (já é a regra no backend) |
| Perfil de modelo | Modelo + "Rápido" | **Equilibrado**; "Escolher por mim" (o Decisor; hoje o router Auto) depois de 2 serviços ligados |
| Pesquisa semântica | Desligada até configurar | Integrada, ligada para bibliotecas pequenas (hoje MiniLM, só inglês; o relatório 05 propõe harrier-oss-v1-0.6b) |
| Pesquisa na web | Configurar motor | Integrada; motor alternativo no avançado |
| Material | Vidro | **Sólido** no Linux; vidro opcional |
| Seguir respostas, relógio | Interruptores | Comportamento automático |
| Interruptores de ferramentas (12) | Todos ligados e visíveis | Ligados por omissão, só visíveis no avançado; desligar por conversa no + |
| Títulos de conversa | Língua do modelo | Língua da interface |
| Modelo de reserva | Vazio | Outro serviço ligado do mesmo nível, se existir |

### 3.8 Boas-vindas na primeira utilização (wireframe 05)

```mermaid
flowchart TD
  S([Primeira abertura]) --> Q1{Onde deve trabalhar<br/>o assistente?}
  Q1 -->|Na nuvem| P2[Ligar um serviço<br/>Mistral · OpenAI · Anthropic · Google · Outros]
  Q1 -->|Os dois — recomendado| P2L[Ligar um serviço<br/>+ transferir modelo local em segundo plano]
  Q1 -->|Só no computador| DL[Transferir modelo local<br/>3 a 7 GB conforme o hardware, com progresso]
  P2 --> V{Chave válida?}
  P2L --> V
  V -->|Não| H[Mensagem clara + link<br/>“Onde obtenho uma chave?”] --> P2
  V -->|Sim| T[Como preferes que responda?<br/>Rápido · Equilibrado · Inteligente]
  DL --> T2[Interruptor “Privado” já ligado] --> F
  T --> M[Mapear perfis para modelos<br/>do serviço ligado — automático]
  M --> F[Quase pronto, opcional:<br/>nome · sou programador · pasta · email/calendário · tema]
  F --> HOME([Ecrã inicial com sugestões])
  S -.->|Saltar| HOME
```

- São 4 passos: onde trabalha o assistente, ligar um serviço, perfil por omissão e "quase pronto". No último, a opção "Sou programador" mostra a entrada Código na barra lateral.
- Todos os passos podem ser saltados. "Já tenho tudo configurado" leva diretamente ao ecrã inicial.
- O passo 2 valida a chave no momento ("Verificar e seguir") e explica onde a obter. "Outros (11)" inclui "Servidor próprio (Ollama, llama.cpp, LM Studio)", o único sítio onde aparece "URL".
- O passo 3 grava o nível por omissão e preenche, sem perguntar, o mapeamento nível → modelo (secção 4).
- Volta a abrir-se com "Configurar de novo" em Definições → Modelos.

---

## 4. Seletor de modelo: de lista a intenção

### 4.1 Hoje
- `chat/composer/pickers.ts → openModelPicker`: lista **todos** os modelos de todos os fornecedores ativos, agrupados por fornecedor, com pesquisa. O único metadado mostrado é `reasoning` (em inglês). Não há custo, contexto nem indicação de "local". Aparecem duplicados (dois "GPT-4.1"), versões datadas e nomes opacos (`ux-06`).
- A barra mostra o **nome técnico** (`claude-sonnet-5-5`) e, à esquerda, um segundo controlo de "inteligência" (Rápido / Pensar…).
- Há já um **router "Auto"** (`settings/providers.ts → autoModelCard`, comandos `chat_router_models` / `chat_set_router_models`) que escolhe entre um modelo rápido e um forte. É a base para os níveis.

### 4.2 Proposta (wireframe 03)

| Nível | Promessa (texto ao utilizador) | Regra de mapeamento automático | Nível de raciocínio implícito |
|---|---|---|---|
| **Rápido** | "Perguntas simples, respostas curtas, traduções." | Modelo mais barato com ferramentas do serviço preferido (ex.: Mistral Small, GPT-5 mini, Haiku) | `fast` |
| **Equilibrado** *(recomendado)* | "O melhor para o dia a dia: escrever, resumir, explicar." | Modelo topo de gama sem raciocínio, ou com raciocínio baixo | `low` |
| **Inteligente** | "Problemas difíceis, código, análise. Mais lento e caro." + interruptor "Pensar com mais tempo" | Modelo com `reasoning: true` mais capaz | `think` / `deep` |
| *Privado (no computador)* (interruptor) | "Nada sai deste computador. Funciona sem internet." | Troca os três perfis para modelos locais: os do relatório 05 (neste PC, Qwen3.5-4B, Qwen3.5-9B e Gemma 4 26B-A4B) no `llama-server` incluído, ou um servidor local | conforme o modelo |
| *Escolher por mim* (interruptor) | "Perguntas simples vão para Rápido, as difíceis para Inteligente." | O Decisor (relatório 05 §4.5); hoje, o router Auto existente (fast = Rápido, strong = Inteligente) | automático |

No gateway deste projeto, o mapeamento por omissão é Rápido = Haiku 5.5, Equilibrado = Sonnet 5.5 e Inteligente = Opus 5.5. O Fable 5.2 só aparece em "Ver todos os modelos".

- O **nível de raciocínio deixa de ser um controlo separado**: fica implícito no perfil, com o interruptor "Pensar com mais tempo" dentro de "Inteligente".
- Cada nível mostra, em letra pequena, o modelo que usa ("ex.: Mistral Medium"), por transparência.
- **"Ver todos os modelos ›"** (só no modo avançado) abre a vista de utilizador avançado: pesquisa, filtros (Raciocínio · Visão · Ferramentas · No computador · Grátis), colunas Fornecedor / Contexto / Custo / Nível, favoritos, versões antigas recolhidas, e "Os níveis usam…" com o botão **Alterar** (a mesma informação que Definições → Modelos → "Que modelo usa cada nível").
- "Comparar modelos" e "Gerir serviços e chaves" ficam no rodapé desta vista.
- Num agente ou projeto, o nível é herdado e mostrado ("Equilibrado · definido pelo projeto").

```mermaid
flowchart LR
  U[Utilizador clica<br/>“Equilibrado ▾”] --> T{Escolhe}
  T -->|"Rápido · Equilibrado · Inteligente<br/>na cloud ou Privado"| R[Resolver perfil → modelo<br/>mapa em prefs + backend]
  T -->|Escolher por mim| AU[Decisor<br/>hoje: router Auto, chat_router_models]
  T -->|Ver todos os modelos| ALL[Lista completa<br/>filtros + custo + contexto]
  ALL -->|Escolher modelo| PIN[Modelo fixo nesta conversa<br/>chip mostra o nome do modelo]
  ALL -->|Alterar mapeamento| MAP[Perfil → modelo<br/>= Definições → Modelo]
  R --> SEND[Enviar com modelo + nível de raciocínio]
  AU --> SEND
  PIN --> SEND
```

Implementação: os metadados necessários (`reasoning`, `tools`, `contextWindow`, `vendor`, `providerLabel`) já vêm em `core/generated/ipc.ts`. Falta o **custo** (tabela de preços por fornecedor) e um campo `tier` sugerido por heurística no backend (`src-tauri/src/chat/models/`).

---

## 5. Wireframes

Os ficheiros SVG fonte estão ao lado de cada PNG em `images/`.

### 5.1 Ecrã inicial (Chat, modo simples)
**Nota.** Os seis wireframes foram redesenhados de acordo com a [visão canónica](VISAO-CANONICA.md). Seguem os perfis Rápido · Equilibrado · Inteligente com o interruptor "Privado (no computador)", o Básico com 4 secções, o modo simples com Chat, Projetos e Agentes, "Novo chat", "tu" e as abas do projeto. A coluna "Hoje" do wireframe 02 mostra de propósito os termos atuais ("Conectores", "Você").

![Wireframe 01: ecrã inicial](images/wire-01-ecra-inicial.png)
SVG: [`images/wire-01-ecra-inicial.svg`](images/wire-01-ecra-inicial.svg)

### 5.2 Barra lateral: hoje vs. proposta
![Wireframe 02: navegação](images/wire-02-navegacao.png)
SVG: [`images/wire-02-navegacao.svg`](images/wire-02-navegacao.svg)

### 5.3 Seletor de modelo por intenção + "Ver todos os modelos"
![Wireframe 03: seletor de modelo](images/wire-03-seletor-modelo.png)
SVG: [`images/wire-03-seletor-modelo.svg`](images/wire-03-seletor-modelo.svg)

### 5.4 Definições: Básico vs. Avançado
![Wireframe 04: definições](images/wire-04-definicoes-basico-avancado.png)
SVG: [`images/wire-04-definicoes-basico-avancado.svg`](images/wire-04-definicoes-basico-avancado.svg)

### 5.5 Boas-vindas (primeira utilização)
![Wireframe 05: boas-vindas](images/wire-05-boas-vindas.png)
SVG: [`images/wire-05-boas-vindas.svg`](images/wire-05-boas-vindas.svg)

### 5.6 Projeto com conhecimento partilhado
![Wireframe 06: projeto](images/wire-06-projeto-conhecimento.png)
SVG: [`images/wire-06-projeto-conhecimento.svg`](images/wire-06-projeto-conhecimento.svg)

### 5.7 Evidência do estado atual (capturas da sessão de testes)
| Captura | O que mostra |
|---|---|
| [`images/ux-01-home-novo-chat.png`](images/ux-01-home-novo-chat.png) | Barra lateral atual; "Novo Chat"; "Pré-visualizar"; "Você / OpenAI" com um modelo Claude; título de conversa em inglês |
| [`images/ux-02-menu-anexos.png`](images/ux-02-menu-anexos.png) | Menu + com 15 entradas e submenus; texto de fundo visível através do menu |
| [`images/ux-04-menu-modo-auto.png`](images/ux-04-menu-modo-auto.png) | Menu Modo no Chat; "Auto" e "Accept edits" por traduzir; transparência |
| [`images/ux-06-menu-modelo.png`](images/ux-06-menu-modelo.png) | Seletor de modelos: duplicados, versões datadas, `reasoning`, ID técnico na barra |
| [`images/ux-17-agente-rascunho.png`](images/ux-17-agente-rascunho.png) | "Os teus agentes" (tu) vs. resto formal; modelos de agentes em inglês; diálogo translúcido |
| [`images/ux-25-projeto-pagina.png`](images/ux-25-projeto-pagina.png) | "Página" de projeto = ecrã inicial com o título "New chat in …" por traduzir; sem ficheiros, instruções nem memória visíveis |

---

## 6. Lista de alterações priorizada

### 6.1 Ganhos rápidos (≤ 1–2 dias cada)

| # | Alteração | Ficheiros |
|---|---|---|
| Q1 | **Menus e diálogos opacos** por omissão (material "sólido" no Linux, ou opacidade ≥ 96 % sem `backdrop-filter`) | `webview/pages/app/theme/appearance.ts` (`storedMaterial`), `webview/styles/app/ui/frosted-panels-see.css`, `webview/static/styles/glass.css` |
| Q2 | **Esconder a pílula de modo no Chat** (só em Código e Agentes) | `webview/pages/app/chat/composer/composer.ts` (`renderBar`) |
| Q3 | **Traduzir o que escapa:** tirar `name` de `CODE_PROPS` ou mudar `MODES` para `label`; etiqueta `reasoning`; tooltips do tema; regenerar o catálogo | `scripts/ui-strings.mjs`, `webview/pages/app/chat/composer/composer.ts`, `webview/pages/app/chat/composer/pickers.ts`, `webview/pages/app/shell/footer.ts`, `src-tauri/i18n/*.json` |
| Q4 | **Revisão terminológica pt-PT:** "chat" como termo único, tratamento por "tu" em toda a interface, "Beta", "Tarefas agendadas", "Pensar a fundo", "Criar rascunho", "Eu" | `src-tauri/i18n/pt.json` (e glossário em `scripts/translate_ui.py`) |
| Q5 | Maiúscula só inicial: "New chat", "New session" | `webview/pages/app/shell/sidebar.ts`, `src-tauri/i18n/*.json` |
| Q6 | **Contraste do texto atenuado no tema claro** `#85817a → #6b675f` | `webview/static/styles/tokens.css` |
| Q7 | Rodapé: nome + gasto do mês em vez do fornecedor | `webview/pages/app/shell/footer.ts` |
| Q8 | Seletor de modelo: remover duplicados e esconder versões datadas sob "versões antigas"; mostrar o **nome legível** do modelo na barra | `webview/pages/app/chat/composer/pickers.ts`, `webview/pages/app/chat/composer/composer.ts`, `src-tauri/src/chat/models/` |
| Q9 | Ecrã sem modelos: substituir "Adicione uma chave de API ou um servidor local…" por "Escolhe um serviço para começar" + botão | `webview/pages/app/chat/home-view.ts` |
| Q10 | Reduzir as sugestões iniciais a 4 tarefas do dia a dia; tirar "Descobrir mais" | `webview/pages/app/chat/home-view.ts` (`SUGGESTIONS`) |
| Q11 | Títulos de conversa gerados na língua da interface | `src-tauri/src/chat/` (prompt de título), `webview/pages/app/core/i18n.ts` (expor a língua) |
| Q12 | Tirar "Aplicações (Pré-visualizar)" da navegação principal (passa para o submenu) | `webview/pages/app/shell/sidebar.ts` |
| Q13 | Limpar o catálogo: excluir classes CSS, chaves de `localStorage`, código e media queries | `scripts/ui-strings.mjs`, `src-tauri/i18n/catalog.json` |
| Q14 | Atualizar as capturas de `docs/screenshots/` (ainda dizem "Lumo" e usam roxo) | `docs/screenshots/*.png`, `scripts/screenshot-pages.mjs` |

### 6.2 Médio prazo (1–2 semanas cada)

| # | Alteração | Ficheiros |
|---|---|---|
| M1 | **Seletor por perfis de modelo** (Rápido/Equilibrado/Inteligente, mais o interruptor Privado) que funde modelo + nível de raciocínio, com "Ver todos os modelos" | `webview/pages/app/chat/composer/pickers.ts`, `webview/pages/app/chat/composer/composer.ts` (`SPEED_NAMES`, `renderBar`), `webview/pages/app/core/state.ts`, `webview/pages/app/core/models.ts`, `webview/pages/app/core/prefs.ts`, `webview/pages/app/settings/providers.ts` (`autoModelCard` → mapa de níveis), `src-tauri/src/chat/models/` (campo `tier`, preços), `webview/styles/app/ui/mode-menu-claude.css`, `webview/styles/app/chat/composer.css` |
| M2 | **Definições Básico/Avançado:** novas secções, interruptor global, cartões recolhidos, pesquisa que abre o avançado | `webview/pages/app/settings/index.ts` (`SECTIONS`, `SETTINGS_INDEX`), `general.ts`, `providers.ts`, `models.ts`, `permissions.ts`, `tools.ts`, `profile.ts`, `audio.ts`, `appearance.ts`, `row.ts`, `webview/pages/app/core/prefs.ts`, `webview/styles/app/settings/settings.css` |
| M3 | **Modo simples/avançado global**, aplicado ao menu +, ao cabeçalho da conversa, às ações por resposta e ao menu ⋯ | `webview/pages/app/chat/composer/plus-menu.ts`, `webview/pages/app/chat/chat-view.ts`, `webview/pages/app/chat/turn-actions.ts`, `webview/pages/app/chat/conversation-menu.ts`, `webview/pages/app/core/prefs.ts` |
| M4 | **Assistente de boas-vindas** (4 passos) | novo `webview/pages/app/pages/welcome.ts`, `webview/pages/app/shell/main.ts` (arranque), `webview/pages/app/settings/providers.ts` (validação de chave), `webview/pages/app/settings/models.ts` (`localModelsCard` → transferência), `webview/styles/app/pages/` (nova folha), `src-tauri/i18n/*` |
| M5 | **Hub Ligações**: juntar conectores, calendários, pesquisa na web, mensageiros e "Personalizada" (MCP/OpenAPI/API local) | `webview/pages/app/pages/connectors.ts`, `webview/shared/connector-catalog.json`, `webview/pages/app/pages/email-setup.ts`, `webview/pages/app/settings/permissions.ts` (`mcpCard`, `calendarCard`, `openApiCard`), `webview/pages/app/settings/integrations.ts`, `webview/pages/app/settings/models.ts` (`searchCard`), `webview/pages/app/core/state.ts` (`Page`) |
| M6 | Editor de agente com Básico/Avançado; modelos de agente traduzidos | `webview/pages/app/pages/agents.ts`, `webview/pages/app/pages/agent-market.ts`, `src-tauri/src/chat/automation/agents/templates.rs` |
| M7 | i18n sem concatenação (frases inteiras com `{0}`) e regra no linter | `webview/pages/app/core/clock.ts`, `webview/pages/app/chat/home-view.ts`, `scripts/check-i18n.mjs` |
| M8 | Tipografia: substituir os 58 `font-size` em px por tokens; alvos ≥ 32 px; `role="menu"`/`menuitem` e `aria-label` nos ícones | `webview/styles/app/**/*.css`, `webview/pages/app/ui/overlay.ts`, `webview/pages/app/ui/ui.ts` (`iconButton`) |

### 6.3 Grande (épicos, 3+ semanas)

| # | Alteração | Ficheiros |
|---|---|---|
| L1 | **Navegação por pilares** (Chat · Projetos · Código · Agentes; Ligações e Definições no fundo; Biblioteca recolhida). Acaba o `state.mode` como "modo de barra" e o submenu Contexto | `webview/pages/app/shell/sidebar.ts`, `nav.ts`, `chat-list.ts`, `projects.ts`, `footer.ts`, `search.ts` (ações "Switch to…"), `main.ts`, `webview/pages/app/core/state.ts`, `webview/styles/app/shell/sidebar.css` |
| L2 | **Página de projeto** com conhecimento partilhado (instruções, ficheiros, memória do projeto, ligações, agentes) no lugar do diálogo "Definições do projeto" | `webview/pages/app/shell/projects.ts` (`editProject` → página), nova `webview/pages/app/pages/project.ts`, `webview/pages/app/shell/main.ts`, `webview/pages/app/core/state.ts`, backend de projetos/biblioteca em `src-tauri/src/chat/` |
| L3 | **Conhecimento unificado** (Conhecimento + Bibliotecas + Recursos + Instruções → uma página com filtros e âmbito "tudo / este projeto") | `webview/pages/app/pages/knowledge.ts`, `libraries.ts`, `instructions.ts`, `webview/pages/app/canvas/outputs.ts` (`ResourcesPage`), `webview/pages/app/chat/composer/plus-menu.ts`, `webview/styles/app/pages/knowledge-pages.css` |
| L4 | **Código como espaço próprio** (repositórios e tarefas, pílula de modo, ficheiros/terminal/alterações, ACP, importar sessões) | `webview/pages/app/chat/home-view.ts`, `chat-view.ts`, `changes.ts`, `terminal.ts`, `devsite.ts`, `webview/pages/app/settings/models.ts` (`acpCard`), `webview/pages/app/settings/profile.ts` (`importCodingSessions`) |
| L5 | **Sistema de design documentado**: tokens de sistema vs. componente, inventário de componentes, guia de tom pt-PT e glossário partilhado pelos 5 idiomas | `webview/static/styles/tokens.css`, `webview/styles/app/ui/design-system-components.css`, `webview/pages/app/ui/ui.ts`, `scripts/translate_ui.py`, novo `docs/design-system.md` |

### 6.4 Sequência recomendada

**Correspondência com o roteiro único**

| Neste relatório | Fase do roteiro único |
|---|---|
| Q1 a Q6, Q13 (opacidade, modo no Chat, traduções, terminologia, contraste, catálogo) | R0 |
| Q7 a Q12, Q14 | R2 (entram em R0 se houver tempo) |
| M1 Seletor por perfis | R2 (interface) e R5 (perfis automáticos por hardware e Decisor) |
| M2, M3, M4, M5 e L1 | R2 |
| M6 Editor de agente | R6 |
| M7, M8 e L5 (i18n, tipografia, sistema de design) | R2, e o que sobrar em R8 |
| L2 Página de projeto | R4 |
| L3 Conhecimento unificado (Biblioteca) | R2 (Biblioteca) e R4 (âmbito "este projeto") |
| L4 Código como espaço próprio | R3 |

O calendário abaixo é o deste relatório e só fixa a ordem entre as suas alterações. As datas e durações do roteiro único estão no [relatório principal](00-relatorio-principal.md) §11.

```mermaid
gantt
  dateFormat  YYYY-MM-DD
  title Sequência sugerida
  section Ganhos rápidos
  Q1–Q14 (legibilidade, i18n, rótulos)     :q, 2027-01-04, 10d
  section Médio
  M1 Seletor por níveis                     :m1, after q, 10d
  M4 Boas-vindas                            :m4, after m1, 8d
  M2 Definições Básico/Avançado             :m2, after q, 12d
  M3 Modo simples/avançado                  :m3, after m2, 6d
  M5 Hub Ligações                           :m5, after m2, 10d
  section Grande
  L1 Navegação por pilares                  :l1, after m3, 15d
  L2 Página de projeto                      :l2, after l1, 15d
  L3 Conhecimento unificado                 :l3, after l2, 15d
```

A ordem importa: **M1 antes de M4**, porque as boas-vindas usam os níveis, e **M2/M3 antes de L1**, porque a nova barra depende do interruptor simples/avançado.

---

*Limitações:* as contagens vêm do código e não de telemetria de uso. Os nomes de modelos nos wireframes são exemplos. As capturas `ux-*` pertencem a outra sessão de testes e podem mudar. Este relatório não alterou código nem fez commits.
