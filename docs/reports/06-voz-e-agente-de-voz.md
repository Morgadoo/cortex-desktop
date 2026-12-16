# 06 — Voz e agente de voz para o Cortex Desktop

> Relatório de investigação, 15–16 de dezembro de 2026. Junta o estado atual do código de voz do Cortex
> com uma pesquisa web sobre STT, TTS, modelos e frameworks de voz em tempo real e modelos pequenos
> de decisão. Termina com uma proposta de arquitetura em camadas para o Cortex.
>
> **Como ler os números.** Latências, WER e tamanhos vêm sobretudo de páginas dos fabricantes e de
> cartões de modelo. Não foram medidos neste PC. O que só tem uma fonte, ou cuja fonte é secundária,
> está marcado **[não verificado]**. "PT" num fornecedor quer quase sempre dizer pt-BR. Onde há
> provas de **pt-PT** (português europeu), isso é dito explicitamente.
>
> Este relatório segue a [visão canónica](VISAO-CANONICA.md). Resumo geral: [relatório principal](00-relatorio-principal.md).

## Índice

1. [Resumo executivo](#1-resumo-executivo)
2. [Como funciona a voz no Cortex hoje](#2-como-funciona-a-voz-no-cortex-hoje)
3. [O que é o Skydive e o que o Cortex pode adotar](#3-o-que-é-o-skydive-e-o-que-o-cortex-pode-adotar)
4. [Speech-to-text (STT)](#4-speech-to-text-stt)
5. [Text-to-speech (TTS)](#5-text-to-speech-tts)
6. [Speech-to-speech, frameworks, deteção de turno e VAD](#6-speech-to-speech-frameworks-deteção-de-turno-e-vad)
7. [Modelos pequenos de decisão (Decisor)](#7-modelos-pequenos-de-decisão-decisor)
8. [Arquitetura proposta para o Cortex](#8-arquitetura-proposta-para-o-cortex)
9. [Plano de implementação no código](#9-plano-de-implementação-no-código)
10. [Fontes](#10-fontes)

---

## 1. Resumo executivo

- **Hoje, o modo de voz é um ciclo por turnos, sem streaming em nenhum passo.** Ouve até haver
  1,3 s de silêncio, transcreve o WAV inteiro, envia-o como uma mensagem normal, espera que o turno
  do agente acabe por completo, sintetiza a resposta inteira e só depois a toca. O primeiro áudio
  chega tipicamente **4–15 s** depois de o utilizador se calar (estimativa a partir do código). Só se
  interrompe clicando no orbe: não há barge-in por voz.
- **"Skydive"** existe. A OpenAI lançou-o a **14 de dezembro de 2026**
  ([openai.com/pt-PT/index/meet-skydive](https://openai.com/pt-PT/index/meet-skydive/)): é uma nova
  interface de controlo do computador na app ChatGPT para macOS. O utilizador fala ou escreve e o
  modelo vê o ecrã, clica, escreve e navega entre apps em tempo real, muitas vezes começando antes de
  o pedido acabar. Mas **não** é uma arquitetura em camadas: é **um só modelo multimodal em
  streaming** da família GPT-6 (base GPT-6.1 Terra), que recebe vídeo contínuo do ecrã e tokens de
  áudio da voz. Ainda não tem API. As camadas propostas neste relatório para o Cortex são **uma
  proposta nossa**, inspirada nos princípios do Skydive (perceção contínua, agir enquanto ouve,
  interrupção com prioridade ao utilizador, pausas de revisão em ações de risco, anotações no ecrã)
  e na separação voz/raciocínio do **GPT-Live** da OpenAI (julho a setembro de 2026). Ver a
  [secção 3](#3-o-que-é-o-skydive-e-o-que-o-cortex-pode-adotar).
- **STT local para pt-PT:** **NVIDIA Nemotron 3.5 ASR Streaming 0.6B** (junho de 2026). É streaming
  nativo, nomeia pt-PT, cabe nos 4 GB de VRAM e tem crate Rust (`parakeet-rs`). Para a transcrição
  final, a alternativa é o **Parakeet TDT 0.6B v3**, treinado com português europeu. Na nuvem:
  **ElevenLabs Scribe v3 Live**, que já está integrado, e vale a pena testar **Soniox** e
  **Speechmatics**, que nomeiam pt-PT.
- **TTS pt-PT:** no PC, o **kokoro_tts_eu_pt** é rápido e com sotaque de Lisboa; o
  **Chatterbox-Multilingual-pt-pt** tem mais qualidade e clona vozes; o **Piper pt_PT** fica de
  recurso. Na nuvem, a **Azure** (MAI-Voice-2.1-Flash pt-PT, Raquel, Duarte, Fernanda) é a única com
  várias vozes pt-PT nativas documentadas. A **ElevenLabs** (Flash v2.5 / v4 Turbo com uma voz
  europeia da Voice Library) é a mais barata de adotar.
- **Ação urgente:** os modelos TTS `/v1/audio/speech` da OpenAI (`tts-1`, `gpt-4o-mini-tts`) estão
  **descontinuados desde 1 out. 2026 e desligam a 6 jan. 2027**. O Cortex usa `tts-1` por omissão em
  `audio.rs`.
- **Decisor (o router "parecido com Jeff"):** é o **Jev** (Jev 1.14, TypeSafe AI), um **modelo de decisão** do
  [Artificial Analysis Decision Index](https://artificialanalysis.ai/evaluations/artificial-analysis-decision-index).
  Esta classe escolhe uma de várias opções fixas, com probabilidades calibradas, numa só chamada
  rápida. A camada de decisão da voz deve usar um modelo destes para escolher entre "responder já",
  "chamar a ferramenta X", "escalar para o modelo de raciocínio" e "pedir confirmação", e usar a
  confiança para os limiares de barge-in e de aprovação. Os detalhes estão em
  [05-modelos-locais.md](05-modelos-locais.md#4-modelos-de-decisão-decision-index). No Cortex é o
  **Decisor** da visão canónica (Laya local primeiro, Kev-4B para as dúvidas, Haiku 5.5 na cloud),
  o mesmo do chat, das aprovações e dos agentes. Para gerar a fala rápida em pt-PT continua a ser
  preciso um LLM pequeno: o Qwen3.5-2B (alternativa: Gemma 4 E2B).
- **Proposta:** uma arquitetura em 5 camadas (fala, conversa rápida, decisão, raciocínio assíncrono,
  ação), com o primeiro áudio em **<800 ms**. Pode ser feita por fases sobre o código atual: os
  eventos `ChatEvent` já dão texto, tool start e tool end em streaming.

---

## 2. Como funciona a voz no Cortex hoje

### 2.1 Peças

| Peça | Ficheiro | O que faz |
|---|---|---|
| Definições de áudio | `src-tauri/src/chat/multimedia/audio.rs` | Motores STT (`provider`, `builtin`, `hex`, `openai`, `elevenlabs`, `off`) e TTS (`provider`, `openai`, `xai`, `elevenlabs`, `browser`, `off`). As chaves ficam no keyring; o resto em `chat/audio.json`. `speak()` e `transcribe()` **devolvem o resultado inteiro** (sem streaming). |
| Comandos IPC | `src-tauri/src/chat/commands/voice_commands.rs` | `chat_speak` devolve o áudio em base64; `chat_transcribe` recebe o áudio em base64 (limite de 25 MB); `chat_stt_live`, `chat_audio_settings`, `chat_audio_voices`. |
| Whisper no PC | `src-tauri/src/chat/models/local_models/speech.rs` | Whisper tiny→large-v3-turbo em **candle, só CPU** (`Device::Cpu`). Janelas de 30 s; o modo `live` corta o preenchimento. |
| Hex | `src-tauri/src/chat/multimedia/hex.rs` | API local da app Hex (Parakeet, Whisper…). Se a Hex não estiver a correr, usa o Whisper incluído. |
| TTS do fornecedor | `src-tauri/src/chat/multimedia/media.rs` | `speakable()` limpa o markdown (sem código nem tabelas); `speak` e `transcribe` passam pelos fornecedores de chat (rig). |
| Ditado global | `src-tauri/src/dictation.rs` + `webview/pages/dictate.ts` | Atalho global, pastilha "A ouvir", e o texto é escrito ou colado na app com foco (xdotool, wtype, ydotool). |
| Microfone | `src-tauri/src/microphone.rs` | Só a página da app pode usar o microfone (delegate WKWebView no macOS). |
| Captura e VAD | `webview/pages/app/voice/dictation.ts`, `vad.ts` | Web Audio `ScriptProcessor(4096)`, WAV a 16 kHz mono, `echoCancellation` e `noiseSuppression` pedidos ao `getUserMedia`. VAD própria por energia + taxa de passagens por zero, com fundo adaptativo, tramas de 20 ms, *hangover* de 220 ms e fala mínima de 400 ms. |
| Modo conversa | `webview/pages/app/voice/voice.ts` | Máquina de estados `listening → transcribing → thinking → speaking → listening` (e `paused`), com o orbe WebGL. |
| Legendas ao vivo | `webview/pages/app/voice/live.ts` | A cada ~900 ms volta a transcrever **todo** o áudio gravado até ali. Só com motores locais. Usado no compositor e na pastilha, **não** no modo conversa. |
| Palavra de ativação | `webview/pages/app/voice/wakeword.ts` | Microfone sempre aberto; cada frase, cortada por uma pausa de 900 ms, vai para o STT; "Hey Cortex" abre a conversa. |
| Router "Auto" | `src-tauri/src/chat/models/router.rs` | Escolhe entre modelo rápido e forte por **palavras-chave** ("analis", "debug", "plan "…), não por um modelo. |
| LLMs locais | `src-tauri/src/chat/models/local_models.rs`, `batched_qwen2.rs` | Qwen 2.5 (0.5B–7B), Qwen3-4B, SmolLM2, Llama 3.2 em GGUF 4-bit, em candle no CPU, servidos num endpoint OpenAI-compatível em 127.0.0.1. |
| Eventos do turno | `src-tauri/src/chat/base/events.rs` | `ChatEvent::Text`, `Reasoning`, `ToolPending`, `ToolStart`, `ToolEnd`… já são emitidos em streaming. O modo de voz não os usa. |

### 2.2 O ciclo de uma conversa por voz hoje

```mermaid
sequenceDiagram
    autonumber
    participant U as Utilizador
    participant W as Webview (voice.ts)
    participant R as Rust (voice_commands / audio.rs)
    participant E as Motor de turno (chat)
    participant S as STT/TTS (local ou nuvem)
    U->>W: fala
    W->>W: VAD (vad.ts) espera 1300 ms de silêncio
    W->>R: chat_transcribe(WAV inteiro em base64)
    R->>S: transcrição em lote
    S-->>R: texto
    R-->>W: texto (aparece "“…”")
    W->>E: send(texto) como mensagem normal
    E-->>E: LLM + ferramentas (eventos Text/Tool* ignorados pela voz)
    E-->>W: voiceTurnEnded(id)
    W->>R: api.conversation(id) → último texto do assistente
    W->>R: chat_speak(resposta inteira)
    R->>S: TTS da resposta inteira (mp3/wav)
    S-->>R: áudio completo
    R-->>W: base64 → elemento audio, play()
    W-->>U: fala a resposta
    Note over W: Só o clique no orbe interrompe (sem barge-in por voz)
```

### 2.3 Onde se perde tempo

| # | Ponto | Custo típico (estimado) | Porquê |
|---|---|---|---|
| 1 | Fim de turno | **1300 ms** fixos (configurável de 500 a 5000) | Só silêncio, sem deteção semântica de turno. |
| 2 | Envio do áudio | 10–100 ms | WAV → base64 → IPC → decode. |
| 3 | STT | 0,3–3 s | Em lote sobre o áudio todo. O Whisper candle no CPU com large-v3-turbo demora segundos. |
| 4 | LLM | 1–10+ s | Espera pelo **fim do turno inteiro**, com as ferramentas, antes de falar. |
| 5 | Ir buscar a resposta | 10–50 ms | `api.conversation(id)`. |
| 6 | TTS | 0,5–4 s | Sintetiza o texto todo de uma vez (ElevenLabs `mp3_44100_128`, rig `audio_generation`). |
| 7 | Reprodução | 10–50 ms | base64 → data URL → `<audio>`. |

**Resultado:** o primeiro áudio chega pelo menos 3–4 s depois de o utilizador parar, e muitas vezes
mais de 10 s quando há ferramentas.

### 2.4 Tomada de vez, interrupção e VAD

- **Fim de vez:** só pelo silêncio (`voicePauseMs`, 1,3 s). Uma pausa a meio da frase ("quero… hmm…")
  corta o utilizador. Uma pausa curta em quem fala depressa espera tempo a mais.
- **Barge-in:** não existe por voz. Enquanto o Cortex fala, `takeOpen = false` e o microfone não é
  ouvido. Só o clique no orbe para a reprodução e volta a ouvir.
- **Eco:** pede-se `echoCancellation: true`, mas no WebKitGTK com PulseAudio/PipeWire esse pedido pode
  ser recusado: há um *fallback* para `audio: true` sem restrições. Sem AEC fiável, um barge-in por
  voz faria o Cortex interromper-se a si próprio.
- **VAD:** é heurística (energia + ZCR, `vad.ts`). É robusta e determinística, mas não distingue voz
  de música ou TV, nem "mm-hmm" de uma interrupção a sério.
- **Durante o raciocínio e as ferramentas:** o estado "Thinking…" é estático. O utilizador não ouve
  nem vê o que está a ser feito.

---

## 3. O que é o Skydive e o que o Cortex pode adotar

Fonte principal: OpenAI, "Conheça o Skydive", 14 dez. 2026,
<https://openai.com/pt-PT/index/meet-skydive/> (versão inglesa:
<https://openai.com/index/meet-skydive/>).

### 3.1 O que é o Skydive (anunciado a 14 dez. 2026)

| Aspeto | Facto | Fonte |
|---|---|---|
| O que é | Uma **nova interface de controlo do computador** na app ChatGPT para macOS. O utilizador fala ou escreve, e o modelo **vê o ecrã, clica, escreve e navega entre apps em tempo real**. Também pode **desenhar anotações no ecrã** (círculos, texto), por exemplo para mostrar onde clicar. | meet-skydive (pt-PT) |
| Perceção contínua | Em vez do ciclo captura de ecrã → ação → captura de ecrã, envia ao modelo **vídeo ao vivo de todo o ambiente de trabalho, continuamente, mesmo enquanto age**. A voz entra **diretamente no modelo como tokens de áudio em streaming**. A OpenAI reconstruiu a infraestrutura de inferência para fazer streaming de áudio e imagem, e o software de controlo do computador para velocidade de tempo real. | meet-skydive (pt-PT) |
| Agir enquanto ouve | Muitas vezes **começa o primeiro passo enquanto o utilizador ainda está a descrever o pedido**. | meet-skydive (pt-PT) |
| Modelo | Família **GPT-6**; a base de comparação é o **GPT-6.1 Terra**. A imprensa cita um funcionário da OpenAI a dizer que é uma versão modificada do Terra **[não verificado]**. A página apresenta **um só modelo multimodal em streaming**: **não** descreve camadas separadas de fala, raciocínio e decisão. Ari Weinstein (OpenAI) disse que o modelo "can receive new video, think, receive audio from the microphone, and take action, all interchangeably in the same model at the same time" (Engadget). | meet-skydive; Engadget |
| Velocidade | No OSWorld 2.1, precisão semelhante à do GPT-6.1 Terra no *computer use* atual do ChatGPT, mas **~2 min por tarefa em vez de ~11**. Ações **17× mais rápidas** no modo padrão e **26× no modo Máximo** ("Fastest" na versão inglesa; só no Pro 500). A velocidade do cursor é ajustável. | meet-skydive |
| Controlo do utilizador | Pode interromper a qualquer momento; **o rato do utilizador tem prioridade sobre o do agente**. Ações de risco (enviar mensagens, apagar ficheiros de forma permanente) têm uma **pausa de revisão de alguns segundos**. Para-se com **Esc duas vezes**, com o botão de parar no ecrã, ou com o atalho de início. Na mesma sessão pode alternar entre respostas em texto no ecrã e voz. | meet-skydive (pt-PT) |
| Segurança | **Salvaguardas em tempo real** verificam o que o modelo está prestes a dizer ou fazer e podem bloqueá-lo. A imprensa fala em dois estágios (sondas sobre as ativações internas e depois um revisor que raciocina) **[não verificado]**. | meet-skydive; resumo de imprensa |
| Privacidade | Não guarda vídeo do ecrã nem áudio. Se algo for sinalizado, guarda só uma transcrição, um resumo em texto do ecrã e um registo de ações. | meet-skydive |
| Disponibilidade | macOS; Pro fora do EEE, Reino Unido e Suíça; Business Premium em todo o lado; Windows "em breve". **Sem API.** **Em Portugal (EEE) ainda não está disponível para Pro.** | meet-skydive |
| Origem e contexto | Vem da **Sky**, a app para Mac (Ari Weinstein, Conrad Kramer) que a OpenAI comprou. Saiu dias depois do **GPT-6.3 Astra**. | Fast Company; Al Jazeera (15 dez. 2026) |

**Leitura correta:** o Skydive é *computer use* por voz em tempo real, assente num só modelo em
streaming. A arquitetura em camadas da [secção 8](#8-arquitetura-proposta-para-o-cortex) é **uma
proposta nossa para o Cortex**. Inspira-se nos princípios do Skydive e na separação entre voz e
raciocínio do GPT-Live (3.2). O Cortex não pode treinar um modelo único como o da OpenAI, e com
4 GB de VRAM a forma realista de chegar a um comportamento parecido é uma cascata em streaming com
camadas especializadas.

### 3.1.1 O que o Cortex pode adotar do Skydive

| Princípio do Skydive | Adaptação no Cortex | Onde |
|---|---|---|
| Perceção contínua (vídeo e áudio em streaming) | Áudio em streaming desde já (PCM → VAD → STT incremental). Para o ecrã: capturas **por mudança** (PipeWire/portal ScreenCast no Wayland, com o consentimento do portal) a 1–2 fps, enviadas ao modelo de visão só quando a tarefa é de *computer use*. Vídeo contínuo para um modelo local não cabe em 4 GB de VRAM. | `voice/session.rs`; ver [07-agentes-computer-use-e-conectores.md](07-agentes-computer-use-e-conectores.md) |
| Agir enquanto o utilizador ainda fala | **Geração preemptiva**: o Decisor corre sobre a transcrição parcial estável. Ações **só de leitura** (abrir uma app, pesquisar, ler o calendário) podem começar antes do fim do turno; ações com efeitos esperam pelo turno final. | `voice/router.rs` |
| Interromper a qualquer momento, com prioridade ao utilizador | Barge-in por voz, Esc duas vezes, botão de parar e atalho global (o de `dictation.rs`). No *computer use*, **qualquer movimento do rato ou do teclado do utilizador suspende o agente** (via libei/portal RemoteDesktop no Wayland, ou xdotool/XInput no X11). | `voice/session.rs`, módulo de *computer use* |
| Pausa de revisão em ações de risco | Estado `a-confirmar` com contagem decrescente de 3–5 s ("A enviar email à Ana… [Cancelar]"); aceita "cancela" e "avança" ditos. O modelo de decisão classifica o risco; **as ações destrutivas pedem sempre confirmação**, seja qual for a confiança. | `voice/router.rs`, UI de voz |
| Anotações no ecrã | Uma janela sobreposta transparente e sem foco (como a pastilha de `dictation.rs`) para desenhar círculos, setas e etiquetas onde o agente vai clicar, ou para ensinar ("clica aqui"). | novo `overlay.rs` (padrão de `dictation.rs`) |
| Texto e voz na mesma sessão | O modo de voz escreve no chat normal; o utilizador pode escrever a meio de uma conversa por voz e a resposta continua em voz (ou em texto, se estiver em silêncio). | `voice.ts`, compositor |
| Salvaguardas em tempo real | Antes de cada ação, uma verificação rápida pelo Decisor (risco 0–3) mais as regras de permissões que já existem. O Decisor só pode tornar a aprovação **mais** frequente, nunca menos. | motor de turno / permissões |
| Não guardar áudio nem vídeo | Por omissão, o áudio do modo de voz e as capturas de ecrã não são guardados; fica só a transcrição e o registo de ações. | definições de privacidade |
| Velocidade ajustável | Uma opção "Velocidade do agente" (Cuidadoso, Normal, Rápido): cursor, pausas de revisão e quanto se faz antes do fim do turno. | Definições → Áudio / Agentes |

### 3.2 A arquitetura em camadas que inspira a proposta: GPT-Live (OpenAI, 2026)

- **8 jul. 2026, "Introducing GPT-Live":** passa a alimentar a voz do ChatGPT. É um modelo **full-duplex**
  (ouve e fala ao mesmo tempo) que toma "interaction decisions many times per second": falar, pausar,
  interromper, chamar uma ferramenta. Quando é preciso pesquisa, raciocínio ou trabalho agêntico,
  **delega num modelo de fronteira em segundo plano** (GPT-5.5 no lançamento; Instant, Medium ou High
  conforme o esforço). A conversa continua enquanto a tarefa corre, e o resultado é "brought back into
  the conversation when it's ready". Há uma variante **GPT-Live-1 mini**.
- **3 ago. 2026, post de engenharia** (Justin Uberti e Zahan Malkani, "How we built a realtime system for
  responsive voice AI in six months"): descreve três gerações (em cascata → speech-to-speech com
  detetor de turno → GPT-Live **sem detetor de turno no caminho do áudio**) e estes componentes:
  1. **Modelo de voz (frontend):** dono da conversa, com o áudio a entrar e a sair continuamente.
  2. **Caminho de média:** frontend em Go sobre WebRTC, separado da lógica da aplicação. "A slow tool
     call cannot stall the flow of media."
  3. **Inferência com estado:** troca de instâncias "a quente" e compactação de contexto sem reconstruir
     a KV cache.
  4. **Caminho de delegação assíncrono:** RPC para o modelo de fronteira e as ferramentas. A sessão
     do modelo de fronteira é **criada e pré-preenchida no início da chamada**, com afinidade de sessão
     e cache de prompt.
  5. **Servidor de aplicação:** deriva os turnos discretos depois do facto, com uma vista
     "especulativa" para a UI e uma transcrição autoritativa para registo.
  6. **Arranque:** o handshake de média passa de 6 idas e voltas para 1 (WARP, Instant Connect).
- **10 set. 2026, GPT-Live-1 na API:** 0,05 USD/min pela camada de voz, mais o modelo de backend. Pode
  delegar raciocínio e chamadas a ferramentas num modelo de texto (GPT-6 Astra **ou de terceiros**).
  O guia "Voice agents" descreve duas formas: **client delegation** (a nossa app faz o trabalho de
  backend e devolve o resultado) e **Responses delegation** (um modelo da OpenAI faz o raciocínio e as
  ferramentas). A Full-Duplex-Bench melhora 30 pp face ao GPT-Realtime-2.1. A OpenAI admite sotaque não
  nativo em algumas línguas.

Mapeado nas camadas da proposta para o Cortex:

| Camada | No GPT-Live | No Skydive |
|---|---|---|
| Fala | GPT-Live-1 full-duplex, sem VAD externo | Tokens de áudio no mesmo modelo |
| Decisão | O próprio modelo de voz decide, "many times per second", se fala, se pausa ou se delega | Implícita no modelo único |
| Raciocínio | GPT-5.5 / GPT-6 Astra / modelo de terceiros, assíncrono, pré-aquecido | O mesmo modelo (família GPT-6) |
| Ação | Ferramentas pelo caminho de delegação | Rato e teclado em tempo real, com salvaguardas em tempo real |

**Trabalho académico próximo:** *X-Live: Concurrent Speaking and Acting in Real-Time Voice Agents*
(arXiv 2612.14829, 9 dez. 2026) separa um frontend full-duplex de um backend que executa as tarefas,
com um ramo de diálogo e um ramo de ação em paralelo. *SALMONN-duo* (arXiv 2609.34247, set. 2026)
aprende quando responder e quando delegar. *Talker–Reasoner* (DeepMind, 2024) é a base conceptual.

---

## 4. Speech-to-text (STT)

### 4.1 Tabela comparativa

| Modelo | Parâm. | Licença | Línguas (PT?) | Streaming | Latência | Local/Nuvem | Link | Data |
|---|---|---|---|---|---|---|---|---|
| **NVIDIA Nemotron 3.5 ASR Streaming** | 0,6B | OpenMDW-1.1 (algumas fontes dizem NVIDIA Open Model) | 40 locales, **pt-PT e pt-BR**; FLEURS pt 5,5–6,3 % | Sim, nativo (RNN-T *cache-aware*) | Blocos de 80–1120 ms | Local (NeMo, Transformers, NeMo-Speech.cpp GGUF, ONNX, OpenVINO); NIM | [HF](https://huggingface.co/nvidia/nemotron-3.5-asr-streaming-0.6b) | 2026-06-04 |
| NVIDIA Parakeet TDT 0.6B v3 | 0,6B | CC-BY-4.0 | 25 línguas UE; **dados de treino em português europeu**; FLEURS pt 4,76 % | Por blocos (~2 s) | ≥2 s | Local (NeMo, sherpa-onnx, transcribe-rs, Hex) | [HF](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3) | 2025-08-14 |
| NVIDIA Canary 1B v2 | 1B | CC-BY-4.0 | 25 línguas UE, incl. PT | Não | — | Local | [arXiv](https://arxiv.org/html/2509.14128v2) | 2025-09 |
| Mistral Voxtral Mini 4B Realtime 2602 | 4B | Apache-2.0 | 13, incl. PT; FLEURS pt 5,03 % a 480 ms | Sim, nativo | 80 ms–2,4 s (recomendado 480 ms) | Local (vLLM, Transformers, voxtral.c); **≥16 GB de VRAM em BF16** | [HF](https://huggingface.co/mistralai/Voxtral-Mini-4B-Realtime-2602) | 2026-02-04 |
| Mistral Voxtral 3 (Mini, Small, Realtime Transcribe 3) | — | Só API | 40+ / 50+; PT não nomeado | Realtime: sim | <500 ms | Nuvem | [docs.mistral.ai](https://docs.mistral.ai) | ~2026-10 **[não verificado]** |
| Qwen3-ASR 1.7B / 0.6B | 1,7B / 0,6B | Apache-2.0 | 30 + dialetos chineses, PT (sem variante) | Sim (só com vLLM) | — | Local | [GitHub](https://github.com/QwenLM/Qwen3-ASR) | 2026-01-29 |
| Cohere Transcribe 2 / Nano | 2B / 450M | Apache-2.0 | 14, incl. PT | Não documentado | — | Local ou API | [docs](https://docs.cohere.com/docs/transcribe) | dez. 2026 **[não verificado]** |
| IBM Granite Speech 4.1 2B | 2B | Apache-2.0 | EN/FR/DE/ES/**PT**/JA | Não | — | Local | [IBM](https://www.ibm.com/granite/docs/models/speech) | 2026-04-30 |
| Whisper large-v3-turbo | 809M | MIT | 99, incl. PT (pt-PT fraco) | Pseudo (WhisperLive, whisper-streaming) | ~1–2 s | Local (whisper.cpp 1.9.6, faster-whisper, **candle no Cortex**, OpenVINO/NPU) | [whisper.cpp](https://github.com/ggml-org/whisper.cpp) | 2024 |
| distil-large-v3.5 | 756M | MIT | **Só inglês** | Não | — | Local | [HF](https://huggingface.co/distil-whisper) | 2025 |
| Moonshine v2 streaming | tiny–medium | Permissiva | Streaming **só em inglês** | Sim | Muito baixa | Local (ONNX) | [arXiv](https://arxiv.org/abs/2602.12241) | 2026-02-12 |
| Kyutai STT 1B / 2.6B | 1B / 2,6B | CC-BY-4.0 | EN+FR / EN; **sem PT** | Sim | 0,5 s / 2,5 s | Local | [kyutai.org](https://kyutai.org/stt) | 2025-06 |
| ElevenLabs Scribe v3 Live | — | Proprietária | 90+, incl. PT | Sim | ~150 ms | Nuvem | [ElevenLabs](https://elevenlabs.io/realtime-speech-to-text) | 2026 |
| OpenAI GPT-Live-Transcribe / GPT-Transcribe | — | Proprietária | Multilingue | Live: sim | — | Nuvem (0,017 / 0,0045 USD/min) | [OpenAI](https://openai.com/index/advancing-voice-intelligence-with-new-models-in-the-api/) | 2026 |
| Deepgram Flux Multilingual | — | Proprietária | 10, incl. PT (variante não indicada) | Sim, com fim de turno | "até 3× menor" | Nuvem | [Deepgram](https://deepgram.com/blog/introducing-flux-multilingual) | 2026-04-29 |
| AssemblyAI Universal Streaming | — | Proprietária | Inclui PT | Sim | <300 ms | Nuvem | [AssemblyAI](https://www.assemblyai.com) | 2026 |
| Google Chirp 3 | — | Proprietária | **pt-PT GA** (incl. StreamingRecognize) | Sim | — | Nuvem | [Google](https://docs.cloud.google.com/speech-to-text/docs/models/chirp-3) | 2026 |
| Soniox v5/v6 | — | Proprietária | **pt-PT, pt-BR e PT africano** num só modelo | Sim | — | Nuvem | [Soniox](https://soniox.com/compare-stt/soniox-vs-speechmatics/portuguese) | 2026 |
| Speechmatics | — | Proprietária | **Dialeto português europeu** | Sim | — | Nuvem ou on-prem | [Speechmatics](https://www.speechmatics.com/speech-to-text/portuguese) | 2026 |

### 4.2 Provas sobre pt-PT

- **CAMÕES** (benchmark de português europeu, ASRU 2025): o melhor modelo sem afinação foi o Whisper
  large-v3 com VAD, com **19,2 % de WER**. Afinado em pt-PT, desceu para 12,5 %. O Whisper é
  claramente pior em pt-PT do que em pt-BR (arXiv 2508.19721).
- Nenhuma fonte publica WER separado para pt-PT e pt-BR. O Nemotron 3.5 é o único modelo aberto com
  streaming que nomeia pt-PT. O Parakeet v3 é o único cujo cartão diz que os dados de treino são
  europeus.

### 4.3 Recomendações de STT para este PC

| Cenário | Escolha | Notas |
|---|---|---|
| Local, GPU (RTX 500, 4 GB) | **Nemotron 3.5 ASR Streaming 0.6B** (FP16 ~1,3 GB, INT8 ~0,75 GB) via ONNX + CUDA (`parakeet-rs` 0.3.7) | Blocos de 320–560 ms; fixar a língua em pt-PT. |
| Local, CPU | Nemotron 3.5 INT8 (ONNX ou OpenVINO) | O build OpenVINO reporta ~3× tempo real em 4 vCPU antigos; o 265H deve fazer melhor. |
| Local, NPU | OpenVINO do Nemotron 3.5 (FluidInference) ou OpenVINO GenAI WhisperPipeline | **Experimental**: não testado no 265H; precisa de FFI (`openvino` crate). |
| Transcrição final (opcional) | Parakeet TDT v3 sobre o enunciado completo | O melhor em pt-PT; pode correr na Hex. |
| Nuvem | **ElevenLabs Scribe v3 Live** (já há integração do Scribe em lote) | Testar Soniox, Speechmatics e Chirp 3 com áudio pt-PT real. |
| Recurso | Whisper large-v3-turbo (o atual, candle) com `language = "pt"` | Aparece alguma ortografia brasileira. |

---

## 5. Text-to-speech (TTS)

### 5.1 Tabela comparativa

| Modelo | Parâm. | Licença | pt-PT? | Streaming | Latência (1.º áudio) | Local/Nuvem | Link | Data |
|---|---|---|---|---|---|---|---|---|
| **kokoro_tts_eu_pt** (afinação comunitária do Kokoro) | 82M | Apache-2.0 | **Sim, sotaque de Lisboa**, 1 voz, G2P TugaPhone | Por frase | RTF ~0,14 no CPU (alegação do autor) | Local | [HF](https://huggingface.co/logus2k/kokoro_tts_eu_pt) | 2026 |
| **Chatterbox-Multilingual-pt-pt** (Resemble, oficial) | ~0,5B (estimativa) | MIT | **Sim, afinação pt-PT**, clona vozes | Não declarado | Não declarado; desempenho em 4 GB não verificado | Local | [HF](https://huggingface.co/ResembleAI/Chatterbox-Multilingual-pt-pt) | sem data |
| **Piper pt_PT** (tugão, dii) | ~63 MB ONNX | MIT | **Sim** | Sim | Muito rápido no CPU; som robótico | Local (Speaches tem endpoint OpenAI) | [HF](https://huggingface.co/rhasspy/piper-voices) | 2025-12 |
| Kokoro v1.0 (original) | 82M | Apache-2.0 | **Não, só pt-BR** (pf_dora, pm_alex, pm_santa) | Sim | Muito baixa | Local (Kokoro-FastAPI, kokoros, sherpa-onnx) | [HF](https://huggingface.co/hexgrad/Kokoro-82M) | 2025 |
| Qwen3-TTS 0.6B / 1.7B | 0,6B / 1,7B | Apache-2.0 | "Português", provável tendência BR; clonar de um clip pt-PT | Sim | ~97 ms (fabricante) | Local | [GitHub](https://github.com/QwenLM/Qwen3-TTS) | 2026-01 |
| Mistral **Voxtral TTS** (4B-TTS-2603) | 4B | **CC BY-NC 4.0** | "Português" sem variante; clonagem em 3 s | Sim | 70 ms (fabricante); ≥16 GB de VRAM | API (16 USD por milhão de caracteres) ou local (vLLM-Omni) | [HF](https://huggingface.co/mistralai/Voxtral-4B-TTS-2603) | 2026-03-23 |
| Kyutai Pocket TTS | ~100M | Licenças por voz | "Português" (voz "rafael"), sem variante | Sim | ~200 ms no CPU | Local (porte em Rust, ONNX) | [GitHub](https://github.com/kyutai-labs/pocket-tts) | 2026-05-04 |
| Kyutai TTS 1.6B | 1,6B | CC-BY-4.0 | EN/FR | Sim | 220 ms | Local (16 GB+) | [kyutai.org](https://kyutai.org/2025/07/03/tts-unmute-open-source.html) | 2025-07 |
| Fish Audio S2 Pro | 4B | Não comercial | 80+, sem variante | Sim | <100 ms (fabricante) | Local (grande) / API | [HF](https://huggingface.co/fishaudio/s2-pro) | 2026-03 |
| Sesame CSM-1B, Dia/Dia2, Orpheus, Higgs v2, IndexTTS2, Chatterbox Turbo, NeuTTS, VibeVoice-Realtime | 0,35–3B | várias | **Sem pt-PT** (a maioria só EN) | — | — | Local | — | 2025–2026 |
| F5-TTS pt-br, XTTS-v2 | — | CC-BY-NC / CPML | **Só pt-BR** | — | — | Local | — | — |
| **Azure** Neural / MAI-Voice-2.1(-Flash) / Dragon | — | Comercial | **Sim**: Raquel, Duarte, Fernanda; Rui, Grant, Harper (MAI, pré-visualização) | Sim | Baixa (Flash) | Nuvem | [MS Learn](https://learn.microsoft.com/azure/ai-services/speech-service/language-support?tabs=tts) | lida em dez. 2026 |
| Google Gemini-TTS | — | Comercial | **pt-PT em pré-visualização** (pt-BR GA) | Sim | — | Nuvem | [Google](https://docs.cloud.google.com/text-to-speech/docs/gemini-tts) | dez. 2026 |
| Google Chirp 3 HD | — | Comercial | Só pt-BR | Sim | Baixa | Nuvem | [Google](https://docs.cloud.google.com/text-to-speech/docs/chirp3-hd) | dez. 2026 |
| Amazon Polly | — | Comercial | **Sim**: Inês, Cristiano | Sim (bidirecional desde 2026-03) | Baixa | Nuvem | [AWS](https://docs.aws.amazon.com/polly/latest/dg/available-voices.html) | 2026 |
| ElevenLabs v4 / v4 Turbo / Flash v2.5 | — | Comercial | Vozes europeias na Voice Library ou etiquetas de sotaque | WebSocket | Flash ~75 ms; v4 Turbo ~150 ms | Nuvem | [ElevenLabs](https://elevenlabs.io/blog/eleven-v4) | 2026-09-28 |
| OpenAI gpt-4o-mini-tts / tts-1 | — | Comercial | Sotaque só por instruções | Sim | — | Nuvem | [Deprecations](https://developers.openai.com/api/docs/deprecations) | **Desliga a 2027-01-06** |
| xAI Grok TTS | — | Comercial | ~20 línguas; pt-PT não documentado | WebSocket | "sub-second" | Nuvem | [xAI](https://docs.grok.com/developers/model-capabilities/audio/voice) | 2026 |
| Cartesia Sonic 3.x | — | Comercial | "pt", e a própria página diz que **não** é europeu | WebSocket | <90 ms | Nuvem | [Cartesia](https://cartesia.ai/languages/portuguese) | 2026 |
| Inworld TTS-2 / Flash | — | Comercial | pt-BR oficial; pt-PT experimental | Sim | 20–100 ms | Nuvem | [Inworld](https://docs.inworld.ai/tts/capabilities/multilingual) | 2026 |

### 5.2 Recomendações de TTS

1. **Local, latência:** **kokoro_tts_eu_pt**. Tem a forma do Kokoro, por isso encaixa no caminho
   Kokoro-FastAPI / `kokoros` com alguma adaptação (pesos completos de 327 MB + G2P TugaPhone).
   Recurso: **Piper pt_PT** via Speaches, que já fala `/v1/audio/speech`.
2. **Local, qualidade:** **Chatterbox-Multilingual-pt-pt**, com clonagem de uma voz pt-PT. Arriscado
   nos 4 GB: testar antes de adotar e sintetizar frase a frase.
3. **Nuvem:** **Azure** `pt-PT-*:MAI-Voice-2.1-Flash` (pré-visualização) ou Raquel/Duarte. A
   **ElevenLabs Flash v2.5 / v4 Turbo** com voz europeia é a mais simples, porque já está integrada.
4. **Recurso barato e fiável:** Polly Inês/Cristiano.
5. **Ação:** mudar o padrão `tts-1` em `audio.rs` antes de 6 jan. 2027 e avisar em Definições → Áudio.

---

## 6. Speech-to-speech, frameworks, deteção de turno e VAD

### 6.1 Modelos e APIs de voz em tempo real

| Nome | Tamanho | Licença | PT | Latência | Local/Nuvem | Data |
|---|---|---|---|---|---|---|
| OpenAI **GPT-Live-1** (+ mini) | — | Proprietária | Multilingue (algum sotaque não nativo) | Sem números; +30 pp na Full-Duplex-Bench | Nuvem, 0,05 USD/min + backend | API 2026-09-10 |
| OpenAI gpt-realtime-2 / 2.1 / 2.1-mini | — | Proprietária | Multilingue | p95 −25 % com cache (2.1) | Nuvem; 2: 32/64 USD por milhão de tokens de áudio (entrada/saída) | 2026-05 / 2026-07 |
| Google **Gemini 4 Live** | — | Proprietária | 70 línguas | **0,39 s até ao 1.º áudio** (Google) | Nuvem (pré-visualização para developers) | 2026-12-02 |
| xAI Grok Voice Think Fast 2.0 | — | Proprietária | 25+ | ~0,70 s | Nuvem; API compatível com a Realtime da OpenAI | 2026-07-29 |
| Amazon Nova 2 Sonic | — | Proprietária | 7, incl. PT | — | Nuvem (Bedrock) | 2025-12 / 2026-05 |
| Kyutai **Unmute** (STT + LLM + TTS) | 1B + 1,6B | Aberta | STT só EN/FR | STT ~0,5 s; TTS 220 ms | Local (16 GB+) | 2025-07 |
| MiniCPM-o 4.5 (full-duplex) | 9B | Apache-2.0 | 30+ | — | Local, <12 GB de RAM (GGUF) | 2026-02-03 |
| NVIDIA PersonaPlex-7B | 7B | Código MIT, pesos NVIDIA Open Model | Só EN | Full-duplex | Local (>4 GB) | 2026 |
| Liquid AI LFM2.5-Audio-1.5B | 1,5B | LFM Open | EN | GGUF no CPU | Local | 2026 |
| Ultravox v0.7 | Grande | Pesos abertos | Multilingue | — | Nuvem ou GPU grande | 2025-12 |
| Qwen3.5-Omni Realtime | — | API | 113 ASR / 36 TTS **[não verificado]** | — | Nuvem | 2026-04 |

**Para este PC:** nenhum modelo full-duplex aberto corre em tempo real com 4 GB de VRAM e pt-PT. Um
modelo speech-to-speech só é viável na nuvem: GPT-Live-1 com **client delegation**, em que o Cortex é
o backend, ou Gemini 4 Live. Localmente, o caminho é **em cascata com streaming**.

### 6.2 Frameworks

| Nome | Versão | Licença | Pontos relevantes |
|---|---|---|---|
| **Pipecat** | 1.18.0 (5 dez.) | BSD-2 | Estratégias de turno e interrupção; Pipecat Flows no núcleo (1.5); `interruptible` por frame; Smart Turn local; pipelines paralelos; *fillers* durante ferramentas. Em Python. |
| **LiveKit Agents** | 1.5+ (1.8.x nas docs) | Apache-2.0 | **Preemptive generation** (o LLM, e opcionalmente o TTS, começam antes de o turno ser confirmado; ligado por omissão). **Adaptive interruption handling** (19 mar. 2026): distingue barge-in de "mm-hmm" em ≤30 ms com ~216 ms de áudio e rejeita 51 % dos falsos barge-ins da VAD, **mas corre na nuvem**. |
| TEN Framework | — | Apache-2.0 com restrições | TEN VAD e TEN Turn Detection (7,6B, só EN/ZH). |
| Vocode | — | — | Sem atividade em 2026. |

O Cortex é Rust/Tauri, por isso **não deve depender destes frameworks em Python**. Deve copiar as
ideias: preemptive generation, *fillers*, interrupções adaptativas e turnos derivados depois do facto.

### 6.3 Deteção de turno e VAD

| Nome | Tamanho | Licença | PT | Latência no CPU | Rust |
|---|---|---|---|---|---|
| **Pipecat Smart Turn v3.2** | ~8M; ONNX int8 de 8 MB | BSD-2 | **Sim (23 línguas)** | 10–65 ms | `wavekat-turn`, ou `ort` diretamente |
| LiveKit turn detector v1 / v1-mini | ~0,5B (versão antiga) | LiveKit model license | Sim (14) | 50–160 ms | — |
| TEN Turn Detection | 7,6B | Apache-2.0 | Não | GPU | — |
| **Silero VAD v6.x** (6.3 em 23 nov.) | ~2 MB ONNX | MIT | Independente da língua | <1 ms por bloco de 32 ms | `silero`, `voice_activity_detector`, `ort` |
| TEN VAD | ONNX pequeno | Apache-2.0 com restrições | Independente da língua | Tramas de 16 ms | `ten-vad-rs` |

**Eco (AEC):** nenhum framework traz AEC próprio; todos se apoiam no WebRTC ou no sistema operativo.
No Fedora, o caminho fiável é o módulo **`libpipewire-module-echo-cancel`** (WebRTC AEC), ou a crate
`webrtc-audio-processing` dentro do Cortex se a captura passar para Rust. Sem AEC, o barge-in por voz
tem de ser conservador: um limiar mais alto enquanto o Cortex fala, mais confirmação pelo Smart Turn.

---

## 7. Modelos pequenos de decisão (Decisor)

### 7.1 Modelos de decisão ("Jev")

O "Jeff" que o dono mencionou é o **Jev** (Jev 1.14, TypeSafe AI), um **modelo de decisão**. Esta
classe de modelos não gera texto: "Decision models choose from a fixed set of options, with a
probability for each, in one call" ([Artificial Analysis Decision Index](https://artificialanalysis.ai/evaluations/artificial-analysis-decision-index)).
Outros modelos no índice: Decider v1.3, Drex 2.0, Gemini Decision 2, SubQ Snap 1.3, Nemotron 3.5
Decision, GLiDE, Celeris. As pontuações, as latências, as opções locais (por exemplo o Laya
multilingue em CPU via `llama.cpp /v1/systemone`) e os limiares estão em
[05-modelos-locais.md, secção 4](05-modelos-locais.md#4-modelos-de-decisão-decision-index).

A camada de decisão da voz não é um modelo à parte. É o **Decisor** do Cortex: Laya-multilingual
no PC primeiro, Kev-4B para as dúvidas e Haiku 5.5 na cloud quando a confiança é baixa. É o mesmo
que encaminha o chat, pontua o risco das aprovações e serve os agentes.

**Uso na camada de decisão da voz.** Numa única chamada de ~50–100 ms, um modelo de decisão escolhe
entre:

| Opção | Exemplo |
|---|---|
| `responder_ja` | "Que horas são em Tóquio?" → a camada rápida responde. |
| `ferramenta:<X>` (uma por ferramenta ativa, mais "nenhuma") | "Lê-me o último email da Ana" → `email.read`. |
| `escalar` | "Compara estes três contratos e diz-me qual tem mais risco" → modelo de raciocínio. |
| `pedir_confirmacao` | "Apaga a pasta Downloads" → confirmar antes de agir. |

A **confiança** (probabilidade calibrada) também regula:

- **Aprovação:** só se age sem perguntar com p ≥ 0,9 numa ação de baixo risco que esteja na lista de
  permitidas. Abaixo disso, ou se a ação for destrutiva, o Cortex pergunta sempre.
- **Barge-in:** quando o utilizador fala por cima do Cortex, o Decisor (ou o Smart Turn) classifica
  "interrupção a sério", "*backchannel*" ("hum-hum", "sim") ou "ruído/eco". Só se para a fala com
  p(interrupção) ≥ ~0,6; abaixo disso baixa-se o volume e continua-se a ouvir.
- **Escalar:** com p(`responder_ja`) < ~0,75, escala-se, se a privacidade o permitir.
- **Fim de turno:** em conjunto com o Smart Turn, para decidir se uma pausa é o fim do pedido.

Se não houver um Decisor local disponível, o recurso é o modelo rápido com gramática que força
`{"choice": "..."}`, usando as *logprobs* do primeiro token como probabilidade (o mesmo que o
relatório 05 propõe).

### 7.2 LLMs pequenos para a camada rápida (e Decisor de recurso)

O modelo de decisão escolhe; quem **fala** com pressa precisa de um LLM pequeno que gere pt-PT.

| Modelo | Parâm. | Licença | PT | Chamadas a funções | Data |
|---|---|---|---|---|---|
| **Google FunctionGemma** | 270M | Gemma terms | Não listado | BFCL Simple 61,6, Multiple 63,5, Parallel 39. **Feita para ser afinada** (Mobile Actions sobe de 58 % para 85 % depois da afinação) | dez. 2025 **[data não verificada]** |
| **Gemma 4 E2B / E4B** | ~2B / ~4B efetivos | **Apache-2.0** | 35+ línguas | Tool calls nativas, JSON; Tau2 E4B 42,2. Também aceita **áudio** (ASR) | 2026-04-02 (data do anúncio no blogue da Google; o relatório 05 dá março de 2026, a data dos repositórios no Hugging Face) |
| **Qwen3.5 0.8B / 2B / 4B** | densos | Apache-2.0 | Muito multilingue | Bom; os pequenos podem entrar em ciclos no modo *thinking* | 2026-03-02 (anúncio; os repositórios no Hugging Face são de 2026-02-27/28, a data usada no relatório 05) |
| Qwen3 0.6B / 1.7B / 4B | densos | Apache-2.0 | 119 línguas | Bom (estilo Hermes); o Qwen3-4B já existe no Cortex | 2025-04 |
| **Liquid AI LFM2.5-1.2B-Instruct** | 1,2B | LFM Open | PT não listado (o LFM2-1.2B-Tool listava) | BFCLv3 49,1 | 2026-01-20 |
| IBM Granite 4.0 Nano (350M / 1B) | 0,35–1,5B | Apache-2.0 | 12, incl. PT | BFCLv3 54,8 (1B) | 2025-10-28 |
| NVIDIA Nemotron 3 Nano 4B | 4B | OpenMDW-1.1 (API do Hugging Face, relatório 05; algumas fontes dizem NVIDIA Open Model) | Limitado | Tool calls, também assíncronas | 2026 |
| Phi-4-mini | 3,8B | MIT | Multilingue | Sim | 2025-02 |
| SmolLM3 | 3B | Apache-2.0 | Inclui PT | Sim | 2025-07 |
| xLAM-2 / Hammer 2.1 | 0,5–8B | Não comercial ou de investigação | Limitado | Topo do BFCL para o tamanho | 2025 |

**Recomendação (geração rápida e Decisor de recurso):**

- **Conversa rápida:** **Qwen3.5-2B**, em Q4 na GPU (~1,5 GB, estimativa) ou no CPU, com o
  *thinking* **desligado**. A alternativa é o **Gemma 4 E2B**. Dá uma frase curta em pt-PT em
  ~100–300 ms. Estes números são estimativas, não medições.
- **Decisão:** o **Decisor** (Laya, depois Kev-4B, depois Haiku 5.5). Só quando nenhum está
  disponível é que o próprio modelo rápido decide, com saída JSON restrita (`reply` / `tool` /
  `delegate`).
- **Experiência opcional:** **FunctionGemma 270M** afinada com exemplos do próprio Cortex (as
  ferramentas reais, em pt-PT). Corre em ~20–50 ms no CPU (estimativa). Precisa de dados de
  afinação: os registos de turnos do Cortex podem servir, com consentimento. Não substitui o
  Decisor por omissão.
- **Nuvem:** Haiku 5.5 (o perfil Rápido), para o primeiro token em ~200–400 ms.

---

## 8. Arquitetura proposta para o Cortex

### 8.1 Princípios (proposta nossa, inspirada no Skydive e no GPT-Live)

1. **O caminho do áudio nunca espera pela lógica.** A captura, a VAD, o STT, o TTS e a reprodução
   correm num laço próprio; uma ferramenta lenta não pode parar o áudio.
2. **Responder primeiro, pensar depois.** A camada rápida fala logo (confirmação, pergunta curta ou
   resposta simples); o raciocínio corre em paralelo e "volta à conversa" quando acaba.
3. **Pré-aquecer:** abrir a sessão do modelo grande e preencher o contexto quando o modo de voz começa,
   não quando o utilizador pergunta.
4. **Turnos derivados depois do facto:** transcrição especulativa para a UI, final para o histórico.
5. **O utilizador manda:** barge-in imediato, ver o que o agente está a fazer, confirmação antes de
   ações destrutivas (como faz o Skydive).

### 8.2 Diagrama de componentes

```mermaid
flowchart LR
    subgraph Webview["Webview (TypeScript)"]
        MIC[Captura de microfone<br/>AudioWorklet 16 kHz]
        UI[UI de voz<br/>orbe · estados · legenda ao vivo · cartões de ação]
        PLAY[Reprodução PCM em streaming<br/>com corte imediato]
    end
    subgraph Rust["Rust (src-tauri)"]
        direction TB
        subgraph L1["(a) Camada de fala — voice/session.rs"]
            VAD[Silero VAD]
            TURN[Smart Turn v3.2]
            STT[STT em streaming<br/>Nemotron 3.5 · Scribe Live · Whisper]
            TTS[TTS em streaming por frase<br/>Kokoro pt-PT · Azure · ElevenLabs]
            BARGE[Barge-in<br/>VAD + AEC + confirmação]
        end
        subgraph L2["(b) Conversa rápida — voice/fast.rs"]
            FAST["Modelo pequeno<br/>Qwen3.5-2B (alt. Gemma 4 E2B) / Haiku 5.5 na nuvem"]
        end
        subgraph L3["(c) Decisão — voice/router.rs"]
            ROUTER["Decisor (Laya · Kev-4B · Haiku 5.5)<br/>responder_ja · ferramenta X · escalar · pedir_confirmacao<br/>confiança → limiares"]
        end
        subgraph L4["(d) Raciocínio — motor de turno atual"]
            ENGINE["chat::turn::engine<br/>modelo grande, assíncrono, pré-aquecido"]
        end
        subgraph L5["(e) Ação"]
            TOOLS[Ferramentas · conectores MCP · subagentes · navegador]
        end
    end
    MIC -- "frames PCM (ipc::Channel)" --> VAD
    VAD --> TURN --> STT
    STT -- parciais --> UI
    STT -- final --> ROUTER
    ROUTER -- reply --> FAST
    ROUTER -- tool rápida --> TOOLS
    ROUTER -- delegate --> ENGINE
    FAST -- frases --> TTS
    ENGINE -- "ChatEvent Text/Tool*" --> UI
    ENGINE -- resumo falável --> FAST
    ENGINE --> TOOLS
    TOOLS -- "ToolStart/ToolEnd" --> UI
    TTS -- blocos de áudio --> PLAY
    BARGE -- parar --> PLAY
    BARGE -- cancelar --> FAST
    VAD --> BARGE
```

### 8.3 Sequência: pergunta que precisa de ferramenta e do modelo grande

```mermaid
sequenceDiagram
    autonumber
    participant U as Utilizador
    participant S as Camada de fala
    participant F as Conversa rápida
    participant D as Decisão
    participant R as Raciocínio (modelo grande)
    participant A as Ação (ferramentas)
    participant UI as UI
    U->>S: "Marca-me uma reunião com a Ana amanhã às 10 e vê se tenho conflitos"
    S-->>UI: estado "a ouvir" + legenda ao vivo (parciais do STT)
    S->>S: Silero: silêncio 250 ms → Smart Turn: "completo" (≈40 ms)
    S->>D: transcrição final (já quase toda pronta)
    D-->>D: modelo de decisão em ~50–100 ms: escalar + ferramenta calendário (p=0,86)
    D->>F: "confirma e diz o que vais fazer"
    F->>S: "Combinado, vou ver a tua agenda de amanhã."  (1.º token ~150 ms)
    S-->>U: 1.º áudio < 800 ms após o fim da fala
    D->>R: tarefa (contexto já pré-aquecido)
    S-->>UI: estado "a pensar"
    R->>A: calendar.list(amanhã)
    A-->>UI: cartão "A consultar o calendário…" (ToolStart)
    A-->>R: resultado: conflito às 10h
    R-->>F: resumo falável: "conflito às 10 com 'Revisão'"
    F->>S: "Às 10 tens a Revisão. Queres às 11?"
    S-->>U: fala
    U->>S: (interrompe) "Sim, às 11."
    S->>S: barge-in → para a reprodução (<100 ms)
    S->>D: "Sim, às 11."
    D->>A: calendar.create(11h)  (ação que pede confirmação na UI)
    A-->>UI: cartão "Reunião criada" (ToolEnd)
    F->>S: "Feito, ficou marcada para as 11."
```

### 8.4 Orçamento de latência (meta: <800 ms do fim da fala ao 1.º áudio)

| Etapa | Hoje | Meta | Como |
|---|---|---|---|
| Detetar o fim do turno | 1300 ms | **250–350 ms** | Silêncio curto (200–300 ms) no Silero + Smart Turn (10–65 ms). Se o Smart Turn disser "incompleto", esperar mais (até ~1,2 s). |
| STT final | 300–3000 ms | **50–150 ms** | Streaming: no fim só falta fechar o último bloco. |
| Decisão | — | **50–150 ms** | Modelo de decisão (uma passagem, sem geração; ver o [05](05-modelos-locais.md#4-modelos-de-decisão-decision-index)), ou um LLM pequeno com JSON curto como recurso. Pode arrancar **antes** de o turno ser confirmado (preemptive), sobre a parcial estável. |
| 1.º token da camada rápida | 1–10 s (modelo grande, turno inteiro) | **100–250 ms** | Modelo pequeno quente na GPU, ou Haiku 5.5 na nuvem com prompt em cache. |
| 1.º áudio do TTS | 500–4000 ms | **75–200 ms** | Síntese da **primeira frase** (ou das primeiras ~8 palavras) enquanto o resto é gerado. |
| Reprodução | 10–50 ms | **20–40 ms** | PCM em streaming por `ipc::Channel`, sem base64 nem `<audio>`. |
| **Total** | **≈ 3–15 s** | **≈ 550–800 ms** | Com preemptive generation, ~400–600 ms nos casos bons. |

Estes valores são estimativas a partir dos números publicados nas secções 4–7. Falta medi-los neste
PC (ver a instrumentação na [secção 9.3](#93-medição)).

### 8.5 Como a UI deve apresentar isto

Estados, em pt-PT, com cor e animação próprias no orbe:

| Estado | Texto | Orbe | Quando |
|---|---|---|---|
| `a-ouvir` | "A ouvir…" | Segue o nível do microfone | VAD com fala, ou à espera |
| `a-perceber` | "A perceber…" | Pulsação curta | Entre o fim da fala e a decisão (≤300 ms; normalmente nem se vê) |
| `a-falar` | "A falar · toca ou fala para interromper" | Segue o nível do TTS | Áudio a tocar |
| `a-pensar` | "A pensar…" (com o modelo: "Claude a analisar…") | Rotação lenta | Raciocínio em segundo plano; **pode coexistir** com `a-falar` |
| `a-agir` | "A agir: Calendário · consultar amanhã" | Anel de progresso | Entre `ToolStart` e `ToolEnd` |
| `a-confirmar` | "Confirmar: criar reunião às 11h? [Sim] [Não]" | Fixo | Ações destrutivas ou que enviam algo (aceita também "sim" e "não" ditos) |
| `em-pausa` | "Em pausa · toca para falar" | Apagado | Pausa manual |

Elementos:

- **Legenda ao vivo do utilizador:** as parciais do STT em streaming, com `renderLive` (já existe em
  `live.ts`): as palavras novas aparecem em *fade*; a versão final substitui a especulativa.
- **Legenda do Cortex:** o texto que está a ser dito, sincronizado frase a frase com o TTS.
- **Cartões de ação:** uma linha por ferramenta, com ícone, nome amigável e estado (a decorrer, feito,
  erro). Alimentados por `ToolPending`, `ToolStart` e `ToolEnd`, visíveis **enquanto** o Cortex fala.
  Clicar abre os detalhes, como no chat.
- **Indicador de camadas:** chips discretos, por exemplo "rápido · Qwen3.5-2B local" e "raciocínio ·
  modelo X", para o utilizador perceber quem está a responder e se algo saiu do PC.
- **Botão "Parar tudo"** (Esc duas vezes, como no Skydive): cancela a fala, o raciocínio e as
  ferramentas em curso.
- **Histórico:** no fim, a conversa fica no chat normal com os turnos derivados. O que foi dito pela
  camada rápida fica marcado como tal.

### 8.6 Predefinições para este PC

VRAM disponível: 4 GB (RTX 500 Ada). RAM: 30 GB. NPU: Intel AI Boost (experimental). As somas de VRAM
são estimativas.

| Predefinição | Fala (VAD + turno) | STT | Decisão + conversa rápida | Raciocínio | TTS | Privacidade | Notas |
|---|---|---|---|---|---|---|---|
| **Local (privado)** | Silero + Smart Turn (CPU) | Nemotron 3.5 streaming INT8, **GPU** (~0,8 GB) | Decisor Laya multilingue (CPU, ~0,5 GB) + Qwen3.5-2B Q4, **GPU** (~1,5–2 GB) | Hoje: Qwen3-4B / Qwen2.5-7B em candle no CPU (lento) ou Ollama. Depois do R5: o perfil Inteligente local (Gemma 4 26B-A4B, relatório 05) | kokoro_tts_eu_pt (CPU), Piper de recurso | Nada sai do PC | Cerca de 2,5–3 GB de VRAM. O raciocínio local é lento (vários segundos), mas a camada rápida esconde-o. |
| **Híbrido (recomendado)** | Silero + Smart Turn (CPU) | Nemotron 3.5 (GPU); Scribe v3 Live como alternativa | Decisor local (Laya, Kev-4B), com escalada para o Haiku 5.5 na nuvem quando a confiança é baixa + Qwen3.5-2B local, ou Haiku 5.5 na nuvem | Modelo grande na nuvem (o do chat), pré-aquecido | Azure pt-PT MAI-Voice Flash, ou ElevenLabs Flash com voz europeia; Kokoro pt-PT se estiver offline | O áudio fica no PC; só o texto sai | O melhor equilíbrio entre latência e qualidade em pt-PT. |
| **Nuvem (speech-to-speech)** | Do fornecedor | Do fornecedor | GPT-Live-1 ou Gemini 4 Live | O Cortex como backend (**client delegation**) com as suas ferramentas | Do fornecedor | Áudio na nuvem | O mais natural (full-duplex), mas o sotaque pt-PT não está garantido, custa por minuto e exige WebRTC. |
| **Mínimo (portátil a bateria)** | VAD atual (`vad.ts`) + Smart Turn | Whisper atual (candle, CPU) | Sem camada rápida, só confirmações fixas ("Um momento…") | O modelo do chat | Voz do sistema / Piper | — | Para quando a GPU está desligada. |

**Partilha da GPU com o chat.** O relatório 05 põe o perfil Rápido (Qwen3.5-4B, 2,7 GB) inteiro na
RTX de 4 GB. Isso não cabe ao mesmo tempo que o STT (~0,8 GB) e o Qwen3.5-2B da voz (~1,5–2 GB).
Enquanto o modo de voz está ativo, o Rápido do chat sai da GPU (passa para o CPU ou é
descarregado). Falta medir este cenário neste PC.

**NPU:** como passo posterior, pôr o STT (OpenVINO Nemotron ou Whisper) na NPU liberta a GPU para o
modelo rápido. Exige bindings OpenVINO e não está provado no 265H.

---

## 9. Plano de implementação no código

### 9.1 Fases

**Correspondência com o roteiro único**

| Fase deste relatório | Fase do roteiro único |
|---|---|
| 0. Rápidas: trocar o `tts-1` | R0 |
| 0. Rápidas: o resto (falar frase a frase, estados, pausa de 700 ms) | Início de R7 |
| 1. Fala em streaming | R7 |
| 2. Camada rápida + decisão | R7 (precisa do Decisor e do `llama-server` de R5) |
| 3. Raciocínio assíncrono + barge-in | R7 |
| 4. Opcional (GPT-Live-1, NPU, FunctionGemma) | Depois de R7; fora das nove fases |

| Fase | Objetivo | Ganho esperado |
|---|---|---|
| **0. Rápidas** | Trocar o TTS padrão `tts-1` (descontinuado); falar **frase a frase** com os `ChatEvent::Text` em vez de esperar pelo fim do turno; estados `a-agir` com `ToolStart`/`ToolEnd`; pausa padrão 1300 → ~700 ms. | 1.º áudio de ~10 s para ~2–4 s, sem modelos novos. |
| **1. Fala em streaming** | Captura com AudioWorklet → PCM por `tauri::ipc::Channel` → Rust; Silero + Smart Turn em Rust (`ort`); STT em streaming (Nemotron via `parakeet-rs`; Scribe v3 Live por WebSocket); TTS em streaming (endpoints `/stream` da ElevenLabs, Azure, Kokoro). | ~1–1,5 s. |
| **2. Camada rápida + decisão** | Modelo de decisão (`responder_ja` / `ferramenta:X` / `escalar` / `pedir_confirmacao`, com limiares de confiança); modelo pequeno local sempre quente; *fillers* e confirmações; preemptive generation sobre parciais estáveis. | **<800 ms.** |
| **3. Raciocínio assíncrono + barge-in** | Delegação no motor de turno, com resultados "dobrados" na conversa; barge-in por voz com AEC (PipeWire echo-cancel) e limiar adaptativo; cancelamento coordenado. | Conversa natural; interrupções. |
| **4. Opcional** | Predefinição GPT-Live-1 / Gemini 4 Live (client delegation); NPU; afinação da FunctionGemma com dados do Cortex. | Full-duplex na nuvem. |

### 9.2 Ficheiros e módulos

| Ficheiro | Alteração |
|---|---|
| `src-tauri/src/chat/multimedia/audio.rs` | Novo `speak_stream()`, que devolve um `Stream<Item = Bytes>` em PCM ou Opus (ElevenLabs `/v1/text-to-speech/{voice}/stream?output_format=pcm_24000`, Azure, Kokoro-FastAPI `stream=true`). Novo `transcribe_stream()` para STT incremental. Trocar o padrão `tts-1` por outro modelo e marcar os modelos descontinuados. Motores novos: `local-stream` (Nemotron) e `elevenlabs-live`. |
| `src-tauri/src/chat/commands/voice_commands.rs` | Novos comandos `voice_session_start(conversation_id, preset, on_event: Channel<VoiceEvent>)`, `voice_push_audio(session, pcm)` (ou um canal binário), `voice_interrupt`, `voice_stop`. Manter `chat_speak` e `chat_transcribe` para o ditado e o "ler em voz alta". |
| **novo** `src-tauri/src/voice/mod.rs` + `session.rs` | Sessão de voz: o laço de áudio (tokio task dedicada), VAD, turno, STT, TTS e barge-in. Emite `VoiceEvent { Partial, Final, State, Speaking{text}, Level, Action }`. **Nunca** espera por ferramentas. |
| **novo** `src-tauri/src/voice/vad.rs`, `turn.rs` | Silero VAD v6 e Smart Turn v3.2 via `ort` (ONNX Runtime). Nota: o Cortex usa candle; o `ort` acrescenta uma dependência nativa. A alternativa é portar o Silero para candle. |
| **novo** `src-tauri/src/voice/fast.rs`, `router.rs` | `router.rs`: chama o modelo de decisão (`decide(state, opções) -> {opção: p}`, a interface do relatório 05) e aplica os limiares de aprovação, barge-in e escalada. `fast.rs`: a camada rápida, com prompt de sistema curto em pt-PT, cancelável. Usa o endpoint OpenAI-compatível do `llama-server` incluído na app (relatório 05). |
| `src-tauri/src/chat/models/local_models.rs` | Entradas novas no catálogo: Nemotron 3.5 ASR Streaming (`Kind::Speech`, streaming), Qwen3.5-2B (`Kind::Chat`; Gemma 4 E2B como alternativa), FunctionGemma (opcional) e kokoro_tts_eu_pt (novo `Kind::Voice`). Os LLM e o Decisor correm no `llama-server` (Vulkan ou CUDA) do relatório 05; o candle fica só para o Whisper. O STT e o TTS usam o `ort` com o provider CUDA. |
| `src-tauri/src/chat/models/local_models/speech.rs` | Hoje é `Device::Cpu` fixo: permitir CUDA no Whisper; manter o modo `live`. |
| `src-tauri/src/chat/models/router.rs` | Manter as palavras-chave como recurso; acrescentar `route_with_model()` que usa a mesma camada de decisão do relatório 05 (também fora do modo de voz). |
| `src-tauri/src/chat/turn/engine/runner.rs`, `subagents.rs`, `deferred.rs` | Delegação: a voz chama o motor de turno como **tarefa de fundo** (reutilizando os subagentes e as tarefas diferidas que já existem), recebe `ChatEvent`s e, no fim, um "resumo falável" (prompt: 1–3 frases, sem markdown). Pré-aquecer o contexto no `voice_session_start`. |
| `src-tauri/src/chat/base/events.rs` | Opcional: `ChatEvent::SpokenSummary` ou um campo `voice: bool` para o motor saber que deve ser breve. |
| `src-tauri/src/chat/multimedia/media.rs` | `speakable()` passa a ter uma versão incremental (frase a frase, com abreviaturas e números em pt-PT). |
| `webview/pages/app/voice/voice.ts` | Reescrever como cliente da sessão Rust: estados `a-ouvir`, `a-pensar`, `a-agir`, `a-falar`, `a-confirmar`; cartões de ação; legenda dupla; Esc duas vezes para tudo. |
| `webview/pages/app/voice/dictation.ts` | `AudioWorklet` em vez de `ScriptProcessor` (o comentário no código fala da CSP: servir o worklet a partir de um ficheiro estático da app). Modo "frames para Rust". |
| `webview/pages/app/voice/audio.ts` | Reprodução PCM em streaming (`AudioBufferSourceNode` em fila, com corte imediato no barge-in). |
| `webview/pages/app/voice/live.ts` | Com STT em streaming deixa de ser preciso voltar a transcrever o áudio todo a cada 900 ms; fica para os motores em lote. |
| `webview/pages/app/settings/audio.ts` | Seletor de predefinição (Local, Híbrido, Nuvem, Mínimo), escolha da voz pt-PT, sensibilidade do barge-in, "mostrar que modelo responde". |
| `src-tauri/src/dictation.rs` | Pode passar a usar o STT em streaming para a legenda da pastilha. Sem outras mudanças. |

### 9.3 Medição

Registar com `Instant`, por turno: `speech_end`, `turn_confirmed`, `stt_final`, `route_decided`,
`fast_first_token`, `tts_first_chunk`, `playback_start`, `delegate_first_result`, `tool_start` e
`tool_end`. Mostrar p50 e p95 numa página de diagnóstico, como recomenda o guia "Voice agents" da
OpenAI (mudar um fator de cada vez e verificar que a taxa de sucesso não desce).

### 9.4 Riscos

- **AEC no Linux:** sem cancelamento de eco, o barge-in por voz dispara com a própria voz do Cortex.
  Mitigação: módulo echo-cancel do PipeWire (documentar), auscultadores, ou limiar alto mais Smart
  Turn enquanto fala.
- **VRAM de 4 GB:** o STT na GPU e o modelo rápido cabem à justa. Prever um *fallback* automático para
  o CPU.
- **pt-PT:** quase nenhum fornecedor garante o sotaque europeu. É preciso um conjunto de teste próprio
  (10–20 frases pt-PT com nomes, números e moradas) para comparar STT e TTS.
- **Dependências:** `ort` e `parakeet-rs` trazem bibliotecas nativas, o que tem impacto no Flatpak.
- **Custos na nuvem:** GPT-Live-1 a 0,05 USD/min mais o backend; Gemini 4 Live ainda em pré-visualização.

---

## 10. Fontes

Datas de publicação conforme indicadas pelas fontes. Páginas consultadas a 15 dez. 2026.

**Skydive e OpenAI GPT-Live**

- OpenAI, "Conheça o Skydive" (pt-PT), 14 dez. 2026: https://openai.com/pt-PT/index/meet-skydive/
- OpenAI, "Meet Skydive", 14 dez. 2026: https://openai.com/index/meet-skydive/
- OpenAI no X, anúncio do Skydive, 14 dez. 2026: https://x.com/OpenAI/status/2132557293476823050 e https://x.com/OpenAI/status/2132557295125139942
- CNBC, 14 dez. 2026: https://www.cnbc.com/2026/12/14/openai-rolls-out-skydive-lets-users-control-computer-by-talking-to-it.html
- MacRumors, 14 dez. 2026: https://www.macrumors.com/2026/12/14/openai-skydive-real-time-mac-control/
- Axios, 14 dez. 2026: https://www.axios.com/2026/12/14/openai-skydive-speech-computing
- Engadget, dez. 2026: https://www.engadget.com/2345641/chatgpt-can-now-use-your-computer-while-you-tell-it-what-to-do/
- Fast Company, dez. 2026: https://www.fastcompany.com/91658001/openai-skydive-ai-model-release
- Al Jazeera, 15 dez. 2026: https://www.aljazeera.com/economy/2026/12/15/openai-launches-ai-interface-for-controlling-computer-by-voice
- Techmeme, 14 dez. 2026: https://www.techmeme.com/261214/p44
- OpenAI, "Introducing GPT-Live", 8 jul. 2026: https://openai.com/index/introducing-gpt-live/
- OpenAI (engenharia), "continuous voice interaction with GPT-Live", 3 ago. 2026: https://openai.com/index/continuous-voice-interaction-with-gpt-live
- OpenAI, "Build more natural voice experiences with GPT-Live-1 in the API", 10 set. 2026: https://openai.com/index/introducing-gpt-live-1-in-the-api/
- OpenAI, guia "Voice agents": https://developers.openai.com/api/docs/guides/voice-agents
- MarkTechPost, 8 jul. 2026: https://www.marktechpost.com/2026/07/08/openai-releases-gpt-live-and-gpt-live-1-mini-full-duplex-voice-models-that-delegate-deeper-reasoning-to-gpt-5-5/
- The New Stack, "OpenAI's voice model doesn't think. That's the point.": https://thenewstack.io/voice-agent-latency-architectures/
- X-Live (arXiv 2612.14829), 9 dez. 2026: https://arxiv.org/abs/2612.14829
- OpenAI, "Advancing voice intelligence with new models in the API" (gpt-realtime-2, GPT-Transcribe; as fontes dão datas diferentes, mai. ou jul. 2026): https://openai.com/index/advancing-voice-intelligence-with-new-models-in-the-api/
- OpenAI, descontinuações: https://developers.openai.com/api/docs/deprecations
- Fórum OpenAI, gpt-realtime-2.1, 6 jul. 2026: https://community.openai.com/t/new-realtime-models-on-the-api-gpt-realtime-2-1-and-gpt-realtime-2-1-mini/1385896

**STT**

- Nemotron 3.5 ASR Streaming, 4 jun. 2026: https://huggingface.co/nvidia/nemotron-3.5-asr-streaming-0.6b
- MarkTechPost sobre o Nemotron 3.5, 6 jun. 2026: https://www.marktechpost.com/2026/06/06/nvidia-releases-nemotron-3-5-asr-a-600m-parameter-cache-aware-streaming-model-transcribing-40-language-locales-in-real-time/
- The Next Web, Nemotron 3.5 Transcribe, out. 2026: https://thenextweb.com/news/nvidia-nemotron-3-5-transcribe-granary-v2-open-speech
- OpenVINO do Nemotron 3.5: https://huggingface.co/FluidInference/Nemotron-3.5-ASR-Streaming-Multilingual-0.6b-ov
- Crates Rust: https://docs.rs/crate/parakeet-rs e https://docs.rs/crate/transcribe-rs
- Parakeet TDT 0.6B v3, 14 ago. 2025: https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3
- Canary 1B v2 (arXiv 2509.14128): https://arxiv.org/html/2509.14128v2
- Voxtral Mini 4B Realtime, 4 fev. 2026: https://huggingface.co/mistralai/Voxtral-Mini-4B-Realtime-2602 e https://mistral.ai/news/voxtral-transcribe-2
- Voxtral 3, guia de terceiros (fim de 2026): https://runaihome.com/blog/voxtral-3-local-ai-hardware-guide-2026/
- Qwen3-ASR, 29 jan. 2026: https://github.com/QwenLM/Qwen3-ASR
- Cohere Transcribe: https://docs.cohere.com/docs/transcribe
- IBM Granite Speech 4.1, 30 abr. 2026: https://www.ibm.com/granite/docs/models/speech
- Microsoft VibeVoice-ASR: https://huggingface.co/microsoft/VibeVoice-ASR-HF
- Moonshine v2, 12 fev. 2026: https://arxiv.org/abs/2602.12241
- Kyutai STT: https://kyutai.org/stt
- whisper.cpp: https://github.com/ggml-org/whisper.cpp/releases
- CAMÕES, benchmark de português europeu (2025): https://arxiv.org/abs/2508.19721
- ElevenLabs Realtime STT: https://elevenlabs.io/realtime-speech-to-text
- Deepgram Flux Multilingual, 29 abr. 2026: https://deepgram.com/blog/introducing-flux-multilingual
- AssemblyAI: https://www.assemblyai.com/docs/voice-agents/best-practices
- Google Chirp 3: https://docs.cloud.google.com/speech-to-text/docs/models/chirp-3
- Soniox: https://soniox.com/compare-stt/soniox-vs-speechmatics/portuguese
- Speechmatics: https://www.speechmatics.com/speech-to-text/portuguese
- OpenVINO 2026.0: https://phoronix.com/news/intel-openvino-2026.0-released

**TTS**

- Mistral Voxtral TTS, 23 mar. 2026: https://mistral.ai/news/voxtral-tts e https://huggingface.co/mistralai/Voxtral-4B-TTS-2603
- Chatterbox pt-PT: https://huggingface.co/ResembleAI/Chatterbox-Multilingual-pt-pt
- kokoro_tts_eu_pt: https://huggingface.co/logus2k/kokoro_tts_eu_pt
- Kokoro-82M: https://huggingface.co/hexgrad/Kokoro-82M
- Vozes Piper: https://huggingface.co/rhasspy/piper-voices
- Piper pt_PT-dii para o Speaches: https://huggingface.co/tigopt/piper-pt_PT-dii-medium
- Qwen3-TTS, jan. 2026: https://github.com/QwenLM/Qwen3-TTS e https://arxiv.org/html/2601.15621
- Kyutai Pocket TTS multilingue, 4 mai. 2026: https://kyutai.org/blog/2026-05-04-pocket-tts-multilingual/
- Kyutai TTS e Unmute, jul. 2025: https://kyutai.org/2025/07/03/tts-unmute-open-source.html
- Fish Audio S2 Pro: https://huggingface.co/fishaudio/s2-pro
- Azure, vozes TTS: https://learn.microsoft.com/en-us/azure/ai-services/speech-service/language-support?tabs=tts
- Gemini-TTS: https://docs.cloud.google.com/text-to-speech/docs/gemini-tts
- Chirp 3 HD: https://docs.cloud.google.com/text-to-speech/docs/chirp3-hd
- Amazon Polly, vozes: https://docs.aws.amazon.com/polly/latest/dg/available-voices.html
- Polly, streaming bidirecional (mar. 2026): https://aws.amazon.com/about-aws/whats-new/2026/03/amazon-polly-expands-TTS-new-voices-and-bidirectional-streaming
- ElevenLabs v4, 28 set. 2026: https://elevenlabs.io/blog/eleven-v4
- xAI, voz: https://docs.grok.com/developers/model-capabilities/audio/voice
- Cartesia, português: https://cartesia.ai/languages/portuguese
- Inworld, multilingue: https://docs.inworld.ai/tts/capabilities/multilingual
- Hume Octave 2: https://www.hume.ai/blog/octave-2-launch
- Artificial Analysis, Fun-Realtime-TTS, 3 jun. 2026: https://artificialanalysis.ai/articles/fun-realtime-tts-new-text-to-speech-model-topping-artificial-analysis-leaderboard

**Tempo real, frameworks, turno e VAD**

- Gemini 4 Live, 2 dez. 2026: https://blog.google/innovation-and-ai/models-and-research/gemini-models/gemini-4-live-gemini-4-live-translate/
- Gemini 3.8 Live, 15 set. 2026: https://blog.google/innovation-and-ai/technology/developers-tools/build-real-time-voice-applications-gemini-audio/
- Gemini Live API: https://aistudio.google.com/docs/live-api
- xAI Grok Voice Think Fast 2.0, 29 jul. 2026: https://x.ai/news/grok-voice-think-fast-2
- Amazon Nova 2 Sonic: https://aws.amazon.com/blogs/aws/introducing-amazon-nova-2-sonic-next-generation-speech-to-speech-model-for-conversational-ai e https://docs.aws.amazon.com/nova/latest/nova2-userguide/sonic-async-tools.md
- MiniCPM-o 4.5: https://huggingface.co/openbmb/MiniCPM-o-4_5
- PersonaPlex-7B: https://huggingface.co/nvidia/personaplex-7b-v1
- LFM2.5-Audio: https://huggingface.co/LiquidAI/LFM2.5-Audio-1.5B
- Ultravox v0.7: https://www.ultravox.ai/blog/introducing-ultravox-v0-7-the-world-s-smartest-speech-understanding-model
- Qwen3.5-Omni Realtime: https://www.alibabacloud.com/help/en/model-studio/qwen3-5-omni-flash-realtime
- Pipecat: https://github.com/pipecat-ai/pipecat/releases
- LiveKit, adaptive interruption handling, 19 mar. 2026: https://livekit.com/blog/adaptive-interruption-handling
- LiveKit turn detector: https://docs.livekit.io/agents/logic/turns/turn-detector
- Smart Turn: https://github.com/pipecat-ai/smart-turn
- Smart Turn v3.2, 7 jan. 2026: https://www.daily.co/blog/smart-turn-v3-2-handling-noisy-environments-and-short-responses/
- Silero VAD: https://github.com/snakers4/silero-vad/releases
- TEN VAD: https://github.com/TEN-framework/ten-vad
- Comparação de VADs, out. 2026: https://arxiv.org/pdf/2610.14607
- TEN Turn Detection: https://huggingface.co/TEN-framework/TEN_Turn_Detection
- openai-realtime-agents (padrão chat-supervisor): https://github.com/openai/openai-realtime-agents
- Talker–Reasoner (DeepMind, 2024): https://arxiv.org/abs/2410.08328
- SALMONN-duo, set. 2026: https://arxiv.org/abs/2609.34247
- VoiceAgentRAG, mar. 2026: https://arxiv.org/abs/2603.02206
- Ping-Ponder (SIGDIAL 2026): https://aclanthology.org/2026.sigdial-1.14.pdf

**Modelos de decisão**

- Artificial Analysis Decision Index (consultado a 16 dez. 2026): https://artificialanalysis.ai/evaluations/artificial-analysis-decision-index
- Detalhes, pontuações e opções locais: [05-modelos-locais.md](05-modelos-locais.md#4-modelos-de-decisão-decision-index)
- FunctionGemma: https://huggingface.co/google/functiongemma-270m-it e https://blog.google/technology/developers/functiongemma/
- Gemma 4, 2 abr. 2026: https://blog.google/innovation-and-ai/technology/developers-tools/gemma-4/
- Qwen3.5, modelos pequenos: https://artificialanalysis.ai/articles/qwen3-5-small-models
- LFM2.5-1.2B-Instruct, 20 jan. 2026: https://huggingface.co/LiquidAI/LFM2.5-1.2B-Instruct
- Granite 4.0 Nano: https://huggingface.co/blog/ibm-granite/granite-4-nano
- Nemotron 3 Nano 4B: https://huggingface.co/blog/nvidia/nemotron-3-nano-4b
