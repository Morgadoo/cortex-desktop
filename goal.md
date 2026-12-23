# Objetivo

Este ficheiro é a bússola do projeto. É curto de propósito. Relê-o no início de cada sessão de trabalho, no início de cada fase e sempre que houver dúvida sobre o que fazer a seguir.

## A missão (palavras do dono, 20/12/2026)

A IA é poder. O Cortex existe para pôr esse poder **nas mãos das pessoas comuns**, e não só de quem controla modelos gigantes e fechados na nuvem. O objetivo é melhorar a vida de todos, não só de alguns, e devolver às pessoas **tempo para o que realmente gostam de fazer**.

Na prática:
- **A pessoa manda e é dona:** os dados, os modelos e as decisões ficam no computador dela, e o código é aberto.
- **Repensar a IA:** um conjunto de modelos pequenos, a trabalhar em equipa no próprio computador, deve igualar ou ultrapassar os modelos de topo da nuvem. A alegação prova-se com medições, nunca se afirma sem provas.
- **Uma ferramenta para exigir mais:** a IA deve aumentar o que cada pessoa consegue fazer, não substituí-la.

Em caso de dúvida entre duas opções, ganha a que dá mais poder e mais tempo à pessoa. Ver [visão do dono §11](docs/visao-do-dono.md).

## O objetivo

Transformar o Cortex Desktop na app descrita pela análise de dezembro de 2026: uma só aplicação, local e open source, para conversar, organizar trabalho em projetos, programar com agentes em paralelo e delegar tarefas a agentes com máquina própria. Simples para quem começa, completa para quem quer mais.

O trabalho é implementar o [plano](docs/plano-de-implementacao.md) pela ordem dos marcos: primeiro a versão pessoal em Linux, depois o resto das fases **R0 a R15**, seguindo os documentos da análise e a visão do dono.

## Como é a app quando o objetivo estiver cumprido

1. **Quatro pilares:** Chat, Projetos, Código e Agentes. Um centro de Ligações e uma Biblioteca.
2. **Simples por defeito:** quem abre a app pela primeira vez vê poucas opções. O resto está atrás de "Mostrar opções avançadas".
3. **Projetos que partilham conhecimento:** o que um chat decide, os outros sabem (caderno do projeto e registo de decisões).
4. **Código em paralelo:** um repositório tem várias tarefas, cada uma com o seu worktree, do pedido ao merge.
5. **Agentes com máquina própria:** cada agente trabalha num contentor com ecrã, que o utilizador vê ao vivo e pode assumir.
6. **Modelos por perfil:** Rápido, Equilibrado e Inteligente, na cloud ou no computador, com um Decisor que encaminha.
7. **Voz que conversa:** resposta em menos de um segundo, com interrupção por voz.
8. **Artefactos com um só esquema:** tipos diferentes, o mesmo envelope, formatos abertos.
9. **Um Hub de conhecimento:** o trabalho de uma pessoa ajuda o das outras, privado por defeito.
10. **Um sistema que cria sistemas:** cada projeto deixa peças reutilizáveis (conhecimento, regras, equipas, habilidades, código), e ao longo dos anos a pessoa constrói a sua própria base. Ver a [visão do dono](docs/visao-do-dono.md).

## Princípios que não se negoceiam

- **Local e sem telemetria.** Os dados ficam no computador. Nenhuma chamada de rede a algo que o utilizador não configurou.
- **Uma ideia, um sítio.** Não criar um segundo lugar para a mesma coisa.
- **Nunca prometer o que a app não faz.** Se uma funcionalidade precisa de uma Ligação, a app oferece-a nesse momento.
- **O utilizador manda.** Ações irreversíveis pedem confirmação. O que corre comandos ou age sozinho é aprovado e isolado.
- **Sem migrações, por agora.** A app ainda está em desenvolvimento e ninguém a usa. Pode-se mudar formatos de dados e definições sem migrar o que existe. Esta regra acaba na [versão pessoal 1](docs/versao-pessoal-1.md), a primeira versão pública: a beta `v0.6.0-beta.3` é de teste e não se migra.
- **Aprofundar os pilares antes de alargar.** Não acrescentar funcionalidades fora do roteiro.

## Onde está a verdade

| Pergunta | Documento |
|---|---|
| Que nomes e decisões valem? | [`docs/reports/VISAO-CANONICA.md`](docs/reports/VISAO-CANONICA.md) |
| Para onde vai a app a longo prazo, nas palavras do dono? | [`docs/visao-do-dono.md`](docs/visao-do-dono.md) |
| O que foi decidido pelo dono? | [`docs/reports/DECISOES.md`](docs/reports/DECISOES.md) |
| O que fazer e por que ordem? | [`docs/plano-de-implementacao.md`](docs/plano-de-implementacao.md) |
| O que entra na primeira versão pública? | [`docs/versao-pessoal-1.md`](docs/versao-pessoal-1.md) |
| E depois dela: agentes mais capazes e extensões? | [`docs/roadmap-agentes.md`](docs/roadmap-agentes.md) e [`docs/extensoes.md`](docs/extensoes.md) |
| O que está em curso, feito ou bloqueado, e que notas surgiram? | [`track.md`](track.md) |
| Porquê, e com que detalhe? | Relatórios [`docs/reports/00`](docs/reports/00-relatorio-principal.md) a `10`; resumo em [`SINTESE.md`](docs/reports/SINTESE.md) |
| Como se planeia cada alteração? | OpenSpec: `openspec/config.yaml` e `openspec/changes/` |
| Como se escreve e verifica o código? | `CONTRIBUTING.md` e `docs/architecture.md` |

Se dois documentos discordarem, vale a visão canónica. Se a visão canónica estiver errada, corrige-se primeiro a visão canónica.

## Como se trabalha

1. **Pela ordem dos marcos do plano.** Vários pacotes podem avançar em paralelo quando não mexem nos mesmos ficheiros, com uma só integração de cada vez. O primeiro passo aberto dos marcos nunca fica parado.
2. **Planear antes de escrever código.** A partir de R1, cada pacote começa como uma alteração OpenSpec (proposta, desenho, tarefas, requisitos). As correções pequenas não precisam.
3. **Um branch e um pull request por pacote.** Commits pequenos, mensagens em inglês.
4. **Verificar antes de dar por feito.** Correr as verificações de `CONTRIBUTING.md`, testar na app real com capturas de ecrã, e nunca enfraquecer um teste para o fazer passar.
5. **Fundir quando o CI passa.** Depois, arquivar a alteração OpenSpec e atualizar o estado no plano.
6. **Dizer a verdade no estado.** Um pacote só está "feito" quando está fundido e verificado. O que não foi verificado fica escrito como tal.

## Quando parar e perguntar ao dono

- Uma decisão de produto que não está em `DECISOES.md` nem na visão canónica.
- Apagar dados de utilizadores, reescrever histórico do git, ou publicar uma versão da app.
- Um custo novo (serviços pagos, consumo grande de modelos na cloud).
- Questões legais ou de licenças (por exemplo, a licença do servidor do Hub, cópias de páginas de terceiros).
- Segredos, chaves ou dados pessoais que apareçam onde não deviam.

## O que só o dono pode fazer

- Testar com pessoas reais os nomes "Artefactos" e "Receita de dados" (antes de R2).
- Testar a voz com microfone e os modelos em português europeu.
- Arranjar a equipa-piloto de 3 a 5 pessoas para o Hub (antes de R11).
- Pedir o parecer jurídico e confirmar as condições de uso das fontes de dados públicas.
- Revogar a chave antiga da Google e fechar os alertas de segredos no GitHub.

## Estado

O dia a dia está em [`track.md`](track.md): o que está em curso, o que vem a seguir, o que está feito e as notas. A lista completa de fases e pacotes está em [`docs/plano-de-implementacao.md`](docs/plano-de-implementacao.md). Este ficheiro só muda se o objetivo mudar.

No fim de cada passo de trabalho: atualizar o `track.md`. No fim de cada pacote: marcar também o plano.
