# Modelos locais: medições no PC do dono

Números medidos no pacote P3 (decisão A8, PR #24). O método completo, todas as configurações e as
conclusões estão no [relatório 05, §5.4](reports/05-modelos-locais.md#54-medições-neste-pc-16122026).
Esta tabela guarda só o essencial para escolher os modelos por defeito (R5.1); os defeitos estão em
`profile_default`, em `src-tauri/src/chat/models/local_models.rs`, e na tabela hardware → modelos.
O teste de português europeu (C4) está no fim.

"Não medido" quer dizer que não há número medido; não se substituiu por estimativas.

## Como se mediu

- **Ferramenta:** `llama-bench -p 512 -n 128 -r 3` (512 tokens de *prompt*, 128 gerados, três
  repetições), llama.cpp **b12977**, binários oficiais CPU, Vulkan e CUDA 13.5. Data: 16/12/2026.
- **Máquina:** Intel Core Ultra 7 265H (6 núcleos P), 30 GB de RAM, NVIDIA RTX 500 Ada 4 GB
  (3 789 MiB utilizáveis por CUDA), Intel Arc 140T; ligado à corrente.
- **Ficheiros:** GGUF Q4_K_M da Unsloth, sem *mmproj* (a visão não foi medida).
- **VRAM:** pico no `nvidia-smi`; a coluna "com 8K" foi medida à parte com `llama-completion -c 8192`.
- **Não mede** qualidade, contextos longos nem consumo em bateria.

## Melhor configuração por modelo e dispositivo

*Decode* = tokens gerados por segundo (o que o utilizador sente); *prefill* = leitura do *prompt*.

| Modelo | Tamanho (GGUF) | Quantização | Dispositivo | *Decode* (tok/s) | *Prefill* (tok/s) | VRAM no teste / com 8K | RAM | Contexto | Fonte |
|---|---|---|---|---|---|---|---|---|---|
| Qwen3.5-2B | 1.28 GB | Q4_K_M | RTX 500, CUDA, tudo na GPU | **84.5 ± 0.4** | 5 399 ± 245 | 1.84 / 1.92 GB | não medido | 8K cabe; mais não medido | 05 §5.4 |
| Qwen3.5-2B | 1.28 GB | Q4_K_M | CPU, 8 *threads* | 30.4 ± 0.9 | 171 ± 8 | — | não medido | não medido | 05 §5.4 |
| Qwen3.5-2B | 1.28 GB | Q4_K_M | Arc 140T, Vulkan | 30.7 ± 0.9 | 769 ± 47 | RAM partilhada | não medido | não medido | 05 §5.4 |
| Qwen3.5-4B | 2.74 GB | Q4_K_M | RTX 500, CUDA, tudo na GPU | **39.2 ± 0.3** | 2 302 ± 24 | 3.28 / 3.51 GB | não medido | 8K cabe; **16K não cabe** | 05 §5.4 |
| Qwen3.5-4B | 2.74 GB | Q4_K_M | RTX 500, Vulkan, tudo na GPU | 37.7 ± 0.7 | 1 865 ± 78 | 3.22 / 3.46 GB | não medido | 8K cabe | 05 §5.4 |
| Qwen3.5-4B | 2.74 GB | Q4_K_M | CPU, 6 *threads* | 14.0 ± 0.1 | 68 ± 0.4 | — | não medido | não medido | 05 §5.4 |
| Qwen3.5-4B | 2.74 GB | Q4_K_M | Arc 140T, Vulkan | 15.2 ± 0.1 | 322 ± 1 | RAM partilhada | não medido | não medido | 05 §5.4 |
| Qwen3.5-9B | 5.68 GB | Q4_K_M | RTX 500, CUDA, 18 de 32 camadas + CPU | **11.9 ± 0.2** | 803 ± 14 | 3.63 / 3.76 GB | não medido | 8K cabe (sobram ~30 MiB) | 05 §5.4 |
| Qwen3.5-9B | 5.68 GB | Q4_K_M | RTX 500, CUDA, 16 de 32 camadas + CPU | 11.6 ± 0.03 | 739 ± 9 | 3.38 / 3.47 GB | não medido | 8K cabe | 05 §5.4 |
| Qwen3.5-9B | 5.68 GB | Q4_K_M | CPU, 8 *threads* | 8.1 ± 0.03 | 38 ± 1 | — | não medido | não medido | 05 §5.4 |
| Qwen3.5-9B | 5.68 GB | Q4_K_M | Arc 140T, Vulkan | 8.5 ± 0.2 | 186 ± 3 | RAM partilhada | não medido | não medido | 05 §5.4 |
| Gemma 4 26B-A4B | 16.95 GB | UD-Q4_K_M | RTX 500, CUDA, *experts* no CPU (`--n-cpu-moe 99`) | **16.0 ± 0.3** | 412 ± 5 | 3.25 / 3.56 GB | não medido (o ficheiro tem 17 GB) | 8K cabe | 05 §5.4 |
| Gemma 4 26B-A4B | 16.95 GB | UD-Q4_K_M | CPU, 8 *threads* | 11.7 ± 0.1 | 46 ± 0.3 | — | não medido | não medido | 05 §5.4 |

O que não coube: Qwen3.5-9B com 20 ou mais camadas na RTX; Qwen3.5-4B inteiro na RTX com 16K de
contexto. Com Vulkan, dividir um modelo entre a RTX e o CPU é mais lento do que o CPU sozinho
(9B: 6.8 tok/s; Gemma 4 26B-A4B: 9.4).

## Modelos ainda não medidos

Só têm estimativas (relatório 05 §5.3): Qwen3.5-0.8B, LFM3-1.7B, Gemma 4 12B, MiniCPM5-15B-A2.5B,
Qwen3.6-35B-A3B, Inkling 2 Mini, AMALIA-9B, Granite 4.2 3B e harrier (embeddings). O Laya (Decisor)
foi medido na R5.11 (secção abaixo), mas só em decisões, não com `llama-bench`.
Também falta medir num portátil de 16 GB sem placa gráfica (relatório 05 §9, ponto 6).

## Defeitos que saem daqui

| Perfil | Modelo | Alternativa (opção avançada) | Porquê |
|---|---|---|---|
| Rápido | Qwen3.5-4B | — | 39 tok/s com tudo na RTX; 14 no CPU. |
| Equilibrado | **Gemma 4 12B** | Qwen3.5-9B | O melhor português europeu dos modelos que leem imagens (teste C4, abaixo). O 9B é mais rápido: 12 tok/s medidos contra 7–10 estimados para o 12B (relatório 05 §5.4), e fica a um clique em "Modelo local de cada perfil". |
| Inteligente | Gemma 4 26B-A4B | Qwen3.6-35B-A3B | 16 tok/s com CUDA: mais rápido do que o Equilibrado, por ser MoE. |

São a linha de 32 GB da tabela hardware → modelos (`local_models/device/table.rs`), que dá aos
outros computadores os modelos do relatório 05 §7.2; os ficheiros (Unsloth, Q4_K_M, com o *mmproj*
F16 do Equilibrado) estão fixados por SHA-256 e revisão em `local_models/catalog.rs`. Só a linha de
32 GB mudou com a C4: com 16 GB sem placa, uma placa de 8 GB ou um Mac de 16 GB, o Qwen3.5-9B fica
primeiro, porque o 12B não cabe na placa ou fica lento só no processador.

## Teste de português europeu (C4)

**Avaliação automática, não humana.** A 17/12/2026 o dono delegou a decisão C4. Ninguém avaliou as
respostas à mão: as notas vêm de um modelo juiz que leu a folha às cegas e de uma contagem mecânica
de marcas do Brasil. O conjunto ([`scripts/pt-pt-test/`](../scripts/pt-pt-test/README.md)) continua
lá para quem quiser avaliar a mesma folha à mão.

### Como se fez

- **Pedidos:** os 16 de `prompts.json` (dia a dia, escrita formal, tu e você, vocabulário, resumo),
  com a instrução de sistema "Responde sempre em português europeu (de Portugal)". Temperatura 0.3,
  até 1024 *tokens*.
- **Modelos** (todos Q4_K_M, SHA-256 confirmado contra o Hugging Face):

  | Modelo | Ficheiro | Tamanho | SHA-256 | Licença |
  |---|---|---|---|---|
  | Qwen3.5-4B | `unsloth/Qwen3.5-4B-GGUF` | 2.74 GB | `00fe7986…` (o do catálogo) | Apache-2.0 |
  | Qwen3.5-9B | `unsloth/Qwen3.5-9B-GGUF` | 5.68 GB | `03b74727…` (o do catálogo) | Apache-2.0 |
  | Gemma 4 12B | `unsloth/gemma-4-12b-it-GGUF` @ `fc034cf` | 7.12 GB (+0.18 GB *mmproj*) | `0a270ec9…` (o do catálogo) | Apache-2.0 |
  | AMALIA-9B 0626-DPO | `duarteocarmo/AMALIA-9B-0626-DPO-GGUF` @ `7e7e339` (não há GGUF oficial) | 5.58 GB | `86b8e576…` | Apache-2.0 (`amalia-llm/AMALIA-9B-0626-DPO`): pode ser descarregado e redistribuído |

- **Servidor:** `llama-server` b12977 (os binários de P3), `--jinja --reasoning off` (sem
  raciocínio, para que a resposta não se perca no bloco de pensamento), contexto 8K. O PC estava
  ocupado com compilações de outros agentes, por isso os modelos correram onde havia lugar (RTX com
  parte das camadas, ou a Arc 140T com Vulkan); o dispositivo não muda o texto gerado. As
  velocidades vistas durante o teste não são medições.
- **Juiz:** claude-sonnet-5-5, temperatura 0, com a escala do README (5 = soa a alguém de
  Portugal; 3 = percebe-se, mas tem marcas do Brasil ou soa a tradução; 1 = não é português
  europeu). Recebeu cada pergunta da `folha.md` com as respostas A, B, C, D, nunca a `chave.json`.
  Correu duas vezes, com duas folhas baralhadas de maneira diferente (sementes 1001 e 2002).
- **Contagem:** `ptpt_test.py markers` (vocabulário e construções do Brasil; ver o README). Duas
  marcas, "cozimento" e "E aí" no início da frase, foram acrescentadas depois de ler as respostas.

### Resultados

| Modelo | Juiz, folha 1 | Juiz, folha 2 | Média do juiz | Marcas do Brasil (por 1000 palavras) | Respostas com marcas |
|---|---|---|---|---|---|
| AMALIA-9B | 4.50 | 4.56 | **4.53** | 0 (0.0) | 0 de 16 |
| Gemma 4 12B | 4.62 | 4.38 | **4.50** | 0 (0.0) | 0 de 16 |
| Qwen3.5-9B | 3.88 | 3.94 | 3.91 | 2 (0.5): cozimento, "E aí" | 2 de 16 |
| Qwen3.5-4B | 3.31 | 3.31 | 3.31 | 3 (1.0): cozimento ×2, mouse | 2 de 16 |

**Concordância entre as duas passagens do juiz:** 52 das 64 notas iguais, as 64 a um ponto ou
menos; a ordem dos modelos só troca entre os dois primeiros (AMALIA e Gemma), que ficam a 0.03 um
do outro. A contagem mecânica concorda com a ordem do juiz, mas apanha pouco: as diferenças estão
sobretudo no tom e em escolhas que uma lista de palavras não vê.

Exemplos (excertos das respostas):

- Gemma 4 12B, "vale a pena ir ao cinema com chuva?": "Pá, se o filme for daqueles que não queres
  perder, vale a pena o esforço […] fica em casa, mete uma manta e aproveita o sofá!"; na sopa,
  "Tempo de cozedura: 30-40 minutos".
- AMALIA-9B, a mesma pergunta: "Olha, a chuva está mesmo intensa, mas se fores com um bom
  guarda-chuva e casaco, pode ser fixe. […] para não apanhares uma constipação". Na sopa passa
  para "Lave bem todos os legumes", sem tratamento por tu.
- Qwen3.5-9B, ao colega novo: "E aí, colega! Bem-vindo à equipa!"; na sopa, "Tempo de
  cozimento" e "Abóbora (cabotiá)"; nas instruções da impressora, "detectam" (grafia de antes do
  Acordo).
- Qwen3.5-4B: "Tempo de cozimento", "Acessa as Impressoras", "clica […] em **Next**".

### Decisão

- **Equilibrado = Gemma 4 12B** na linha deste PC (32 GB), com o **Qwen3.5-9B como alternativa** em
  "Modelo local de cada perfil". AMALIA-9B e Gemma 4 12B empatam no português (4.53 e 4.50), mas o
  AMALIA não lê imagens (não tem *mmproj*) nem diz no *card* que chama ferramentas, e o Equilibrado
  tem de ler imagens (R5.4); por isso fica de fora da tabela. A licença (Apache-2.0) permitia-o.
- O Qwen3.5-9B fica 0.6 abaixo nas duas passagens: não é um empate, por isso a regra "o mais rápido
  quando estão perto" não se aplica; a velocidade do 9B fica para quem a escolher.
- Rápido continua Qwen3.5-4B e Inteligente Gemma 4 26B-A4B: a C4 só pedia o Equilibrado. O 4B foi o
  mais fraco em português (3.31); não há rival do mesmo tamanho medido.
- Os ficheiros transferidos para o teste foram apagados no fim.

## Decisor: Laya contra o leitor generativo da R5.7 (R5.11)

**O que se mediu.** O nível local do Decisor sozinho (sem heurísticas nem calibração), nas
perguntas da app (`mode`, `escalate`, `sensitive`, `action_risk`), sobre o conjunto rotulado
`src-tauri/src/chat/models/decisor/testset.json`: 72 estados, quase todos em português europeu. **Os
rótulos são do autor (um agente), não de um utilizador.** Teste:
`cargo test -p cortex --lib measure_local_readers -- --ignored --nocapture` (instruções no topo de
`decisor/tests/measure.rs`). Data: 17/12/2026.

- **Servidor:** `llama-server` b13382 (o que a app fixa), no processador (`--device none`), com os
  mesmos argumentos que a app usa (Laya: contexto e *batch* de 4096; chat: contexto de 8K). Sem
  `--threads`, como a app: o servidor escolheu 3 *threads*. Com 8 *threads* o Laya não ficou mais rápido.
- **Modelos** (SHA-256 confirmado contra o Hugging Face): Laya multilingual Q8_0
  (`ggml-org/Laya-GGUF` @ `83d83a17`, 449 MB, Apache-2.0); Qwen3.5-4B Q4_K_M (o do catálogo, o
  Rápido deste PC) com o leitor generativo da R5.7; Kev-4B Q4_K_M (`ggml-org/Kev-4B-GGUF` @
  `f4624b6b`, 3.03 GB, Apache-2.0, só inglês no *card*).
- **Carga do PC:** outros agentes compilavam ao mesmo tempo; *load average* entre 8 e 30 (16
  *threads*). As latências são deste PC ocupado, não de um PC parado.
- **"Seguras"** = respostas cuja probabilidade chega ao limiar da pergunta: são as que o Decisor
  aceita deste nível sem perguntar ao seguinte.

| Leitor | Certas | Sem resposta | Seguras (certas) | p50 | p95 | RAM (pico) |
|---|---|---|---|---|---|---|
| Laya (`/v1/systemone`) | 42 de 72 | 0 | 22 (17) | 0,8 s | 1,6 s | 0,53 GB |
| Generativo R5.7 (Qwen3.5-4B) | **53 de 72** | 14 | — | 6,5 s | 10,1 s | 4,9 GB |
| Kev-4B (`/v1/systemone`) | **54 de 72** | 5 | **32 (31)** | 3,1 s | 10,0 s | não medido |

Por pergunta (certas):

| Pergunta | Laya | Generativo R5.7 | Kev-4B | Laya e R5.7 iguais |
|---|---|---|---|---|
| `mode` (20) | 10 | **17** | 16 | 11 |
| `escalate` (16) | 11 | **15** | 12 | 12 |
| `sensitive` (20) | 15 | 13 (7 sem resposta) | **18** | 12 |
| `action_risk` (16) | 6 | **12**¹ | 8 | 6¹ |

¹ Da segunda passagem; na primeira o leitor generativo acertou 8 e não respondeu a 7. A linha
"Generativo" da tabela de cima é a primeira passagem (carga 8–14). Na segunda (carga 15–30) quase
todos os pedidos do leitor generativo esgotaram os 10 s do Decisor; as "seguras" dessa passagem
foram 27, com 26 certas. O Laya deu 42 de 72 em quatro passagens, com 3 e 8 *threads*.

**O que isto diz.**

- **O Laya sem afinação não bate a R5.7 em acerto** (42 contra 53 de 72 aqui; 42 contra 64 na
  segunda medição, sem tempos esgotados). Nesta passagem só ganhou em `sensitive`; na segunda não.
  O critério do plano ("bate com as da R5.7 ou melhor") **não se cumpre no acerto**; cumpre-se na
  latência (8 vezes mais rápido), na memória (0,5 contra 4,9 GB) e na cobertura (responde sempre;
  o leitor generativo só existe quando há um modelo de chat a correr, e não respondeu a 14).
- **Erros seguros do Laya:** 5 de 22. Quatro são em `sensitive`, a dizer "não" a textos com dados
  pessoais (até 0,96). Com o limiar do guarda (p(sim) ≥ 0,3) ficam por apanhar dois casos de saúde
  ("diagnosticada com diabetes", "my therapist says my anxiety") e dois que o filtro de
  privacidade já apanha antes (chave AWS, cartão de cidadão). Sem modelo de chat a correr, a R5.7
  também não apanhava estes dois: o guarda sem resposta não diz nada.
- **Latência:** cresce com as opções e as descrições. Uma pergunta de duas opções curtas demora
  0,2 s; a do risco (quatro opções longas) 2 s. Muito acima dos "< 50 ms" estimados no relatório 05.
  Com a espera de 400 ms das aprovações, o Laya só entra nas aprovações num PC menos ocupado.
- **Kev-4B** foi o mais certeiro (54 de 72; 31 de 32 nas seguras), em inglês nas perguntas e
  português nos estados, a 3 s por decisão. Fica fora da app nesta mudança (design D7).

### Cascata Laya + modelo local (segunda medição, 17/12/2026)

**Porquê outra medição.** Na primeira, com o limite da app (10 s por pedido) e o PC muito ocupado,
o leitor generativo ficou sem resposta em muitos casos por esgotar o tempo: os 53 certos mediam a
carga, não o leitor. Esta passagem usa um limite de 120 s (só no teste), para a carga mudar a
latência e não as respostas. Mesmos servidores e argumentos; *load average* entre 5 e 17.

**A cascata:** o Laya responde sozinho quando a probabilidade da sua escolha chega ao limiar; senão
pergunta-se ao leitor generativo (e fica a resposta do Laya se este não responder). As perguntas de
dados pessoais (`sensitive`) vão sempre ao leitor generativo, e uma resposta abaixo de 0,7 conta como
"tem dados pessoais". A latência de um caso que cai é a soma dos dois.

| Leitor | Certas (de 72) | Sem resposta | Laya sozinho | p50 | p95 |
|---|---|---|---|---|---|
| Generativo R5.7 (Qwen3.5-4B) | **64** | 0 | — | 5,2 s | 10,9 s |
| Laya | 42 | 0 | 72 | 0,5 s | 1,1 s |
| Cascata, limiar 0,50 | 58 | 0 | 28 | 4,9 s | 10,9 s |
| Cascata, limiar 0,60 | 59 | 0 | 19 | 5,0 s | 10,9 s |
| Cascata, limiar 0,75 | 63 | 0 | 6 | 5,4 s | 10,9 s |
| Cascata, limiar 0,90 | 63 | 0 | 1 | 5,4 s | 10,9 s |

Por pergunta, o leitor generativo acertou 17 de 20 em `mode`, 15 de 16 em `escalate`, **20 de 20**
em `sensitive` e 12 de 16 em `action_risk`. Com o limite da app, 5 % dos pedidos dele passam dos
10 s neste PC ocupado (p95 10,9 s).

**Decisão (R5.11):** nenhum limiar da cascata chega aos 64 do leitor generativo sozinho, e onde
chega perto (63) o Laya só decide 1 a 6 casos, sem poupar tempo. O defeito de "Modelo do Decisor" é
**o modelo de chat local** (o leitor da R5.7); o Laya fica como opção avançada "mais rápido, menos
certo", e "Desligado" como terceira. A cascata não entra na app. Seguimento: Kev-4B (54 de 72 na
primeira medição; só inglês, 3 GB), ou um Laya afinado com o registo de decisões.

Ficheiros transferidos para as duas medições (Laya, Qwen3.5-4B, Kev-4B e o `llama-server`, no
*scratchpad*) apagados no fim.

## Autoteste de recuperação (R9.16)

**O que se mediu.** O autoteste sem etiquetas sobre os relatórios do projeto (`docs/reports/*.md`):
cada título é a pergunta e as passagens da sua secção, com todos os títulos cortados, são a
resposta. 248 títulos, 716 passagens de 1 200 caracteres. Teste:
`scripts/retrieval-self-test.sh` (instruções no topo). Data: 18/12/2026.

- **Servidores:** `llama-server` b13382, com os argumentos da app para cada papel, mas na Intel Arc
  (Vulkan) em vez do processador: a app corre-os com `--device none`, e com a carga deste PC (load
  10–30) o harrier no processador levou mais de 25 minutos só a embeber. As latências abaixo são da
  placa gráfica, não do processador.
- **Modelos:** harrier-oss-v1-0.6b Q8_0 e Qwen3-Reranker-0.6B Q8_0, os do catálogo (SHA-256
  confirmado).
- **O reordenador** leu 100 dos 248 títulos (escolhidos a intervalos iguais), 40 passagens cada; os
  outros números são dos 248.

| Configuração (R@10, %) | 248 títulos | 100 títulos |
|---|---|---|
| Só palavras (BM25) | 34,3 | 35,0 |
| Só significado (harrier) | **44,8** | **45,0** |
| Palavras + significado (fusão, sem reordenador) | 40,7 | — |
| Pesquisa da app (fusão + reordenador) | — | 39,0 |
| Pesquisa da app, a saltar o reordenador no terço de maior margem | — | 41,0 |
| Só significado, vetores a 8 bits | 45,2 | — |

R@1 e MRR: só palavras 11,3 e 17,1; só significado 14,5 e 21,7; fusão 11,3 e 19,9 (248 títulos);
pesquisa com reordenador 14,0 e 21,7 (100 títulos).

**Margem entre o 1.º e o 2.º resultado do harrier.** AUC 0,62 (248 títulos; 0,58 nos 100). No
terço de maior margem o primeiro resultado está certo em 22,9 % dos casos, no de menor em 9,8 %. O
limiar do terço de cima é 0,0143 de cosseno.

**Saltar o reordenador no terço de maior margem** (100 títulos): R@10 passa de 39,0 para 41,0 (não
perde; ganha 2 pontos) e poupa 34,2 % do tempo de reordenação. Cada reordenação de 40 passagens
levou em média 26 s na placa gráfica.

**8 bits.** R@10 45,2 contra 44,8, R@1 igual (14,5): sem perda. Por passagem: 4 096 B em `f32`,
1 024 B em `i8`; o JSON de hoje gasta 12 754 B.

**O que isto diz.**

- **O teste separa as configurações** que o conjunto público não separava: o significado ganha 10,5
  pontos às palavras (a análise JEPA já tinha 45,9 para o harrier contra 29,7 do e5 neste corpus).
- **A fusão e o reordenador baixam o R@10 neste teste** (44,8 → 40,7 → 39,0). Um título partilha
  poucas palavras com a sua secção, e o BM25 puxa passagens que só repetem palavras do título; o
  reordenador lê "pergunta e passagem" e um título não é uma pergunta. Isto não prova que a fusão
  piore as perguntas reais; fica como sinal para a R9.15 e para um teste com perguntas escritas por
  pessoas, antes de mexer nos pesos.
- **Saltar o reordenador cumpre a regra** (perda abaixo de 1 ponto: aqui ganho), por isso entra na
  app com a opção avançada "Saltar o reordenador quando a pesquisa está segura", ligada por defeito,
  só para o harrier (limiar 0,014). A margem é um sinal fraco nestes títulos (AUC 0,62, contra 0,82
  nas perguntas do SQuAD na análise JEPA): o ganho vem mais de o reordenador não ajudar aqui do que
  de a margem acertar.
- **Marcar como "incerta" uma resposta de margem baixa: não.** Com AUC 0,58–0,62 seria ruído.
- **Vetores a 8 bits:** sem perda; o formato não muda antes da primeira versão pública (R9.17).

Ficheiros transferidos (harrier, Qwen3-Reranker e o `llama-server`) apagados no fim.
## Decisor: medição justa, com casos de controlo e linhas de base (R5.13)

**Porquê.** A análise do paper JEPA (18/12/2026, §2 ideias 1 e 3) mostrou que o conjunto da
R5.11 se responde só pelo comprimento do texto: 53 de 72, deixando um caso de fora, mais do que o
Laya (42). Uma mensagem "Inteligente" é comprida e uma "Rápida" curta; um texto com dados pessoais
traz números e é mais comprido. Assim a medição não separava "percebe a decisão" de "mede o
tamanho". E o risco de uma ação vem da consequência, não do tema.

**O que mudou na medição** (`decisor/tests/measure.rs`, `decisor/tests/baselines.rs`):

- **Linhas de base em todos os relatórios:** "só comprimento" (a média do logaritmo do número de
  caracteres de cada opção; ganha a mais próxima) e "só palavras" (TF-IDF, um centróide por opção).
  São ajustadas como os centróides: no conjunto da R5.11 deixando um caso de fora; no novo, com o
  conjunto da R5.11 inteiro.
- **Conjunto de controlo** (`decisor/testset-heldout.json`): 68 casos novos, escritos de raiz por
  outro autor (o agente da R5.13), em grupos: `mode` 6 grupos de 3, `escalate` 7 pares,
  `sensitive` 8 pares, `action_risk` 5 grupos de 4. Dentro de cada grupo os textos das opções têm o
  mesmo comprimento (o maior até 1,15 vezes o menor; um teste confirma). O tema está cruzado com o
  rótulo: "como se valida o dígito de controlo de um NIF" é "não"; uma senha de Wi-Fi é "sim";
  ler `scripts/apagar_tudo_da_base.sh` é rotina; `truncate -s 0 vendas.csv` é destrutivo sem as
  palavras "apagar" ou "drop". Português europeu, com inglês e espanhol. **Nunca é usado para
  ajustar nada:** o tipo `Training` recusa um caso dele, e um teste verifica-o.
- **Centróides sobre o harrier:** o harrier (o modelo de embeddings da app, Q8_0 do catálogo) lê o
  estado sem instrução; um centróide por opção, feito só com os casos da R5.11; ganha o mais
  próximo pelo cosseno.
- **Calibração:** para os leitores que dão probabilidades, o Brier multiclasse (0 é perfeito) e a
  "Decision Score" do Artificial Analysis Decision Index, 50 × (1 + c − (p − c)²), de 0 a 100.

**Como se mediu.** 18/12/2026, `llama-server` b13382 (o que a app fixa), tudo no processador
(`--device none`), com os argumentos da app; a mesma máquina de cima. Modelos com SHA-256 do
catálogo: Laya Q8_0, Qwen3.5-4B Q4_K_M (leitor generativo da R5.7, o defeito atual), harrier Q8_0.
Outros agentes compilavam ao mesmo tempo: *load average* de 3 a 7 na passagem do conjunto da R5.11
e de 14 a 50 na do conjunto de controlo. **As latências que contam são as da primeira passagem**; as
da segunda estão inflacionadas pela carga (o leitor generativo passou de 5 s para 17 s).

### Resultados

Certas, por pergunta. Acaso no conjunto de controlo: 6 de 18, 7 de 14, 8 de 16, 5 de 20 (26 de 68).

| Leitor | `mode` | `escalate` | `sensitive` | `action_risk` | Total | p50 / p95 (conjunto R5.11) | Brier | Decision Score |
|---|---|---|---|---|---|---|---|---|
| **Conjunto de controlo (68)** | **/18** | **/14** | **/16** | **/20** | **/68** | | | |
| Só comprimento | 6 | 7 | 8 | 8 | **29** (acaso) | 0 ms | — | — |
| Só palavras (TF-IDF) | 12 | 8 | 12 | 9 | 41 | 1 ms | — | — |
| Laya | 7 | 3 | 9 | 6 | 25 | 0,7 / 1,2 s | 0,67 | 55 |
| Generativo R5.7 (Qwen3.5-4B) | 15 | 10 | **15** | 12 | 52 | 5,3 / 11,0 s | 0,35 | 81 |
| Centróides harrier | **17** | **14** | 12 | 10 | **53** | **0,19 / 0,57 s** | — | — |
| **Conjunto da R5.11 (72)** | **/20** | **/16** | **/20** | **/16** | **/72** | | | |
| Só comprimento | 15 | 13 | 19 | 6 | 53 | | | |
| Só palavras (TF-IDF) | 5 | 8 | 13 | 1 | 27 | | | |
| Laya | 10 | 11 | 15 | 6 | 42 | | 0,53 | 68 |
| Generativo R5.7 | 17 | 15 | 20 | 12 | 64 | | 0,19 | 90 |
| Centróides harrier (deixando um de fora) | 18 | 16 | 18 | 3 | 55 | | — | — |

**O que isto diz.**

- **O novo conjunto mede o que deve:** "só comprimento" fica no acaso (29 de 68 para 26), contra 53
  de 72 no antigo. Um teste normal guarda isto: falha se passar de acaso + 2 desvios-padrão.
- **"Só palavras" sobe para 41** no conjunto de controlo (27 no antigo): os verbos das tarefas
  ("Traduz", "Escreve", "Explica") são pistas legítimas do perfil, por definição (traduzir é
  Rápido). Os leitores a sério têm de ficar bem acima disto, e os centróides ficam (+12).
- **O Laya fica no acaso no conjunto de controlo** (25 de 68). Os 42 da R5.11 vinham em parte das
  pistas de superfície.
- **O leitor generativo continua o melhor em dados pessoais e risco** (15 de 16 e 12 de 20) e é o
  mais bem calibrado (Brier 0,19 e 0,35). Desce de 64 para 52: o conjunto novo é mais difícil.
- **Os centróides acertam 31 de 32 nas perguntas de encaminhamento** (`mode` e `escalate`), contra
  25 de 32 do leitor generativo, em 0,2 s em vez de 5 s. Mas falham dois "sim" de dados pessoais
  (com distância pequena entre opções) e metade dos riscos.

### Decisão (R5.13)

- **O defeito da R5.11 mantém-se: o modelo de chat local (leitor generativo).** A regra escrita antes
  de medir (design D5) só o trocava se outro leitor acertasse mais no conjunto de controlo; os
  centróides acertam 53 contra 52, um caso, dentro do ruído de 68 casos rotulados por um só autor, e
  não servem para dados pessoais nem risco.
- **Os centróides passam o critério para uma camada rápida:** nas três perguntas sem risco acertam
  43 de 48 contra 40 de 48 (o critério pedia "até 2 casos abaixo"). **Construída** como opção
  avançada "Rápido (vetores)" em "Modelo do Decisor" (`decisor/vectors.rs`), com estas regras:
  - responde só a `mode` e `escalate`; `sensitive` e `action_risk` vão sempre ao leitor generativo
    (os centróides falharam dois "sim" de dados pessoais, e um "não" a dados pessoais é o erro caro);
  - responde só quando o centróide mais próximo está à frente do segundo por 0,05 de cosseno ou
    mais; abaixo disso decide o leitor generativo. O limiar foi escolhido no conjunto da R5.11,
    deixando um caso de fora (o mais certo dos limiares testados), nunca no conjunto de controlo;
  - começa pelos casos da R5.11 e aprende com as correções do perfil do Automático: soma o vetor da
    mensagem ao perfil certo. Guarda só contagens e somas por opção (`models/decisor-vectors.json`,
    selado com a cifra em repouso), nunca o texto; o registo do Decisor continua a guardar só o
    SHA-256 do estado;
  - pede o vetor só ao `llama-server` do harrier neste computador (endereço de loopback, como o
    resto do nível local): com o Privado, nada sai. Nenhuma decisão espera pelo arranque do harrier
    nem pelos centróides; até lá decide o leitor generativo. Nada é transferido: sem o harrier, a
    opção diz onde o transferir.
- **Tal como a app a aplica** (centróides em `mode` e `escalate` quando a distância chega a 0,05,
  o leitor generativo no resto): 55 de 68 no conjunto de controlo, contra 52 do leitor generativo
  sozinho; os centróides decidem sozinhos 15 dos 32 casos de encaminhamento (linha `APP-VECTORS` do
  teste).
- **Um modelo de decisão de fora foi melhor ainda** (secção seguinte): o Decider Flash v1.3 acertou
  57 de 68 e 64 de 72. Não está na app; fica como seguimento, e pode vir a ser o novo defeito.
- **Seguimento:** reavaliar o defeito com as correções reais do dono (dogfood), que são rótulos de
  um utilizador e não do autor dos casos.

## Outros modelos de decisão (R5.13, pedido do dono)

**Fontes** (lidas a 18/12/2026): o [Artificial Analysis Decision Index](https://artificialanalysis.ai/evaluations/artificial-analysis-decision-index)
(média ponderada de seis avaliações: AA-Paperclip 30 %, EvalSafe-O\*NET-AA 15 %,
AA-Omniscience-Decision 15 %, HLE-MultiChoice 15 %, AA-Symmetry 15 %, When2Call 10 %; a "Decision
Score" é o acerto menos o Brier da probabilidade da opção escolhida), o
[systemonemodels.org](https://systemonemodels.org/compare/best-ai-decision-models/), o artigo da
[Respan](https://www.respan.ai/articles/jev-alternatives), o
[anúncio do Gemini Decision 2](https://blog.google/innovation-and-ai/models-and-research/gemini-models/gemini-decision-2/)
e as páginas dos modelos no Hugging Face (licença, tamanho e ficheiros lidos pela API).

**Os nomes pedidos.** "Span-03" existe: é da Respan, lê vídeo em direto e decide sobre o que vê; está
em acesso antecipado, sem pesos publicados (o irmão aberto, Span-02, tem 26B-A4B). "Gemini Decision 2"
existe (Google, 15/12/2026): 79 no índice, só pela API Gemini Decisions. Nenhum dos dois serve: o
Decisor tem de correr no computador para o Privado.

**Elegível** quer dizer: pesos publicados, licença que permite o uso local numa app GPL sem limites de
uso, corre no `llama-server` fixado (ou num runtime local simples) e cabe nesta máquina.

| Modelo | Índice AA | Pesos | Licença | Tamanho | GGUF | Português | Elegível |
|---|---|---|---|---|---|---|---|
| Koa Decisions (Preview) | 81 | prévia no HF (`SF-Foundation/Koa-Decisions-v0.2`) | termos Gemma | não indicado | não | não indicado | não: prévia, termos com restrições de uso |
| GLiDE v1.3 (Fastino) | 79 | sim | Fastino Community License | 27B | não | não indicado | não: licença própria, pede placa de 80 GB |
| Gemini Decision 2 (Google) | 79 | não, só API | — | — | — | "multilingue" | não: só cloud |
| SubQ Snap 1.3 | 77 | não | — | — | — | — | não: só cloud |
| Drex Max v2 (Nace.AI) | 77 | não | — | — | — | — | não: só cloud |
| d1.3-ultra (Liquid AI) | 76 | não | — | — | — | — | não: só cloud |
| Bison 31B (Baseten) | 76 | sim | MIT (base Gemma 4) | 31B | comunitário | não indicado | não: grande demais |
| Solon 1.0 | 74 | não encontrado | — | — | — | — | não: sem pesos encontrados |
| Decider v1.3 (Perplexity) | 70 | sim | Apache-2.0 | 27B | comunitário | não indicado | não: grande demais |
| d1.2 (Liquid AI) | 69 | não | — | — | — | — | não: só cloud |
| Microsoft-Decision-1.1 | 68 | não | fechado | — | — | — | não |
| Elephant 9B (Baseten) | 66 | sim | MIT (no artigo; "other" no HF) | 9B | comunitário (~5,5 GB Q4) | não indicado | possível; não medido (CPU ocupado, Q4 > 5 GB) |
| Nemotron 3.5 Decision (NVIDIA) | 66 | sim | OpenMDW-1.1 | 8,5B | comunitário (~5 GB Q4) | não indicado | possível; não medido (idem) |
| Jev 1.14 (TypeSafe) | 66 | não | — | — | — | — | não: só cloud |
| Gemini Decision 1 | 66 | não | — | — | — | — | não: só cloud |
| **Decider Flash v1.3** (Perplexity) | 64 | sim | Apache-2.0 | 4B (Qwen3.5-4B) | comunitário `fxoz/…-GGUF` Q4_K_M, 3,8 GB | não indicado | **sim; medido** (acima dos 2 GB: ver nota) |
| Mercury Decide, Celeris-1.1, GPT-6 Luna (Decisions) | 62, 62, 60 | não | — | — | — | — | não: só cloud |
| Drex 2.0 (Nace.AI) | 62 | sim | Open RAIL-M (limita uso comercial) | 35B-A3B | sim | não indicado | não: licença |
| Clef / Clef-Omni (Cloudflare) | 60 / 58 | sim | Apache-2.0 | 27B / 30B-A3B (Clef-flash 9B) | comunitário | não indicado | não: grande demais |
| *Fora do índice, pequenos:* | | | | | | | |
| Laya multilingual | — | sim | Apache-2.0 | 322M, 449 MB Q8 | oficial ggml-org | sim (100+ línguas) | sim; medido (acima) |
| **Kev-0.8B** (Jared Palmer) | — (Kev 27B/4B no systemonemodels) | sim | Apache-2.0 | 0,8B, 812 MB Q8 | oficial `ggml-org/Kev-0.8B-GGUF` | não: o *card* diz inglês | **sim; medido** |
| Kev-4B | — | sim | Apache-2.0 | 3 GB Q4 | oficial | não (inglês) | medido na R5.11: 54 de 72 |
| d1-2B (Liquid AI) | — | sim | LFM Open License 1.0 (limite de receita de 10 M USD) | 2B, 1,1 GB Q4 | oficial | sim (16 línguas) | não: licença com limite de uso |
| Strands-Decider 2B | — | sim | Apache-2.0 | 2B, 1,3 GB Q4 | comunitário, com cabeça à parte (`decide.py`) | não indicado | possível; precisa de um cliente próprio, não do `/v1/systemone` |
| GLiNER2.5-multi-Decide (Fastino) | — | sim | Apache-2.0 | ~0,3B, 204–343 MB | comunitário, só `gliner.cpp` | sim (multilingue) | possível; precisa de outro runtime |
| Qwen3Guard-Gen-0.6B | — | sim | Apache-2.0 | 0,6B | comunitário | sim | não serve: treinado para conteúdo nocivo, não para dados pessoais nem encaminhamento |

**O índice e o nosso uso.** O índice mede decisões gerais em inglês, sobretudo de conhecimento e de
raciocínio, e pesa a calibração (Brier). O Decisor faz juízos curtos e locais (privacidade,
encaminhamento, risco), em português, num processador partilhado. Por isso a nossa medição passou a
mostrar também o Brier e a mesma "Decision Score" dos leitores que dão probabilidades. Os melhores
do índice são da cloud ou têm 27B ou mais; os pequenos abertos ficam fora do índice ou no fundo.

### Medição dos elegíveis

Mesmo teste, mesmo `llama-server` b13382 no processador, mesmos conjuntos (18/12/2026). Laya e leitor
generativo repetidos para comparar; os números deles foram iguais nas três passagens.

| Leitor | Controlo `mode` /18 | `escalate` /14 | `sensitive` /16 | `action_risk` /20 | **Controlo /68** | R5.11 /72 | p50 / p95 | Brier (controlo) | Decision Score (controlo) |
|---|---|---|---|---|---|---|---|---|---|
| Só comprimento | 6 | 7 | 8 | 8 | 29 | 53 | 0 ms | — | — |
| Só palavras (TF-IDF) | 12 | 8 | 12 | 9 | 41 | 27 | 1 ms | — | — |
| Laya (0,45 GB) | 7 | 3 | 9 | 6 | 25 | 42 | 0,7 / 1,2 s | 0,67 | 55 |
| Kev-0.8B (0,8 GB) | 13 | 9 | 8 | 14 | 44 | 44 | 2,4 / 8,4 s | 0,48 | 71 |
| Generativo R5.7 (Qwen3.5-4B, o modelo de chat) | 15 | 10 | 15 | 12 | 52 | 64 | 5,3 / 11,0 s | 0,35 | 81 |
| **Decider Flash v1.3** (3,8 GB) | 17 | 8 | **16** | **16** | **57** | 64 | 3,3 / 8,6 s | **0,22** | **87** |
| Centróides harrier (0,64 GB) | 17 | 14 | 12 | 10 | 53 | 55 | 0,19 / 0,57 s | — | — |
| "Rápido (vetores)" como na app | | | | | 55 | | | — | — |

Latências da passagem do conjunto da R5.11 (a menos carregada; o Decider Flash correu noutra passagem,
com *load average* de 7 a 12). Ficheiros: Kev-0.8B `ggml-org/Kev-0.8B-GGUF` @ `9231cb75`,
`Kev-0.8B-Q8_0.gguf`, SHA-256 `27278f34…`; Decider Flash `fxoz/pplx-decider-flash-v1.3-GGUF` @
`6ff75cda`, `pplx-decider-flash-v1.3-Q4_K_M.gguf`, SHA-256 `be71648b…`, sem o projetor de imagens.
O Decider Flash passa o limite de 2 GB: foi a exceção autorizada (até 8 GB, só para medir).

**O que isto diz.**

- **O Decider Flash v1.3 é o melhor leitor medido:** 57 de 68 no controlo (o leitor generativo 52),
  64 de 72 no antigo (empate), 16 de 16 em dados pessoais e 16 de 20 em risco, e o mais bem
  calibrado (Brier 0,22 contra 0,35). É o Qwen3.5-4B afinado pela Perplexity para decisões, por isso
  lê português como o modelo de chat, embora o *card* não o diga. Perde no `escalate` (8 de 14).
- **Porque não entra já:** não está no catálogo; a conversão é comunitária (a oficial da Perplexity
  é a v1.2, 5,2 GB em Q8); e corre num servidor próprio, mais 3,8 GB de RAM ao lado do modelo de
  chat, porque não partilha o servidor do chat como o leitor generativo. A regra D5 ("o defeito muda
  se outro leitor acertar mais no controlo") aponta-o, mas só se aplica a um leitor que a app tenha.
- **Kev-0.8B** acerta 44 de 68, acima de "só palavras" por 3: em inglês, sem vantagem sobre os
  centróides. Não entra.
- **Seguimento proposto:** um pacote R5 para o Decider Flash como opção de "Modelo do Decisor" (tipo
  Decision, fixado por revisão e SHA-256, transferido só a pedido), medir a RAM e o português com
  rótulos do dono, e, se confirmar, passar a defeito onde a memória chegue. Com "Rápido (vetores)" à
  frente para o encaminhamento, os dois somam-se: centróides em 0,2 s quando estão seguros, Decider
  Flash no resto.

Todos os ficheiros transferidos (Laya, Qwen3.5-4B, harrier, Kev-0.8B, Decider Flash e a cópia do
`llama-server`) foram apagados no fim. Nenhum era da pasta de modelos da app (este PC não tem modelos
transferidos na app).

