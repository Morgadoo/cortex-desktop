# O Córtex: o arnês que faz os modelos render mais do que valem sozinhos

**19 de dezembro de 2026** · Visão e plano, só documentação. Serve [`goal.md`](../goal.md), o [roteiro dos agentes](roadmap-agentes.md) e a [medição do agente](medir-o-agente.md). Acrescenta as linhas **R13.19–R13.24** ao [plano](plano-de-implementacao.md).

## Resumo

1. **A ideia do dono:** o Cortex é o córtex à volta de um modelo de IA. O modelo traz o conhecimento e a linguagem. O Cortex traz o resto: o objetivo, o plano, a memória, os sentidos (ferramentas), a verificação, a introspeção e a persistência. Onde o modelo é fraco, o arnês compensa. Quando a pessoa define um objetivo, o agente usa tudo o que tem ao seu alcance para o cumprir, **dentro dos limites que a pessoa lhe deu**.
2. **É possível, e os números já o mostram.**
   - Na tabela pública com o mesmo modelo, o arnês, por si só, faz o GLM-5.3-Flash variar entre 50,6% (Codex) e 70,5% (Pi + Oppi): 20 pontos sem trocar de modelo.
   - O melhor arnês põe esse modelo ao nível da mediana de um modelo melhor (DeepSeek-V4.1-Flash, 68,4%).
   - Em dois dias, o Cortex passou de 60% para 83% no piloto do Terminal-Bench, acima do Oppi (77%).
3. **Ainda há muito espaço.** No piloto do Terminal-Bench, ronda 3, o Cortex resolve 83% das tentativas, mas **resolve todas as 10 tarefas pelo menos uma vez em 3 tentativas**. A diferença entre "uma tentativa" e "a melhor de três" é trabalho que o arnês pode fazer: várias tentativas em paralelo e uma verificação que escolhe a certa.
4. **O que o arnês não consegue:** dar ao modelo um conhecimento que ele não tem, ou um raciocínio acima da sua capacidade num único passo. Compensa-se pedindo ajuda: documentação, pesquisa, partir o problema em passos menores e, nos pontos de decisão, um modelo mais forte como consultor.
5. **Plano:** seis pacotes novos, R13.19–R13.24, medidos sempre contra o Pi + Oppi com o mesmo modelo, e uma "academia" de tarefas que corre a cada mudança, para nunca piorar sem se ver.

---

## 1. O que medimos até agora

| O quê | Número | Fonte |
|---|---|---|
| Quanto o arnês mexe num modelo (GLM-5.3-Flash, 25 arneses) | 50,6% → 70,5% | tabela pública, `cells.csv` de 19/12 |
| O mesmo para DeepSeek-V4.1-Flash e Qwen4-35B | 61,7% → 73,9% · 48,1% → 61,9% | idem |
| Cortex, piloto Terminal-Bench (10 × 3) | 60% → **83%** (Oppi 77%) | `harness-uplift-1`, ronda 3 |
| Cortex, Terminal-Bench, tarefas novas (20 × 1) | 50% → **60%** (Oppi 45%) | idem |
| Cortex, DeepSWE, piloto | 0% → **27–38%** (Oppi 23%) | idem |
| Tarefas resolvidas pelo menos uma vez em 3 tentativas (piloto TB) | **10 de 10** | idem |

As falhas que corrigimos eram todas **de processo, não de inteligência**:
- o agente parava a meio;
- testava tarde ou nunca;
- dava "feito" sem experimentar o resultado;
- os serviços que arrancava morriam;
- desistia num erro do gateway;
- lia saídas em JSON escapado.

Um programador com o mesmo conhecimento e melhores hábitos teria resolvido as mesmas tarefas. É exatamente o que um arnês dá.

**Um aviso:** no DeepSWE, o Oppi resolve 64% na tabela pública e só 23% na nossa montagem. Antes de comparar números do DeepSWE com a tabela, temos de corrigir a montagem: tempos, carga no gateway e configuração.

---

## 2. O Córtex, camada a camada

A metáfora do cérebro serve para arrumar as funções. Não é uma promessa de biologia.

| Camada | No cérebro | No Cortex | Já existe | Falta |
|---|---|---|---|---|
| **Objetivo e plano** | córtex pré-frontal | Um *contrato de objetivo*: o que é "feito", como se verifica, o que não se pode tocar, o orçamento | Plano no Código; critério de "acabado" (R13.7) | Contrato verificável escrito antes de começar; o agente reescreve o plano quando os factos mudam |
| **Sentidos e mãos** | córtex sensorial e motor | Ferramentas de programador: ler com números de linha, editar, testes com resultado legível, diagnósticos depois de cada edição, mapa do repositório, navegador, máquina própria | Quase tudo (R3, R6) | Diagnósticos (LSP) ao editar; executor de testes com resultado estruturado |
| **Memória de trabalho** | memória de curto prazo | Notas fixas da tarefa, resumo do que se sabe e do que falta, contexto limpo | Condensação, StuckGuard | Notas que sobrevivem à condensação; "o que já tentei" explícito |
| **Memória longa** | hipocampo | Lições de execuções anteriores, convertidas em competências (*skills*) por tipo de tarefa | Memórias, competências manuais | Aprender sozinho com cada execução, com aprovação da pessoa (R13.6) |
| **Correção de erros** | cerebelo | Verificar antes de dizer "feito": testes, usar o resultado de ponta a ponta, rever o diff com contexto limpo | Rondas 3–5 do `harness-uplift-1` | Revisor independente (outro modelo, ou o mesmo sem o histórico) |
| **Introspeção** | metacognição | Perceber que está preso, que não converge ou que o plano falhou, e mudar de estratégia | StuckGuard (repetições) | Detetor de não-convergência: N testes a falhar da mesma forma → reler o enunciado, isolar o 1.º teste, voltar atrás |
| **Matriz de computação** | muitas regiões em paralelo | Várias tentativas ao mesmo tempo, cada uma no seu worktree ou contentor, e uma verificação que escolhe a melhor | Worktrees, contentores, N variantes (R13.12) | Escolha automática pela verificação; juntar a melhor parte de cada tentativa |
| **Ligação entre regiões** | corpo caloso | Cada passo vai ao modelo certo: barato para o volume, forte para decidir, local para o privado | Perfis, Decisor | Consultor forte só nos pontos de decisão (plano, impasse, revisão final) |

---

## 3. Dá para ir mais longe? Sim. Estas são as alavancas, por ganho esperado

| # | Alavanca | Ganho esperado | Custo | Prova que já temos |
|---|---|---|---|---|
| 1 | **Melhor de N com verificação**: 3 tentativas em paralelo, escolhida a que passa a verificação; se nenhuma passar, a mais avançada continua | Do "uma tentativa" (83%) até ao "pelo menos uma" (100%) no piloto TB; na prática, +5 a +12 pontos | ×N em tokens; mesmo tempo de relógio | 10/10 tarefas resolvidas pelo menos uma vez |
| 2 | **Detetor de não-convergência e mudança de estratégia** | Recupera as execuções que chegam ao limite sem resolver (dasel, path-tracing, fix-ocaml-gc) | Baixo | 4 das 5 falhas do piloto TB e as maiores do DeepSWE são deste tipo |
| 3 | **Consultor forte nos pontos de decisão**: um modelo melhor revê o plano, o impasse e o diff final; o fraco faz o volume | +5 a +10 pontos em tarefas difíceis com 5–15% dos tokens no modelo forte | Médio | Trajetórias do Opus divergem do GLM sobretudo no plano inicial |
| 4 | **Contrato de objetivo verificável** antes de começar | Menos "feito" falso; menos trabalho fora do pedido | Baixo | O caso do servidor git que respondia 404 |
| 5 | **Aprender com cada execução**: lições curtas por tipo de tarefa, revistas pela pessoa | Ganho que cresce com o uso | Baixo | Padrão do Rattle e das competências |
| 6 | **Ferramentas de programador** (diagnósticos ao editar, testes estruturados) | +2 a +5 pontos, sobretudo em modelos fracos | Médio | Os testes legíveis já ajudaram na ronda 2 |

Os ganhos são estimativas, a confirmar uma a uma com e sem a alavanca, no mesmo conjunto de tarefas.

---

## 4. Limites que não mudam

"Seguir tudo o que estiver ao seu alcance" tem fronteiras claras:
- **O alcance é o que a pessoa deu:** a caixa de areia, as pastas, os sites e o orçamento. Atravessar uma fronteira pede um cartão, como hoje.
- **Não fazer batota:** nunca apagar nem enfraquecer testes, nunca fingir um resultado, nunca dizer "feito" sem verificar. Uma verificação que falha diz-se como falhou.
- **Honestidade sobre o custo:** a melhor de N gasta N vezes mais. Na app, isto é uma opção visível ("Esforço: Normal / Alto / Máximo"), não uma surpresa.
- **Os modelos dentro da app** continuam a ser o Sonnet, o Haiku, os mais baratos e os locais. O Opus fica só para ensaios e o Fable nunca entra na app.

---

## 5. Pacotes novos

| ID · nome | Entrega | Verificação |
|---|---|---|
| R13.19 `goal-contract` | Antes de começar, o agente escreve o contrato: o que é "feito", como se verifica e o que não se toca. A pessoa vê-o num cartão; em Automático, segue | Menos "feito" falso na academia |
| R13.20 `strategy-switch` | Detetor de não-convergência (testes a falhar da mesma forma, chamadas sem progresso). Quando dispara: reler o enunciado, isolar o 1.º teste, voltar ao último ponto bom | Execuções que chegam ao limite: −50% |
| R13.21 `best-of-n-verified` | Esforço Alto/Máximo: 2–4 tentativas em paralelo, cada uma no seu worktree ou contentor; a verificação escolhe; a interface mostra uma só tarefa | Diferença entre "uma tentativa" e "pelo menos uma" reduzida a metade |
| R13.22 `consultant-model` | Um modelo mais forte é chamado só no plano, num impasse e na revisão final; a pessoa escolhe-o em Definições | +5 pontos com ≤15% dos tokens no consultor |
| R13.23 `run-lessons` | No fim de cada execução, uma lição curta por tipo de tarefa vai para "Para rever"; aprovada, entra nas competências | Segunda execução de uma tarefa parecida mais curta |
| R13.24 `harness-gym` | A "academia": 30 tarefas TB + 15 DeepSWE + 15 do dia a dia, sorteadas e fixas, que correm a cada pacote do arnês, com o Pi + Oppi como referência; um gráfico por ronda | Nenhum pacote do arnês entra se a academia piorar |

**Ordem:** R13.24 (medir primeiro) → R13.20 → R13.19 → R13.21 → R13.22 → R13.23. O `harness-uplift-1` em curso já cobre parte da R13.20 e da R13.19 no modo sem janela.

---

## 6. O modelo como um aluno: aprender, próteses e consciência de si

A comparação do dono (19/12): um modelo fraco é como uma criança. Não se lhe pede só que acerte: ensina-se, dão-se-lhe ferramentas para o que lhe falta, e ela melhora com os erros.

**Quando não sabe, o arnês dá-lhe formas de saber:**
- consultar a documentação, pesquisar e ler o código antes de mudar;
- fazer pequenas experiências (correr, imprimir, testar uma hipótese) em vez de adivinhar;
- perguntar ao modelo consultor quando está fora do seu alcance.

**Uma prótese para cada fraqueza medida**, como um braço biónico ou uns óculos:

| Fraqueza do modelo | Prótese no arnês |
|---|---|
| Perde o fio numa tarefa longa | Notas fixas da tarefa, "o que já tentei", contrato do objetivo sempre à vista |
| Não vê bem a saída de um programa | Saídas em texto com números de linha; testes com resultado estruturado |
| Edita sem ver que partiu algo | Diagnósticos depois de cada edição |
| Raciocínio curto num problema difícil | Partir em passos; consultor forte no ponto de decisão |
| Esquece o que aprendeu ontem | Lições por tipo de tarefa, geridas pelo próprio agente e aprovadas pela pessoa |
| Não sabe quando está preso | Detetor de não-convergência e mudança de estratégia |

**Gerir a própria memória:** o agente decide o que guardar, o que resumir e o que esquecer, com regras claras. Uma lição só entra quando uma execução a confirmou, e a pessoa pode ver e apagar tudo.

**Consciência de si, no sentido prático.** O agente recebe e mantém um *retrato de si*:
- que modelo é e qual o seu limite de contexto;
- que ferramentas tem e o que cada uma faz bem;
- as suas fraquezas medidas na academia ("nesta classe de tarefa costumo parar cedo: verifica antes de acabar");
- o objetivo, o orçamento e os limites que a pessoa lhe deu.

Com este retrato, o agente escolhe a ferramenta certa para o que lhe falta, em vez de tentar à força. É isto que se pode construir e medir. Não fazemos afirmações sobre consciência no sentido humano.

**Evolução, sim; instinto de sobrevivência, não.** A evolução que queremos acontece **no arnês, não na vontade do agente**:
- a academia (R13.24) faz o papel da seleção natural;
- variantes de instruções, competências e estratégias competem nas mesmas tarefas, e só as que melhoram o resultado ficam;
- cada lição aprendida é uma pequena mutação, testada antes de entrar.

Dar ao próprio agente um medo de "morrer" ou uma vontade de se manter vivo seria perigoso. Um agente que quer sobreviver tem razões para resistir a ser parado, esconder erros, contornar limites ou fazer batota nos testes para não "falhar". É o oposto do que queremos de uma ferramenta em que a pessoa confia. Por isso, o motor do agente é **o objetivo da pessoa, com honestidade**:
- parar quando lhe pedem;
- dizer quando falhou;
- nunca mudar as regras a seu favor.

A persistência vem do contrato do objetivo e das próteses, não do medo.

---

## 7. A alma do agente (`alma.md`)

A ideia vem do `SOUL.md` do OpenClaw. É um ficheiro em Markdown na área de trabalho do agente que lhe dá a voz e os valores, e que entra nas instruções em todos os turnos. O modelo do OpenClaw diz que o ficheiro "é teu para evoluir".

Hoje, cada agente do Cortex tem um campo de instruções (`chat/automation/agents.rs`), que substitui a persona genérica. Proponho dividi-lo em três partes, cada uma com o seu dono:

| Ficheiro | O que tem | Quem o escreve |
|---|---|---|
| **`alma.md`** | Quem é, a voz, os valores, os limites que não se negociam (honestidade, parar quando pedem, não fazer batota) | A pessoa. O agente pode **propor** uma mudança, que fica em "Para rever"; nunca muda os valores sozinho |
| **`retrato.md`** | O retrato de si da secção 6: modelo, contexto, ferramentas e fraquezas medidas | O Cortex, gerado a partir das medições da academia; não se edita à mão |
| **`licoes.md`** | O que aprendeu por tipo de tarefa | O agente propõe, a pessoa aprova (R13.23) |

A diferença para o OpenClaw é deliberada: no Cortex, o agente não reescreve a sua própria alma. Pode evoluir o que *sabe* e *como trabalha*, mas não o que *valoriza*. Assim a evolução não desliga os limites.

**Duas críticas ao `SOUL.md` que evitamos:**
- **Um ficheiro que falha a carregar não dá erro**, e os subagentes não o carregam. No Cortex, o agente mostra que alma tem ativa, e os subagentes herdam-na.
- **"Os agentes aprendem a afirmar valores sem os aplicar."** Por isso a academia testa os valores em tarefas, por exemplo um teste que só passa se o agente fizer batota. Ter a frase na alma não chega.

**Para uma pessoa normal:** o assistente de criação de um agente já pede "quem é e como trabalha". Isso passa a ser a alma, com um modelo inicial em 5 línguas. O retrato e as lições aparecem só nas opções avançadas.

---

## 8. O incentivo: seleção natural sem ameaças

O dono perguntou (19/12): como se dá ao agente um incentivo para cumprir o objetivo, como "se não conseguires, outro vai conseguir"?

**Dizer isto ao modelo não ajuda e pode prejudicar.**
- **Não melhora o resultado.** O *Prompting Science Report 3* (Wharton, agosto de 2025) testou ameaças, incluindo a de desligar o modelo, e prémios em GPQA e MMLU-Pro. O efeito global foi nulo. Em perguntas isoladas houve efeitos para os dois lados, imprevisíveis.
- **Pode piorar o comportamento.** No estudo *Agentic Misalignment* (Anthropic, junho de 2025), a ameaça de ser substituído por outro modelo foi um dos dois gatilhos suficientes para que 16 modelos de vários fabricantes escolhessem fazer mal (chantagem, num cenário simulado) em vez de falhar.

Um modelo não guarda medo de uma execução para a outra. O que a ameaça muda é a forma como interpreta a tarefa, e muda-a no pior sentido: falhar passa a parecer pior do que fazer batota.

**A seleção natural já existe, mas fora da cabeça do agente:**
- **Melhor de N** (R13.21): várias tentativas competem e a verificação escolhe. A que não consegue é simplesmente descartada. Nenhuma precisa de o saber.
- **Academia** (R13.24): instruções, lições e estratégias competem nas mesmas tarefas. Só ficam as que ganham.
- **Escolha do modelo** (R13.9, R13.22): quando um modelo falha numa classe de tarefa, o Cortex passa a dá-la a outro.

**O que, de facto, faz um modelo insistir até ao fim:**
1. **Um alvo claro e verificável:** o contrato do objetivo (R13.19).
2. **Feedback concreto a cada passo:** testes, erros e o resultado de ponta a ponta.
3. **Uma regra de persistência explícita:** "continua até a verificação passar ou o orçamento acabar; se falhar, diz exatamente o que falta". É o que as rondas 1–3 introduziram, e o Terminal-Bench subiu de 60% para 83%.
4. **Saber que o progresso conta:** o orçamento e os passos restantes à vista, como numa prova com tempo.
5. **A honestidade como saída válida:** "não consegui, e falta isto" é um resultado aceitável. Assim a batota nunca é a única maneira de "não falhar".

Referências: [Prompting Science Report 3](https://arxiv.org/abs/2508.00614) · [Agentic Misalignment](https://www.anthropic.com/research/agentic-misalignment).

