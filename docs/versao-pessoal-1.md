# Versão pessoal 1

**18 de dezembro de 2026** · Redigida pelo responsável pela implementação, por delegação do dono (decisão F4 em [`DECISOES.md`](reports/DECISOES.md)). Aprovada pelo responsável; o dono vê-a. Serve [`goal.md`](../goal.md) e o [plano](plano-de-implementacao.md).

A versão pessoal 1 é a primeira versão pública do Cortex para uma pessoa usar todos os dias, no seu computador. É também a primeira cujos dados passam para as versões seguintes: a partir dela, mudar um formato em disco exige uma migração.

**O princípio do dono (18/12):** a app é simples para uma pessoa normal, que não precisa de saber de tecnologia. Quem quer mais encontra tudo nas opções avançadas.

**A regra deste documento:** antes da v1 entra só o que uma pessoa normal sente ao usar a app, ou o que muda dados em disco (depois da v1 custa uma migração). O resto fica para depois.

---

## 1. O que a v1 faz por uma pessoa normal

1. **Instala-se como qualquer app.** Linux (Flatpak e AppImage). Windows e macOS vêm depois (decisão de 22/12). O Privado funciona sem Internet logo depois de instalar.
2. **O primeiro arranque não tem jargão.** Quatro passos, todos saltáveis. Nada vem escolhido pela pessoa. Diz para onde vão os dados antes de os enviar.
3. **Conversa com um modelo no computador ou na cloud.** Rápido, Equilibrado ou Inteligente. A pessoa não precisa de saber o nome do modelo.
4. **O Privado é privado.** Com o Privado ligado, nada sai do computador. O compositor diz que modelo local responde. Desligar o Privado não envia nada.
5. **Organiza o trabalho em projetos.** Cada projeto tem caderno, decisões, ficheiros e tarefas com prazo. O que um chat decide, os outros sabem.
6. **O Hoje diz o que fazer.** Tarefas de hoje e atrasadas, o que precisa de ti, as rotinas e o que vem amanhã.
7. **Agentes e rotinas trabalham sem estar a ver.** Criar um agente em três passos. Uma rotina que falha diz que falhou e porquê. Pede aprovação antes de agir.
8. **A Biblioteca guarda o que interessa.** Memórias, ficheiros e o que se fez nos chats (documentos, folhas, apresentações), com versões. Exporta para Word e PDF.
9. **Chat de código, para quem programa (avançado).** Escondido por defeito. Um repositório com várias tarefas, cada uma no seu worktree, do pedido ao merge. O agente nativo chama-se "Cortex".
10. **Atualiza só com consentimento.** A app não procura atualizações antes de a pessoa escolher. Uma atualização nunca perde dados.

---

## 2. Os pacotes do plano na v1

✓ quer dizer fundido e verificado (estado `[x]` no plano). Os tamanhos seguem o plano: S ≤ 2 dias, M ≤ 1 semana, L ≤ 2 semanas.

| Resultado | Feito | Falta |
|---|---|---|
| 1. Instalar | ✓ R5.2, R5.3, R5.4, R5.12, V1.3 | **V1.3L** `linux-package-smoke` (M): provar o AppImage e o Flatpak, com os percursos essenciais na versão construída |
| 2. Primeiro arranque | ✓ R0 (12), R2.1, R2.2, R2.9, R2.17, R2.18, R2.20, `naming-and-ia` (#161) | — |
| 3. Conversar | ✓ R1.1–R1.3, R2.3–R2.5, R2.21, R2.22, R2.39, R5.5–R5.8 | **R2.40** `answers-survive` (M), **R2.41** `apps-in-chat` (L), **R2.42** `keyless-web-search` (M), em integração |
| 4. Privado | ✓ R5.9, R5.10, R5.14, R5.15, `today-and-privado` (#163) | — |
| 5. Projetos e tarefas | ✓ R4.1–R4.9 | — |
| 6. Hoje | ✓ R6.22, `today-and-privado` (#163) | — |
| 7. Agentes e rotinas | ✓ R6.1–R6.13, R6.18–R6.20b, R6.21, R6.23, `run-end-and-canon` (#162) | **R13.8a** `automatic-scope` (M), em curso; **R13.8b** `automatic-default` (S) |
| 8. Biblioteca e ficheiros | ✓ R1.5–R1.8, R2.10–R2.16, R8.9, R8.9b, R8.25 | — |
| 9. Chat de código | ✓ R1.4, R3.1–R3.12, R3.17, R13.7b; nome "Cortex" (F6) | — |
| 10. Atualizações | ✓ R5.15 (sem procura antes de a pessoa escolher), V1.2 `data-migrations` | — |
| Para tudo | ✓ V1.1 | **V1.5** `owner-test-build` (S): o dono experimenta; **R13.2** `eval-suite-everyday` (M); **V1.4** `v1-walkthrough` (S) |

**Falta (23/12):** o que está na coluna da direita. O estado de cada pacote está no [plano](plano-de-implementacao.md).

Os pacotes V1.1 a V1.4 são novos e estão no plano, na secção [Versão pessoal 1](plano-de-implementacao.md#versão-pessoal-1).

---

## 3. O que fica fora da v1

| O quê | Porquê |
|---|---|
| R3.13–R3.16 (agentes externos por ACP, catálogo, fornecedor por agente, agente por defeito por repositório) | São para quem já usa outros agentes; o agente nativo chega para a v1. O nome ficou decidido (F6) |
| R6.14–R6.17 (governo dos agentes externos, ligar e migrar assistentes) | Extensões opcionais, desligadas por defeito; dependem da R3.13 |
| R7.1–R7.10 (voz em contínuo) | São 10 pacotes e 6 a 10 semanas, e precisam do teste com microfone do dono. "Ler em voz alta" e o ditado já funcionam (R7.0) |
| R8.5, R8.6, R8.10, R8.28 e os pedidos R2 e R3 da auditoria (traduções por domínio, registo de comandos) | Arrumação interna: a pessoa não sente a diferença e não mudam dados em disco. Baixam conflitos, mas não bloqueiam a v1. Se a R8.10 mudar um formato guardado, a proposta traz a migração |
| R8b (R8.14–R8.24, R8.26) e R8.27, R8.29 | Ligações e tipos novos são alargar antes de aprofundar (`goal.md`) |
| R9–R12 (Hub pessoal, de equipa, servidor e organização) | O servidor e a organização vêm depois de o pessoal estar estável (decisão de 17/12). A R9.17 já sabe que vai precisar de migração |
| Novos estudos de modelos e o Decider Flash (R5.16) | O Decisor medido chega. Mais 3,8 GB de RAM por mais 4 pontos não compensa (F1) |

---

## 4. O que bloqueia a publicação

A v1 não se publica enquanto uma destas linhas não estiver cumprida.

| # | Bloqueio | Como se verifica | Estado a 18/12 |
|---|---|---|---|
| 1 | O CI do `master` verde em Linux: Rust, Webview, jornadas e testes ao vivo (macOS e Windows adiados por decisão de 22/12) | As últimas corridas do `master` verdes; cada fusão esperou pelo CI (F3) | Verde desde o #153; a regra vale desde 18/12 |
| 2 | Os testes e2e (`e2e/user-journeys/`) correm no CI | V1.1 fundido; uma jornada partida faz falhar o CI | Cumprido: o trabalho "User journeys" corre em cada fusão. Falta corrê-lo na versão construída (V1.3L) |
| 3 | O teste manual da R1.4 | Duas tarefas de código com pastas diferentes não se veem; um worktree não mexe nas permissões globais | Feito a 18/12 com duas tarefas; a falha encontrada foi corrigida |
| 4 | Instaladores: Flatpak e AppImage no Linux, NSIS (e MSI) no Windows, DMG no macOS, todos com o `llama-server` dentro (R5.12) | Uma instalação nova sem rede corre o Privado; o teste de fumo V1.3 passa no Windows e no macOS | R5.12 feita: todos os pacotes trazem o `llama-server`; o `.deb` e o AppImage, construídos e abertos sem rede, correm o Privado com um modelo local. V1.3 feita: o teste de fumo (`smoke.yml`) instalou e abriu o NSIS e o DMG no Windows, no macOS Apple silicon e no macOS Intel; boas-vindas, um chat e o Privado sem rede no `llama-server` do pacote passaram nos três. Corre outra vez antes da v1 A 23/12, a versão construída falhou no arranque sem a biblioteca do ícone da barra e abria em branco as aplicações do chat: correção em curso, prova em V1.3L |
| 5 | Assinatura | As atualizações são assinadas e verificadas (sempre ligado). Assinar o programa no macOS e no Windows precisa de certificados pagos: é um custo novo, decide o dono. Sem eles, a página de transferência explica o primeiro arranque (macOS: botão direito → Abrir; Windows: aviso do SmartScreen) | Atualizações assinadas; certificados por decidir |
| 6 | Migrações prontas, porque a v1 é a primeira versão migrada | V1.2 fundido: cada ficheiro e base de dados guardados tem uma versão de formato; há um passo de migração testado; uma pasta de dados de antes da v1 (por exemplo da beta `v0.6.0-beta.3`) é posta de lado numa cópia, a app começa limpa e diz-o numa frase | V1.2 feito: `data-format.json` com a versão de cada formato ([`data-formats.md`](data-formats.md)), migrações com cópia e reposição, a pasta de antes da v1 posta de lado com aviso |
| 7 | Os formatos revistos antes de ficarem fixos | R8.9 fundido; os campos do envelope v1 revistos outra vez (risco 3 do plano) | Revistos na V1.2 (design D6 de `data-migrations`): nenhum campo muda; um campo novo é a versão 2 do envelope, com migração |
| 8 | Pedidos R2 e R3 da auditoria | Não bloqueiam: não mudam dados nem o que a pessoa vê. Ficam para depois da v1 | — |
| 9 | Uma pessoa sem conhecimentos técnicos percorre a app num perfil novo, ou um guião equivalente | V1.4: instalar, boas-vindas, um chat local e um na cloud, ligar o Privado, criar um projeto com uma tarefa, ver o Hoje, criar uma rotina, abrir um documento na Biblioteca. Cada dúvida ou palavra estranha fica escrita e corrige-se antes | Por fazer |
| 10 | Notas da versão | `changelog.md` com o que mudou desde a beta, em linguagem simples, e o aviso de que os dados da beta não passam | Por fazer |

**Até à v1 não se publica nada no canal `updater`** (F2). Uma etiqueta de versão faz o workflow de release substituir o manifesto que as betas leem, por isso não se cria nenhuma etiqueta antes da v1.

---

## 5. A ordem do trabalho até à v1

A ordem está nos [marcos do plano](plano-de-implementacao.md#ordem-dos-marcos). Já estão feitos V1.1, R1.4, R8.9, V1.2, R5.12, V1.3 e R6.20. A 23/12 falta, por esta ordem:

1. **R13.8a:** uma só política de autorizações, a começar pelas execuções numa pasta.
2. **V1.5:** a versão de teste para o dono. Depois, a passagem para o computador novo (V1.6).
3. **R13.8b:** o mesmo comportamento no Chat e em Código.
4. **V1.3L:** provar a instalação e os percursos essenciais na versão construída.
5. **R13.2:** quinze casos do dia a dia na CI.
6. **V1.4:** o percurso de uma pessoa não técnica, as correções e as notas da versão. Depois, o dono decide publicar (`goal.md`).

Enquanto isto corre, não se começam pacotes da secção 3. Um pedido novo do dono entra aqui só se for algo que uma pessoa normal sente; senão vai para depois da v1.
