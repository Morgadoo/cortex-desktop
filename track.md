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
| ⏳ | **R0, correções rápidas** (12 correções, um commit cada) | branch `fix/r0-correcoes-rapidas` | Sem migrações. A troca da voz `tts-1` depende de confirmar o modelo de substituição na página da OpenAI. Falta a minha revisão do diff e o teste na app. |
| ⏳ | **PR de `goal.md`, `track.md` e do plano** | branch `docs/goal-and-plan` | Plano escrito: 13 fases, cerca de 150 pacotes. Abro o PR depois de fundir o #15. |
| ⏳ | **Envelope de artefactos v1** (primeira alteração OpenSpec) | branch `spec/artifact-envelope-v1` | Esquema JSON, exemplos e a especificação. |
| ⏳ | **Medições dos modelos neste PC** | `docs/reports/05-modelos-locais.md` | Troca as velocidades estimadas por medidas; depois atualizar a síntese, a visão canónica e o relatório principal. |
| ⏳ | **PR #15, relatórios da análise** | branch `docs/analise-2026-12` | À espera do job de Rust no CI; fundir quando passar. |
| ⏳ | **PR #16, OpenSpec** | branch `chore/openspec` | À espera do CI; fundir depois do #15. |

## A seguir

1. ⏭️ Fundir os PRs #15 e #16; abrir e fundir o PR de `goal.md`, `track.md` e do plano.
2. ⏭️ Rever o diff da R0, correr a app e tirar capturas de cada correção; abrir o PR da R0.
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

## Perguntas em aberto

- A licença do servidor do Hub (GPL-3.0 ou AGPL-3.0). Só é preciso decidir em R11.
