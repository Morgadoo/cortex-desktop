# Acompanhamento

## Agora — 22/12/2026

- **Plano adaptado a 23/12** `[~]`: os pacotes já fundidos passaram a feitos e as suas alterações foram arquivadas. Entraram no plano a paragem para o dono testar e mudar de computador (V1.5, V1.6), o trabalho de 22/12 (R2.39–R2.43) e «Aprende isto» (R8.50). V1.3L vem agora antes de R13.2, porque a versão construída falhou onde a de desenvolvimento funcionava. `scripts/check_plan.py` conta os totais e corre na CI.
- **`web-search-wikipedia`** `[~]`: quando o Bing e o DuckDuckGo não dão nada e não há motor configurado, pergunta-se à Wikipédia, com os resultados marcados para a pessoa e para o modelo; nunca com o Privado ligado. Decisão do dono de 22/12; [pesquisa na web](docs/pesquisa-na-web.md). Faltam a revisão e a integração.
- **Correção `apps-blank-in-release`** `[~]`: nas versões compiladas para uso (release), as apps feitas num chat, os diagramas e os ficheiros de uma execução de código apareciam em branco, porque a regra de navegação recusava o protocolo da própria app nas molduras. Os comandos respondem só às páginas da própria aplicação: uma janela com comandos que mostre outra volta à sua. Visto na aplicação em debug; falta prová-lo numa release e correr as jornadas sobre ela.
- **`web-search-guide`** `[~]`: Ligações → Pesquisa na web explica como obter uma chave gratuita do Tavily, abre a página no browser e só guarda a chave depois de uma pesquisa de teste passar; o aviso de falha oferece o mesmo. A predefinição sem chave diz agora que falha muitas vezes. Com o Privado ligado nada disto aparece. Falta experimentar com uma chave verdadeira e a integração.
- **`long-outage`** `[~]`: se o serviço do modelo deixar de responder quando a resposta já tem passos feitos, o Cortex não perde esse trabalho. Continua a tentar, com intervalos que crescem até cinco minutos, durante uma hora. A linha diz desde quando não há resposta e quanto falta para a próxima tentativa, com «Tentar agora» e «Parar». O tempo é uma definição avançada, com «Não continuar a tentar» como opção. Uma primeira pergunta continua a falhar depressa, e nada disto se aplica a uma chave recusada, a uma conta sem saldo ou a um modelo não permitido. Um modelo de reserva entra primeiro. Uma resposta que começa e é interrompida pode ser cobrada de cada vez, por isso só é recomeçada duas vezes por passo: depois o cartão diz quantas vezes a ligação caiu, e o custo estimado conta no total do chat e nos limites. A espera não gasta o tempo do turno e resiste à suspensão do computador. Se o Cortex fechar, o chat oferece «Continuar» e não recomeça sozinho. Em Definições → Modelo, «Ativo» passa a dizer só o que se sabe da última chamada real («Ligado, sem resposta desde as 17:13»), com «Testar» ao lado e sem pedidos em segundo plano. Falta a revisão, a integração e o ensaio com uma suspensão real.
- **Correção `web-search`** `[x]`: sem motor configurado, o Bing respondia muitas vezes com páginas sobre outra coisa e o DuckDuckGo pedia uma verificação de robô; os resultados apareciam como fontes. Uma página só conta se responder à pergunta. Quando nenhum motor responde, a resposta diz que a pesquisa falhou e liga a Ligações → Pesquisa na web. A aplicação identifica-se como `Cortex/<versão>`. Proposta para a predefinição sem chave, por decidir: [pesquisa na web](docs/pesquisa-na-web.md). Fundido no #309.
- **Correção `git-folder-tools`** `[~]`: uma execução de código sem vigilância cuja pasta não pode receber as ferramentas de ficheiros e de shell (por exemplo, dentro de uma pasta `.git`) termina com a razão e código de saída 1, sem chamar o modelo; antes terminava como concluída sem ter feito nada. Nas jornadas, `run.sh` para se as portas estiverem ocupadas e diz por quem, e só as jornadas com um modelo real leem `CORTEX_TEST_PROVIDERS`. Falta a integração.
- **Por tratar:** ao fechar a aplicação à força a meio de uma resposta, volta menos texto do que o que se via (visto com um modelo real: 117 de 392 e de 280 caracteres).
- **R8.49 `ui-rounds`** `[~]`: rondas de melhoria e simplificação da interface, [pedidas pelo dono](docs/visao-do-dono.md#uma-interface-que-melhora-a-cada-ronda-22122026). Primeira ronda feita no ramo: o cabeçalho do chat, a pergunta fixa e o botão para o fim deixam de partir ou tapar texto; a página fica onde a pessoa a deixou; uma aplicação alterada abre na própria aplicação, com as linhas alteradas a um botão de distância (`result-first-review`); um passo parado diz que parou, sem vermelho; um chat novo aparece logo na lista; as competências, a ordenação e o servidor local estão nas cinco línguas; os modelos da pessoa vêm primeiro; um projeto vazio explica o que ali aparece; o painel lateral cabe numa janela estreita. Falta a revisão, a integração e a segunda ronda.
- **`unfinished-replies`** `[~]`: o que uma resposta já escreveu fica guardado ao fim de cerca de um segundo, mesmo que o modelo se cale a seguir (reproduzido na aplicação: perdia-se). Os chats temporários deixam de escrever a resposta incompleta no disco. Um chat cuja resposta falhou, ao ser reaberto, também oferece «Usar outro modelo» e lembra o modelo que falhou. O texto incompleto sai do disco quando o chat é apagado de vez; fechar ou parar uma resposta deixou de ser mostrado a vermelho; e, logo ao abrir o Cortex, já não se oferece configurar um fornecedor enquanto a lista de modelos não chega (uma mensagem enviada entretanto espera por ela). Falta a integração.
- **R13.39 `one-prompt-loop`** `[~]`: ideia do dono registada na [visão](docs/visao-do-dono.md#o-mesmo-modelo-um-resultado-cada-vez-melhor-22122026). O mesmo modelo e a mesma frase devem dar um resultado cada vez melhor. Os primeiros passos do motor fazem com que uma aplicação pedida numa frase abra no Cortex: antes abriam 5 de 15 resultados, agora 12 de 12. Uma página que ficaria na mensagem ou na pasta do chat passa a ser uma aplicação, e uma resposta cortada pelo limite do modelo continua em partes. Falta experimentar o resultado antes de o entregar, medir o esforço do modelo e fundir.
- **Correção `run-programs-and-folder`** `[x]`: no Linux, com bubblewrap, o código que o assistente corre nos chats, nas rotinas e nos agentes vê os programas e os ficheiros do sistema de que precisa e a sua própria pasta. A lista é a dos comandos das tarefas de código e segue os atalhos do Fedora Silverblue, do Bazzite e do NixOS. O Python e o Node.js instalados com `pyenv`, `nvm`, `uv` ou Homebrew vêm com as suas bibliotecas, e o `pip` e o `npm` continuam a instalar no ambiente do agente. Se a lista não puder ser feita, o código não corre. Falta experimentar o `matplotlib`. Fundido no #307.
- **Correção `queued-message`** `[x]`: o que escreves durante uma resposta já não se perde. Se a resposta falhar, for parada, chegar a um limite ou o Cortex fechar, a mensagem fica por cima da caixa e podes enviá-la, editá-la ou removê-la. Nunca é enviada sozinha nesses casos. O texto que ainda não enviaste também fica guardado enquanto escreves, incluindo num chat novo. Numa conversa temporária, nada do que escreves fica no armazenamento da janela, nem a primeira mensagem. A caixa passa a dizer o que acontece: Enter junta à tarefa e Alt+Enter envia quando ela acabar. Ao reabrir um chat sem resposta, o cartão diz se a resposta falhou e porquê, se a paraste ou se o Cortex fechou. O percurso `draft-recovery` fecha e reabre a aplicação a meio de uma resposta. Fundido no #308.
- **`blocked-model`** `[x]`: quando uma resposta falha por um motivo que outro modelo resolve (sem saldo, limite, sem acesso, modelo ou região não permitidos, serviço com problemas ou sem responder), o cartão oferece «Usar outro modelo». A lista mostra os modelos pelo nome, primeiro os que a pessoa configurou, marca o que falhou e continua a mesma resposta; o modelo por omissão não muda. Com o modo Privado ou num chat confidencial só aparecem modelos deste computador. Uma conta sem saldo deixa de ser tentada outra vez e passa logo para o modelo de reserva ou para o cartão. Fundido no #308.
- **Testes com um modelo real** `[x]`: as jornadas `checklist`, `multitask`, `adapt` e `code` correram em Linux com o Claude Haiku 5.5. `checklist` passou nos dois temas. `adapt` passou, sem a parte de aprendizagem, que esta compilação não inclui. `code` e `multitask` tinham pressupostos desatualizados sobre a app e sobre a rapidez do modelo; foram corrigidas sem retirar verificações e passaram. Fundido no #308.
- **Correção `provider-errors`** `[x]`: um erro do serviço de modelos passa a ser lido pela mensagem antes do estado. Uma conta sem saldo (também com HTTP 403, 429 ou 503) deixa de aparecer como chave recusada; modelo ou região não permitidos e limites de pedidos têm frases próprias. O cartão, os avisos e a notificação mostram a frase da aplicação nas cinco línguas; o texto do serviço fica em «Detalhes» e em «Copiar detalhes», sem chaves, tokens nem endereços privados. Não muda nenhum requisito (cumpre «A failed reply says what happened and what to do»), por isso não há alteração OpenSpec. Fundido no #306.
- **Correção `app-mouse-capture`** `[x]`: uma app feita num chat (um jogo na primeira pessoa) passa a poder capturar o rato depois de clicares nela, no chat, no painel, na vista ampliada e na janela própria. Esc devolve o rato sem fazer mais nada no Cortex, e uma linha por cima da app diz isso. O WebKitGTK concedia qualquer pedido, o que deixava a app voltar a capturar logo a seguir ao Esc: o Cortex só concede agora um pedido feito logo após um clique real. As interfaces de servidores MCP continuam sem esta permissão. Limites: não há ecrã inteiro nem armazenamento na app, e com o rato capturado as setas e o Espaço ainda podem deslocar o chat se a app não os travar. A jornada `app-mouse` passou em Linux com um modelo simulado. Fundido no #308.
- **Correção `one-live-app`** `[~]`: num chat só corre uma cópia de uma app, a mais recente. Os outros cartões ficam numa linha baixa com o título, a versão e o botão discreto «Executar esta versão», que para a que estava a correr, sem deslocar o que estás a ver. Uma resposta redesenhada ou terminada já não volta a carregar a app. Um cartão atrás do painel, de uma caixa de diálogo ou da janela própria não arranca outra cópia; uma cópia já usada fica escondida e conserva o estado. Limite: correr outra versão, ou chegar uma versão nova, perde o estado da anterior até a alteração `app-storage` existir. Falta a integração.
- **Correção `headless-terminal`** `[x]`: numa execução de código sem vigilância dentro de um contentor, o modelo volta a ter `terminal_start`, `terminal_read` e `terminal_stop`, que o pedido ao modelo já mandava usar, e um servidor deixado a correr deixa de ser terminado no fim da execução. Numa worktree neste computador nada muda: sem terminal, e o que ainda corra é terminado. Verificado no Linux com um modelo simulado; falta o ensaio num contentor real. Fundido no #306.
- **R13.7b `attempt-check`** `[x]`: quando o assistente dá uma tarefa de Código por terminada, a app corre o comando de testes do projeto, isolado e sem rede, com as mesmas autorizações dos outros comandos. O comando vem do `cortex.json` da cópia principal ou é o habitual do projeto, depois de o escolheres. O resultado fica ligado aos ficheiros exatos: uma alteração posterior deixa-o desatualizado. Uma falha dá uma só correção, dentro dos limites do turno. Testes alterados ficam assinalados. Com Bubblewrap, `npm test` e `cargo test` correram em Automático sem pedir autorização. Limites: não distingue falhas antigas de novas; sem rede, um teste que não consegue importar um pacote conta como falha. A jornada `attempt-check` corre sem chave e entra na CI. O percurso `code` não correu, por exigir um modelo real. macOS e Windows ficam adiados por decisão do dono de 22/12. Fundido no #305.
- **Correção `retry-notice`** `[x]`: quando o serviço do modelo não responde, a linha «A pensar…» passa a dizer que o Cortex está a tentar outra vez, qual é a tentativa e quanto falta. Um serviço ocupado tem palavras próprias. A linha volta ao normal com a resposta, e Parar funciona também durante a espera. O aviso mantém-se ao sair do chat e ao reabrir a janela, e aparece em Atividade, em Hoje e na linha de cada subagente. O número de tentativas e as esperas não mudaram. Os dois passos novos do percurso `everyday` falham na versão anterior. Fundido no #306.
- **Correção `animation-isolation`** `[x]`: as animações (`make_animation`, só com `media-extra`) seguem as regras de `run_code` em todos os modos de aprovação e o cartão mostra o código. Com bubblewrap, são desenhadas sem rede e só veem a sua pasta. O HyperFrames e o browser que usa são descarregados à parte, uma vez, com somas de verificação dos pacotes e depois da verificação de rede. Com o Privado ligado não há transferência, e sem bubblewrap nada é desenhado. Imagens e tipos de letra da Web deixam de carregar; o modelo é avisado. No Linux, uma composição HyperFrames (WebM e GIF) e uma cena ManimGX sintéticas foram desenhadas pelo código da aplicação, sem rede. O MP4 do HyperFrames não foi verificado, porque o FFmpeg do ambiente de testes não tem codificador H.264. Na aplicação Linux compilada com `media-extra`, a jornada `animation-card` confirmou o cartão nos temas claro e escuro, a recusa sem ficheiros criados e o bloqueio do Privado sem cartão. Não corre na CI. A verificação de rede passa a detetar `npx`, `uvx` e semelhantes. Fundido no #304.
- **Alertas de dependências** `[x]`: a ferramenta de desenvolvimento do OpenSpec passa a usar `tar` 8, e o Mermaid e o Marp usam o mesmo `katex` da app. Ficam `zip` 8.6 (vem do `docx-rs`, que só escreve ficheiros) e `glib` (vem do GTK 3 do Tauri), justificados em `docs/releasing.md`. Fundido no #306.
- **Só Linux, por agora** `[x]`: por decisão do dono, a CI deixa de compilar para macOS e Windows em cada alteração. Uma corrida manual ou a variável `CI_ALL_PLATFORMS` repõe essas compilações. O macOS do `master` tinha falhado por falta de máquinas no GitHub, sem chegar a compilar. PR #297 fundido como `0d7d013d`.
- **Correção `browser-local-files`** `[x]`: `browser_view` e `browser_act` só abrem páginas `http` e `https`, nunca ficheiros locais. O endereço inicial e cada `goto` são verificados antes do primeiro passo. A página onde o browser fica depois de cada passo também é verificada. Com o Privado ligado, as duas ferramentas pedem autorização à verificação de rede comum e só abrem páginas deste computador. O browser arranca então sem acesso ao exterior e com um perfil separado. Definições ilegíveis contam como Privado ligado. `scripts/check-network.py` passa a ler o código depois dos módulos de teste e a detetar o arranque do browser. Os testes com browser real passaram no Linux com o Edge e o Chromium. PR #302 fundido como `04650ad9`.
- **R5.10c `routine-webhook-scope` (P0.1)** `[x]`: o webhook de uma rotina só recebe a resposta final se a execução foi verificada, se o chat guardado ainda termina nesse mesmo turno e, com agente, se os resultados foram publicados e relidos. Limite, falha, cancelamento ou chat alterado entretanto enviam só como terminou. Chat temporário, leitura confidencial ou restrita e identidade duvidosa não fazem nenhum pedido. O envio é único, sem redirecionamentos, e o endereço não fica no registo. Reutiliza a origem por versão de R6.20a e o motivo de paragem de R13.4a. Em Linux passaram os testes dirigidos com um recetor local e os percursos `everyday` e `routine-versions`. Este último confirmou na aplicação duas entregas com resposta e uma falha sem conteúdo. A verificação completa deu 2423 testes Rust sem falhas (20 ignorados) e 869 da interface e dos scripts. PR #299 fundido como `88b29657`. macOS e Windows adiados por decisão do dono de 22/12.
- **R13.1b `repo-eval-cases`** `[x]`: executor em `e2e/harness-bench/repo_eval.py` e quinze casos históricos, todos provados no Linux (falham no commit de partida e passam com a correção; dois precisam de Rust). Testes do executor com um agente falso. Em 22/12 correram duas rondas com o Claude Haiku 5.5: 30 tentativas em 30 passaram ([resultados](docs/medir-o-agente.md#10-casos-deste-repositório-r131b)). O modelo local da tarefa 4.1 da alteração OpenSpec não correu. PR #298 fundido como `25323c7ef`.
- **R6.20a `run-output-origin`** `[x]`: PR #292 fundido como `448cca17`; CI do `master` `50958633538` verde. A alteração OpenSpec foi arquivada e o plano atualizado.
- **R6.20b `open-run-output`** `[x]`: em Hoje, «Mais resultados» mostra só os ficheiros da execução escolhida. A página do agente tem uma barra por execução e mantém as das conversas normais. Cada botão abre a versão gravada, mesmo que o ficheiro tenha mudado depois, e Voltar devolve o foco ao mesmo botão. Um resultado privado ou apagado é explicado sem abrir outro. Depois de reiniciar, uma rotina terminada deixou de aparecer em duplicado e sem relatório. Em Linux, a jornada `open-run-output` fez o percurso só com teclado, com um modelo simulado, antes e depois de reiniciar: três execuções, cinco resultados cada, dois com o mesmo nome. Capturas revistas em claro, escuro, janela estreita e árabe. A lista `ci` das jornadas passou inteira (100 passos), além de 2413 testes Rust, 897 da interface e 11 dos scripts. Voltar não tem atalho próprio: chega-se ao botão da barra lateral com Tab. PR #300 fundido como `8762ecb9`. Os ensaios em macOS e Windows ficam adiados pela decisão do dono de 22/12.
- **R13.4a `turn-limit-details`** `[x]`: PR #291 fundido como `76452fa5`; CI do `master` `50942944498` verde.
- **R3.15 `agent-provider-profile`** `[x]`: ramo do PR #290 atualizado com o `master`. A revisão de segurança corrigiu quatro falhas. O Claude Code e o Codex atuais comunicam uma sessão perdida de forma diferente da esperada, e a conversa ficava bloqueada. Uma falha de rede momentânea terminava o turno do Codex. Com uma chave partilhada, o Codex não conseguia iniciar a sua caixa de areia, porque a cópia do programa não tinha nome. Um `.codex/.env` podia enviar a chave para outro servidor. Os formatos foram confirmados com os programas reais, sem rede nem conta. Quem não tem sessão iniciada no Claude, Codex, Gemini ou num agente ACP lê agora em que agente a deve iniciar, e a conversa com o agente mantém-se. A forma do Gemini vem do código-fonte, por não estar instalado. As pastas próprias do Claude e do Codex passam aos agentes que usam a sua própria conta, e nunca aos que recebem uma chave do Cortex. A lista e o pedido de autorização mostram o nome do agente em vez da referência interna, com frases curtas, e cada botão diz o que faz. Os avisos de que um agente recomeçou a conversa passam a aparecer traduzidos, e um teste falha se voltarem a divergir. Limites conhecidos: nestes agentes, o Git por SSH falha quando a chave só está no agente SSH, e as redes que exigem um proxy não funcionam. O ramo inclui também as alterações pendentes de #299, #278, #277, #300, #301, #302, da recuperação de artefactos e de #289. Antes destas últimas alterações, em Linux passaram o Clippy, 2420 testes Rust (20 ignorados), 869 da interface e dos scripts, a validação OpenSpec e 64 passos em sete percursos. A bateria e os percursos da revisão final ficam registados no PR. Na primeira execução falhou um teste do servidor local de modelos, alheio a este ramo. Passou em oito repetições e na suite completa seguinte. Faltam a CI e um turno com uma chave real. macOS e Windows ficam adiados por decisão do dono de 22/12. Fundido no #290.
- **R13.33 / R6.11b — correção `canvas-recovery`** `[x]`: o chat já não repete o mesmo erro ao criar um artefacto. Com o armazenamento bloqueado, para na primeira falha. Sem conteúdo, para à terceira tentativa. A resposta diz a causa uma vez (sem cofre predefinido ou cofre indisponível) e «Continuar» só volta a pedir ao modelo quando a gravação for possível. Reutiliza os motivos de paragem de R13.4a e os textos do cofre do PR #293. Bateria local verde em Linux (862 + 11 testes da interface, 2421 de Rust, zero falhas) e os 14 percursos da CI passam, com 90 passos. O percurso novo `canvas-recovery` usa um cofre privado: sem cofre predefinido, sem serviço, reparação, um «Continuar» que guarda uma só versão cifrada, reinício e três tentativas vazias. PR #303, integrado no `master` com o #289 (`f03416cf`). Verificações em macOS e Windows adiadas pela decisão do dono de 22/12.

## Agora — 21/12/2026

- **R3.15, validação do motor** `[x]`: a CI de #290 esgotou a pilha ao avaliar uma ferramenta dentro de outro turno. Reproduzido com 1 894 400 bytes de pilha. O estado de arranque do agente externo passa a ser alocado apenas nesse caminho. O mesmo ensaio, Clippy e 2321 testes Rust passaram localmente, sem aumentar o limite da CI. A CI passou e o PR #290 foi fundido.

- **R3.15 `agent-provider-profile`** `[x]`: em Código → Agentes externos, nas opções avançadas, cada autorização dura até saíres do Cortex. A revogação aplica-se aos próximos arranques. Só a CLI do Claude pode usar o `llama-server` de chat já em execução. No Linux, passaram 2321 testes Rust, o Clippy, 813 testes da interface e dos scripts, 161 verificações OpenSpec e 61 passos na aplicação, incluindo os 23 de Projetos após o #283. O novo teste de Código reproduziu a perda de foco ao fechar o diálogo com animações. Após a correção passaram os 11 passos, incluindo cancelar, autorizar e revogar com um executável simulado, sem o iniciar. O estado atual está na entrada de 22/12. Fundido no #290.

- **R1.13 e R1.14 em conjunto** `[x]`: a sugestão de nota só carrega o editor quando é aceite. A Atividade reutiliza as linhas na página carregada a pedido. A primeira revisão do #289 passou a CI. Após o #282, passaram localmente os 165 itens da validação estrita do OpenSpec, os 807 testes da interface e os 9 dos scripts. PR #289 fundido como `f03416cf`.
- **Ensaio anterior:** passaram os 162 itens da validação estrita do OpenSpec e as 63 verificações dos percursos de CI na aplicação Linux. Nesse percurso, o fotograma com o botão de boas-vindas surgiu 611 ms após o início da navegação. É uma amostra isolada. As [medianas de arranque](docs/performance.md#r113-startup) vêm de três perfis novos por versão.
- **Totais por fase:** contados das linhas do plano por `python3 scripts/check_plan.py`. Ver o [quadro](docs/plano-de-implementacao.md#totais-por-fase).

- **R2.32a `live-thinking`** `[x]`: «A pensar…» abre durante a espera. O primeiro fragmento partilhado substitui a explicação e os seguintes acrescentam texto sem recriar o controlo. Passaram tipos, lint, compilação da interface, traduções, 809 testes web, 9 de scripts e 162 verificações OpenSpec. No WebKitGTK isolado, com eventos simulados, confirmei abertura antes do primeiro fragmento, foco estável, fecho, reabertura e resposta direta sem etapa fictícia. Em 22/12, sobre o `master` atual, uma nota de encaminhamento que chegue durante a espera passou a ficar por cima da mesma linha, em vez de a substituir por «Working». No Linux passaram os percursos `everyday` (com um passo novo de resposta lenta, no modelo de teste) e `first-run`. A nota foi confirmada com um evento emitido à mão na aplicação real. macOS e Windows ficam adiados pela decisão do dono de 22/12. PR #301 fundido como `c9b79d54`. Falta a prova com fornecedor real.
- **R2.35 (#277)** `[x]`: a vista de alterações volta a identificar a revisão. O percurso de Projetos abre o separador Agentes e verifica o projeto do rascunho pelo nome e pelo identificador. Se falhar a mudança de projeto durante uma atualização da lista, o foco regressa a «Mais». Na aplicação Linux passaram os 23 passos de Projetos e os 10 de Código sem rede. Passaram também 807 testes da interface, 9 dos scripts e 159 validações OpenSpec. Em 22/12, depois de juntar o `master`, passaram 866 testes da interface, 11 dos scripts, 2411 testes Rust (20 ignorados) e, na aplicação Linux, os percursos de Projetos, tarefas em paralelo, Código sem modelo e uso diário. PR #277 fundido como `5b0eec61`.
- **R8.29 `design-system-doc`** `[x]`: guia ligado em `AGENTS.md`, catálogo WebKitGTK com 14 componentes e glossário usado pelo tradutor. Linux: temas claro e escuro, 360 px e árabe RTL. Verificadas as associações dos campos, a navegação por teclado, a redução de movimento e a superfície de vidro. Passaram 61 verificações em sete percursos na aplicação, 822 testes da interface e dos scripts, dois do glossário e 2287 em Rust (19 ignorados). PR #286 fundido como `799ba447`. Falta a revisão com leitor de ecrã. macOS e Windows ficam adiados pela decisão do dono de 22/12.

- **R6.20a — verificação local** `[x]`: em `613927fe9`, uma falha a guardar o relatório elimina apenas a entrada pendente do calendário. Passaram 2298 testes Rust, 805 da interface, nove dos scripts e 64 passos Linux, além do Clippy, tipos, traduções e 162 verificações OpenSpec. Na combinação isolada com R13.4a (`ce5384f5c`), passaram os dois percursos com reinício e, após a correção do calendário, 50 testes dirigidos. A rotina mantém o seu identificador, distinto do da tentativa. PR #292 fundido como `448cca17`.

- **R6.20a `run-output-origin`** `[x]`: o relatório e os ficheiros guardam a versão de cada execução, mesmo quando o conteúdo coincide. Os testes recuperaram cinco resultados depois de apagar a atividade temporária e recusaram origens contraditórias. Em Linux, `e2e/user-journeys/run.sh routine-versions` executou a mesma rotina duas vezes na mesma conversa com um modelo simulado, mudou o nome do agente e o esforço e reiniciou a aplicação. A consulta local devolveu as duas versões certas e rejeitou as duas combinações trocadas. Sem novos textos na interface. PR #292 fundido como `448cca17`. macOS e Windows ficam adiados pela decisão do dono de 22/12. A escolha do quinto resultado por teclado fica em R6.20b.
- **Verificação local de R13.4a:** passaram 2291 testes Rust (19 ignorados), 815 da interface, 9 dos scripts, 162 validações OpenSpec e 64 passos na aplicação Linux. Com preço configurado e 9 dólares já gastos de 10, o aviso conservou o saldo inicial de 1 dólar e o custo de 1,25 após alterar o orçamento. Sem preço, distinguiu a estimativa de 1,50. Verificados os temas claro e escuro com dados simulados. Ainda não testei a interface no macOS nem no Windows.

- **R13.4a `turn-limit-details`** `[x]`: no Linux, após reiniciar a aplicação em `eb28d66ea`, a mesma tentativa aparecia em «Precisa de ti» e como concluída. A correção identifica a tentativa pelo registo e pela conversa. Hoje, Atividade e quadro mostram o motivo da paragem uma só vez. Com o modelo de teste, confirmei o limite de custo de 1 dólar, o de 10 passos, o de um minuto e o saldo mensal após reiniciar, sem alterar ficheiros. «Continuar» mostrou os novos limites e retomou a mesma tarefa uma vez. Sem saldo mensal, a ligação abriu o agente certo, sem retomar. Passaram os testes de cache, gastos dos subagentes e pedidos de retoma simultâneos. PR #291 fundido como `76452fa5`.
- **R2.9a `welcome-compatible-server`** `[x]` — Se a chave já ficou guardada, repetir a seleção ou o carregamento do modelo não volta a gravá-la. A configuração inicial só avança depois de confirmar o servidor e o modelo predefinido. Na cópia isolada com os mesmos ficheiros passaram a verificação de tipos, o lint, a compilação da interface, as traduções, 811 testes da interface e nove dos scripts. Os seis testes do servidor incluem a saída durante a gravação, a troca de destinatário e a recuperação de falhas parciais. PR #293 fundido como `d2447122`.
- **Erros de R2.9a** — A verificação do servidor devolve `ChatError` e o comando converte o erro no código que a interface reconhece. Passaram `cargo fmt --all --check`, a regra dos tipos de erro, as verificações de camadas, rede e estado global e a geração de comandos em modo de verificação. Falta repetir os testes Rust após esta alteração e executar a medição completa num ambiente com npm.
- **Verificação de R2.9a** — Antes desta correção passaram dez testes Rust e nove passos Linux com um servidor de teste. O primeiro chat e o seguinte, após reinício, usaram o endereço e modelo verificados. A apresentação foi revista em português e árabe no WebKitGTK. Falta repetir o percurso após a correção, integrar a orientação do cofre, concluir as verificações finais e validar em macOS e Windows.
- **R2.24b `image-endpoint`** `[x]` — Reproduzido «File Not Found» com um servidor de Chat simulado. No binário Linux atualizado passaram cinco verificações da escolha do serviço. Trocar de endereço ou remover o servidor local escolhido não ativa outra nuvem, mesmo após guardar alterações de voz. Uma nova escolha explícita volta a permitir gerar imagens. PR #294 fundido como `37a2aa75`.
- **Testes de R2.24b** — Passaram 14 testes Rust de `multimedia::media::tests` e quatro verificações Linux em português. Sem modelo, premir Enter duas vezes preservou o texto e o anexo sem envios. Para 404 e 405, um lote de quatro imagens seguido de uma reformulação no mesmo turno fez um único pedido HTTP em cada caso. O estado HTTP determina o erro. Confirmada a pré-visualização após reinício. O WebKit omitia a descrição do segundo cartão em `element.text`. Com `innerText`, passaram os cinco passos do percurso inglês, incluindo a chamada reformulada para cada estado HTTP.
- **Privado em R2.24b** — Os cartões usam o leitor comum dos códigos de bloqueio. Uma recusa `[privado-blocked:media]` preserva a opção de copiar a descrição e não mostra a ação de trocar de modelo. Passaram quatro testes dirigidos com esbuild e GJS, incluindo recusas em lotes parciais. Verificados também o cartão com DOM simulado, tipos, Biome e traduções. Após a alteração passaram 809 testes da interface, nove dos scripts e 62 passos Linux. No mesmo binário passaram ainda cinco verificações da escolha do serviço, cinco passos em inglês e quatro em português. Revistas as capturas do rascunho, do erro 404 e da pré-visualização.
- **Integração de R2.24b** — Antes de juntar os ramos, passaram 163 validações OpenSpec, a geração de tipos, o Clippy e 2 295 testes Rust, com 19 ignorados. Na integração com os recibos, `make_images` mantém o bloqueio por turno, verifica o servidor com `Operation::Image.check` e usa `connect_from` com a configuração que determinou o destino. Passaram os 21 testes Rust dirigidos. Em Privado, cada lote de quatro imagens para um endereço externo produziu uma única recusa no registo, sem descrição, caminho ou nome do modelo. O teste usa uma credencial fictícia apenas no processo isolado. Faltam a validação completa do ramo combinado, a CI e os ensaios nativos em macOS e Windows.

- **R2.24a `fit-chat-images`** `[x]`: no WebKitGTK isolado, colar, escolher e arrastar o mesmo PNG 4K produziu uma cópia de 7 090 042 bytes (original: 15 941 712). Confirmados o enquadramento, a transparência, a orientação de um JPEG, a ausência de pedidos antes do envio e a correspondência entre a pré-visualização e o pedido ao modelo de teste. Passaram 25 testes Rust dirigidos, incluindo as fronteiras dos 8 MiB antes de reservar o turno. A recuperação de rascunhos aguarda o evento `submitted` após a gravação. Uma recusa antes da gravação repõe o texto e os anexos e retira a mensagem provisória. Passaram seis testes dirigidos via esbuild e GJS com adaptadores locais, a verificação de tipos da webview, o Biome dirigido e o rustfmt dos ficheiros alterados nesta etapa. Concluído depois e fundido no PR #294 (`37a2aa75`). O Toolbox não conseguiu obter a versão do Podman e o Node não está disponível no anfitrião.
  - Extraída a função `popOptimistic` para retirar apenas o último pedido provisório do utilizador. Passaram os testes de reversão e o limite de tamanho de `chat-view.ts`.
  - Ensaio isolado de R2.24a, R2.24b e recibos sobre `ec2ac556a`: 826 testes da interface, nove dos scripts e 169 validações OpenSpec. Na aplicação Linux passaram 4 passos de anexos, 5 de geração, 10 de utilização diária e 3 de recuperação. Uma recusa provocada antes da gravação preservou a imagem otimizada, a nota e o texto escrito entretanto. O reenvio manual fez um único pedido com a mesma imagem. O primeiro arranque do percurso diário falhou ao iniciar o GTK no ecrã virtual. O percurso passou num novo ecrã com o mesmo executável. Falta integrar e verificar a revisão final.

- **R6.11b `audit-coverage`** `[x]`: a janela e a CLI usam a mesma cadeia de recibos cifrados. Os testes confirmaram 48 registos sem duplicados em dois processos, recuperação após interrupção e bloqueio do envio sem chave. Se um restauro misturar chaves, a aplicação bloqueia a escrita antes de converter os ficheiros. A confirmação do anexo e o recibo usam o mesmo destino de voz. Depois de uma leitura confidencial, a pesquisa no projeto usa apenas palavras-chave. No ramo conjunto com R5.10b, R2.24 e Hex passaram o Clippy, 2342 testes Rust, mais 11 com `media-extra` e 143 com `local-models`, 815 testes web e dos scripts, 164 verificações OpenSpec e 61 passos na aplicação Linux. PR #294 fundido como `37a2aa75`, já com a R5.10b.

- **R5.10b `confidential-outputs`** `[x]`: proteção no motor comum à janela e à CLI, incluindo o resultado da primeira leitura e a delegação local. Limites em `docs/network.md`. PR #294 fundido como `37a2aa75`.
- **R2.24 `attachment-receipt`** `[x]`: ficha do anexo, leitura local e confirmação do destinatário da transcrição. Testes da interface e OpenSpec passaram. PR #294 fundido como `37a2aa75`.
- **R13.38 `cortex-benchmark`** `[ ]` — [Proposta e ensaios exploratórios](docs/cortex-benchmark.md) de SQL, pesquisa em fontes fictícias e interface. O catálogo dá um exemplo para cada um dos 18 domínios. O piloto prevê três tarefas em cada um de seis domínios. Falta rever a seleção, completar os 18 contratos e validar os limites e os testes independentes. O piloto ainda não começou. Não há resultados oficiais.
  - O documento distingue as imagens dos testes isolados de clique em WebKitGTK e da cadeira de 46 vóxeis dos diagramas sintéticos da escada, do xadrez e do movimento.
- **R13.37 `visual-goal-check`** `[~]` — [Protótipo privado](docs/visao-do-dono.md#construir-a-partir-de-uma-imagem-e-testar-o-resultado-21122026) concluído, sem integração no Cortex. À primeira tentativa, os três ícones superaram a meta provisória de 90% de IoU. O Codex reproduziu os 46 cubos da cadeira e, após a remoção de uma perna, repôs os quatro pés com base no diagnóstico. Faltam os testes interativos no jogo, a validação com exemplos reservados e os limites das tentativas.
- **CI Rust** `[x]`: o limite de 60 minutos interrompeu o PR #279 na verificação dos tipos e o #286 ao guardar a cache, já depois dos testes. Proposto um limite de 90 minutos só para esta tarefa. Mantêm-se todos os passos, os filtros e os restantes limites. PR #288 fundido como `88ee29d9`, com a CI do `master` verde.

- **Foco em Conversas (#276)** `[x]`: reproduzi a perda de foco ao atualizar a lista durante a escolha de projeto. O botão «Mais» mantém o foco mesmo quando não é possível guardar. Passaram os 23 passos de Projetos na aplicação Linux e os 809 testes da interface e dos scripts. PR #276 fundido como `30ccfe47`.

- **R2.38 `action-cards-v2`** `[x]`: exportação local e ligação ao calendário, com o rascunho da nota disponível durante a criação do cofre. Passaram 800 testes da interface, 9 dos scripts e 11 percursos na aplicação, incluindo o cancelamento da configuração sem perder os rascunhos. PR #276 fundido como `30ccfe47`.

- **Chaves dos fornecedores** `[x]`: a configuração inicial e as Definições de modelo e voz explicam como escolher ou criar o cofre predefinido do sistema e desbloqueá-lo. As falhas de acesso ao cofre e os erros do servidor têm mensagens distintas. Traduções em cinco línguas e testes com erros simulados. As verificações correram depois sobre o ramo combinado. PR #293 fundido como `d2447122`.

- **Conversas → Projetos** `[x]`: ao voltar de um projeto, cada visita à lista recupera o seu filtro. Se a associação falhar, o foco regressa ao botão que abriu o menu, mesmo após redesenhar a lista. Reproduzida a perda do filtro com duas navegações no mesmo fotograma; 23 passos de Projetos passaram na pré-visualização corrigida. A CI da correção isolada passou no #283, fundido como `93404d3f`.

- **R3.14 `acp-registry-catalog`** `[~]` #281: catálogo a pedido em Código, confirmação por agente, npx, uvx e binários verificados. Ensaios com dados simulados e capturas no WebKit. Falta verificar uma tarefa com um agente real nos sistemas suportados. O PR #281 foi fundido como `76d5173f`.

- **R3.16 `default-agent-name`** `[x]` #282: «Nova tarefa» recupera o agente do repositório neste dispositivo. Confirmados o regresso ao Cortex quando o agente está indisponível e a escolha para uma só tarefa. Passaram as sete verificações na [revisão](https://github.com/Morgadoo/cortex-desktop/actions/runs/50792718342) e [após a fusão](https://github.com/Morgadoo/cortex-desktop/actions/runs/50796671008) em `eb28d66ea`.

- **R7.2 `voice-latency-metrics`** #285: diagnóstico avançado dos últimos 100 turnos, com percentis por etapa e opção de limpar. Passaram os testes com eventos sintéticos e a [CI após a fusão](https://github.com/Morgadoo/cortex-desktop/actions/runs/50782569371). Falta medir com voz real se o intervalo até ao primeiro som é inferior a 800 ms.

- **R7.17 `hex-client`** `[x]`: ditado opcional pelo adaptador local do Hex, com chave própria. Passaram 2291 testes Rust (19 ignorados), 813 da interface e dos scripts e 61 verificações em sete percursos Linux. Testados com áudio sintético o envio local e a recusa de redirecionamentos; verificada em WebKitGTK a seleção nas definições avançadas. PR #294 fundido como `37a2aa75`. Falta confirmar o percurso completo com o adaptador real.
### R13.38a `progressive-bench` — 21/12/2026 `[x]`

Em Linux, o avaliador aceitou os 18 controlos positivos e rejeitou os 18 negativos. A linha de comandos produziu exportações e relatórios idênticos em execuções repetidas. Passaram 11 testes Python, 164 validações estritas do OpenSpec, 805 testes da interface, nove dos scripts, a formatação Rust e as verificações estáticas.

Num ensaio sintético sem ferramentas, com uma sessão nova por nível, o Codex acertou 6/6, 6/6 e 5/6. Após receber `wrong_tie_break`, corrigiu o quinto movimento do robô e chegou a 18/18. Resolveu também uma grelha inédita de 44 movimentos, avaliada à parte. Estes resultados são exploratórios. PR #295 fundido como `b681a3c9`. Os testes nativos em macOS e Windows ficam adiados pela decisão do dono de 22/12.

## Registos de 20/12/2026

As contagens e os pedidos de revisão abaixo refletem o estado de cada ramo à data do registo. A [recontagem de 21/12](docs/plano-de-implementacao.md#totais-por-fase) reúne os pacotes de todos os ramos incluídos no plano.

- **CI Linux (21/12)** `[x]`: incluir Chat nas cinco secções básicas e fechar a configuração do modelo após recarregar um perfil sem modelos. Ensaios locais sobre #272: Projetos 23/23, dia local 3/3. PR #273 fundido como `b48eb849`; a CI do `master` ficou verde depois do #275.
- **R8.38a `project-rules-vault`:** o glossário, as regras e a conversão de decisões usam apenas a pasta das Notas do projeto. Os testes cobrem a troca de pasta, a desassociação e o isolamento entre projetos. Faltam a revisão e a fusão.

- **R2.38 `card-flash`** `[x]`: passaram nove testes integrados e o ensaio local `measure_flash_paraphrases` com Decider Flash v1.3 Q4_K_M. Nas oito paráfrases fixas em português e inglês, 0/8 com o método lexical e 7/8 com o Flash. Na pesquisa por bilhetes de comboio, o filtro manteve a conversa e o nome do ficheiro e excluiu a receita. Demorou 13,91 s no processador, acima dos 8 s iniciais. Só a pesquisa aceite passa a dispor de 60 s. PR #276 fundido como `30ccfe47`.
- **`plan-backlog`:** decisões de 20/12 registadas em R2, R4, R7, R8, R13 e R15; R13.4f em curso noutro ramo. Aguarda revisão.
- **R0.13 `ci-win-whisper`** `[x]`: verificada localmente a alteração da configuração do Cargo na CI do Windows. PR #272 fundido como `847c2eee`; o Clippy e a compilação com `self-improvement` passaram no Windows (execução `50741472928`).

- **T5 `ci-rust-cleanup`** `[x]`: testei a resolução dos comandos e simulei falhas nos testes e na limpeza. PR #275 fundido como `fdca6aa1`, com a CI do `master` verde.
- **T5 `ci-rust-cleanup`** `[x]`: na execução 656, o erro de permissões ocorreu apenas em «The journeys». Limitei a alteração do `PATH` a `run.sh ci` e confirmei que o resto do fluxo, incluindo os testes de Rust, ficou igual à versão de base. A simulação preservou os códigos de saída dos testes e da limpeza. PR #275 fundido como `fdca6aa1`, com a CI do `master` verde.
- **T5 `ci-sherpa-link`** `[x]`: Cargo 1.100: reproduzida a falta do arquivo estático e verificada a recuperação sem rede, incluindo a reutilização da extração completa. PR #274 fundido como `77e71a24`; os testes de Rust passaram com a cache reposta (execução `51104312796`).
- **Para revisão:** R1.14 `large-list-rendering` mantém as linhas inalteradas na Atividade e nos Projetos. Com 200 linhas, a atualização de uma demorou 2 ms e 1 ms, respetivamente (medianas). [Medições](docs/performance.md#activity-and-projects-refreshes-r114-december-20). A aguardar revisão e fusão.

- **R1.13 `startup-deferred-work`:** menos 47% de JavaScript no arranque; a mediana até ao primeiro fotograma da janela passou de 551 para 358 ms. [Medições](docs/performance.md#r113-startup) e percursos de arranque em Linux. Falta revisão e fusão.

- `plan-guard`: `python3 scripts/check_plan.py` deteta IDs e nomes repetidos e linhas soltas. Os seis testes passaram e o plano reconciliado não tem colisões nem linhas soltas. Falta integrar.
- **R4.12 `repo-graph` [x]:** mapa local na criação de tarefas, com pesquisa e seleção de referências. Em 22/12, depois de juntar o `master`, passaram os testes da interface e 2413 testes Rust (20 ignorados) e, na aplicação Linux, a jornada de Código sem modelo pesquisou o mapa, escolheu `cart.ts` e confirmou a referência no rascunho da tarefa. PR #278 fundido como `886bc2ad`.
- **R8.37 `vault-detach-edits`**: importação das alterações do cofre ao desassociá-lo, com testes de conflitos e de repetição após falha. Aguarda revisão e integração.

- **Para revisão:** R8.41 `module-protocol` propõe [reutilizar peças entre projetos](docs/protocolo-de-modulos.md). R8.42–R8.47 ficam por implementar. A validação com regras depende da ontologia de R8.38, ainda ausente deste ramo.
- **R1.10 `perf-audit-1220`:** índice das Notas e preparação da lista de Projetos medidos e otimizados; revisão e integração pendentes. R1.11–14 registam o trabalho de maior risco.
- **R5.16 `decider-flash-option`** `[~]`: opção avançada com transferência confirmada e regresso ao modelo de chat local em caso de falha. PR #265 fundido como `d46da5ad`; falta confirmar na aplicação a transferência e o regresso ao modelo de chat local. A medição com os pesos reais é a de 18/12.
- **R1.11 `chat-history-window`:** paginação e apresentação por partes no Chat. Ensaios com 500 mensagens em `docs/performance.md`. Aguarda revisão e fusão.
- **R2.36 `code-highlight`**: realce local de código em preparação. Faltam a revisão, a fusão e a verificação visual nos três sistemas.
- **R1.12 `chat-search-index`:** índice local FTS5 em memória, com pesquisa nos textos durante a reconstrução. Primeira pesquisa em 1000 conversas: 4,98 ms. A aguardar revisão e integração.
- **R1.12 `chat-search-index`:** índice local FTS5 em memória, com pesquisa nos textos durante a reconstrução. Primeira pesquisa em 1000 conversas: 4,89 ms. A aguardar revisão e integração.

Até ao PR #244 (`93bac51b6`), foram arquivadas 72 alterações OpenSpec: 14 com a última fusão a 18/12, 32 a 19/12 e 26 a 20/12. O [plano](docs/plano-de-implementacao.md#totais-por-fase) conta 165 linhas feitas, 18 em curso, 13 bloqueadas e 131 por fazer.
- **R8.38 em curso:** [glossário, relações e regras](docs/project-glossary-rules.md) no cofre escolhido para o projeto. Verificação manual e por `rules_check`; a R8.39 fica com a verificação antes e depois das ferramentas. Passaram as verificações do código e os testes dos dois modos do espaço de trabalho. O percurso de Projetos ficou incompleto por falta do serviço de segredos. Faltam a revisão, a fusão e a prova nas três plataformas.

Até ao PR #244 (`93bac51b6`), foram arquivadas 72 alterações OpenSpec: 14 com a última fusão a 18/12, 32 a 19/12 e 26 a 20/12. O [plano](docs/plano-de-implementacao.md#totais-por-fase) conta 165 linhas feitas, 19 em curso, 13 bloqueadas e 132 por fazer.
- **R8.40 `video-analysis-skill`:** competência e recolha de excertos com autorização, transcrição local e gravação no cofre. Falta verificar na aplicação com um vídeo público e um modelo de voz instalado, rever e integrar.

Até ao PR #244 (`93bac51b6`), foram arquivadas 72 alterações OpenSpec: 14 com a última fusão a 18/12, 32 a 19/12 e 26 a 20/12. O [plano](docs/plano-de-implementacao.md#totais-por-fase) conta 165 linhas feitas, 19 em curso, 13 bloqueadas e 131 por fazer.
[Totais por fase](docs/plano-de-implementacao.md#totais-por-fase) · histórico de fusões até ao #270 (`62580bd62`). O plano distingue a fusão da verificação. O arquivo OpenSpec é outro passo: havia 19 alterações fora do arquivo no #269 e 20 no #270, incluindo `plan-backlog`.

- **Marco de 20/12 (#249):** arquivadas 72 alterações fundidas até ao #244 (`93bac51b6`): 14 com a última fusão a 18/12, 32 a 19/12 e 26 a 20/12.
- **R2.35 `gallery-fixes`:** passaram os 793 testes da interface e dos scripts, a compilação da interface, as verificações de tipos, estilo, traduções, arquitetura, comandos, métricas e OpenSpec. Sem alterações em Rust; a regeneração dos tipos e os percursos na aplicação dependem de Cargo. Falta repetir a galeria e integrar a alteração.
- **Fundidos a 20/12:** #216–224 (isolamento, voz, Código, Chat, atividade e retoma), #225–234 (serviço de voz, Definições, Projetos, Notas, memória e controlo de execuções) e #235–244 (arnês, rotinas, Código, ditado, painéis das Notas e interface).
- **#245–254:** revisão num clique, melhoria automática opcional, rascunhos por agente, boas-vindas, sincronização do plano, visão do dono, listas, aviso e isolamento dos testes de Git.
- **#255–262:** assistente e associação do cofre, textos, controlos das execuções, Caderno, visão e missão, [proposta de módulos](docs/protocolo-de-modulos.md) e [análise da fábrica](docs/software-factory.md).
- **#263–270:** auditoria de desempenho, regras do projeto, Decider Flash, histórico paginado, realce de código, índice de pesquisa, análise de vídeo e decisões de 20/12 em R2, R4, R7, R8, R13 e R15. R13.4f decorre noutro ramo. R2.38 depende de R2.37 (`feat/composer-action-cards`), que só entrou no #271.
- **`plan-reconcile` `[x]`:** pacotes e provas reconciliados; fundidos no #289 (`f03416cf`). R6.32 mantém o tamanho «P» até se esclarecer se corresponde a S.

- **R2.37 `composer-action-cards`** `[~]` #271: o Decisor acertou em 109 de 135 frases em português e inglês. O percentil 95 da classificação local foi de 47,482 µs. Os nove passos de `everyday` passaram, incluindo a confirmação pelo teclado e o envio normal. Os calendários configurados são de leitura; a ficha permite guardar um evento para importar. Falta decidir se a exportação é suficiente e verificar as restantes ações na aplicação.

## Provas e decisões pendentes

Nos pacotes `[x]`, o quadro distingue a prova registada das verificações adicionais. Os ensaios com dados de exemplo não demonstram o funcionamento nos três sistemas (Linux, macOS e Windows).

| Onde | Próxima verificação |
|---|---|
| R1.10–11 | #263 mediu 5 000 notas e 200 projetos; confirmar com dados reais. #266: com 500 mensagens, documentar paginação por IPC, ordem, pesquisa, seleção e regresso ao ponto de leitura. A mediana de 86 ms e os 15 turnos montados em Linux só medem a abertura. |
| R1.12 | #268 `[x]`: [ensaio local](docs/performance.md) após guardar 1 000 conversas no mesmo processo: 4,89 ms contra 184,56 ms. Gravar ficou mais caro. Durante a reconstrução após reinício e para termos curtos mantém-se a leitura dos textos, fora da meta de 30 ms. |
| R1.13–14 | `[x]` Arranque e atualização das listas [medidos em Linux](docs/performance.md#activity-and-projects-refreshes-r114-december-20). A meta de 40 ms aplica-se à atualização de uma linha entre 200 já visíveis. PR #289 fundido como `f03416cf`. |
| R2.28, R4.11 | Confirmar o arrasto nativo e a delegação externa, incluindo em macOS e Windows. |
| R2.31, R2.33 | Repetir Projetos e as boas-vindas na aplicação com o serviço de segredos isolado. Confirmar estimativas, seleção, destinos do fornecedor e de Privacidade e recomendações visíveis na pesquisa por categoria. |
| R2.34, R2.36 | #256 `[x]`: faltam os dois relatos externos para comparação. #267: verificar visualmente o realce nos três sistemas, incluindo deteção, limites, cache e preservação do texto. |
| R2.37 | #271: decidir se basta exportar eventos e verificar as restantes ações na aplicação. |
| R3.14 | #281: instalar um agente do catálogo e usá-lo numa tarefa real nos sistemas suportados. |
| R3.31, R3.33 | #257: validar os controlos, a entrega de instruções e a pré-visualização na aplicação completa nos três sistemas, além do ensaio WebKit em Linux. Obter a descrição do ponto 19. |
| R3.35–38 | Confirmar Automático em macOS e Windows. #245 `[x]`: passaram dez passos sem modelo; manter os testes de integração local e remota, autoria, mensagem editável e proteção de alterações por guardar. Repetir F52 com um modelo real, excluir a execução em duplicado e confirmar o diálogo nativo. #254: repetir o isolamento de Git num repositório partilhado limpo. |
| R5.16 | #265: confirmar na aplicação a transferência só após autorização, o modelo de chat local por defeito e o regresso a esse modelo se o Decider Flash faltar ou falhar. A medição com pesos reais é de 18/12. |
| R6.24–25 | Confirmar `-p --code --keep` e comparar a CPU em repouso com zero e cinco execuções. R6.20a–b mantêm a prova de abertura da versão certa. |
| R6.30 | #247 `[x]` pelo cenário em Linux: «Usar com…» por teclado e rascunhos isolados por destinatário. Confirmar em macOS e Windows e investigar os quatro passos de `everyday` que falharam em tarefas, Atividade e Biblioteca. Confirmar se impedem o fecho. |
| R6.31–32 | #222 e #228: em Hoje e no resumo do projeto, escolher terça-feira, abrir chat, tarefa, integração de Código ou execução e voltar ao mesmo dia sem rede nem contagens repetidas. Falta confirmar em macOS e Windows. #251: verificar na aplicação nos três sistemas a vista guardada e a estabilidade das datas. |
| R7.12–13, R7.15 | Confirmar a aceleração e a escolha do dispositivo, a distribuição do serviço e a latência em CPU e GPU. Faltam a gravação de referência e os pesos Silero. |
| R7.16 | Comparar os dispositivos Vulkan dentro e fora da toolbox e confirmar qual transcreve a frase. |
| R8.5 | #246 `[x]`: manter os testes com e sem `self-improvement`, incluindo as proteções do turno e a retoma após erro 404. |
| R8.18, R8.30–34 | R8.30–31 passaram em pastas temporárias. Reabrir no Obsidian nas cinco línguas e nos três sistemas. #243: repetir os 16 passos falhados dos percursos com o serviço de segredos isolado. |
| R8.35–36, R8.35a | #255 integrou o assistente e a associação ao projeto. Repetir os 14 passos falhados com o serviço de segredos isolado. Confirmar citação e anulação na mesma sessão e revisão e desligar sem apagar ficheiros. #270 acrescentou ao plano a última página em Privado sem tráfego externo, anulação após reinício, expiração aos sete dias e limpeza opcionalmente dispensada da cache. |
| R8.37 | #258: verificar histórico, contexto e interface nos três sistemas. #270 pede ainda que as edições feitas só no cofre criem uma versão ao desassociar. |
| R8.38–39 | #264: passaram os testes nos dois modos. Comparar a verificação manual e `rules_check`. A tarefa 3.1 continua aberta: citações, registo de ações, lista de infrações, conversão, navegação e estados vazio, de erro e de sucesso. Repetir Projetos com segredos isolados e obter prova nos três sistemas. R8.38a limita a autorização ao cofre associado; R8.39 depende dela e de R8.38. |
| R8.40 | #269: ensaiar um vídeo público com modelo de voz instalado, autorização antes da descarga, preferência por legendas, transcrição local se faltarem, fotogramas opcionais e nota com ligações aos momentos citados. |
| R8.41–48 | #260 integrou a proposta. Rever o contrato e o ensaio de dois projetos sem partilha de permissões. R8.42–47 por implementar; a validação de R8.46 depende também de R8.38. R8.48 trata à parte das afirmações com fonte. |
| R13.4a, R13.4, R13.4e | Repetir F10/F11 após reinício (#195), levar as verificações aos restantes modos e concluir as medições interrompidas pela quota (#223, #235). R13.4b–c e R13.7a já entraram. |
| R13.4f, R15.0, R15.10 | Faltam os resultados comparativos do arnês, a revisão da análise de #261 pelo dono e o ensaio com e sem ontologia. |
| V1.4 | Repetir o percurso com a candidata Linux, incluindo o Orca. A publicação continua dependente da decisão do dono. |

## Histórico dos ramos

As notas seguintes descrevem cada ensaio à data em que foi feito. Os pedidos de integração e os bloqueios aí mencionados podem ter sido ultrapassados. Para o estado atual, consulta o quadro acima.

- 20/12 — R3.38 `test-hermetic-git`: passaram as verificações de Rust, da interface e de OpenSpec. Não ficou nenhum worktree nesta pasta nem apareceu `~/x`. A verificação global encontrou `cortex/x` associado a outro worktree, no commit `3039c5b87`. Falta repetir a verificação num repositório partilhado sem esse ramo e integrar a alteração.

- 20/12 — R8.35–R8.36 `vault-assistant`: ferramentas de notas com aprovação, pesquisa local com citações e associação de pastas a projetos. A anulação exige a mesma sessão e revisão. Passaram os quatro testes específicos e o passo do separador Notas. Falharam 14 passos nos percursos da interface; falta repetir com o serviço de segredos isolado, rever e integrar.
- 20/12 — R2.34 `wording-sweep`: textos do chat, projetos, tarefas de código e definições revistos em inglês e nas cinco traduções. O glossário verifica o tratamento por «tu». Passaram os 773 testes de JavaScript, os 179 testes do plano do núcleo, as verificações da interface, dos ficheiros gerados e do OpenSpec. Falta comparar com os dois relatos externos, ausentes desta cópia de trabalho, e integrar o ramo.

- 20/12 — R8.37 `notebook-into-vault`: páginas e histórico do Caderno no cofre do projeto, com leitura das notas nas conversas. Passaram 2 251 testes de Rust com `test-utils`, 784 testes da interface e dos scripts, o Clippy e a validação do OpenSpec. Falta rever a proposta, integrar com R8.36 e confirmar a interface nos três sistemas.

- 20/12 — R15.0 `factory-gap`: [análise dos nove passos](docs/software-factory.md) e propostas para R13 e R15. Falta rever as decisões com o dono e integrar o ramo. Os totais anteriores do plano têm IDs repetidos. O documento do protocolo de módulos chega noutro ramo.

- 20/12 — R8.33–34 `vault-panels`: painéis das Notas, nota diária e modelos no ramo `feat/vault-panels`. Passaram os testes de edição, navegação e criação local e o ensaio no WebKit nos dois temas com dados simulados. Falta confirmar no Obsidian, em macOS e em Windows, e integrar o ramo.
  Passaram as verificações da interface, de Rust e de OpenSpec. Nos percursos da aplicação, passaram 38 passos e falharam 16. Faltava o serviço de segredos para o armazenamento cifrado. É preciso repetir os percursos com esse serviço e investigar as falhas que persistirem.

- R13.5 `memory-retrieval` (20/12): núcleo de quatro factos, pesquisa local e histórico de correções. Migração da Biblioteca para a versão 2 com cópia de segurança. Integrado em #233.
- R13.13 `live-runs-control` (20/12): controlo pela Atividade, aprovações no terminal e na app, aviso e opção avançada. Passaram os testes da interface e os cinco passos do ensaio `live-runs` com a aplicação, incluindo parar um `-p`. Faltam as verificações de Rust e a integração.
- R13.13 `live-runs-control` (20/12): implementação verificada neste ramo em Linux. Passaram 2 223 testes de Rust (11 ignorados), 725 testes da interface, o Clippy e os cinco passos do ensaio `live-runs`, incluindo parar um `-p`. Revistos o canal local e a decisão única por pedido. Falta integrar e confirmar a interação no terminal em macOS e Windows.
- 20/12 — R8.32 `vault-notes-page`: Notas na Biblioteca, pesquisa rápida, edição e leitura locais com aviso de conflito. Passaram os testes da interface e do espaço de trabalho com `test-utils`, com uma pasta pessoal temporária e sem acesso a motores de contentores. Falta verificar a reabertura no Obsidian nas cinco línguas e nos três sistemas antes de fechar o pacote.
- R3.35 `code-auto` (20/12): política de autorização, avaliação local e opção «Perguntar mais vezes» implementadas. Passaram 727 testes da interface e 2222 do Rust (2228 com `cortex/test-utils`). A jornada de Código passou os 10 passos em duas execuções. Houve 20 falhas noutras jornadas; falta repetir com o serviço de segredos disponível, verificar macOS e Windows e integrar a alteração.
- R3.37 `dogfood-fixes-3` (20/12): passaram as verificações e os percursos na aplicação com um modelo de teste. Os eventos atrasados já não reativam os subagentes concluídos. Falta repetir o ensaio F52 com um modelo real para perceber se houve uma segunda execução, verificar o diálogo nativo e confirmar a integração. A comparação com o OpenCode ACP fica para o quarto ensaio.
- R3.36 `code-review-oneclick` (20/12): revisão, gravação e integração no painel de alterações. Passaram as verificações locais e os dez passos do percurso de Código sem modelo. Falta integrar o ramo.
- ⏳ R2.33 `onboarding-fit` (20/12): o catálogo das boas-vindas mantém as recomendações locais ao abrir a pesquisa por categoria. O ramo `feat/onboarding-fit` inclui as alterações até ao PR #245. Falta testar na aplicação com um serviço de segredos isolado, indisponível neste ambiente. A fusão está pendente.

- R6.30 `drop-to-draft` (20/12): rascunhos separados por agente, com largada de ficheiros e «Usar com…» por teclado. O novo cenário passou em Linux, tal como os testes da interface e do workspace, o Clippy e a validação OpenSpec. Falharam quatro passos do percurso `everyday` relativos a tarefas, atividade e Biblioteca. Falta verificar a integração em macOS e Windows e integrar o ramo.
- R3.37 `dogfood-fixes-3` (20/12): passaram as verificações e os percursos na aplicação com um modelo de teste. Os eventos atrasados já não reativam os subagentes concluídos. Falta repetir o ensaio F52 com um modelo real para perceber se houve uma segunda execução, verificar o diálogo nativo. A comparação com o OpenCode ACP fica para o quarto ensaio.

- R7.13 `local-speech-service` (20/12): três ensaios seguidos da gravação de 14,8 s com o modelo já carregado em Vulkan conservaram as repetições e a contagem, sem palavras a mais. O primeiro carregamento atrasa as pré-visualizações e a CPU não acompanha o ditado. Falta confirmar a distribuição do executável.
- 20/12 — R8.30–31 `notes-vault-core`: leitura, índice, vigilância e gravação com deteção de conflitos em revisão. Testes com pastas temporárias em Linux. Faltam a integração com o editor e a verificação no Obsidian (R8.32).
- 20/12 — R8.30–31 `notes-vault-core`: leitura, índice, vigilância e gravação com deteção de conflitos em revisão. Passaram os testes em Linux, com pastas temporárias fora do repositório e `LC_COLLATE=C` na verificação dos tipos. Faltam a integração com o editor e a verificação no Obsidian (R8.32).

- O objetivo está em [`goal.md`](goal.md).
- A lista completa de fases e pacotes está em [`docs/plano-de-implementacao.md`](docs/plano-de-implementacao.md).
- O plano guarda os critérios e as provas. As tarefas OpenSpec descrevem cada alteração.

R6.32 `visual-lists`: alterações e testes do webview no ramo de trabalho. Capturas no WebKitGTK em Linux com dados de exemplo, em português, nos dois temas. Falta confirmar na aplicação real, rever e integrar.

**Estados:** ⏳ em curso · ⏭️ a seguir · ✅ feito · ⛔ bloqueado · 💬 à espera do dono

- ⏳ R13.4b `continue-turn` (20/12): retoma única por paragem e pré-visualização dos limites no Chat. Verificações locais passaram no ramo `feat/continue-turn`. Integrado em #224.

Última atualização: 2026-12-20

### Ensaios de 20/12

- R5.18 `harness-no-giveup` (20/12): contexto Git, retoma única e limites de leitura verificados no ramo em Linux. Passaram 2 251 testes de Rust com `test-utils` (11 ignorados), 740 da interface e 9 dos scripts. Falta medir o efeito no DeepSWE.

- R5.18 `harness-no-giveup` (20/12): contexto Git, retoma única e limites de leitura verificados no ramo em Linux. Passaram 2 251 testes de Rust com `test-utils` (11 ignorados), 740 da interface e 9 dos scripts. Faltam a revisão, a integração e a medição do efeito no DeepSWE.
- **R8.5 (20/12):** ramo atualizado com o `master`. O teste do erro 404 do fornecedor passou para `engine/tests.rs` e corre nas duas compilações. A integração continua pendente.
- **R8.5 (20/12):** ramo atualizado com o `master`. O teste do erro 404 do fornecedor passou para `engine/tests.rs` e corre nas duas compilações. Mantém-se a distinção entre tarefas e sessões de Código. Passaram 2 223 testes de Rust (2 229 com `test-utils`) e 1 739 da biblioteca com `self-improvement`. A integração continua pendente.

- R3.32 `owner-test-fixes` (20/12): correções F37–F44 no ramo de trabalho. Falta confirmar o erro isolado do arranque e verificar os emojis nos pacotes Linux. Revisão e integração pendentes.
- ⏳ R2.30 `settings-redesign` — Navegação alinhada, escolha dos modelos do servidor, catálogo pesquisável e progresso do Whisper. Em Linux, o percurso `local-day` confirmou os dois temas, a escolha de um modelo do servidor de teste e a pesquisa do Whisper. Os testes de Rust e da interface passaram. O percurso `projects` falha porque o título do quadro tem um espaço antes do nome. Falta confirmar a aplicação em macOS e Windows e rever a alteração antes da integração.
- R3.32 `owner-test-fixes` (20/12): correções F37–F44 no ramo de trabalho. Falta confirmar o erro isolado do arranque e verificar os emojis nos pacotes Linux. Integrado em #226.
- ⏳ R2.30 `settings-redesign` — Navegação alinhada, escolha dos modelos do servidor, catálogo pesquisável e progresso do Whisper. Em Linux, o percurso `local-day` confirmou os dois temas, a escolha de um modelo do servidor de teste e a pesquisa do Whisper. Os testes de Rust e da interface passaram. O percurso `projects` falha porque o título do quadro tem um espaço antes do nome. Falta confirmar a aplicação em macOS e Windows.
- ⏳ **R4.11 `project-code-agents`** — Resumo, mudança de projeto, filtros, associação de repositórios e agentes, delegação no Cortex e revisão da versão escolhida. O índice de associações fica em `projects.json`; os atalhos antigos são lidos sem conceder acesso a pastas. Em Linux passaram os 701 testes da interface e os 50 passos dos percursos de CI, incluindo os 17 de Projetos nos temas claro e escuro e os seis de trabalho em paralelo. A partir de uma decisão, o percurso escolhe o segundo repositório, confirma a origem da execução e abre a revisão no Resumo. O modelo de teste só responde em texto, pelo que o percurso cria o commit de exemplo. Faltam macOS e Windows. Os executores externos ficam bloqueados na delegação de projetos até R3.15, R3.16 e R6.14. A alteração ainda não foi integrada.
- ⏳ R3.33 `agents-routines-fixes`: execução, aprovações, Email e página do agente com testes automáticos locais. Falta o relatório do teste de 20/12 para confirmar o ponto 19 e rever o resultado na app.
- ⏳ R3.34 `code-simplify`: implementação e verificações locais concluídas, incluindo o WebKit nos dois temas com dados de exemplo. Falta validar na aplicação completa.
- ⏳ R7.15 `dictation-v3`: modelo residente e ditado por frases integrados com o serviço de voz local após o rebase sobre #238. Passaram os 755 testes da interface e os 9 dos scripts. Sem WAV de teste nem pesos Silero na árvore; falta medir em CPU e GPU e repetir os percursos com um serviço de segredos isolado.
- ⏳ R2.31 `ui-polish` — criação de projetos no Chat, agentes em vários projetos e secções expansíveis. Verificado no WebKit nos dois temas. Os atalhos para agentes coexistem com os papéis de R4.11 sem alterar a delegação. Ao criar um projeto, confirmas a partilha antes de mover o chat. Nos projetos existentes, vês a regra antes de escolher e podes anular a mudança. Após a integração com R3.33, mudar a descrição em Avançado limpa a tarefa anterior. Falta repetir o percurso de Projetos com o serviço de segredos.
- ⏳ R2.30 `ui-polish` — criação de projetos no Chat, agentes em vários projetos e secções expansíveis. Verificado no WebKit nos dois temas. Passaram os testes da interface e de Rust e os dois novos cenários no Linux. Sem o serviço de segredos, falharam cinco passos de Memórias e Biblioteca. Falta integrar com os repositórios e os papéis de R4.11.
- ⏳ R2.31 `ui-polish` — criação de projetos no Chat, agentes em vários projetos e secções expansíveis. Verificado no WebKit nos dois temas. Passaram os testes da interface e de Rust e os dois novos cenários no Linux. Sem o serviço de segredos, falharam cinco passos de Memórias e Biblioteca. Falta integrar com os repositórios e os papéis de R4.11.
- ⏳ R2.31 `ui-polish` — criação de projetos no Chat, agentes em vários projetos e secções expansíveis. Verificado no WebKit nos dois temas. Os atalhos para agentes coexistem com os papéis de R4.11 sem alterar a delegação. Passaram os 734 testes da interface e os oito dos scripts. Falta repetir o percurso de Projetos com o serviço de segredos e integrar o ramo.
- ⏳ R2.31 `ui-polish` — criação de projetos no Chat, agentes em vários projetos e secções expansíveis. Verificado no WebKit nos dois temas. Os atalhos para agentes coexistem com os papéis de R4.11 sem alterar a delegação. Ao criar um projeto, confirmas a partilha antes de mover o chat. Nos projetos existentes, vês a regra antes de escolher e podes anular a mudança. Passaram os 740 testes da interface e os nove dos scripts. Falta repetir o percurso de Projetos com o serviço de segredos e integrar o ramo.
- ⏳ R2.31 `ui-polish` — criação de projetos no Chat, agentes em vários projetos e secções expansíveis. Verificado no WebKit nos dois temas. Os atalhos para agentes coexistem com os papéis de R4.11 sem alterar a delegação. Ao criar um projeto, confirmas a partilha antes de mover o chat. Nos projetos existentes, vês a regra antes de escolher e podes anular a mudança. Após a integração com R3.33, mudar a descrição em Avançado limpa a tarefa anterior. Falta repetir o percurso de Projetos com o serviço de segredos e integrar o ramo.
- ⏳ R3.31 `run-experience` — controlos de execução, revisão em Automático, instruções e pré-visualização de HTML. A interface passou nos testes e no ensaio local com dados de exemplo. Falta confirmar o percurso completo na aplicação e nas restantes plataformas.

- ⏳ R7.12 `speech-model-choice` — escolha e comparação local com uma só gravação. Falta confirmar a aceleração e a qualidade do ditado em português europeu no portátil de referência.

- ⏳ R7.13 e R7.16 — [decisão de 21/12](docs/reports/DECISOES.md#ditado-partilhado-21122026) registada. R7.16 continua pendente: verificar a GPU no anfitrião após o erro NVIDIA Xid 79 antes de comparar CPU e GPU a frio e a quente.

**Marco 1 — Sei por que parou e posso continuar.** Um pacote de cada vez. Primeiro, confirmar a causa e o valor após reinício.

| Onde | O que falta |
|---|---|
| `[~]` R6.31 | Histórico local e calendário no Hoje e em Atividade na página do projeto. Em Linux passaram as verificações de `CONTRIBUTING.md` e os 46 passos dos percursos, incluindo o regresso pelo teclado ao dia escolhido, o tema escuro a 150% e o claro a 100%. Faltam macOS, Windows e a integração no resumo após a entrada de R4.11. |
| **CI** | Conferir o `master` após cada fusão. Se falhar, corrigir antes de avançar. |
| **R1.4** | Teste feito a 18/12. Duas tarefas isoladas. «Permitir sempre» só vale na tarefa. As permissões globais não mudam. |
| **Chat** | A pílula fica só em Código. O perfil novo passa a Automático com R13.8b. |
| **R5.12** | Motor incluído. Com pesos locais, resposta sem rede. Falta confirmar nos pacotes Linux (V1.3L). |
| **Prova real** | Faltam o modelo local em hardware real (R5.17), o Telegram (R6.21) e os servidores de R8.12. |

## Feito

| Data | O quê | Onde |
|---|---|---|
| 2026-12-20 | Sincronização do plano, das provas pendentes e de 72 alterações OpenSpec fundidas entre 18 e 20/12. | `plan-sync-1220`, até ao #244 |
| 2026-12-15 | Base estável: PRs #13 e #14 fundidos, alertas de dependências resolvidos, ambiente de desenvolvimento montado | `master` @ `836e100` |
| 2026-12-16 | Análise completa: 11 relatórios, síntese ilustrada, visão canónica, 46 decisões | `docs/reports/` (PR #15) |
| 2026-12-16 | Todas as recomendações de `DECISOES.md` aceites pelo dono | `docs/reports/DECISOES.md` |
| 2026-12-16 | Dados pessoais retirados das capturas e dos textos | PR #15 |
| 2026-12-16 | Dados de teste apagados da app (agente, projeto e conversas da auditoria) | — |
| 2026-12-16 | OpenSpec 2.4.1 configurado, com as regras do projeto e a telemetria desligada | PR #16 |
| 2026-12-16 | `goal.md`, `track.md` e plano de implementação | PR #21 |
| 2026-12-16 | Relatórios da análise fundidos | PR #15 |
| 2026-12-16 | OpenSpec configurado | PR #16 |
| 2026-12-16 | **R0 completa** (12 correções; testada na app) | PR #17 |
| 2026-12-16 | Especificação do envelope de artefactos v1 | PR #18 |
| 2026-12-16 | Propostas OpenSpec da fase R1 (7 alterações) | PR #19 |
| 2026-12-16 | CI só corre o que a alteração afeta | PR #20 |
| 2026-12-16 | Interface portuguesa com "tu" (319 frases) | PR #22 |
| 2026-12-16 | Velocidades dos modelos medidas neste PC (Rápido 39, Equilibrado 12, Inteligente 16 tok/s com CUDA) | PR #24 |
| 2026-12-16 | `artifact.json` e os 30 tipos na visão canónica | PR #25 |
| 2026-12-16 | CI do `master` deixa de se cancelar a si próprio | PR #26 |
| 2026-12-16 | **R1.4 permissões por sessão** (com revisão de segurança) | PR #27 |
| 2026-12-16 | **R1.5 edições pontuais nos canvas** (testada na app) | PR #28 |
| 2026-12-16 | **R1.6 crate `cortex-artifacts`** (envelope v1) | PR #30 |
| 2026-12-16 | **R1.1 medições de base** (turno 12,6 ms p95, 135 leituras; fotograma 12 ms p95) | PR #32 |
| 2026-12-16 | **R1.7 diagramas sem Internet, apps sem rede** | PR #34 |
| 2026-12-16 | **R1.8 registo das páginas lidas** | PR #35 |
| 2026-12-16 | **R1.3 streaming incremental** (fotograma 12 → 1 ms p95; barra lateral 1001 → 1 redesenho) | PR #37 |
| 2026-12-16 | **R2.4 perfis de modelo** (Rápido, Equilibrado, Inteligente, Privado) | PR #38 |
| 2026-12-16 | **R2.11 armazém de artefactos**, cifrado por defeito (B5) | PR #39 |
| 2026-12-16 | **R2.5 lista completa de modelos** | PR #41 |
| 2026-12-16 | **R2.1 esquema das definições** | PR #42 |
| 2026-12-16 | **R2.13 cabeçalho comum dos artefactos**, Aceitar e Desfazer; diagramas, código e imagens como artefactos | PR #43 |
| 2026-12-16 | **R2.9 boas-vindas em 4 passos** (chave validada sem gastar tokens) | PR #44 |
| 2026-12-16 | **R2.15 exportar para Word e PDF** (PDF só com caracteres da Europa ocidental) | PR #47 |
| 2026-12-16 | Teste instável do registo de assinaturas corrigido | PR #48 |
| 2026-12-16 | **R2.2 Definições em Básico (4 secções, 15 definições) e Avançado** | PR #49 |
| 2026-12-16 | **R2.14 editor de documentos** (Tiptap, fonte em Markdown) | PR #50 |
| 2026-12-16 | **R1.2 cache do estado do turno** (p95 12,6 → 2,3 ms; 135 → 0 leituras). **R1 completa.** | PR #52 |
| 2026-12-16 | **R2.8 centro Ligações** | PR #53 |
| 2026-12-16 | **R2.3 modo simples no chat** | PR #54 |
| 2026-12-16 | **R2.16 apresentações** (Marp, ecrã inteiro, PDF) | PR #55 |
| 2026-12-16 | R2.6 barra lateral por pilares | PR #59 |
| 2026-12-16 | R2.18 frases inteiras e plurais reais nas traduções | PR #60 |
| 2026-12-16 | Medição do turno no `master`: p95 2,50 ms com carga ≈12, 0 leituras nos turnos seguintes | PR #61 |
| 2026-12-16 | R2.10 Biblioteca numa página; "Chat"/"Novo chat" repostos (perdidos no rebase da R2.6) | PR #62 |
| 2026-12-16 | CI repete `apt-get update` quando um espelho falha | PR #58 |
| 2026-12-16 | R2.7 entrada Código pelas três vias do cânone | PR #64 |
| 2026-12-16 | R2.17 rodapé com nome e gasto, ecrã sem modelos, 4 sugestões, títulos na língua da interface | PR #65 |
| 2026-12-16 | R2.19 tokens de tipografia, contraste AA, foco visível, papéis e nomes acessíveis | PR #66 |
| 2026-12-16 | R2.12 galeria Artefactos na Biblioteca | PR #67 |
| 2026-12-16 | **R2 completa** (19 pacotes) | PRs #38–#67 |
| 2026-12-16 | R3.1 higiene dos worktrees (modo Ramo, remover com instantâneo); teste instável do `gh` falso corrigido | PR #69 |
| 2026-12-16 | Funções públicas em `chat` de volta abaixo de 400 | PR #70 |
| 2026-12-16 | R3.7 comentários por linha no diff, enviados ao agente | PR #71 |
| 2026-12-16 | R3.2 repositórios e tarefas de código (worktree na pasta da app, um só comando) | PR #72 |
| 2026-12-16 | R3.6 pontos de restauro da tarefa | PR #74 |
| 2026-12-16 | R3.3 barra lateral por repositório, com estados e fila | PR #75 |
| 2026-12-16 | R3.4 Código como espaço próprio; aprovações presas à sua conversa | PR #76 |
| 2026-12-16 | R3.5 ambiente por tarefa (portas, `.env` fora do que o modelo lê), com revisão de segurança; correção da R3.6 (índice copiado mantém a hora) | PR #77 |
| 2026-12-16 | R3.8 PR, CI, merge e limpeza segura a partir da tarefa | PR #78 |
| 2026-12-16 | R3.9 quadro de tarefas por repositório | PR #79 |
| 2026-12-16 | Arquivo OpenSpec de R3.3, R3.4, R3.5, R3.6, R3.8 e R3.9 (36 specs válidas) | este PR |
| 2026-12-16 | R3.11 entregáveis da tarefa como artefactos, "Copiar para o repositório" | PR #81 |
| 2026-12-16 | R3.10 tarefa feita por um agente externo, com retoma e custos reportados | PR #82 |
| 2026-12-16 | R3.12 jornada e2e do pilar Código (12/12); avisos legíveis, aprovação pedida uma só vez, "Edita sozinho" já não pergunta | PR #83 |
| 2026-12-16 | **R3 completa**; arquivo OpenSpec de R3.10–R3.12 (39 specs válidas) | este PR |
| 2026-12-18 | R6.27 `agent-computer-ux` (em curso): orçamento com preço para modelos da gateway e estimativa quando não há preço; computador próprio no assistente; ecrã ao vivo no chat; cartão agrupado de sites e rotinas que saltam e reportam; língua da interface no agente da máquina; nome sugerido limpo. Por fazer: Web e Ficheiros dentro da máquina (D5) | `feat/agent-computer-ux` |

| 2026-12-16 | R4.1 página do projeto com abas | PR #86 |
| 2026-12-16 | R4.2 cartões por chat e partilha por chat | PR #87 |
| 2026-12-16 | Galeria com miniaturas, fila "Criar algo novo", grelha e lista | PR #88 |
| 2026-12-16 | R4.7 importar DOCX, PPTX e XLSX; modelos | PR #89 |
| 2026-12-16 | R4.5 pesquisa no projeto com citações clicáveis | PR #90 |
| 2026-12-16 | Listas nativas seguem o tema da app no Linux; ícone da bandeja segue o painel | PR #91 |
| 2026-12-16 | R4.3 caderno do projeto | PR #92 |
| 2026-12-16 | R4.8 Biblioteca por projeto | PR #93 |
| 2026-12-16 | R4.6 ficheiros do projeto, cópia em claro, fontes | PR #94 |
| 2026-12-16 | R4.4 registo de decisões, com retirada do que um chat partilhou | PR #95 |
| 2026-12-16 | **R4 completa**; arquivo OpenSpec das 9 mudanças (47 specs válidas) | este PR |

| 2026-12-17 | R5.2 `llama-server` gerido pela app | PR #98 |
| 2026-12-17 | R5.7 o Decisor | PR #99 |
| 2026-12-17 | R5.5 gestor de memória da placa | PR #100 |
| 2026-12-17 | R8.4 restos do Lumo | PR #101 |
| 2026-12-17 | R8.1 extras visuais fora | PR #102 |
| 2026-12-17 | R5.6 harrier e reranker | PR #103 |
| 2026-12-17 | R5.8 Automático encaminhado pelo Decisor | PR #104 |
| 2026-12-17 | R5.9 risco nas aprovações | PR #105 |
| 2026-12-17 | R5.3 deteção do dispositivo e teste inicial | PR #106 |
| 2026-12-17 | R8.13 feeds RSS/Atom | PR #107 |
| 2026-12-17 | R8.8 `media-extra` | PR #108 |
| 2026-12-17 | R5.10 classificação dos artefactos | PR #109 |
| 2026-12-17 | R6.1 Ligação Podman / Docker | PR #110 |
| 2026-12-17 | R5.4 tabela hardware → modelos | PR #111 |
| 2026-12-17 | **R5 completa** (R5.1 à espera do C4); arquivo OpenSpec das 14 mudanças (63 specs válidas) | este PR |
| 2026-12-17 | R5.1 fechada: C4 decidida por avaliação automática (juiz às cegas e contagem de marcas do Brasil); Equilibrado = Gemma 4 12B, Qwen3.5-9B como alternativa | `feat/ptpt-default-model` |

| 2026-12-17 | R6.7 assistente para criar agentes | PR #113 |
| 2026-12-17 | R8.25 competências como artefactos | PR #114 |
| 2026-12-17 | R6.2 imagem da máquina | PR #115 |
| 2026-12-17 | R8.3 as Functions passam a hooks | PR #116 |
| 2026-12-17 | R6.10 ponte MCP Apps | PR #117 |
| 2026-12-17 | R6.9 bash das tarefas num contentor | PR #118 |
| 2026-12-17 | R6.3 ciclo de vida das máquinas | PR #119 |
| 2026-12-17 | R8.7 o candle passa a funcionalidade opcional | PR #120 |
| 2026-12-17 | R8.11 botões de email | PR #121 |
| 2026-12-17 | Auditoria de alinhamento: estado posto em dia, decisões registadas em DECISOES e 6 pacotes novos; correção do clippy no macOS | este PR |
| 2026-12-17 | R8.12 Home Assistant, Gitea e Forgejo no catálogo | PR #123 |
| 2026-12-17 | Avisos da GPL-3.0: `NOTICE` e avisos legais no "Acerca do Cortex" | PR #124 |
| 2026-12-17 | R6.4 o agente usa o computador só dentro da sua máquina | PR #125 |
| 2026-12-17 | R6.8 resultados das execuções como artefactos com versões | PR #126 |
| 2026-12-17 | Pacotes novos de OCR e agentes externos no plano | PR #127 |
| 2026-12-17 | R7.0 a voz por defeito troca o `tts-1` pelo `gpt-realtime-2.1-mini` | PR #128 |
| 2026-12-17 | R5.1 fechada: C4 por avaliação automática, Equilibrado = Gemma 4 12B | PR #129 |
| 2026-12-17 | R6.5 ecrã do agente ao vivo (só ver) | PR #130 |
| 2026-12-17 | Decisão do dono "primeiro o pessoal" e pacotes R6.18–R6.21 no plano | PR #131 |
| 2026-12-17 | Imagem e voz para texto da OpenAI trocadas por modelos ainda servidos | PR #132 |
| 2026-12-17 | R6.11 registo auditável | PR #133 |
| 2026-12-17 | Avisos do compilador no Windows | PR #134 |
| 2026-12-17 | Leitura de imagens no Privado fica neste computador | PR #135 |
| 2026-12-17 | R6.6 assumir e devolver o controlo da máquina, pausa antes de ações irreversíveis | PR #136 |
| 2026-12-17 | Arquivo OpenSpec das 11 mudanças (#123–#136); estado posto em dia | este PR |
| 2026-12-18 | R6.21 aprovar ou recusar pelo mensageiro | PR #138 |
| 2026-12-18 | R6.19 regras das agendas, pausa para aprovação | PR #139 |
| 2026-12-18 | Polimento da interface dos agentes (cartão de aprovação em frases inteiras, avatares, passos sem repetição) | PR #140 |
| 2026-12-18 | R8.2 mercado, arena, widget web e Hex apagados | PR #141 |
| 2026-12-18 | R6.18 lista Atividade: Precisa de ti, A trabalhar, Terminado | PR #142 |
| 2026-12-18 | R6.12 rede das máquinas por lista de domínios aprovados (C8) | PR #143 |
| 2026-12-18 | R5.11 Laya como opção avançada do Decisor; por defeito o modelo local | PR #144 |
| 2026-12-18 | R2.20 correções rápidas da auditoria UX (Privado sem modelo, vidro que desfoca sempre) | PR #145 |
| 2026-12-18 | R6.22 ecrã "Hoje" | PR #146 |
| 2026-12-18 | R6.23 confiança nas execuções sem supervisão | PR #147 |
| 2026-12-18 | R3.17 os testes correm no worktree da tarefa | PR #148 |
| 2026-12-18 | R2.21 ícones Phosphor (decisão do dono, em DECISOES) | PR #149 |
| 2026-12-18 | R6.13 pontos de restauro do disco das máquinas (C10) | PR #150 |
| 2026-12-18 | Arquivo OpenSpec das 13 mudanças (#138–#150); estado posto em dia (104 de 180 pacotes feitos) | este PR |
| 2026-12-18 | R4.9 tarefas e próximo passo nos projetos | PR #152 |
| 2026-12-18 | R2.22 paleta Ctrl+K e Esc para parar uma resposta | PR #154 |
| 2026-12-18 | R5.14 o Qdrant e as bibliotecas confidenciais respeitam o Privado (auditoria independente) | PR #155 |
| 2026-12-18 | R9.16 autoteste de recuperação | PR #156 |
| 2026-12-18 | R5.13 medição justa do Decisor, com casos de outro autor | PR #157 |
| 2026-12-18 | R5.15 inventário das saídas de rede, mini-apps sem CDN, atualizações só por escolha, Privado com porta única (auditoria independente) | PRs #158, #159 |
| 2026-12-18 | CI do `master` verde outra vez nos três sistemas (clippy do macOS, teste da hora em 12 horas, medida da interface sem `node_modules`) | PR #153 |
| 2026-12-18 | Auditoria independente; arquivo OpenSpec das 6 mudanças (#152–#158, 95 specs válidas); plano posto em dia com a verdade do código (108 de 187 linhas feitas) | este PR |
| 2026-12-18 | `today-and-privado` (auditoria de 18/12, M1, C9, C10, M4, M7): o Hoje mostra as tarefas por fazer, o "Amanhã" e quantas tarefas tem cada projeto; com o Privado ligado o compositor diz que modelo local responde (ou "Sem modelo local", com a transferência); "Desligar o Privado" já não envia; um "Olá" leva 24 ferramentas em vez de 36 (cerca de 3 100 tokens de definições em vez de 6 800, opção avançada para enviar todas); sugestões de rotinas por perfil | este PR |
| 2026-12-18 | Decisões F1–F6 (delegadas pelo dono, princípio "simples para pessoas normais") e a versão pessoal 1: Decider Flash fora do defeito (R5.16), beta sem migração e nada no canal `updater` até à v1, CI antes de cada fusão, sem reescrever o histórico, agente de código "Cortex"; pacotes V1.1–V1.4 no plano | `DECISOES.md` §F, `docs/versao-pessoal-1.md`, este PR |
| 2026-12-18 | R1.4 testada na app com duas tarefas de código (**R1 completa**): isolamento de pastas, sandbox, "Permitir sempre" só na tarefa e definições globais intactas; falha corrigida (`terminal_start` de uma tarefa corria fora da sandbox sem perguntar em "Faz tudo"); testes de integração sem modelo; resto na nova R3.18 | este PR |
| 2026-12-19 | Análise da organização por projeto e do Hoje. Três propostas para manter os chats à vista, reunir código e agentes no projeto e retomar trabalho por dia. Falta implementar e testar na aplicação. | R2.28, R4.11 e R6.31 (`ux-organisation-design`) |
| 2026-12-19 | A proposta distingue a pesquisa sem código da escolha de um repositório. Se este mudar de projeto antes do envio, o pedido fica em rascunho no projeto de origem. | R4.11 |
| 2026-12-19 | R3.29: envio imediato na tarefa em fila, estados dos subagentes traduzidos, validação OpenSpec sem rede e resultados da compilação fora de «Alterações» | `dogfood-fixes-1219` |
| 2026-12-19 | R3.30: envio imediato na tarefa em fila, estados dos subagentes traduzidos, validação OpenSpec sem rede e resultados da compilação fora de «Alterações» | `dogfood-fixes-1219` |
| 2026-12-19 | R8.1b: regressam o orbe de vidro na conversa por voz e o «Fundo animado» opcional em Aparência. Mantêm-se os restantes cortes de A3. | `restore-visual-shaders` |
| 2026-12-19 | R2.28: sugestão de Ligações uma só vez, arrasto na barra lateral, ícone e cor do projeto e nomes dos repositórios em Código | `owner-ux-fixes-1219` |
| 2026-12-19 | R2.29: sugestão de Ligações uma só vez, arrasto na barra lateral, ícone e cor do projeto e nomes dos repositórios em Código | `owner-ux-fixes-1219` |
| 2026-12-19 | R7.1: leitura frase a frase, aviso ao usar ferramentas, pausa de 700 ms e escolha de outro microfone se não houver sinal | `voice-sentence-streaming` |
| 2026-12-20 | R2.28: os chats continuam visíveis em Chat depois de associados a um projeto. Filtros, grupos pessoais, confirmação da partilha e opção de anular implementados. Os dois novos testes passaram em Linux; ambas as vistas e temas verificados. Falta testar o arrasto nativo, macOS e Windows. Passaram os testes Rust e da interface. Percursos de CI: 36 passos passaram e 10 falharam, sem serviço de segredos disponível. | `chat-organisation` |
| 2026-12-19 | R7.12 O ditado mostra o som e as palavras no Chat. Escolha do microfone, transferência do Whisper conforme o computador e transcrição local se o fornecedor falhar. | `dictation-feedback` |
| 2026-12-19 | R7.12 O ditado escreve no cursor, mantém as repetições e mostra a forma de onda na barra do Chat. Parar mantém o texto, Enter envia e Esc cancela o ditado. Escolha do microfone, transferência do Whisper conforme o computador e transcrição local se o fornecedor falhar. | `dictation-feedback` |
| 2026-12-19 | R7.14 O ditado escreve no cursor, mantém as repetições e mostra a forma de onda na barra do Chat. Parar mantém o texto, Enter envia e Esc cancela o ditado. Escolha do microfone, transferência do Whisper conforme o computador e transcrição local se o fornecedor falhar. | `dictation-feedback` |

## Bloqueado ou à espera

| Estado | O quê | De quem depende | Bloqueia |
|---|---|---|---|
| 💬 | Testar os nomes "Artefactos" e "Receita de dados" com três pessoas não técnicas | Dono | R2 (só os nomes na interface) |
| 💬 | O nome "Cortex" como nome público da app | Dono | Promover o repositório |
| 💬 | Certificados para assinar o programa no macOS e no Windows (custo novo) | Dono | Distribuição nesses sistemas. Não bloqueia Linux |
| 💬 | Equipa-piloto de 3 a 5 pessoas para o Hub | Dono | R11 |
| 💬 | Parecer jurídico sobre cópias de páginas de terceiros; condições de uso da API da DGEG | Dono | R10 (partilha de cópias); receitas de exemplo |

## Decisões tomadas pelo caminho

Decisões pequenas que não estavam em `DECISOES.md`. As de produto vão para lá; aqui ficam as de trabalho.

| Data | Decisão | Porquê |
|---|---|---|
| 2026-12-16 | **Sem migrações** até à primeira versão pública | O dono confirmou que ninguém usa a app ainda. Decidido a 18/12 (F2): vale até à versão pessoal 1; a beta `v0.6.0-beta.3` é de teste e não se migra. |
| 2026-12-16 | O OpenSpec **não** é dependência do projeto; corre por `scripts/openspec.sh` com `npx` | Como dependência trazia uma versão do `tar` com três avisos de segurança graves. |
| 2026-12-16 | Os PRs são fundidos por mim logo depois das verificações locais, sem esperar pelo CI | Pedido explícito do dono para acelerar. **Acabou a 18/12 (F3):** cada fusão espera pelo CI. |
| 2026-12-16 | Quadro branco e 3D ficam em R8 como pacotes opcionais (decisão B4) | Assumido até indicação em contrário. |
| 2026-12-16 | A persona programadora dos relatórios chama-se "Tiago" | Tinha o primeiro nome do dono; o repositório é público. |

## Notas e descobertas

Coisas que surgiram durante o trabalho e que convém não perder.

- **Auditoria independente (18/12):** o produto está no caminho certo; o processo funde mais depressa do que verifica (cerca de 150 PRs em três dias, quase todos sem esperar pelo CI nem por uma pessoa a usar a app). Das 8 linhas "feito" confrontadas com o código, R6.12, R8.4 e R8.7 confirmaram-se; R0.8 (a pílula continua no Chat) e R6.23 (execução falhada como "A trabalhar") não, e voltam a em curso; R1.4 estava `[~]` com a fase em `[x]`; R4.9 e D1 estavam desatualizados; a R6.11 vive em `chat/storage/audit`. Corrigido no mesmo dia: o Qdrant e as CDN das mini-apps (#155, #158), a procura de atualizações antes de a pessoa escolher (#158), o inventário das saídas de rede com teste (#158), o CI do `master` (#153) e o estado do plano e deste ficheiro (este PR). **O que fica:** a pílula de aprovação no Chat (`naming-and-ia`); o teste manual da R1.4; frases em inglês (C8); jornadas e2e no CI e um verificador que não seja o autor (R5); o `changelog.md` parado (T7); as decisões do dono acima.
- **R6.22 (`feat/today-home`):** a ferramenta `schedule_task` do assistente não emite evento; quem precisa da lista de tarefas agendadas tem de a reler quando um turno acaba (o Hoje faz isso). As ligações de calendário (ICS) passam a ter uma cópia local selada (`chat/calendar-copies.json`), escrita só quando a app já lê a ligação (ferramenta, Ligações, "Ler outra vez" no Hoje), para o Hoje não ir à rede.
- **R6.8 (`feat/agent-run-artifacts`):** cada execução de uma tarefa com agente (agenda, "Executar agora", pasta vigiada, feed, API local) deixa no armazém um relatório (Documento `run-report`: o pedido, as ferramentas usadas com contagem, o estado e a resposta, sem entradas nem saídas das ferramentas) com `origin.agentRun` (agente, execução, tarefa, gatilho, início e fim), que substitui o `agentRunId` do envelope. Uma nova execução da mesma tarefa pelo mesmo agente acrescenta uma versão. Por defeito só o relatório; a opção avançada do agente "Guardar os ficheiros que as suas execuções escrevem" guarda também os ficheiros de texto (até 10, 1 MiB cada). A classificação vem do agente (opção avançada) ou da predefinição da pessoa, e passa a confidencial se o chat leu conteúdo confidencial. Galeria: "De uma execução do agente X" e o grupo "Execuções de agentes" no filtro Origem; botão "Resultados" na página do agente. Os títulos do relatório seguem a língua da interface, mesmo numa execução agendada: a janela pede as traduções ao arrancar e o backend guarda essa língua em `chat/ui-language.json`; os textos `ui_text("…")` do backend entram no catálogo.
- **R8.25 (`feat/skills-manifest`):** cada gravação de uma competência regista-a também no armazém como artefacto `skill` (o `SKILL.md` como fonte, o envelope como manifesto), com a origem na proveniência (pessoa, assistente e chat, ficheiro ou ligação de onde veio). A pasta `skills/` continua a ser o que o runtime lê. A classificação vem da predefinição para novos artefactos e o portão de R5.10 aplica-se: `use_skill` recusa e a lista do prompt omite uma competência confidencial a um modelo na cloud. A galeria mostra as competências só na escolha "Competências" do filtro Tipo (em "Todos os tipos" continuam de fora); apagar fica em Competências. Sem migração: as competências antigas ganham manifesto na próxima gravação e até lá contam como `internal`.
- **R8.1 (`feat/remove-visual-extras`):** saíram o orbe e o fundo WebGL, os emoji Fluent e quatro interruptores; o `PlaceholderPage` já tinha saído com a Biblioteca (R4). Sem migração: quem tinha a pergunta rápida desligada volta a tê-la ligada até esvaziar o campo, e as pastas de emoji já descarregadas (`emoji/fluent-*` nos dados locais, cerca de 16 MB cada) ficam no disco sem uso.
- **R8.13 (`feat/rss-feeds-tool`):** ferramenta `feeds_read` (listar, ler, marcar como lido) e subscrições com importação e exportação OPML, em Ligações → Pesquisa web. O parser passou para `quick-xml` (já era dependência) e serve também o gatilho de feeds das tarefas. O conteúdo dos feeds conta como conteúdo web (porta de conteúdo não confiável, caracteres escondidos retirados). Só se pedem os endereços subscritos, quando se acrescenta um feed ou o assistente o lê. Opção avançada: marcar como lido ao ler (desligada).
- **R8.8 (`feat/feature-media-extra`):** a geração de vídeo e as animações ficam atrás da *feature* Cargo `media-extra`, desligada por defeito (02 §5.4). Sem ela, nem o modelo nem a janela as oferecem (ferramentas, agentes, fluxo "Image to video", campo "Video model"). A janela sabe que *features* o build tem por `window.cortexFeatures`. O CI corre o clippy com a *feature* sempre e os testes dela só quando `videogen.rs` ou `animation.rs` mudam. Um `video_model` guardado fica no ficheiro, sem uso.
- **R8.7 (`feat/feature-local-models`):** o motor de chat em candle (o recurso para quando não há `llama-server`: Qwen 2 em lote, Llama e Qwen 3, fila e o seu endpoint) e o MiniLM ficam atrás da *feature* Cargo `local-models`, desligada por defeito (cânone §3: candle só para o Whisper). O Whisper e o ditado ficam em todos os builds, por isso o candle e o `tokenizers` continuam dependências normais: a poupança é código, não dependências (binário de depuração sem símbolos: 196,0 MB contra 199,7 MB com a *feature*, −3,7 MB; 916 pacotes nos dois). Sem a *feature*, um modelo de chat embutido precisa do `llama-server`: sem ele não aparece no seletor e um turno que o nomeie pára com a razão; o MiniLM não aparece em Modelos embutidos nem nas predefinições de embeddings, e um MiniLM guardado dá pesquisa por palavras com nota. O CI junta a *feature* ao mesmo clippy da `media-extra` (nenhuma passagem nova); os testes dela correm quando `local_models` ou `grounding` mudam, e os testes ao vivo passam a compilar com ela.
- **R8.11 (`feat/email-presets`):** a configuração do Email abre com quatro botões, Gmail, Outlook, iCloud e Outro. Os três primeiros preenchem os servidores das páginas oficiais (fontes no `design.md`): Gmail `imap.gmail.com` 993 TLS / `smtp.gmail.com` 465 TLS; Outlook `outlook.office365.com` 993 TLS / `smtp-mail.outlook.com` 587 STARTTLS; iCloud `imap.mail.me.com` 993 TLS / `smtp.mail.me.com` 587 STARTTLS. Gmail e iCloud pedem palavra-passe de aplicação e a dica diz isso. O Outlook.com exige OAuth2, que o conector não tem: a dica diz que o mais provável é recusar a palavra-passe. Seguimento possível: OAuth2 (XOAUTH2) para Gmail e Outlook, que precisa de um cliente registado em cada fornecedor. "Outro" mantém a lista (IMAP/SMTP, Proton Mail Bridge, Posteo, mailbox.org, Disroot) e o formulário em branco.
- **R8.12 (`feat/catalog-homeassistant-gitea`):** três entradas novas no catálogo de Ligações, confirmadas nas páginas de cada projeto (fontes no `design.md`). Home Assistant: a integração oficial "Model Context Protocol Server" em `/api/mcp`, com token de acesso de longa duração (Bearer); o OAuth do Home Assistant usa *Client ID Metadata Documents*, que o conector não implementa. Gitea: o servidor oficial `gitea-mcp` (v1.14.0) neste computador, com `GITEA_HOST` e `GITEA_ACCESS_TOKEN` no porta-chaves. Forgejo: não há servidor oficial; entrou o `forgejo-mcp` da comunidade (v3.7.1, mantido, com versões assinadas), marcado como tal. "Adicionar" nestas entradas abre um diálogo com o endereço (pré-preenchido, editável) e o token. Os ícones são desenhos simples nas cores de cada projeto, não os logótipos. Seguimento: ligar a um servidor real (o teste na app só confirmou o formulário e o erro de ligação; correr `gitea-mcp`/`forgejo-mcp` descarregados foi bloqueado nesta sessão).
- **R8.3 (`feat/merge-functions-into-hooks`):** as Functions saíram. Os filtros passaram a hooks com dois eventos novos, `before_send` (a mensagem antes de ser enviada) e `after_answer` (a resposta antes de ficar guardada): o que o hook imprime substitui o texto, nada mantém-no, código 2 ou `{"block": "…"}` recusa-o. Opção por hook "Se falhar: enviar na mesma (defeito) / parar". Os *pipes* (modelos `fn/…`) saíram sem substituto: um servidor local compatível com OpenAI, um agente ACP ou uma CLI fazem o mesmo. As ferramentas próprias (`custom_tools.rs`, Python, JavaScript ou Bash) passaram a script tools escritas no cartão "As tuas ferramentas": guardar testa a ferramenta sem acesso e, se correr, promove-a (o utilizador viu o script). Python e Bash passam por um servidor MCP. `chat/functions.json` e `chat/tools/` ficam no disco, sem uso.
- **NPU deste PC:** existe e o Linux reconhece-a, mas tem 13 TOPS (geração anterior). Não serve para o chat. Experiência possível depois de R7, só para transcrição de voz e embeddings.
- **Placa de 4 GB:** o chat local e a voz local não cabem ao mesmo tempo. Regra: um dono da placa de cada vez.
- **Runner de CI:** o job de Rust corre no runner próprio e é o mais lento; os outros três jobs acabam em um a dois minutos.
- **Pesquisa web:** a quota esgota-se depressa. Há um SearXNG local em `127.0.0.1:8888` (contentor `searxng-claude`; arrancar com `podman start searxng-claude` depois de reiniciar o PC).
- **App para testes:** corre num ecrã virtual dentro da toolbox `cortex-dev`; não tem microfone, por isso a voz não se consegue testar ali.
- **Conversa de teste que ficou:** "Perguntas de teste sobre a Revolução de 1974". O dono pediu para a deixar.
- **Licença do OpenSCAD:** falta confirmar se é "GPL-2.0 ou posterior" antes de o incluir (3D, R8).
- **Resto do Lumo no código:** retirado na R8.4 (`feat/lumo-leftovers`): o conector de email chama-se `email`, sai `proton-lumo://`, sai a migração do Lumo e os marcadores de dados passam a `CRTX…`. A atribuição (LICENSE, crédito no README) fica. **Atribuição respondida (`feat/gpl-attribution-notice`):** ficheiro `NOTICE` na raiz (versão modificada do Lumo Desktop da Proton AG, repositório de origem `ProtonLumo/lumo-desktop`, alterações desde 17/11/2026, onde está o código-fonte, marcas sem afiliação) e avisos legais no "Acerca do Cortex" (copyright, sem garantia, GPL-3.0 com a licença legível na app, "Baseado no Lumo Desktop, da Proton AG", ligação ao código). LICENSE e NOTICE vão nos pacotes (recursos do Tauri e Flatpak). É o que a GPL-3.0 pede (§4, §5(a), §5(d), §6), lido por nós: **não é um parecer jurídico**; o parecer continua a ser do dono, se o quiser.
- **Alerta Dependabot #53 (glib):** vem do GTK3 do Tauri e não se resolve deste lado.

## Regras de autonomia (2026-12-16, o dono está ausente até ao fim)

Perguntei antes de o dono sair e ele respondeu "podes, está tudo autorizado":

1. Fundo eu cada PR no `master`. **Desde 18/12 (decisão F3), só depois de o CI passar:** Rust, Webview, macOS e Windows. De 16/12 a 18/12 fundia-se com as verificações locais.
2. Quando um passo depende do dono (testes com pessoas, voz com microfone, parecer jurídico), avanço com a recomendação de `DECISOES.md` e anoto aqui. Exceção: R11 (servidor do Hub) não avança sem a equipa-piloto.
3. Gateway do dono: **só Sonnet, Haiku ou modelos mais baratos** (nunca Opus nem Fable). Tem também um modelo local, Qwen 3.8, mais lento, que se pode usar. Uso moderado: sem testes de carga.
4. Descargas de modelos só em pastas temporárias ou de cache do projeto, com o espaço registado aqui.
5. Não publico versões da app, não reescrevo histórico do git, não apago dados do dono.

- **O plano é maior do que o cânone.** Partido em pacotes, R1–R7 e R9–R12 somam 66 a 111 semanas de uma pessoa, contra 41 a 49 na visão canónica; R2 sozinha dá 12 a 20 semanas, contra 3 a 4. Medir depois de R1 e corrigir as durações do cânone se a razão se mantiver.
- **Conflitos dos relatórios com o cânone, resolvidos no plano:** o `bash` em contentor passou de R3 para `R6.9`, porque precisa da Ligação Podman; três itens que o relatório 09 punha em R0 foram para `R1.7` e `R2.14`; o ensaio-piloto de R11 começa depois de `R10.4`.
- **`CONTRIBUTING.md`, regra 9**, dizia que os formatos só mudam com migração. Foi alinhada com "sem migrações até à primeira versão pública".

- **Espaço em disco das compilações:** cada worktree com Rust compilado ocupa cerca de 58 GB (`src-tauri/target`). Há 546 GB livres. Regra: no máximo dois worktrees compilados ao mesmo tempo; apagar `src-tauri/target` de um worktree quando o seu PR é fundido.
- **`core.fileMode=false` neste repositório:** um script novo precisa de `git update-index --chmod=+x`; foi o que faltou a `scripts/openspec.sh` (corrigido no #16).
- **O CI tem um só runner próprio** (`cortex-desktop-ci`): os jobs dos vários PRs ficam em fila. O job de Rust demora 20 a 35 minutos, e o "Live" mais 13. O PR #20 resolve isto para os PRs seguintes. Os PRs de documentação já abertos (#15, #16, #18, #19) continuam à espera do CI completo: fundi-los sem o CI passar foi recusado pelas regras de segurança desta sessão, e eu não contorno isso.
- **Medições e compilações não se misturam:** enquanto o agente das medições corre, não lanço compilações novas, para não falsear os números do processador.

- **R0, o que ficou para depois:**
  - A interface em português ainda tratava o utilizador por "você": resolvido no branch `i18n/pt-tu` (Sonnet pelo gateway, revisto por mim; 14 propostas erradas descartadas, onde "seu" era de terceiros).
  - Os modelos servidos pelo gateway não estavam no catálogo e contavam como "não raciocinam". Resolvido em R5.1: usam a entrada do catálogo do fabricante com o mesmo id (Sonnet, Haiku, qwen3.8).
  - A OpenAI desliga `tts-1`, `tts-1-hd` e `gpt-4o-mini-tts` a 6/1/2027. A R0 deixou de adivinhar `tts-1`; a R7.0 troca-o pelo `gpt-realtime-2.1-mini`, pela API Realtime. A voz local chega no resto da R7.
  - A pílula de aprovação fica só em Código. O Chat respeita a escolha guardada.
  - R1.4 isola as permissões de cada tarefa. Teste na aplicação a 18/12.
- **Permissões guardadas pelo dono:** as definições têm uma pasta antiga gravada com `%20` (anterior à R0). Fica como está; a R0 só corrige escolhas novas.
- **Teste na app em Xvfb:** os atalhos globais e o seletor de pastas do GTK respondem mal sem gestor de janelas. Uma vez o texto foi parar ao chat e criou uma sessão de código por engano; parei-a e apaguei-a (está nos eliminados durante 30 dias).
- **Envelope v1, decisões minhas** (o dono delegou a revisão dos campos): ficheiro `artifact.json` (não `artefacto.json`, como dizia B3), ids UUIDv7, crate próprio `cortex-artifacts`. Atualizar a visão canónica e B3 depois de fundir o #15. B5 manda cifrar por defeito: aplicar em R2.

- **Falha da otimização do CI (corrigida no #26):** no `master`, um push só de documentação cancelava a corrida anterior e não corria nada; a R0 chegou ao `master` sem validação do CI. Agora cada push ao `master` corre até ao fim.
- **R1.4, a saber:** uma pasta de código escolhida antes da R1.4 tem de ser escolhida de novo ("This folder was not approved for Code chats."). As pastas acrescentadas a um chat só são verificadas quando entram, não a cada turno (são só de leitura). Os comandos da shell ainda correm no PC (contentor só mais tarde, C1). Foi também fechada uma falha antiga: um agente lia qualquer caminho ao partilhar ficheiros com outro.
- **Frases antigas por traduzir:** "Versão 2 of 2", "1 line added, 1 line removed" (histórico dos canvas). Juntar numa passagem de tradução.
- **Ecrã de testes partilhado:** a app só abre uma instância de cada vez; vários agentes a testar ao mesmo tempo atropelam-se. Testes na app passam a ser feitos um de cada vez.

- **Seguimentos da R1:** a viagem automática de desempenho precisa de `tauri-driver`, `WebKitWebDriver` e `dbus-launch` (não estão na toolbox). As apps ainda carregam scripts de três CDNs até haver bibliotecas próprias (R2/R8). `npm audit`: 3 avisos baixos do katex dentro do mermaid e do marp (resolve com marp-core 5 ou mermaid 12). Teste sem rede física, exportação SVG/PNG e tema escuro dos diagramas por fazer.

- **R2.11, a saber:** o armazém de artefactos é sempre cifrado (B5), mesmo com o interruptor global desligado; a app cria a chave no porta-chaves do sistema no primeiro arranque (já criou uma neste PC). Desligar o interruptor já não apaga a chave. Os blobs têm o nome do hash simples (não com chave, como dizia D7): quem tiver a pasta consegue confirmar se lá está um ficheiro que já conhece, mas não lê conteúdos.
- **Teste instável (resolvido no #48):** uma escrita atrasada do registo de assinaturas apagava o registo; agora é ignorada.
- **Dependências do `npm`:** depois de fundir algo que mexe no `package.json`, correr `npm ci --ignore-scripts` no checkout principal antes de copiar `node_modules` para worktrees novas.

- **Conflitos nas traduções:** os ficheiros `src-tauri/i18n/*.json` entram em conflito em quase todos os rebases; há um script que junta por chave e mantém os valores do `master` (indentação de um espaço). Depois tirar as chaves que já não estão no `catalog.json`.

- **Seguimentos da R2:** PDF com uma fonte incluída para escrever árabe e outros alfabetos (R2.15); confirmar o DOCX no Word/LibreOffice (ordem `<w:rPr/>`/`<w:ind>` do `docx-rs`); editor perde o histórico de desfazer ao recarregar a moldura (R2.14); pesquisa das Definições e do Ctrl+K só em inglês; caminhos SVG dos ícones entram no catálogo de traduções (já acontecia).
- **Depois de arquivar no OpenSpec:** escrever o `## Purpose` das especificações novas (o arquivo deixa "TBD"); há um script no scratchpad.

## Perguntas em aberto

- A licença do servidor do Hub (GPL-3.0 ou AGPL-3.0). Só é preciso decidir em R11.
