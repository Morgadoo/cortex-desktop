# Extensões: o Cortex alargado pela própria pessoa, em segurança

**18 de dezembro de 2026** · Proposta de desenho, só documentação. Serve [`goal.md`](../goal.md) e o [plano](plano-de-implementacao.md) (pacotes **X0–X10**). Entra **depois da [versão pessoal 1](versao-pessoal-1.md)** e depois dos widgets W1 e W2. Nada disto bloqueia a v1 (secção 12).

**O pedido do dono (18/12):** a caixa de areia WASM deve ser a forma de alargar o Cortex com o que ele não traz de origem. Uma pessoa quase consegue fazer a sua própria extensão, plugin ou add-on, em segurança.

**O princípio que decide as dúvidas (DECISOES §F):** simples para uma pessoa normal; o resto nas opções avançadas. Aqui isso quer dizer: uma pessoa normal **pede** uma extensão ao assistente e instala-a com um cartão; escrever código à mão é para quem quer.

---

## Resumo

1. **Uma extensão é um pacote assinado com um manifesto**, que junta algumas destas peças: ferramentas WASM, um widget de resposta, um pequeno painel, armazenamento próprio, gatilhos (pelas rotinas), definições e as capacidades que declara. Tudo corre na caixa de areia que já existe (`cortex-sandbox`, wasmtime 50).
2. **Não é um 12.º mecanismo.** As script tools de hoje passam a ser extensões de uma só ferramenta. Fica um formato para o que a pessoa ou o assistente escrevem; o MCP fica para servidores de fora. É a forma concreta da R8.10 `unify-tool-mechanisms` (secção 2).
3. **O código de uma extensão nunca corre na página da app.** O widget é dados validados, desenhados pelos componentes nativos dos widgets (W1). O painel é uma `iframe` sem origem e sem rede, como as mini-apps. A lógica corre no WASM, com uma interface WIT versionada.
4. **Capacidades declaradas, um cartão em linguagem simples, aprovação presa ao hash.** Mudar o código pede nova aprovação; pedir uma capacidade nova é destacado. Toda a rede passa pela porta de saída: com o Privado ligado, uma extensão com rede não sai e diz porquê.
5. **Criar:** "faz-me uma extensão que…" no chat. O assistente escreve, testa na caixa de areia sem capacidades, mostra uma pré-visualização e o cartão. À mão, para quem quer, nas opções avançadas.
6. **Partilhar:** exportar e importar um ficheiro assinado, com as capacidades mostradas antes de instalar. **Sem mercado, sem catálogo remoto e sem atualizações automáticas**, pelas mesmas razões da R8.2. Um catálogo curado fica bloqueado até o dono decidir (X10).
7. **Línguas:** JavaScript (o motor Boa de hoje) por defeito; qualquer língua que compile para um componente contra o WIT (Rust primeiro, com um modelo). Python só como um runtime partilhado descarregado a pedido, e só se o dogfood o pedir.
8. **Antes da v1 não é preciso nada.** A extensão guarda-se como artefacto do tipo `tool` com `subtype: "extension"`, que o envelope v1 já aceita. As concessões ficam fora do artefacto. Mudar as script tools para extensões é uma migração normal do formato `toolkit`, depois da v1.

---

## 1. O que existe hoje

| Peça | Onde | O que faz | O que serve às extensões |
|---|---|---|---|
| Caixa de areia WASM | `src-tauri/crates/cortex-sandbox/` | wasmtime 50 com o modelo de componentes; o JavaScript corre no motor **Boa** compilado para `wasm32-wasip2` (`wasm/js-runtime.wasm`, incluído na app). Mundo `cortex:script@0.1.0` com `log`, `http-request`, `workspace-read`, `workspace-write` e `call-tool`. Cada instância é nova e sem WASI: sem ficheiros, variáveis, argumentos nem sockets | É o motor. Falta-lhe estado, eventos, UI e versões do mundo |
| Capacidades | `cortex-sandbox/src/lib.rs` | `httpHosts` (só HTTPS, anfitriões exatos), `readPrefixes`, `writePrefixes`, `tools`, `credentials` (`host=SEGREDO`: a app junta o segredo do cofre, o script nunca o vê). Por defeito, nada | O modelo de permissões. Cresce com novas capacidades |
| Limites | idem | Combustível 5e9, 128 MiB, 20 s; 1 MiB por leitura, escrita, resultado e corpo HTTP; 200 linhas de registo; modo determinístico (relógio fixo, RNG com semente) para testes; profundidade de chamadas 3; 30 chamadas por minuto | Ficam como teto de cada extensão |
| Rede da caixa | `cortex-sandbox/src/host.rs` | Recusa endereços privados, resolve uma vez e fixa o endereço (sem *DNS rebinding*), recusa credenciais no URL | Fica igual |
| Script tools | `src-tauri/src/chat/toolkit/script_tools/` | Candidata → `promote_tool` com cartão (sempre, em todos os modos; recusado em execuções sem supervisão) → ativa. Hash SHA-256 de `{script, description, parameters}`; assinatura HMAC com chave no porta-chaves e um registo do último `{sig, seq}` por pasta, para que uma cópia antiga reposta não valha. Guardadas em `<config>/chat/script-tools/<nome>.json`, seladas. Editáveis em Definições → Ferramentas | É a primeira forma de extensão. Migra para o formato novo (X1) |
| Mini-apps | `chat/toolkit/canvas.rs`, `webview/pages/app/canvas/app-view.ts`, `app-bridge.ts` | `iframe` com `sandbox="allow-scripts allow-forms allow-modals allow-pointer-lock"` (capturar o rato só nas mini-apps, não nas interfaces MCP), sem `allow-same-origin`; `APP_CSP` sem rede (`connect-src 'none'`); Chart.js e D3 servidos pela app. Ponte JSON-RPC por `postMessage` com `sampling/createMessage` (capacidade `model`, perfil Rápido, 50 por hora) e `tools/call` (capacidade `connection:<id>`). Concessões a partir da versão autorizada (`grantedForVersion`): valem para ela e para as seguintes enquanto a app pedir o mesmo; `model` e `connections` juntos só no avançado (B13) | O painel de uma extensão é uma mini-app com mais métodos na ponte |
| Ferramentas a pedido | `chat/turn/deferred.rs` (`OCCASIONAL`, `find_tools`) | Tira do pedido as ferramentas raras até o modelo as carregar | Mantém o custo de contexto das extensões perto de zero |
| Rotinas | `chat/automation/tasks.rs` (`Frequency`: uma vez, de hora a hora, diária, semanal, mensal, anual, `NewFiles`, `NewFeedItems`, `Cron`) | Agenda, política de execuções falhadas, pausa para aprovação sem supervisão (R6.19, R6.23) | Os gatilhos de uma extensão são rotinas |
| Porta de saída | `chat/models/egress.rs` | `Purpose` fechado; com o Privado ligado só passa o computador local, a transferência de modelos e (opção) a pesquisa | Uma `Purpose::Extension` nova |
| Registo auditável | R6.11, `chat/storage/audit` | Cada ação da IA, cifrada, com cadeia de hashes | Cada chamada de extensão fica lá |
| Widgets de resposta (proposta) | estudo `answer-widgets-proposal.md`; pacotes W1–W3 | Um tool `show{kind, params}`, catálogo fechado validado em Rust, desenho nativo, resumo curto para o modelo | O widget de uma extensão usa esta moldura e estes blocos |

**O que falta, nas palavras do pedido:** UI própria (painel, botão, widget), estado próprio, gatilhos e eventos, outras línguas além do JavaScript, e uma forma de partilhar ou instalar.

---

## 2. Porquê isto não contradiz a R8.2, e o que muda em A3 e A4

**O que a R8.2 apagou e porquê.** A proposta arquivada `remove-markets-arena` apagou o mercado de agentes (índice da LobeHub), o catálogo de competências (catálogos `marketplace.json` no GitHub), a importação de plugins do Claude (964 linhas), a arena, o widget para sites e o Hex. A razão escrita: *"vieram da corrida à paridade com seis outras apps e não servem nenhum dos quatro pilares. São cerca de 4 000 linhas, 15 comandos e três fontes de rede que a pessoa nunca configurou."* Sobre a importação de plugins, o desenho D3 diz que nada dela era insubstituível: um `SKILL.md` importa-se à parte, os agentes criam-se em Agentes, os servidores de ferramentas entram em Ligações.

**O relatório 02 §4.4** contou 11 mecanismos de extensão (MCP, OpenAPI, ferramentas próprias, script tools, Functions, Hooks, plugins, competências, fluxos, ACP, CLIs) e pediu menos. O **relatório 10 §3.4** diz "nenhum mecanismo de extensão novo". A **decisão A4** pôs a auto-melhoria (que inclui as script tools e o WASM, cerca de 8 900 linhas) atrás de uma *feature* desligada (pacote R8.5, ainda por fazer).

**Porque esta proposta é compatível:**
- **Não traz fontes de rede.** Nada se descarrega de um catálogo. Uma extensão nasce no chat ou chega num ficheiro que a pessoa escolhe.
- **Reduz mecanismos.** As script tools passam a ser extensões de uma ferramenta; o painel reutiliza a mini-app; os gatilhos são rotinas; as definições usam o mesmo desenhador das Definições. O que sobra de "ferramentas próprias" e Functions já foi para Hooks e script tools (R8.3). Depois de X1, a contagem do 02 fica em 9, não em 12.
- **Serve um pilar.** É o caminho seguro para o pedido "o Cortex não faz X". Hoje a resposta é um servidor MCP, que corre como processo com todos os privilégios da pessoa (secção 10).

**O que muda numa decisão aceite (pergunta ao dono, Q-X1):** a A4 punha o WASM e as script tools atrás da *feature* `self-improvement`. Proponho separar as duas coisas:
- **No núcleo, sempre compilados:** a caixa de areia, as extensões e a criação de extensões a pedido da pessoa.
- **Atrás da *feature* `self-improvement`, desligada:** o que aprende sozinho sem pedido (competências do trabalho, `propose_change`, a poda automática do ciclo de vida).

Valor por defeito enquanto o dono não responde: este. A R8.5 passa a esconder só a segunda lista.

---

## 3. O que é uma extensão

Uma extensão é **um pacote com um manifesto `extension.json`**, código (um script JavaScript ou um componente `.wasm`), recursos opcionais (ícone, HTML do painel, traduções) e testes. Pode ter qualquer combinação destas peças:

| Peça | Para quê | Exemplo |
|---|---|---|
| **Ferramentas** | O assistente ganha ações novas | `preco_combustivel(local)` |
| **Widget de resposta** | Uma resposta mostra um cartão em vez de texto | Cartão com o preço mais barato perto de ti |
| **Painel** | Uma pequena janela própria, aberta no painel lateral | Lista de hábitos com caixas para marcar |
| **Armazenamento** | Guardar estado entre usos | O histórico dos preços |
| **Gatilhos** | Correr sozinha, pelas rotinas | Todos os dias às 8h; quando entra um ficheiro numa pasta |
| **Definições** | A pessoa ajusta sem tocar no código | O distrito; o combustível |
| **Capacidades** | O que pode fazer, declarado e aprovado | Ligar-se a `precoscombustiveis.dgeg.gov.pt`; guardar até 5 MB |

### 3.1 O manifesto

```json
{
  "id": "precos-combustivel",
  "name": { "pt": "Preços dos combustíveis", "en": "Fuel prices" },
  "version": "1.2.0",
  "world": "cortex:extension@1.0",
  "description": { "pt": "Mostra o posto mais barato perto de ti e guarda o histórico." },
  "code": { "language": "js", "entry": "main.js" },
  "tools": [
    { "name": "preco_mais_barato",
      "description": "Cheapest fuel station near a place. Returns name, price and address.",
      "parameters": { "type": "object", "properties": { "local": { "type": "string" } }, "required": ["local"] },
      "effects": "network" }
  ],
  "widgets": [
    { "kind": "posto", "params": { "local": "string" }, "layout": "stat",
      "actions": [ { "label": { "pt": "Abrir no mapa" }, "open": "map" } ] }
  ],
  "panel": { "entry": "panel.html", "title": { "pt": "Histórico de preços" } },
  "storage": { "quotaMb": 5 },
  "triggers": [ { "id": "manha", "suggested": { "daily": "08:00" }, "call": "atualizar_historico" } ],
  "settings": { "type": "object", "properties": { "combustivel": { "enum": ["gasoleo", "gasolina95"] } } },
  "capabilities": {
    "httpHosts": ["precoscombustiveis.dgeg.gov.pt"],
    "storage": true, "notify": true
  },
  "checks": [ { "tool": "preco_mais_barato", "args": { "local": "Leiria" }, "fixture": "fixtures/leiria.json", "expect": { "has": ["price"] } } ]
}
```

- **O esquema do manifesto** é gerado de structs Rust (`schemars`) para `docs/schemas/extension-manifest-v1.schema.json`, com `deny_unknown_fields` e um teste que falha se o ficheiro e as structs se afastarem, como os esquemas dos widgets.
- **Um manifesto, uma versão do mundo** (`world`). A app recusa um mundo que não conhece, com uma frase: "Esta extensão precisa de uma versão mais recente do Cortex."
- **Textos visíveis** têm uma entrada por língua; falta uma língua → usa-se o inglês, depois a primeira que houver.

### 3.2 Onde se guarda

- **O pacote** é um artefacto do armazém (R2.11), do tipo **`tool`** com **`subtype: "extension"`**. Confirmado no código: `subtype` é um *slug* aberto por tipo (`docs/schemas/artifact-envelope-v1.schema.json`, `"Open, per-type variant"`), por isso **não é um tipo novo nem um envelope v2**. Ganha de graça as versões por hash, a origem (quem, que chat, que modelo) e a cifra em disco.
- **O manifesto vive no conteúdo do artefacto**, não no campo `extensions` do envelope: esse campo é para dados que o Cortex *não* interpreta (diz o esquema), e aqui o Cortex interpreta tudo.
- **As concessões não vão no artefacto.** Ficam num ficheiro selado do formato `toolkit` (`<config>/chat/extensions/grants.json`): o hash aprovado, as capacidades concedidas, a data, a assinatura HMAC local e o `seq` (o mesmo mecanismo das script tools). Assim, exportar uma extensão nunca exporta a aprovação de quem a exportou.
- **O armazenamento próprio** fica em `<config>/chat/extensions/<id>/data/`, selado como o resto, e apaga-se ao desinstalar (com "Exportar os dados" antes).

### 3.3 Onde aparece na app

**Uma ideia, um sítio.** As extensões dão novas capacidades ao assistente, como uma Ligação. Por isso ficam em **Ligações → Extensões**:
- No modo simples, a lista mostra as extensões instaladas com um interruptor cada e o botão "Pedir uma extensão ao assistente" (abre um chat com o pedido começado).
- Nas opções avançadas, aparecem "Nova extensão" (editor), "Importar ficheiro" e os detalhes técnicos (código, hashes, registo de chamadas).
- Definições → Ferramentas deixa de listar script tools (passam para aqui).

O painel de uma extensão abre no painel lateral, como um artefacto. Não há botões novos na barra lateral nem no compositor: um painel abre-se a partir do widget, do resultado de uma ferramenta ou da lista em Ligações.

---

## 4. As peças, uma a uma

### 4.1 Ferramentas WASM
- São as script tools de hoje com nome de extensão: `ext__<id>__<ferramenta>` para o modelo, com a frase "(From the extension «nome»; it runs in a sandbox.)".
- Ficam em `OCCASIONAL` por defeito: o modelo vê-as só depois de um `find_tools` que as encontre. Uma extensão marcada como "usar sempre" (opção por extensão) vai em todos os pedidos; o cartão de instalação diz quantos tokens custa.
- O campo `effects` (`read`, `network`, `writes`) decide a classificação na porta de aprovação, como o `read_only` de hoje.

### 4.2 Widget de resposta
- **Nenhum código da extensão corre na página.** Uma extensão declara um `kind` próprio (`ext.<id>.<kind>`), o esquema dos parâmetros e um **`layout`** escolhido de uma lista fechada de blocos que o W1 já desenha: `stat` (número com tendência), `list`, `table`, `chart`, `map` (ponto), `timer`, `checklist`, `card` (título, texto, imagem da própria extensão). É a ideia do A2UI e do *json-render* que a proposta dos widgets já adotou.
- **Os dados vêm da extensão, pelo WASM:** a app chama a função exportada `widget-data(kind, params)`, valida o resultado contra o `layout` e desenha. O modelo recebe só o resumo (`summary`), como nos widgets nativos.
- **Ações** de um widget são de três tipos fechados: chamar uma ferramenta da própria extensão (passa pela aprovação normal), abrir o painel, abrir um URL no browser do sistema (só `https`, mostrado antes).
- **Custo de contexto:** o `kind` de uma extensão ativa entra no catálogo do `show` como uma linha de cerca de 12 tokens, só quando a extensão está ligada; acima de 15 tipos no total, os das extensões passam a ir só pelo nome (o esquema vem no erro), como manda a proposta dos widgets.
- **Uma extensão não se pode fazer passar por um widget nativo:** a moldura mostra sempre o nome e o ícone da extensão.

### 4.3 Painel
- É uma mini-app: `iframe` sem `allow-same-origin`, servida em `cortexapp://` com a `APP_CSP` (sem rede, sem `frame-src`), com Chart.js e D3 da app.
- A ponte (`app-bridge.ts`) ganha métodos novos, só para frames de extensões e só com a capacidade certa: `ext/callTool` (ferramentas da própria extensão), `ext/storage.get|set|list|delete`, `ext/settings.get`, `ext/notify`. A rede de um painel passa sempre por uma ferramenta da extensão, nunca pela página.
- O painel não tem acesso ao modelo nem às Ligações por defeito; com as capacidades `model` e `connection:<id>`, segue as regras das mini-apps (B13: as duas juntas só no avançado).

### 4.4 Armazenamento próprio
- Chave-valor (chaves até 256 bytes, valores até 1 MiB) e ficheiros pequenos, numa pasta só da extensão, selada.
- Quota por defeito 5 MB; até 50 MB declarados no manifesto, ditos no cartão. Ao passar a quota, a escrita falha com um erro claro (`quota exceeded: 5 MB`), nunca em silêncio.
- Sem acesso a outras extensões. Partilhar dados entre extensões não existe na primeira versão.

### 4.5 Gatilhos
- Um gatilho é uma **rotina** criada ao instalar, com a origem "da extensão X", visível em Agentes → Atividade como as outras. Usa as frequências que já existem (`Frequency`), incluindo `NewFiles` e `NewFeedItems`.
- O manifesto só **sugere** a frequência; o cartão de instalação mostra-a e a pessoa pode mudá-la ou desligá-la.
- Uma execução de gatilho chama `on-trigger(id, payload)` e segue as regras das execuções sem supervisão (R6.19, R6.23): o que precisa de aprovação pausa e pede.
- Eventos da própria app (um chat que acaba, uma tarefa que muda) ficam fora da primeira versão: são caros de manter estáveis e abrem uma porta grande. Entram só se o dogfood os pedir, um a um, cada um com uma linha no WIT.

### 4.6 Definições
- Um esquema JSON simples (texto, número, sim/não, lista fechada) desenhado com os componentes das Definições, em Ligações → Extensões → a extensão.
- Um segredo nunca é uma definição: declara-se como `credentials` (`host=NOME`) e a pessoa põe-no no cofre. O código nunca o vê.

### 4.7 Capacidades

| Capacidade | O que deixa | Frase no cartão (pt) | Existe hoje |
|---|---|---|---|
| `httpHosts` | HTTPS para estes anfitriões exatos | "Liga-se a precoscombustiveis.dgeg.gov.pt" | Sim |
| `readPrefixes` / `writePrefixes` | Ler ou escrever nas pastas já concedidas ao chat ou ao projeto | "Lê a pasta Faturas do projeto Casa" | Sim |
| `tools` | Chamar outras ferramentas aprovadas (profundidade 3) | "Usa a ferramenta Calendário" | Sim |
| `credentials` | A app junta um segredo do cofre a pedidos para um anfitrião | "Usa a tua chave de API da DGEG (nunca a vê)" | Sim |
| `storage` | Armazenamento próprio até à quota | "Guarda até 5 MB neste computador" | Nova |
| `notify` | Notificações do sistema, até 10 por dia | "Pode mostrar notificações" | Nova |
| `widget` / `panel` | Cartões nas respostas; um painel | "Mostra cartões nas respostas" | Nova |
| `triggers` | Rotinas criadas ao instalar | "Corre todos os dias às 8h" | Nova (sobre as rotinas) |
| `model` | Pedir texto ao perfil Rápido, com limite (50 por hora) | "Pode pedir respostas ao modelo Rápido" | Nas mini-apps |
| `connection:<id>` | Chamar uma Ligação MCP, com limite | "Usa a tua Ligação Email" | Nas mini-apps |

Ficam **fora, de propósito**: arrancar processos, abrir *sockets*, ler fora das pastas concedidas, ler a conversa inteira, ler as memórias, mexer no ecrã. Quem precisa disto usa uma Ligação MCP, que é outro nível de confiança e está nas opções avançadas.

---

## 5. A interface WIT, com versões

**Hoje:** um só mundo, `cortex:script@0.1.0`, com `log`, `http-request`, `workspace-read`, `workspace-write` e `call-tool`, e uma exportação `run(script, args)`.

**Proposta:** um pacote novo, `cortex:extension@1.0.0`, ao lado do antigo. O antigo fica enquanto houver script tools por migrar.

```wit
package cortex:extension@1.0.0;

interface types {
  record response { status: u16, body: list<u8> }
  variant ui-target { panel, widget(string) }   // widget(call-id)
}

interface net {
  use types.{response};
  http-request: func(method: string, url: string, headers: list<tuple<string, string>>,
                     body: option<list<u8>>) -> result<response, string>;
}

interface files {
  workspace-read: func(path: string) -> result<list<u8>, string>;
  workspace-write: func(path: string, data: list<u8>) -> result<_, string>;
}

interface storage {
  get: func(key: string) -> result<option<list<u8>>, string>;
  set: func(key: string, value: list<u8>) -> result<_, string>;   // quota exceeded → err
  delete: func(key: string) -> result<_, string>;
  list: func(prefix: string) -> result<list<string>, string>;
}

interface host {
  use types.{ui-target};
  log: func(msg: string);
  call-tool: func(name: string, args: string) -> result<string, string>;
  setting: func(key: string) -> option<string>;
  notify: func(title: string, body: string) -> result<_, string>;
  set-ui-state: func(target: ui-target, state: string) -> result<_, string>;
  now: func() -> u64;                                               // fixed in tests
}

world extension {
  import net; import files; import storage; import host;
  export call: func(tool: string, args: string) -> result<string, string>;
  export widget-data: func(kind: string, params: string) -> result<string, string>;
  export on-trigger: func(trigger: string, payload: string) -> result<string, string>;
}
```

**Regras de versão** (copiadas do Zed, que guarda um WIT por versão em `wit/since_vX.Y.Z` e liga cada extensão à versão que declara):
- **Uma pasta por versão publicada** em `wasm/wit/extension/1.0.0/`, `1.1.0/`… A app liga cada extensão ao mundo que o manifesto pede.
- **Uma versão menor só acrescenta** funções ou interfaces. Uma extensão de `1.0` corre numa app que conhece `1.3`.
- **Uma versão maior** é um mundo novo. A app mantém a anterior pelo menos 12 meses ou duas versões grandes, e diz na lista "Esta extensão usa uma interface antiga; vai deixar de funcionar na versão X".
- **Cada função verifica a capacidade quando é chamada**, não só ao ligar: uma função sem capacidade devolve `err("capability not granted: storage")`, alto e claro (a regra "falhar alto" do estudo dos arneses).
- **Os modelos (`model`) e as Ligações (`connection`)** entram como interfaces opcionais numa versão menor (1.1), depois de o resto provar.

---

## 6. Outras línguas: o custo honesto

O JavaScript de hoje não é um componente por script: é **um** componente (o Boa) que recebe o texto do script. Por isso uma script tool pesa alguns KB e arranca depressa. As outras línguas compilam para um componente próprio.

| Língua | Como | Tamanho por extensão | Arranque | Quem a escreve | Custo para nós | Proposta |
|---|---|---|---|---|---|---|
| **JavaScript** (Boa) | O texto do script corre no runtime incluído | KB | Rápido (o runtime compilado fica na cache `cache/wasm`) | O assistente; qualquer pessoa | Já existe. O Boa não é um motor completo (sem `async` real, partes do ES2022 em falta): os testes da extensão apanham-no | **Por defeito** |
| **Rust** | `cargo component` / `wit-bindgen` para `wasm32-wasip2` contra o WIT | 100 KB a 2 MB | Muito rápido | Programadores | Publicar o WIT, um modelo de projeto e uma página de documentação. Nenhum código na app | **Sim, X8 (S)** |
| **Go** | TinyGo com `wasip2` | 0,5 a 3 MB | Rápido | Programadores | Só documentação; testar um exemplo | Depois, se alguém pedir |
| **Python** | `componentize-py` junta o CPython ao componente | Dezenas de MB por extensão (as rodas da ferramenta têm 15–35 MB; medir na proposta) | Lento na primeira vez; depois da cache, aceitável | Programadores e o assistente | Grande: cada extensão traz um CPython; só pacotes Python puros ou compilados para WASI (nada de `numpy` comum) | **Não por componente.** Se o dogfood o pedir: **um runtime Python partilhado**, como o Boa, descarregado a pedido como um modelo, que recebe o script como texto (X9, L) |

**Porquê não Python já:** uma pessoa normal não escreve Python, e o assistente escreve JavaScript tão bem como Python para estas tarefas pequenas. Python ajuda quem quer usar bibliotecas, e essas são justamente as que não correm no WASI. O custo (tamanho, tempo de arranque, manutenção de um segundo runtime) só se paga se houver procura real.

---

## 7. O modelo de permissões

1. **Instalar é um cartão.** O cartão diz em frases simples o que a extensão faz e cada capacidade (a coluna "Frase no cartão" da tabela 4.7), quantos tokens custa por pedido se for "usar sempre", e se funciona com o Privado. "Ver detalhes" mostra o código, o manifesto e os hashes. Botões: **Instalar** e **Cancelar**. Nas opções avançadas, cada capacidade tem uma caixa para desmarcar; a extensão recebe o erro e tem de lidar com ele.
2. **A aprovação fica presa ao hash** do pacote (código, manifesto, recursos), como o `approved_hash` das script tools e o `grantedForVersion` das mini-apps. Mudar qualquer byte desliga a extensão até nova aprovação. O cartão de atualização mostra a diferença do código e **destaca as capacidades novas**; capacidades iguais e só código mudado é um cartão mais leve, mas é sempre um cartão.
3. **Assinatura local** (já existe): depois de aprovado, o registo é assinado com a chave HMAC do porta-chaves e o `seq` vai para o registo do último estado. Um ficheiro antigo reposto à mão não vale.
4. **Execuções sem supervisão nunca instalam nem atualizam** (como o `promote_tool` hoje).
5. **A porta de saída:** cada pedido de rede de uma extensão passa por `egress::check_in` com uma `Purpose::Extension` nova, para além da lista `httpHosts`. Com o Privado ligado, a extensão não sai; o widget ou a ferramenta devolvem "O Privado não deixa esta extensão usar a Internet: nada sai deste computador". O `check-network.py` passa a cobrir o módulo das extensões.
6. **Em uso, as aprovações seguem o modo da conversa.** O cartão de instalação já foi a aprovação das capacidades: no modo "Auto", uma ferramenta de extensão que só lê ou só usa a rede declarada corre sem perguntar. O que escreve fora do armazenamento próprio, ou chama uma Ligação que envia algo, segue a porta de aprovação normal (ações irreversíveis pedem sempre). É o pedido do dono de 18/12 ("no Auto, a maior parte das coisas não precisa de aprovação"), sem abrir exceções ao `goal.md`.
7. **Registo:** cada chamada (ferramenta, argumentos resumidos, anfitriões contactados, bytes) vai para o registo auditável (R6.11).
8. **Botão de pânico:** "Desligar todas as extensões" em Ligações → Extensões, e um arranque seguro que não carrega nenhuma (`--no-extensions`, também escolhido sozinho depois de dois arranques falhados seguidos).
9. **Limites por extensão:** os de hoje (combustível, memória, 20 s, 1 MiB) como teto; um gatilho pode pedir até 60 s, dito no cartão.

---

## 8. Criar uma extensão

### 8.1 Pedida ao assistente (o caminho de uma pessoa normal)
1. A pessoa escreve "faz-me uma extensão que me diga todas as manhãs o posto de gasóleo mais barato em Leiria".
2. O assistente carrega as ferramentas de autoria (`create_extension`, `test_extension`, `install_extension`; em `OCCASIONAL`) e escreve o manifesto, o código e os testes.
3. **Os testes correm na caixa de areia sem capacidades e em modo determinístico.** A rede não sai: cada `check` traz um `fixture` com a resposta que o anfitrião daria. Um teste que falha volta ao modelo com o erro; ao 3.º erro igual, o detetor de "preso" (R3.19) para e diz porquê.
4. **O cartão de pré-visualização** mostra o widget desenhado com os dados do `fixture`, a lista de capacidades em frases e a rotina sugerida. Botão "Instalar".
5. Instalada, a extensão corre uma vez a sério (com rede, se tiver) e mostra o resultado. Se o resultado não bater com o esperado, o assistente diz-o e propõe a correção (que é uma nova versão, com novo cartão).

**Modelos:** desenhado e medido com claude-haiku-5-5 e claude-sonnet-5-5; no Privado, com o perfil Inteligente local e `local/mistral-5-nano`. O conjunto de avaliação (R13.1–R13.2) leva 5 pedidos de extensão como casos: dizem que modelo consegue o quê, e a app sugere o perfil certo quando o local não chega ("Este pedido resulta melhor com o Equilibrado na cloud. Usar?"), nunca sem a pessoa escolher.

### 8.2 À mão (opções avançadas)
- Ligações → Extensões → **Nova extensão**: um editor com o manifesto e o código lado a lado, "Correr os testes" e "Instalar".
- **Importar uma pasta** de um projeto Rust ou Go já compilado (`.wasm` + `extension.json`).
- **Linha de comandos** para quem programa: `cortex-desktop ext test <pasta>` e `cortex-desktop ext pack <pasta>`, sobre o modo sem janela (`-p`) que já existe.
- **Três exemplos incluídos** (sem rede para os obter): um contador de hábitos (armazenamento, painel, widget `checklist`), um resumo semanal de uma pasta (`readPrefixes`, gatilho `NewFiles`), um leitor de um serviço com chave (`httpHosts`, `credentials`, widget `stat`).

---

## 9. Partilhar

**O peso da R8.2:** o que se apagou foram catálogos remotos que a app consultava sem a pessoa configurar, vindos da corrida à paridade. O risco de cadeia de fornecimento também é real: só em 2025, o mercado do VS Code teve várias campanhas de extensões maliciosas (WhiteCobra, com 24 extensões; o *worm* Glassworm; mais de 100 tokens de publicação expostos dentro de extensões, que deixariam publicar uma atualização maliciosa para todas as instalações).

| Opção | Valor | Risco | Proposta |
|---|---|---|---|
| A. Não partilhar | Nenhum risco novo | Cada pessoa reinventa | Não: a pessoa quer passar uma extensão a um colega |
| **B. Exportar e importar um ficheiro assinado** (`.cortex-ext`) | A pessoa leva-a por email, pen ou git | Uma extensão de fora pode ser maliciosa: mitigado pelo cartão, pelas capacidades a zero e pela caixa de areia | **Sim, X7** |
| C. Catálogo curado pelo projeto (um repositório público revisto), consultado só quando a pessoa abre "Catálogo" | Descoberta | Precisa de quem reveja e de uma fonte de rede (a R8.2 tirou três) | **Bloqueado (X10)**: só se o dono quiser e houver quem reveja |
| D. Mercado aberto | Descoberta máxima | O que aconteceu ao VS Code | Não |

**O ficheiro `.cortex-ext`:** um zip com `extension.json`, o código, os recursos e `signature.json` (Ed25519 sobre o hash do conteúdo, com a chave pública do autor).
- **A identidade do autor** é a chave: o Cortex gera um par de chaves por pessoa na primeira exportação (privada no porta-chaves). O cartão mostra "Assinada por Ana (chave `a1b2·c3d4`)" e a impressão digital em palavras curtas para comparar por telefone.
- **Primeira vez que se vê uma chave, fica fixada** a essa extensão. Uma versão nova com outra chave é recusada, com a opção avançada "Instalar mesmo assim como extensão nova".
- **Importar:** valida o manifesto, o mundo, os tamanhos (máx. 20 MB por pacote) e a assinatura, e só depois mostra o cartão. Diz sempre "Esta extensão vem de fora: não foi escrita por ti nem pelo Cortex." **Nada corre antes de Instalar.** As capacidades começam a zero, como as mini-apps importadas (09 §11.2), e o cartão pede-as.
- **Atualizar** é importar um ficheiro novo. **Nunca há atualização remota automática**; mesmo com o catálogo X10, uma versão nova aparece como "Há uma versão nova: ver o que muda", com a diferença das capacidades.
- **Exportar** nunca leva o armazenamento, as definições nem as concessões de quem exporta.

---

## 10. Ameaças, limites e o que os outros fizeram

### 10.1 Modelo de ameaças

| Ameaça | Como se trava |
|---|---|
| Uma extensão envia dados para fora | Só HTTPS para anfitriões declarados e aprovados; endereços privados recusados; porta de saída e Privado; registo de cada anfitrião contactado |
| Rouba um segredo | O código nunca vê segredos: a app junta-os ao pedido para o anfitrião declarado e mascara-os nas respostas |
| Injeção de instruções pelo que a extensão devolve | O resultado é texto de terceiros, marcado como tal, como o ecrã da máquina (R6.4) e o Hub ("dados, nunca instruções") |
| Fuga da caixa de areia | wasmtime atualizado (falhas de segurança seguidas no `cargo deny`/`audit`); sem WASI de ficheiros nem *sockets*; combustível, memória e tempo |
| Fingir ser a app (*UI spoofing*) | Widgets desenhados pela app com a moldura da extensão; o painel numa `iframe` sem origem, sempre com o nome da extensão; os cartões de aprovação são desenhados fora de qualquer `iframe` e uma extensão não os consegue abrir |
| Delegado confuso (usar outra ferramenta para fazer o que não pode) | `tools` declaradas; profundidade 3; a ferramenta chamada segue as suas próprias aprovações |
| Esgotar recursos | Combustível, memória, quota, 30 chamadas por minuto, 10 notificações por dia, gatilhos visíveis nas rotinas |
| Atualização sequestrada | Sem atualização remota; assinatura do autor com chave fixada; nova aprovação a cada mudança |
| Descrição que muda depois de aprovada (*rug pull*, conhecido no MCP) | A descrição e os parâmetros estão no hash aprovado |
| Dados deixados para trás | Armazenamento selado, apagado ao desinstalar |

**Limites que aceitamos:** uma extensão aprovada pode mentir no que devolve; pode gastar o combustível todo numa chamada; pode enviar ao anfitrião aprovado tudo o que lhe deram nos argumentos. O cartão diz o anfitrião; a pessoa decide se confia nele.

### 10.2 Comparação

| Sistema | Como isola | O que correu mal | O que copiamos | O que não copiamos |
|---|---|---|---|---|
| **VS Code** | Nenhum: as extensões correm em Node com os direitos da pessoa | Extensões maliciosas no mercado (2025: WhiteCobra, Glassworm, roubo de carteiras e tokens), tokens de publicação expostos, atualizações automáticas que levam o ataque a todos | Ativação preguiçosa (só carrega quando é precisa); pontos de contribuição declarativos | Acesso total, atualização automática, mercado aberto |
| **Raycast** | Nenhum (Node), mas cada extensão é código aberto num repositório revisto por pessoas antes de entrar na loja | Revisão manual não escala; a revisão não impede uma dependência maliciosa | Um kit de UI declarativo e nativo (as extensões descrevem listas e formulários; a app desenha) → os nossos widgets por `layout` | Execução sem caixa de areia |
| **Obsidian** | Nenhum: acesso a tudo; "modo restrito" desliga todos os plugins | Sem permissões, a pessoa confia ou não confia em tudo | Definições simples por plugin; desenvolver numa pasta local | O tudo-ou-nada |
| **Figma** | Lógica em QuickJS compilado para WASM; UI numa `iframe`; só mensagens entre as duas | A primeira versão (*Realms shim*, mesmo motor JS dentro e fora) teve fugas da caixa em 2019; a Figma trocou para o QuickJS e suspendeu as atualizações de plugins até corrigir | **Exatamente a divisão**: lógica num motor isolado (o nosso Boa em WASM), UI numa `iframe`, mensagens explícitas | — |
| **Zed** | Componentes WASM (wasmtime), WIT por versão (`since_vX`), Rust | Só Rust afasta quem não é programador; algumas extensões descarregam e correm binários (servidores de língua), o que sai da caixa | **WIT versionado**, uma extensão ligada à versão que declara | Arrancar processos |
| **Extism** | Módulos WASM com manifesto (`allowed_hosts`, `allowed_paths`, memória, tempo) e funções do anfitrião; PDKs em muitas línguas | Usa módulos simples, não o modelo de componentes: as interfaces são bytes, não tipos | A lista de anfitriões no manifesto; os limites declarados | A dependência: já temos o wasmtime com componentes |
| **Spin** (Fermyon) | Componentes WASM; `allowed_outbound_hosts` no `spin.toml`; armazém chave-valor por app | Pensado para servidores, não para uma app de secretária | A interface chave-valor e os anfitriões declarados | O modelo de pedido HTTP como entrada única |
| **Servidores MCP** | Nenhum: processos com os direitos da pessoa | Envenenamento de descrições, *rug pulls*, tokens com âmbito largo | O protocolo de ferramentas e as MCP Apps (já adotadas, B12) | A confiança total: MCP fica para o que precisa mesmo de um processo, nas opções avançadas |

Fontes:
- Figma, [How to build a plugin system on the web and also sleep well at night](https://www.figma.com/blog/how-we-built-the-figma-plugin-system/) e [An update on plugin security](https://madebyevan.com/figma/an-update-on-plugin-security/); [How plugins run](https://developers.figma.com/docs/plugins/how-plugins-run).
- Zed, [Life of a Zed Extension: Rust, WIT, Wasm](https://zed.dev/blog/zed-decoded-extensions); [Developing extensions](https://zed.dev/docs/extensions/developing-extensions); [`zed_extension_api`](https://docs.rs/crate/zed_extension_api/latest).
- VS Code: [TechRadar sobre o WhiteCobra](https://www.techradar.com/pro/security/vscode-market-struck-by-huge-influx-of-malicious-whitecobra-extensions-so-be-warned); [The Hacker News sobre os 100+ tokens expostos](https://thehackernews.com/2025/10/over-100-vs-code-extensions-exposed.html); [CSO sobre o *worm*](https://www.csoonline.com/article/4076718/self-propagating-worm-found-in-marketplaces-for-visual-studio-code-extensions-2.html); [Help Net Security](https://www.helpnetsecurity.com/2025/05/21/data-stealing-vs-code-extensions-removed-from-official-marketplace/).
- [componentize-py](https://pypi.org/project/componentize-py) (tamanhos das rodas; o tamanho de um componente fica por medir).
- Extism, Spin, Raycast e Obsidian: documentação pública de cada projeto, lida de memória; confirmar os pormenores na proposta de X2.
- Internos: `openspec/changes/archive/2026-12-18-remove-markets-arena/`, relatório 02 §4.3–§4.4, relatório 09 §11.2, relatório 10 §3.4, estudos `answer-widgets-proposal.md` e `harness-lessons.md` (notas de trabalho de 18/12).

---

## 11. Pacotes

Tamanhos do plano: S ≤ 2 dias, M ≤ 1 semana, L ≤ 2 semanas.

| ID · nome | Entrega | Dep. | Tam. | Verificação |
|---|---|---|---|---|
| **X0** `extension-format-note` | Uma linha em `data-formats.md`: o tipo `tool` com `subtype: "extension"` e a pasta `chat/extensions/` ficam reservados; nenhuma mudança de código | — | S | O esquema do envelope aceita o `subtype` (já confirmado) |
| **X1** `extension-package-and-store` | Manifesto v1 com esquema gerado; pacote no armazém como `tool`/`extension`; concessões seladas à parte; Ligações → Extensões (lista, ligar, desligar, desinstalar, exportar dados); **migração das script tools** para extensões de uma ferramenta (passo do formato `toolkit`) | V1, R8.10 (ou feito em conjunto) | M | Uma script tool de antes migra, continua a verificar o hash e a assinatura e corre igual; desinstalar apaga o armazenamento; teste de migração com cópia e reposição |
| **X2** `extension-world-v1` | `cortex:extension@1.0.0` (rede, ficheiros, armazenamento, notificações, definições, estado da UI, `now`); uma pasta WIT por versão; verificação de capacidade em cada chamada; `Purpose::Extension` na porta de saída | X1 | M | Um teste por função com e sem a capacidade; quota; Privado bloqueia a rede (a porta regista a recusa); `check-network.py` passa; revisão de segurança |
| **X3** `extension-widgets` | `kind` das extensões no catálogo do `show`, com `layout` dos blocos do W1 e `widget-data` | X2, W1 | M | Nenhum código da extensão na página (teste: um `layout` com HTML é recusado); tokens medidos no teste M4; jornada e2e com o modelo simulado |
| **X4** `extension-panel` | Painel em `iframe` com a `APP_CSP`; métodos `ext/*` na ponte | X2, R6.10 | M | A página do painel não faz pedidos de rede; métodos sem capacidade recusados; captura em claro, escuro e vidro |
| **X5** `extension-triggers` | Gatilhos como rotinas com origem; `on-trigger`; regras sem supervisão | X2, R6.19 | S | Uma rotina de extensão aparece na Atividade, falha com motivo e pausa para aprovação |
| **X6** `extension-authoring` | `create_extension`, `test_extension` com *fixtures*, cartão de pré-visualização e instalação; três exemplos incluídos; `cortex-desktop ext test|pack` | X3, X5, R3.19 | M | 5 pedidos de extensão do conjunto de avaliação passam com Haiku 5.5; medido com Sonnet 5.5 e `local/mistral-5-nano`; uma execução sem supervisão nunca instala |
| **X7** `extension-share-file` | `.cortex-ext` com assinatura Ed25519, chave do autor no porta-chaves, chave fixada, cartão de importação com capacidades a zero, diferença de capacidades ao atualizar | X1, X2 | M | Pacote adulterado recusado; outra chave recusada; nada corre antes de Instalar; revisão de segurança |
| **X8** `extension-rust-template` | Modelo de projeto Rust, página de documentação, exemplo compilado no CI | X2 | S | O exemplo compila e passa `ext test` no CI |
| **X9** `extension-python-runtime` | Runtime Python partilhado, descarregado a pedido, que recebe o script como texto | X2, procura no dogfood | L | Tamanho e tempo de arranque medidos e escritos; um exemplo corre; só entra se o dogfood mostrar procura |
| **X10** `extension-catalogue` | Catálogo curado num repositório público revisto, consultado só a pedido | Decisão do dono (Q-X2) | M | — (`[!]` bloqueado) |

**Soma de X0–X8:** 3 S + 6 M = 21–36 dias (4,2–7,2 semanas). X9 (L) e X10 (M) ficam condicionais.

---

## 12. Onde entra no plano, e se algo tem de entrar antes da v1

**Ordem:** versão pessoal 1 → W1 e W2 (widgets) → R8.10 (juntar os mecanismos de ferramentas) com X1 → X2 → X3, X4 e X5 em paralelo → X6 → X7 → X8. As extensões vêm depois dos widgets porque o widget de uma extensão é um bloco do W1, e porque os widgets nativos dão já à pessoa normal a maior parte do valor (mapa, tempo, agenda) sem nada instalado.

**Antes da v1: nada é obrigatório.** O congelamento dos formatos (V1.2, desenho D6: "um campo novo no envelope é a versão 2, com migração") não é tocado:
- o pacote é um artefacto `tool` com `subtype: "extension"`, e o `subtype` é aberto por tipo (verificado no esquema v1);
- o manifesto vive no conteúdo do artefacto, não em campos novos do envelope;
- as concessões e o armazenamento são ficheiros do formato `toolkit` e de uma pasta nova, que depois da v1 entram com um passo de migração normal (que a V1.2 já sabe fazer);
- as capacidades novas (`storage`, `notify`, …) não entram no `capabilities` do envelope (que é um `enum` fechado: `Storage | Model | Connection`), ficam no manifesto.

O único passo recomendado antes da v1 é **X0**: uma linha de documentação que reserva o `subtype` e a pasta, para que ninguém os use para outra coisa.

---

## 13. Perguntas ao dono

| # | Pergunta | Valor por defeito enquanto não responde |
|---|---|---|
| Q-X1 | A caixa de areia e as extensões ficam no núcleo, e só a aprendizagem sozinha fica atrás da *feature* `self-improvement` (muda o âmbito da A4 e da R8.5)? | Sim |
| Q-X2 | Um catálogo curado de extensões, mais tarde? Precisa de quem reveja e reabre uma fonte de rede | Não, até haver procura e um revisor; só o ficheiro assinado |
| Q-X3 | Python como língua de extensões (um runtime de dezenas de MB descarregado a pedido) | Não, até o dogfood o pedir |
