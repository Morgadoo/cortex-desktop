# Agentes mais capazes: releitura da visão e roteiro depois da versão pessoal 1

**18 de dezembro de 2026** · Proposta, só documentação. Serve [`goal.md`](../goal.md) e o [plano](plano-de-implementacao.md) (pacotes **R13.1–R13.12**). Tudo aqui vem **depois da [versão pessoal 1](versao-pessoal-1.md)**; a v1 não muda. As extensões têm documento próprio: [`extensoes.md`](extensoes.md).

**Decisões que este documento respeita:**
- pessoal primeiro, servidor depois (17/12);
- simples para uma pessoa normal, o resto nas opções avançadas (DECISOES §F);
- na dúvida, um defeito e uma definição;
- dentro da app desenha-se e mede-se com Sonnet, Haiku e modelos mais baratos ou locais (Opus só em ensaios de dogfood, Fable nunca);
- sem migrações de dados antes da v1.

---

## Resumo

1. **A visão está certa no essencial**: uma app local, quatro pilares, simples por defeito. Cerca de 115 das 192 linhas do plano estão feitas. O que falta para "agentes capazes" não são pilares novos: é **o arnês, a memória, a verificação e a medição**.
2. **O primeiro teste do Cortex a construir o Cortex** (dogfood 1, 18/12) mostrou o problema: com um modelo forte o resultado foi bom; com um modelo local médio, nada utilizável; e a maior parte do tempo foi para preparar e aprovar, não para trabalhar. A R3.19 corrige isto no pilar Código. O passo seguinte é levar o mesmo ao Chat, aos Agentes e às rotinas.
3. **Ordem proposta** (valor para uma pessoa normal a dividir pelo esforço), depois de uma base de medição (R13.1–R13.3):
   1. arnês para modelos baratos e locais em toda a app (R13.4);
   2. verificar antes de dizer "feito" (R13.7);
   3. memória que escala (R13.5);
   4. aprender com as correções (R13.6);
   5. o Hoje proativo (R13.10);
   6. encaminhamento local ↔ cloud por passo (R13.9);
   7. planear uma vez e trabalhar em Auto (R13.8);
   8. Ligações que agem (R8.14 e seguintes) com os widgets W1/W2.
   Depois: navegador do agente sem Podman (R13.11), subagentes que escrevem no seu worktree (R13.12), extensões (X1–X8), voz simples (R7 reduzida) e, por fim e opcional, o servidor.
4. **O que proponho mudar na visão** (secção 2): os nomes dos modelos saem do cânone; o pilar Agentes deixa de assentar na máquina por defeito; a voz em contínuo deixa de ser promessa da app; a R12 (grafo do Hub) sai do roteiro até a R9 provar valor; a hierarquia de organização sai; "o Decisor só acrescenta aprovações" fica, mas as regras do modo Auto alargam-se, como o dono pediu a 18/12.

---

## 1. Releitura da visão contra o que existe

| `goal.md`, ponto | Estado a 18/12 | Leitura crítica |
|---|---|---|
| 1. Quatro pilares, Ligações, Biblioteca | Feito (R2) | Certo. Ainda há três vocabulários na interface (auditoria de 18/12); o `naming-and-ia` tratou a maior parte |
| 2. Simples por defeito | Feito (R2, boas-vindas, Definições Básico/Avançado) | Certo, e é agora o princípio que decide as dúvidas (§F) |
| 3. Projetos que partilham conhecimento | Feito (R4.1–R4.9) | O melhor momento da app segundo a auditoria. Falta ligar um projeto a um repositório (dogfood 1) |
| 4. Código em paralelo | Feito (R3.1–R3.12, R3.17, R3.18); R3.19 em curso | Funciona com modelos fortes. Com locais médios, falha nas ferramentas de ficheiros: é o que a R3.19 corrige |
| 5. Agentes com máquina própria | Primeira versão feita (R6.1–R6.13) | **Prematuro para uma pessoa normal.** Precisa do Podman, que quase ninguém tem no Windows ou no macOS. A auditoria chamou a R6.13 (pontos de restauro) "prematura". O valor diário dos agentes está nas rotinas, nas Ligações e no Hoje |
| 6. Perfis e Decisor | Feito (R5), com o Decisor mudado (R5.11, R5.13) | Os nomes dos modelos do cânone já não batem com o que foi medido |
| 7. Voz que conversa (< 800 ms, interrupção por voz) | Só ditado e "ler em voz alta" (R7.0); R7.1–R7.10 fora da v1 | **Ambicioso demais** para uma pessoa e um computador comum, e sem teste com microfone feito |
| 8. Artefactos com um só esquema | Feito (envelope v1 fixado, 31 tipos) | Certo. Os widgets de resposta não são artefactos (proposta W1) |
| 9. Hub de conhecimento | R9.16 feita; R9–R12 por fazer; R10–R11 em espera | O Hub pessoal (R9) cabe na Biblioteca. O de equipa e o servidor esperam pelo pessoal estável |

**O que a releitura mostra:** o plano foi escrito por pilares e funcionalidades. Faltava-lhe uma linha transversal sobre **a qualidade do próprio agente**: quantos passos dá, quanto custa, se se engana em silêncio, se aprende, como se mede. Os relatórios tocam nisto (08 §3.B memória; 07 avaliações estilo OSWorld; o kernel tem `evals.rs` com `compare` e `ablate`), mas nenhum pacote do plano o trata como trabalho de produto. É isso que a R13 acrescenta.

---

## 2. O que na visão original está errado, desatualizado ou deve sair

| # | O que diz a visão | Porque está errado ou desatualizado | Proposta |
|---|---|---|---|
| V1 | Cânone §3: Decisor = Laya, depois Kev-4B, depois Haiku | Medido (R5.11, R5.13): o Laya acertou ao nível do acaso; o defeito é o modelo de chat local, com "Rápido (vetores)" como opção avançada; o Kev-4B só fala inglês | Tirar os nomes do cânone. O cânone guarda a regra ("um Decisor local por defeito, medido contra um conjunto sem pistas de superfície"); os nomes vão para `modelos-locais-medicoes.md` |
| V2 | Cânone §3: Equilibrado local = Qwen3.5-9B; Inteligente cloud = Opus 5.5 | C4 decidiu Gemma 4 12B; os modelos locais mudam de mês a mês (Qwen3.6 e Qwen4 já saíram); o `local/mistral-5-nano` está no gateway e raciocina | O cânone diz **perfis e classes de hardware**; a tabela modelo-por-hardware (05 §7.2) passa a ser dados da app, revista por medição, não texto canónico. "Inteligente" na cloud = o melhor modelo que o fornecedor da pessoa oferece; nos nossos testes o teto é o Sonnet |
| V3 | `goal.md` ponto 5 e cânone §5: "cada agente trabalha num contentor com ecrã" | Para uma pessoa normal, sem Podman, o pilar Agentes não pode depender disso. A própria C9 já mantém o uso do computador real desligado por defeito | **O agente corre no computador da pessoa, com as Ligações e a caixa de areia, por defeito; a máquina é a opção avançada** para o que precisa de um ecrã. Um navegador do agente sem Podman (R13.11) cobre o caso comum (pesquisar, preencher um formulário) |
| V4 | `goal.md` ponto 7: voz com resposta em menos de um segundo e interrupção por voz | Cinco camadas, 10 pacotes, 6–10 semanas, um teste com microfone que ninguém fez; a placa de 4 GB não leva chat e voz juntos | Separar em **voz simples** (falar e ouvir à vez, com resposta falada frase a frase: R7.1, R7.4, R7.5, R7.9) e **voz em contínuo** (R7.3, R7.6–R7.8), esta só se a simples for usada. O ponto 7 do `goal.md` passa a "Voz para falar com o assistente" |
| V5 | Cânone §6: R12 "Estrutura" (entidades, relações, EuroVoc) | Sem uso pessoal que o peça; a R9.1 ainda nem provou que o Hub pessoal dá valor | Tirar R12 do roteiro ativo (fica escrita, `[ ]`), e só voltar se a R9 passar o critério de paragem |
| V6 | Hierarquia de organização dos agentes (`org.rs`, `reports_to`) | O 02 chamou-lhe "desproporcionada para uso pessoal"; a auditoria viu um título "Organização" vazio na página Agentes | Esconder já (é uma correção de interface) e apagar na R8 se ninguém a usar |
| V7 | 05 §4.5 (d) e regras do kernel: "o Decisor só torna as aprovações mais frequentes"; `promote_tool` pergunta em todos os modos | O dono pediu a 18/12: "no Auto, a maior parte das coisas não precisa de aprovação, senão não é um agente autónomo" | **A regra do Decisor fica** (um classificador não pode tirar uma aprovação que as regras pedem). **O que muda são as regras do modo Auto**: leitura e o que corre na caixa de areia nunca perguntam (a R3.19 já o fez no Código); o que está dentro do âmbito aprovado ao criar um agente ou ao aceitar um plano corre sem cartão; enviar, apagar, pagar e publicar pedem sempre (R13.8) |
| V8 | 11 mecanismos de extensão (02 §4.4) e a A4 a esconder o WASM | Um formato só, para o que a pessoa ou o assistente escrevem | Ver [`extensoes.md`](extensoes.md) §2 |
| V9 | Durações do cânone (§6) | O plano mede 1,4 a 2,3 vezes mais | Corrigir as durações no cânone com os tempos reais de R0–R6 |
| V10 | 08 §3.B: "uma camada pequena injetada, o resto por ferramentas" | O código faz o contrário: todas as memórias vão para o prompt (`grounding/memory.rs`) | Seguir o relatório (R13.5) |

Estas mudanças tocam a visão canónica, que vale acima do plano. Proponho fazê-las numa alteração própria do cânone, **depois da v1**, para não mexer em nomes e textos durante o fecho. Fica a pergunta ao dono Q-A1.

---

## 3. Os itens, por ordem de valor e esforço

Cada item diz: porque ajuda uma pessoa normal, o que já existe, o pacote (com tamanho) e as dependências. Tamanhos: S ≤ 2 dias, M ≤ 1 semana, L ≤ 2 semanas.

### 3.0 A base: medir sempre (R13.1–R13.3)

Não é o que uma pessoa vê, mas é o que torna os outros itens verdadeiros. Sem medição, "o agente ficou melhor" é uma opinião, e o estudo dos arneses mostra que uma técnica pode ganhar num teste e perder noutro (o Oppi no Flint: −2,8 pontos no DeepSWE).

- **Existe:** `chat/automation/evals.rs` (casos com `tools`, `not_tools`, `facts`; `compare` e `ablate`); o modo sem janela `cortex-desktop -p` (só leitura); o modelo simulado das jornadas e2e (`mock_model.py`); o relatório do dogfood 1.
- **R13.1 `eval-suite-code` (M):** `cortex-desktop -p --code <repo> --task-file t.md --test "<cmd>"` cria um worktree temporário, corre um turno de tarefa de código com a caixa de areia e "sim à caixa, não ao resto", e escreve passos, tokens (com cache), custo, tempo, ferramentas falhadas, disparos do detetor de "preso" e o resultado do teste. **15 tarefas do nosso histórico** (commit de partida + pedido + teste que falha antes e passa depois): 4 em Rust, 4 em TypeScript, 3 "encontra e muda" em ficheiros grandes, 2 de traduções, 2 com um serviço ou teste longo. Modelos: claude-haiku-5-5 e `local/mistral-5-nano`, 2 tentativas cada. Depende da R3.19.
- **R13.2 `eval-suite-everyday` (M):** 15 tarefas de uma pessoa normal, com verificação automática: criar tarefas e um lembrete num projeto, uma decisão noutro chat, resumir uma pasta, uma rotina diária que falha e diz porquê, o Privado que não envia, um widget de tempo, um pedido de extensão, encontrar algo numa biblioteca com citação. O `Case` de `evals.rs` ganha uma verificação por comando ou por estado guardado. Corre com o modelo simulado no CI (determinístico) e com Haiku e o local à mão. Depende da R13.1.
- **R13.3 `dogfood-loop` (S):** o dogfood passa a rotina: cada pacote grande acaba com uma ronda R13.1 + R13.2 (antes e depois, como o `ablate`) e, uma vez por semana, um pacote S feito pelo Cortex no seu próprio repositório. As falhas vão para o `track.md` com severidade, e as S1/S2 viram linhas do plano. Opus só nestes ensaios, como hoje. Depende da R13.1.

### 3.1 Um arnês para modelos baratos e locais, em toda a app (R13.4)

- **Porquê:** cada resposta fica mais barata e mais rápida, e os modelos locais passam a ser utilizáveis em mais tarefas. É o que dá mais valor por esforço: o Oppi ganhou até 5,5 pontos sem mudar o ciclo, só com prompt curto, esquemas curtos e erros que falam alto.
- **Existe:** a R3.19 (no ramo `fix/dogfood-fixes-1`) trata o Código: detetor de "preso" (`cortex-kernel/src/stuck.rs`), 200 passos com teto de custo e tempo, comandos só de leitura sem perguntar, edições que recusam o ambíguo e mostram o excerto, leitura por linhas, cache de prompt, prompt curto de código. O ciclo comum (`cortex-kernel/src/agent_loop.rs`) serve chat, agentes, rotinas e o modo sem janela.
- **R13.4 `harness-everywhere` (M):**
  - o detetor de "preso" e o orçamento (passos, custo e tempo, com "Continuar") nos chats, agentes e rotinas, não só no Código;
  - condensar por tamanho absoluto (por exemplo 60k tokens) e não só a 60 % da janela, e condensar à força uma vez quando o fornecedor diz que a janela passou (T7 do estudo);
  - esquemas de ferramentas curtos, com sinónimos de argumentos aceites (T11) e as pastas permitidas ditas uma vez no prompt;
  - erros de ferramentas sempre com a pista seguinte ("0 nomes; 7 ficheiros contêm o texto");
  - ferramentas acrescentadas a meio (`find_tools`) sempre no fim da lista, para não partir a cache.
- **Medir:** R13.2 antes e depois, com o local e o Haiku; o pedido de um "Olá" não sobe.
- **Dep.:** R3.19, R13.1.

### 3.2 Verificar antes de dizer "feito" (R13.7)

- **Porquê:** a confiança. O dogfood 1 viu o modelo escrever "restaurei o plano" quando a edição tinha falhado, e a auditoria viu uma execução falhada mostrada como "a trabalhar". Uma pessoa normal não vai ler o registo: precisa que a app não minta.
- **Existe:** no Código, a R3.19 marca "Edição falhou" e a R3.17 corre os testes no worktree; o `update_plan` mostra o plano; R6.23 diz quando uma rotina falha.
- **R13.7 `verify-before-done` (M):**
  - um agente ou uma rotina declara (ou o assistente propõe ao criar) **o que é ter acabado**: um ficheiro existe e abre, um artefacto tem conteúdo, uma mensagem foi enviada, o número de itens bate;
  - antes do "feito", a app verifica por regra (sem modelo) e, quando não há regra, com uma pergunta curta ao perfil Rápido local ("o resultado responde ao pedido? sim/não e porquê");
  - um "não" volta ao agente uma vez; à segunda, o resultado fica "Terminado com dúvidas" na Atividade, com a frase;
  - numa tarefa de código com `test` definido, correr o teste antes de fechar o turno (T15 do estudo).
- **Dep.:** R13.4, R6.23.

### 3.3 Memória que escala (R13.5)

- **Porquê:** com 20 memórias, mandar todas em cada pedido funciona; com 500, fica caro, lento no local e confuso para o modelo. Uma pessoa que usa a app um ano chega lá.
- **Existe:** `grounding/memory.rs` (todas as memórias no prompt; `remember` e `forget`; página Conhecimento), o caderno do projeto, o registo de decisões com "substituída", os vetores harrier e o reordenador.
- **R13.5 `memory-retrieval` (M):**
  - um núcleo pequeno sempre presente (nome, língua, preferências fixadas pela pessoa, até ~40 linhas);
  - o resto recuperado por vetores para cada pedido (as 8 mais próximas, acima de um limiar), com uma ferramenta `recall` para o modelo procurar mais;
  - cada memória mostra a origem ("de que chat veio isto?") e substitui em vez de apagar, como as decisões;
  - no Privado, os vetores são locais (já são).
- **Formato:** `memories.json` ganha um campo de origem: é a primeira migração deste ficheiro, feita com o passo da V1.2.
- **Dep.:** V1.2, R4.4.

### 3.4 Aprender com as correções (R13.6)

- **Porquê:** a pessoa não devia corrigir a mesma coisa duas vezes. Hoje, aprender está desligado e só existe em segundo plano, como competências tiradas do trabalho (`automation/learning.rs`).
- **Existe:** `learning.rs` (revisão semanal das memórias, competências do trabalho, ambas desligadas); a caixa "Para rever" do projeto; os centróides do Decisor que aprendem com as correções (R5.13).
- **R13.6 `learn-from-corrections` (M):**
  - sinais claros e baratos: a pessoa edita a resposta, recusa um cartão com um motivo, diz "não, prefiro…", desfaz uma ação, ou dispensa uma sugestão do Hoje;
  - cada sinal gera **uma proposta** ("Lembrar: preferes reuniões depois das 10h?"; "Mudar o agente Email: não arquivar newsletters?") na caixa "Para rever", feita pelo modelo local;
  - nada muda sem um clique, e a pessoa pode desligar as propostas;
  - as competências tiradas do trabalho ficam atrás da *feature* `self-improvement` (A4).
- **Dep.:** R13.5.

### 3.5 O Hoje proativo (R13.10)

- **Porquê:** é o ecrã do "agente pessoal que gere os projetos do dia a dia" (decisão de 17/12). Hoje o Hoje mostra o que há; o passo seguinte é **preparar** o que vem a seguir.
- **Existe:** R6.22 e `today-and-privado` (tarefas de hoje e atrasadas, "Amanhã", rotinas, "Precisa de ti"), o calendário em cópia local, o caderno e as decisões dos projetos.
- **R13.10 `today-proactive` (M):**
  - de manhã, em segundo plano e com o modelo local (orçamento fixo), até 3 sugestões com motivo: "A tarefa X está atrasada há 3 dias: mudar para sexta?", "Tens reunião às 15h com a Ana: preparar um resumo do projeto Casa?", "A decisão Y ficou proposta há uma semana";
  - cada sugestão é um cartão Aceitar ou Dispensar;
  - nada é enviado nem marcado sem aceitar;
  - as dispensas alimentam a R13.6.
- Definição avançada "Sugestões no Hoje" (ligada) e "Usar a cloud para as sugestões" (desligada).
- **Dep.:** R6.22, R13.6, R13.9.

### 3.6 Encaminhar entre local e cloud, passo a passo (R13.9)

- **Porquê:** custo e privacidade. A maior parte dos passos de um agente é simples (ler, classificar, resumir) e corre bem num modelo local; os difíceis precisam da cloud. Hoje escolhe-se o perfil por conversa.
- **Existe:** o Decisor com encaminhamento Automático (R5.7), os perfis, o Privado que falha fechado, a classificação dos artefactos que deixa de fora o confidencial (R5.10), e o `local/mistral-5-nano` (raciocina; resposta em `content`, pensamento em `reasoning`).
- **R13.9 `step-routing` (M):**
  - com o perfil "Automático", cada passo de uma rotina ou de um agente vai primeiro para o local quando a classe do passo foi medida como "o local chega" (R13.2 dá a tabela);
  - sobe para Haiku ou Sonnet quando: o detetor de "preso" dispara, a verificação (R13.7) falha, ou a classe foi medida como difícil;
  - nunca sobe com conteúdo marcado confidencial nem com o Privado ligado: aí pára e diz "Este passo precisa de um modelo maior; queres usar a cloud?";
  - a barra da execução (R6.20) mostra "2 passos na cloud, porque…".
- Definição avançada "Subir para a cloud quando o local não chega" (ligada fora do Privado).
- **Dep.:** R13.2, R13.4, R5.7.

### 3.7 Planear uma vez, trabalhar em Auto (R13.8)

- **Porquê:** o pedido do dono de 18/12. Um agente que pede aprovação a cada passo não é autónomo; um que nunca pede é perigoso. O meio-termo: **a pessoa aprova o plano e o âmbito uma vez**, e o agente trabalha dentro dele.
- **Existe:** `update_plan`, os modos (Pergunta / Edita sozinho / Faz tudo), as aprovações com motivo, R6.23 (confiar numa execução sem ver), o registo auditável.
- **R13.8 `plan-then-auto` (M):**
  - para pedidos com vários passos, o agente mostra o plano e o âmbito (que Ligações, que pastas, que anfitriões, quanto pode gastar) num só cartão;
  - aceite, corre em Auto: leitura, caixa de areia e o que está no âmbito não perguntam;
  - enviar, apagar, pagar, publicar e tudo o que sai do âmbito perguntam sempre;
  - "Continuar" retoma quando o orçamento acaba.
- O defeito no Chat continua seguro (auditoria R7); o Auto é escolhido por agente ou por pedido.
- **Dep.:** R13.4, R6.23.

### 3.8 Ligações que agem, e widgets (pacotes que já existem)

- **Porquê:** "marca-me uma reunião", "responde a este email", "mostra-me onde fica" são o dia a dia de uma pessoa normal.
- **Existe:** calendários ICS e contactos `.vcf` só de leitura, email (IMAP/SMTP), feeds RSS, MCP, OpenAPI; os pacotes R8.14 (CalDAV/CardDAV com escrita), R8.17 (Nextcloud), R8.18 (cofre de notas), por fazer; a proposta de widgets W1–W3.
- **Proposta:** não há pacotes novos. Depois da v1, a ordem da R8b fica: **W1 → W2 → R8.14 → R8.18 → R8.17**. São estes que uma pessoa normal sente. A R8.15 (SSH), a R8.16 (bases de dados) e a R8.19 (Matrix) ficam para quem as pedir.

### 3.9 Navegador do agente sem Podman (R13.11)

- **Porquê:** pesquisar e preencher formulários é o caso mais comum de "computer use", e no Windows e no macOS uma pessoa normal não tem Podman.
- **Existe:** a máquina do agente (R6.1–R6.13) com Chromium, ecrã ao vivo e lista de domínios por proxy (R6.12); o conector `browser`; o ecrã tratado como fonte não confiável (R6.4).
- **R13.11 `agent-browser-local` (L):**
  - um Chromium sem janela gerido pela app, com perfil próprio e vazio, ligado por CDP;
  - a mesma lista de domínios por proxy da R6.12, vazia no início;
  - o mesmo ecrã ao vivo e "Assumir controlo";
  - nunca o perfil do browser da pessoa (sem as sessões dela).
- Antes de construir, um ensaio curto (S, dentro do pacote) compara com o Cua (C7).
- **Dep.:** R6.12, R13.4.

### 3.10 Mais do que um agente ao mesmo tempo (R13.12)

- **O que o cânone limita:**
  - os subagentes do chat são trabalhadores só de leitura: até 5, 8 passos cada, relatório de 6 000 caracteres, sem perguntar nem delegar (`turn/subagents.rs`, 08 §2.2);
  - há no máximo 2 máquinas ativas (C11);
  - a hierarquia e as mensagens entre agentes foram julgadas grandes demais para uso pessoal (02).
- **Proposta, dentro desses limites:**
  - **R13.12 `parallel-code-variants` (M):** as "N variantes" da R3.10 passam a N tarefas de código lançadas de uma vez sobre o mesmo pedido, cada uma no seu worktree, comparadas na revisão. Escrevem, mas só no seu worktree. É o caso em que o paralelo dá valor medido (o dogfood correu duas tentativas lado a lado sem conflitos).
  - Os subagentes do chat ficam como estão.
  - **Não** se propõem equipas de agentes, mensagens entre agentes, nem "gestor de agentes": não há caso pessoal que o justifique, e cada camada é mais uma fonte de erros silenciosos.
- **Dep.:** R3.19, R13.1.

### 3.11 Voz (depois da v1)

Não há pacotes novos: a proposta é a separação V4. Primeiro a **voz simples**: R7.1 (frase a frase), R7.4 e R7.5 (fala para texto e texto para fala em contínuo) e R7.9 (predefinições). Só se for usada, a **voz em contínuo** (R7.3, R7.6–R7.8). Tudo continua a precisar do teste com microfone do dono.

### 3.12 Servidor e organização (mais tarde, opcional)

Mantém-se a decisão de 17/12. R10 e R11 ficam em espera, e a visão em três níveis do dono (só pessoal; módulo servidor próprio; organização) fica registada em `DECISOES.md`. Uma nota para quando chegar: **um agente que corre num servidor da própria pessoa** (nível 2) resolve o caso "as minhas rotinas param quando fecho o portátil". É o primeiro passo com valor pessoal claro, antes de qualquer organização. Não se propõem pacotes agora.

---

## 4. Tabela de pacotes

| ID · nome | Valor para uma pessoa normal | Tam. | Dep. |
|---|---|---|---|
| R13.1 `eval-suite-code` | Indireto (medição) | M | R3.19 |
| R13.2 `eval-suite-everyday` | Indireto (medição) | M | R13.1 |
| R13.3 `dogfood-loop` | Indireto (processo) | S | R13.1 |
| R13.4 `harness-everywhere` | Alto: mais rápido, mais barato, o local serve mais | M | R3.19, R13.1 |
| R13.5 `memory-retrieval` | Alto para quem usa há meses | M | V1.2, R4.4 |
| R13.6 `learn-from-corrections` | Alto | M | R13.5 |
| R13.7 `verify-before-done` | Alto: a app não mente | M | R13.4, R6.23 |
| R13.8 `plan-then-auto` | Alto: autonomia sem medo | M | R13.4, R6.23 |
| R13.9 `step-routing` | Médio-alto: custo e privacidade | M | R13.2, R13.4, R5.7 |
| R13.10 `today-proactive` | Alto | M | R6.22, R13.6, R13.9 |
| R13.11 `agent-browser-local` | Médio | L | R6.12, R13.4 |
| R13.12 `parallel-code-variants` | Médio (quem programa) | M | R3.19, R13.1 |

**Soma:** 1 S + 10 M + 1 L = 37–62 dias (7,4–12,4 semanas).

**Ordem de trabalho:** R13.1 → R13.4 → R13.7 → R13.5 → R13.6 → R13.10 → R13.9 → R13.8, com R13.2 e R13.3 logo a seguir à R13.1, e W1/W2 a correr em paralelo com R13.4–R13.7. Depois R13.11, R13.12 e as extensões (X1–X8).

---

## 5. Perguntas ao dono

| # | Pergunta | Valor por defeito enquanto não responde |
|---|---|---|
| Q-A1 | Mudar o cânone e o `goal.md` como na secção 2 (V1–V6, V9), numa alteração própria depois da v1? | Sim, depois da v1 |
| Q-A2 | O pilar Agentes corre no computador por defeito, e a máquina passa a opção avançada (V3)? | Sim |
| Q-A3 | A voz em contínuo deixa de ser promessa da app; primeiro a voz simples (V4)? | Sim |

## Fontes

- Estudos de 18/12 (notas de trabalho, fora do repositório): `harness-lessons.md` (Oppi, OpenHands SDK, OpenCode, mini-swe-agent), `dogfood-1.md`, `audit-fable.md`, `answer-widgets-proposal.md`.
- Relatórios 02, 05, 07, 08 e 10; `agent-kernel-plan.md`; `DECISOES.md` §F e o registo de alterações.
- Oppi: https://huggingface.co/blog/harness-hub/introducing-oppi-a-pi-plugin-optimized-for-the-har
