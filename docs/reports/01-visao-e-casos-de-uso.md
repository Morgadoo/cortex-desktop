# 01 — Visão do produto, personas e casos de uso

**Data:** 16/12/2026 · Parte do [relatório principal](00-relatorio-principal.md) · Segue a [visão canónica](VISAO-CANONICA.md)

Este relatório descreve **quem** usa o Cortex e **como**. Para cada persona há uma jornada típica, as falhas que essa jornada encontra hoje (observadas nos testes ao vivo do [relatório 03](03-ux-testes-e-casos-de-uso.md) ou lidas no código, [relatório 02](02-arquitetura-e-funcionalidades.md)) e como fica com as propostas dos relatórios 04–08.

---

## 1. Princípios de produto

1. **Começa simples, cresce contigo.** O primeiro ecrã é um chat. O poder aparece quando é pedido: modo avançado, "Mais…", `/` e Ctrl+K.
2. **Fala a língua das pessoas.** Diz "Rápido / Equilibrado / Inteligente" em vez de `claude-sonnet-5-5`, "Ligar o email" em vez de "Servidor MCP" e "Pede-me antes de apagar" em vez de "Approval policy".
3. **Uma ideia, um sítio.** Os conectores vivem em **Ligações**, o conhecimento vive no **projeto** ou na **Biblioteca** e os agendamentos vivem **dentro do agente**.
4. **Nunca prometer o que não se faz.** Se um agente precisa de email, o assistente de criação mostra o botão **Ligar email** nesse momento.
5. **Ver o que o agente está a fazer.** Mostra o estado (a ouvir, a pensar, a agir, à tua espera), o ecrã do agente ao vivo e um diff antes de aceitar.
6. **Tu mandas.** O rato do utilizador tem prioridade. As ações irreversíveis fazem uma pausa para rever. Tudo fica no teu computador por defeito.

---

## 2. Personas

| Persona | Quem é | O que quer | O que o assusta |
|---|---|---|---|
| **Ana, estudante** | 21 anos, portátil de 16 GB, sem conhecimentos técnicos | Resumos, explicações, ajuda a estudar, por voz no autocarro | Ecrãs cheios de opções em inglês |
| **Rui, dono de uma loja** | 45 anos, usa email, calendário e folhas de cálculo | Um assistente que leia os emails de manhã, responda a clientes e trate de encomendas | Configurar IMAP, chaves de API, "tokens" |
| **Marta, investigadora** | Trabalha um tema durante meses, com muitos PDFs | Um projeto onde todos os chats sabem o que já se decidiu, com fontes | Respostas que contradizem decisões anteriores |
| **Tiago, programador (power user)** | Vários repositórios, CI, PRs, modelos locais e cloud | Vários agentes a trabalhar em paralelo em PRs diferentes; controlo fino | Perder trabalho, agentes a mexer onde não devem, lentidão |
| **Sofia, analista de operações** | Tarefas repetitivas em sites e apps web | Agentes que naveguem e preencham formulários sozinhos, numa máquina à parte | O agente a usar o seu próprio ecrã ou as suas passwords |

---

## 3. Jornadas: hoje vs. proposta

### 3.1 Ana: estudar com chat e voz

| Passo | Hoje | Proposta |
|---|---|---|
| 1.ª abertura | Ecrã inicial com 3 separadores, Aplicações "Pré-visualizar", Contexto, Agendado ([ux-01](images/ux-01-home-novo-chat.png)) | Assistente de boas-vindas: "Na cloud ou no teu computador?" → escolhe o perfil ([wire-05](images/wire-05-boas-vindas.png)). A barra lateral mostra só Chat, Projetos e Agentes; Código aparece se ela disser "sou programador" |
| Pergunta | Funciona bem e responde depressa ([ux-08](images/ux-08-chat-resposta-estudante.png)) | Igual, mas sem contador de tokens nem modo "Auto/Accept edits" à vista |
| Escolher modelo | Lista técnica com IDs e duplicados ([ux-06](images/ux-06-menu-modelo.png)) | Rápido · Equilibrado · Inteligente, com o interruptor "Privado (no computador)" |
| Voz | Clica na orbe → 1,3 s de silêncio → espera 4–15 s → ouve; não pode interromper | Fala → ouve uma resposta em menos de 1 s → interrompe com a voz quando quiser |

**O que falha hoje:** excesso de escolhas técnicas e voz lenta. **Prioridade:** modo simples ([04](04-design-e-simplificacao.md)) e voz em camadas ([06](06-voz-e-agente-de-voz.md)).

### 3.2 Rui: um agente para os emails da loja

```mermaid
journey
    title Rui cria um agente para o email (hoje)
    section Criar
      Escreve "lê os meus emails todas as manhãs": 5: Rui
      Rascunho do agente bem escrito: 4: Rui
      Formulário com ~20 campos: 2: Rui
    section Ligar
      Não há botão para ligar email no agente: 1: Rui
      O modelo diz "liga uma ferramenta de email": 1: Rui
      Conector Email abre em Proton Bridge com IMAP manual: 1: Rui
    section Agendar
      Agendamento é outra página: 2: Rui
```

**Proposta: o assistente em 3 passos** ([03](03-ux-testes-e-casos-de-uso.md) §6):
1. "O que deve fazer?"
2. "Precisa de acesso a…", com cartões **Email · Calendário · Web · Ficheiros** e um botão **Ligar** em cada.
3. "Quando?", com as opções Só quando eu pedir / Todos os dias às 8h / Todas as semanas.

O email deteta o fornecedor a partir do endereço (Gmail, Outlook, Proton Bridge, IMAP genérico). Antes de enviar uma resposta a um cliente, o agente pausa para revisão.

### 3.3 Marta: um projeto de investigação

| Passo | Hoje | Proposta |
|---|---|---|
| Criar projeto | Funciona; a partilha entre chats vem **desligada** e está escondida em "⋯" ([ux-28](images/ux-28-projeto-definicoes.png)) | Partilha ligada por defeito |
| Decisão no chat 1 | "Ficamos em Alfama" | O registo de decisões propõe: *"Decisão: alojamento em Alfama"* → Marta aceita |
| Chat 2 | O resumo de 400 caracteres perdeu a decisão e o assistente respondeu o contrário ([ux-30](images/ux-30-projeto-contexto-partilhado.png)) | O chat 2 vê o caderno e as decisões aceites, e cita "decidido no chat 1" |
| Ver tudo | Página do projeto com "New chat in…" em inglês ([ux-25](images/ux-25-projeto-pagina.png)) | Página do projeto com abas Caderno · Decisões · Ficheiros · Chats · Memórias ([wire-06](images/wire-06-projeto-conhecimento.png)) |

### 3.4 Tiago: três PRs em paralelo no mesmo repositório

```mermaid
stateDiagram-v2
    [*] --> Nova: "Adicionar exportação CSV"
    Nova --> A_trabalhar: cria worktree + branch cortex/csv-export e corre o setup (npm ci, copia .env)
    A_trabalhar --> Precisa_de_ti: pergunta / aprovação
    Precisa_de_ti --> A_trabalhar
    A_trabalhar --> Para_rever: testes passam
    Para_rever --> A_trabalhar: comentários por linha
    Para_rever --> PR_aberto: abrir PR (gh)
    PR_aberto --> Fundida: CI verde + merge
    Fundida --> [*]: limpa worktree (com snapshot)
```

| Hoje | Proposta |
|---|---|
| A caixa "In a new worktree" cria `../repo-slug` ([ux-10](images/ux-10-codigo-inicio.png)) e mais nada | O repositório é uma vista com um quadro de tarefas e badges de estado |
| O painel Alterações só mostra o que está por commitar ([ux-13](images/ux-13-codigo-painel-alteracoes.png)) | Diff do branch inteiro em relação à base e comentários por linha que voltam ao agente |
| Cada worktree fica com acesso global permanente ([ux-33](images/ux-33-definicoes-permissoes.png)) | Permissões por tarefa, retiradas quando a tarefa termina |
| O `bash` corre no anfitrião | O `bash` da tarefa corre no worktree, opcionalmente num contentor Podman (a mesma tecnologia das máquinas dos agentes) |
| Sem pontos de restauro | Pontos de restauro em `refs/cortex/…` e "voltar a antes deste passo" |

Detalhes em [08](08-codigo-e-projetos.md) §5.

### 3.5 Sofia: um agente que trabalha num site por ela

| Hoje | Proposta |
|---|---|
| O computer use controla o **ecrã real** da Sofia; ela não pode trabalhar ao mesmo tempo | O agente tem a **sua máquina** (contentor Podman com Xvnc e Chromium) |
| O browser é o Chrome dela, com um perfil por agente | Browser isolado; credenciais entregues por um intermediário, nunca em texto |
| Sem vista do que o agente faz | Ecrã ao vivo no painel lateral, botão **Assumir controlo** e replay da sessão |
| Captura → espera 700 ms → age | Frames em contínuo, espera que o ecrã estabilize e marca onde vai clicar (como no Skydive) |

Detalhes em [07](07-agentes-computer-use-e-conectores.md) §6.

---

## 4. Casos de uso transversais

| # | Caso de uso | Pilar | O que exige |
|---|---|---|---|
| 1 | "Resume este PDF e guarda os pontos-chave no projeto" | Projetos | Caderno do projeto e extração com o Decisor |
| 2 | "Todas as segundas, vê os preços dos concorrentes e faz uma tabela" | Agentes | Máquina do agente, agendamento no agente, folha de cálculo |
| 3 | "Corrige o issue #42 e abre um PR" | Código | Tarefa com worktree, Git/GitHub como Ligação, CI no PR |
| 4 | "Enquanto conduzo, lê-me os emails importantes e responde ao João que sim" | Voz + Agentes | Voz em camadas e confirmação falada antes de enviar |
| 5 | "Usa só modelos no meu computador para este projeto" | Projetos + Modelos | Interruptor "Privado (no computador)" por projeto e o Decisor a bloquear a cloud |
| 6 | "Compara 3 abordagens a esta funcionalidade" | Código | N variantes em worktrees paralelos e comparação de diffs |
| 7 | "Liga o meu Home Assistant e apaga as luzes quando eu disser boa noite" | Ligações + Voz | Ligação Home Assistant e palavra de ativação |
| 8 | "Arranja uma VM com Python e corre esta análise" | Agentes | Ligação Podman/Docker com uma imagem de dados |
| 9 | Rui: "Pega na folha das vendas e faz-me uma apresentação para o banco" | Chat + Artefactos | Folha e Apresentação como artefactos com versões; transformação com "derivado de"; "Descarregar PowerPoint" ([relatório 09](09-artefactos.md)) |
| 10 | Tiago: "Faz um suporte para o router e abre-o no fatiador" | Chat ou Código + Artefactos | Artefacto 3D e CAD (OpenSCAD), verificação da malha, exportação 3MF e "Abrir no fatiador" ([relatório 09](09-artefactos.md), secção 8) |
| 11 | Marta: "Usa as fontes que a minha colega já validou sobre o Regulamento da IA" | Projetos + Biblioteca | Hub de equipa: fontes validadas com cópia guardada, aviso de descoberta e "Usar neste chat" ([relatório 10](10-hub-de-dados-e-conhecimento-partilhado.md)) |
| 12 | Sofia: "Vai buscar os preços dos combustíveis todos os dias e avisa-me se a origem mudar" | Agentes + Biblioteca | Receita de dados com teste e agenda, conjunto de dados atualizado por um Agente ([relatório 10](10-hub-de-dados-e-conhecimento-partilhado.md), secção 4.7) |

---

## 5. Onde os utilizadores vão falhar: mapa de riscos

```mermaid
quadrantChart
    title Impacto vs. esforço das correções
    x-axis "Pouco esforço" --> "Muito esforço"
    y-axis "Pouco impacto" --> "Muito impacto"
    quadrant-1 "Planear"
    quadrant-2 "Fazer já"
    quadrant-3 "Talvez"
    quadrant-4 "Evitar"
    "Opacidade dos menus": [0.1, 0.8]
    "Traduções em falta": [0.2, 0.6]
    "Esconder tokens e Depuração": [0.15, 0.5]
    "Trocar tts-1": [0.15, 0.7]
    "Ctrl+L global": [0.1, 0.4]
    "Modo simples e avançado": [0.45, 0.9]
    "Assistente de agente em 3 passos": [0.4, 0.85]
    "Caderno do projeto": [0.55, 0.75]
    "Tarefas com worktree": [0.65, 0.9]
    "Voz em camadas": [0.75, 0.7]
    "Máquina por agente": [0.8, 0.85]
    "Emagrecer o código": [0.6, 0.4]
```

---

## 6. Métricas de sucesso propostas

| Métrica | Hoje (estimado) | Objetivo |
|---|---|---|
| Controlos visíveis num ecrã novo | ~20 na barra lateral, 15 no `+` (10 com submenu) | ≤ 8 e ≤ 4 |
| Definições visíveis em modo simples | ~60 | ~15, em 4 secções (Perfil, Aparência, Modelo, Privacidade e permissões) |
| Tempo até à primeira palavra na voz | 4–15 s | < 0,8 s |
| Criar um agente de email funcional | Impossível sem configurar IMAP à mão | < 2 min, 3 passos |
| Tarefas de código em paralelo sem conflito | 1, na prática | 3 ou mais, com limpeza automática |
| Decisões do projeto respeitadas noutro chat | Falhou no teste | Respeitadas e citadas |
| Texto em inglês na interface pt-PT | Dezenas de casos | 0 |
