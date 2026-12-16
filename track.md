# Acompanhamento

Diário de trabalho do projeto: o que está a ser feito agora, o que vem a seguir, o que já está feito e as notas que vão surgindo. É atualizado no fim de cada passo de trabalho.

- O objetivo está em [`goal.md`](goal.md).
- A lista completa de fases e pacotes está em [`docs/plano-de-implementacao.md`](docs/plano-de-implementacao.md).
- Este ficheiro é o registo do dia a dia. Quando um pacote fica feito, marca-se aqui e no plano.

**Estados:** ⏳ em curso · ⏭️ a seguir · ✅ feito · ⛔ bloqueado · 💬 à espera do dono

Última atualização: 2026-12-16

---

## Agora

| Estado | O quê | Onde | Notas |
|---|---|---|---|
| ⏳ | **Interface portuguesa com "tu"** (319 frases) e 3 frases que nunca eram traduzidas | branch `i18n/pt-tu`, sobre a R0 | Commit feito; falta o teste Rust das línguas (depois das medições) e o PR, depois de fundir o #17. |
| ⏳ | **R0, correções rápidas** | PR #17 | Revisto por mim e testado na app; à espera do CI. |
| ⏳ | **PR de `goal.md`, `track.md` e do plano** | branch `docs/goal-and-plan` | Plano escrito: 13 fases, cerca de 150 pacotes. Abro o PR depois de fundir o #15. |
| ⏳ | **Envelope de artefactos v1**, especificação | PR #18 | Válida no OpenSpec; exemplos validados contra o esquema. A seguir: o crate `cortex-artifacts`. |
| ⏳ | **Propostas OpenSpec da fase R1** (7 alterações) | PR #19 | Válidas; à espera do CI. |
| ⏳ | **R1.6 crate `cortex-artifacts`** | branch `feat/artifact-envelope-v1` | Em implementação. |
| ⏳ | **R1.1 medições de desempenho** | branch `feat/perf-baseline` | Em implementação; medições depois das 02:20. |
| ⏳ | **R1.4 permissões por sessão** | branch `feat/session-scope-permissions` | Em implementação; com revisão de segurança. |
| ⏳ | **Medições dos modelos neste PC** | `docs/reports/05-modelos-locais.md` | Troca as velocidades estimadas por medidas; depois atualizar a síntese, a visão canónica e o relatório principal. |
| ⏳ | **PR #15, relatórios da análise** | branch `docs/analise-2026-12` | À espera do job de Rust no CI; fundir quando passar. |
| ⏳ | **PR #16, OpenSpec** | branch `chore/openspec` | À espera do CI; fundir depois do #15. |

| ⏳ | **CI só corre o que a alteração afeta** (pedido do dono) | PR #20 | Um job novo num runner do GitHub decide o que corre; documentação não usa o runner próprio. O próprio PR corre tudo, porque muda o `ci.yml`. |

## A seguir

1. ⏭️ Fundir os PRs #15 e #16; abrir e fundir o PR de `goal.md`, `track.md` e do plano.
2. ⏭️ Fundir os PRs #17 (R0) e #18 (envelope) quando o CI passar.
3. ⏭️ Commit das medições dos modelos (novo branch, porque o #15 já terá sido fundido).
4. ⏭️ **R1, base:** primeira alteração feita com OpenSpec do princípio ao fim (medir o desempenho do turno e do streaming; permissões por sessão).

## Feito

| Data | O quê | Onde |
|---|---|---|
| 2026-12-15 | Base estável: PRs #13 e #14 fundidos, alertas de dependências resolvidos, ambiente de desenvolvimento montado | `master` @ `836e100` |
| 2026-12-16 | Análise completa: 11 relatórios, síntese ilustrada, visão canónica, 46 decisões | `docs/reports/` (PR #15) |
| 2026-12-16 | Todas as recomendações de `DECISOES.md` aceites pelo dono | `docs/reports/DECISOES.md` |
| 2026-12-16 | Dados pessoais retirados das capturas e dos textos | PR #15 |
| 2026-12-16 | Dados de teste apagados da app (agente, projeto e conversas da auditoria) | — |
| 2026-12-16 | OpenSpec 2.4.1 configurado, com as regras do projeto e a telemetria desligada | PR #16 |
| 2026-12-16 | `goal.md`, `track.md` e plano de implementação escritos | branch `docs/goal-and-plan` |

## Bloqueado ou à espera

| Estado | O quê | De quem depende | Bloqueia |
|---|---|---|---|
| 💬 | Testar os nomes "Artefactos" e "Receita de dados" com três pessoas não técnicas | Dono | R2 (só os nomes na interface) |
| 💬 | Teste dos modelos em português europeu | Dono (ou um conjunto de teste preparado por mim e avaliado por ele) | Modelo por defeito em R5 |
| 💬 | Revogar a chave OAuth antiga da Google e fechar os alertas de segredos #1 e #2 | Dono | Nada no roteiro |
| 💬 | Equipa-piloto de 3 a 5 pessoas para o Hub | Dono | R11 |
| 💬 | Parecer jurídico sobre cópias de páginas de terceiros; condições de uso da API da DGEG | Dono | R10 (partilha de cópias); receitas de exemplo |

## Decisões tomadas pelo caminho

Decisões pequenas que não estavam em `DECISOES.md`. As de produto vão para lá; aqui ficam as de trabalho.

| Data | Decisão | Porquê |
|---|---|---|
| 2026-12-16 | **Sem migrações** até à primeira versão pública | O dono confirmou que ninguém usa a app ainda. |
| 2026-12-16 | O OpenSpec **não** é dependência do projeto; corre por `scripts/openspec.sh` com `npx` | Como dependência trazia uma versão do `tar` com três avisos de segurança graves. |
| 2026-12-16 | Os PRs são fundidos por mim quando o CI passa | O dono entregou a implementação até ao fim; pode mudar a regra quando quiser. |
| 2026-12-16 | Quadro branco e 3D ficam em R8 como pacotes opcionais (decisão B4) | Assumido até indicação em contrário. |
| 2026-12-16 | A persona programadora dos relatórios chama-se "Tiago" | Tinha o primeiro nome do dono; o repositório é público. |

## Notas e descobertas

Coisas que surgiram durante o trabalho e que convém não perder.

- **NPU deste PC:** existe e o Linux reconhece-a, mas tem 13 TOPS (geração anterior). Não serve para o chat. Experiência possível depois de R7, só para transcrição de voz e embeddings.
- **Placa de 4 GB:** o chat local e a voz local não cabem ao mesmo tempo. Regra: um dono da placa de cada vez.
- **Runner de CI:** o job de Rust corre no runner próprio e é o mais lento; os outros três jobs acabam em um a dois minutos.
- **Pesquisa web:** a quota esgota-se depressa. Há um SearXNG local em `127.0.0.1:8888` (contentor `searxng-claude`; arrancar com `podman start searxng-claude` depois de reiniciar o PC).
- **App para testes:** corre num ecrã virtual dentro da toolbox `cortex-dev`; não tem microfone, por isso a voz não se consegue testar ali.
- **Conversa de teste que ficou:** "Perguntas de teste sobre a Revolução de 1974". O dono pediu para a deixar.
- **Licença do OpenSCAD:** falta confirmar se é "GPL-2.0 ou posterior" antes de o incluir (3D, R8).
- **Resto do Lumo no código:** ids internos como `proton_mail` e `proton-lumo://` ficam para a limpeza de R8.
- **Alerta Dependabot #53 (glib):** vem do GTK3 do Tauri e não se resolve deste lado.

## Regras de autonomia (2026-12-16, o dono está ausente até ao fim)

Perguntei antes de o dono sair e ele respondeu "podes, está tudo autorizado":

1. Fundo eu cada PR no `master` quando o CI passa.
2. Quando um passo depende do dono (testes com pessoas, voz com microfone, parecer jurídico), avanço com a recomendação de `DECISOES.md` e anoto aqui. Exceção: R11 (servidor do Hub) não avança sem a equipa-piloto.
3. Gateway `ai.novo3d.pt`: **só Sonnet, Haiku ou modelos mais baratos** (nunca Opus nem Fable). Tem também um modelo local, Qwen 3.8, mais lento, que se pode usar. Uso moderado: sem testes de carga.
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
  - Os modelos servidos pelo gateway não estão no catálogo, por isso contam como "não raciocinam" e o nível de pensamento fica escondido. O motor já não lhes pedia raciocínio. Corrigir em R5 (catálogo para modelos de gateways).
  - A OpenAI desliga `tts-1`, `tts-1-hd` e `gpt-4o-mini-tts` a 6/1/2027. A R0 deixou de adivinhar `tts-1`; o "ler em voz alta" com o fornecedor OpenAI deixa de funcionar nessa data. A voz local chega em R7.
  - A pílula de aprovação continua no Chat: os modos de aprovação controlam todas as ferramentas. Decidir em R2 (Básico/Avançado).
  - Os pedidos de pasta dos worktrees ainda vão para as permissões globais: resolve-se em `R1.4`.
- **Permissões guardadas pelo dono:** as definições têm uma pasta antiga gravada com `%20` (anterior à R0). Fica como está; a R0 só corrige escolhas novas.
- **Teste na app em Xvfb:** os atalhos globais e o seletor de pastas do GTK respondem mal sem gestor de janelas. Uma vez o texto foi parar ao chat e criou uma sessão de código por engano; parei-a e apaguei-a (está nos eliminados durante 30 dias).
- **Envelope v1, decisões minhas** (o dono delegou a revisão dos campos): ficheiro `artifact.json` (não `artefacto.json`, como dizia B3), ids UUIDv7, crate próprio `cortex-artifacts`. Atualizar a visão canónica e B3 depois de fundir o #15. B5 manda cifrar por defeito: aplicar em R2.

## Perguntas em aberto

- A licença do servidor do Hub (GPL-3.0 ou AGPL-3.0). Só é preciso decidir em R11.
