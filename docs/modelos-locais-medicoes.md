# Modelos locais: medições no PC do dono

Números medidos no pacote P3 (decisão A8, PR #24). O método completo, todas as configurações e as
conclusões estão no [relatório 05, §5.4](reports/05-modelos-locais.md#54-medições-neste-pc-16122026).
Esta tabela guarda só o essencial para escolher os modelos por defeito (R5.1); os defeitos
provisórios estão em `provisional_default`, em `src-tauri/src/chat/models/local_models.rs`.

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

## Defeitos provisórios que saem daqui

| Perfil | Modelo | Porquê |
|---|---|---|
| Rápido | Qwen3.5-4B | 39 tok/s com tudo na RTX; 14 no CPU. |
| Equilibrado | Qwen3.5-9B | 12 tok/s com CUDA e metade das camadas na GPU; 8 no CPU. |
| Inteligente | Gemma 4 26B-A4B | 16 tok/s com CUDA: mais rápido do que o Equilibrado, por ser MoE. |

Desde a R5.4 são a linha de 32 GB da tabela hardware → modelos (`local_models/device/table.rs`), que dá aos outros computadores os modelos do relatório 05 §7.2; os ficheiros (Unsloth, Q4_K_M, com o *mmproj* F16 do Equilibrado) estão fixados por SHA-256 em `local_models/catalog.rs`. São **provisórios até à decisão C4** (teste cego de português europeu, que só o dono avalia). O
conjunto de teste está em [`scripts/pt-pt-test/`](../scripts/pt-pt-test/README.md).
