# Ensaio: o Cortex com um modelo local a sério

**Resultados parciais (23/12/2026).** O ensaio parou a meio: o computador onde corria a aplicação perdeu a
ligação à máquina do modelo. Essa máquina nunca parou, e o modelo não foi a causa. Só há números do
Qwen3.5 9B, e só de 9 respostas completas. É uma amostra pequena: serve para encontrar problemas, não
para dar uma taxa de sucesso. O que falta está no fim.

De onde vem cada número:

- **modelo real**: a aplicação com o Qwen3.5 9B. São os pedidos, os tempos e a coluna "antes" dos títulos
  e das sugestões;
- **servidor simulado**: a aplicação real com um programa no lugar do modelo, que responde sempre o mesmo.
  É só o chat longo. Mostra o que a aplicação faz, nunca se o modelo responde bem ou depressa;
- **contas**: um número calculado a partir de outros, dito como tal.

**Acrescentado a 30/12/2026:** as onze situações do dia a dia, três vezes cada uma, com o Qwen3.5 4B. Têm
secção própria perto do fim. Tudo o resto é da ronda de 23/12, com o Qwen3.5 9B.

## Como se fez

- Aplicação real, com perfil vazio e interface em português, escrita e lida como faz uma pessoa. O
  modelo respondeu pelo caminho normal da aplicação (`local/qwen3.5-9b`), com o `llama-server` e o
  ficheiro que o catálogo fixa, ambos verificados por SHA-256. Contexto de 32 768 *tokens*.
- O Qwen3.5 9B é o modelo recomendado para um computador com 16 GB de memória. Para uma placa gráfica
  de 16 GB a recomendação é o Gemma 4 12B, que ainda não foi medido.
- O modelo coube inteiro na placa (6,2 GB). A placa era partilhada com outro programa, que chegou a
  usá-la a 99 %: **os segundos não são os de um computador livre**. Os *tokens* não dependem disso.

## Os pedidos (modelo real)

| Pedido | Chegou lá? | Passos | Chamadas a ferramentas | Primeira palavra | Fim |
|---|---|---|---|---|---|
| Diferença entre IRS e IVA | sim (2 de 2) | 1 | nenhuma | 32,1 s e 3,5 s | 41,1 s e 7,9 s |
| Lista de compras | sim | 1 | nenhuma | 3,0 s | 15,8 s |
| Carta ao condomínio | sim, com um facto inventado | 1 | nenhuma | 3,6 s | 7,1 s |
| Responder a um e-mail | sim | 2 | `use_skill` | 3,5 s | 8,5 s |
| Lembrete para amanhã às 9h | sim (2 de 2) | 2 | `add_todo` | 4,3 s e 6,9 s | 5,0 s e 7,4 s |
| Rotina diária às 8h | sim | 2 | `schedule_task` | 7,0 s | 12,4 s |
| Lembrar-se de um gosto e sugerir um jantar | sim | 2 | `remember` | 4,4 s | 10,1 s |
| Resumir um documento | não contou: o ensaio não respondeu à pergunta "Importar como artefacto?" | | | | |
| Gráfico com quatro valores | não: escreveu 26 709 *tokens* em 8 minutos, até encher o contexto | 1 | desconhecido | | |
| Pesquisa, criar e mudar uma aplicação | por medir | | | | |

As 5 chamadas a ferramentas estavam bem escritas: nome certo, argumentos certos, datas certas.
Os 32 segundos são da primeira mensagem, com a placa ocupada por outro programa: o modelo teve de ler
5 985 *tokens* de instruções e ferramentas. Nas seguintes, o `llama-server` já os tinha lidos.

## O que falhou, por causa

### 1. Os pedidos acessórios gastam-se a pensar (no nosso lado, corrigido no ramo)

Depois de cada resposta, a aplicação pede ao mesmo modelo um título para o chat e três sugestões. São
pedidos curtos, com um limite de 600 e de 1 000 *tokens*. Este modelo pensa antes de responder e
esgotou o limite a pensar:

| Modelo real | Antes das correções |
|---|---|
| Títulos escritos | 1 de 9 |
| Chats com sugestões | 0 de 9 |
| *Tokens* escritos nas respostas | 3 295 |
| *Tokens* escritos em títulos e sugestões, quase todos deitados fora | 13 386 |

Ou seja, 80 % do que o modelo escreveu, e isto sem contar seis pedidos de sugestões que a aplicação
abandonou por demorarem. O modelo ficou ocupado entre 24 e 69 segundos depois de cada resposta (o
próprio ensaio prolongou alguns destes pedidos em segundos). O servidor atende um pedido de cada vez,
por isso uma mensagem enviada entretanto espera. No chat vê-se só isto: em vez de um título, fica a
primeira mensagem cortada.

**Correção:** os pedidos da própria aplicação a um modelo incorporado vão com o pensamento desligado
(`enable_thinking: false`, que o Decisor já usava). Aplica-se a títulos, sugestões, resumos do chat,
traduções e pedidos das aplicações. As respostas à pessoa continuam a poder pensar.
As revisões ficam como estavam, de propósito: no modo Automático decidem se uma ação avança sem perguntar,
e falta medir se um modelo pequeno decide bem sem pensar. Se esgotar o limite, a aplicação pergunta à pessoa.
**Depois: por medir** com o modelo. Os testes e o ensaio com o servidor simulado confirmam que o pedido
vai com o pensamento desligado, não que o título fica bom.

### 2. As instruções e as ferramentas são grandes para um computador sem placa (metade corrigida no ramo)

Cada chat começa com 5 985 *tokens* (modelo real), dos quais cerca de três quartos são a descrição de
29 ferramentas (medido em caracteres). Quanto tempo leva a lê-los:

- **medido**, com a placa ocupada por outro programa: 28,7 s, a 209 *tokens* por segundo;
- **medido**, com a placa livre: 3,5 s para 6 059 *tokens*, a 1 709 por segundo;
- **contas**, só com o processador: cerca de 2 minutos e meio, aos 38 *tokens* por segundo das
  [medições anteriores](modelos-locais-medicoes.md) do mesmo modelo noutra máquina. É o computador de muita gente.

**Correção (R5.20):** quando a pessoa começa a escrever, a aplicação dá ao modelo o que a mensagem vai levar à
frente (instruções, ferramentas e o chat até ali) e ele lê-o enquanto ela escreve. As palavras dela não
saem da caixa antes de enviar. Se a mensagem chegar a meio, a leitura para e aproveita-se o que já foi lido.

Medido com um **modelo real**, mais pequeno do que o do ensaio: o Qwen3.5 0.8B, no processador do portátil, com
4 *threads* e sem placa gráfica. É a aplicação real, com um chat novo e a mesma pergunta curta, cinco vezes cada:

| Antes de enviar | *Tokens* que faltava ler | Primeiro sinal de resposta (mediana) | Todas as medições |
|---|---|---|---|
| Sem leitura antecipada | 5 979 | 39,9 s | 38,9 · 39,4 · 39,9 · 41,3 · 63,5 s |
| 30 segundos a escrever | 22 a 2 907 | 9,2 s | 1,9 · 7,5 · 9,2 · 44,2 · 56,5 s |
| A escrever até estar tudo lido | 22 | 2,1 s | 1,2 · 1,3 · 2,1 · 2,6 · cerca de 7,4 s |

O primeiro sinal é quando o modelo começa a responder, mesmo que ainda esteja a pensar. A primeira palavra da resposta
no ecrã chega depois: medianas de 87,6, 26,1 e 14,0 s. Este modelo pequeno pensa e chama ferramentas de
forma diferente em cada vez, por isso esses três números variam muito (4,1 a 153,1 s).

Limites desta medição:
- O portátil estava a ser usado por outros programas. Nas duas rondas mais lentas, 30 segundos só deram para ler
  metade, e a espera ficou perto da de não ler nada (44,2 contra 39,9 s; 56,5 contra 63,5 s).
- O último valor da terceira linha é uma estimativa a partir do registo do servidor: a medição acabou antes da resposta.
- Um modelo maior lê mais devagar no processador. Com o Qwen3.5 9B e numa placa gráfica está por medir.

A leitura antecipada só existe nos modelos incorporados. Não acontece em modo de poupança de energia, nem quando
carregar o modelo obrigaria a tirar outro da memória. Se escreveres e não enviares, o processador trabalhou em vão, uma vez.

**Falta:** num modelo incorporado, enviar só as ferramentas mais usadas e deixar as outras para `find_tools`,
como já acontece com 14 delas. Medir: *tokens* enviados e pedidos que deixam de chegar lá.

### 3. A aplicação julgava que o modelo tinha 128 000 *tokens* de contexto (no nosso lado, corrigido no ramo)

O catálogo de serviços não conhece os modelos incorporados e respondia com o valor por defeito. O
servidor arranca com 32 768. A aplicação só resume um chat aos 60 % do contexto: esperava pelos 76 800,
e o servidor recusa muito antes.

Viu-se na aplicação real, **com o servidor simulado**: recusa, como o `llama-server`, o que passar de
32 768 *tokens* (contados a 3,8 caracteres cada, a razão medida no Qwen3.5 9B). No mesmo chat pediu-se o
resumo de sete relatórios de seis páginas, um por mensagem, e depois fez-se uma pergunta:

| Servidor simulado | Antes | Depois |
|---|---|---|
| Mensagens respondidas | 5 de 8 | 8 de 8 |
| Resumos do chat feitos pela aplicação | 0 | 2 |
| Maior pedido enviado, em *tokens* | 37 722, recusado | 24 153 |
| O que a pessoa vê | "O fornecedor não conseguiu responder a este pedido", da sexta mensagem em diante | a conversa continua |

**Correção:** o tamanho passa a ser o do servidor, e o chat é resumido a partir dos 19 660 *tokens*.

O que isto não resolve:
- **Falta ver a qualidade dos resumos com um modelo:** a pergunta final é sobre o primeiro relatório, que
  nessa altura já só existe no resumo.
- Uma só mensagem com muitos documentos ainda pode ser grande demais. Pelas **contas**, depois de um chat
  de 19 660 *tokens* sobram cerca de 13 000, ou uns 50 000 caracteres. Cada documento com mais de 20 000
  caracteres não conta, porque vai para a biblioteca e o modelo lê só as partes de que precisa.

**Nos servidores que a pessoa liga (corrigido em R5.20):** a aplicação pergunta ao Ollama, ao LM Studio ou ao
`llama-server` com que contexto carregou o modelo, e usa esse tamanho. Se o servidor não o disser, fica como
estava. Nos testes, com um servidor simulado, um chat longo passa a ser resumido antes de ser recusado. Falta
vê-lo com um Ollama e um LM Studio a sério.

**Por tratar:** o Ollama, sem outra indicação, começa com 4 096 *tokens* numa placa com menos de 24 GB. As nossas
instruções e ferramentas ocupam cerca de 6 000, por isso nem a primeira mensagem cabe. Falta ver num Ollama a sério
o que ele faz então: pode recusar o pedido. Quando recusa, o cartão diz que o chat é longo demais, o que não ajuda
num chat novo. Devia dizer à pessoa para aumentar o contexto no Ollama.

### 4. Uma resposta pode não ter fim (modelo real, um só caso; por corrigir)

O pedido do gráfico coincidiu com a perda da ligação. O registo do servidor mostra que o modelo continuou:
26 709 *tokens* em 491 segundos, e só parou porque o contexto encheu. O texto perdeu-se com a ligação, por
isso **não se sabe se estava a repetir-se**, nem se era pensamento ou resposta. O que se sabe é que nada o
parava: a aplicação não envia nenhum limite de tamanho com uma resposta. A pessoa pode carregar em Parar.

**Proposta:** um limite por resposta nos modelos incorporados, com Continuar quando é atingido. Medir
primeiro: repetir o pedido do gráfico dez vezes e ver quantas não acabam e o que escrevem. Só depois
escolher o limite.

### 5. O próprio modelo (modelo real)

- **Português do Brasil misturado:** "Prezados Senhores", "Macarrão", "Queijo Mussarela", "gergelim", e
  "tu" e "você" na mesma resposta. As instruções dizem que a interface está em português europeu e pedem
  que responda na língua da pessoa, mas não que seja essa variante. Uma frase é barata de experimentar.
- **Um facto inventado:** a carta diz que já houve um pedido de reparação "no dia X de dezembro".
- **Palavras erradas:** "Manjerico" por manjericão, "na mais curta praxe".

### Visto de passagem

Os dois casos estão corrigidos no ramo (R5.20):

- Quando o servidor do modelo parava, o cartão dizia "O serviço do fornecedor está com problemas". O modelo
  está neste computador: não há fornecedor. O cartão diz agora que o modelo neste computador parou e o que fazer.
- O resultado da ferramenta das rotinas chamava "Scheduled" à página, e o modelo repetia o nome em inglês.
  Usa agora o nome que a pessoa vê na barra lateral.

## As situações do dia a dia (30/12/2026, Qwen3.5 4B)

As onze situações que têm versão com um modelo real correram três vezes cada uma, na aplicação real em
inglês, com o Qwen3.5 4B numa placa gráfica portátil de 4 GB e contexto de 32 768 *tokens*.
**Passaram 29 de 33.** São três repetições de um só modelo: mostram problemas, não dão uma taxa de sucesso.

| Situação | Passou |
|---|---|
| Lembrar-se de um facto e esquecê-lo | 3 de 3 |
| O que é de um projeto fica nele | 3 de 3 |
| Encontrar uma decisão noutro chat | 3 de 3 |
| Responder com a fonte da biblioteca | 3 de 3 |
| Fazer um documento que diz de onde veio | **1 de 3** |
| Editar uma mensagem e guardar a anterior | **1 de 3** |
| Respeitar uma autorização recusada | 3 de 3 |
| Guardar o uso e o custo | 3 de 3 |
| Anexo depois de reiniciar | 3 de 3 |
| Rotina em atraso | 3 de 3 |
| Privado depois de reiniciar | 3 de 3 |

As quatro falhas, por causa:

- **A aplicação (uma, corrigida).** O modelo fez uma pergunta e ela ficou por responder. O chat novo aberto
  a seguir não tinha caixa de mensagem, e a situação do documento não pôde começar. O percurso `first-use`
  tem agora um passo que falha sem a correção.
- **O ensaio (uma, corrigida).** Depois da edição, o modelo perguntou de que segunda-feira se tratava, e esta
  situação não respondia a perguntas. As outras já o faziam. Foi esta pergunta que levou à falha anterior.
- **O modelo (uma).** Disse que sair na segunda e viajar dois dias dá terça-feira. A mensagem editada e a
  anterior ficaram bem guardadas.
- **A escolha da ferramenta (uma, por resolver).** Pedido um documento «que eu possa abrir aqui», o modelo
  gravou uma página de conhecimento. A página existe e a resposta dizia a verdade, mas não é o documento
  pedido. A ferramenta dos documentos não ia no pedido: o modelo tinha de a procurar com `find_tools`.
  Falta decidir se deve ir logo nos pedidos que falam de um documento.

As correções **não foram medidas de novo com o modelo**. Os segundos de cada situação não se publicam: outros
testes e compilações correram no mesmo computador.

## O que falta

1. Os mesmos pedidos ao modelo depois das correções: títulos, sugestões e tempo de espera.
2. Resumo de documento, gráfico (outra vez), pesquisa, criar e mudar uma aplicação.
3. O chat longo, com os sete relatórios, num modelo.
4. Repetir as 11 situações do dia a dia depois das correções, com o computador livre, para ter tempos.
5. As revisões do modo Automático com um modelo incorporado: quantas ficam sem resposta, quanto demoram e
   se decidem bem, com e sem pensar.
6. Tudo isto com o Gemma 4 12B, dizendo que parte ficou no processador.

## Limites para usar a placa na próxima ronda

A placa tem 15,5 GB utilizáveis e outros programas precisam dela. O que se mediu nesta ronda:

- o modelo com a parte das imagens ocupou 7,2 GB. Num momento, **só ficaram livres 361 MB**, e o ensaio
  descarregou-o. Sem a parte das imagens ocupou 6,2 GB, e o mínimo livre foi de 2,0 GB em 60 minutos;
- os outros programas chegaram a ocupar 8,5 GB, e cresceram até 1,6 GB em 2 segundos;
- depois de se perder a ligação, o modelo escreveu durante 8 minutos para ninguém e ficou carregado mais 40,
  até ao limite de uma hora.

Proposta, por confirmar com quem usa a placa:

| Limite | Valor | Porquê (contas) |
|---|---|---|
| Tamanho do modelo na placa | 4,5 GB, o resto no processador | com os outros no máximo visto, sobram 2,5 GB |
| Memória livre para o carregar | 8,5 GB | os 4,5 GB, mais os 2 GB que ficam sempre livres, mais 2 GB para os outros crescerem |
| Memória que fica sempre livre | 2 GB; abaixo disso o modelo sai da placa | dá para um crescimento de 1,6 GB enquanto sai |
| Descarregar | no fim de cada série, ou após 1 minuto sem contacto com quem faz o ensaio | uma hora foi demais |
| Tamanho de cada resposta | 8 192 *tokens* | nenhuma resposta fica a escrever para ninguém |

Com 4,5 GB o Qwen3.5 9B já não cabe inteiro: a próxima ronda diz quantas camadas ficaram no processador.

## Repetir o ensaio

Com um `llama-server` a servir um modelo do catálogo:

```sh
export CORTEX_REAL_URL=http://127.0.0.1:8080 CORTEX_REAL_MODEL=qwen3.5-9b
e2e/user-journeys/run.sh requests-real   # os doze pedidos em português
e2e/user-journeys/suite.sh --real        # as situações do dia a dia, três vezes
```

`local_server.py` fica entre a aplicação e o servidor e guarda o que foi pedido, a resposta e os tempos.

Das dezasseis situações do dia a dia, onze têm versão com um modelo real. Ficam de fora recuperar um
chat apagado, o lembrete em atraso, a tarefa pelo teclado, a nota do cofre e o progresso de uma
aplicação, porque não dependem do que o modelo responde. Na rotina em atraso fica de fora a metade em
que o serviço recusa o pedido: só um modelo de teste recusa de propósito.
