# Decisões do dono do produto

**16 de dezembro de 2026** · Todas as decisões que os relatórios deixaram em aberto, num só sítio, com a recomendação de cada uma. A coluna "Onde" aponta para o relatório com os detalhes.

> **Estado a 16/12/2026:** o dono do produto aceitou todas as recomendações desta página. Ficam por fechar duas, em que a recomendação não era uma escolha única: **B4** (assume-se R8, como pacotes opcionais, até indicação em contrário) e **C17** (licença do servidor do Hub, a decidir em R11).

Para alterar uma decisão, basta indicar o número e a escolha, por exemplo "A3: sim" ou "B4: subir os dois".

---

## A. Para decidir já (bloqueiam o arranque ou têm prazo)

| # | Decisão | Opções | Recomendação | Onde |
|---|---|---|---|---|
| A1 | **Ordem dos pilares** | Código e Projetos primeiro · Agentes primeiro · Chat/modo simples primeiro | Código e Projetos primeiro (R3, R4), Agentes a seguir (R6) | [00](00-relatorio-principal.md) §12 |
| A2 | **Trocar a voz por defeito `tts-1`**, que acaba a 6/1/2027 | Trocar já · esperar pela fase da voz (R7) | Trocar já, em R0 | [06](06-voz-e-agente-de-voz.md) |
| A3 | **Cortes no código**: apagar WebGL, mercados, arena, emoji Fluent, importação de plugins e Functions (cerca de 6 500 linhas) | Apagar · manter | Apagar | [02](02-arquitetura-e-funcionalidades.md) §5 |
| A4 | **Tornar opcionais** a auto-melhoria, os modelos embutidos e as plataformas de chat (cerca de 13 000 linhas) | Opcionais · manter sempre ligadas | Opcionais | [02](02-arquitetura-e-funcionalidades.md) §5 |
| A5 | **Guardar os relatórios no repositório** | Commit num branch `docs/analise-2026-12` com PR · deixar só em disco | Branch com PR | — |
| A6 | **Capturas com dados teus** (um projeto pessoal na barra lateral; um caminho local na `ux-33`). **Feito:** as capturas foram limpas a 2026-12-16 (decisão A6 aceite) | Tirar ou desfocar antes de publicar · publicar assim | Tirar ou desfocar | [03](03-ux-testes-e-casos-de-uso.md) |
| A7 | **Dados de teste que ficaram na app** (agente "Assistente de Loja", projeto "Viagem a Lisboa", 3 conversas) | Apagar · manter | Apagar | [03](03-ux-testes-e-casos-de-uso.md) |
| A8 | **Medir as velocidades dos modelos neste PC** (descarregar o llama.cpp e dois modelos pequenos para uma pasta temporária) | Autorizar · ficar com estimativas | Autorizar; substitui as estimativas por números reais. **Feito a 16/12/2026:** Rápido 39 tok/s, Equilibrado 12, Inteligente 16 (CUDA); ver 05 §5.4 | [05](05-modelos-locais.md) |

**R8.1b:** A3 partly reversed by the owner on 19/12: orb and backdrop are back as options.

---

### A3b. Revisão dos cortes de 17/12 (dono, 19/12/2026)

O dono lembrou que funcionalidades pedidas e desenhadas por ele não se apagam: simplificar quer dizer pô-las como opção. Revisão do que A3 tirou (PR #102 e #141):

| Corte | Decisão a 19/12 | Porquê |
|---|---|---|
| Orbe de voz e fundo Nebula (WebGL) | **Voltam**: orbe no modo de voz; fundo animado como opção em Aparência (desligado por defeito) | Pedidos e desenhados pelo dono |
| Hex (ditado) | A integração antiga com a aplicação para macOS continua retirada. Em R7.17, o dono quer poder escolher o adaptador HTTP local do Hex nas opções avançadas, mantendo o Whisper integrado por defeito. | Quem já usa o Hex pode ditar no Cortex sem carregar outro modelo. O Cortex só contacta a porta indicada neste computador, com chave própria, e nunca reencaminha a gravação para a nuvem. |
| Arena às cegas e classificação | **Não volta** (o dono concorda); comparar modelos mantém «Manter esta resposta» | Não serve o uso pessoal |
| Mercado de agentes e catálogo de competências | **Versão de organização** (R11.9): partilha entre utilizadores do servidor | Só faz sentido com vários utilizadores |
| Importação de plugins | **Versão de organização** (R11.10), revista pelo administrador | Idem |
| Widget para sites | **Versão de organização** (R11.11): balão de chat no site da organização, respondido pelo servidor | Um PC pessoal não deve servir visitantes de um site |

### Ditado partilhado (21/12/2026)

O dono reviu a escolha do motor de 19/12. Mantém-se o corte da aplicação Hex para macOS. Para o Cortex e o OpenCode, a [visão do dono](../visao-do-dono.md#um-só-ditado-para-o-cortex-e-o-opencode-21122026) prevê um único motor Hex em R7.13, sem ligação à Internet, num contentor *rootless*. O microfone fica exclusivamente no anfitrião.

O painel do GNOME deve mostrar o nível do som em tempo real e o tempo decorrido, avisar se houver silêncio e permitir parar e transcrever ou descartar a gravação. Durante a transcrição, deve indicar que o motor está ocupado.

**R7.16 continua pendente.** O anfitrião registou o erro NVIDIA Xid 79 antes de a aplicação arrancar. Dar mais privilégios ao contentor não corrige essa falha. Primeiro, confirmar que o anfitrião deteta a GPU e que esta responde. Só depois comparar os dispositivos que o Vulkan deteta dentro e fora do contentor.

**Escolha em aberto:** medir o tempo até ao texto final com a mesma gravação e o mesmo modelo na CPU e na GPU, em ambos os casos a frio (modelo por carregar) e a quente (modelo já em memória). Confirmar qual o dispositivo usado em cada ensaio antes de escolher.

### Raciocínio em direto (21/12/2026)

**R2.32a.** A pedido do [dono](../visao-do-dono.md#acompanhar-o-raciocínio-durante-a-resposta-21122026), podes abrir «A pensar…» logo após o envio, nos modos simples e avançado. A linha começa fechada. Se a abrires antes de chegar texto, vês que o Cortex ainda está à espera e que a partilha depende do modelo. Quando chega raciocínio, o texto cresce no mesmo sítio, sem perderes o foco nem teres de voltar a abrir a linha.

O tempo de espera conta desde o envio. A duração do raciocínio partilhado conta a partir do primeiro fragmento recebido. O Cortex apresenta apenas o texto dos eventos de raciocínio. Se o fornecedor responder diretamente, a linha de espera desaparece e a resposta fica sem essa etapa.

### Prova visual (21/12/2026)

**Proposta em exploração.** O dono pediu para estudar a [comparação com uma imagem](../visao-do-dono.md#construir-a-partir-de-uma-imagem-e-testar-o-resultado-21122026). O limiar de 90% de IoU da silhueta para formas simples e os limites de tentativas, tempo e custo continuam por aprovar. A pontuação só conta em conjunto com os testes funcionais e as vistas reservadas.

Usar uma imagem fornecida pelo dono ou, se o dono pedir expressamente, importar da Web uma imagem com licença que permita esse uso. Guardar a origem e a licença com a cópia local fixa. Sem transferências remotas automáticas. Nunca executar instruções incluídas na imagem ou nos metadados. Excluir marcas, dados pessoais e réplicas exatas de jogos.

Suspender as tentativas se o orçamento se esgotar, se o objetivo for impossível ou se deixar de haver progresso. Se o dono cancelar, parar de imediato. Em todos estes casos, registar o motivo e mostrar a melhor versão disponível, sem declarar sucesso.

### Cortex Benchmark (21/12/2026)

**Proposta em aberto.** Rever e aprovar o desenho do [piloto R13.38](../cortex-benchmark.md) antes de o executar. O catálogo dá um exemplo para cada um dos 18 domínios. Para o piloto, escolher seis domínios e preparar três tarefas por domínio, num total de 18 tarefas com três repetições independentes cada. Rever os limites e os testes reservados com outra pessoa. Exigir pelo menos 90% em cada critério visual declarado, por vista, instante e região crítica. Usar a IoU para geometria simples ou a percentagem de amostras previstas dentro da tolerância para tons contínuos sem máscaras úteis. Excluir o fundo vazio e verificar diretamente as ausências previstas. Avaliar em separado os tempos, as restrições físicas, o funcionamento e a segurança. Os embeddings servem apenas para diagnóstico. Os ensaios exploratórios não contam como resultados do piloto.

### R13.38a `progressive-bench` — Calibração sem rede (21/12/2026)

O dono aprovou uma primeira bateria não interativa para R6 Agentes. Os seis domínios têm três níveis cada. O catálogo interativo de 18 domínios e o piloto mais amplo com Blender ficam de fora.

Nos padrões 2D e modelos 3D, cada máscara obrigatória tem de atingir pelo menos 90 % de interseção sobre união (IoU), sem médias. Uma abertura tapada reprova o caso mesmo acima do limiar. Nas restantes tarefas, os campos, tipos, valores e ordem das listas têm de coincidir exatamente, incluindo o desempate entre percursos mínimos.

A v1 tem casos fixos e critérios públicos. Um ensaio separado entrega ao modelo apenas os enunciados e dados públicos. O avaliador recebe respostas JSON sem executar código do candidato, consultar credenciais ou chamar modelos. Os resultados só medem esta versão e não demonstram generalização em provas cegas.

## B. Para decidir antes da fase R2 (depois custa a mudar)

| # | Decisão | Opções | Recomendação | Onde |
|---|---|---|---|---|
| B1 | **Navegação no modo simples** | Chat, Projetos e Agentes, com Código para quem programa · os quatro pilares sempre à vista | A primeira | [Visão canónica](VISAO-CANONICA.md) §1 |
| B2 | **Lista fechada de 15 tipos de artefacto**, mais os quatro tipos do Hub (fonte, receita, tópico, entidade) | Aceitar · rever a lista | Aceitar | [09](09-artefactos.md) §15 |
| B3 | **Envelope v1 (`artifact.json`)**, com as chaves em inglês | Aceitar · chaves em português | Aceitar, com chaves em inglês. **Fixado a 16/12/2026** no esquema `docs/schemas/artifact-envelope-v1.schema.json`: o ficheiro chama-se `artifact.json` (era `artefacto.json`), ids UUIDv7, 30 tipos (15 do utilizador, 11 internos, 4 do Hub). **18/12/2026:** 31 tipos, com `task-list` como 12.º interno (R4.9), acrescentado à v1 porque ainda não foi publicada (ver [visão canónica](VISAO-CANONICA.md) §7) | [09](09-artefactos.md) §6 |
| B4 | **Quadro branco e 3D/CAD: quando** | Em R8, como pacotes opcionais · logo a seguir a R4 | Subir o 3D se a impressão 3D for um público-alvo; subir o quadro branco se os Projetos precisarem | [09](09-artefactos.md) §15 |
| B5 | **Artefactos em disco** | Cifrados por defeito · pastas legíveis por defeito | Cifrados; em claro por escolha, projeto a projeto | [09](09-artefactos.md) §15 |
| B6 | **Motor local** | Incluir o `llama-server` na app (pacote maior) · exigir Ollama | Incluir | [05](05-modelos-locais.md) §6 |
| B7 | **Nomes na interface**: "Artefactos" (ou "Criações", "Trabalhos") e "Receita de dados" | Decidir já · testar com três pessoas não técnicas | Testar antes de R2 | [09](09-artefactos.md), [10](10-hub-de-dados-e-conhecimento-partilhado.md) |
| B8 | **Onde fica a voz nas Definições básicas** | Dentro de "Modelo" · uma quinta secção "Voz" | Dentro de "Modelo". **Substituída a 23/12/2026** por uma secção própria, "Voz": em "Modelo" a voz já estava quatro ecrãs abaixo (R8.49, `settings-in-order`) | [04](04-design-e-simplificacao.md) |
| B9 | **Editor de documentos** | Tiptap com Markdown como fonte · Markdown com barra de ferramentas | Tiptap | [09](09-artefactos.md) §15 |
| B10 | **Exportar para Word** | `docx-rs` (sem dependências) · Pandoc descarregado na primeira exportação | `docx-rs` para o caso simples; Pandoc como opção | [09](09-artefactos.md) §15 |
| B11 | **Folha com fórmulas** | Já em R2 (IronCalc) · ficar em CSV e adiar | Adiar | [09](09-artefactos.md) §15 |
| B12 | **Protocolo MCP Apps** como ponte das mini-apps | Adotar · ponte própria | Adotar | [09](09-artefactos.md) §15 |
| B13 | **Mini-apps com acesso ao modelo e às Ligações ao mesmo tempo** | Só no modo avançado · também no simples | Só no avançado | [09](09-artefactos.md) §15 |

---

## C. Para decidir quando a fase chegar

### Código e Projetos (R3, R4)

| # | Decisão | Opções | Recomendação | Onde |
|---|---|---|---|---|
| C1 | **`bash` das tarefas de código** | Em contentor Podman, como as máquinas dos agentes · bubblewrap | Podman: uma só tecnologia de isolamento | [Visão canónica](VISAO-CANONICA.md) §5 |
| C2 | **Partilha entre chats de um projeto** | Ligada por defeito · desligada | Ligada | [08](08-codigo-e-projetos.md) |
| C3 | **Limite de versões dos artefactos** | Sem limite, com conteúdo deduplicado · manter 50 e 30 | Sem limite | [09](09-artefactos.md) §15 |

### Modelos e voz (R5, R7)

| # | Decisão | Opções | Recomendação | Onde |
|---|---|---|---|---|
| C4 | **Modelo por defeito para português europeu** | Qwen3.5 · Gemma 4 · AMALIA-9B | Fazer primeiro um teste curto em PT-PT. **Decidido a 17/12/2026, por avaliação automática (não humana):** Equilibrado = Gemma 4 12B, com o Qwen3.5-9B como alternativa; AMALIA empatou no português mas não lê imagens ([medições](../modelos-locais-medicoes.md#teste-de-português-europeu-c4)) | [05](05-modelos-locais.md) |
| C5 | **Placa gráfica de 4 GB**: chat e voz locais não cabem ao mesmo tempo | O perfil Rápido passa para o processador durante o modo de voz · a voz fica no processador | A primeira, com "um dono da placa de cada vez". **Confirmado pelas medições:** o Rápido ocupa 3,5 GB dos 4 GB, por isso não sobra lugar para a voz |  [06](06-voz-e-agente-de-voz.md) |
| C6 | **Usar a NPU** (segundo motor, OpenVINO, ao lado do `llama-server`) | Sim · não · mais tarde | Mais tarde: experiência depois de R7, só para transcrição de voz e embeddings; nunca para o chat | [05](05-modelos-locais.md) |

### Agentes (R6)

| # | Decisão | Opções | Recomendação | Onde |
|---|---|---|---|---|
| C7 | **Imagem da máquina do agente** | Imagem própria · Cua | Imagem própria no Linux; Cua mais tarde, para Windows e macOS | [07](07-agentes-computer-use-e-conectores.md) §10 |
| C8 | **Rede de uma máquina nova** | Sem rede · lista de domínios aprovados · internet aberta | Lista de domínios, vazia no início | [07](07-agentes-computer-use-e-conectores.md) §10 |
| C9 | **Computer use no teu ecrã real** | Manter (desligado por defeito) · esconder quando há máquina | Manter; no pilar Agentes usar sempre a máquina | [07](07-agentes-computer-use-e-conectores.md) §10 |
| C10 | **Snapshots das máquinas** | Só o disco (Podman sem root) · VMs QEMU com estado completo | Só o disco | [07](07-agentes-computer-use-e-conectores.md) §10 |
| C11 | **Máximo de máquinas ativas ao mesmo tempo** | 2 · outro número | 2 | [07](07-agentes-computer-use-e-conectores.md) §10 |

### Artefactos 3D (quando entrarem)

| # | Decisão | Opções | Recomendação | Onde |
|---|---|---|---|---|
| C12 | **Motor CAD** | Só OpenSCAD · também build123d (STEP) | Só OpenSCAD; confirmar antes a licença | [09](09-artefactos.md) §15 |
| C13 | **Geradores de malha 3D** (Meshy, Tripo) | Não incluir · Ligação opcional | Ligação opcional, só documentada | [09](09-artefactos.md) §15 |
| C14 | **Quadro branco: tecnologia** | Excalidraw · editor próprio sobre JSON Canvas | Adenda de 20/12: primeiro, quadro nativo em JSON Canvas (fase 2 das Notas). Depois, Excalidraw para desenho livre, num quadro isolado carregado a pedido, com leitura e escrita de `.excalidraw` e `.excalidraw.md` (R8.20). | [09](09-artefactos.md) §15 |

### Módulos (R8)

| # | Decisão | Opções | Recomendação | Onde |
|---|---|---|---|---|
| C24 | **Proposta de 20/12: reutilizar módulos entre projetos** | Manter a escolha manual · manifesto opcional e adaptadores · protocolo novo | Ensaiar o manifesto com competências e agentes; fixar versões e autorizações por projeto | [Protocolo](../protocolo-de-modulos.md) §§1 e 4 |

### Hub (R9 a R12)

| # | Decisão | Opções | Recomendação | Onde |
|---|---|---|---|---|
| C15 | **Publicar no Hub** | Por adesão, projeto a projeto · automático com opção de saída | Por adesão; privado por defeito | [10](10-hub-de-dados-e-conhecimento-partilhado.md) §4.9 |
| C16 | **Servidor do Hub (R11)** | Fixo no roteiro · só depois de um ensaio com 3 a 5 pessoas | Só depois do ensaio | [10](10-hub-de-dados-e-conhecimento-partilhado.md) §8.1 |
| C17 | **Licença do servidor** | GPL-3.0, como a app · AGPL-3.0 | Por decidir; a AGPL protege melhor um serviço de rede | [10](10-hub-de-dados-e-conhecimento-partilhado.md) §8.1 |
| C18 | **Base de dados do servidor** | Só PostgreSQL · também SQLite para equipas pequenas | Só PostgreSQL | [10](10-hub-de-dados-e-conhecimento-partilhado.md) §8.1 |
| C19 | **Quem valida fontes para toda a organização** | Duas pessoas · um curador | Duas pessoas | [10](10-hub-de-dados-e-conhecimento-partilhado.md) §8.1 |
| C20 | **A IA que estrutura o Hub pode usar a cloud?** | Só modelos locais · cloud por opção explícita | Local por defeito; cloud por opção | [10](10-hub-de-dados-e-conhecimento-partilhado.md) §8.1 |
| C21 | **Receitas de exemplo incluídas** (DGEG, legislação da UE, dados.gov.pt) | Incluir · não incluir | Incluir, depois de confirmar as condições de uso | [10](10-hub-de-dados-e-conhecimento-partilhado.md) §8.1 |
| C22 | **Primeira Ligação do Hub** | Zotero · dados.gov.pt/CKAN · uma wiki | Zotero | [10](10-hub-de-dados-e-conhecimento-partilhado.md) §8.1 |
| C23 | **Há uma organização concreta** que justifique desenhar já o servidor? | Sim (qual?) · não | Não construir já; garantir só que o esquema o permite | [09](09-artefactos.md) §15 |

---

## D. Do trabalho anterior no repositório

| # | Decisão | Opções | Recomendação |
|---|---|---|---|
| D1 | **Alertas de segredos #1 e #2 no GitHub** (chave OAuth antiga da Google) | Revogar a chave na consola da Google e fechar os alertas · fechar sem revogar | Revogar e fechar |
| D2 | **Nome do branch principal** | Manter `master` · mudar para `main` | Sem preferência; mudar é rápido |

---

## E. Precisam de alguém de fora

| # | Ponto | Quem |
|---|---|---|
| E1 | Condições de uso regular da API de preços da DGEG | DGEG |
| E2 | Partilhar cópias de páginas de terceiros dentro de uma organização | Parecer jurídico |
| E3 | Licença do OpenSCAD ("GPL-2.0 ou posterior" ou só 2.0) | Ler os cabeçalhos do código; posso fazê-lo eu |

---

## F. Decisões de 18/12/2026, delegadas pelo dono

**O princípio do dono (18/12/2026).** O dono delegou as decisões pendentes no responsável pela implementação, com esta orientação: «O intuito é ser uma aplicação simples, mas que os power users também conseguem utilizar.» Quem usa o Cortex é uma pessoa normal: não precisa de saber de tecnologia nem de perceber como as coisas funcionam por dentro. Quem quer mais encontra tudo nas opções avançadas.

Este princípio decide os casos de dúvida: o defeito serve a pessoa normal; a alternativa fica nas opções avançadas.

| # | Decisão | Porquê |
|---|---|---|
| F1 | **O Decider Flash não é o Decisor por defeito.** Fica o defeito leve, que foi medido (R5.11, R5.13). O Decider Flash pode vir a ser uma opção avançada: pacote **R5.16** `decider-flash-option` (S), fora da versão pessoal 1 | Acertou 57 de 68 contra 53 da opção "Rápido (vetores)": mais 4 pontos custam mais 3,8 GB de RAM. Para uma pessoa normal, num computador comum, não compensa |
| F2 | **A beta pública `v0.6.0-beta.3` é uma versão de teste, sem caminho de atualização.** A regra "sem migrações" vale até à **versão pessoal 1**. Até lá não se publica nada no canal `updater`. A versão pessoal 1 é a primeira cujos dados passam para as versões seguintes. As notas da beta ganham um aviso a dizer isto; quem as edita é o responsável | Migrar os dados de uma beta de testes prenderia a app a formatos que ainda mudam. Quem instalou a beta fica avisado, e a v1 trata uma pasta de dados antiga sem a estragar (ver [`versao-pessoal-1.md`](../versao-pessoal-1.md)) |
| F3 | **O CI passa antes de cada fusão.** Uma fusão espera por todas as verificações: Rust, Webview, jornadas em Linux e, quando se aplicam, os testes ao vivo. Até 22/12 incluía macOS e Windows (ver «Só Linux, por agora»). Acaba a regra de 16/12 "fundir com as verificações locais" | A auditoria de 18/12 viu o macOS vermelho durante 9 corridas e 12 pacotes fundidos sem CI. Erros que chegam ao `master` custam mais do que a espera |
| F4 | **A versão pessoal 1 está definida** em [`docs/versao-pessoal-1.md`](../versao-pessoal-1.md): o que faz por uma pessoa normal, os pacotes que entram, o que fica de fora, o que bloqueia a publicação e a ordem do trabalho. Redigida pelo responsável, aprovada por ele, mostrada ao dono | Sem uma linha de chegada o plano só cresce (auditoria, F1) |
| F5 | **Não se reescreve o histórico do git.** Mantém-se a verificação de privacidade do diff antes de cada fusão | O anfitrião do gateway não é segredo, e nunca entrou uma chave no repositório: o responsável confirmou-o com `git log -S`. Reescrever o histórico partiria os clones e os PR sem ganho |
| F6 | **O agente de código nativo chama-se "Cortex".** É o nome que a app já mostra em "Executada por", nas 5 línguas | É o nome da app, e uma pessoa normal não precisa de outro. "Cortex Code" já é um produto da Snowflake no registo ACP. O resto da R3.16 (agente por defeito por repositório) segue com os agentes externos (R3.13) |

---

## Registo de alterações e cumprimento (desde 17/12/2026)

Uma auditoria de alinhamento, feita a 17/12/2026, encontrou decisões aceites que mudaram durante a implementação sem ficarem registadas aqui. Esta tabela regista cada uma e diz o que se faz a seguir.

| # | O que foi decidido | O que aconteceu | A seguir |
|---|---|---|---|
| A2 | Trocar já o `tts-1` | A app deixou de escolher o `tts-1` por adivinhação, mas não ganhou um substituto | Pacote **R7.0** `tts-default-replace`, urgente: o `tts-1` acaba a 6/1/2027 |
| B6 | Incluir o `llama-server` na app | Só o Flatpak o traz. Nas outras versões é descarregado no primeiro uso (R5.2) | Pacote **R5.12** `bundle-llama-server` |
| C4 | Fazer um teste curto em PT-PT | O dono delegou a escolha a 17/12/2026. Faz-se por avaliação automática às cegas (juiz automático e contagem de marcas do Brasil), não por um humano | O resultado fica em `docs/modelos-locais-medicoes.md` |
| C8 | Lista de domínios, vazia no início | A R6.3 fez um interruptor de rede, desligado por defeito. Ligado quer dizer internet aberta, a opção não recomendada | Pacote **R6.12** `machine-domain-allowlist`. Até lá, o interruptor avisa que dá internet aberta |
| C10 | Snapshots só do disco | Ainda não existem e ficaram sem pacote | Pacote **R6.13** `machine-disk-snapshots` |
| Cânone §3 | O Decisor local é o Laya | **Medido na R5.11 (17/12/2026): o Laya não ficou como único defeito.** Em 72 decisões rotuladas acertou 42; o leitor generativo da R5.7 (Qwen3.5-4B) acertou 64. Uma cascata (Laya só quando está seguro, o resto e os dados pessoais para o modelo local) ficou entre 58 e 63, sem nunca chegar aos 64, e onde se aproxima o Laya quase não decide, por isso não poupa tempo. O defeito é o modelo de chat local; o Laya fica como opção avançada "mais rápido, menos certo" em "Modelo do Decisor" | Kev-4B (54 de 72, só inglês, 3 GB) como seguimento; voltar ao Laya se for afinado com o registo de decisões (relatório 05 §4.5 c) |
| R5.13 | Medir o Decisor sem pistas de superfície (análise do paper JEPA, 18/12/2026) | **Medido a 18/12/2026.** O conjunto da R5.11 respondia-se pelo comprimento do texto (53 de 72). Num conjunto novo de 68 casos com comprimentos iguais entre opções, nunca usado para ajustar, "só comprimento" fica no acaso (29; acaso 26); o leitor generativo acerta 52, os centróides do harrier 53 e o Laya 25 (no acaso). **O defeito mantém-se: o modelo de chat local.** Os centróides acertam 31 de 32 no encaminhamento (o generativo 25) em 0,2 s em vez de 5 s, mas falham dados pessoais e risco: entram como opção avançada **"Rápido (vetores)"**, só para o encaminhamento e só quando estão seguros, com o leitor generativo no resto; aprendem com as correções guardando só somas por opção. Outros modelos de decisão analisados (índice da Artificial Analysis e modelos pequenos): o **Decider Flash v1.3** (Perplexity, Apache-2.0, 4B, 3,8 GB) acertou 57 de 68 e 64 de 72, o melhor medido, mas não está na app | **Decidido a 18/12 (F1):** o Decider Flash não passa a defeito; fica como pacote **R5.16** (opção avançada), depois da versão pessoal 1. Reavaliar com as correções reais do dono (dogfood) |
| D1 | Revogar a chave e fechar os alertas | **Feito** a 17/12/2026: o dono revogou a chave e os alertas #1 e #2 foram fechados como revogados | — |
| Lumo | Atribuição (pergunta legal) | O dono delegou a 17/12/2026. Fica tratada com um ficheiro NOTICE e os avisos legais da GPL-3.0 no "Acerca de". Não é um parecer jurídico | — |
| Agentes externos | Novo pedido do dono a 17/12/2026: o Cortex traz o seu agente de código; outros agentes (Claude Agent, Codex, Gemini, Mistral Vibe, OpenCode, goose…) instalam-se por ACP, cada um com o fornecedor que a pessoa escolher, ao estilo do T3 Code. Assistentes gerais (Hermes, OpenClaw) são extensões que se ligam ou migram; nada vem configurado por defeito | Hoje o Cortex é cliente ACP (R3.10), com agentes instalados à mão. Os agentes externos ficam fora do contentor e só passam pelas aprovações que eles próprios pedem | Pacotes **R3.13–R3.16** e **R6.14–R6.17**. O nome do agente nativo ficou decidido a 18/12 (F6): "Cortex" |
| OCR local | Novo pedido do dono a 17/12/2026, inspirado na LightOn: OCR bom e rápido, se possível no computador da pessoa | PDFs digitalizados são recusados; o OCR de imagens usa o modelo por defeito, que pode estar na cloud mesmo no perfil Privado (corrigido à parte) | Pacotes **R9.11–R9.15**, com LightOnOCR-3-0.8B (Apache-2.0) no `llama-server` |
| Pessoal primeiro, servidor depois | Decisão do dono a 17/12/2026: o foco é o agente pessoal local, que ajuda a gerir os projetos do dia a dia. O servidor só se desenha quando o pessoal estiver estável. Visão para depois, toda opcional: (1) só pessoal; (2) um módulo servidor instalado numa máquina da pessoa, sincronizado com a app, onde se escolhe correr no computador ou no servidor, com controlo remoto, e que faz de ponte para a internet; (3) uma organização da pessoa, com utilizadores, projetos e permissões por projeto, sincronizados quase em tempo real | Uma análise do Raycast Agents e do Appwrite (17/12) recomenda um servidor próprio em Rust em vez do Appwrite, e respostas por defeito para a organização. Ficam por confirmar, com todo o tema do servidor | R10 e R11 em espera. Do Raycast entram já, no pessoal, R6.18–R6.21 |
| Ícones | Pedido do dono a 18/12/2026: os ícones desenhados à mão eram "sem piada"; sugeriu o Heroicons e pediu uma análise das bibliotecas | Comparados nove conjuntos. Ficou o **Phosphor 2.1.1 (MIT)**: cobre os 94 ícones que a app usa, contra 77 do Heroicons (faltavam Ligações, Atividade, o chat privado, a onda da voz, memória, ramo, fixar, a barra lateral), e tem o peso preenchido para o lugar selecionado e os botões premidos. O **Remix Icon** foi excluído pela licença (a Remix Icon License v1.0 acrescenta restrições que a GPL-3.0 não permite). Só os glifos usados são copiados para o código; nenhum pacote de ícones vai na app (#149) | — |
| Vidro | Regra do dono a 17/12/2026: uma superfície translúcida desfoca sempre o que tem atrás; uma imagem de fundo nunca prejudica a leitura | O motor do Linux sem composição acelerada não desenha o desfoque e deixava ler o texto por trás dos menus e diálogos. O vidro continua a ser o defeito e desfoca onde o motor o desenha; onde não desenha, todas as superfícies flutuantes ficam **opacas** (nem um tom de 96–99% chega). Com imagem de fundo, o texto do chat fica num painel suave desfocado (#145) | Se o motor cair para software sem o dizer, o vidro volta a deixar ver; a pessoa pode escolher Sólido em Aparência |
| Caderno → cofre | Decisão do dono a 20/12/2026: o separador Caderno do projeto junta-se ao cofre do projeto (compatível com Obsidian); o conteúdo passa a notas Markdown | A planear com o cofre por projeto (R8.36) | [Visão do dono §5](../visao-do-dono.md) |
| Decisões → ontologia | Decisão do dono a 20/12/2026: as Decisões do projeto passam a glossário, ontologia e regras que os agentes leem e que os verificam | Pesquisa feita; pacotes a acrescentar ao plano | [Visão do dono §3](../visao-do-dono.md) |
| Interface que se adapta ao que se escreve | Ideia do dono a 20/12/2026 (visão §10): cartões de ação que aparecem enquanto se escreve, escolhidos por um modelo de decisão rápido que corre no PC | Proposta: reutilizar o Decisor (R5.7) com uma pergunta nova; v1 com os centróides locais, v2 com o Decider Flash v1.3 (R5.16) |
| Servidor compatível nas boas-vindas | Pedido de 21/12/2026: escolher um servidor compatível com OpenAI no passo 2 sem passar pelas Definições | R2.9a: mostrar o destino, verificar a chave só aí e usar esse mesmo endereço no primeiro chat. Sem recurso automático ao serviço oficial. |
| Imagens no Chat | Pedido de 21/12/2026: redimensionar e otimizar automaticamente | Preparar localmente uma cópia antes do envio, independentemente da forma de anexar. Preservar o original, o rascunho e o limite de seis imagens de até 8 MiB cada. Se falhar, corrigir o anexo em vez de oferecer «Continuar» sem conversa guardada. | R2.24a |
| Só Linux, por agora | Decisão do dono a 22/12/2026: desenvolver só para Linux, para ir mais depressa. Windows e macOS voltam mais tarde | A CI deixa de compilar para Windows e macOS em cada alteração. Uma corrida manual continua a incluí-los e a variável `CI_ALL_PLATFORMS` repõe-nos. O código próprio desses sistemas fica no repositório, mas pode deixar de compilar sem ninguém dar por isso: antes de voltar a eles, começar por uma corrida manual. As verificações pendentes nesses sistemas ficam adiadas e não impedem que um pacote passe a feito | V1.3L, V1.4 |
| Autorizações sem isolamento e rotinas | Decisão do dono a 22/12/2026, que substitui a de 20/12 (nunca perguntar numa pasta aprovada). (1) Quando o Cortex não consegue isolar o trabalho neste computador, pergunta uma vez por conversa. (2) Uma rotina com «Permitir alterações» não publica código nem altera serviços ligados sozinha | «Nunca perguntar» fica como opção avançada. As rotinas continuam a editar ficheiros e a correr comandos. Publicar, pagar e alterar serviços ligados sem ninguém presente não tem autorização nenhuma: a rotina pergunta, se pausa, ou deixa por fazer. A autorização própria de R13.8a2 é só para enviar mensagens e agir em sites: não deixa publicar, pagar nem alterar serviços ligados, e deixa de valer para o envio seguinte depois de a execução ler conteúdo de fora. Uma rotina que hoje já faça uma destas coisas deixa de o conseguir sozinha, e o resultado diz porquê | R13.8a, R13.8a2 |
| Falhas ao guardar um artefacto | Pedido de 21/12/2026: o chat não pode repetir o mesmo erro | Mostrar um artefacto como criado só depois de confirmada a gravação. Parar logo que o armazenamento esteja bloqueado, ou após três tentativas sem conteúdo, e dizer a causa uma vez. «Continuar» volta a verificar o cofre de chaves e só pede ao modelo quando puder guardar. Nunca executar o título como conteúdo nem substituir a chave de dados cifrados. | R13.33, R6.11b |
| Plano adaptado | Pedido do dono a 23/12/2026: analisar o plano, confirmar que segue a visão e adaptá-lo se for preciso | Os 25 passos dos marcos mantêm-se. Entram a paragem para o dono testar e mudar de computador, o que foi pedido a 22/12 e «Aprende isto». A prova da versão construída passa para antes da avaliação do dia a dia, porque essa versão falhou onde a de desenvolvimento funcionava | [Ordem dos marcos](../plano-de-implementacao.md#ordem-dos-marcos), V1.5, V1.6, V1.3L, R2.39–R2.43 e R8.50 |
| Wikipédia quando a pesquisa sem chave falha | Decisão do dono a 22/12/2026: usar a Wikipédia quando o Bing e o DuckDuckGo não derem nada | Só com o motor sem chave, nunca com o Privado ligado nem numa pesquisa limitada a outros sites; os resultados vão marcados «da Wikipédia», para a pessoa e para o modelo | `web-search-wikipedia` (R13), [pesquisa na web](../pesquisa-na-web.md) |
| Pacote Linux da v1 | Escolha do orquestrador a 23/12/2026, com base na prova dos dois pacotes; o dono pode mudá-la | A v1 entrega o AppImage. O Flatpak não sai do projeto: entra depois de `flatpak-isolation` (V1.3F), porque hoje um comando autorizado chega ali à pasta pessoal, à rede e ao porta-chaves, e o Código não funciona sem Git. Não se pede a permissão que deixaria o Flatpak correr comandos no computador, porque lhe tirava toda a contenção | [prova do Flatpak](../../openspec/changes/linux-package-smoke/evidence/flatpak-result.md) |
| Appwrite para a parte online, e Cortex também na web e no telemóvel | Decisões do dono a 30/12/2026: usar o Appwrite para a parte online e, quando chegar essa fase, criar uma versão cloud do Cortex, com autenticação e tudo sincronizado entre o computador, a web e o telemóvel | Substitui a recomendação de 17/12 de um servidor próprio em Rust. Vem depois da versão 1 e continua opcional. Conteúdo cifrado pela aplicação, por defeito até o dono dizer outra coisa. Visão e questões em [visao-do-dono.md](../visao-do-dono.md); primeira proposta em `openspec/changes/appwrite-shared-projects/` |
