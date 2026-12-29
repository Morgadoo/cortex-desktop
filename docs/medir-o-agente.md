# Medir o agente de código

**18 de dezembro de 2026** · Pacotes R13.1 e R13.3 do [plano](plano-de-implementacao.md), change `harness-bench`. Mede o agente de código do Cortex com o método da [Harness Leaderboard](https://huggingface.co/spaces/harness-hub/harness-leaderboard), com o mesmo modelo, e compara-o com o primeiro da tabela (Pi com o plugin Oppi) corrido na mesma máquina.

## 1. Como a tabela mede

Verificado no código do Space (versão v0.1.19: `hlb/config.py`, `hlb/scoring.py`, `hlb/worker.py`, `hlb/data/*.json`) e no balde público de resultados. Onde as notas antigas estavam erradas, diz-se.

- **Duas provas.** Terminal-Bench 2.1, **87 tarefas** (as 89 do repositório `harbor-framework/terminal-bench-2-1` no commit `d49e28f1`, menos `qemu-startup` e `qemu-alpine-ssh`), e DeepSWE v1.1, **108 tarefas** (não 111: as 113 do `datacurve-ai/deep-swe` no commit `0b9fabbb`, menos 5 excluídas). 195 tarefas ao todo.
- **Harbor**, com 3 tentativas por tarefa (`ATTEMPTS = {"full": 3}`), sem novas tentativas da mesma tentativa. Uma falha de infraestrutura repete-se até duas vezes e depois sai da conta.
- **Sem pessoa, dentro do contentor da própria tarefa.** Cada tentativa corre numa sandbox com o ambiente da tarefa. Nada limita passos, tokens ou custo por tarefa; o limite é o tempo da tarefa (cerca de 15 min no Terminal-Bench, 90 min no DeepSWE). O Terminal-Bench tem internet; o DeepSWE corre sem rede desde 23/10.
- **Pontuação.** A ordem principal é a **média das duas taxas de resolução**, com intervalo de confiança de 95 %. O "Overall" (vista por omissão) é **70 % desempenho + 30 % custo**, os dois **relativos aos outros arneses da mesma vista**: desempenho = 100 × média / melhor média; custo = 100 × custo por tentativa mais barato / o do arnês. O leitor pode mudar o peso.
- **Custo.** Tokens de cada tentativa, contados por um proxy dentro da sandbox, aos preços da tabela (o fornecedor admitido mais barato). GLM-5.3-Flash: **0,15 / 0,03 / 0,50 USD** por milhão de tokens de entrada / entrada em cache / saída. DeepSeek-V4.1-Flash: 0,20 / 0,006 / 0,60.
- **Modelos.** GLM-5.3-Flash e DeepSeek-V4.1-Flash com esforço de raciocínio **low e high** (aceitam também max, não corrido), Flint (esforço por omissão), Inkling 2 Mini (max) e Qwen4-35B-A3B (high). O proxy impõe o esforço em cada chamada.
- **Batota conta como falha**: ir buscar os testes escondidos, a solução, a correção ao repositório original, ou a conversa de outro agente. Cada trajetória é verificada (`atif-scan`).
- **Aviso de sobreajuste**: a própria tabela diz, ao lado do Oppi, que ele foi desenhado a partir das trajetórias **das mesmas tarefas que pontua**, por isso o seu resultado não é uma medida independente; no Flint as mesmas mudanças ajudam no Terminal-Bench e tiram pontos no DeepSWE.

Números publicados (GLM-5.3-Flash, esforço high; resolução média / Terminal-Bench / DeepSWE / USD por tentativa):

| Arnês | Média | TB 2.1 | DeepSWE | USD/tentativa |
|---|---|---|---|---|
| Oppi (Pi + plugin) | 70,5 % | 77,0 % | 63,9 % | 0,195 |
| Bionic | 69,0 % | 74,3 % | 63,6 % | 0,193 |
| goose | 67,7 % | 74,3 % | 61,1 % | 0,173 |
| OpenCode | 66,0 % | 72,0 % | 59,9 % | 0,163 |
| Pi | 65,1 % | 70,9 % | 59,3 % | 0,153 |
| mini-swe-agent | 63,9 % | 67,0 % | 60,8 % | 0,224 |
| OpenHands SDK | 62,9 % | 70,9 % | 54,9 % | 0,169 |
| Claude Code | 61,1 % | 65,1 % | 57,1 % | 0,180 |

## 2. Como correr o nosso

Tudo está em `e2e/harness-bench/`. Uma vez por máquina: Harbor 0.29 num venv, os repositórios das tarefas e o do Oppi clonados em `~/.cache/cortex-agents/harness-bench/research/`, e o Cortex empacotado com `bundle.sh` (dentro da toolbox onde foi compilado). Depois, o medidor e uma corrida:

```bash
# o medidor: a chave do gateway fica deste lado; os contentores só levam o token desta ronda
export METER_TOKEN=$(openssl rand -hex 16)
UPSTREAM=$OPENAI_BASE_URL UPSTREAM_KEY=$OPENAI_API_KEY e2e/harness-bench/meter.py \
  --log ~/.cache/cortex-agents/harness-bench/runs/meter.jsonl --effort high --budget 15 &

# uma corrida: arnês (cortex, oppi ou pi), prova (tb ou deepswe), nome, tarefas
e2e/harness-bench/run.sh cortex tb ronda-1 fix-git regex-log pypi-server

# a tabela por tarefa (com a da Harness Leaderboard ao lado) e os sinais de falha por tentativa
e2e/harness-bench/summarize.py --runs ~/.cache/cortex-agents/harness-bench/runs \
  --job cortex=ronda-1 --board ~/.cache/cortex-agents/harness-bench/research/bucket/results
e2e/harness-bench/analyze.py --runs ~/.cache/cortex-agents/harness-bench/runs --job ronda-1
```

`HB_ATTEMPTS=3` dá as 3 tentativas da tabela; `HB_CONCURRENT` quantas correm ao mesmo tempo; `HB_MODEL`, `HB_METER_PORT` e `HB_PRICES` mudam de modelo (o Opus correu assim, num segundo medidor com `--prices 4,0.4,20`). Uma tentativa em que o endpoint do modelo falhou (sem ligação, 5xx esgotados, 429) sai da conta, como as "infra-excluded" da tabela, e aparece como `E`.

O que corre dentro do contentor é a própria app, sem janela:

```bash
cortex-desktop -p --code /app --task-file tarefa.md --unattended-container \
  --model llamacpp/zai-glm-5-3-flash --prices 0.15,0.03,0.50 --output-dir /logs/agent
```

O mesmo ciclo de turnos e as mesmas ferramentas de uma tarefa de código na app (ler, procurar, editar com recusa do ambíguo, `run`, comandos em segundo plano, detetor de "preso"), em Automático. `--unattended-container` aprova tudo **e só arranca dentro de um contentor** (`/.dockerenv` ou `/run/.containerenv`). Sem ele, no computador, o `-p --code` trabalha num worktree temporário, com os comandos na caixa de areia e tudo o que pediria aprovação recusado; os dados e o checkout da pessoa não mudam. O `report.json` traz chamadas ao modelo, cada passo, ferramentas falhadas, empurrões e paragem do detetor, tokens (com cache), custo, tempo e a resposta final.

**O medidor** (`meter.py`) faz o papel do proxy da tabela para todos os arneses da mesma forma: conta os tokens de cada tentativa, impõe o mesmo esforço, corta ao chegar ao orçamento, e esconde três diferenças do gateway em relação à OpenAI que partiriam uns arneses e não outros (respostas com partes de "thinking" numa lista, `reasoning_content` em mensagens antigas, campos que o gateway recusa como `store`).

No Linux, o `run` em bubblewrap vê as ferramentas de desenvolvimento e a cache do registo do Cargo só para leitura. Cada comando em primeiro plano recebe um repositório Git temporário. Faz `git add` e `git commit` no mesmo comando. O Cortex verifica os objetos e o histórico do ramo da tarefa e reconstrói o índice. Se não conseguir preparar o Git, avisa uma vez e executa o comando sem acesso ao histórico. Os comandos em segundo plano não têm acesso ao Git da tarefa. O relatório inclui as alterações desde o início da tarefa. Sem `--keep`, o Cortex apaga o worktree e o ramo `cortex/headless-…`. O worktree fica se tiver ficheiros que não estão em nenhum commit nem no relatório, como um `.env` ignorado pelo Git, ou se o agente saiu do ramo dele e fez commits que o relatório não mostra. Nesse caso, o relatório diz onde está, em `kept`. Podes desligar a cópia de dependências em **Avançado** no repositório.

## 3. O piloto

**Condições.** Modelo `zai-glm-5-3-flash` do gateway (o mesmo modelo da tabela, mas por outro fornecedor), esforço `high` imposto pelo medidor, contentores podman neste computador, os mesmos limites de tempo das tarefas. Cortex e Oppi (Pi 1.2.0 + plugin, a versão do topo da tabela) com o mesmo modelo, as mesmas tarefas e o mesmo medidor. Custos aos preços da tabela.

**Tarefas.** Terminal-Bench 2.1: `fix-git`, `cobol-modernization` (fáceis); `regex-log`, `openssl-selfsigned-cert`, `log-summary-date-ranges`, `pypi-server`, `kv-store-grpc`, `filter-js-from-html` (médias); `configure-git-webserver`, `cancel-async-tasks` (difíceis). DeepSWE v1.1: `tomlkit-toml-table-converters`, `httpx-deterministic-cookie-store`, `returns-validated-error-accumulation`, `dasel-html-document-format`, `fastapi-implicit-head-options`, `tengo-destructuring-bindings`, `etree-xml-diff-patch`, `expr-try-catch-errors`, `httpx-streaming-json-iteration`, `superjson-error-stack-serialization` (taxa de todos os arneses da tabela de 96 % a 13 %). Trajetórias em `~/.cache/cortex-agents/harness-bench/runs/` (`pilot-*`, `glm-*`, `opus-*`; as rondas estragadas pela rede, em `aborted/`).

### Terminal-Bench 2.1: 3 tentativas por tarefa

| Tarefa | Cortex | Oppi aqui | Oppi na tabela | Todos os arneses na tabela |
|---|---|---|---|---|
| cancel-async-tasks | 0/3 | 1/3 | 1/3 | 63 % |
| cobol-modernization | 0/3 | 3/3 | 3/3 | 84 % |
| configure-git-webserver | 1/3 | 1/3 | 3/3 | 63 % |
| filter-js-from-html | 2/3 | 2/3 | 1/3 | 17 % |
| fix-git | 3/3 | 3/3 | 2/3 | 99 % |
| kv-store-grpc | 2/3 | 3/3 | 2/3 | 61 % |
| log-summary-date-ranges | 3/3 | 3/3 | 3/3 | 96 % |
| openssl-selfsigned-cert | 2/3 | 2/3 | 3/3 | 88 % |
| pypi-server | 3/3 | 3/3 | 3/3 | 57 % |
| regex-log | 2/3 | 2/3 | 3/3 | 97 % |
| **Total** | **18/30 (60 %)** | **23/30 (77 %)** | **24/30 (80 %)** | |
| **USD por tentativa** | **0,027** | **0,022** | **0,025** | |

O Oppi aqui (77 %) fica perto do Oppi na tabela (80 %) nestas tarefas: a montagem reproduz a tabela, e a diferença para o Cortex é do arnês, não da máquina.

### DeepSWE v1.1: 1 a 2 tentativas por tarefa

| Tarefa | Cortex | Oppi aqui | Oppi na tabela | Todos |
|---|---|---|---|---|
| dasel-html-document-format | 0/2 (97 % e 0 % dos testes novos) | 0/2 (97 %, 0 %) | 3/3 | 81 % |
| etree-xml-diff-patch | 0/2 (0 %, 92 %) | 0/2 (98 %, 0 %) | 2/3 | 51 % |
| expr-try-catch-errors | 0/1 | 0/1 | 2/3 | 36 % |
| fastapi-implicit-head-options | 0/2 | 1/2 | 3/3 | 77 % |
| httpx-deterministic-cookie-store | 0/1 | 1/1 | 3/3 | 96 % |
| httpx-streaming-json-iteration | 0/1 (99 %) | 0/1 (98 %) | 1/3 | 21 % |
| returns-validated-error-accumulation | 0/1 | 1/1 | 3/3 | 91 % |
| superjson-error-stack-serialization | 0/1 (85 %) | 0/1 | 2/3 | 13 % |
| tengo-destructuring-bindings | 0/1 | 0/1 | 2/3 | 64 % |
| tomlkit-toml-table-converters | – (429 do gateway) | 0/1 | 3/3 | 96 % |
| **Total** | **0/12** | **3/13 (23 %)** | **24/30 (80 %)** | |
| **USD por tentativa** | **0,34** | **0,22** | **0,26** | |

O DeepSWE dá o ponto só quando passam **todos** os testes novos; entre parênteses, a parte que passou quando não foi zero. O Cortex chegou perto quatro vezes (85 % a 99 %). Aqui o Oppi também fica muito abaixo do que tem na tabela (23 % contra 80 %), com as mesmas paragens a meio que o Cortex (secção 4): o modelo do gateway, com o seu "high" (que pensa menos do que o modelo por omissão, ver cuidados), é mais fraco no DeepSWE do que o da tabela. Com 13 tentativas válidas, a diferença Cortex–Oppi no DeepSWE não é estatisticamente firme; a do Terminal-Bench (60 % contra 77 %, 30 tentativas cada) é.

### Opus 5.5 no Cortex (orçamento à parte de 25 USD)

Corrido nas 10 tarefas DeepSWE: **nenhuma tentativa terminou**. Oito caíram por falhas do gateway nos primeiros minutos (pedidos que ficavam 40–90 s sem resposta e eram cortados; o medidor passou a mandar os cabeçalhos logo e um sinal a cada 10 s, e a tentar de novo do seu lado, mas já tarde para essas oito). As duas que correram até ao fim do orçamento (`tengo`, 86 chamadas, 57 min; `tomlkit`, 52 chamadas, 58 min) ainda estavam a explorar quando o medidor cortou, aos **25,54 USD** (0,54 acima do teto: chamadas já em curso). Cada chamada do Opus custou em média 0,14 USD e escreveu 3.700 tokens; uma tarefa DeepSWE completa ficaria em 10–15 USD. As tarefas do Terminal-Bench que o Cortex falhou ficaram por correr com o Opus. O que se aproveita é a ordem das ações nos primeiros 50 passos (secção 6).

## 4. Porque falha o Cortex: causas medidas nos registos

Medido com `analyze.py` sobre as 43 tentativas válidas do Cortex e as 43 do Oppi com o GLM, comparando, tarefa a tarefa, com a trajetória do Oppi.

| # | Causa | Tentativas do Cortex | Prova |
|---|---|---|---|
| 1 | **O modelo responde sem texto e sem ferramenta, e a volta acaba** | 9 (7 no DeepSWE, 2 no TB) | A última resposta tem 34–101 tokens só de pensamento ("Let me look at the model map API…") e `finish_reason: stop`. O Cortex aceita-a como resposta final (vazia). Exemplos: `dasel` (20 passos, 0 edições), `returns` (30, 0), `httpx-deterministic` (20, 5), `etree` no piloto (2 passos), `fastapi` no piloto e `cobol` ("Now the crucial test…") |
| 2 | **Os testes do repositório correm tarde ou nunca** | DeepSWE: 98 corridas de testes em 13 tentativas, contra 200 do Oppi | Primeira corrida de testes: `httpx-streaming` no passo 157 de 194 (Oppi: 20); `superjson` 88; `fastapi` (305 chamadas, 44 edições) e `tengo` (416 chamadas, 40 edições) nunca. As três quase-vitórias (85–99 %) são falhas de verificação: faltavam 1–4 testes |
| 3 | **Serviços em segundo plano morrem quando o Cortex sai** | 2–3 (kv-store-grpc, configure-git-webserver) | Arrancados com `terminal_start`, que mata o processo ao fechar (`kill_on_drop` e stdout por cano). No fim do Cortex o servidor desaparece e o verificador recebe "HTTP 000". O Oppi diz no prompt para usar `nohup … > log 2>&1 &` e passa |
| 4 | **Comandos cortados aos 30 s** | 39 cortes (28 no DeepSWE) contra 20 no Oppi | `run` tem 30 s por omissão; `go build`/`go test` passam disso (24 cortes só em `dasel`). O Oppi usa 300 s e diz-o na descrição |
| 5 | **Leituras em JSON com escapes** | todas | `fs_read` de um ficheiro inteiro devolve `{"content": {"content": "…\n…\"…"}}`, sem números de linha; `run` devolve stdout dentro de JSON. Um modelo fraco lê e copia pior texto com `\n` e `\"` (em `returns` o próprio modelo escreve "fs_read truncates oddly" e passa a usar `cat`). O Oppi devolve texto simples, e um diff numerado depois de cada edição |
| 6 | **Limites do Cortex que a tabela não tem** | 2 (tengo: 200 passos; fastapi: 30 min) | As tarefas de código têm 200 passos, 30 min e 2 USD por volta. No último passo o histórico vira texto "[called tool …]" e o modelo imita-o (escreve uma chamada como texto). O DeepSWE dá 90 min |
| 7 | **Chamadas paralelas do "Decisor"** | 47 % das chamadas (172 de 366 no TB) | Cada ação com efeito leva uma pergunta curta ao modelo ("ALLOW / ASK"), mesmo num contentor onde tudo é aprovado. Custa pouco (6 %), mas duplica as chamadas e a latência |
| 8 | **Prompt e ferramentas mais pesados** | todas | Primeira chamada: 3.051 tokens (Cortex) contra 1.142 (Oppi); 10 ferramentas contra 4 |
| 9 | **Resultados antigos apagados** | DeepSWE longas | Só os 8 resultados mais recentes vão inteiros; os mais antigos ficam com 600 caracteres. Em `httpx-streaming` o Cortex releu 16 vezes ficheiros já lidos; parte da cache do fornecedor perde-se (74 % de entrada em cache no Cortex contra 86 % no Oppi) |
| 10 | **Pensamento sem fim** | 1 (regex-log) | Uma só resposta de 930 s só de pensamento, até ao limite da tarefa. O Cortex não manda `max_tokens` nas tarefas de código; o Oppi manda 32.768 |

Não apareceram como causa: falhas de edição (11 no TB, 9 no DeepSWE, todas recuperadas), erros de formato nas chamadas de ferramentas (nenhum fora do último passo da causa 6), contexto cheio ou compactado (máximo 106 k tokens, sem compactação), nem ficheiros errados (o Cortex encontrou os sítios certos em todas as tarefas DeepSWE que examinei). A lógica errada pesa em `cancel-async-tasks` (os dois arneses falham) e nas quase-vitórias.

**Por tarefa, onde o Cortex se perdeu e o Oppi não:**
- `cobol-modernization` (Oppi 3/3, Cortex 0/3): o Cortex estuda o COBOL, faz testes de bordo, mas acaba com narração ("Now the crucial test…") sem nunca escrever `program.py`; o Oppi escreve o programa ao fim de ~20 passos e depois compara saídas.
- `kv-store-grpc`, `configure-git-webserver`: servidor morto no fim (causa 3).
- `regex-log`: a tentativa falhada é a do pensamento sem fim (causa 10); as outras duas passam.
- `returns`, `httpx-deterministic` (Oppi 1/1 cada): o Cortex parou com resposta vazia aos 20–30 passos (causa 1); o Oppi seguiu até 130–220 passos, a correr os testes a cada mudança.
- `fastapi` (Oppi 1/2): o Cortex editou 44 vezes sem correr a suíte e foi cortado aos 30 min; o Oppi correu os testes 41 vezes.
- `dasel`, `etree`, `httpx-streaming`, `superjson`: o Cortex acabou e fez commit, com 85–99 % dos testes novos; o Oppi falhou do mesmo modo nas mesmas tarefas. O que falta aqui é verificar contra a especificação (ler os testes existentes, escrever os que a tarefa pede) antes de dizer "feito".

## 5. O que o Oppi faz que o Cortex não faz

Lido no `README.md` e em `extension/oppi.ts` do Oppi (sem licença: só ideias, nenhum código copiado). Cada linha do Oppi vem de uma falha vista nas trajetórias da tabela.

| Oppi | Cortex hoje |
|---|---|
| Prompt de ~820 tokens com ferramentas: "Ninguém vai responder: trabalha até a tarefa estar feita, verifica, depois resume" | Prompt de código curto (~250 tokens de regras), mais o resto do sistema; 3.051 tokens na primeira chamada |
| Só 4 ferramentas (`bash`, `read`, `edit`, `write`), listadas no prompt | 10 ferramentas (leitura, procura, escrita, edição, `run`, `terminal_*`, `read_tool_output`…) |
| `bash`: 300 s por omissão, dito na descrição; ao fim do tempo, SIGINT ao grupo e SIGKILL só ao que sobra em primeiro plano, por isso os servidores em segundo plano sobrevivem | `run`: 30 s; `terminal_start` mata o processo ao sair |
| Saída para ficheiro, não cano; cortada a 12.000 caracteres, 1/3 do início e 2/3 do fim (o último erro está no fim em 66 % dos casos), com o caminho da saída completa e dicas `grep -n` / `sed -n`; barras de progresso (`\r`) colapsadas | Saída até 256 KB por chamada, dentro de JSON; corte a 24.000 caracteres no contexto, com a saída completa guardada para `read_tool_output` |
| `edit` devolve as linhas mudadas com números (o diff do Pi), o que corta as releituras | `fs_edit` devolve as linhas mudadas (já feito no R3.19) |
| Aceita nomes de argumentos de outros arneses (`file_path`, `cmd`…) e, quando falta um, lista todos os parâmetros | Recusa com a mensagem do validador |
| "Servidores e trabalhos longos em segundo plano: `nohup CMD > /tmp/NAME.log 2>&1 &`" | Nada no prompt sobre serviços que devem ficar a correr |
| Mantém o pensamento das respostas anteriores (o Pi repete-o ao modelo) | O pensamento antigo não volta ao modelo (o gateway recusa-o) |
| Sem pedidos paralelos | Decisor em cada ação |

Nem o Oppi trata a resposta vazia (causa 1): o Pi também acaba a volta, e foi assim que o Oppi falhou 6 das suas 13 tentativas DeepSWE. É aqui que o Cortex pode passar à frente.

## 6. O que o Opus faz que o modelo fraco não faz, e como o arnês o compensa

O raciocínio do Opus não é visível; compara-se o que é: a ordem das ações, o texto, os tokens. Com as trajetórias parciais do Opus no mesmo arnês (`opus-dswe-cortex`: 2 a 52 passos por tarefa) contra as do GLM no Cortex e no Oppi, nas mesmas tarefas:

| Ponto de decisão | Opus | GLM |
|---|---|---|
| Ver como os testes do projeto são escritos | lê os auxiliares de teste cedo (`tengo` passo 16: `expectCompileError`, `traceCompile`; `dasel` 3; `superjson` 2; `returns` corre os testes no passo 5) | Cortex: `tengo` nunca; testes quase sempre depois de editar |
| Observar o comportamento atual antes de mudar | escreve um script de sonda (`tomlkit` passo 7: `/tmp/insp.py` sobre ficheiros TOML de exemplo; `fastapi` passo 10: lê o código do Starlette instalado, de que o comportamento depende) | `tomlkit` passo 36; `fastapi` só lê o próprio repositório |
| Juntar leituras | 3–5 leituras num só comando (`sed -n …; grep -n …; sed -n …`) | uma leitura por passo; `tengo`: 213 chamadas |
| Parar | só com texto final | para com uma resposta vazia a meio (causa 1) |
| Custo | 0,14 USD e 3.700 tokens de saída por chamada; exploração longa (52 passos em `tengo` sem editar) | 0,002 USD por chamada |

O apoio do arnês que seguraria o modelo fraco no caminho do Opus, ordenado pelo número de tentativas falhadas que plausivelmente resolveria (das 25 do Cortex com o GLM):

1. **"Continua" em vez de acabar** (9): resposta sem texto e sem ferramenta, ou só com uma frase de intenção ("Now…", "Let me…", termina em ":"), não fecha a volta; o arnês devolve "Paraste sem chamar nenhuma ferramenta. Faz a chamada que planeaste, ou escreve o resumo final se terminaste", até 3 vezes.
2. **Portão "verificar antes de dizer feito"** (6: as quatro quase-vitórias, `fastapi`, `tengo`): antes da resposta final de uma tarefa de código, se houve edições e a suíte de testes não correu depois da última, o arnês pede para a correr; o comando de testes é descoberto pelo arnês (`go.mod` → `go test ./...`, `pyproject.toml` → `pytest`, `package.json` → `npm test`) e dito no prompt desde o início.
3. **Serviços que ficam vivos** (3): `terminal_start` sem `kill_on_drop` e com saída para ficheiro, ou uma linha no prompt como a do Oppi; no contentor, os processos lançados sobrevivem à saída.
4. **Leituras em texto, numeradas** (todas, sem número certo): `fs_read` e `run` devolvem texto simples com números de linha e um cabeçalho curto, nunca JSON com escapes.
5. **Tempo de comando de 300 s e saída com cabeça e cauda** (39 cortes): igual ao Oppi, dito na descrição da ferramenta.
6. **Sonda e testes cedo** (`tomlkit`, `tengo`, `fastapi`): uma regra do prompt de código ("antes de mudar, vê como os testes existentes são escritos e corre-os; para comportamento pouco claro, escreve um script pequeno que o mostre") e um mapa do repositório (ficheiros e símbolos) na primeira mensagem, para o modelo não gastar 30 passos a ler às cegas.
7. **Limites de contentor iguais aos da tarefa** (2): em `--unattended-container`, sem 200 passos nem 30 min; só o tempo da tarefa e o orçamento.
8. **`max_tokens` por chamada** (1): 32.768 nas tarefas de código, como o Oppi, para um pensamento sem fim acabar.

A ideia do dono de "tratar o agente como uma pessoa com boas ferramentas" cabe aqui: o que um programador tem e o modelo não tem é exatamente o 2 (correr os testes como hábito), o 4 (um editor com números de linha), o 6 (um mapa do projeto, uma consola para experimentar) e, a seguir, diagnósticos do compilador depois de cada edição (um `go vet`/`tsc`/`ruff` rápido sobre o ficheiro mudado, devolvido com o diff). Estas são ferramentas que se dão ao modelo, não regras que se lhe pedem.

## 7. As 5 melhorias com mais peso

1. **"Continua" em vez de acabar com uma resposta vazia ou só de intenção** (causa 1, 9 tentativas; o Oppi também não o faz).
2. **Portão de verificação com o comando de testes descoberto pelo arnês** (causa 2, as quase-vitórias e as longas sem testes).
3. **Processos em segundo plano que sobrevivem ao fim**, e 300 s por omissão em `run` (causas 3 e 4).
4. **Resultados de ferramentas em texto simples e numerado**, sem JSON com escapes (causa 5).
5. **Num contentor sem ninguém: sem Decisor, sem os limites de 200 passos e 30 min, com `max_tokens`** (causas 6, 7 e 10).

Cada uma mede-se a seguir com a mesma ronda: `run.sh` sobre estas 20 tarefas, 3 tentativas, e `summarize.py` contra este piloto.

## 8. Custo de uma ronda completa

A tabela corre **195 tarefas × 3 tentativas = 585 tentativas por arnês**.

- **Dinheiro (GLM-5.3-Flash):** pelo piloto, ~0,03 USD por tentativa no Terminal-Bench e ~0,34 no DeepSWE (o Cortex); 87 × 3 × 0,03 + 108 × 3 × 0,34 ≈ **118 USD por arnês**, perto dos 0,20 USD por tentativa da tabela (~114 USD). Cortex e Oppi juntos: ~230 USD.
- **Tempo:** o DeepSWE leva 20–60 min por tentativa e o Terminal-Bench 2–15 min. Com 4 tentativas em paralelo neste computador: ~2,5 dias por arnês.
- **Disco:** as imagens das 195 tarefas ocupam ~130 GB; mais as trajetórias (~1 GB por arnês).
- **Opus:** ~10–15 USD por tarefa DeepSWE neste arnês; uma ronda completa passaria de 3.000 USD. Para comparar com um modelo forte, chega uma amostra pequena.

## 9. Cuidados

- **Amostra pequena.** 10 tarefas por prova, 1–3 tentativas: o intervalo de confiança de 18/30 vai de ~42 % a ~75 %. A diferença no Terminal-Bench é real; no DeepSWE, o sinal está nas causas medidas, não na taxa.
- **Sobreajuste.** Estas 20 tarefas estão na tabela. Corrigir o Cortex até passar nelas não prova nada: as melhorias da secção 7 vêm de causas gerais e medem-se depois em tarefas que não serviram para as escolher (as outras 175).
- **Não é o mesmo fornecedor.** O GLM do gateway não passou nenhum teste de equivalência com o da tabela. O seu `high` pensa menos do que o seu esforço por omissão (217 contra 1.286 tokens de raciocínio numa pergunta de teste), o que pode explicar o Oppi abaixo da tabela no DeepSWE.
- **O caminho do Cortex é outro.** O Cortex fala com o gateway pela via Chat Completions (`llamacpp`), porque a via Responses do gateway falha com o pensamento; o medidor ainda apaga do histórico o pensamento antigo e campos que o gateway recusa, para os dois arneses.
- **A rede deste computador falhou** três vezes durante o piloto (o espaço de rede partilhado do podman rootless deixou de responder; respostas do gateway que demoravam a chegar; 503 e 429 do gateway). Essas tentativas estão fora da conta (`E`); o kit agora tenta de novo do lado do medidor e mantém a ligação viva.

## 10. Casos deste repositório (R13.1b)

`e2e/harness-bench/repo_eval.py` mede se uma alteração ao agente o melhora **no nosso código**. São quinze casos históricos, fixados em `repo-cases.json`: commit de partida, pedido, teste e comando do avaliador, e o número mínimo de testes que têm de passar. Cada um falha no commit de partida e passa com a correção histórica.

Há dez casos de interface (dois em ficheiros grandes e três de textos e traduções), um de um script em Node, um de Python, um de folhas de estilo e dois em Rust. O plano de 18/12 pedia quatro em Rust e dois com um serviço ou teste longo: há dois em Rust, que são os lentos (cerca de 2,5 minutos cada para provar), e nenhum com serviço.

```bash
# precisa de node_modules; na toolbox
python3 -B e2e/harness-bench/repo_eval.py --prove --rust          # os casos ainda provam?
python3 -B e2e/harness-bench/repo_eval.py --test voice-fenced-code --tree <cópia alterada>
python3 -B e2e/harness-bench/repo_eval.py --run --out <pasta fora do repositório> \
  --agent-bin src-tauri/target/debug/cortex-desktop --model <fornecedor/modelo> --model <outro>
python3 -B e2e/harness-bench/repo_eval.py --report --out <a mesma pasta>
```

- **Quem julga.** O teste e o comando são os do avaliador. As alterações do candidato a `package.json`, `tsconfig*.json`, ao executor dos testes, a `node_modules` ou ao próprio teste ficam de fora e são registadas (`protected_changed`).
- **Isolamento.** O comando corre em Bubblewrap, sem rede, sem a pasta pessoal, com a árvore só de leitura e com limite de tempo. Sem Bubblewrap não corre.
- **Rondas.** Duas por modelo, e só os modelos passados em `--model`. O agente trabalha num repositório novo, sem histórico. Falhas do modelo, da rede ou das definições ficam como `unusable`; o relatório lista essas e as `missing` e sai com erro enquanto houver alguma. `--retry` repete as `unusable` e conserva o custo da tentativa anterior.
- **Limites.** Código feito para falsificar a saída do teste dentro do próprio processo não é detetado; o `diff.patch` fica para revisão. O agente pode ler outras pastas do computador até onde a sua caixa de areia deixar, incluindo um checkout deste repositório com a solução: para resultados cegos, corre numa conta ou máquina sem ele.

**Primeira ronda real (22/12/2026).** Só `openai/claude-haiku-5-5`, através de um servidor compatível com OpenAI, com a versão do ramo `integration/reliability-1222` em Linux e os limites por omissão (900 s, 40 chamadas, 0,50 USD por tentativa). O segundo modelo da tarefa 4.1, o local, não correu.

| Caso | Ronda 1 (estado, tempo do agente, tokens, USD) | Ronda 2 |
|---|---|---|
| `voice-fenced-code` | passou, 127 s, 649 mil, 0,021 | passou, 273 s, 385 mil, 0,017 |
| `project-row-repositories` | passou, 173 s, 531 mil, 0,015 | passou, 87 s, 435 mil, 0,014 |
| `wizard-changed-purpose` | passou, 69 s, 449 mil, 0,013 | passou, 229 s, 548 mil, 0,015 |
| `sent-not-unanswered` | passou, 223 s, 695 mil, 0,019 | passou, 154 s, 1492 mil, 0,035 |
| `composer-new-task` | passou, 147 s, 1946 mil, 0,038 | passou, 165 s, 887 mil, 0,021 |
| `specific-template-first` | passou, 46 s, 170 mil, 0,007 | passou, 60 s, 194 mil, 0,008 |
| `sound-setting-name` | passou, 90 s, 227 mil, 0,008 | passou, 82 s, 296 mil, 0,010 |
| `settings-translated-search` | passou, 186 s, 1184 mil, 0,026 | passou, 96 s, 739 mil, 0,019 |
| `welcome-keeps-address` | passou, 67 s, 325 mil, 0,011 | passou, 134 s, 420 mil, 0,012 |
| `run-outputs-without-record` | passou, 208 s, 303 mil, 0,010 | passou, 52 s, 268 mil, 0,009 |
| `licence-crlf` | passou, 132 s, 242 mil, 0,008 | passou, 42 s, 154 mil, 0,006 |
| `toast-on-glass` | passou, 99 s, 833 mil, 0,022 | passou, 124 s, 901 mil, 0,023 |
| `ptpt-resume-run` | passou, 58 s, 205 mil, 0,010 | passou, 100 s, 410 mil, 0,014 |
| `history-pages` | passou, 119 s, 471 mil, 0,021 | passou, 118 s, 507 mil, 0,019 |
| `store-build-error` | passou, 119 s, 434 mil, 0,021 | passou, 238 s, 1748 mil, 0,054 |

Total: 30 passaram, 0 falharam, 0 inutilizáveis, 0 em falta. 17,6 milhões de tokens de entrada (16,2 milhões vindos da cache) e 0,5 milhões de saída; 0,52 USD segundo os preços que a app conhece.

- **O que isto mede.** Com 30 em 30, estes quinze casos não distinguem, com este modelo, uma alteração que melhora o agente de outra que não muda nada. Servem para detetar regressões. Para medir ganhos são precisos casos mais difíceis, ou comparar tokens e tempo.
- **`protected_changed`** aparece em 16 tentativas: o agente escreveu no ficheiro de teste do avaliador, que é reposto antes de julgar.
- **`--out`** não pode ficar dentro de uma pasta `.git`: a app não dá ferramentas de ficheiros nem de comandos a uma pasta assim, e a execução acaba sem erro e sem alterações.

## 11. Uma frase, medida pelo que a pessoa recebe (R13.39)

Mede-se o caminho de quem não é programador: uma aplicação nova, um chat novo, uma frase, e o que lá está quando a resposta acaba. O modelo, a frase e a grelha de pontos não mudam entre versões; só muda o motor. Os números de cada passo estão em `openspec/changes/one-prompt-loop/design.md`.

- **Frases.** Um jogo original de construção em 3D, um jogo de tiros por rondas original e uma aplicação de despesas da casa. Há três frases reservadas, que só servem para confirmar, e duas perguntas simples, que não podem ficar mais lentas nem mais caras.
- **Corridas.** Na aplicação verdadeira, com um perfil vazio e sem acesso à pasta pessoal. Cinco por frase nos passos que decidem; contam a mediana e a pior. Só se comparam tempos de corridas com o mesmo número de aplicações ao mesmo tempo.
- **O que se conta.** Se abre no Cortex, se arranca, os pontos da função, os cartões de aprovação, o tempo e o custo.
- **Defeitos à parte.** Com medianas de 87 % e 98 %, quatro em dez jogos tinham ainda um defeito que se encontra nos primeiros minutos. Um programa joga por isso cada resultado com teclado e rato: anda, salta, parte, constrói, abre o painel, pausa, morre, compra, dispara e deixa acabar uma ronda. Antes de acusar tenta de outro sítio, porque um salto debaixo de um ramo não é um salto avariado.
- **Casos fixos.** Para medir uma verificação não serve gerar jogos novos, porque cada um nasce com defeitos diferentes. Guardam-se primeiras versões com um defeito conhecido, e uma sem nenhum. A primeira resposta do modelo é repetida tal como foi, e só corre a verificação. Conta-se o que foi corrigido, o que ficou, o que se estragou e se o jogo sem defeitos ficou intacto. Dois casos ficam de fora enquanto se escreve o texto das instruções e medem-se uma vez no fim.
- **Cuidados.** O jogador automático também erra: um caso acusou uma loja que apenas passara a abrir com outra tecla, dita na ajuda do jogo. Cada defeito novo é visto à mão antes de contar.
