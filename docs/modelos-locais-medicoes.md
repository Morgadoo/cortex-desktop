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
Qwen3.6-35B-A3B, Inkling 2 Mini, AMALIA-9B, Granite 4.2 3B, harrier (embeddings) e Laya (Decisor).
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
