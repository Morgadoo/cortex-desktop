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

### 2. As instruções e as ferramentas são grandes para um computador sem placa (por corrigir)

Cada chat começa com 5 985 *tokens* (modelo real), dos quais cerca de três quartos são a descrição de
29 ferramentas (medido em caracteres). Quanto tempo leva a lê-los:

- **medido**, com a placa ocupada por outro programa: 28,7 s, a 209 *tokens* por segundo;
- **medido**, com a placa livre: 3,5 s para 6 059 *tokens*, a 1 709 por segundo;
- **contas**, só com o processador: cerca de 2 minutos e meio, aos 38 *tokens* por segundo das
  [medições anteriores](modelos-locais-medicoes.md) do mesmo modelo noutra máquina. É o computador de muita gente.

**Proposta, por ordem:**
1. Ler as instruções e as ferramentas quando a pessoa abre o chat ou começa a escrever, e não quando
   envia. Medir: segundos até à primeira palavra da primeira mensagem, com e sem a leitura antecipada.
2. Num modelo incorporado, enviar só as ferramentas mais usadas e deixar as outras para `find_tools`,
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
- O mesmo engano existe com Ollama, LM Studio e outros servidores ligados pela pessoa. Aí o tamanho não é
  conhecido, e o caminho é perguntá-lo ao servidor.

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

- Quando o servidor do modelo para, o cartão diz "O serviço do fornecedor está com problemas". O modelo
  está neste computador: não há fornecedor.
- O resultado da ferramenta das rotinas chama "Scheduled" à página, e o modelo repete o nome em inglês.

## O que falta

1. Os mesmos pedidos ao modelo depois das correções: títulos, sugestões e tempo de espera.
2. Resumo de documento, gráfico (outra vez), pesquisa, criar e mudar uma aplicação.
3. O chat longo, com os sete relatórios, num modelo.
4. As 11 situações do dia a dia, três vezes cada uma.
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
