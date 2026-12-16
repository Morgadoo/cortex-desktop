# Cortex Desktop — Síntese da análise

**16 de dezembro de 2026** · Resumo ilustrado dos onze relatórios desta pasta. Cada secção aponta para o relatório onde estão os detalhes, as fontes e os caminhos de código. Os termos e as decisões comuns estão na [visão canónica](VISAO-CANONICA.md).

---

## Em uma frase

O Cortex tem uma base técnica sólida, mas mostra demasiado e investiu pouco nos seus quatro pilares. A proposta é mostrar menos, aprofundar **Chat · Projetos · Código · Agentes**, e assentar tudo num esquema de dados único que serve uma pessoa hoje e uma organização amanhã.

---

## 1. A visão: quatro pilares, uma base comum

![Quatro pilares, uma base comum](images/sintese-01-quatro-pilares.png)

- **Chat** serve toda a gente e é simples por defeito.
- **Projetos** juntam vários chats que sabem o que os outros decidiram.
- **Código** trata um repositório como um conjunto de tarefas em paralelo, cada uma com o seu worktree, do pedido ao merge.
- **Agentes** trabalham sozinhos, cada um na sua própria máquina.

Por baixo, os quatro partilham os modelos, o Decisor, o conhecimento, as Ligações e a voz.

→ [00 Relatório principal](00-relatorio-principal.md) · [01 Visão e casos de uso](01-visao-e-casos-de-uso.md)

---

## 2. O diagnóstico: boa base, demasiado à vista

| O que medimos | Valor |
|---|---|
| Código Rust | cerca de 90 mil linhas, 805 testes |
| Funcionalidades "feitas" na documentação | 315 |
| Tamanho do pilar Código | cerca de 1 600 linhas |
| Tamanho do pilar Projetos | menos de 500 linhas |
| Auto-melhoria (evals, aprendizagem, ferramentas escritas pelo agente) | cerca de 8 900 linhas |
| Significados diferentes de "Agente" na app | 5 |
| Sítios onde o conhecimento é guardado | 9 |

A app cresceu em largura. Os pilares que definem a visão são os mais finos.

![Hoje e proposta, lado a lado](images/sintese-02-hoje-vs-proposta.png)

**O que vimos ao usar a app** (31 capturas no [relatório 03](03-ux-testes-e-casos-de-uso.md)):

![O menu de modo, hoje](images/ux-04-menu-modo-auto.png)

*Um chat normal mostra escolhas técnicas, texto por traduzir ("Accept edits") e menus translúcidos difíceis de ler.*

- O agente "que lê os emails todas as manhãs" é criado sem email e sem agenda.
- Num projeto, o segundo chat contradisse uma decisão tomada no primeiro.
- Escolher uma pasta no modo Código dá acesso permanente sem aviso.
- A voz por defeito (`tts-1` da OpenAI) deixa de funcionar a **6 de janeiro de 2027**.

→ [02 Arquitetura e funcionalidades](02-arquitetura-e-funcionalidades.md) · [03 Testes de UX](03-ux-testes-e-casos-de-uso.md)

---

## 3. Simples por defeito, avançado à distância de um clique

Um interruptor, **"Mostrar opções avançadas"**, desligado na primeira instalação. As boas-vindas perguntam quatro coisas, incluindo "Também programas?", que é o que faz aparecer o pilar Código.

![Ecrã inicial proposto](images/wire-01-ecra-inicial.png)

![Definições: Básico e Avançado](images/wire-04-definicoes-basico-avancado.png)

- **Barra lateral:** Chat, Projetos e Agentes; Código para quem programa.
- **Ligações:** um só sítio para ligar email, calendário, Git, Podman e o resto.
- **Biblioteca:** um só sítio para o conhecimento e os artefactos fora de um projeto.
- **Definições Básico:** quatro secções e cerca de 15 definições, em vez de cerca de 60.

→ [04 Design e simplificação](04-design-e-simplificacao.md) (seis wireframes)

---

## 4. Modelos: três perfis, um interruptor e um Decisor

![Modelos e Decisor](images/sintese-03-modelos-e-decisor.png)

- A pessoa escolhe **Rápido, Equilibrado ou Inteligente**. Não vê nomes técnicos.
- O interruptor **"Privado (no computador)"** troca os três para modelos locais.
- O **Decisor** é um modelo de decisão pequeno e rápido (do tipo do Jev). Escolhe entre responder já, usar uma ferramenta, passar a um modelo maior, pedir confirmação ou manter os dados no computador. É o mesmo no chat, na voz, nas aprovações e nos agentes.
- O motor local passa a ser o `llama-server`, incluído na app. O motor atual só usa o processador e só carrega famílias antigas de modelos.

| Perfil | No teu PC (Privado) | Na cloud |
|---|---|---|
| Rápido | Qwen3.5-4B | Haiku 5.5 |
| Equilibrado | Qwen3.5-9B (vê imagens) | Sonnet 5.5 |
| Inteligente | Gemma 4 26B-A4B | Opus 5.5 |

**Medido neste PC** (16/12/2026, RTX 500 com 4 GB): Rápido 39 tok/s, Equilibrado 12, Inteligente 16. Só com o processador: 14, 8 e 12. A app deve usar 6 a 8 threads, nunca todas.

**Em computadores fracos** (8 GB, sem placa gráfica), os perfis usam modelos mais pequenos: Rápido = Qwen3.5-2B (1,3 GB), Equilibrado = Qwen3.5-4B. O perfil Inteligente usa a cloud ou aparece como "Não disponível neste computador".

**Onde o modelo corre** é escolhido sozinho ("Automático"): placa gráfica dedicada, depois a integrada, depois o processador, que funciona sempre. Um teste curto no primeiro arranque mostra o que o computador aguenta, por exemplo "Rápido ✓ · Equilibrado ✓ (mais lento) · Inteligente ✗". A escolha manual fica no modo avançado.

**A NPU deste PC** existe e o Linux reconhece-a, mas tem 13 TOPS e é de uma geração anterior. Não serve para o chat: num teste de terceiros, um modelo pequeno correu a cerca de 9 tokens/s na NPU e a cerca de 22 no processador. Pode vir a servir para a transcrição de voz e para os embeddings em fundo, como experiência depois da fase da voz.

As velocidades locais do relatório são estimativas; não foram medidas neste PC.

→ [05 Modelos locais e de decisão](05-modelos-locais.md)

---

## 5. Voz: de turnos para conversa

![Voz em cinco camadas](images/sintese-04-voz-cinco-camadas.png)

- **Hoje:** a app espera pelo silêncio, transcreve tudo, espera a resposta inteira e só depois fala. São 4 a 15 segundos até à primeira palavra, e não se pode interromper com a voz.
- **Proposta:** cinco camadas que trabalham ao mesmo tempo, com o objetivo de responder em menos de 0,8 segundos.
- **Skydive (OpenAI, 14/12/2026):** é um único modelo que vê o ecrã e ouve em contínuo. Não tem API e ainda não está disponível na UE. As camadas são a forma de o Cortex obter o mesmo efeito com modelos que existem hoje.

→ [06 Voz e agente de voz](06-voz-e-agente-de-voz.md)

---

## 6. Agentes: uma máquina para cada um

![Uma máquina para cada agente](images/sintese-05-maquina-por-agente.png)

- Hoje, o computer use controla o teu ecrã real. Na proposta, cada agente tem um contentor Podman com ecrã, browser e apps.
- O Podman já está instalado e pronto neste PC.
- O **Grok Bot** da xAI faz isto na nuvem. O **Cua** (o "Koala") é a referência open source.
- As quatro regras de segurança vêm do que o Skydive mostrou funcionar.

→ [07 Agentes, computer use e conectores](07-agentes-computer-use-e-conectores.md)

---

## 7. Código: do pedido ao merge, em paralelo

![Código: repositório, tarefas e worktrees](images/sintese-06-codigo-tarefas.png)

- Hoje a app cria worktrees, mas não os lista, não os limpa e não mostra as tarefas em paralelo.
- Na proposta, uma **tarefa** junta chat, worktree, branch, PR e estado. O quadro mostra o que está a trabalhar, o que precisa de ti e o que está para rever.
- As permissões passam a ser por tarefa, e a limpeza nunca apaga trabalho por guardar.

→ [08 Código e projetos](08-codigo-e-projetos.md)

---

## 8. Projetos: o que um chat decide, os outros sabem

![Projetos com conhecimento partilhado](images/sintese-07-projeto-conhecimento.png)

- Hoje, cada chat só vê 400 caracteres da última resposta de 8 chats, e a opção vem desligada.
- Na proposta, o projeto tem um **caderno** atualizado em segundo plano e um **registo de decisões** com a origem de cada uma.

→ [08 Código e projetos](08-codigo-e-projetos.md)

---

## 9. Artefactos: tipos diferentes, um só esquema

![Artefactos: tipos diferentes, um só esquema](images/sintese-09-artefactos.png)

- Um **artefacto** é um produto de trabalho que fica: tem identidade, tipo, versões, origem e um visualizador.
- São **15 tipos** numa lista fechada, em três vagas. Os quadros brancos e o 3D/CAD estão na segunda.
- Todos partilham o mesmo envelope (`artefacto.json`). É isso que permite centralizar, partilhar e transformar um tipo noutro sem perder a origem.
- A fonte é sempre um formato aberto (Markdown, CSV, Marp, Mermaid, OpenSCAD). Word, PowerPoint, Excel, PDF, STL e 3MF servem para importar e exportar.
- **O mercado em 2026:** a OpenAI e a Anthropic deixaram o canvas genérico e passaram a tipos com editor próprio. Nenhum concorrente visto é local, usa formatos abertos como fonte ou publica o seu esquema.

→ [09 Artefactos](09-artefactos.md)

---

## 10. Hub: o trabalho de um ajuda o trabalho dos outros

![Hub de dados e conhecimento partilhado](images/sintese-10-hub.png)

- A ideia tem nome no mercado: **camada de contexto organizacional**. Nenhum produto open source a cobre por inteiro.
- O DataHub (o produto com esse nome) é um inventário de tabelas para equipas de dados, e não o que se pretende aqui. Os mais próximos são o Zotero, o CKAN e a Wikibase, e entram como Ligações.
- A recomendação é um Hub próprio, construído sobre o armazém de artefactos, em três etapas: pessoal, equipa e organização.
- Os dois exemplos foram testados: a API de preços da DGEG responde, e o serviço de legislação da UE devolve o Regulamento de IA em português.
- **Riscos:** privacidade e RGPD (por isso é privado por defeito), uma fonte errada "validada" que contamina todos, e direitos de autor nas cópias de páginas.

→ [10 Hub de dados e conhecimento partilhado](10-hub-de-dados-e-conhecimento-partilhado.md)

---

## 11. O roteiro

![Roteiro único: R0 a R12](images/sintese-08-roteiro.png)

**A primeira semana (R0)** resolve o que mais se nota:

1. Menus e modais opacos.
2. Textos em inglês traduzidos, e "tu" em toda a interface.
3. Contador de tokens e painel de depuração escondidos no modo simples.
4. Novo atalho para a pergunta rápida (o Ctrl+L colide com outras apps).
5. Voz por defeito trocada antes de 6 de janeiro de 2027.
6. Aviso quando uma pasta ganha acesso permanente.

---

## 12. O que fica por decidir

| Decisão | Proposta |
|---|---|
| Ordem dos pilares | Código e Projetos primeiro; Agentes com máquina a seguir |
| Cortes | Apagar cerca de 6 500 linhas e tornar opcionais cerca de 13 000 |
| Lista de tipos de artefacto e envelope v1 | Decidir antes de R2; depois custa a mudar |
| Quadro branco e 3D | Em R8, ou logo a seguir a R4 se forem prioridade |
| Publicar no Hub | Por adesão, projeto a projeto |
| Servidor do Hub (R11) | Só depois de um ensaio com 3 a 5 pessoas; licença GPL ou AGPL |
| Motor local | Incluir o `llama-server` na app |
| Nomes na interface | Testar "Artefactos" e "Receita de dados" com pessoas não técnicas |

---

## 13. O que esta análise não confirmou

- **Velocidades dos modelos:** são estimativas, não medições neste PC.
- **Pesquisa web:** a quota esgotou-se várias vezes. Parte do panorama de mercado vem de páginas oficiais lidas diretamente, e parte está marcada "por confirmar" em cada relatório.
- **Voz:** não foi testada, porque o ecrã virtual não tem microfone.
- **Benchmarks:** a maioria é declarada pelos próprios fabricantes.
- **Jev:** o fabricante, o preço e a velocidade não foram confirmados numa fonte primária.
- **Licenças e condições de uso:** falta confirmar a licença do OpenSCAD e as condições da API da DGEG, e falta um parecer jurídico sobre a partilha de cópias de páginas.
- **Capturas:** as que mostravam um projeto pessoal do utilizador e um caminho local foram limpas a 2026-12-16 (decisão A6 aceite).

---

## Todos os relatórios

| # | Relatório |
|---|---|
| — | [Visão canónica: termos e decisões comuns](VISAO-CANONICA.md) |
| 00 | [Relatório principal](00-relatorio-principal.md) |
| 01 | [Visão do produto, personas e casos de uso](01-visao-e-casos-de-uso.md) |
| 02 | [Arquitetura e funcionalidades](02-arquitetura-e-funcionalidades.md) |
| 03 | [Testes de UX e casos de uso](03-ux-testes-e-casos-de-uso.md) |
| 04 | [Design e simplificação](04-design-e-simplificacao.md) |
| 05 | [Modelos locais e modelos de decisão](05-modelos-locais.md) |
| 06 | [Voz e agente de voz](06-voz-e-agente-de-voz.md) |
| 07 | [Agentes, computer use e conectores](07-agentes-computer-use-e-conectores.md) |
| 08 | [Código e projetos](08-codigo-e-projetos.md) |
| 09 | [Artefactos](09-artefactos.md) |
| 10 | [Hub de dados e conhecimento partilhado](10-hub-de-dados-e-conhecimento-partilhado.md) |
