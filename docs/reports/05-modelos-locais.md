# 05 — Modelos locais: o que oferecer, como escolher e quando escalar para a cloud

> Relatório de investigação e proposta. Data: **2026-12-15**; atualizado a **2026-12-16** com
> modelos pequenos para hardware fraco (3.7), escolha do dispositivo (6.2), NPU (6.3) e orçamento da
> GPU deste PC (6.4).
> Âmbito: modelos *open-weight* atuais por classe de tamanho e por tarefa (chat, raciocínio, código,
> *tool calling*, visão, *embeddings*, *reranker*, OCR, modelos de decisão/roteamento), *runtimes*
> para o PC do autor e para utilizadores típicos, um catálogo simplificado com escolha automática por
> hardware, e uma estratégia híbrida local/cloud.
> Nenhum código foi alterado para este relatório. Nada foi instalado no sistema.
>
> **Aviso sobre fontes.** A maioria dos números de *benchmark* é **reportada pelo próprio autor do
> modelo** (model cards). Os tokens/s para este PC eram **estimativas calculadas** (secção 5.3); a
> 2026-12-16 foram **medidos** com `llama-bench` para Qwen3.5-2B/4B/9B e Gemma 4 26B-A4B (secção
> 5.4). Cada valor está marcado como "medido" ou "estimado"; os restantes modelos continuam
> estimados. Para medir, o llama.cpp e os modelos foram descarregados para uma pasta temporária
> (`/var/tmp/claude-llm-bench-2026-12-16/`), sem instalar nada no sistema. Onde não foi possível
> confirmar algo, está escrito "não verificado". A pesquisa web desta sessão esgotou a quota a meio; o
> resto foi verificado diretamente na API do Hugging Face e nas páginas oficiais.
>
> Este relatório segue a [visão canónica](VISAO-CANONICA.md). Resumo geral: [relatório principal](00-relatorio-principal.md).

## Índice

1. [Resumo executivo](#1-resumo-executivo)
2. [Estado atual no Cortex Desktop](#2-estado-atual-no-cortex-desktop)
3. [Panorama de modelos (dezembro de 2026)](#3-panorama-de-modelos-dezembro-de-2026)
4. [Modelos de decisão (Decision Index)](#4-modelos-de-decisão-decision-index)
5. [Desempenho esperado neste PC](#5-desempenho-esperado-neste-pc)
6. [Runtimes e dispositivos (GPU, CPU, NPU)](#6-runtimes-e-dispositivos-gpu-cpu-npu)
7. [Catálogo simplificado proposto](#7-catálogo-simplificado-proposto)
8. [Roteamento híbrido local/cloud](#8-roteamento-híbrido-localcloud)
9. [Plano de implementação](#9-plano-de-implementação)
10. [Fontes](#10-fontes)

---

## 1. Resumo executivo

- **O catálogo atual está desatualizado em ~1 ano e meio.** O runtime integrado (candle, só CPU,
  contexto 8 192, sem ferramentas nem visão) oferece Qwen 2.5 (0.5B/1.5B/7B), SmolLM2 1.7B e Qwen3 4B,
  mais MiniLM-L6 (só inglês) para *embeddings*. Não consegue carregar as famílias atuais (Qwen3.5/3.6,
  Gemma 4, LFM3, MiniCPM5): o código só aceita as arquiteturas `qwen2`, `llama` e `qwen3`.
- **A família de referência hoje é Qwen3.5** (0.8B/2B/4B/9B, Apache-2.0, fev. 2026): multimodal
  nativa (texto+imagem), 262K de contexto, 201 línguas, *thinking* comutável, boa em ferramentas.
  **Gemma 4** (E2B/E4B/12B/26B-A4B/31B, Apache-2.0) é a alternativa com melhor seguimento de
  instruções. Para máquinas com 32 GB, os MoE de ~3B ativos (**Qwen3.6-35B-A3B**, **Gemma 4
  26B-A4B**, **MiniCPM5-15B-A2.5B**) dão qualidade de "modelo grande" a velocidade de modelo pequeno.
- **Recomendação de runtime:** substituir o motor de chat em candle por **llama.cpp (`llama-server`)
  como *sidecar***, com build **Vulkan** por omissão (um binário para NVIDIA, Intel e AMD) e CUDA
  opcional; MLX/Metal em Mac. Manter Ollama/LM Studio como "servidor externo".
- **Catálogo para utilizadores normais: 3 escolhas + 2 automáticas** — *Rápido*, *Equilibrado*,
  *Inteligente*, e *Visão* + *Embeddings* escolhidos sem perguntar; "Ver todos" para o resto.
- **Para este PC** (Ultra 7 265H, 30 GB RAM, RTX 500 Ada 4 GB): *Rápido* = Qwen3.5-4B inteiro na GPU
  (**39 tok/s medido**; estimativa 30–40), *Equilibrado* = Qwen3.5-9B com *offload* parcial
  (**12 tok/s medido** com CUDA; estimativa 10–14), *Inteligente* = Gemma 4 26B-A4B (**16 tok/s
  medido** com CUDA; estimativa 12–18; Qwen3.6-35B-A3B como opção de código, não medido),
  *Embeddings* = harrier-oss-v1-0.6b (MIT, 69.0 MMTEB v2, suporta português).
- **O que as medições mudaram (5.4):** as estimativas para a GPU confirmaram-se; as do CPU eram
  otimistas (4B: 14 tok/s, não 15–20; 2B: 30, não 35–45). **Usar 6–8 *threads*, nunca as 16** (com 16
  o 4B cai de 14 para 4.4 tok/s). Com *offload* parcial, o **Vulkan é mais lento do que o CPU
  sozinho** (9B: 6.8 contra 8.1 tok/s): neste PC os perfis Equilibrado e Inteligente pedem o build
  **CUDA**. O Rápido cabe na RTX com contexto de 8K (3.5 GB), mas **não com 16K**.
- **Modelos de decisão** ("Jev"): classe nova (set. 2026) de modelos que **não geram texto** —
  devolvem probabilidades para opções fixas numa só passagem. Jev (TypeSafe AI) é **proprietário, só
  API**. Localmente, o llama.cpp ganhou a 2 out. 2026 um endpoint `/v1/systemone` para Laya, Kev, lev,
  julia-1 e OpenJev. Proposta: **Laya multilingue (322M, CPU, milissegundos)** como primeira camada de
  roteamento, o **Kev-4B** para as dúvidas, e **Claude Haiku 5.5** como Decisor na cloud. Na
  interface e nos outros relatórios, esta camada chama-se **Decisor**, e é a mesma no chat, na voz,
  nas aprovações e nos agentes.
- **Hardware fraco (3.7):** num portátil de 8 GB sem GPU, Rápido ≈ **Qwen3.5-2B** (1.3 GB),
  Equilibrado ≈ **Qwen3.5-4B** (2.7 GB), Inteligente = cloud ou "Não disponível neste computador". Com
  4 GB: Rápido = Qwen3.5-0.8B (0.5 GB). Alternativas: LFM3-1.7B (ferramentas), Granite 4.2 3B
  (Apache-2.0, português testado), MiniCPM5-2B (forte, mas só EN/ZH declarados).
- **Escolha do dispositivo (6.2):** "Automático" por omissão — GPU dedicada compatível, senão Metal,
  senão GPU integrada (só se o teste de arranque mostrar ganho), senão **CPU, que funciona sempre**. A
  NPU nunca é escolhida automaticamente para o chat. Escolha manual no modo avançado.
- **NPU deste PC (6.3):** é a NPU de geração 37xx (a mesma do Meteor Lake; ID PCI 8086:7d1d), **13
  TOPS**. Kernel e firmware estão prontos; falta o espaço de utilizador (Level Zero + driver NPU +
  OpenVINO). Medições públicas em NPUs iguais dão **~9 tok/s num 1.5B, contra ~22 tok/s no CPU com
  llama.cpp**, e 46–96 s de compilação no primeiro arranque. Veredicto: **não serve para o chat**;
  vale uma experiência (prioridade baixa, depois de R7) para fala para texto e embeddings em segundo
  plano.
- **Orçamento da GPU de 4 GB (6.4):** o Rápido (Qwen3.5-4B, **3.5 GB medidos** com contexto de 8K) e
  a voz local não cabem juntos. Regra: **um só "dono" da GPU de cada vez** — no modo voz a GPU fica
  com a fala para texto (~0.75 GB, estimado) e a conversa rápida (Qwen3.5-2B, **1.9 GB medidos**) e o
  Rápido passa para o CPU.

---

## 2. Estado atual no Cortex Desktop

Lido em `src-tauri/src/chat/models/` e `webview/pages/app/settings/models.ts` (commit `836e100`).

### 2.1 Três caminhos para modelos locais

| Caminho | Onde | O que o utilizador vê |
|---|---|---|
| **Built-in** (candle, Rust puro) | `local_models.rs`, `local_models/generation.rs` | Cartão "Built-in models" em Definições → Providers, com botão Download por modelo; os modelos instalados aparecem no seletor como `local/<id>` em "Built-in (on this computer)". |
| **Ollama** | `providers.rs` (`vendor: "ollama"`, `http://localhost:11434/v1`) | Tudo o que o daemon listar (sem curadoria). |
| **llama.cpp, LM Studio ou vLLM** | `providers.rs` (`vendor: "llamacpp"`, `/v1/models`) | Tudo o que o servidor listar (sem curadoria). |
| **Auto** (router) | `router.rs` | Entrada "Auto" no seletor que escolhe entre um modelo *rápido* e um *forte* por heurística de palavras-chave (código, anexos, imagens, >1 200 caracteres, ≥3 perguntas, palavras como "analisa", "compara"). |

### 2.2 Catálogo do runtime integrado (`CATALOG`)

| Tipo | Modelos oferecidos | N.º |
|---|---|---|
| Chat | Qwen 2.5 0.5B (500 MB), Qwen 2.5 1.5B (1.1 GB), SmolLM2 1.7B (1.06 GB), Qwen 3 4B (2.5 GB), Qwen 2.5 7B (4.7 GB) | 5 |
| Embeddings | MiniLM L6 (90 MB, "English first") | 1 |
| Voz (Whisper) | tiny, base, small, large-v3-turbo | 4 |
| Retirados (só visíveis se instalados) | Qwen 2.5 3B, Llama 3.2 1B, Llama 3.2 3B | (3) |

**Total visível: 10 modelos para descarregar (5 de chat)**, mais um número ilimitado vindo do
Ollama/llama.cpp. O utilizador tem de escolher por nome técnico e tamanho, sem saber qual serve o
seu hardware.

### 2.3 Limitações técnicas do runtime integrado

- `Device::Cpu` fixo em geração e *embeddings*: **não usa a GPU NVIDIA nem a Arc nem a NPU**.
- Arquiteturas aceites: `qwen2` (com *batching* próprio, `batched_qwen2.rs`), `llama`, `qwen3`.
  Qualquer outra (p. ex. `qwen35`, `gemma4`, `lfm3`) dá "Models of the `…` kind are not supported yet".
- `CONTEXT = 8_192` tokens; o seletor marca os modelos locais com `reasoning: false`, `tools: false`
  — **sem *tool calling* nem visão** localmente.
- *Embeddings*: MiniLM-L6 (384 dim., inglês) — fraco para documentos em português.

---

## 3. Panorama de modelos (dezembro de 2026)

Datas de criação e licenças confirmadas na API do Hugging Face a 2026-12-15. Tamanhos Q4_K_M são os
ficheiros GGUF da Unsloth/ggml-org (sem o *mmproj* de visão, indicado à parte quando existe).

### 3.1 Chat geral, raciocínio e *tool calling* — por classe de tamanho

| Classe | Modelo (HF) | Lançamento | Licença | Parâm. | Contexto | Q4_K_M | PT | Notas |
|---|---|---|---|---|---|---|---|---|
| ~1B | [Qwen3.5-0.8B](https://huggingface.co/Qwen/Qwen3.5-0.8B) | 2026-02-28 | Apache-2.0 | 0.87B | 262K | 0.53 GB (+0.2 mmproj) | sim (201 línguas) | Multimodal; bom para títulos, reescritas, router generativo. |
| ~2B | [Qwen3.5-2B](https://huggingface.co/Qwen/Qwen3.5-2B) | 2026-02-28 | Apache-2.0 | 2.27B | 262K | 1.28 GB (+0.67) | sim | Tau2 61.5 (via card Nemotron Bolt). |
| ~2B | [LFM3-1.7B](https://huggingface.co/LiquidAI/LFM3-1.7B) | 2026-10 | LFM Open License v1.0 (verificar termos) | 1.73B | 256K | ~1 GB a 4 bits | **sim** (16 línguas) | IFEval 96.7, **BFCL v4 71.4** (vendor). Muito rápido em CPU/iGPU. |
| ~2B | [Gemma 4 E2B](https://huggingface.co/google/gemma-4-E2B-it) | 2026-03 | Apache-2.0 | 2B efetivos (5B c/ PLE) | 128K | 3.11 GB | sim (140+ pré-treino) | Áudio nativo. MMLU-Pro 60.0. |
| 3–4B | **[Qwen3.5-4B](https://huggingface.co/Qwen/Qwen3.5-4B)** | 2026-02-27 | Apache-2.0 | 4.66B | 262K | **2.74 GB** (+0.67) | sim | MMLU-Pro 79.1, GPQA 76.2, IFEval 89.8, **Tau2 79.9**, BFCL-v4 50.3, LCB v6 55.8. |
| 3–4B | [Gemma 4 E4B](https://huggingface.co/google/gemma-4-E4B-it) | 2026-03 | Apache-2.0 | 4.5B ef. (8B c/ PLE) | 128K | 4.98 GB (+0.99) | sim | MMLU-Pro 69.4, Tau2 42.2. |
| 3–4B | [Nemotron 3 Nano 4B](https://huggingface.co/nvidia/NVIDIA-Nemotron-3-Nano-4B-BF16) | 2026-03 | OpenMDW-1.1 | 4B | — | ~2.9 GB (Ollama) | não listado | Alternativa citada por guias de dez. 2026. |
| 7–9B | **[Qwen3.5-9B](https://huggingface.co/Qwen/Qwen3.5-9B)** | 2026-02-27 | Apache-2.0 | 9.65B | 262K (1M c/ YaRN) | **5.68 GB** (+0.92) | sim | MMLU-Pro 82.5, GPQA 81.7, IFEval 91.5, **BFCL-v4 66.1**, Tau2 79.1, LCB 65.6. |
| 7–9B | [AMALIA-9B](https://huggingface.co/amalia-llm/AMALIA-9B-0626-DPO) | 2026-07-01 | Apache-2.0 | 9B | 32K | ~5.5 GB (comunidade) | **PT-PT nativo** | Consórcio de universidades portuguesas (base EuroLLM). Sem números comparativos no card. |
| 12–14B | **[Gemma 4 12B](https://huggingface.co/google/gemma-4-12B-it)** | 2026-05-23 | Apache-2.0 | 11.96B denso | 256K | 7.22 GB Q4_0 ([QAT oficial 6.98 GB](https://huggingface.co/google/gemma-4-12B-it-qat-q4_0-gguf)) | sim | Texto+imagem+áudio+vídeo. MMLU-Pro 77.2, GPQA 78.8, LCB 72.0, Tau2 69.0. |
| 12–14B | [Ministral 3 14B](https://huggingface.co/mistralai/Ministral-3-14B-Instruct-2512) | 2025-10/12 | Apache-2.0 | 14B | — | ~8.5 GB | sim | Geração anterior; ainda útil para PT. |
| MoE ~15B-A2.5B | **[MiniCPM5-15B-A2.5B](https://huggingface.co/openbmb/MiniCPM5-15B-A2.5B)** | 2026-11 | Apache-2.0 | 15B / 2.5B ativos | 512K | **9.78 GB** | **não declarado** (EN/ZH) | MMLU-Pro 83.5, LCB 82.1, BFCL-v4 65.1, **SWE-bench V 68.4** (vendor). Ótimo para código em 16–32 GB. |
| MoE ~26B-A4B | **[Gemma 4 26B-A4B](https://huggingface.co/google/gemma-4-26B-A4B-it)** | 2026-03-11 | Apache-2.0 | 25.8B / 3.8B ativos | 256K | **16.95 GB** (+1.19) | sim | MMLU-Pro 82.6, GPQA 82.3, LCB 77.1, Tau2 68.2. |
| MoE ~35B-A3B | **[Qwen3.6-35B-A3B](https://huggingface.co/Qwen/Qwen3.6-35B-A3B)** | 2026-04-15 | Apache-2.0 | 36B / 3B ativos | 262K | **22.13 GB** (+0.9) | sim | No *harness* da NVIDIA: MMLU-Pro 85.6, GPQA 83.4, **SWE-bench V 70.1**, Terminal-Bench 44.4. |
| MoE ~26B-A3.4B | [Inkling 2 Mini](https://huggingface.co/unsloth/Inkling-2-Mini-GGUF) (Thinking Machines) | 2026-11-20 | Apache-2.0 | 26.2B / 3.4B (5.4B c/ *loop*) | 1M | 16.61 GB | fraco fora do inglês (card) | SWE-bench V 79.2 (vendor); pede ≥32 GB; tende a *loops* de raciocínio. Experimental. |
| MoE ~35B-A3B | [Qwen4-35B-A3B](https://huggingface.co/Qwen/Qwen4-35B-A3B) | **2026-12-03** | Apache-2.0 | 35B/3B + ~20B tabelas n-grama | 1M | **35.2 GB** (2 ficheiros) | não listado | Topo do Progress Index da AA para 4–40B. **Não cabe em 30 GB de RAM** a Q4. |
| MoE ~30B-A3B | [Nemotron 3.5 Lightning 30B-A3B](https://huggingface.co/nvidia/NVIDIA-Nemotron-3.5-Lightning-30B-A3B-BF16) | 2026-08-11 | OpenMDW-1.1 | 30B/3B | 1M | GGUF ggml-org | não (EN+5) | Atrás do Qwen3.6 na maioria dos testes da própria NVIDIA. |
| MoE 21B-A3.6B | [gpt-oss-20b](https://huggingface.co/openai/gpt-oss-20b) | 2025-08 | Apache-2.0 | 21B/3.6B | 128K | 11.62 GB | razoável | Ainda referência em guias para GPUs de 16 GB. |

Leituras transversais:
- Guias de dez. 2026 que reconferem a biblioteca do Ollama colocam **qwen3.5:4b** em 8 GB,
  **qwen3.5:9b** em 16 GB e **gemma4:26b / qwen3.6:27b** em 24–32 GB ([locul.ai, atualizado
  2026-12-15](https://locul.ai/blog/best-local-llm)).
- Artificial Analysis considerou o Qwen3.5-9B e o 4B os mais inteligentes nas suas classes (<10B) à
  data de lançamento ([AA, 2026-03-05](https://artificialanalysis.ai/pt/articles/qwen3-5-small-models)).
- **Português:** Qwen3.5 declara 201 línguas e Gemma 4 140+ (35+ "out of the box"), mas nenhum dos
  cards nomeia o português explicitamente. LFM3 e Granite Switch nomeiam-no. Para PT-PT idiomático, o
  único modelo dedicado e atual é o **AMALIA-9B** (sem *benchmarks* comparativos no card; ver relatório
  técnico [arXiv 2603.26511](https://arxiv.org/abs/2603.26511)). Recomendação: testar com um conjunto
  pequeno de prompts PT-PT antes de fixar o *default*.

### 3.2 Código

| Hardware | Escolha | Porquê |
|---|---|---|
| 8 GB | Qwen3.5-4B (thinking) | LCB v6 55.8; único que cabe com folga. |
| 16 GB | Qwen3.5-9B ou **MiniCPM5-15B-A2.5B** | MiniCPM5: SWE-bench V 68.4 a 9.8 GB, 2.5B ativos ⇒ rápido em CPU. |
| 32 GB | **Qwen3.6-35B-A3B** | Melhor SWE-bench/Terminal-Bench open-weight que cabe em 32 GB ([NVIDIA](https://huggingface.co/nvidia/NVIDIA-Nemotron-3.5-Lightning-30B-A3B-BF16)). |
| 24 GB VRAM | Devstral Small 2 24B, Qwen3-Coder-30B-A3B | Picks de código de [locul.ai](https://locul.ai/blog/best-local-llm). |
| 64 GB Mac / 48 GB VRAM | Qwen4-35B-A3B | Mais recente; 37 GB no Ollama. |

### 3.3 Visão (VLM)

Qwen3.5 (todos os tamanhos) e Gemma 4 são **multimodais nativos** — o mesmo modelo de chat faz visão
com um ficheiro *mmproj* extra (0.2–1.2 GB). Isto simplifica o catálogo: "Visão" deixa de ser um
modelo à parte. Alternativas especializadas: [LFM3-VL-2B](https://huggingface.co/LiquidAI/LFM3-VL-2B)
(rápido), [Molmo3-4B/8B](https://huggingface.co/allenai/Molmo3-8B) (Apache-2.0, apontar/contar),
[Granite Vision 5.0 4B](https://huggingface.co/ibm-granite/granite-vision-5.0-4b) (Apache-2.0, GGUF
oficial, documentos).

### 3.4 OCR e documentos

| Modelo | Parâm. | Licença | Notas |
|---|---|---|---|
| [Granite Docling V2](https://huggingface.co/ibm-granite/granite-docling-v2-2b) 500M / 2B | 0.54B / 2.2B | Apache-2.0 | Sai DocLang → Markdown/HTML/JSON via docling-core. 94.0% / 95.8% (1-NED, *benchmark* dos autores). Português não listado nas 12 línguas. |
| [DeepSeek-OCR-2](https://huggingface.co/deepseek-ai/DeepSeek-OCR-2) | 3.4B | Apache-2.0 | 2026-01-27. |
| [PP-OCRv6](https://huggingface.co/PaddlePaddle/PP-OCRv6_small_rec_onnx) tiny/small/medium | pequenos | Apache-2.0 | 2026-06; versões **ONNX**, ideais para CPU sem GPU. |
| Qwen3.5-4B/9B (VLM genérico) | — | Apache-2.0 | Suficiente para faturas, recibos, capturas de ecrã; dá JSON diretamente. |

Recomendação: **PP-OCRv6 (ONNX) para OCR puro rápido** + **VLM do catálogo (Qwen3.5) para extração
estruturada**; Granite Docling V2 500M como opção "documentos complexos" (tabelas, layout).

### 3.5 Embeddings e reranker (RAG)

| Modelo | Parâm. | Licença | MMTEB v2 (multilingue) | PT | Contexto | Notas |
|---|---|---|---|---|---|---|
| **[harrier-oss-v1-0.6b](https://huggingface.co/microsoft/harrier-oss-v1-0.6b)** (Microsoft, 2026-03-30) | 0.6B | **MIT** | **69.0** | **sim (listado)** | 32K | 1024 dim.; queries com "Instruct: …\nQuery: …". Arquitetura qwen3. |
| [harrier-oss-v1-270m](https://huggingface.co/microsoft/harrier-oss-v1-270m) | 0.27B | MIT | 66.5 | sim | 32K | Para 8 GB / CPU fraco. |
| [Qwen3-Embedding-0.6B](https://huggingface.co/Qwen/Qwen3-Embedding-0.6B) | 0.6B | Apache-2.0 | ~64.3 | sim | 32K | Muito suportado (Ollama, llama.cpp). |
| [EmbeddingGemma 2](https://huggingface.co/google/embeddinggemma-2) | 0.74B (270M texto) | Apache-2.0 | 61.36 | 100+ línguas | 8K | Multimodal (texto+imagem+áudio), Matryoshka 128–768. |
| [Granite Embedding 97M multilingual R2](https://huggingface.co/ibm-granite/granite-embedding-97m-multilingual-r2) | 97M | Apache-2.0 | 60.3 (retrieval) | sim | — | Minúsculo. |
| MiniLM-L6 (atual) | 22M | Apache-2.0 | — | **não** | 256 | Substituir. |

Topo absoluto da MMTEB v2 a 2026-12-15: harrier 27B (74.3), KaLM Gemma3 12B (72.3), Qwen3-Embedding-8B
(70.6) ([isitsota](https://isitsota.com/benchmarks/mteb-multilingual)) — demasiado grandes para o caso
de uso.

**Reranker:** [Qwen3-Reranker-0.6B](https://huggingface.co/Qwen/Qwen3-Reranker-0.6B) (Apache-2.0) é
o *default* seguro. [jina-reranker-v3](https://huggingface.co/jinaai/jina-reranker-v3) pontua mais no
BEIR mas é **CC-BY-NC-4.0** (excluir). [Nemotron-3.5-Rerank-1B](https://huggingface.co/nvidia/Nemotron-3.5-Rerank-1B-BF16)
(OpenMDW) é alternativa. Comparações em [Querit-Reranker, arXiv 2606.19037](https://arxiv.org/pdf/2606.19037).

### 3.6 Pequenos modelos de *function calling* ("estilo FunctionGemma")

| Modelo | Tamanho | Licença | Uso |
|---|---|---|---|
| [FunctionGemma 270M](https://huggingface.co/google/functiongemma-270m-it) | 0.24 GB Q4 | Gemma Terms | Base para *fine-tune* de chamadas a funções num domínio fechado; não é um modelo geral. |
| [LFM3-1.7B](https://huggingface.co/LiquidAI/LFM3-1.7B) | ~1 GB | LFM Open | BFCL v4 71.4 (vendor) — o melhor pequeno em ferramentas declarado. |
| [Nemotron 3.5 Bolt E2B](https://huggingface.co/nvidia/NVIDIA-Nemotron-3.5-Bolt-E2B-BF16) (variante [2 GB Q4_K_M](https://huggingface.co/nvidia/NVIDIA-Nemotron-3.5-Bolt-E2B-2GB)) | 2B ef. | OpenMDW-1.1 | Gemma 4 E2B destilado para *tool use* multi-turno e baixa latência. |
| [Falcon-H1-Tiny-Tool-Calling-90M](https://huggingface.co/tiiuae/Falcon-H1-Tiny-Tool-Calling-90M) | 90M | — | Experimental. |
| [Arch-Router-1.5B](https://huggingface.co/katanemo/Arch-Router-1.5B) | 1.5B | — | Router generativo por preferências (2025). |

Para **decisões** (escolher modo, escalar ou não, risco) a classe certa já não é esta — é a dos
modelos de decisão (secção 4).

### 3.7 Modelos pequenos (≤ 3B) para hardware fraco

Para portáteis de 4–8 GB sem GPU, Chromebooks com Linux, PCs antigos. Datas, licenças, línguas
declaradas e parâmetros confirmados na API do Hugging Face a 2026-12-16; tamanhos Q4_K_M dos
repositórios GGUF oficiais ou da Unsloth.

**RAM livre necessária (estimativa):** ficheiro Q4 + KV de 8K tokens (0.1–0.4 GB nestes modelos, que
usam GQA ou atenção híbrida) + ~0.5 GB do `llama-server`. O SO e a app ocupam 3–4 GB num portátil de
8 GB, por isso sobram ~4 GB para modelos.

**Português:** "declarado" = a língua aparece na lista do card; nenhum destes modelos tem uma medição
pública de PT-PT. Os únicos números multilingues comparáveis são os do MMMLU do Qwen3.5 (abaixo). Com
estes tamanhos, esperar português correto mas pobre, com tendência para brasileirismos — **validar com
o teste cego de PT-PT** da secção 9.

#### Texto e *tool calling*

| Modelo | Lançamento | Licença | Parâm. | Q4_K_M | RAM livre (est.) | PT | Notas (números do próprio autor) |
|---|---|---|---|---|---|---|---|
| [Qwen3.5-0.8B](https://huggingface.co/Qwen/Qwen3.5-0.8B) | 2026-02-28 | Apache-2.0 | 0.87B | 0.53 GB | ~1.2 GB | declarado (201 línguas); MMMLU 34.1 / 44.3 c/ *thinking* ⇒ **fraco** | Títulos, classificar, resumos curtos. MMLU-Pro 29.7, IFEval 52.1. |
| [LFM2.5-1.2B-Instruct](https://huggingface.co/LiquidAI/LFM2.5-1.2B-Instruct) | 2026-01-06 | LFM Open v1.0 | 1.17B | 0.73 GB | ~1.3 GB | **não** (en, ar, zh, fr, de, ja, ko, es) | Evitar para PT. |
| [MiniCPM5-1B](https://huggingface.co/openbmb/MiniCPM5-1B) | 2026-05-21 | Apache-2.0 | 1.08B | 0.69 GB | ~1.3 GB | não (EN/ZH) | — |
| **[LFM3-1.7B](https://huggingface.co/LiquidAI/LFM3-1.7B)** | 2026-10-23 | LFM Open v1.0 (*termos não verificados*) | 1.73B | **1.10 GB** | ~1.8 GB | **declarado** (16 línguas) | IFEval 96.7, **BFCL v4 71.4**, 256K. O melhor pequeno em ferramentas, segundo o autor. |
| **[Qwen3.5-2B](https://huggingface.co/Qwen/Qwen3.5-2B)** | 2026-02-28 | Apache-2.0 | 2.27B | **1.28 GB** (+0.67 visão) | ~2.0 GB | declarado; **MMMLU 56.9 / 63.1** | Sem *thinking* por omissão. MMLU-Pro 55.3 / 66.5, IFEval 61.2 / 78.6, BFCL v4 43.6, Tau2 48.8. O card avisa que, com *thinking*, entra mais vezes em ciclos. |
| [Aion 1.0 Instruct 2.3B](https://huggingface.co/microsoft/Aion-1.0-Instruct-2.3B) (Microsoft) | 2026-11-18 | **MIT** | 2.29B | ~1.4 GB (GGUF da comunidade; não verificado) | ~2 GB | declarado (8 línguas; 6% dos dados) | Será o SLM do Windows a partir do fim de jan. 2027. MMLU-Pro 33.4, IFEval 83.9, 32K. Fraco em raciocínio. |
| [MiniCPM5-2B](https://huggingface.co/openbmb/MiniCPM5-2B) | 2026-09 | Apache-2.0 | 2.52B | 1.56 GB | ~2.2 GB | **não** (EN/ZH) | MMLU-Pro 70.8, IFEval 86.7, BFCL v4 66.6. Atenção: o card dá ao Qwen3.5-2B números diferentes dos do próprio Qwen. |
| [Gemma 4 E2B](https://huggingface.co/google/gemma-4-E2B-it) | 2026-03 | Apache-2.0 | 2B efetivos (5B c/ PLE) | **3.11 GB** (+0.99) | ~4 GB | declarado (140+ no pré-treino) | Ficheiro grande para um "2B". Áudio nativo. MMLU-Pro 60.0. |
| [Nemotron 3.5 Bolt E2B](https://huggingface.co/nvidia/NVIDIA-Nemotron-3.5-Bolt-E2B-2GB) | 2026-11 | OpenMDW-1.1 | 2B ef. | 4.09 GB | ~4.5 GB | **não** (EN, ES, FR, DE, IT, JA) | *Tool use* multi-turno; Tau2 31.3 (o Qwen3.5-2B tem 61.5 no mesmo card). |
| [SmolLM3-3B](https://huggingface.co/HuggingFaceTB/SmolLM3-3B) | 2025-07-08 | Apache-2.0 | 3.08B | 1.92 GB | ~2.6 GB | declarado (6 línguas oficiais) | Geração anterior; totalmente aberto (dados e receita). |
| **[Granite 4.2 3B](https://huggingface.co/ibm-granite/granite-4.2-3b)** | 2026-08-25 | Apache-2.0 | 3.66B | **2.24 GB** | ~3 GB | **testado** (12 línguas, inclui PT) | MMLU-Pro 67.8, BFCL v4 52.4, IFBench 74.3, 128K. Sem visão. |
| [Phi-4-mini-instruct](https://huggingface.co/microsoft/Phi-4-mini-instruct) | 2025-02-19 | MIT | 3.84B | 2.49 GB | ~3.2 GB | declarado | Geração anterior. |
| [Nemotron 3 Nano 4B](https://huggingface.co/nvidia/NVIDIA-Nemotron-3-Nano-4B-BF16) | 2026-03-07 | NVIDIA Open Model | 3.97B | 2.90 GB | ~3.6 GB | não (EN) | — |
| [Tucano2-qwen-3.7B](https://huggingface.co/Polygl0t/Tucano2-qwen-3.7B-Instruct) | 2026-02-12 | Apache-2.0 | 3.76B | (sem GGUF oficial verificado) | ~3 GB | **pt-BR nativo** | Treinado para português do Brasil; não para PT-PT. |

Para *function calling* num domínio fechado continua a existir a
[FunctionGemma 270M](https://huggingface.co/google/functiongemma-270m-it) (0.24 GB), mas só depois
de um *fine-tune*; as decisões ficam com o Decisor (secção 4).

#### Visão pequena

| Modelo | Licença | Ficheiros (modelo + *mmproj*) | PT | Notas |
|---|---|---|---|---|
| [Qwen3.5-0.8B](https://huggingface.co/Qwen/Qwen3.5-0.8B) | Apache-2.0 | 0.53 + 0.20 GB | declarado | OCRBench 79.1, MMMU 47.4 (sem *thinking*). |
| **[Qwen3.5-2B](https://huggingface.co/Qwen/Qwen3.5-2B)** | Apache-2.0 | 1.28 + 0.67 GB | declarado | **OCRBench 85.4**, MMMU 64.2. O mesmo modelo do Rápido: visão sem descarga extra de outro modelo. |
| [LFM3-VL-2B](https://huggingface.co/LiquidAI/LFM3-VL-2B) | LFM Open v1.0 | 1.10 + 0.20 GB (Q8) | declarado | O par mais leve. |
| [MiniCPM-V 4.7 1B](https://huggingface.co/openbmb/MiniCPM-V-4.7-1B) | Apache-2.0 | 0.67 + 0.90 GB | não declarado | 2026-10; GGUF oficial com variante *thinking*. |
| [Gemma 4 E2B](https://huggingface.co/google/gemma-4-E2B-it) | Apache-2.0 | 3.11 + 0.99 GB | declarado | Também ouve áudio. |
| [Granite Docling V2 500M](https://huggingface.co/ibm-granite/granite-docling-v2-2b) | Apache-2.0 | ~0.5B | não listado | Só documentos (secção 3.4). |

#### Velocidade em máquinas fracas (estimativa)

Mesmo método da secção 5.2. Um portátil barato de 8 GB com DDR4-3200 em **dual-channel** tem ~25–35
GB/s efetivos; com **um só módulo** (frequente em portáteis baratos) tem metade.

| Modelo | Dual-channel | Single-channel |
|---|---|---|
| Qwen3.5-0.8B | 30–50 tok/s | 15–25 tok/s |
| Qwen3.5-2B / LFM3-1.7B | 15–25 tok/s | 8–12 tok/s |
| Qwen3.5-4B | 7–12 tok/s | 4–6 tok/s |

#### Como os três perfis encaixam em máquinas fracas

| Máquina | Rápido | Equilibrado (+visão) | Inteligente | Embeddings | Decisor |
|---|---|---|---|---|---|
| **4 GB de RAM** | Qwen3.5-0.8B | Qwen3.5-2B, se houver ~2 GB livres; senão cloud | cloud ou **"Não disponível neste computador"** | harrier-oss-v1-270m ou Granite Embedding 97M | Laya |
| **8 GB de RAM, sem GPU** | **Qwen3.5-2B** | **Qwen3.5-4B** | cloud ou **"Não disponível neste computador"** | harrier-oss-v1-270m | Laya |
| **8 GB com iGPU recente** (Arc, Radeon 7xx/8xx) | Qwen3.5-2B | Qwen3.5-4B (iGPU via Vulkan, se o teste de arranque o confirmar) | cloud | harrier-270m | Laya |

Escolhas:
- **Uma só família (Qwen3.5) nos três perfis** das máquinas fracas: o mesmo modelo de conversa, o
  mesmo formato de ferramentas e o mesmo *mmproj* simplificam o motor e os testes. É também a única
  família pequena com números multilingues publicados.
- **Alternativas em "Ver todos os modelos":** LFM3-1.7B quando as ferramentas importam mais
  (verificar a licença LFM antes de o pôr no catálogo por omissão); Granite 4.2 3B quando se quer
  português testado e Apache-2.0 sem visão; MiniCPM5-2B só para inglês.
- Com "Privado (no computador)" ligado e sem modelo que caiba, o perfil Inteligente mostra-se
  desativado com o motivo ("Precisa de 16 GB de memória") em vez de carregar algo que não responde.

---

## 4. Modelos de decisão (Decision Index)

### 4.1 O que são

Um **modelo de decisão** ("System One model") recebe um **estado** (texto, JSON, documento, por vezes
imagem) e **perguntas tipadas** — `choice` (uma de N opções), `noul` (sim/não), `score` (escala
ordinal), e nalguns `locate` (extrair um excerto literal) — e devolve **uma probabilidade por opção
numa única passagem**, sem gerar texto. Isto torna-os **baratos, rápidos (dezenas de ms) e
calibrados**: a resposta é aplicada quando a confiança passa um limiar, e caso contrário passa para
uma pessoa ou um modelo mais capaz ([AA Decision Index v2, 2026-11-08](https://artificialanalysis.ai/articles/decision-index-v2);
[metodologia v2.1](https://artificialanalysis.ai/methodology/decision-index)).

O **Artificial Analysis Decision Index v2.1** (nov. 2026 →) combina: AA-Paperclip (decisões e
extração em currículos, recibos, faturas e artigos, 30%), EvalSafe-O\*NET-AA (juízo profissional,
15%), When2Call (*tool calling*, 10%), AA-Omniscience-Decision (conhecimento/alucinação, 15%),
HLE-MultiChoice (raciocínio, 15%) e AA-Symmetry (invariância a reformulações/ordem/negação, 15%). A
pontuação combina exatidão com o *Brier score* (calibração), com 50 a separar certo de errado
([metodologia](https://artificialanalysis.ai/methodology/decision-index)). Os modelos de linguagem
são avaliados pedindo as probabilidades em JSON.

### 4.2 Jev

- **Fabricante:** TypeSafe AI. Primeiro "System One Model" público, em *early access*; lançado a
  15 set. 2026 ([pinggy](https://pinggy.io/blog/best_open_source_jev_alternatives_self_hosted_decision_models/),
  [typesafe.ai](https://typesafe.ai)).
- **Acesso:** **só API, proprietário**. Pesos, tamanho, arquitetura e línguas **não divulgados**
  (não verificado).
- **Preço:** US$ 42 por **mil milhões** de tokens de entrada (= US$ 0.042/M); saída gratuita
  ([typesafe.ai](https://typesafe.ai); [Pydantic registry](https://pydantic.dev/models/benchmarks/jev_decision_index/)).
- **Latência:** 0.114 s vs 8.6 s de uma abordagem com LLM num exemplo do fabricante; ~92 ms por
  tarefa segundo a AA ([AA v2](https://artificialanalysis.ai/articles/decision-index-v2)).
- **Qualidade:** Jev 1.14 = **60.2** no *Jev Decision Index* 0.4.1 (índice comunitário, 3.º lugar a
  2026-12-03) ([Pydantic](https://pydantic.dev/models/benchmarks/jev_decision_index/)); Jev 1.13
  liderava o AA Decision Index **v1.0** com 58 ([AA](https://artificialanalysis.ai/articles/artificial-analysis-decision-index)).
  Num estudo independente, jev-1.13 bate o Qwen3.8-27B em 27 de 37 conjuntos e o Gemma-4-E4B em
  todos, com probabilidades bem calibradas, mas degrada em línguas com poucos recursos e precisa de
  limiares afinados em decisões binárias ([arXiv 2609.37647](https://arxiv.org/abs/2609.37647)).
- **Pontuação no AA v2.1:** o gráfico só é legível com JavaScript; **não foi possível ler os valores
  v2.1** (só os nomes: Jev 1.14, Decider v1.3, Drex 2.0, Gemini Decision 2, SubQ Snap 1.3, …).

### 4.3 Os melhores (cloud e abertos)

AA Decision Index **v2** (lançamento a 2026-11-08; valores v2.1 não legíveis):

| Modelo | Fabricante | Score v2 | Pesos | Custo / 1M tarefas | Latência |
|---|---|---|---|---|---|
| Claude Haiku 5.5 (Max) | Anthropic | **77** | não | US$ 6 240 | 32.7 s |
| GPT-6 Luna (Max) | OpenAI | 76 | não | US$ 1 530 | 11.3 s |
| Drex Max v1.1 | Nace.AI | 73 | — | US$ 102 | 275 ms |
| GLiDE v1.2 | Fastino Labs | 73 | sim (licença comunitária) | US$ 780 | — |
| Mammoth 27B | Baseten/Base Labs | 72 | MIT | — | ~96 ms |
| Nemotron 3.5 Decision 8B | NVIDIA | 66 (v2.1, NVFP4) | OpenMDW | — | — |
| Celeris-1.1 Decision | Celeris | — | — | **US$ 14** | 56 ms |
| Jev 1.14 | TypeSafe | — | não | — | 92 ms |

Fontes: [AA v2](https://artificialanalysis.ai/articles/decision-index-v2),
[card Nemotron Decision](https://huggingface.co/nvidia/NVIDIA-Nemotron-3.5-Decision-8B-BF16).
Nota: os LLMs de topo ganham em qualidade mas são **100–1000× mais lentos e caros** por decisão.

### 4.4 Quais correm localmente neste PC

O **llama.cpp** ganhou o endpoint **`/v1/systemone`** no PR [#29818](https://github.com/ggml-org/llama.cpp/pull/29818),
*merged* a **2026-10-02**, para os modelos **laya, julia-1, lev, openjev e kev**; GGUFs oficiais em
`ggml-org`. Tipos de pergunta: `choice`, `noul`, `score`. O PR descreve-os como "*embedding models*
com uma cabeça de decisão" — logo, custo de uma passagem de *prefill*, sem geração.

| Modelo | Base | Licença | GGUF | Tamanho | Score | Línguas | Neste PC |
|---|---|---|---|---|---|---|---|
| **[Laya multilingual](https://huggingface.co/convaiinnovations/laya-multilingual)** | mmBERT 322M | Apache-2.0 | [ggml-org/Laya-GGUF](https://huggingface.co/ggml-org/Laya-GGUF) (0.45 GB Q8) | 0.42B | DI baixo (9.2 no 0.4.1, zero-shot); XNLI 0.73 | 100+ (inclui PT) | **CPU, ms.** Precisa de *fine-tune*/calibração para tarefas próprias. |
| **[Kev 0.8B / 4B](https://huggingface.co/jaredpalmer/kev-4b)** | Qwen3.5 + LoRA | Apache-2.0 | [ggml-org/Kev-4B-GGUF](https://huggingface.co/ggml-org/Kev-4B-GGUF) 3.03 GB Q4_K_M; [0.8B](https://huggingface.co/ggml-org/Kev-0.8B-GGUF) 0.81 GB Q8 | 0.8B / 4B | 4B: 38.0 (breadth-v1) vs 54.0 do Jev | **só inglês** | 4B cabe na GPU de 4 GB. |
| [lev](https://huggingface.co/ggml-org/lev-GGUF) | qwen35 4B | Apache-2.0 | ggml-org | ~4B | não verificado | não verificado | Cabe na GPU. |
| [OpenJev](https://huggingface.co/ggml-org/OpenJev-GGUF) | qwen35 27B | **CC-BY-NC-4.0** | 19.4 GB Q4_K_M | 27B | — | — | Cabe em RAM, lento; **não comercial** ⇒ excluir. |
| [pplx-decider-flash v1.3](https://huggingface.co/perplexity-ai/pplx-decider-flash-v1.3) | Qwen3.5-4B | Apache-2.0 | comunidade (v1.2 oficial 5.2 GB Q8) | ~5B | **55.1** (Jev DI) | não declarado | Suporte em `/v1/systemone` **não verificado** (só CUDA documentado). Tem `locate`. |
| [elephant-1](https://huggingface.co/baselabs/elephant-1) | Qwen3.5-9B | MIT | comunidade 5.68 GB Q4_K_M | 9B | 60.26 (DI 0.4.1) | — | RAM; suporte llama.cpp como decisor não verificado. |
| [d3-flash](https://huggingface.co/vllm-sr/d3-flash) (vLLM Semantic Router) | Qwen3.5-9B | Apache-2.0 | [ggml-org](https://huggingface.co/ggml-org/vllm-d3-flash-GGUF) 6.6 GB | 8.4B | 55.8 (Jev DI 0.3.2) | — | Existe build NPU de terceiros ([FastFlowLM](https://huggingface.co/FastFlowLM/D3-Flash-NPU2)), não verificada. |
| [Granite Switch 4.1 8B](https://huggingface.co/ibm-granite/granite-switch-4.1-8b) (adaptador `decision`) | Granite 4.1 | Apache-2.0 | [oficial](https://huggingface.co/ibm-granite/granite-switch-4.1-8b-GGUF) 6.41 GB | 8.8B | 46.7 (Jev DI 0.3) | 12, **inclui PT** | RAM, ~8 tok/s est.; adaptadores por *control token*. |
| [Nemotron 3.5 Decision 8B](https://huggingface.co/nvidia/NVIDIA-Nemotron-3.5-Decision-8B-BF16) | Ministral 3 | OpenMDW | não | 8.5B (17 GB BF16) | **66** (AA v2.1) | multilingue | **Não**: exige GPU Ampere+ com memória para BF16/NVFP4. |

Outros abertos catalogados (sem verificação de detalhes): Sage Decision 1.5 (0.8B–27B, Intern-AI),
Strands Decider 2B, H2O-Lightning-4B, d1-3B / d1-omni-600M (Liquid AI), GLiNER2.5-Decide (Fastino)
([LLM Reference](https://www.llmreference.com/decision-models)).

### 4.5 Como o Cortex deve usar um modelo de decisão

Hoje o `router.rs` decide "rápido vs forte" por palavras-chave. Proposta: uma **camada de decisão**
(o **Decisor** da visão canónica: Laya local primeiro, Kev-4B para dúvidas, Haiku 5.5 na cloud)
com três níveis, todos com a mesma interface (`decide(state, questions) -> {option: prob}`):

1. **Heurísticas atuais** (0 ms) — mantêm-se como pré-filtro e *fallback*.
2. **Decisor local** — `llama-server` com Laya-multilingual (CPU, sempre carregado, ~0.5 GB) para
   perguntas simples em PT; Kev-4B/lev na GPU para perguntas mais difíceis (em inglês: o *state* pode
   ser o texto original, mas as perguntas e opções devem ser escritas em inglês pelo Cortex).
   *Fallback* sem `/v1/systemone`: o modelo *Rápido* com gramática GBNF a forçar
   `{"choice": "..."}` e as *logprobs* do primeiro token como probabilidade.
3. **Decisor cloud** — Claude Haiku 5.5 (melhor score v2, desenhado para "classification, extraction,
   and routing") quando a confiança local fica abaixo do limiar.

| Decisão | Tipo | Opções / escala | Limiar sugerido | Se abaixo do limiar |
|---|---|---|---|---|
| **Modo** (chat / código / agente / pesquisa / visão) | `choice` | 5 | p ≥ 0.70 | Perguntar ao utilizador num *chip* ("Parece código — usar modo Código?"). |
| **Ferramenta a usar** (entre as ativas) | `choice` (+ "nenhuma") | N+1 | p ≥ 0.60 | Passar todas as ferramentas ao LLM e deixá-lo escolher. |
| **Responder já vs escalar** | `noul` ("o modelo local consegue responder bem?") | sim/não | sim se p ≥ 0.75 | Escalar para o modelo forte/cloud (se privacidade o permitir). |
| **Risco de aprovação** de uma ação de ferramenta | `score` | 0 inofensivo … 3 destrutivo/irreversível | auto-aprovar só se P(0) ≥ 0.9 **e** a ação estiver numa *allowlist* | Pedir aprovação. **Ações destrutivas pedem sempre aprovação**, independentemente do modelo. |
| **Extração estruturada** de documentos (fatura: emissor, NIF, total, data) | `choice`/`locate` por campo, ou VLM com JSON | — | campo aceite se p ≥ 0.8 | Marcar o campo como "a rever" na UI. |
| **Privacidade** (o texto tem dados pessoais/segredos?) | `noul` | sim/não | — | Se sim (p ≥ 0.3), **bloquear escalada para cloud**. |

Princípios: (a) a decisão é **barata e calibrada**, por isso pode correr em cada mensagem; (b) mostrar
o porquê na UI (o `Route.reason` já existe); (c) registar decisões + correções do utilizador para
afinar limiares (e, mais tarde, fazer *fine-tune* do Laya); (d) a decisão de risco **nunca** substitui
as regras de permissões existentes — só pode tornar o pedido de aprovação mais (não menos) frequente
fora da *allowlist*.

---

## 5. Desempenho esperado neste PC

### 5.1 Hardware (lido no sistema a 2026-12-15)

- **CPU:** Intel Core Ultra 7 265H, 16 núcleos/16 *threads* (`lscpu`).
- **RAM:** 30 GB visíveis (`free -g`; ~22 GB disponíveis com a sessão atual).
- **dGPU:** NVIDIA RTX 500 Ada Generation Laptop, 4 094 MiB, *driver* 620.85.02 (`nvidia-smi`).
  Barramento de 64 bits GDDR6 ⇒ ~128 GB/s (especificação pública; não verificada nesta sessão).
- **iGPU:** Intel Arc 130T/140T (Arrow Lake-P), memória partilhada.
- **NPU:** Intel AI Boost, geração 37xx, 13 TOPS INT8 (`/dev/accel/accel0`, módulo `intel_vpu`;
  detalhes e veredicto na secção 6.3).

### 5.2 Método de estimativa

A geração (*decode*) é limitada pela largura de banda de memória: **tok/s ≈ largura de banda efetiva ÷
bytes lidos por token** (≈ tamanho do GGUF para modelos densos; ≈ parâmetros ativos × ~0.6 B para MoE
a Q4). Pressupostos: RAM DDR5 dual-channel ~90–100 GB/s teóricos ⇒ **~55–65 GB/s efetivos** no CPU;
RTX 500 ~128 GB/s ⇒ **~100 GB/s efetivos** se o modelo couber todo na VRAM; a Arc partilha a mesma RAM
(decode ≈ CPU, mas *prefill* 3–5× mais rápido que o CPU). Margem de erro: ±40%. **Medir antes de fixar
*defaults*** (`llama-bench`) — feito a 2026-12-16 para quatro modelos, ver 5.4.

### 5.3 Estimativas e valores medidos (decode, Q4_K_M, contexto curto)

A coluna "medido" vem da secção 5.4 (melhor configuração de cada dispositivo; CPU com 6–8
*threads*). "—" quer dizer que o modelo não foi medido e só existe a estimativa.

| Modelo | Tamanho | Onde corre | tok/s estimados | tok/s **medidos** (16/12/2026) | Comentário |
|---|---|---|---|---|---|
| Qwen3.5-0.8B | 0.53 GB | CPU / GPU | 50–80 / 100+ | — | Router generativo, títulos. |
| LFM3-1.7B | ~1 GB | CPU | 40–55 | — | Ferramentas simples. Pela medição do 2B, o CPU deve ficar abaixo desta estimativa. |
| Qwen3.5-2B | 1.28 GB | CPU / GPU | 35–45 / 60–80 | **30 / 84** (CUDA; Vulkan 73) | CPU abaixo do estimado, GPU acima. |
| **Qwen3.5-4B** | 2.74 GB (+0.67 visão) | **GPU (cabe todo com 8K de contexto; com 16K não cabe — medido)** | **30–40** | **39** (CUDA; Vulkan 38) | *Rápido* neste PC. CPU: estimado 15–20, **medido 14**. |
| **Qwen3.5-9B** | 5.68 GB | GPU parcial (**medido: no máximo 18 de 32 camadas, ~55%**) + CPU | **10–14** | **12** (CUDA, 16–18 camadas); Vulkan parcial 6.8 | CPU só: estimado 8–10, **medido 8.1**. Arc 140T inteira: 8.5. |
| Gemma 4 12B | 7.2 GB | CPU (+GPU parcial) | 7–10 | — | |
| **MiniCPM5-15B-A2.5B** | 9.78 GB | CPU (+atenção na GPU) | **18–25** | — | 2.5B ativos. |
| **Gemma 4 26B-A4B** | 16.95 GB | CPU + atenção/KV na GPU (`--n-cpu-moe`) | **12–18** | **16** (CUDA + CPU); CPU só 11.7; Vulkan + CPU 9.4 | 3.8B ativos; deixa ~8 GB livres. |
| Qwen3.6-35B-A3B | 22.13 GB | CPU + GPU | 13–20 | — | Apertado em 30 GB (fechar apps). |
| Inkling 2 Mini | 16.61 GB | CPU + GPU | 10–15 | — | Experimental. |
| Qwen4-35B-A3B | 35.2 GB | — | **não cabe** | — | A menos que as tabelas n-grama possam ficar em disco (*mmap*) — não verificado. |
| Laya (decisão) | 0.45 GB | CPU | **< 50 ms por decisão** (est.) | — | Uma passagem de *prefill*. |
| harrier-0.6b (embeddings) | ~0.6 GB Q8 | CPU / GPU | ~200–500 frases/s GPU (est.) | — | |

### 5.4 Medições neste PC (16/12/2026)

Resumo em tabela, com os defeitos que saem daqui e o teste de português europeu que decidiu o Equilibrado (C4): [`docs/modelos-locais-medicoes.md`](../modelos-locais-medicoes.md).

#### Método

- **Ferramenta:** `llama-bench -p 512 -n 128 -r 3` — 512 tokens de *prompt* (*prefill*) e 128 tokens
  gerados (*decode*), três repetições por configuração, com aquecimento. Os valores são **média ±
  desvio-padrão** das três repetições. Não mede qualidade nem o efeito de contextos longos.
- **Build:** llama.cpp **b12977** (versão **v1.1.1**, *commit* `1579b0254`, publicada a 2026-12-04),
  binários oficiais para Linux x64 das *releases* de `ggml-org/llama.cpp`: `ubuntu-x64` (CPU),
  `ubuntu-vulkan-x64` e `ubuntu-cuda-13.5-x64` (+ `cudart`). Os SHA-256 conferem com os publicados no
  GitHub. Os três correram diretamente no Fedora 45 Silverblue, sem contentor e sem compilar.
- **Modelos:** Q4_K_M da Unsloth — `Qwen3.5-2B-Q4_K_M.gguf` (1.28 GB), `Qwen3.5-4B-Q4_K_M.gguf`
  (2.74 GB), `Qwen3.5-9B-Q4_K_M.gguf` (5.68 GB) e `gemma-4-26B-A4B-it-UD-Q4_K_M.gguf` (16.95 GB). Os
  SHA-256 conferem com os do Hugging Face. Sem *mmproj* (a visão não foi medida).
- **Máquina:** Core Ultra 7 265H — 6 núcleos P (CPU 0–5, 5.3 GHz), 8 núcleos E (4.6 GHz) e 2 núcleos
  LP-E (2.5 GHz), sem *hyper-threading*; 30 GB de RAM; RTX 500 Ada 4 GB (*driver* 620.85.02); Arc
  140T. **Ligado à corrente** (`online = 1`), governador `performance`.
- **Dispositivos vistos pelo llama.cpp:** `Vulkan0` = Intel Graphics (ARL), 23.6 GB partilhados;
  `Vulkan1` = RTX 500 Ada, 4 094 MiB; `CUDA0` = RTX 500 Ada, 3 789 MiB utilizáveis.
- **Carga da máquina:** a aplicação Cortex e um contentor SearXNG estavam abertos. Cada medição só
  arrancou com o CPU abaixo de 8% de ocupação e sem compilações a correr; nenhuma das medições
  apresentadas coincidiu com uma compilação. Duas medições que se sobrepuseram por engano foram
  repetidas e só o segundo valor está na tabela.
- **Memória da GPU:** pico lido no `nvidia-smi` (a GPU tinha 8–31 MiB ocupados em repouso). O valor
  "com 8K" foi medido à parte com `llama-completion -c 8192`, tal como o tempo de carregamento, com o
  ficheiro já na cache de páginas (o primeiro carregamento a partir do disco demora mais).
- **Onde está tudo:** `/var/tmp/claude-llm-bench-2026-12-16/` (27 GB: binários, modelos, *scripts* e
  resultados em `logs/`). Ficou em `/var/tmp` porque `/tmp` neste PC é memória RAM (*tmpfs* de 16 GB).
  Apagar com `rm -rf /var/tmp/claude-llm-bench-2026-12-16`.

#### Resultados

*Prefill* e *decode* em tokens/s. GPU com 6 *threads* de CPU. "ngl" = camadas na GPU.

| Modelo | Configuração | *Prefill* (tok/s) | *Decode* (tok/s) | VRAM no teste / com 8K | Carregar |
|---|---|---|---|---|---|
| **Qwen3.5-2B** | CPU, 6 *threads* | 156 ± 2 | 29.6 ± 0.5 | — | — |
| | CPU, 8 *threads* | 171 ± 8 | **30.4 ± 0.9** | — | — |
| | CPU, 14 *threads* | 207 ± 1 | 17.1 ± 1.0 | — | — |
| | CPU, 16 *threads* | 186 ± 3 | 19.2 ± 0.2 | — | — |
| | RTX 500, CUDA, tudo na GPU | 5 399 ± 245 | **84.5 ± 0.4** | 1.84 / 1.92 GB | 0.8 s |
| | RTX 500, Vulkan, tudo na GPU | 4 266 ± 324 | 73.1 ± 5.5 | 1.78 GB | — |
| | Arc 140T, Vulkan, tudo na GPU | 769 ± 47 | 30.7 ± 0.9 | (RAM partilhada) | — |
| **Qwen3.5-4B** | CPU, 6 *threads* | 68 ± 0.4 | **14.0 ± 0.1** | — | 1.1 s |
| | CPU, 6 *threads* fixadas nos núcleos P | 69 ± 0.3 | 14.3 ± 0.1 | — | — |
| | CPU, 8 *threads* | 71 ± 0.5 | 13.9 ± 0.2 | — | — |
| | CPU, 14 *threads* | 83 ± 0.5 | 6.8 ± 0.4 | — | — |
| | CPU, 16 *threads* | 77 ± 3 | 4.4 ± 0.1 | — | — |
| | RTX 500, CUDA, tudo na GPU | 2 302 ± 24 | **39.2 ± 0.3** | 3.28 / **3.51 GB** | 0.5 s |
| | RTX 500, Vulkan, tudo na GPU | 1 865 ± 78 | 37.7 ± 0.7 | 3.22 / 3.46 GB | 2.9 s |
| | Arc 140T, Vulkan, tudo na GPU | 322 ± 1 | 15.2 ± 0.1 | (RAM partilhada) | — |
| **Qwen3.5-9B** | CPU, 6 *threads* | 37 ± 1 | 7.7 ± 0.1 | — | — |
| | CPU, 8 *threads* | 38 ± 1 | **8.1 ± 0.03** | — | — |
| | CPU, 14 *threads* | 44 ± 1 | 4.0 ± 0.4 | — | — |
| | CPU, 16 *threads* | 45 ± 1 | 2.9 ± 0.2 | — | — |
| | RTX 500, CUDA, ngl 16 de 32 + CPU | 739 ± 9 | 11.6 ± 0.03 | 3.38 / 3.47 GB | 1.9 s |
| | RTX 500, CUDA, ngl 18 de 32 + CPU | 803 ± 14 | **11.9 ± 0.2** | 3.63 / 3.76 GB | 2.6 s |
| | RTX 500, Vulkan, ngl 16 de 32 + CPU | 718 ± 17 | 6.8 ± 0.2 | 3.30 GB | — |
| | Arc 140T, Vulkan, tudo na GPU | 186 ± 3 | 8.5 ± 0.2 | (RAM partilhada) | — |
| **Gemma 4 26B-A4B** | CPU, 6 *threads* | 46 ± 1 | 11.3 ± 0.1 | — | — |
| | CPU, 8 *threads* | 46 ± 0.3 | 11.7 ± 0.1 | — | — |
| | RTX 500, CUDA, `-ngl 99 --n-cpu-moe 99` (*experts* no CPU) | 412 ± 5 | **16.0 ± 0.3** | 3.25 / 3.56 GB | 5.7 s |
| | RTX 500, CUDA, ajuste automático (`--fit-target 256`) | 420 ± 5 | 16.0 ± 0.3 | 3.57 GB | — |
| | RTX 500, Vulkan, `-ngl 99 --n-cpu-moe 99` | 256 ± 4 | 9.4 ± 1.9 | 3.20 GB | — |

O que **não coube** ou falhou: Qwen3.5-9B com 20 ou mais camadas na RTX (falta de memória);
Qwen3.5-4B inteiro na RTX com contexto de **16K** (falta de memória; com 8K ocupa 3.51 GB). Não foram
medidos: Gemma 4 26B-A4B com 14–16 *threads* e na Arc, consumo em bateria, visão (*mmproj*),
contextos longos, Qwen3.6-35B-A3B e MiniCPM5.

#### O que as medições mudam

1. **Rápido = Qwen3.5-4B na RTX 500: mantém-se.** 39 tok/s com CUDA e 38 com Vulkan, no topo da
   estimativa (30–40). Carrega em 0.5 s (CUDA) ou 2.9 s (Vulkan) com o ficheiro em cache.
2. **A margem de memória do Rápido é menor do que se pensava.** Ocupa 3.51 GB com 8K de contexto
   (estimativa: 3.3 GB) e não carrega com 16K. Consequências: fixar o contexto do Rápido em 8K nesta
   GPU; o *mmproj* de visão (+0.67 GB) **não cabe ao lado dele** na RTX (conta: 3.5 + 0.67 > 3.8 GB
   utilizáveis; não testado) — a visão deve correr no CPU/Arc ou pelo Equilibrado.
3. **O CPU é mais lento do que o estimado.** 2B: 30 tok/s (estimativa 35–45); 4B: 14 (15–20); 9B: 8.1
   (8–10). A largura de banda efetiva é ~40–45 GB/s, não os 55–65 assumidos em 5.2. No modo voz, o
   Rápido no CPU dá 14 tok/s, não 15–20.
4. **Número de *threads*: 6 a 8, nunca todas.** Com 14 *threads* a geração cai para metade e com 16
   para um terço (4B: 14.0 → 6.8 → 4.4 tok/s): os dois núcleos LP-E atrasam todas as outras. 6 e 8
   *threads* dão o mesmo, dentro da margem, e fixar as *threads* nos núcleos P não muda nada. Regra
   para o Cortex: `-t` = número de núcleos P (6 neste PC), nunca o total de núcleos. O *prefill*
   ganha ~20% com 14 *threads*, o que não compensa.
5. **Arc 140T contra CPU:** a geração é igual ou ligeiramente melhor (2B: 30.7 contra 30.4; 4B: 15.2
   contra 14.0; 9B: 8.5 contra 8.1), como previsto, e o ***prefill* é 4.5–5× mais rápido** (4B: 322
   contra 71 tok/s). Vale a pena como recurso quando a RTX está ocupada (modo voz) e para *prompts*
   longos, e deixa o CPU livre. Não substitui a RTX: o 4B na RTX é 2.6× mais rápido.
6. **Equilibrado = Qwen3.5-9B: utilizável, mas só "mais lento".** 11.9 tok/s com CUDA e 18 camadas na
   GPU (estimativa 10–14); pela regra da secção 6.2 (5–15 tok/s) fica como "✓ (mais lento)". O ganho
   sobre o CPU sozinho é de 47% na geração e de 20× no *prefill*. Com 18 camadas sobram ~30 MiB de
   VRAM com 8K de contexto; **16 camadas (11.6 tok/s)** é a escolha segura.
7. **Com Vulkan, o *offload* parcial é pior do que o CPU sozinho.** 9B: 6.8 tok/s (CPU: 8.1); Gemma 4
   26B-A4B: 9.4 (CPU: 11.7). Com tudo na GPU, o Vulkan fica a 4–13% do CUDA. Consequência para a
   secção 6.1: o build Vulkan serve como omissão para modelos que cabem inteiros; **em NVIDIA, os
   perfis com divisão GPU + CPU devem usar o build CUDA**; sem CUDA, neste PC é melhor correr o 9B só
   no CPU ou inteiro na Arc (8.5 tok/s) do que dividi-lo com a RTX por Vulkan.
8. **Inteligente = Gemma 4 26B-A4B: mantém-se e é mais rápido do que o Equilibrado.** 16.0 tok/s com
   CUDA (estimativa 12–18), contra 11.9 do 9B; só no CPU dá 11.7. O ajuste automático do llama.cpp
   (`--fit-target`) chega ao mesmo valor que a configuração manual, por isso o Cortex pode usá-lo em
   vez de calcular camadas. Custa 17 GB de RAM e 5.7 s a carregar (em cache). Faz sentido testar o
   Gemma 4 26B-A4B também como Equilibrado em máquinas com 32 GB; o 9B continua a ser a escolha
   quando a memória é curta ou quando outras aplicações precisam dela.
9. **Conversa rápida do modo voz (Qwen3.5-2B na RTX):** 84 tok/s e 1.92 GB com 8K (estimativas:
   60–80 e ~1.6 GB). Com a fala para texto (~0.75 GB, estimado) o modo voz fica em ~2.7 GB, dentro
   da GPU.
10. **Fórmula do teste de arranque (6.2):** `tok/s(modelo) ≈ tok/s(sonda) × tamanho(sonda) ÷
    tamanho(modelo) × 0.8` é prudente de mais no CPU: a partir do 2B (30.4 tok/s) prevê 11.4 para o 4B
    e 5.5 para o 9B; o medido foi 14.0 e 8.1. Sem o fator 0.8 acerta no 4B (14.2) e ainda fica abaixo
    no 9B (6.9). Sugestão: retirar o 0.8 no CPU e mantê-lo para a GPU até haver mais medições.

**NPU (OpenVINO):** exige exportar o modelo a INT4 simétrico (canal ou grupo 128), contexto
estático (MAX_PROMPT_LEN 1 024 por omissão, alargável por *chunks*), compilação inicial lenta
(mitigada com `CACHE_DIR`) ([OpenVINO GenAI on NPU](https://docs.openvino.ai/nightly/openvino-workflow-generative/inference-with-genai/inference-with-genai-on-npu.html)).
O decode continua limitado pela mesma RAM, logo **não é mais rápido que o CPU**; a vantagem é
**consumo baixo** — bom para tarefas em segundo plano sempre ativas (embeddings, Decisor, ditado),
não para o chat principal. Medições públicas em NPUs da mesma geração: ~9 tok/s num 1.5B e 6–16
tok/s em 2B–8B — ver a secção 6.3.

---

## 6. Runtimes e dispositivos (GPU, CPU, NPU)

### 6.1 Runtimes

| Runtime | Neste PC | Mac | Prós | Contras | Papel no Cortex |
|---|---|---|---|---|---|
| **llama.cpp (`llama-server`)** | CUDA (RTX), **Vulkan** (RTX + Arc), SYCL (Arc), **OpenVINO (CPU/GPU/NPU)**, CPU ([build.md](https://raw.githubusercontent.com/ggml-org/llama.cpp/master/docs/build.md)) | Metal | Suporta tudo o que é novo no dia 1 (Qwen3.5/3.6/4, Gemma 4, MiniCPM5, Inkling), GGUF, visão (*mmproj*), *tool calling*, gramáticas GBNF, `/v1/systemone`, *embeddings*, *rerank*, MTP/especulativo. MIT. | Binários por backend. | **Embutir como *sidecar*** (substitui o motor candle de chat). |
| **Ollama** | CUDA, **Vulkan ativo por omissão** ([docs](https://docs.ollama.com/gpu)) | Metal | Gestão de modelos simples, biblioteca curada. | Instalação separada; atraso em arquiteturas novas. | Manter como provider externo (já existe). |
| **OpenVINO / OpenVINO GenAI** | CPU, Arc, **NPU** | — | Único caminho para a NPU; Qwen3.5/3.6, Gemma 4 e gpt-oss suportados ([supported models](https://openvinotoolkit.github.io/openvino.genai/docs/supported-models/)). | Exportação via optimum-cli; formas estáticas na NPU; Python/C++. | Fase posterior: tarefas de fundo de baixo consumo, idealmente através do backend OpenVINO do próprio llama.cpp. |
| **LM Studio** | llama.cpp (CUDA/Vulkan) | llama.cpp + **MLX** | UI excelente, servidor OpenAI-compatível. | App fechada. | Recomendar como alternativa (já suportado via "llama.cpp, LM Studio or vLLM"). |
| **vLLM / SGLang** | — | — | Débito alto em servidores. | Pensado para GPUs grandes; 4 GB de VRAM não chegam. | **Não adequado** para portáteis; só servidores. |
| **MLX (mlx-lm / mlx-vlm)** | — | **Sim** | Mais rápido em Apple Silicon; GGUF→MLX disponíveis (`qwen3.5:9b-mlx`, `gemma4:12b-mlx`). | Só Mac. | Em Mac: *sidecar* `mlx_lm.server` ou recomendar LM Studio. |
| **candle (atual)** | CPU | (Metal possível) | Rust puro, sem binários extra. | Arquiteturas atrasadas, sem GPU no código atual, sem ferramentas/visão. | Manter **só** para Whisper e, opcionalmente, *embeddings* BERT. |

**Recomendação:** distribuir o `llama-server` **Vulkan** (funciona com NVIDIA, Intel e AMD num só
binário; no Fedora Silverblue usa o Mesa/driver já presentes) e oferecer o build **CUDA** como
descarga opcional quando há NVIDIA. Neste PC: CUDA na RTX 500 para o modelo *Rápido* e para a
atenção/KV dos MoE (`--n-cpu-moe`), *experts* na RAM. A Arc não acrescenta largura de banda (partilha a
RAM); útil sobretudo para *prefill* se não houver dGPU.

### 6.2 Escolha do dispositivo: onde corre o modelo

Hoje o Cortex não deteta hardware: não há `sysinfo`, NVML nem Vulkan no código, e o runtime
integrado usa sempre `Device::Cpu`. A proposta abaixo é desenho, não código existente.

**Princípio:** **"Automático" por omissão.** Se houver uma GPU compatível, usa-se; se não houver,
corre no CPU, que funciona em qualquer computador. A escolha manual fica nas Definições →
Avançado. A NPU **nunca** é escolhida automaticamente para o chat (6.3).

#### Deteção por sistema operativo

| O que se deteta | Linux | Windows | macOS |
|---|---|---|---|
| Memória do sistema | `/proc/meminfo` (`MemAvailable`) | `GlobalMemoryStatusEx` | `sysctl hw.memsize` + pressão de memória |
| GPUs e memória livre (fonte principal) | `llama-server --list-devices` do build incluído: lista os dispositivos CUDA/Vulkan e a memória de cada um ([multi-gpu.md](https://raw.githubusercontent.com/ggml-org/llama.cpp/HEAD/docs/multi-gpu.md)) | o mesmo | o mesmo (Metal) |
| GPU dedicada vs integrada | Tipo do dispositivo Vulkan (`DISCRETE_GPU` / `INTEGRATED_GPU`); `/sys/class/drm/card*/device/vendor` | DXGI `EnumAdapters1`: `DedicatedVideoMemory` vs `SharedSystemMemory` | Apple Silicon = memória unificada; `recommendedMaxWorkingSetSize` do `MTLDevice` |
| NVIDIA (CUDA) | NVML (`libnvidia-ml.so`) ou `nvidia-smi`: nome, VRAM, versão do *driver* | NVML (`nvml.dll`) | — |
| Intel (SYCL / OpenVINO) | Dispositivos Level Zero / `ov::Core::get_available_devices()` (só se o OpenVINO estiver instalado) | idem; Windows ML lista os *execution providers* | — |
| NPU | `/dev/accel/accel*` + `/sys/class/accel/accel0/device/{vendor,device}`; utilizável só se o Level Zero e o driver NPU de espaço de utilizador existirem | DXCore (adaptadores de ML genéricos) ou OpenVINO/Windows ML | Neural Engine: não usado (6.3) |
| Contentores/Flatpak | Pedir acesso a `/dev/dri`, `/dev/nvidia*` e `/dev/accel` | — | — |

Para caber na memória, usar o próprio llama.cpp: `--fit` (ligado por omissão) ajusta os argumentos
não definidos à memória livre de cada dispositivo, com margem `--fit-target` (1 024 MiB por omissão),
e `-ngl auto` escolhe as camadas na GPU ([server README](https://raw.githubusercontent.com/ggml-org/llama.cpp/HEAD/tools/server/README.md)).

#### Cadeia de recurso (*fallback*)

1. **GPU NVIDIA** com *driver* compatível → `llama-server` CUDA (se descarregado), senão Vulkan.
2. **GPU AMD dedicada** → Vulkan.
3. **Apple Silicon** → Metal (ou MLX).
4. **GPU integrada** (Intel Arc, AMD Radeon 7xx/8xx) → Vulkan, **só se** o teste de arranque mostrar
   ganho sobre o CPU e houver memória partilhada suficiente.
5. **CPU** → sempre disponível (build AVX2 no x86, NEON no ARM).
6. **NPU** → nunca automática para o chat; opção "experimental" no modo avançado para tarefas em
   segundo plano (6.3).

Se um dispositivo falhar ao carregar (*driver*, falta de memória), o Cortex tenta o seguinte da
cadeia, mostra um aviso discreto e marca o dispositivo como "falhou" até mudar o *driver* ou o
hardware.

#### Teste de desempenho no primeiro arranque

- Corre depois de descarregar o primeiro modelo, em segundo plano, com barra de progresso; dura
  ~15–30 s (estimativa).
- Para cada dispositivo candidato: carregar uma **sonda** (Qwen3.5-0.8B, 0.53 GB — ou o próprio
  Rápido), *prefill* de 512 tokens, gerar 64 tokens. É o que o `llama-bench` mede (pp512/tg64).
- Extrapolar para os outros modelos pelo tamanho:
  `tok/s(modelo) ≈ tok/s(sonda) × tamanho(sonda) ÷ tamanho(modelo) × 0.8`. Para MoE, usar o tamanho
  dos parâmetros ativos.
- Classificar cada perfil: **✓** se ≥ 15 tok/s; **✓ (mais lento)** entre 5 e 15; **✗** abaixo de 5 ou
  se não couber na memória.
- Guardar o resultado com o nome do dispositivo e a versão do *driver*; repetir quando estes mudarem
  ou quando a pessoa carregar em "Repetir teste".

#### Modo simples (Definições → Modelo)

```text
Este computador consegue correr:
  Rápido        ✓
  Equilibrado   ✓ (mais lento)
  Inteligente   ✗  precisa de 16 GB de memória; com "Privado" desligado usa a cloud
Onde corre: Placa gráfica NVIDIA (automático)
```

Sem números nem jargão. Uma ligação "Porquê?" abre o modo avançado.

#### Modo avançado (Definições → Avançado → Modelos locais)

| Definição | Valores | Flag do `llama-server` |
|---|---|---|
| Dispositivo, por perfil | Automático · GPU dedicada (nome) · GPU integrada (nome) · CPU · NPU (experimental) | `-dev` |
| Camadas na GPU | Automático · 0…N · todas | `-ngl` |
| *Experts* MoE no CPU | Automático · N camadas | `--n-cpu-moe` |
| *Threads* | Automático (núcleos de desempenho) · 1…N | `-t` |
| Tamanho do contexto | 4K…256K, com a memória estimada ao lado | `-c` |
| Cache KV quantizada | f16 · q8_0 | `--cache-type-k/-v` |
| Margem de memória | 512–2048 MiB | `--fit-target` |
| Resultados do teste | Tabela por dispositivo + "Repetir teste" | — |

#### Lógica

```mermaid
flowchart TD
    A["Arranque ou mudança de hardware"] --> B["Detetar RAM, GPUs e NPU"]
    B --> C{"Escolha manual no modo avançado?"}
    C -- "sim" --> M["Usar o dispositivo escolhido"]
    C -- "não" --> D{"GPU dedicada compatível?"}
    D -- "NVIDIA" --> E["CUDA, ou Vulkan se não houver o build CUDA"]
    D -- "AMD" --> F["Vulkan"]
    D -- "não" --> G{"Apple Silicon?"}
    G -- "sim" --> H["Metal"]
    G -- "não" --> I{"GPU integrada e o teste mostra ganho?"}
    I -- "sim" --> J["Vulkan na GPU integrada"]
    I -- "não" --> K["CPU"]
    E --> T["Teste de arranque: sonda, pp512 e tg64"]
    F --> T
    H --> T
    J --> T
    K --> T
    M --> T
    T --> U{"Carregou sem erro?"}
    U -- "não" --> V["Passar ao dispositivo seguinte da cadeia"]
    V --> T
    U -- "sim" --> W["Classificar Rápido, Equilibrado e Inteligente"]
    W --> X["Mostrar: consegue correr, mais lento, ou não disponível"]
    B --> N{"NPU presente e ativada como experimental?"}
    N -- "sim" --> O["Só tarefas de fundo: fala para texto e embeddings"]
    N -- "não" --> P["NPU ignorada"]
```

### 6.3 NPU: o que vale a pena correr nela

#### A NPU deste PC

| Facto | Evidência |
|---|---|
| Geração **37xx** (a NPU do Meteor Lake, também chamada "NPU 3") | O anfitrião mostra `8086:7d1d` (verificado pelo dono, só leitura). No driver do kernel, `0x7d1d` é `PCI_DEVICE_ID_MTL`; o kernel tem um ID próprio `0xad1d` para outras peças Arrow Lake, e o Lunar Lake é `0x643e` ([ivpu_drv.h](https://raw.githubusercontent.com/torvalds/linux/master/drivers/accel/ivpu/ivpu_drv.h)). O firmware usado é o `vpu_37xx`. |
| **13 TOPS INT8** (GPU 75, total 97) | [Ficha da Intel do 265H](https://www.intel.com/content/www/us/en/products/sku/241750/intel-core-ultra-7-processor-265h-24m-cache-up-to-5-30-ghz/specifications.html); Arrow Lake usa a NPU 3 do Meteor Lake ([Tom's Hardware](https://www.tomshardware.com/pc-components/cpus/intels-arrow-lake-s-wont-be-an-ai-powerhouse-13-tops-npu-is-only-slightly-better-than-meteor-lake-much-less-than-lunar-lake)). O Lunar Lake tem 45–48 TOPS. |
| **Não é um Copilot+ PC** | Os Copilot+ PCs exigem uma NPU de 40+ TOPS ([Microsoft](https://support.microsoft.com/help/5039678)). |
| Kernel e firmware prontos | `intel_vpu` carregado, `/dev/accel/accel0` com leitura e escrita para todos, `intel-npu-firmware-20261124` (verificado pelo dono). |
| **Falta o espaço de utilizador** | Não há Level Zero, driver NPU de espaço de utilizador nem OpenVINO instalados. |

#### O que faltaria instalar e como se distribuiria

- **Componentes:** carregador Level Zero (`libze_loader`) + driver NPU de espaço de utilizador
  (`libze_intel_npu.so`, com o compilador NPU) + OpenVINO Runtime com o *plugin* NPU.
- **Upstream:** [intel/linux-npu-driver](https://github.com/intel/linux-npu-driver/releases) v1.39.1
  (19 nov. 2026) valida Meteor Lake, Arrow Lake, Lunar Lake, Panther Lake e Nova Lake, mas só em
  Ubuntu (.deb), com OpenVINO 2026.4.1. Desde a v1.32 descarrega o Level Zero se não o encontrar
  ([Phoronix](https://www.phoronix.com/news/Intel-NPU-Linux-Driver-1.32)).
- **Fedora 45:** existe `intel-npu-driver` 1.32.0-2.fc45 (dá `libze_intel_npu.so.1` e o compilador,
  depende de `oneapi-level-zero`) e o OpenVINO 2026.4.1 com o subpacote
  `libopenvino-intel-npu-plugin` ([pacote do driver](https://packages.fedoraproject.org/pkgs/intel-npu-driver/intel-npu-driver/fedora-45.html),
  [plugin](https://packages.fedoraproject.org/pkgs/openvino/libopenvino-intel-npu-plugin)). Há uma
  versão 1.35 em *updates-testing* (não verificado se já está estável).
- **Três formas de chegar a um utilizador do Cortex:**
  1. **Contentor Podman** (a mesma tecnologia que a visão canónica usa para Código e Agentes), com
     `--device /dev/accel/accel0` e as bibliotecas dentro da imagem. Não mexe no sistema (bom para o
     Silverblue). **Recomendado para a experiência.**
  2. **Incluir as bibliotecas na app** (são de espaço de utilizador; o kernel e o firmware já vêm com
     a distribuição). Mais simples para o utilizador, mas acrescenta centenas de MB e obriga a seguir
     as versões da Intel (estimativa; não medido).
  3. **Pacotes da distribuição** (`rpm-ostree install` no Silverblue). É uma alteração ao sistema:
     só se a pessoa a pedir.

#### Suporte de software para LLM na NPU

| Caminho | Estado (dez. 2026) | Neste PC |
|---|---|---|
| **OpenVINO GenAI** (`LLMPipeline`, `VLMPipeline`, `WhisperPipeline`) | Na NPU exige INT4 simétrico (canal, ou grupo 128 até ~4–5B), formas estáticas, `MAX_PROMPT_LEN` 1 024 por omissão (alargável por *chunks* desde 2025.3), `MIN_RESPONSE_LEN` 128, compilação lenta (usar `CACHE_DIR`). Acima de 7B com *prompts* > 1 024 tokens precisa de mais de 16 GB ([guia NPU](https://docs.openvino.ai/nightly/openvino-workflow-generative/inference-with-genai/inference-with-genai-on-npu.html)). NF4 só nas NPUs da série 2 em diante. | Funciona em teoria; os *builds* "otimizados para NPU" do HF visam 200V e Series 3, não a 37xx. |
| **llama.cpp, *backend* OpenVINO** | Upstream; `GGML_OPENVINO_DEVICE=NPU`. Lê os mesmos GGUF (requantiza Q4 para 4 bits por canal). Validado em Lunar Lake e Panther Lake com OpenVINO 2026.5.1. Na NPU: imagens falham (formas dinâmicas), sem *fallback* para CPU, contexto tem de ser pequeno (`-c 512`), descodificação degrada com contexto grande, compilação de minutos, embeddings BERT recompilam por cada comprimento de entrada ([OPENVINO.md](https://raw.githubusercontent.com/ggml-org/llama.cpp/HEAD/docs/backend/OPENVINO.md)). Modelos validados: Qwen3/Qwen3.5, Gemma 4 E2B/E4B/12B, Llama 3.x, Phi-4-mini, Granite, SmolLM2, Qwen3-Embedding, bge-m3. | Mesma API e mesmos ficheiros que o `llama-server` principal — o caminho mais barato. Não validado na 37xx. |
| **ONNX Runtime + OpenVINO EP** | O EP acelera modelos ONNX em CPU, GPU e NPU Intel; no Windows vem com o Windows ML ([Microsoft](https://learn.microsoft.com/en-in/windows/ai/new-windows-ml/supported-execution-providers)). | Interessante porque o relatório 06 já usa o `ort` para fala para texto, VAD e texto para fala. Não verificado na 37xx. |

#### Desempenho medido por terceiros (NPUs da mesma geração)

| Máquina | Modelo | NPU | CPU | Fonte |
|---|---|---|---|---|
| Core Ultra 7 155U (NPU 3720), Windows, OpenVINO 2025.3 | Qwen2.5-1.5B INT4 | **~9 tok/s**, carregamento **96 s** | OpenVINO ~10 tok/s; **llama.cpp ~22 tok/s**, carregamento 2 s | [DEV, 2026-04-10](https://dev.to/mr1azl/i-tried-running-llms-on-intels-npu-heres-what-actually-happened-5h17) |
| Core Ultra 5 225U (NPU 3720), OVMS 2026.4.1 | Qwen3-VL-2B INT8 | 8.6 tok/s; compilação 46 s (4.3 s com cache) | — | [card no HF](https://huggingface.co/Castellan-AI/Qwen3-VL-2B-Instruct-int8-sym-ov) |
| "NPU de 13 TOPS" (cards da comunidade) | Qwen3-0.6B / Qwen3-4B INT4 | 26–31 / 8–16 tok/s (autodeclarado) | — | [anubhav200](https://huggingface.co/anubhav200/Qwen3-4B-Instruct-2507-openvino-int4) |

Conclusão de velocidade: **nesta geração, a NPU descodifica 2–3× mais devagar do que o CPU com
llama.cpp** e o primeiro carregamento custa dezenas de segundos. Bateria: **não encontrei medições**
de consumo; a vantagem esperada é a NPU gastar poucos watts e libertar o CPU e a GPU, mas é preciso
medir (RAPL/`powertop`) antes de a prometer.

#### Modelos prontos no Hugging Face (organização [OpenVINO](https://huggingface.co/OpenVINO))

- **LLM/VLM pequenos:** `Qwen3.5-4B-int4-ov`, `Qwen3.5-9B-int4-ov`, `gemma-4-E2B-it-int4-cw-ov`
  ("otimizado para NPU", visa Core Ultra 200V/Series 3), `gemma-4-E4B-it-int4/int8-ov`,
  `LFM3-1.7B-int4-ov`, `LFM3-VL-2B-int4-ov`, `MiniCPM5-2B-int4-ov`, `MiniCPM-V-4.7-1B-int4-ov`,
  `Phi-4-mini-instruct-int4-ov`, `Qwen3-0.6B-int4-ov`.
- **Fala:** `whisper-large-v3-turbo-int8-ov`, `whisper-small/base/tiny-int8-ov`,
  `distil-whisper-large-v3-int8-ov` (os cards só mostram CPU); Nemotron 3.5 ASR em ONNX INT4
  ([onnx-community](https://huggingface.co/onnx-community/nemotron-3.5-asr-streaming-0.6b-onnx-int4)).
- **Texto para fala:** `Kokoro-82M-int8-ov` (o card não indica dispositivos nem português).
- **Embeddings/reranker:** `Qwen3-Embedding-0.6B-int4-cw-ov` ("otimizado para NPU"),
  `Qwen3-Embedding-0.6B-int8-ov`, `bge-reranker-v2-m3-int8-ov`.

#### Outros sistemas (breve)

- **Windows:** o Windows ML distribui o ONNX Runtime com *execution providers* da Intel (OpenVINO),
  Qualcomm (QNN), AMD (VitisAI) e NVIDIA. Funções Copilot+ (Phi Silica) exigem NPU de 40+ TOPS. O
  [Aion 1.0](https://huggingface.co/microsoft/Aion-1.0-Instruct-2.3B) será o SLM do Windows a partir
  do fim de janeiro de 2027. Para o Cortex: eventual *provider* opcional, não prioritário.
- **AMD XDNA2 (Ryzen AI):** o [FastFlowLM](https://github.com/FastFlowLM/FastFlowLM) (orquestração MIT;
  *kernels* NPU com licença gratuita, incluindo uso comercial) vem no servidor Lemonade, com Linux desde
  março de 2026. Num Ryzen AI 9 HX 470, Qwen3-4B fez ~21.8 tok/s na NPU contra ~31–32 no CPU e na iGPU
  ([LinuxLinks](https://www.linuxlinks.com/lemonade-server-local-ai-server-bosgame-vta-439/)). O
  Lemonade expõe uma API compatível com OpenAI: o Cortex pode tratá-lo como fornecedor externo, sem
  código novo.
- **Qualcomm (Snapdragon X):** o llama.cpp tem *backend* Hexagon ([build.md](https://raw.githubusercontent.com/ggml-org/llama.cpp/master/docs/build.md));
  no Windows, o QNN EP.
- **Apple Neural Engine:** os motores de inferência usam a GPU (Metal) ou o CPU; o ANE só é
  programável via Core ML ou APIs privadas ([Orion, arXiv 2603.06728](https://arxiv.org/abs/2603.06728)).
  No Mac: MLX/Metal e ignorar o ANE.

#### Veredicto para o Cortex

| Carga | Na NPU? | Porquê |
|---|---|---|
| **Chat principal** (Rápido/Equilibrado/Inteligente) | **Não** | 2–3× mais lento que o CPU, contexto curto, compilação lenta, sem visão. |
| **Fala para texto** (Whisper/Nemotron) | **Sim, experimental — o melhor candidato** | Corre continuamente no modo voz; tirá-la da GPU resolve o conflito de memória da secção 6.4. Via `ort` + OpenVINO EP ou WhisperPipeline. |
| **Embeddings** (indexação em segundo plano) | **Sim, experimental** | Trabalho em lote, sem pressa, formas fixas com *padding*; existe `Qwen3-Embedding-0.6B-int4-cw-ov`. Usar Q8 (o Q4 perde exatidão na NPU). |
| **Modelo pequeno sempre ligado** (títulos, resumos de fundo) | Talvez | Qwen3.5-0.8B a ~10–25 tok/s chega para trabalho de fundo; o ganho é só energético. |
| **Decisor** (Laya, BERT) | Não por agora | Modelos BERT recompilam por cada comprimento de entrada; no CPU já demora milissegundos. |
| **VAD / palavra de ativação** | Não | Modelos minúsculos; no CPU o custo é desprezável. |
| **Visão pequena / OCR** | Não | Entrada de imagem falha na NPU (formas dinâmicas); o codificador de visão iria para outro dispositivo. |

**Custo de engenharia de um segundo runtime:** (a) *build* do `llama-server` com o *backend*
OpenVINO — mesma API, mesmos GGUF, mas mais um binário, bibliotecas OpenVINO e NPU, cache de
compilação e testes de *driver*: **~1–2 semanas** (estimativa); (b) OpenVINO GenAI com modelos IR
próprios (descargas separadas, FFI ou processo auxiliar): **~3–4 semanas** (estimativa); (c) só o
`ort` com o OpenVINO EP para a fala para texto: **~1 semana** (estimativa), reaproveitando o relatório
06.

**Recomendação:** prioridade **baixa**, depois de R7 (fora das nove fases, como já está no plano).
Primeiro uma **experiência de 1–2 dias num contentor Podman** (sem alterar o anfitrião): medir na NPU
37xx deste PC o Whisper ou Nemotron (via `ort` + OpenVINO EP) e o harrier/Qwen3-Embedding em Q8 (via
llama.cpp OpenVINO), medindo tok/s, latência e watts. Só se a fala para texto aguentar tempo real com
poupança clara de energia, acrescentar "NPU (experimental)" no modo avançado, só para tarefas de fundo.

### 6.4 Orçamento da GPU neste PC

A RTX 500 tem 4 094 MiB, dos quais o CUDA vê **3 789 MiB utilizáveis (medido)**. O Rápido
(Qwen3.5-4B Q4_K_M 2.74 GB + KV de 8K + *buffers*) ocupa **3.51 GB (medido;** a estimativa era ~3.3
GB**)** e não carrega com contexto de 16K; a voz local do relatório 06 (fala para texto ~0.75 GB,
estimado + conversa rápida Qwen3.5-2B **1.92 GB medidos**, estimativa ~1.6 GB) ocupa **~2.7 GB**.
**Não cabem juntos.** Medições na secção 5.4.

**Regra: um só "dono" da GPU de cada vez**, gerido por um pequeno gestor de memória no Cortex que
soma o que cada componente pediu e descarrega antes de carregar.

| Carga | Modelo | Memória (est.) | Modo chat | Modo voz | Alternativa / NPU |
|---|---|---|---|---|---|
| **Chat — Rápido** | Qwen3.5-4B Q4_K_M | **3.5 GB (medido, 8K)**; o *mmproj* (+0.67 GB) já não cabe na RTX ao mesmo tempo | **RTX 500** (39 tok/s medido) | CPU (**14 tok/s medido**; estimativa 15–20), Arc 140T (15 tok/s medido) ou descarregado | — |
| **Chat — Equilibrado / Inteligente** | Qwen3.5-9B / Gemma 4 26B-A4B | 6.6 / 18 GB | RTX (camadas parciais ou atenção/KV) + CPU; enquanto estão ativos, o Rápido sai da GPU | CPU | — |
| **Decisor** | Laya Q8 (+ Kev-4B para dúvidas) | 0.45 GB (+3.0 GB) | **CPU** (Kev-4B: CPU ou Arc) | **CPU** | NPU: não por agora |
| **Embeddings** | harrier-oss-v1-0.6b Q8 (+ Qwen3-Reranker-0.6B) | ~0.65 GB (+0.65) | **CPU** nas consultas; **Arc 140T** (Vulkan) na indexação em massa | CPU | NPU (experiência) |
| **Fala para texto** | Nemotron 3.5 ASR Streaming 0.6B INT8 | ~0.75 GB | CPU (ditado ocasional) | **RTX 500** | **NPU (experiência)** — libertaria ~0.75 GB da GPU |
| **Texto para fala** | kokoro_tts_eu_pt | ~0.3 GB | CPU | **CPU** | — |
| **Conversa rápida (voz)** | Qwen3.5-2B Q4_K_M | **1.9 GB (medido, 8K)**; estimativa ~1.6 GB | — | **RTX 500** (84 tok/s medido) | CPU (**30 tok/s medido**; estimativa 35–45) |

Totais na RTX 500: **modo chat ≈ 3.5 GB (medido)**; **modo voz ≈ 2.7 GB** (1.9 medidos + 0.75
estimados). Ao entrar no modo voz, o Rápido é descarregado da GPU (volta a carregar em **0.5 s com
CUDA ou 2.9 s com Vulkan**, medido a partir da cache de páginas) e as respostas de texto que surgirem
nesse período correm no CPU.

**Alternativa mais simples (a medir):** usar o próprio Qwen3.5-4B como conversa rápida no modo voz e
pôr a fala para texto no CPU (ou na NPU). A GPU fica com um só LLM e evita-se carregar dois modelos de
conversa; o custo é mais latência na fala para texto se o CPU não aguentar tempo real — **não
verificado**.

**Papel da Arc 140T:** segundo dispositivo Vulkan para trabalho em lote (indexar embeddings,
*reranker*, decisões do Kev-4B), para o CPU ficar livre para a interface. Como partilha a RAM, não
acelera a descodificação do chat — **confirmado pela medição** (5.4): gera ao ritmo do CPU (4B: 15.2
contra 14.0 tok/s), mas lê o *prompt* 4.5–5× mais depressa (322 contra 71 tok/s).

---

## 7. Catálogo simplificado proposto

### 7.1 O que o utilizador normal vê

| Perfil (rótulo na UI) | Para quê | Escolhido por |
|---|---|---|
| **Rápido** | Respostas curtas, reescrever, resumir, títulos; sempre carregado. | Hardware |
| **Equilibrado** | Conversa do dia a dia, documentos, imagens. | Hardware |
| **Inteligente** | Raciocínio, código, tarefas de agente (com *thinking*). | Hardware |
| **Visão** *(automático)* | Imagens/PDF — usa o *mmproj* do Equilibrado, sem descarga separada. | Automático |
| **Embeddings** *(automático)* | Pesquisa semântica da biblioteca. | Automático |
| *Decisor* *(invisível)* | Roteamento/aprovações (secção 4). | Automático |

"**Ver todos**" mostra o catálogo completo (tabela 3.1), Ollama/LM Studio e GGUFs arbitrários do HF.
Fica no modo avançado.

Os três perfis são os mesmos da cloud. Na interface, o interruptor **"Privado (no computador)"**
troca Rápido, Equilibrado e Inteligente para os modelos locais desta secção; desligado, os mesmos
três perfis usam os modelos do gateway (8.2). "Privado" não é um quarto perfil.

### 7.2 Tabela hardware → modelos

| Nível (deteção) | Rápido | Equilibrado (+Visão) | Inteligente | Embeddings | Decisor |
|---|---|---|---|---|---|
| **4 GB RAM** | Qwen3.5-0.8B (0.5 GB) | Qwen3.5-2B (1.3 GB), se couber | cloud ou "Não disponível neste computador" | harrier-270m | Laya |
| **8 GB RAM, sem GPU** | **Qwen3.5-2B** (1.3 GB) | **Qwen3.5-4B** (2.7 GB) | cloud ou "Não disponível neste computador" | harrier-270m | Laya |
| **16 GB RAM** | Qwen3.5-2B (1.3 GB) ou LFM3-1.7B | **Qwen3.5-9B** (5.7 GB) | MiniCPM5-15B-A2.5B (9.8 GB) ou Gemma 4 12B | harrier-0.6b | Laya |
| **32 GB RAM** | Qwen3.5-4B | Qwen3.5-9B | **Gemma 4 26B-A4B** (17 GB) / Qwen3.6-35B-A3B (22 GB) | harrier-0.6b | Laya + Kev-4B |
| **GPU ≥ 8 GB VRAM** | Qwen3.5-4B (GPU) | Qwen3.5-9B (GPU, ~40–60 tok/s) | Gemma 4 12B (GPU) ou Qwen3.6-35B-A3B (MoE c/ *offload*) | harrier-0.6b (GPU) | Laya + Kev-4B (GPU) |
| **GPU ≥ 16–24 GB** | Qwen3.5-4B | Gemma 4 12B | Gemma 4 26B-A4B / Qwen3.6-27B / Devstral Small 2 | Qwen3-Embedding-4B | Kev-4B / elephant-1 |
| **Apple Silicon 16 GB** | Qwen3.5-2B (MLX) | Qwen3.5-9B (MLX) | MiniCPM5-15B-A2.5B | harrier-0.6b | Laya |
| **Apple Silicon 32–48 GB** | Qwen3.5-4B | Gemma 4 12B | Gemma 4 26B-A4B / Qwen3.6-35B-A3B (MLX) | harrier-0.6b | Laya + Kev-4B |
| **Apple Silicon ≥ 64 GB** | Qwen3.5-9B | Gemma 4 26B-A4B | **Qwen4-35B-A3B** (37 GB) | Qwen3-Embedding-4B | Kev-4B |

Regras de deteção: usar a **memória disponível**, não a total (reservar ~6 GB para o SO e a app);
somar VRAM dedicada + RAM para MoE com *offload*; nunca escolher um modelo cujo GGUF + KV (8K) exceda
70% da memória disponível; perguntar antes de descarregar mais de 5 GB.

### 7.3 Recomendação para ESTE PC

| Perfil | Modelo | Descarga | Onde corre | tok/s (medido a 16/12/2026 ou estimado) |
|---|---|---|---|---|
| **Rápido** | Qwen3.5-4B Q4_K_M (*thinking* desligado) | 2.74 GB | RTX 500 (100% das camadas, contexto 8K); no modo voz passa para o CPU (6.4) | **39 medido** (Vulkan 38; CPU 14; Arc 15). Estimativa: 30–40 (CPU 15–20) |
| **Equilibrado + Visão** | Qwen3.5-9B Q4_K_M + mmproj | 6.6 GB | RTX parcial (16 de 32 camadas, **build CUDA**) + CPU | **12 medido** (só CPU 8.1; Vulkan parcial 6.8). Estimativa: 10–14 |
| **Inteligente** | Gemma 4 26B-A4B UD-Q4_K_M (*thinking* ligado) | 18.1 GB | CPU (*experts*) + RTX (atenção/KV), **build CUDA** | **16 medido** (só CPU 11.7; Vulkan 9.4). Estimativa: 12–18 |
| *Código (Ver todos)* | Qwen3.6-35B-A3B UD-Q4_K_M ou MiniCPM5-15B-A2.5B | 22.1 / 9.8 GB | CPU + RTX | 13–20 / 18–25 (estimado) |
| *PT-PT (Ver todos)* | AMALIA-9B | ~5.5 GB | RTX parcial + CPU | 10–14 (estimado; o Qwen3.5-9B, do mesmo tamanho, mediu 12) |
| **Embeddings** | harrier-oss-v1-0.6b (+ Qwen3-Reranker-0.6B) | ~1.2 GB | CPU/GPU | — |
| **Decisor** | Laya-multilingual (+ Kev-4B opcional) | 0.45 (+3.0) GB | CPU (+GPU) | ms (estimado) |
| **Voz** | Whisper large-v3-turbo (já existe) | 1.6 GB | CPU | — |

Em todos os perfis, o motor deve usar **6 *threads*** neste PC (o número de núcleos P); com 16 a
geração no CPU cai para um terço (5.4).

Total ~30 GB de disco (de 570 GB livres). Não se carregam todos ao mesmo tempo: o *Rápido* e o
Decisor ficam residentes; *Equilibrado*/*Inteligente* carregam a pedido.

```mermaid
flowchart TD
    A[Arranque / Definições] --> B{Detetar hardware}
    B --> C[RAM disponível]
    B --> D[GPU: tipo + VRAM<br/>NVIDIA / Intel / AMD / Apple]
    B --> E[NPU presente?]
    C & D --> F{Nível}
    F -->|4–8 GB| T1[Rápido 0.8B–2B · Equil. 2B–4B · Intel. cloud]
    F -->|16 GB| T2[Rápido 2B · Equil. 9B · Intel. MiniCPM5/Gemma4-12B]
    F -->|32 GB| T3[Rápido 4B · Equil. 9B · Intel. Gemma4-26B-A4B]
    F -->|GPU ≥8 GB| T4[Tudo na GPU · Intel. Gemma4-12B/Qwen3.6-A3B]
    F -->|Apple| T5[Builds MLX equivalentes]
    D --> G{Backend}
    G -->|NVIDIA| G1[llama-server CUDA<br/>ou Vulkan]
    G -->|Intel/AMD| G2[llama-server Vulkan]
    G -->|Apple| G3[Metal / MLX]
    E -->|sim, fase 2| G4[OpenVINO NPU:<br/>embeddings + Decisor em fundo]
    T1 & T2 & T3 & T4 & T5 --> H[Mostrar 3 perfis + Ver todos<br/>Visão e Embeddings automáticos]
```

---

## 8. Roteamento híbrido local/cloud

### 8.1 Lógica

```mermaid
flowchart TD
    M[Mensagem + anexos + ferramentas ativas] --> P{Heurísticas router.rs<br/>código / imagem / tamanho}
    P --> PR{Decisor: dados sensíveis?<br/>noul}
    PR -->|sim p≥0.3 ou chat privado| LOC[Só local]
    PR -->|não| MODE{Decisor: modo?<br/>chat · código · agente · pesquisa · visão}
    MODE --> CONF{Decisor: o modelo local<br/>responde bem? noul}
    CONF -->|p≥0.75| L1[Local: Rápido ou Equilibrado]
    CONF -->|0.4–0.75| L2[Local Inteligente<br/>com thinking]
    CONF -->|abaixo de 0.4 ou modo agente/código longo| CL{Gateway cloud}
    LOC --> L2
    CL -->|simples, alto volume| H[Rápido: Claude Haiku 5.5]
    CL -->|uso geral| S[Equilibrado: Claude Sonnet 5.5]
    CL -->|código, raciocínio longo, agentes difíceis| O[Inteligente: Claude Opus 5.5]
    L1 & L2 & H & S & O --> T{Ação de ferramenta?}
    T -->|sim| R{Decisor: risco 0–3<br/>+ allowlist}
    R -->|P0≥0.9 e allowlist| AUTO[Executar]
    R -->|caso contrário / destrutiva| ASK[Pedir aprovação]
    L1 -.->|resposta fraca / utilizador pede 'melhor'| CL
```

Regras: o Decisor local corre sempre (barato); a escalada respeita `privacy.rs` e o modo privado;
quando a cloud está desligada ou sem rede, o *Inteligente* local é o teto; mostrar no rodapé da
resposta "Respondido localmente (Qwen3.5-4B) · motivo: pergunta curta" e um botão "Tentar com modelo
melhor". O Claude Fable 5.2 não entra neste encaminhamento automático: só é usado quando o
utilizador o escolhe em "Ver todos".

### 8.2 Modelos cloud para o gateway (2026-12-15)

Da [documentação oficial da Anthropic](https://platform.claude.com/docs/en/models/overview) — todos
com 1M de contexto, visão e ferramentas:

| Papel | Modelo | Preço (entrada / saída por MTok) | Notas |
|---|---|---|---|
| Perfil **Rápido** e Decisor na cloud (classificação, alto volume) | **Claude Haiku 5.5** (`claude-haiku-5-5`) | desde US$ 0.10 / 0.50 | "classification, extraction, and routing"; 77 no AA Decision Index v2 (modo Max). |
| Perfil **Equilibrado** (uso geral) | **Claude Sonnet 5.5** (`claude-sonnet-5-5`) | US$ 2 / 10 | "best combination of speed and intelligence". |
| Perfil **Inteligente** (código, agentes longos) | **Claude Opus 5.5** (`claude-opus-5-5`) | US$ 4 / 20 | Recomendado pela Anthropic para a maioria das cargas. |
| Só em "Ver todos" (raciocínio exigente, agentes de longo horizonte) | **Claude Fable 5.2** (`claude-fable-5-2`) | US$ 8 / 40 | Fora dos três perfis; para quem o escolher à mão. |

Alternativas citadas nas fontes deste relatório (não avaliadas aqui): GPT-6 Luna (OpenAI), DeepSeek
V4.1 Flash (pesos MIT, muito barato via API), Qwen4-Max (só alojado), GLM-5.x (Z.ai) e Kimi (Moonshot)
— os dois últimos já são providers no Cortex.

---

## 9. Plano de implementação

**Correspondência com o roteiro único**

| Fase deste relatório | Fase do roteiro único |
|---|---|
| Fase 1 — Runtime (`llama-server`) | R5 |
| Fase 2 — Catálogo por perfis | R5 (a interface dos perfis entra em R2) |
| Fase 2b — Escolha do dispositivo e teste de arranque (6.2) | R5 |
| Gestor de memória da GPU (6.4) | R5 (necessário antes de R7, Voz) |
| Fase 3 — RAG (harrier, reranker) | R5 |
| Fase 4 — Decisor | R5 (o R7, Voz, depende dele) |
| Fase 5 — NPU (experiência de 1–2 dias, depois integração) | Depois de R7; fora das nove fases |
| Ponto 6 — medições e teste de PT-PT | Início de R5 |

1. **Fase 1 — Runtime:** *sidecar* `llama-server` (Vulkan; CUDA opcional) gerido pelo Cortex,
   reaproveitando `local_models/server.rs` e `downloads.rs`; ativar `tools: true` e visão quando o
   modelo o suporta; contexto configurável (≥ 32K).
2. **Fase 2 — Catálogo:** substituir `CATALOG` por perfis (*Rápido/Equilibrado/Inteligente*) +
   "Ver todos"; deteção de RAM/VRAM/GPU; descarga do *mmproj* com o *Equilibrado*; nível de 4–8 GB
   com a família Qwen3.5 pequena (3.7).
   - **2b — Dispositivo:** deteção por sistema operativo, cadeia de recurso, teste de arranque,
     ecrã "Este computador consegue correr" e opções avançadas (6.2); gestor de memória da GPU com
     a regra de um só dono (6.4).
3. **Fase 3 — RAG:** trocar MiniLM por harrier-0.6b (exige re-indexar; guardar a dimensão no índice) e
   adicionar Qwen3-Reranker-0.6B.
4. **Fase 4 — Decisor:** `/v1/systemone` com Laya; ligar ao `router.rs` (modo, escalar, privacidade);
   depois risco de aprovação e extração; registo de decisões para calibrar limiares.
5. **Fase 5 — NPU:** experiência num contentor Podman (fala para texto via `ort` + OpenVINO EP;
   embeddings Q8 via llama.cpp OpenVINO) com medição de tok/s, latência e watts; integrar como
   "NPU (experimental)" só se compensar (6.3).
6. **Antes de fixar *defaults*:** medir com `llama-bench` neste PC e num portátil de 16 GB, e um teste
   cego de PT-PT (Qwen3.5-9B vs Gemma 4 12B vs AMALIA-9B; e, para máquinas fracas, Qwen3.5-2B vs
   LFM3-1.7B vs Granite 4.2 3B).

---

## 10. Fontes

Consultadas a 2026-12-15 salvo indicação.

**Código do Cortex:** `src-tauri/src/chat/models/local_models.rs`, `local_models/generation.rs`,
`local_models/embedding.rs`, `router.rs`, `providers.rs`; `webview/pages/app/settings/models.ts`.

**Modelos (cards no Hugging Face; datas e licenças pela API `huggingface.co/api/models`):**
- Qwen3.5: https://huggingface.co/Qwen/Qwen3.5-9B , https://huggingface.co/Qwen/Qwen3.5-4B ; AA: https://artificialanalysis.ai/pt/articles/qwen3-5-small-models
- Qwen3.6-35B-A3B: https://huggingface.co/Qwen/Qwen3.6-35B-A3B ; Qwen4-35B-A3B: https://huggingface.co/Qwen/Qwen4-35B-A3B
- Gemma 4: https://huggingface.co/google/gemma-4-12B-it ; anúncio: https://blog.google/innovation-and-ai/technology/developers-tools/gemma-4/
- MiniCPM5: https://huggingface.co/openbmb/MiniCPM5-15B-A2.5B
- Inkling 2 Mini: https://huggingface.co/unsloth/Inkling-2-Mini-GGUF
- LFM3: https://huggingface.co/LiquidAI/LFM3-1.7B
- Nemotron 3.5 Lightning / Bolt / Decision: https://huggingface.co/nvidia/NVIDIA-Nemotron-3.5-Lightning-30B-A3B-BF16 , https://huggingface.co/nvidia/NVIDIA-Nemotron-3.5-Bolt-E2B-BF16 , https://huggingface.co/nvidia/NVIDIA-Nemotron-3.5-Decision-8B-BF16
- AMALIA: https://huggingface.co/amalia-llm/AMALIA-9B-0626-DPO
- Embeddings: https://huggingface.co/microsoft/harrier-oss-v1-0.6b , https://huggingface.co/google/embeddinggemma-2 , https://isitsota.com/benchmarks/mteb-multilingual
- Rerankers: https://arxiv.org/pdf/2606.19037 , https://huggingface.co/jinaai/jina-reranker-v3
- OCR: https://huggingface.co/ibm-granite/granite-docling-v2-2b , https://huggingface.co/deepseek-ai/DeepSeek-OCR-2
- Tamanhos GGUF: repositórios `unsloth/*-GGUF`, `ggml-org/*-GGUF`, `google/gemma-4-12B-it-qat-q4_0-gguf` (árvore de ficheiros via API).

**Guias e leaderboards:**
- https://locul.ai/blog/best-local-llm (atualizado 2026-12-15)
- https://vdf.ai/resources/local-llm/ (atualizado 2026-12-04; editor vende plataforma local)
- https://artificialanalysis.ai/models/open-source/small

**Modelos de decisão:**
- https://artificialanalysis.ai/articles/decision-index-v2 (2026-11-08)
- https://artificialanalysis.ai/methodology/decision-index (v2.1)
- https://artificialanalysis.ai/evaluations/artificial-analysis-decision-index (valores não legíveis sem JS)
- https://pydantic.dev/models/benchmarks/jev_decision_index/ (2026-12-03)
- https://typesafe.ai ; https://arxiv.org/abs/2609.37647
- https://pinggy.io/blog/best_open_source_jev_alternatives_self_hosted_decision_models/ (2026-11-18)
- https://www.llmreference.com/decision-models
- https://github.com/ggml-org/llama.cpp/pull/29818 (merged 2026-10-02)
- https://huggingface.co/convaiinnovations/laya-multilingual , https://huggingface.co/jaredpalmer/kev-4b , https://huggingface.co/perplexity-ai/pplx-decider-flash-v1.3 , https://huggingface.co/vllm-sr/d3-flash , https://huggingface.co/ibm-granite/granite-switch-4.1-8b , https://huggingface.co/ggml-org/OpenJev-GGUF

**Runtimes:**
- llama.cpp backends: https://raw.githubusercontent.com/ggml-org/llama.cpp/master/docs/build.md
- Ollama GPU: https://docs.ollama.com/gpu
- OpenVINO GenAI: https://openvinotoolkit.github.io/openvino.genai/docs/supported-models/ ; NPU: https://docs.openvino.ai/nightly/openvino-workflow-generative/inference-with-genai/inference-with-genai-on-npu.html

**Cloud:** https://platform.claude.com/docs/en/models/overview

**Atualização de 2026-12-16 (modelos pequenos, dispositivos, NPU):**
- Modelos pequenos: https://huggingface.co/Qwen/Qwen3.5-2B , https://huggingface.co/LiquidAI/LFM3-1.7B , https://huggingface.co/LiquidAI/LFM3-VL-2B , https://huggingface.co/microsoft/Aion-1.0-Instruct-2.3B , https://huggingface.co/openbmb/MiniCPM5-2B , https://huggingface.co/ibm-granite/granite-4.2-3b , https://huggingface.co/HuggingFaceTB/SmolLM3-3B , https://huggingface.co/microsoft/Phi-4-mini-instruct , https://huggingface.co/openbmb/MiniCPM-V-4.7-1B , https://huggingface.co/nvidia/NVIDIA-Nemotron-3.5-Bolt-E2B-2GB , https://huggingface.co/Polygl0t/Tucano2-qwen-3.7B-Instruct (metadados e tamanhos GGUF pela API do Hugging Face)
- llama.cpp `--fit`, `-ngl auto`, `--list-devices`: https://raw.githubusercontent.com/ggml-org/llama.cpp/HEAD/tools/server/README.md , https://raw.githubusercontent.com/ggml-org/llama.cpp/HEAD/docs/multi-gpu.md
- llama.cpp *backend* OpenVINO: https://raw.githubusercontent.com/ggml-org/llama.cpp/HEAD/docs/backend/OPENVINO.md
- IDs PCI da NPU no kernel: https://raw.githubusercontent.com/torvalds/linux/master/drivers/accel/ivpu/ivpu_drv.h
- Intel Core Ultra 7 265H: https://www.intel.com/content/www/us/en/products/sku/241750/intel-core-ultra-7-processor-265h-24m-cache-up-to-5-30-ghz/specifications.html ; NPU 3 no Arrow Lake: https://www.tomshardware.com/pc-components/cpus/intels-arrow-lake-s-wont-be-an-ai-powerhouse-13-tops-npu-is-only-slightly-better-than-meteor-lake-much-less-than-lunar-lake
- Copilot+ (40+ TOPS): https://support.microsoft.com/help/5039678
- Driver NPU Linux: https://github.com/intel/linux-npu-driver/releases , https://www.phoronix.com/news/Intel-NPU-Linux-Driver-1.32 ; Fedora: https://packages.fedoraproject.org/pkgs/intel-npu-driver/intel-npu-driver/fedora-45.html , https://packages.fedoraproject.org/pkgs/openvino/libopenvino-intel-npu-plugin
- Medições NPU: https://dev.to/mr1azl/i-tried-running-llms-on-intels-npu-heres-what-actually-happened-5h17 , https://huggingface.co/Castellan-AI/Qwen3-VL-2B-Instruct-int8-sym-ov , https://huggingface.co/anubhav200/Qwen3-4B-Instruct-2507-openvino-int4
- Modelos OpenVINO: https://huggingface.co/OpenVINO , https://huggingface.co/OpenVINO/gemma-4-E2B-it-int4-cw-ov , https://huggingface.co/OpenVINO/Qwen3-Embedding-0.6B-int4-cw-ov , https://huggingface.co/OpenVINO/whisper-large-v3-turbo-int8-ov , https://huggingface.co/OpenVINO/Kokoro-82M-int8-ov , https://huggingface.co/onnx-community/nemotron-3.5-asr-streaming-0.6b-onnx-int4
- Windows ML / OpenVINO EP: https://learn.microsoft.com/en-in/windows/ai/new-windows-ml/supported-execution-providers
- AMD: https://github.com/FastFlowLM/FastFlowLM , https://www.linuxlinks.com/lemonade-server-local-ai-server-bosgame-vta-439/
- Apple ANE: https://arxiv.org/abs/2603.06728
