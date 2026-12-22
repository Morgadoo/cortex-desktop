# Execuções partilhadas: o que corre fora da janela, visto e comandado na app

**18 de dezembro de 2026** · Proposta, só documentação. Pedido do dono (18/12): o trabalho começado sem janela (o `cortex-desktop -p`, o chat no terminal, o modo de código sem janela, as rotinas, os subagentes e, talvez, o Claude Code, o Codex ou o Gemini CLI num terminal) deve aparecer **ao vivo** na app quando ela abre. Na app, a pessoa acompanha essas execuções, vê o que escrevem, dá indicações, responde às aprovações e para-as. Serve [`goal.md`](../goal.md) e o [plano](plano-de-implementacao.md) (pacotes **R6.24, R6.25 e R13.13–R13.18**). Encaixa em [`roadmap-agentes.md`](roadmap-agentes.md) (R13) e não toca em [`extensoes.md`](extensoes.md).

**Decisões que este documento respeita:**
- local e sem telemetria: nada sai do computador e nenhuma porta nova fica aberta;
- simples para uma pessoa normal e o resto nas opções avançadas (DECISOES §F);
- na dúvida, um valor por defeito e uma definição;
- uma ideia num só sítio: a lista "Atividade" (R6.18) continua a ser o único sítio de "o que está a correr";
- formatos congelados a partir da v1 (V1.2): um ficheiro novo leva `formatVersion`, e um formato novo entra no `data-format.json`.

---

## Resumo

1. **Hoje, nada do que corre fora da janela aparece ao vivo.** A app só sabe das execuções que ela própria corre, porque o estado de "a correr" (`ChatState`) vive na memória do processo. O chat no terminal deixa a conversa no histórico, mas a janela só a vê quando volta a ler a lista. O `-p` e o modo de código sem janela não deixam rasto nenhum. Há ainda uma falha: ao abrir, a app apaga as conversas temporárias, incluindo a de um `-p` que esteja a meio (§1.4).
2. **O desenho é um registo de execuções em ficheiros.** Cada execução tem uma pasta própria em `chat/live-runs/<id>/`, com três ficheiros:
   - `run.json`: o estado e um batimento a cada 5 s;
   - `events.jsonl`: só acrescenta, e leva os mesmos eventos que a janela já desenha;
   - `control.jsonl`: só acrescenta, e leva o que a app manda de volta (parar, dar indicações, aprovar).

   Cada ficheiro tem um só escritor, por isso não precisa de trancas. Fica selado com a chave de cifra quando a cifra está ligada. Não usa rede nem portas.
3. **A app lê o registo, mesmo que abra mais tarde.** Desenha as execuções de fora com o código que já tem (`live-turn.ts`) e mostra-as na Atividade com um ícone da origem. Responder a uma aprovação no terminal ou na app vale a primeira resposta, como já acontece hoje com o Telegram (R6.21).
4. **Agentes externos:**
   - os *hooks* do Claude Code dão acompanhamento **e** aprovações;
   - ler a transcrição (`~/.claude/projects`, `~/.codex/sessions`) dá só acompanhamento;
   - o ACP dá controlo total, mas o agente corre dentro do Cortex.

   Cada ferramenta é opcional, liga-se à parte e vem desligada.
5. **Antes da v1 cabe o primeiro passo, só de leitura:** R6.24 (o registo, M) e R6.25 (ver na app, S). Os dois só acrescentam: uma pasta nova e um formato novo à versão 1, sem mudar nenhum formato que já existe. O controlo vindo de fora (R13.13) e os agentes externos ficam para depois da v1, com revisão de segurança.

---

## 1. O que existe hoje, verificado no código (18/12, `master` 9aefef81)

### 1.1 Quem corre turnos, e onde

| Quem corre | Onde | O que fica | A app vê-o? |
|---|---|---|---|
| Turno na janela (chat, tarefa de código, agente) | processo da app, `TauriHost` (`turn/host.rs`) | a conversa; os eventos vão para `chat://event` (`base/events.rs::emit`) e ficam em `ChatState::record` para uma janela que abra a meio (`replay`) | Sim, ao vivo |
| Rotinas (tarefas agendadas) | o mesmo processo (`automation/tasks/scheduler.rs`), com a app na bandeja | a conversa, o `run-report` no armazém (`run_results.rs`), `tasks.json` com `last_status` | Sim, ao vivo; uma execução que ficou "running" quando a app fechou passa a falhada ao arrancar (`run_end.rs::close_interrupted`) |
| Subagentes do chat (trabalhadores) | dentro do turno que os lança (`turn/subagents.rs`), com `ChatEvent::Subagent` e `RunStatus` | o relatório no turno | Só se o turno for da janela |
| `cortex-desktop -p` | processo próprio, antes do Tauri (`app.rs::before_any_window`), `HeadlessHost` | **nada**: corre numa conversa temporária, apagada no fim (`headless.rs`); `--output-dir` escreve `export.json` só para quem pediu | Não |
| `cortex-desktop chat` (terminal) | processo próprio, `TerminalHost` (`terminal_chat.rs`) | a conversa no histórico; `/open` imprime a ligação | Só depois: a lista de conversas é lida ao arrancar e depois de um envio (`shell/main.ts`, `send.ts`), não há vigia de ficheiros |
| Modo de código sem janela (`-p --code`, ramo `feat/harness-bench`, R13.1) | processo próprio; worktree temporário e **uma pasta de dados descartável** (só os fornecedores são copiados); `--unattended-container` dentro de um contentor | `report.json` em `--output-dir` | Não |
| Avaliações (`cortex-desktop eval`) | processo próprio, cópias de ensaio em `cache/` | o resultado no terminal | Não |
| Agentes ACP e programas de agente (Claude Code, Codex, Gemini CLI) **como modelo de um chat** | processo da app, `external_turn.rs` com `models/acp.rs` e `models/agent_cli.rs` | a conversa; os pedidos de permissão ACP passam pelo cartão de aprovação | Sim, ao vivo |
| Claude Code ou Codex **num terminal da pessoa** | fora do Cortex | a transcrição deles; "Importar sessões" (`storage/coding_import.rs`) copia-a **uma vez**, a pedido | Só depois de importar, e não fica atualizada |

### 1.2 Como a janela sabe o que está a correr

- `ChatState` (`chat/state.rs`) guarda, em memória, as execuções a correr (`running`), as indicações em fila (`steer`), o que já foi transmitido (`record`/`replay`) e as perguntas abertas.
- A página recebe `chat://event` e mantém `state.live`. A Atividade (R6.18, `activity.ts`/`activity-model.ts`) junta aprovações, `live`, conversas, agentes, rotinas e tarefas de código em "Precisa de ti / A trabalhar / Terminado". A origem de cada linha é `RowSource = 'chat' | 'agent' | 'scheduled' | 'code'`.
- O distintivo dos Agentes (`agent-status.ts`) diz "A trabalhar" quando um chat do agente está em `live`.
- A barra da execução da R6.20 (onde corre, modelo, esforço, resultados) **ainda não está feita** (plano, 18/12). Cada linha da Atividade já diz onde corre e com que modelo.

Tudo isto vem de eventos do mesmo processo. Outro processo não tem como entrar aqui.

### 1.3 A API local

`integrations/api_server/` está desligada por defeito. Quando ligada, escuta só em `127.0.0.1:8484`, exige um *bearer token* guardado no porta-chaves (`api-server`) e não envia cabeçalhos CORS. Oferece:
- `/v1/models`, `/v1/chat/completions`, `/v1/messages`, `/v1/responses` e as rotas do Ollama;
- `GET /v1/tasks` e `POST /v1/tasks/{id}/run`, para correr uma rotina de fora;
- um servidor MCP em `/mcp`, com `search_libraries`, `ask`, `list_models`, `list_tasks` e `run_task`.

**Não há** nada para listar execuções, segui-las ou comandá-las. A API só existe quando a app está aberta e a pessoa a ligou.

### 1.4 Concorrência, instância única e cifra

- **Instância única.** O `tauri_plugin_single_instance` só apanha uma segunda *janela*. Os modos de linha de comando correm em `before_any_window` e saem antes de o Tauri arrancar. Por isso podem correr ao mesmo tempo a app e vários `-p` ou `chat` sobre a mesma pasta de dados. É isso que se quer, mas hoje acontece sem coordenação.
- **Trancas.** Não há nenhuma trava de ficheiros (`flock`, `fs2`) nem vigia de ficheiros (`notify`) no código. As escritas JSON são atómicas por ficheiro (`settings_file::write_json` escreve um `.tmp` e depois `rename`). Num ficheiro partilhado (`tasks.json`, a auditoria), ganha quem escrever por último.
- **Falha encontrada.** Ao arrancar, a app chama `store::purge_temporary` (`commands.rs::setup`), que apaga **todas** as conversas temporárias. Se a app abrir enquanto um `-p` corre, a conversa dele desaparece a meio, e o `-p` acaba sem resposta. A R6.24 corrige isto.
- **Cifra em repouso.** `unlock_at_start` corre antes dos modos de linha de comando, por isso o `-p` e o `chat` também selam e leem com a chave. O selo é de ficheiro inteiro (`at_rest::write`, `seal_for`, `open_bytes`). Um registo que só acrescenta tem de selar **cada linha** (§2.6). Sem a chave, a pasta fica trancada e `at_rest::write` recusa escrever.
- **Aprovações vindas de fora.** Já existe o modelo "a primeira resposta ganha": `base/remote_approval.rs` oferece cada cartão a um `Courier` (hoje, o Telegram), e `approval::settled` diz quem decidiu (`Who::Person | Clock | Messenger`). É a peça a reaproveitar.

---

## 2. Desenho: um registo de execuções

### 2.1 A ideia

Cada processo que corre um turno (o *executor*) escreve, enquanto corre, numa pasta própria do registo. A app lê essas pastas e mostra-as. O executor nunca depende da app: corre igual com a janela fechada, aberta ou fechada a meio. A app é **espectadora e comando**, não dona da execução.

O ponto de entrada é o `Host` (`turn/host.rs`). Todos os executores já passam por ele: `emit` para os eventos, `approve` para os cartões e `chat_state` para parar e dar indicações. Um decorador, o `RecordingHost<H: Host>`, envolve o anfitrião de cada executor. Escreve cada evento no registo e lê o controlo. Assim, nem o motor nem os executores precisam de mudar por dentro.

**API para o modo de código sem janela (feito na R6.24, 18/12).** O ramo `feat/harness-bench` ainda não está fundido, por isso o `headless_code.rs` não regista nada. Quando for fundido, regista-se com quatro linhas, em `chat/automation/live_runs/`:
- `recording_wanted(&args)` lê `--no-record` e `CORTEX_NO_RECORD`;
- `Recorder::start(pasta_verdadeira, Start { kind: Kind::Code, origin: Origin::Terminal, workspace: Some(Workspace { repo, branch, worktree, .. }), events: true, .. })` cria a execução (devolve `None` se a pasta estiver trancada);
- `RecordingHost::new(anfitrião, recorder.clone())` envolve o `HeadlessHost`;
- `recorder.finish(State::Done | Failed | Stopped, motivo, false)` fecha-a.

| Executor | Anfitrião hoje | No registo |
|---|---|---|
| Turno da janela | `TauriHost` | `run.json` sempre; `events.jsonl` só a partir da R13.17 (`attach`), porque a janela já o tem na memória |
| Rotina | `TauriHost` (com `ScheduledRuns`) | como o turno da janela, `origin: "routine"` |
| `-p` | `HeadlessHost` | `run.json` + `events.jsonl`; apagados no fim (§2.3) |
| `chat` (terminal) | `TerminalHost` | `run.json` + `events.jsonl` por turno; a conversa já fica no histórico |
| Código sem janela | `HeadlessHost` com pasta descartável | o registo vai para a pasta de dados **verdadeira** (só ele), com o repositório e o ramo; dentro de um contentor (`--unattended-container`) não há registo |
| Subagentes | dentro do turno | como eventos do turno que os lançou (`ChatEvent::Subagent`), não como execuções à parte |
| Avaliações e *benchmark* | `HeadlessHost` por caso | uma execução por caso com `origin: "terminal"` e `kind: "eval"`; os casos dentro de contentores (Harbor) ficam de fora, e o *script* no anfitrião pode registar-se mais tarde (§5) |
| Agentes externos | — | escritos pelo comando de *hook* ou pelo leitor de transcrições (§3) |

### 2.2 O que cada execução escreve

`chat/live-runs/<id>/run.json`, escrito de forma atómica (`.tmp` e depois `rename`) a cada mudança de estado e a cada batimento:

```json
{
  "formatVersion": 1,
  "id": "0193f2c1-…",
  "kind": "chat | code | headless | eval | routine | external",
  "origin": "app | terminal | routine | external",
  "tool": "cortex | claude-code | codex | gemini | acp:<nome>",
  "title": "Corrigir o teste do parser",
  "model": "anthropic/claude-haiku-5-5",
  "workspace": { "folder": "/home/…/app", "repo": "app", "branch": "cortex/fix-parser", "worktree": "/…" },
  "conversationId": "…",
  "state": "starting | running | waiting | done | failed | stopped",
  "step": { "n": 7, "label": "A correr os testes" },
  "waiting": { "requestId": "…", "tool": "bash__run" },
  "cost": { "usd": 0.012, "known": true },
  "tokens": { "input": 41200, "output": 1800, "cached": 30000 },
  "startedAt": "2026-12-18T10:02:11Z",
  "heartbeatAt": "2026-12-18T10:04:51Z",
  "endedAt": null,
  "pid": 41817,
  "pidStartedAt": "2026-12-18T10:02:10Z",
  "transcript": { "events": "events.jsonl", "conversation": "…", "external": null },
  "control": true
}
```

- `id` é um UUID v7, que se ordena pelo tempo. A pasta é criada com `create_dir`, que falha se já existir.
- `transcript` aponta para onde está a conversa: o registo de eventos, a conversa do Cortex, ou o ficheiro de transcrição do agente externo.
- `control: false` diz à app que não mostre botões: um agente externo só acompanhado, ou um executor sem leitor de controlo.
- `cost.known: false` quer dizer "Custo desconhecido", nunca $0 (R6.23).
- Se um limite interromper um turno da janela, o registo fica em `stopped`, mesmo que a resposta termine normalmente. A tarefa guarda em `lastRun.conversationId` a conversa dessa tentativa e em `lastRun.runId` o identificador do registo, quando existe. Ambos são opcionais. Depois de reiniciar, a Atividade mostra uma só linha em «Precisa de ti» quando os dois identificadores coincidem com os da tentativa interrompida na aplicação. Não usa o título para juntar linhas nem oculta outras tentativas ou execuções do terminal.

`events.jsonl`: uma linha por evento, `{"v":1,"seq":n,"at":"…","event":<ChatEvent>}`. O `ChatEvent` é exatamente o que vai em `chat://event`, por isso a página desenha-o sem código novo. Os pedaços de texto juntam-se a cada 200 ms, para não escrever no disco a cada *token*. O registo tem um teto de 20 MB: passado esse tamanho, deixa de guardar os pedaços de texto e guarda só os passos e o fim.

### 2.3 Quanto tempo fica

- **Execução a correr:** fica enquanto o batimento estiver fresco.
- **Execução terminada:** o executor escreve `state` e `endedAt`. A pasta fica 24 horas, para a Atividade mostrar "Terminado", e depois a app apaga-a ao arrancar ou a cada hora. O registo duradouro continua a ser o que já é: a conversa, o `run-report` ou o `export.json`/`report.json`.
- **`-p`:** a promessa "nada é guardado" mantém-se. No fim, o executor apaga o `events.jsonl` e deixa só o `run.json` resumido (título cortado a 60 caracteres, modelo, custo, como acabou) durante as mesmas 24 horas. `--no-record` (ou `CORTEX_NO_RECORD=1`, para *scripts*) não regista nada. Fica uma linha no `--help`.

### 2.4 Como a app acompanha: ficheiros, *socket* ou a API

| | Ficheiros que só acrescentam (escolhido) | *Socket* local (Unix / *named pipe*) | Publicação na API local |
|---|---|---|---|
| A app abre depois de a execução começar | Vê tudo desde o início | Só o que vier depois, a não ser que o executor guarde | Igual ao *socket* |
| App fechada | O executor escreve na mesma | O executor tem de guardar ou perder | A API não existe |
| Falha a meio | O que foi escrito fica | Perde-se | Perde-se |
| Plataformas | Iguais nas três | Dois códigos (Unix e Windows) | Igual |
| Rede e portas | Nenhuma | Nenhuma | TCP local, desligada por defeito, com *token* |
| Atraso | 0,3–1 s ao sondar | Imediato | Imediato |
| Código novo | Pequeno; sem dependência nova | Médio | Médio, e preso à API |

**Escolha:** os ficheiros são a verdade, porque a app tem de ler a história de qualquer forma. O leitor fica no lado Rust da app (`chat/automation/live_runs.rs`). Funciona assim:

- sonda a pasta a cada 1 s quando há execuções vivas ou a Atividade está aberta, e a cada 5 s no resto do tempo (só um `read_dir`);
- lê cada `events.jsonl` a partir do ponto onde ficou;
- emite os eventos em `chat://event`, com a conversa `run:<id>`, e a lista em `chat://live-runs`.

Uma janela que abre a meio lê o registo desde o início, como o `ChatState::replay` faz hoje para os turnos dela.

Um "toque de campainha" (o executor avisa a app por *socket* de que há linhas novas) só se acrescenta se a medição mostrar que 1 s é lento. Não entra nos primeiros pacotes. Também não se usa o crate `notify`, que traria uma dependência e três implementações de vigia, quando sondar uma pasta pequena custa quase nada (orçamento T3: medir o CPU da app parada com 0 e com 5 execuções).

### 2.5 Como a app manda de volta: parar, dar indicações, aprovar

`chat/live-runs/<id>/control.jsonl` tem **um só escritor**: a app, que por ser instância única nunca tem duas cópias a escrever. Cada linha é escrita com uma só chamada `write`, em modo `O_APPEND`:

```json
{"v":1,"seq":3,"at":"…","kind":"stop"}
{"v":1,"seq":4,"at":"…","kind":"steer","text":"Usa o parser novo, não o antigo."}
{"v":1,"seq":5,"at":"…","kind":"queue","text":"Depois disto, corre o lint."}
{"v":1,"seq":6,"at":"…","kind":"approve","requestId":"8f1c…","always":false}
{"v":1,"seq":7,"at":"…","kind":"deny","requestId":"8f1c…"}
```

O executor verifica o tamanho do ficheiro a cada 300 ms e aplica o que é novo:

| Linha | O que faz | Peça que já existe |
|---|---|---|
| `stop` | Para o turno | `ChatState::cancel` |
| `steer` | Junta a indicação ao próximo passo | `ChatState::steer` |
| `queue` | Mensagem seguinte (no `chat`, entra como se fosse escrita no terminal; no `-p`, recusada) | — |
| `approve`/`deny` | Responde ao cartão `requestId` | `remote_approval` |

O executor confirma cada linha no `events.jsonl` (`control_applied` ou `control_refused`, com o motivo), para a app saber que foi aplicada.

**Aprovações: a primeira resposta ganha.**
1. O `RecordingHost::approve` escreve `state: "waiting"` com o `requestId` (128 bits aleatórios) e um evento `approval_requested`. O evento leva o mesmo `Why` que o cartão da janela mostra.
2. Espera pela primeira de três respostas:
   - a do terminal, se o processo tem um terminal interativo (`[s/N]` no `stderr`);
   - uma linha `approve`/`deny` com esse `requestId`;
   - o fim do prazo, que dá **recusa**, como hoje.
3. Na prática, é um `Courier` do registo, ao lado do Telegram. O `Remote::settle` já garante que só há uma decisão.
4. A auditoria diz quem decidiu: `Who` ganha `App` e `Terminal`.
5. O outro lado vê "Decidido na app" ou "Decidido no terminal" e fecha o cartão.

O `-p` continua sem perguntar por defeito: corre sem ninguém e recusa. A opção nova `--ask` faz com que espere por uma resposta do terminal ou da app até `--ask-wait` segundos (por defeito 15 min, como `APPROVAL_WAIT`). O que "pergunta sempre" (enviar, apagar, pagar) continua a perguntar sempre, venha de onde vier.

### 2.6 Trancas, cifra e batimento

- **Sem trancas.** Cada ficheiro tem um só escritor: o executor escreve `run.json` e `events.jsonl`, e a app escreve `control.jsonl`. O `run.json` é atómico pelo `rename`, e as linhas são escritas inteiras de cada vez. Quem lê ignora uma última linha incompleta e volta a ela na sondagem seguinte.
- **O executor não fala com a app aberta.** Uma execução não deve morrer quando a janela fecha, e a app pode nem estar aberta. A instância única só passa `argv` a uma janela. A ligação é sempre pelo registo.
- **A correção da §1.4.** `purge_temporary` passa a saltar uma conversa temporária quando há no registo uma execução viva com essa conversa (batimento fresco).
- **Ficheiros partilhados** (`tasks.json`, a auditoria): ficam como estão. O registo não os escreve, e os executores de fora só escrevem a conversa deles. É um risco conhecido, fora deste desenho, e fica anotado.
- **Cifra.** A pasta fica debaixo de `chat/`, por isso a cifra cobre-a quando o interruptor está ligado. Com a cifra ligada:
  - `run.json` é selado inteiro;
  - cada linha de `events.jsonl` e `control.jsonl` é `base64(seal(json))`, com o mesmo `MAGIC` e a mesma chave, através de uma função nova `at_rest::seal_line`/`open_line` em `cortex-store`.

  Com a cifra desligada, as linhas são JSON simples, como as conversas. Se a pasta estiver **trancada** (o porta-chaves não deu a chave), o executor não regista, diz porquê numa linha do `stderr` e corre na mesma.
- **Batimento e execuções paradas.** `heartbeatAt` é renovado a cada 5 s. A app:
  - mostra "Sem sinal há 20 s" quando o batimento passa dos 20 s;
  - marca a execução **Interrompida** quando o `pid` já não existe, ou existe com outro `pidStartedAt` (um PID reutilizado), e nesse caso escreve o fim por ele;
  - nunca mata o processo;
  - num `run.json` de outra máquina (uma pasta sincronizada), não confia no `pid`: só o batimento conta, com 60 s.

### 2.7 Segurança

- **Só o mesmo utilizador.** A pasta é criada com `0700` e os ficheiros com `0600` no Unix. No Windows e no macOS, a pasta de dados já é do perfil da pessoa.
- **Sem rede.** Nenhuma porta nova, nenhum pedido. `check-network.py` não ganha nenhuma linha.
- **O `control.jsonl` é um canal de comandos.** Um processo do mesmo utilizador consegue escrever nele, mas esse processo já consegue mudar as definições e os ficheiros da app: a fronteira de confiança é a mesma de hoje. Mesmo assim:
  - uma aprovação precisa do `requestId`, que só está no registo, e esse registo fica selado quando a cifra está ligada;
  - uma linha com um `requestId` que não está à espera, ou com `seq` repetido, é ignorada e fica registada;
  - "Permitir sempre" vindo do controlo só vale para a execução, nunca para as definições.
- **Chats confidenciais.** O evento `approval_requested` de um chat confidencial não leva os argumentos, como as mensagens do Telegram (`remote_approval::Card`).
- **API local e *token*.** O registo não precisa da API. Quando um agente externo usar um *hook* HTTP (§3), recebe um *token* próprio, só com acesso a `POST /v1/runs/hook/*`. É revogável à parte e não é o *token* dos modelos.

---

## 3. Agentes externos num terminal (Claude Code, Codex e outros)

Princípio: cada ferramenta é **opcional, ligada à parte e desligada por defeito**, nas opções avançadas. Nada é enviado para fora: os *hooks* e os leitores correm neste computador e escrevem no registo local. O Cortex nunca muda as definições de outra ferramenta sem mostrar a diferença e pedir; desligar repõe-nas.

| Via | O que dá | Controlo | Custo e risco |
|---|---|---|---|
| **Hooks do Claude Code** (definições do utilizador, `~/.claude/settings.json`) | Início e fim da sessão, pedidos, cada ferramenta (antes e depois), subagentes (`SubagentStart`/`SubagentStop`), avisos (`Notification`), fim de cada vez (`Stop`). Cada evento traz `session_id` e `transcript_path` | **Aprovações:** o `PermissionRequest` responde `allow`/`deny` (e `interrupt: true` para o Claude). **Indicações:** o `Stop` pode impedir o fim e dar um motivo para continuar; o `UserPromptSubmit` pode juntar contexto. **Parar:** não há *hook* que acabe a sessão; o máximo é uma recusa com `interrupt` | Cada *hook* de comando arranca um processo. Usa-se pouco: `SessionStart`, `UserPromptSubmit`, `PermissionRequest`, `PostToolUse` (sem esperar), `Notification`, `Stop`, `SessionEnd`. Há também *hooks* HTTP (POST com o JSON do evento) |
| **Ler a transcrição** (`~/.claude/projects/<projeto>/<sessão>.jsonl`, `~/.codex/sessions/**/rollout-*.jsonl`) | O que foi dito e cada passo, com o leitor do `coding_import.rs` a ler aos bocados a partir de onde ficou | **Nenhum**: só acompanhamento | Sem configuração. O formato é interno e pode mudar entre versões. A documentação diz que o ficheiro "pode atrasar-se" em relação à sessão. Mostra-se só a sessão mudada nos últimos 10 min |
| **ACP, com o Cortex como cliente** (`models/acp.rs`) | Tudo | **Total**: os pedidos de permissão chegam ao cartão do Cortex, e parar fecha o processo | O agente corre dentro do Cortex (num chat, ou no terminal pela R13.18), não no terminal da pessoa |
| Codex `notify` e Gemini CLI | O Codex chama um programa no fim de cada vez; o Gemini CLI fica por verificar | Nenhum | A confirmar quando o pacote começar; até lá, só a transcrição |

**Como se liga o Claude Code** (R13.15). Em Ligações → Agentes de código → Claude Code, avançado, o botão "Ver as sessões do terminal na app":
1. mostra os *hooks* que vai juntar a `~/.claude/settings.json` e pede para continuar;
2. guarda uma cópia do ficheiro;
3. junta os *hooks*.

Cada *hook* é de comando: `cortex-desktop hook claude-code <evento>` lê o JSON do evento no `stdin` e escreve no registo. Não precisa da API nem de *token*, e funciona com a app fechada. Se a API estiver ligada, a pessoa pode escolher *hooks* HTTP, que são mais rápidos: a definição avançada "Hooks por HTTP (mais rápido, precisa da API local)". O arranque de um `cortex-desktop hook` tem de ser medido antes, com o alvo de menos de 50 ms sem abrir o porta-chaves. Se não chegar lá, o comando passa a ser um binário pequeno à parte.

**Aprovações do Claude Code na app.** O *hook* `PermissionRequest`:
- se a app está aberta (o ficheiro `chat/live-runs/.app`, com um batimento, existe), escreve o pedido no registo e espera até 60 s por uma linha de controlo;
- se a app está fechada, ou o prazo passa, devolve "sem decisão", e o Claude Code pergunta no próprio terminal.

Aqui "a primeira resposta ganha" só vale em parte: enquanto o *hook* espera, o terminal não pergunta. A app avisa disto no cartão ("O Claude Code está à espera da tua resposta aqui; no terminal só depois de 60 s").

**Quando usar cada uma:**

| Queres | Via |
|---|---|
| Só ver o que corre | A transcrição (sem configuração) |
| Ver e aprovar a partir da app | Os *hooks* |
| Comandar tudo | Correr o agente pelo Cortex (ACP) |

---

## 4. A experiência: uma pessoa normal e quem quer mais

**Uma pessoa normal não aprende nada de novo.** Não corre nada fora da janela, por isso não aparece nada de novo. Quando corre (uma rotina, por exemplo), já aparece hoje. O que muda é só para quem usa o terminal:

- **Um sítio para "A correr": a Atividade, como hoje.** As execuções de fora entram no grupo "A trabalhar" com um ícone de origem:

  | Origem | Ícone | Texto |
  |---|---|---|
  | Janela | balão | "Na app" |
  | Terminal | `terminal-window` | "No terminal" |
  | Rotina | relógio | — |
  | Agente externo | o do agente | "Claude Code" |

  O `RowSource` ganha `'terminal' | 'external'`, e o `RowPlace` diz o repositório e o ramo.
- **O distintivo dos Agentes e o Hoje.** O distintivo conta também as execuções de fora. O Hoje ganha uma tira "A correr agora", que só aparece com pelo menos uma execução e leva à Atividade.
- **Abrir uma execução** mostra-a ao vivo, só de leitura, com o desenho normal das conversas (`live-turn.ts` sobre `run:<id>`).
  - Em cima fica a barra da execução da R6.20: onde corre, origem, modelo, há quanto tempo e custo.
  - Os botões são **Parar**, **Escrever ao agente** (indicação) e o cartão de aprovação no sítio dele.
  - Uma execução só acompanhada (`control: false`) não mostra botões e diz porquê: "Só acompanhamento: o Claude Code não aceita comandos de fora".
- **Definições, opções avançadas:**

  | Definição | Valor por defeito | Porquê |
  |---|---|---|
  | "Mostrar execuções de fora da app" | **Ligado** | Quem nunca usa o terminal não vê nada; quem usa vê-as onde as espera |
  | Uma por agente externo: "Ver as sessões do Claude Code / Codex na app" | Desligado | Ler ficheiros de outra ferramenta só com o consentimento da pessoa |
  | "Responder às aprovações de fora na app" | Ligado | Desligado, o terminal é o único a decidir |
- **Avisos.** Quando uma execução de fora fica "à espera", a app mostra uma notificação do sistema ("O teu pedido no terminal precisa da tua aprovação"), uma vez por cartão, com o texto do `tell_paused` (R6.19). Com a app fechada, quem pergunta é o terminal. O Telegram (R6.21) pode receber estes cartões mais tarde, pelo mesmo `Courier`.

---

## 5. Melhorar a ideia

Ordenado por valor a dividir pelo esforço:

| # | Ideia | Valor | Esforço | Pacote |
|---|---|---|---|---|
| 1 | **Responder às aprovações de fora na app**, com aviso: o terminal deixa de bloquear quando a pessoa não está a olhar para ele | Alto | M | R13.13 |
| 2 | **Passar do terminal para a app** ("Continuar na app"). O chat do terminal ganha `/app`: abre a conversa na janela (a ligação de `/open` já existe) e o terminal sai. Uma execução de código sem janela parada ou terminada com `--keep` passa a ser uma tarefa de código da app sobre o worktree que ficou, e não se perde nada | Alto | S | R13.14 |
| 3 | **Claude Code com *hooks***: acompanhar e aprovar as sessões da pessoa na app | Alto (quem programa) | M | R13.15 |
| 4 | **Linha do tempo única.** A Atividade mostra também as execuções de fora que acabaram nas últimas 24 h, e uma execução abre na conversa que ficou. Não é um sítio novo: é a Atividade com mais linhas | Médio | S (vem com a R6.25) | R6.25 |
| 5 | **Ler as transcrições** do Claude Code e do Codex, sem configuração e só para ver | Médio | S | R13.16 |
| 6 | **Correr um agente ACP pelo Cortex no terminal**, com `cortex-desktop code --agent acp/<nome>`: o agente corre no terminal, com controlo total pela app | Médio | M | R13.18 |
| 7 | **`cortex-desktop attach <id>`**, o caso simétrico: seguir no terminal uma execução começada na app, dar indicações e aprovar. Pede que os turnos da janela também escrevam o `events.jsonl` | Médio-baixo | S | R13.17 |
| 8 | **A app como comando de uma execução noutra máquina** (o servidor da própria pessoa, nível 2 de `roadmap-agentes` §3.12): o mesmo registo, servido por um canal cifrado | Alto, mais tarde | L | Sem pacote: espera pelo servidor (decisão de 17/12) |

O desenho já deixa a porta aberta à ideia 8: o formato do registo não sabe de onde vem, e um servidor pode servir as mesmas três peças (`run.json`, eventos e controlo) por um canal autenticado. Não se propõe nada disto agora.

---

## 6. Pacotes

Tamanhos do plano: S ≤ 2 dias, M ≤ 1 semana, L ≤ 2 semanas.

| ID · nome | Entrega | Dep. | Tam. | Verificação |
|---|---|---|---|---|
| **R6.24** `live-runs-registry` | Formato `liveRuns` (versão 1) no `data-format.json` e em `data-formats.md`; `chat/automation/live_runs.rs` com `RecordingHost`, `run.json` atómico com `formatVersion`, `events.jsonl` com `v` por linha e selado linha a linha (`at_rest::seal_line`), batimento, limpeza das 24 h, `--no-record`. Escritores: `-p`, `chat` e o código sem janela (para a pasta verdadeira); o turno da janela e as rotinas escrevem só `run.json`. Correção do `purge_temporary` | — (o código sem janela depois de o `harness-bench` ser fundido) | M | Testes: dois processos na mesma pasta (um `-p` real e um leitor), linha incompleta ignorada, PID reutilizado dá "Interrompida", pasta trancada não regista e o `-p` corre, a app a abrir não apaga a conversa de um `-p` vivo; `check-network` sem mudanças |
| **R6.25** `live-runs-view` | Leitor na app (sondagem de 1 s / 5 s) e eventos em `chat://event` com `run:<id>` e em `chat://live-runs`; linhas na Atividade com origem; o distintivo dos Agentes conta as execuções de fora; a tira "A correr agora" no Hoje; uma execução aberta ao vivo, só de leitura; definição "Mostrar execuções de fora da app"; as que acabaram nas últimas 24 h em "Terminado" | R6.24, R6.18 (a barra da R6.20 se já existir) | S | Captura com um `-p` e um `chat` a correr ao lado de um chat da app, em claro e escuro, em pt e noutra língua; CPU da app parada medido com 0 e 5 execuções (T3) |
| **R13.13** `live-runs-control` | `control.jsonl`; parar, indicação, fila; aprovações com "a primeira resposta ganha" (`Courier` do registo, `Who::App`/`Terminal`); `-p --ask`/`--ask-wait`; aviso do sistema; definição "Responder às aprovações de fora na app" | R6.25, R6.21 | M | Testes: aprovação no terminal e na app ao mesmo tempo dá uma só decisão; `requestId` desconhecido ignorado; "Permitir sempre" não muda as definições; o que "pergunta sempre" pergunta; revisão de segurança (T4) |
| **R13.14** `run-handoff` | `/app` no chat do terminal; "Continuar na app" para uma execução de código sem janela com `--keep` (o worktree passa a tarefa de código) | R6.25 | S | Um chat do terminal continua na janela sem perder mensagens; uma execução `--keep` abre como tarefa com o diff |
| **R13.15** `external-claude-code-hooks` | `cortex-desktop hook claude-code`; ligar e desligar com diferença, cópia e reposição de `~/.claude/settings.json`; acompanhar e aprovar pelo `PermissionRequest`; opção de *hooks* HTTP com *token* próprio | R13.13 | M | Sessão real do Claude Code vista na app e uma aprovação respondida na app; desligar repõe o ficheiro byte a byte; arranque do comando medido (< 50 ms ou binário à parte); revisão de segurança |
| **R13.16** `external-transcript-watch` | Leitor das transcrições do Claude Code e do Codex aos bocados, ligado ferramenta a ferramenta, só acompanhamento | R6.25 | S | Uma sessão a correr aparece em menos de 5 s; desligado, nenhum ficheiro de outra ferramenta é aberto (teste) |
| **R13.17** `cortex-attach` | Os turnos da janela escrevem `events.jsonl`; `cortex-desktop attach <id>` segue, dá indicações e aprova | R13.13 | S | Um turno da app seguido e aprovado no terminal; custo de escrita medido num turno longo |
| **R13.18** `acp-in-terminal` | `cortex-desktop code --agent acp/<nome>`: um agente ACP no terminal, com o registo e o controlo | R13.13, R6.14 | M | Um agente ACP de teste no terminal, parado e aprovado a partir da app |

**Soma:** 4 S + 4 M = 16–28 dias (3,2–5,6 semanas). As 5 primeiras, por ordem: **R6.24 (M) → R6.25 (S) → R13.13 (M) → R13.14 (S) → R13.15 (M)**.

**O que pode entrar antes da v1, e o que tem de esperar.**
- **Pode entrar, em segurança:** R6.24 e R6.25.
  - Só acrescentam: uma pasta nova e um formato novo que nasce na versão 1. Nenhum formato existente muda, e o envelope de artefactos fica igual.
  - A app só lê, por isso nada de fora pode aprovar, parar nem escrever.
  - Há uma vantagem em pôr o formato **antes** da v1: o `data-format.json` recusa uma chave desconhecida. Um formato acrescentado depois da v1 faria com que uma app v1.0 recusasse uma pasta já aberta por uma versão mais nova (o que é correto, mas evita-se). Acrescentado agora, a v1 já o conhece.
  - A correção do `purge_temporary` é uma falha real e vale por si.
- **Espera pela v1:** R13.13–R13.18. O controlo deixa que algo fora da janela responda a cartões, e isso pede a revisão de segurança (T4). Os agentes externos mexem em ficheiros de outras ferramentas. E nada disto está no âmbito de [`versao-pessoal-1.md`](versao-pessoal-1.md).
- **Formato.** `run.json` leva `formatVersion: 1`, e as linhas de `events.jsonl` e `control.jsonl` levam `v: 1`, como os registos de páginas lidas. A linha de `data-formats.md` é: `liveRuns` | `chat/live-runs/` | `automation/live_runs.rs` | 1 | `run.json`: `formatVersion` (1); `events.jsonl`, `control.jsonl`: `v` por linha (1). Depois da v1, uma mudança aqui é um passo de migração normal (V1.2). Como o conteúdo é efémero, esse passo pode ser "apagar a pasta".

---

## 7. Perguntas ao dono

| # | Pergunta | Valor por defeito enquanto não responde |
|---|---|---|
| Q-L1 | R6.24 e R6.25 (só leitura) entram antes da v1? | Sim, se não atrasarem a V1.4; senão, logo a seguir |
| Q-L2 | O `-p` aparece na app por defeito (com `--no-record` para quem não quer)? | Sim, e o registo é apagado 24 h depois de acabar |
| Q-L3 | O Cortex pode, a pedido, escrever *hooks* nas definições do Claude Code da pessoa? | Sim, só nas opções avançadas, com a diferença mostrada e reposição ao desligar |

## Fontes

- **Código** (`master` 9aefef81):
  - `src-tauri/src/app.rs`;
  - `chat/cli/{headless,terminal_chat,config_cli}.rs`;
  - `chat/turn/{host,headless_host,external_turn,subagents}.rs`;
  - `chat/state.rs`;
  - `chat/base/{events,approval,remote_approval,scheduled_runs}.rs`;
  - `chat/automation/{run_results.rs,tasks/run_end.rs,tasks/scheduler.rs}`;
  - `chat/storage/{at_rest,coding_import}.rs`;
  - `chat/integrations/api_server/{mod,mcp}.rs`;
  - `chat/models/{acp,agent_cli,agent_process}.rs`;
  - `crates/cortex-store/src/{at_rest,store,backup,settings_file}.rs`;
  - `webview/pages/app/pages/{activity,activity-model,agent-status}.ts`;
  - `webview/pages/app/shell/main.ts`.
- **Ramo `feat/harness-bench`:** `chat/cli/headless_code.rs` (commit e77d467d) e `e2e/harness-bench/`.
- **Documentação:**
  - Claude Code, *hooks*: https://code.claude.com/docs/en/hooks e https://code.claude.com/docs/en/hooks-guide;
  - Claude Code, sessões e transcrições: https://code.claude.com/docs/en/sessions.
- `docs/data-formats.md` (V1.2), `docs/roadmap-agentes.md`, `docs/extensoes.md`, `DECISOES.md` §F.
