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
