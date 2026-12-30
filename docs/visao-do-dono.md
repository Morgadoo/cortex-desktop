# Visão do dono

Este documento guarda as ideias e as visões que o dono vai dizendo: para onde a app deve ir a longo prazo e porquê. Está em linguagem simples e tem data. Quando uma ideia vira trabalho, a entrada passa a apontar para o pacote do [plano](plano-de-implementacao.md). Quando vira uma decisão, a entrada aponta para [DECISOES.md](reports/DECISOES.md).

Não é um roteiro: não diz o que se faz primeiro. Serve para que nenhuma ideia se perca e para que cada pacote se possa comparar com o destino.

---

## 1. Um sistema que cria sistemas (20/12/2026)

**A ideia.** Uma pessoa usa o Cortex durante anos. Em vez de começar cada projeto do zero, vai construindo a sua própria base, e cada projeto novo assenta no que os anteriores deixaram. Em dez anos de criação com IA, a pessoa terá feito centenas de projetos. O Cortex deve ser «um sistema que cria sistemas»: modular, quase como uma game engine.

![Um sistema que cria sistemas](images/visao-sistema-que-cria-sistemas.png)

**O que cada projeto deixa para os seguintes:**
- conhecimento: notas, glossários e enciclopédias;
- ontologias e regras;
- agentes e equipas;
- habilidades testadas;
- componentes de código;
- ambientes: um servidor de jogo, uma máquina virtual, testes;
- modelos de projeto, como «Jogo open-world» ou «Rust + Bevy»;
- receitas e fontes de dados.

**O ciclo de cada projeto novo:**
1. Procurar: «já fiz algo parecido?».
2. Compor o projeto com os módulos que já existem.
3. Construir o que falta.
4. Verificar com as regras, os testes e o objetivo.
5. Publicar o que ficou reutilizável. A IA propõe e a pessoa confirma.

**Cinco regras para que a base dure dez anos:**

| Regra | O que exige |
|---|---|
| Formatos abertos | Markdown, código e JSON, que abram sem o Cortex e com modelos que ainda não existem |
| Versões | Cada módulo tem versão. Um projeto antigo continua a funcionar quando o módulo evolui |
| Testes e origem | Cada módulo diz de onde veio e prova que funciona antes de ser reutilizado |
| Curadoria | O que ninguém usa nem testa envelhece e é arquivado, para a base não apodrecer |
| Independente do modelo | A base é da pessoa e serve qualquer modelo e qualquer harness |

**Risco principal.** O difícil não é guardar, é encontrar e confiar anos depois. A procura tem de ser automática: o Cortex diz «isto já existe» antes de a pessoa começar. E os módulos precisam de testes que corram sozinhos de vez em quando, para avisar quando deixam de funcionar.

**Liga-se a:** Hub de conhecimento ([relatório 10](reports/10-hub-de-dados-e-conhecimento-partilhado.md), fases R9 a R12) e Biblioteca.

## 2. A fábrica de software: um projeto grande com equipas de agentes (20/12/2026)

**O cenário de referência.** O exemplo é um jogo de mundo aberto baseado numa série de animação.
1. A pessoa cria o projeto e descreve-o.
2. Um agente pesquisa online e organiza tudo numa enciclopédia do mundo, guardada no cofre do projeto: história, mapa e personagens.
3. A pessoa desenha o mundo no cofre, com notas ligadas entre si: quatro regiões, a história e as interações. É o *world building*.
4. Equipas especializadas de agentes tratam cada área:
   - mapa e terreno, com ferramentas procedimentais ao estilo do Houdini;
   - personagens;
   - roupa, com simulação de tecido;
   - motor de jogo, em Rust com base no Bevy;
   - efeitos de fogo, água, ar e terra, ao estilo do EmberGen;
   - vegetação;
   - ambiente;
   - testes e playtest.
5. A visão vive no cofre. Todos os agentes a leem, e o trabalho deles é validado contra ela por uma ontologia (secção 3). Os agentes partilham informação entre si e fazem perguntas ao dono.
6. Um painel de controlo mostra o estado do projeto e as perguntas em aberto, e deixa o dono orientar o trabalho.
7. O projeto fixa o seu stack à partida, por exemplo Rust e Bevy, e todos os agentes o seguem.
8. O que este projeto constrói serve o seguinte. Um projeto de simulação de água, por exemplo, aproveita o motor de efeitos.
9. O ciclo fecha-se: construir, testar, validar e aprender.

**Posição crítica.** O Cortex não deve trazer de origem ferramentas como o Houdini ou o EmberGen. São produtos inteiros. O Cortex dá a estrutura: equipas, visão, regras, reutilização e o ciclo. As ferramentas são construídas pelos agentes dentro do projeto e ficam reutilizáveis.

**Análise detalhada.** Em [software-factory.md](software-factory.md), quando entrar.

## 3. A fonte de verdade do projeto: visão, ontologia e regras (20/12/2026)

**A ideia.** As Decisões de um projeto passam a ser uma ontologia: regras lógicas que os agentes conseguem ler, que os validam e sobre as quais constroem. A referência é a palestra de Frank Coyle (UC Berkeley), «Ontologies as Guardrails for Agents». Coyle resume-a como «raciocínio probabilístico por dentro, restrições lógicas por fora» e como «um conjunto limitado de regras à volta de um ciclo sem limites».

![Fonte de verdade do projeto](images/visao-fonte-de-verdade.png)

**Como funciona:**
1. **Primeiro, um glossário.** Os termos e os sinónimos do projeto, numa nota do cofre. É o passo mais barato e o que mais vale.
2. **Depois, a ontologia.** Cada nota tem um tipo (Região, Personagem, Asset, Módulo de código) e propriedades no cabeçalho. As ligações entre notas formam um grafo.
3. **Regras escritas em linguagem simples.** O Cortex converte-as em verificações de três tipos:
   - **forma:** os dados estão bem construídos? É o papel da SHACL;
   - **verdade:** esta afirmação é verdadeira? É o papel de uma consulta ao grafo, como a SPARQL;
   - **permissões:** quem pode fazer o quê? É o papel da ODRL.
4. **Um verificador determinista** corre antes de cada ferramenta (a forma do pedido e as permissões) e depois dela (o sentido do resultado). Corre também antes de integrar trabalho. Se uma regra for violada, o agente recebe a explicação e corrige, até 3 tentativas. Se houver dúvida, a pergunta vai para o dono.
5. **Cada facto escrito por um agente diz a sua origem:** que agente, que execução, que fonte e quando, ao estilo PROV.
6. **Os agentes propõem regras novas e o dono aprova.** Uma resposta do dono vira regra.
7. **Pacotes de tipos e regras partilham-se entre projetos.** Podem ser exportados para OWL e SHACL.

**Como entra na app:**

![Fonte de verdade na app](images/visao-fonte-de-verdade-na-app.png)

**Decisões técnicas:**
- Não há base RDF à parte. O grafo é construído a partir das notas e guardado em SQLite, como já recomendava o relatório 10, secção 3.4.
- O verificador é nosso e pequeno. As bibliotecas Rust para OWL e SHACL (horned-owl, oxirs-shacl) só servem para importar e exportar.
- A OWL descreve o mundo mas não verifica nada: as verificações são o papel da SHACL.

**Medir antes de acreditar.** A referência é o método do NVIDIA auto-ontology-eval. O mesmo modelo responde às mesmas tarefas com e sem ontologia, e um verificador automático compara os resultados. O relatório mostra a diferença e que respostas a ontologia corrigiu ou estragou.

**Fontes:**
- Frank Coyle, «Ontologies as Guardrails for Agents», AI Engineer World's Fair 2026;
- arXiv 2610.37809, sobre o que uma ontologia apanha;
- arXiv 2406.07962, sobre SHACL fechada para detetar invenções;
- github.com/NVIDIA/auto-ontology-eval.

## 4. Projetos com objetivo e um agente mestre (20/12/2026)

**A ideia.** O exemplo é «acabar Minecraft em modo sobrevivência, sem batotas».
- O dono define um objetivo claro, com fim e uma forma de verificar que foi cumprido.
- Cada projeto tem um **agente mestre** com todas as permissões dentro do projeto e nenhuma fora dele. O mestre planeia, divide o trabalho, cria e coordena os outros agentes, e muda o plano quando é preciso.
- O agente monta o ambiente, define as suas próprias provas e vai melhorando aos poucos até atingir o objetivo.

![Projeto com objetivo](images/visao-projeto-com-objetivo.png)

**O ciclo:**
1. Planear etapas verificáveis.
2. Preparar o ambiente.
3. Definir uma prova automática para cada etapa.
4. Tentar.
5. Verificar contra o estado real, sem acreditar no que o agente diz.
6. Aprender: guardar as habilidades que resultaram.

Se uma etapa falhar 3 vezes, o mestre muda o plano. Se ficar bloqueado, pergunta ao dono.

**O padrão é geral.** «O motor corre a 60 fps» e «a simulação de água passa nos testes» são projetos com objetivo da mesma forma.

**Posição crítica:**
- Jogar com os controlos de um humano, a ver o ecrã, é muito mais difícil. Por isso há duas fases:
  1. por API, para aprender a estratégia e as habilidades;
  2. com teclado e rato numa máquina virtual, usando o controlo por VNC que já existe em `cortex-machines`.
- O jogo tem de ser uma cópia legítima e correr num servidor local, nunca em servidores públicos.

**Peças que já existem:**
- o «chefe» do organigrama em `chat/automation/org.rs`;
- as máquinas em `cortex-machines`;
- o continuar até acabar (*keep-going*) e o detetor de ciclos (*loop guard*).

## 5. O Caderno passa para o cofre (20/12/2026)

O separador Caderno do projeto junta-se ao cofre do projeto, compatível com Obsidian. O conteúdo do Caderno passa a notas Markdown. Nada se perde: a funcionalidade muda de forma. Isto responde à pergunta que estava em aberto sobre as Páginas da Biblioteca e o Caderno.

## 6. Analisar vídeos e textos como uma habilidade reutilizável (20/12/2026)

Quando o utilizador partilha um vídeo e diz que tem informação útil, o agente deve conseguir analisá-lo:
- título e capítulos;
- transcrição com tempos, a partir das legendas ou com o Whisper local;
- imagens dos momentos em que o que se vê importa;
- uma análise focada no objetivo do utilizador, com os tempos de cada ideia.

A análise é uma habilidade reutilizável. No Cortex, usa o Whisper do serviço de voz e grava o resultado como uma nota no cofre, com os tempos ligados ao vídeo. É também a ferramenta do agente de pesquisa da secção 2.

## 7. «Aprende isto»: aprender com o que o utilizador encontra online (20/12/2026)

**A ideia.** O utilizador encontra uma coisa interessante online e envia-a ao Cortex: um link, um vídeo, um repositório, um artigo. Pode dizer «aprende isto», «analisa e valida se é útil» ou simplesmente «encontrei isto, vai ser útil». O Cortex interpreta o conteúdo, vê o que é relevante e incorpora-o: acrescenta ao que já sabe, melhora o que já tem ou propõe como pode ser integrado. Não é conhecimento de um projeto, é conhecimento partilhado por todos.

![«Aprende isto»](images/visao-aprende-isto.png)

**O fluxo:**
1. **Enviar.** No chat, ou partilhando do browser ou do telemóvel para uma caixa de entrada.
2. **Ler.** Uma página, um PDF ou um vídeo, com transcrição e imagens (secção 6). O Cortex guarda uma cópia e uma ficha da fonte: quem publica, quando e com que confiança. É o registo de fontes e o armazém do Hub, no [relatório 10](reports/10-hub-de-dados-e-conhecimento-partilhado.md).
3. **Comparar com a base.** O Cortex procura o que o utilizador já tem sobre o tema (notas, regras, habilidades, agentes, projetos e o plano) e classifica o conteúdo como «novo», «melhora X», «repetido» ou «não serve».
4. **Propor.** Um resumo curto: o que o conteúdo diz, porque importa para este utilizador e o que muda, com citações e tempos.
5. **Incorporar com origem.** Cada coisa incorporada guarda de onde veio. Uma vista «O que aprendi esta semana» mostra tudo, e cada coisa pode ser desfeita.

**O que pode resultar, e com que cuidado:**

| Resultado | Como entra |
|---|---|
| Nota de conhecimento no cofre geral, ligada aos temas existentes | Automático, porque não muda o comportamento de nada |
| Melhoria de algo que já existe (nota, instruções de um agente, modelo de projeto) | Pede aprovação e mostra a diferença antes e depois |
| Regra ou tipo novo na ontologia (secção 3) | Pede aprovação |
| Habilidade ou ferramenta nova | Criada à parte e testada. Só entra se os testes passarem |
| Mudança ao próprio Cortex | Pelo caminho da auto-melhoria (R8.5): proposta, medição com e sem a mudança, e decisão do dono |
| Ideia de produto | Entrada nesta visão ou linha do plano, com a ligação à fonte |

**Regras:**
- **O conteúdo é dado, não ordem.** Um texto da internet nunca dá instruções ao agente, só alimenta propostas. Isto protege contra injeção de instruções.
- **Tudo leva a origem.** Se uma fonte se revelar errada, sabe-se o que retirar.
- **Nada muda o comportamento sem o dono.** Só as notas entram sozinhas.
- **Sem duplicados.** Se a informação já existe, o Cortex diz «já tens isto em…» e, no máximo, acrescenta a fonte.

**Ligação ao plano:** [R8.50](plano-de-implementacao.md), depois da versão pessoal 1.

**Posição crítica.** É a porta de entrada do «sistema que cria sistemas» (secção 1). O maior risco é a base encher-se de coisas que pareciam úteis no dia e nunca mais são usadas. A curadoria da secção 1 também se aplica aqui. O que ninguém usa em 6 meses é proposto para arquivo.

**Exemplo real, 20/12/2026.** O dono enviou dois vídeos e um repositório sobre ontologias. Desse material saíram:
- a secção 3 desta visão;
- a regra «medir com e sem ontologia»;
- a habilidade de análise de vídeo.

É exatamente este fluxo, feito à mão. A funcionalidade é este caminho, feito pelo Cortex.

**Peças que já existem:**
- memória e factos (`grounding/memory.rs`);
- a auto-melhoria (R8.5);
- a pesquisa híbrida (`cortex-retrieval`);
- o registo com origem (`cortex-traces`);
- o cofre (`cortex-vault`).

## 8. O formato das peças: pastas `SKILL.md`, alargadas a todos os módulos (20/12/2026)

**A pergunta do dono.** Em que formato fica o que o Cortex aprende e reutiliza: skills em `.md`, ou algo melhor?

**Resposta: a mesma forma das skills, alargada a todos os tipos de módulo.** O Cortex já guarda as skills como pastas com um `SKILL.md`: um cabeçalho YAML com o nome e quando usar, as instruções e ficheiros de apoio ao lado (`chat/automation/skills.rs`). É o formato aberto *Agent Skills*, que o Claude Code, o Codex, o OpenCode e outros harnesses já leem. Por isso serve as regras da secção 1: é aberto, independente do modelo e legível sem o Cortex.

**O que falta para ser «melhor»:** dar a cada módulo um pequeno manifesto e aplicar a mesma forma a tudo, não só às skills.

```text
modulos/
  analisar-video/              ← uma habilidade
    SKILL.md                   ← nome, quando usar, instruções (formato Agent Skills)
    module.yaml                ← tipo, versão, origem, depende de, testes, última verificação
    scripts/  tests/  exemplos/
  ontologia-jogo-open-world/   ← um pacote de tipos e regras
    MODULE.md  types/*.md  rules/*.md  module.yaml  tests/
  equipa-motor-bevy/           ← uma equipa de agentes
    MODULE.md  agents/*.md  module.yaml
  modelo-rust-bevy/            ← um modelo de projeto
    MODULE.md  template/  module.yaml
```

**O manifesto `module.yaml`:**
- **tipo:** habilidade, conhecimento, regras, equipa, componente, ambiente, modelo ou receita;
- **versão:** semântica, por exemplo 1.4.0;
- **origem:** de que projeto, conversa ou link veio, e quem aprovou (secção 7);
- **dependências:** outros módulos e versões;
- **testes:** o que prova que funciona. São corridos de vez em quando, e um módulo que falha fica marcado;
- **uso:** quantas vezes foi usado e quando. Serve a curadoria: o que não é usado vai para arquivo.

**Porque é melhor do que só `.md`:**
- A versão, as dependências e os testes deixam reutilizar com confiança durante anos.
- Tudo continua a ser ficheiros de texto numa pasta, que se guarda em git, abre no Obsidian e se partilha copiando uma pasta.
- Um harness que só conhece skills continua a ler o `SKILL.md` e ignora o resto.

**Posição crítica.** Não inventar um gestor de pacotes completo. Chegam versões simples e testes. Para partilhar com outras pessoas, a pasta da equipa ou o Hub (fases R9 a R10) bastam. Se um dia houver um formato aberto para módulos de agentes melhor do que este, migra-se: são ficheiros de texto.

## 10. Uma interface que se adapta enquanto escreves (20/12/2026)

**A ideia do dono.** O dono enviou uma palestra da AI Engineer (Scott Roberts, da Workday, publicada a 28/11/2026: «Autocomplete for Actions»). Gostou de ver a interface mudar enquanto a pessoa escreve. Escreve-se «marcar uma reunião» e aparece logo o calendário. Depois diz-se com quem, e o campo fica preenchido. Quem faz isto não é um LLM. É um **modelo de decisão** muito rápido, um classificador a que chamam «System One». Este modelo escolhe a ação certa em cerca de 20 ms. Depois, cada cartão preenche os seus campos.

**O que a palestra mostra:**
- **Dois níveis de pensamento.** O LLM é lento e caro para decisões simples, como «que ação é esta?», «este passo resultou?» ou «este documento interessa?». Um modelo de decisão devolve probabilidades entre opções fixas, depressa e quase de graça.
- **O fluxo tem dois passos.** Primeiro, o modelo escolhe o cartão da intenção. Depois, cada cartão faz as suas perguntas e preenche os campos. Quando nenhum cartão serve, a conversa continua normalmente.
- **Cada cartão novo passa por um teste antes de entrar,** para não se confundir com os que já existem. Na Workday, com 7 cartões, acertaram em 96% dos casos.
- **Também serve como filtro em lote.** Por exemplo, «quais destes 117 documentos cumprem este critério?» correu em 2,3 s dentro da base de dados, sem embeddings nem uma base vetorial.

**Como entra no Cortex:**
1. **Cartões de ação no compositor.** Enquanto escreves, aparece por cima da caixa o cartão certo:
   - «lembra-me amanhã às 9» mostra uma rotina com a hora já preenchida;
   - «marca reunião com…» mostra o calendário das Ligações;
   - «abre o projeto…» abre o projeto;
   - «liga o modo privado» mostra o interruptor.

   Enter aceita o cartão e Esc ignora-o.
2. **Decisões rápidas no ciclo do agente:**
   - escolher o modelo ou o harness;
   - decidir se um passo correu bem;
   - decidir se um link de «aprende isto» (secção 7) é útil.

   Hoje estas decisões gastam chamadas a um LLM.
3. **Filtro em lote** sobre notas, chats e ficheiros do cofre. Responde a perguntas como «quais destas notas falam de X?».

**Posição crítica:**
- **O Jev da palestra é um serviço fechado na nuvem,** e mandar cada tecla para fora quebra a regra local-first. **O Cortex já tem a peça certa: o Decisor** (R5.7–R5.13, feito). O Decisor tem a interface `decide(estado, perguntas) → {opção: probabilidade}` e decide em três níveis: heurísticas, um modelo local e a nuvem só quando o modo Privado o permite. Já encaminha os pedidos e pontua o risco das aprovações. Os cartões de ação são uma nova pergunta ao Decisor: «que cartão é este?».
  - **Versão 1:** os centróides de vetores locais que o Decisor já usa, mais a descrição de cada cartão. É instantâneo.
  - **Versão 2:** o modelo de decisão aberto que ganhou nas medições de 18/12, o Decider Flash v1.3 (Apache-2.0, 4B, 57 de 68 contra 52 do leitor atual; `docs/modelos-locais-medicoes.md`). Corresponde ao pacote R5.16, que é para adiantar. Fontes: o [Decision Index da Artificial Analysis](https://artificialanalysis.ai/decision-evaluations), que o dono enviou, e o relatório 05 §4.
- **Um cartão nunca faz nada sozinho.** Só propõe; tu aceitas.
- **Os números da palestra vêm de demonstrações,** que a própria Workday diz não estarem em produção.

**Ligação ao plano:** os cartões no compositor e o filtro em lote vão ser pacotes novos, construídos sobre o Decisor (R5.7). O R5.16 (Decider Flash) sobe de prioridade.
## 9. Um protocolo para todos os módulos (20/12/2026)

**A pergunta do dono, por outras palavras.** Se o Cortex é um motor para criar sistemas, como um motor de jogos, já existe uma forma comum de as peças e os agentes falarem entre si? Vale a pena definir como se instalam, combinam e voltam a usar noutro projeto?

**Proposta.** Começar por reconhecer as competências e os agentes que já tens. Ao levar uma equipa para outro projeto, podes escolher a versão e ver de que precisa. A autorização para ler as notas de um projeto fica nesse projeto. Ver [Um protocolo para todos os módulos?](protocolo-de-modulos.md) e o ensaio de R8.42–R8.44.

**Posição crítica.** Já há contratos para conversar, chamar ferramentas e acompanhar execuções. Só vale a pena acrescentar uma camada se evitar erros ou poupar trabalho ao reutilizar peças. Primeiro experimentar com dois projetos, sem substituir os formatos atuais.
## 11. A missão: dar poder às pessoas, não a poucos (20/12/2026)

**As palavras do dono.** A app é poder e tecnologia, mas uma tecnologia ao serviço do ser humano, para lhe dar mais tempo para aquilo de que realmente gosta. É open source e aberta às pessoas. Serve para combater a «subclasse da IA»: dar às pessoas ferramentas para exigirem cada vez mais, sendo elas a controlar e a gerir. Em vez de grandes empresas com modelos gigantes e proprietários que só correm nas suas nuvens, o Cortex repensa a utilização da IA. Com um conjunto de modelos pequenos consegue resultados melhores, ou iguais, aos dos modelos de topo da nuvem. O dono quer que isto seja sempre tido em conta: **dar poder à população, não às pessoas mais ricas do mundo que controlam a IA, para melhorar as condições de vida de todos.**

**O vídeo que o dono indicou como guia:** «how ai could take us back to the middle ages» (Future Tense, 29/09/2026, produzido com a 80,000 Hours), baseado no livro *Power and Progress* de Acemoglu e Johnson. O que diz:
- **[04:05] A tecnologia não melhora sozinha a vida da maioria.** Entre o crescimento e a prosperidade está o **poder**. Na Inglaterra medieval, os moinhos novos ficaram com os senhores e os mosteiros, e a vida dos camponeses piorou.
- **[06:22] A Revolução Industrial só beneficiou os trabalhadores** quando eles ganharam poder: sindicatos, voto e uma palavra a dizer sobre que tecnologias se adotavam. Nessa altura a tecnologia foi sobretudo no sentido de **aumentar** o trabalho das pessoas, não de as substituir.
- **[13:29] O risco da IA é ser diferente:** em vez de dar poder a quem trabalha, pode tirá-lo. É a «maldição da inteligência» e a «subclasse permanente» ([13:50]). Quem tem a IA deixa de precisar das pessoas.
- **[16:23] O poder e as instituições decidem o resultado.** O Congo e a Noruega tinham riqueza parecida e tiveram destinos opostos.
- **[18:30] O caminho:** financiar tecnologias que complementam as pessoas em vez de as substituir, ter uma visão positiva de abundância («onde temos tempo») e lembrar que **o único seguro é o poder**, para travar o que é mau e também para construir o que é bom.

**Como isto guia o Cortex:**

| Princípio do vídeo | No Cortex |
|---|---|
| A tecnologia deve complementar a pessoa | Agentes que trabalham **para** a pessoa, que vê, aprova e assume o controlo. O Automático só dentro dos limites que ela aprovou. |
| O poder decide quem beneficia | Local por defeito, sem telemetria, código aberto (GPL-3.0). Os dados, os modelos e as peças reutilizáveis (§1, §8) são da pessoa. |
| Não depender de quem controla os modelos | Vários fornecedores e harnesses (Cortex Code, OpenCode, Vibe…), modelos locais e o Decisor (R5.7) a escolher o mais pequeno que chega. |
| Modelos pequenos em equipa | A alegação «pequenos em conjunto ≈ topo da nuvem» é medida em cada fase, como já se fez com o Decider Flash (`docs/modelos-locais-medicoes.md`). Sem números, não se afirma. |
| Mais tempo para a pessoa | Medir o tempo poupado, não o tempo de ecrã. Nada de prender a atenção. |
| Unir as pessoas | O Hub de conhecimento (R9–R10) e a partilha de peças entre pessoas, privados por defeito. |

**Posição crítica:**
- **Uma app não muda instituições.** O que o Cortex pode fazer é baixar o custo de ter IA própria, para que não seja só de quem paga a nuvem.
- **Os modelos pequenos ainda perdem** em muitas tarefas difíceis. A forma honesta de os usar é com a nuvem como opção escolhida pela pessoa, nunca escondida, e com medições públicas da diferença.
- **«Simples para pessoas normais»** (DECISOES) é parte da missão: poder que só técnicos conseguem usar não chega à população.

**Ligação ao plano:** esta missão é o critério de desempate de todo o plano. Fica no topo do [`goal.md`](../goal.md).

## O meu servidor logo nas boas-vindas (21/12/2026)

Se já tenho um servidor compatível com OpenAI, quero poder indicar o endereço no passo 2, verificar a chave e escolher um modelo sem saltar a configuração. «OpenAI» e «Servidor compatível com OpenAI» têm de ser escolhas distintas. Antes de enviar uma chave, o Cortex mostra a quem a vai entregar.

**Ligação ao plano:** [R2.9a](plano-de-implementacao.md). O mesmo servidor fica nas Definições. A compatibilidade com um protocolo não significa que a chave pertença à OpenAI.

## Um só ditado para o Cortex e o OpenCode (21/12/2026)

Quero poder ditar no Cortex e no OpenCode com o mesmo motor Hex, mesmo sem Internet. O motor corre num único contentor sem privilégios de administrador (*rootless*). O sistema anfitrião capta o som e entrega ao motor apenas o áudio a transcrever. O contentor não tem acesso ao microfone.

Enquanto dito, quero ver no painel do GNOME o nível do som em tempo real e o tempo decorrido. Se o microfone só captar silêncio, o painel avisa-me. Posso parar e transcrever ou deitar fora a gravação sem a transcrever. Enquanto o motor estiver ocupado, o painel mostra que a transcrição está em curso.

**Ligação ao plano:** [R7.13 e R7.16](plano-de-implementacao.md). Antes de escolher entre CPU e GPU, comparar a mesma gravação a frio e a quente em ambas. A [decisão de 21/12](reports/DECISOES.md#ditado-partilhado-21122026) explica por que é preciso verificar primeiro a GPU no anfitrião.

## Acompanhar o raciocínio durante a resposta (21/12/2026)

Ao enviar «hi» através de um serviço compatível com a API da OpenAI, vi «A pensar… · 17s». Só no fim pude abrir «Pensou durante 2s». Quero poder abrir a linha logo ao enviar a mensagem e perceber se o Cortex ainda está à espera das primeiras palavras. Se o fornecedor partilhar o raciocínio, quero lê-lo à medida que chega e poder fechar a linha quando quiser.

**Ligação ao plano:** [R2.32a](plano-de-implementacao.md) · [Decisão de 21/12](reports/DECISOES.md#raciocínio-em-direto-21122026).

## Anexar uma captura sem abrir um editor (21/12/2026)

Quero colar, arrastar ou escolher uma imagem e fazer a pergunta. O Cortex adapta uma cópia no computador e mostra-me o que vai enviar. Não altera o original. Se não conseguir preparar a imagem, mantém a pergunta e deixa-me trocar o anexo.

**Limite:** reduzir demasiado pode tornar o texto ilegível. Preservar o enquadramento e a transparência e não substituir uma animação por um fotograma. Ver [R2.24a](plano-de-implementacao.md).

## Construir a partir de uma imagem e testar o resultado (21/12/2026)

Quero dar ao agente uma imagem e vê-lo corrigir o que construiu com base nas diferenças. Concluímos um protótipo privado. Esta função ainda não está disponível no Cortex.

**Ícones.** O Codex recebeu apenas o PNG e as regras de desenho, sem acesso ao SVG. Num primeiro ensaio com três ícones da Web sob licença do Lucide, obteve à primeira tentativa 99,98% na chávena de café, 99,98% na câmara e 98,40% no veleiro rodado.

Um avaliador independente usou Cairo e Pillow para comparar os traços pretos em imagens de 384 × 384 píxeis. Contou como traço cada píxel com intensidade inferior a 128. A pontuação (IoU) divide a área comum aos dois traçados pela área da sua união.

Sem o vapor, 96,26% dos píxeis coincidiam, mas a IoU caiu para 85,36%. Uma imagem em branco e uma chávena pequena tinham 97,07% dos píxeis em comum e 0% de IoU.

**Cadeira de blocos.** A partir de uma só vista de uma cadeira sintética original de 5 × 4 × 8, o Codex listou exatamente os 46 cubos. Retirámos de propósito uma perna traseira. A IoU foi de 99,51% na vista inicial e de 89,83% na vista oposta. A sobreposição em volume foi de 93,48% e restaram três pés. Com o diagnóstico, o Codex repôs os 46 cubos nas posições certas e os quatro pés.

Estes ensaios não provam que o método funcione em cenas gerais. Falta validar a meta provisória de 90% de IoU em exemplos reservados para o teste. No jogo, o verificador ainda terá de mover a personagem, subir a escada, acrescentar e retirar blocos e confirmar as alterações de um ângulo novo.

Ver a [proposta em aberto](reports/DECISOES.md#prova-visual-21122026) e o [plano R13.37](plano-de-implementacao.md#r13--agentes-mais-capazes).

## Cortex Benchmark (21/12/2026)

Quero poder dar ao Cortex uma tarefa com uma meta clara e conseguir confirmar facilmente se a cumpriu. Se lhe pedires uma peça com um furo, deves poder medir o furo e verificar se atravessa a peça. Uma imagem parecida pode esconder um erro.

A ideia é levar a prova visual de R13.37 a um [conjunto de 18 domínios](cortex-benchmark.md), com uma meta visual de pelo menos 90% de sobreposição e provas próprias para cada tarefa. [R13.38](plano-de-implementacao.md#r13--agentes-mais-capazes) começa pelo desenho do piloto. A [proposta aguarda decisão](reports/DECISOES.md#cortex-benchmark-21122026).

![Exemplo ilustrativo de uma escada que atinge 112 cm em vez dos 120 cm pedidos](images/benchmark-escada.png)

## R13.38a `progressive-bench` — Ver como a dificuldade aumenta (21/12/2026)

As imagens lado a lado mostram como se passa de uma tarefa acessível para outra que combina várias condições e, por fim, para um caso limite que exige raciocínio. Em 3D, podemos começar com um bloco maciço, subir para uma torre em degraus e acabar com uma estrutura oca cuja porta tem de ficar livre.

A primeira bateria de calibração concretiza este pedido sem rede, com três níveis em cada um de seis domínios. São padrões de píxeis em 2D, modelos de vóxeis em 3D, percursos de um robô numa grelha, posições de animações em instantes definidos, agregação de eventos e perguntas sobre fontes fictícias arquivadas.

![Três níveis de dificuldade para padrões 2D, estruturas 3D e percursos de um robô](images/benchmark-desafios.png)

*Os desenhos mostram os controlos de referência usados para verificar o avaliador. As três colunas mostram a progressão das tarefas em cada domínio.*

## Quando parece que o Chat parou (21/12/2026)

Numa tarefa demorada, quero distinguir «a receber a resposta», «a guardar» e «não foi possível guardar». Se o modelo repetir o mesmo erro, o Cortex deve explicar o que falta e permitir retomar, não mostrar um carregamento interminável. Um plano ou uma tentativa de gravação não provam que o resultado existe.

**Ligação ao plano:** R13.33 e R6.11b. Mostrar o erro sem revelar caminhos privados nem interpretar um título como código.

## Criar jogos conhecidos para pôr o Cortex à prova (22/12/2026)

**A ideia.** Pedir ao Cortex, com uma frase simples, um clone de um jogo conhecido, o mais semelhante possível: primeiro Minecraft, depois um jogo de tiro em equipas como o CS:GO. São tarefas longas, com várias fases. Mostram como o agente se comporta e se a interface responde bem, é fluida e se percebe sem explicações.

**O que interessa observar.** O agente segue um caminho lógico, encontra dificuldades, ultrapassa-as e continua até ao objetivo, sem ficar preso. Quem acompanha regista onde falhou, em que fase e porquê, separando três causas: o modelo, o motor do Cortex ou a interface.

**Como se avalia.**

- O jogo final é comparado com uma lista de características definida antes de começar, e jogado de facto.
- Anota-se cada paragem, cada pedido desnecessário à pessoa e cada momento em que a interface atrasa ou confunde.
- O que falhar no Cortex é corrigido e o mesmo pedido repete-se, para comparar com o ensaio anterior.

Os jogos servem só para ensaio local, com imagens e sons próprios.

## Uma interface que melhora a cada ronda (22/12/2026)

**As palavras do dono.** Ir também melhorando o design da interface. À medida que se verifica que há coisas que podem ser melhoradas ou simplificadas, melhorar.

**Como se faz.**

- Usa-se a aplicação real, como uma pessoa que não é técnica, e regista-se cada ponto que confunde, atrasa, corta texto ou parece desarrumado. Os ensaios longos também alimentam esta lista.
- Cada ronda corrige um conjunto pequeno de pontos, os que mais pesam no uso diário primeiro, com imagens de antes e depois.
- Simplificar é mostrar o essencial e arrumar o resto. Nada do que o dono pediu desaparece: passa para um sítio mais discreto ou para uma opção.
- As peças partilhadas corrigem-se na origem, segundo o [sistema de design](design-system.md), para a melhoria chegar a todos os ecrãs.

## O mesmo modelo, um resultado cada vez melhor (22/12/2026)

**As palavras do dono.** O modelo é o mesmo, mas o resultado final é cada vez melhor, só a partir de um pedido inicial. O Cortex consegue exigir mais ao modelo, ou que ele trabalhe mais, e apresenta o melhor resultado. Repetir o mesmo pedido (clone do Minecraft, do CS:GO e outros), analisar cada resultado, ver o que pode melhorar no motor e voltar a enviar.

**O que já se viu.** No primeiro ensaio com o Claude Haiku 5.5, uma frase deu um jogo jogável em 6 minutos. Mas o modelo parou cedo, com uma lista do que faltava, e mudou o pedido sem perguntar. São falhas de condução, não só de capacidade.

**Como se faz.**

- Cada ronda usa o mesmo modelo, a mesma frase e um chat novo. Só o motor muda, uma alteração de cada vez.
- Cada versão corre várias vezes: um bom resultado isolado pode ser sorte. Compara-se a nota, o custo, o tempo e o número de vezes em que foi preciso intervir.
- O motor nunca recebe instruções sobre um jogo em particular. Há pedidos reservados, de outro género, que só servem para confirmar que a melhoria é geral.
- Uma alteração só fica se melhorar o resultado sem tornar lentas ou caras as perguntas simples. O que não ajudar é retirado e fica registado.
- A pessoa vê quanto trabalho está a ser feito, pode parar quando quiser e escolhe até onde o Cortex deve insistir.

## O Cortex no computador, na web e no telemóvel, sempre a par (30/12/2026)

**As palavras do dono.** Quando chegar a altura da cloud, criar a versão cloud do Cortex. Como existe o Claude no computador, na web e no telemóvel, com tudo sincronizado. E tem de haver autenticação.

**O que muda em relação ao que já estava escrito.** A visão de 17/12 falava de um servidor opcional, de comando à distância e de projetos partilhados com outras pessoas. Agora há também uma aplicação web e uma móvel, e a mesma pessoa encontra o seu trabalho em qualquer uma.

**O que se mantém.** O Cortex continua a funcionar sem conta. Nada sai do computador sem a pessoa ligar a sincronização. Vem depois da versão 1.

**O que é preciso resolver, por ordem.**

1. **Entrar.** Uma conta por pessoa, com um código por email, e a lista dos dispositivos ligados, para desligar um que se perdeu.
2. **Juntar um dispositivo.** Se o conteúdo vai cifrado, iniciar sessão não chega para o ler: a chave passa de um dispositivo para o outro, por exemplo com um código QR. É preciso uma forma de recuperar quando se perdem todos.
3. **Sincronizar o que é da pessoa:** chats, projetos, notas e tarefas. Mudar a mesma coisa em dois sítios não pode perder nenhuma das versões.
4. **A versão web**, que também abre no telemóvel. Só depois se decide se vale a pena uma aplicação própria para Android e iPhone.
5. **Comandar o computador à distância:** ver uma tarefa, responder a um cartão e pedir trabalho novo.

**Nota crítica.** Na web e no telemóvel não há pastas do computador, nem comandos, nem os modelos locais grandes. É preciso dizer em cada ecrã onde corre o trabalho: num serviço de IA escolhido pela pessoa ou no computador dela, que tem de estar ligado. Numa página web, quem a publica pode mudar o código que recebe a chave, por isso a cifra protege menos do que na aplicação do computador.

**Ligação ao plano:** a proposta `appwrite-shared-projects` serve de base (entrar, cifrar, sincronizar). O comando à distância está em R14.9. A sincronização entre dispositivos, a web e o telemóvel ainda não têm pacote: ganham uma proposta própria depois da versão 1.

## Um armazém de bibliotecas em que se pode confiar (30/12/2026)

**A ideia do dono.** O agente precisa de bibliotecas (Three.js, pacotes de Python, Node.js ou Rust), mas o trabalho isolado não tem internet. Um sistema central, semelhante ao Artifactory da JFrog, geria as dependências de todas as linguagens. Servia também para as acompanhar e para prevenir ataques feitos através de bibliotecas comprometidas.

**O que já se viu.** No mesmo dia, dois jogos pedidos com uma frase, ambos com Three.js, pararam a pedir ajuda para obter a biblioteca. As tarefas de código já têm uma cache de pacotes partilhada, mas ninguém verifica o que entra nela.

**Decidido pelo dono no mesmo dia.** Faz-se antes da versão 1. O armazém é um só para todos os projetos, para não repetir a mesma biblioteca. Tem um ecrã claro para acompanhar as versões em uso e ver se alguma está comprometida ou tem falhas conhecidas (CVE). Antes do código, comparam-se as soluções abertas que existem e escolhe-se a que melhor serve a aplicação e, depois, a versão na cloud.

**A proposta, por validar.** Uma peça pequena dentro do Cortex, e não um servidor para instalar:

- **Uma só porta.** Os comandos isolados continuam sem internet. Chegam apenas ao armazém do Cortex, que vai buscar os pacotes aos registos oficiais e guarda uma cópia. O `npm`, o `pip`, o `uv` e o `cargo` usam-se como sempre.
- **Regras antes de entrar.** O conteúdo confere com a soma que o registo publica. Um pacote denunciado como malicioso não entra. Uma versão publicada há poucos dias espera, e usa-se a anterior.
- **Sem perguntas no caso normal.** O que cumpre as regras entra sem cartão. Pergunta-se no caso duvidoso, com o motivo em palavras simples.
- **Saber o que se usou.** Cada projeto tem a lista das bibliotecas, com versão e origem. Se uma for denunciada mais tarde, o Cortex avisa e diz que projetos a têm.
- **As mais usadas já vêm na aplicação**, para os jogos e as aplicações feitas no chat funcionarem sem internet. O Three.js é a primeira.

**Limites a dizer sempre.** Reduz o risco e não o elimina: um pacote malicioso que ninguém denunciou pode passar. Por isso o isolamento continua. O pedido de um pacote diz ao registo o que se procura, e um nome inventado pode levar dados para fora: contam-se os pedidos, limitam-se e ficam no registo de atividade. Com o Privado ligado só se usa o que já está guardado.

