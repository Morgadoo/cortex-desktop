# Armazém de bibliotecas: comparação e recomendação

**30 de dezembro de 2026** · Estudo pedido pelo dono em [`visao-do-dono.md`](visao-do-dono.md). A proposta técnica está em [`openspec/changes/trusted-packages/`](../openspec/changes/trusted-packages/). Nada disto está feito na aplicação.

## Em poucas palavras

- **Na aplicação:** fazer uma peça pequena em Rust, dentro do Cortex. Nenhuma das soluções abertas faz tudo o que é preciso, e a parte que falta é a que mais te interessa: regras por projeto, avisos claros e um ecrã simples.
- **Na cloud:** usar as mesmas regras e, por trás, o `git-pkgs/proxy` como cache comum. Confirma-se a escolha quando a cloud começar.
- **Primeiro passo, já feito:** o Three.js vem incluído na aplicação. Não precisa de armazém nem de internet, e resolve os dois jogos que pararam a 30/12.
- **O que não promete:** um pacote malicioso que ainda ninguém denunciou pode passar. Por isso o trabalho continua isolado.

Aqui, **pacote** e **biblioteca** querem dizer o mesmo: código feito por outras pessoas, que um programa usa. O **registo** é o sítio oficial de onde ele vem: npm para JavaScript, PyPI para Python e crates.io para Rust.

## 1. O que existe

Li as fontes a 30/12/2026. **Experimentado** quer dizer que o corri neste estudo. **Lido** quer dizer que só consultei a documentação ou o repositório.

| Solução | Licença | Linguagem e tamanho | Maturidade | npm, PyPI, crates.io | Espera por versões novas | Malicioso e CVE | Serve para a aplicação? |
|---|---|---|---|---|---|---|---|
| [git-pkgs/proxy](https://github.com/git-pkgs/proxy) 0.13.0 · **experimentado** | GPL-3.0, compatível | Go; 55 MB, 19,5 MB comprimido; 50 a 63 MB de memória | Desde janeiro de 2026; versão de 16/12; 52 questões e pedidos abertos; dois autores principais | Os três e mais de 20 | Sim, esconde a versão nova | Mostra dados do OSV; [não bloqueia sozinho](https://github.com/git-pkgs/proxy/issues/131), aceita uma lista de recusas | O melhor dos já feitos |
| [NORA](https://github.com/getnora-io/nora) 1.4.15 · **experimentado** | MIT, compatível | Rust; 32 MB; 19 a 90 MB de memória | Desde janeiro de 2026; versão de 9/12; 80 abertas; um autor principal; [14 avisos de segurança](https://github.com/getnora-io/nora/security/advisories) publicados | Os três e mais 15 | Recusa, mas não esconde: a instalação falha | Lista de recusas, feita à parte pelo [Dozor](https://github.com/getnora-io/dozor) | Não, por causa da espera |
| [Dependably](https://github.com/dependably/dependably-community) 0.14.4 · **só arrancado** | Apache-2.0, compatível | C#; imagem de 109 MB; cerca de 500 MB de memória parado | Desde maio de 2026; versão de 14/12; uma pessoa no histórico | Os três e mais 8 | Sim, como regra | O mais completo: OSV, falhas exploradas, licenças | Pesado; pensado para servidor |
| [vouch](https://github.com/timReynolds/vouch) · lido | Apache-2.0, compatível | Go | 3 contribuições, parado desde maio de 2026, sem versões publicadas | Os três e mais 3 | Sim; só no npm a esconde | Não consulta uma base de denúncias | Não |
| [Nexus Community](https://help.sonatype.com/en/ce-onboarding.html) · lido | Contrato próprio (EULA) | Java, servidor | Madura | Sim | Não verificado na versão gratuita | Não verificado na versão gratuita | Não: contrato, [limite de 40 000 componentes](https://help.sonatype.com/en/ce-onboarding.html) e [telemetria obrigatória](https://help.sonatype.com/en/nexus-repository-telemetry.html) |
| [Pulp](https://github.com/pulp/pulpcore) · lido | GPL-2.0, segundo o GitHub | Python com base de dados; [1 a 3 GB por processo de trabalho](https://pulpproject.org/pulpcore/docs/admin/reference/hardware-requirements/) | Madura, versão de 17/12 | Por extensões; a de Rust é recente | Não verificado | Não verificado | Não: é um servidor |
| [Verdaccio](https://github.com/verdaccio/verdaccio) 7.2.1 · lido | MIT, compatível | Node.js | A mais usada só para npm; versão de 28/12 | Só npm | Por [extensão](https://www.npmjs.com/package/@verdaccio/package-filter) | Não verificado | Não: uma linguagem |
| [devpi](https://pypi.org/project/devpi-server/) 6.22.0 · lido | MIT, compatível | Python | Madura, versão de 18/12 | Só PyPI | Não verificado | Não verificado | Não: uma linguagem |
| [kellnr](https://github.com/kellnr/kellnr) 7.7.0 · lido | Apache-2.0, compatível | Rust; cerca de 32 MB comprimido | Boa, versão de 21/12, uma pessoa | Só crates.io | Não verificado | Não verificado | Não: uma linguagem |
| [panamax](https://github.com/panamax-rs/panamax) · lido | Apache-2.0, compatível | Rust; 12 MB | Sem alterações desde junho de 2024 | Só crates.io, espelho | Não verificado | Não verificado | Não |
| **Peça própria em Rust** · **protótipo experimentado** | A do Cortex | Usa quase só o que a aplicação já traz | Por fazer | Os três para começar | Sim, por projeto | Lista local, sem perguntar a ninguém | **Sim** |
| JFrog Artifactory · referência, lido | Comercial | Java; [mínimo de 4 processadores e 6 GB](https://docs.jfrog.com/installation/docs/general-system-requirements) | A referência das empresas | Sim | Sim, com Curation, à parte | Sim, com Xray e Curation, à parte | Não: preço, tamanho e licença |

Outros pontos que pesam:

- **Correr como peça privada.** O `git-pkgs/proxy`, a NORA e o vouch aceitam só ligações do próprio computador. Na documentação que li, nenhum dos três serve pacotes por um ficheiro de ligação (socket), que é o que uma caixa sem rede precisa. Resolve-se com um pequeno intermediário.
- **Conferir a soma.** Os dois que experimentei detetaram um ficheiro alterado no disco e não o entregaram. O vouch e o Dependably também dizem conferir. Nos outros não verifiquei.
- **Ficheiro de versões do projeto (lockfile).** Todos servem o pacote que o lockfile pede, se as regras deixarem. Nenhum distingue «o projeto já o tinha» de «o assistente acabou de o escolher».
- **Falar com o fabricante.** Não encontrei telemetria na documentação do `git-pkgs/proxy`, da NORA nem do vouch, e nos testes não vi ligações que a sugerissem. O Dependably diz não a ter, mas ao arrancar foi logo buscar duas listas públicas de falhas.
- Vi ainda o [Artifact Keeper](https://github.com/artifact-keeper/artifact-keeper) (MIT, Rust). Precisa de PostgreSQL e tem mais de 400 questões e pedidos abertos. O [PMG](https://github.com/safedep/pmg) (Apache-2.0) protege instalações, mas consulta por defeito o serviço da empresa que o faz.

## 2. O que experimentei

Tudo correu em pastas temporárias e foi apagado. A caixa era como a do Cortex, sem rede: confirmei que não chegava a nenhum endereço. A única saída era um ficheiro de ligação para o armazém. A soma publicada dos dois programas transferidos conferiu; não verifiquei as assinaturas. A imagem do Dependably foi identificada pelo resumo do registo.

| Prova | git-pkgs/proxy | NORA | Protótipo próprio |
|---|---|---|---|
| `npm install`, 2 pacotes | 0,9 s | **falhou** (403) | 0,9 s |
| `uv` e `pip` | funcionaram | funcionaram | funcionaram |
| `cargo run` com 2 dependências | 0,6 s | **falhou** (403) | 0,3 a 0,6 s |
| Versão com 14 horas (npm) | escondida; instalou a anterior | anunciada e depois recusada | escondida; instalou a anterior |
| Versão com 5 dias (crates.io) | escondida; instalou a anterior | anunciada e depois recusada | escondida; instalou a anterior |
| Ficheiro alterado no disco | não o entregou | não o entregou; deu a cópia certa | o código volta a buscá-lo; não provei |
| Endereço escrito no lockfile do npm | o do armazém | não chegou a escrever | **o oficial** |
| Repetir tudo sem internet | não provei | não provei | funcionou, em menos de 1 s por ferramenta |

O protótipo é um guião descartável em Python, só para provar a ideia. Os tempos são de uma só corrida e servem apenas para mostrar a ordem de grandeza. A memória dele (108 MB) não diz nada sobre a versão em Rust.

Outras provas do protótipo:

- **Denúncia inventada para o teste:** depois de marcar o `is-number` 7.0.0 como malicioso, um projeto novo recebeu a 6.0.0.
- **Lockfile com uma versão de 14 horas:** foi recusado. É seguro, mas estraga projetos que já existem. A proposta trata este caso de outra forma (ponto 4).
- **Programa de instalação do npm:** correu dentro da caixa, sem pasta pessoal nem rede, e não correu quando foi desligado.
- **Podman com SELinux:** o contentor não conseguiu usar a ligação até esta ter a etiqueta certa. Com ela funcionou, sem desligar a proteção.

### Partilhar ficheiros sem deixar estragar

| Forma | 4000 ficheiros | Espaço a mais | Mudar a cópia muda o original? |
|---|---|---|---|
| Ligação direta (hard link) | 0,04 s | nenhum | **Sim**, mesmo que o original fosse só de leitura |
| Clone (reflink) | 0,10 s | nenhum | Não |
| Cópia | 0,16 s | 33 MB | Não |

Os clones só existem em alguns discos (Btrfs, XFS). Conclusão: nunca ligações diretas; clones onde houver, cópias onde não houver.

### A lista de pacotes denunciados

O [OSV](https://google.github.io/osv.dev/data/) junta denúncias de pacotes maliciosos (com nomes `MAL-…`) e falhas conhecidas.

| | npm | PyPI | crates.io |
|---|---|---|---|
| Transferência completa | 226 MB | 39 MB | 4 MB |
| Registos | 235 059 | 27 506 | 3 389 |
| Dos quais, maliciosos | 226 198 | 12 311 | 33 |
| Alterados em 7 dias | 424 | 106 | 50 |

Reduzida ao necessário, a lista das três ocupa cerca de 2,4 MB comprimida e 27 MB no disco. Cabe na aplicação. A semana medida apanhou o Natal, por isso o movimento normal pode ser maior.

## 3. Porquê uma peça própria

O `git-pkgs/proxy` portou-se bem e era a alternativa séria. Mesmo assim, incluí-lo obrigava a escrever quase tudo o que interessa:

1. **As regras são por projeto.** O armazém tem de saber que projeto pergunta e se a versão já estava no lockfile dele.
2. **As perguntas são do Cortex.** Parar um pedido, mostrar-te um cartão e continuar é da aplicação, não de um servidor.
3. **O modo Privado e o registo de atividade** passam por um só sítio no Cortex. Um programa à parte teria a sua própria saída para a internet.
4. **Os lockfiles ficam limpos.** Com um servidor local, o npm escreveu `127.0.0.1` no lockfile do projeto. Outra pessoa não o conseguiria usar tal como está. O protótipo manteve os endereços oficiais.
5. **O tamanho.** São mais 19,5 MB por pacote de instalação, e mais de 20 linguagens que não usamos, mas que teríamos de vigiar.

A peça própria só lê três registos e usa componentes que a aplicação já tem. O custo é nosso: manter três formatos quando eles mudam, e uma peça de segurança para rever.

**O que mudaria a escolha:** precisarmos de cinco ou mais linguagens cedo; os registos mudarem de formato várias vezes por ano; ou o `git-pkgs/proxy` passar a aceitar regras por pedido, endereços oficiais e ligação por socket. Nesse caso, usamo-lo por trás das nossas regras.

## 4. Como funciona

1. O assistente corre `npm install`, `pip`, `uv` ou `cargo`, como sempre. O comando continua sem internet.
2. A única ligação que tem é ao armazém. O armazém só fala com os endereços fixos dos três registos e só sabe pedir pacotes.
3. O armazém vê as regras, vai buscar o pacote, confere a soma e guarda uma cópia.
4. O próximo projeto que o pedir recebe essa cópia, sem internet.

### As regras

| Situação | O que acontece |
|---|---|
| Versão com mais de 7 dias, sem denúncia | Entra, sem pergunta |
| Versão com menos de 7 dias | Usa-se a anterior. Se não houver anterior que sirva, pergunta |
| Já estava no lockfile guardado do projeto | Entra, mesmo recente, e fica marcada como tal. Uma denúncia continua a impedir |
| Denunciada como maliciosa | Não entra. Não há botão para a deixar passar |
| Tem uma falha conhecida (CVE) | Entra, com aviso e a versão que a corrige |
| O nome não existe | Não entra. O assistente é avisado de que talvez o tenha inventado |
| Pacote criado há menos de 30 dias, ou nome quase igual a um muito conhecido | Pergunta |
| O conteúdo não bate com a soma | Não entra |

Os nomes inventados não são raros: num [estudo com 16 modelos](https://www.usenix.org/system/files/usenixsecurity25-spracklen.pdf), 19,7% dos pacotes sugeridos não existiam. Alguém pode registar esses nomes à espera de quem os use.

### Quando te pergunta

Uma vez, no primeiro pacote de todos:

> **O Cortex pode ir buscar pacotes de código?**
> Alguns trabalhos precisam de código feito por outras pessoas. O Cortex vai buscá-lo aos sítios oficiais, verifica-o e guarda-o neste computador. Esses sítios ficam a saber que pacotes foram pedidos.
> **Permitir** · **Agora não**

Depois, só nos casos duvidosos:

> **Este pacote é muito recente**
> «exemplo» foi criado há 4 dias. O assistente pode ter-se enganado no nome. O mais parecido e conhecido é «exemplos».
> **Não usar** · **Usar neste projeto**

### O que se partilha

- **Partilha-se** o pacote tal como veio do registo: uma só cópia para todos os projetos. Os comandos recebem-no, mas nunca escrevem no armazém.
- **Não se partilha** o que cada projeto faz com ele. A pasta `node_modules`, o ambiente de Python e o Rust já compilado são de cada projeto. O resultado compilado muda com as opções, o compilador e as funcionalidades escolhidas.
- Cada projeto fica com uma cópia descompactada. A transferência não se repete, mas esse espaço sim. Mais tarde, os clones podem poupá-lo nos discos que os têm.
- A cache comum que existe hoje deixa de ser usada. O conteúdo dela não passa para o armazém, porque não há registo de onde veio. Volta a ser descarregado à medida que for preciso.

### Programas de instalação

Alguns pacotes correm código ao serem instalados: `postinstall` no npm, `setup.py` no Python, `build.rs` no Rust. No Cortex isso só acontece dentro da caixa isolada. Os do npm ficam desligados por defeito, e o assistente é avisado de quais ficaram por correr. Os outros dois são muitas vezes indispensáveis e correm na caixa.

### O que sai do computador

- **O registo** fica a saber o nome e a versão do pacote, a hora e o teu endereço de internet. Não recebe o nome do projeto nem o código.
- **A lista de denúncias** vem inteira ou por partes iguais para toda a gente. O Cortex não pergunta a nenhum serviço «este pacote é seguro?», porque isso diria o que usas.
- **O registo de atividade** diz, por exemplo: «Foram pedidos 12 pacotes ao npm, para o projeto Loja.» Os nomes aparecem ao abrir a linha.
- **Com o Privado ligado** usa-se só o que está guardado. O mesmo acontece num chat que leu algo confidencial.

Um comando mal-intencionado podia usar nomes de pacotes para passar informação, por exemplo escolhendo quais pedir. Por isso limitam-se os nomes novos, param-se os que não existem ao fim de alguns, e só se pedem ficheiros que o registo anunciou. Isto reduz muito o que pode sair, mas não o leva a zero.

### Se um pacote guardado for denunciado mais tarde

1. Deixa de ser entregue a qualquer projeto.
2. O Hoje mostra um aviso: que pacote é, que projetos o têm e desde quando.
3. O botão principal abre uma tarefa para o trocar por uma versão boa. Nada é apagado dos teus projetos sem dizeres que sim.
4. O Cortex diz o que sabe: se foi só guardado, se foi instalado num projeto, e se esse projeto correu fora da caixa. Não diz que o computador está infetado nem que está limpo, porque não o pode saber.

## 5. O ecrã

A Biblioteca do Cortex já é o sítio dos teus documentos. Para não confundir, proponho que no ecrã isto se chame **Pacotes de código**. Chega-se lá por Código, pela página de cada projeto e pelas Definições, em Privacidade. Os problemas aparecem no Hoje.

**Vista simples.** Uma frase no topo responde a «está tudo bem?»:

- «Está tudo bem. 48 pacotes em 3 projetos, comparados com a lista de hoje.»
- «Um pacote precisa de ti», com o cartão logo por baixo.
- «A lista tem 12 dias. Liga-te à internet para a atualizar.» Sem a cor de tudo bem.
- «Ainda não há pacotes.» com uma linha a explicar quando aparecem.

Depois vem a lista dos projetos, com uma linha cada: nome, quantos pacotes e o estado, sempre com palavras e não só com cor.

**Um projeto.** Primeiro os pacotes com algo a dizer. Os restantes ficam fechados numa linha, «45 sem nada a assinalar». Diz também quais foram escolhidos para o projeto e quais vieram por arrasto.

**Um pacote.** O que é, numa frase do registo. A versão de cada projeto. O que se sabe contra ela, em palavras: «Tem uma falha conhecida. A versão 4.18 corrige-a.» E um só botão com o próximo passo: **Atualizar neste projeto**, que abre uma tarefa de Código e te mostra as alterações antes de as guardares.

**Vista avançada**, com «Mostrar opções avançadas»: números dos avisos (`MAL-`, `CVE-`, `GHSA-`) com ligação, somas, datas, árvore de dependências, pedidos recusados e porquê, dias de espera, exceções, espaço ocupado e limpeza.

## 6. Limites a dizer sempre

- Um ataque que ninguém denunciou e que passe os 7 dias entra.
- A soma prova que o ficheiro é o que o registo anunciou. Não prova que o autor é de confiança.
- Quando carregas em **Executar** ou usas o Terminal, o projeto corre no teu computador, fora da caixa. Os pacotes dele também, com o teu acesso.
- Um comando que autorizes a correr fora do isolamento não passa pelo armazém. O Cortex só vê o resultado no lockfile, depois.
- Um lockfile ausente ou de um formato desconhecido aparece como «não sei», nunca como «tudo bem».
- Ficam para depois: registos privados com senha, pacotes vindos diretamente do Git, e outras linguagens.
- No Flatpak, os comandos ainda não correm isolados (V1.3F). Até lá, há acompanhamento, mas não armazém. O AppImage tem os dois.

### Espaço e limpeza

O limite proposto é 5 GB, com aviso e escolha nas opções avançadas. Primeiro saem os pacotes que nenhum projeto usa há 90 dias. Os que um projeto usa não saem sem perguntar, para o trabalho sem internet continuar a funcionar.

## 7. A versão na cloud

Uma cloud com várias pessoas tem outros problemas: contas, espaços separados e muitas máquinas a pedir o mesmo pacote.

**Recomendação:** as regras do Cortex à frente, uma instância por espaço de trabalho, e o `git-pkgs/proxy` por trás como cache comum de pacotes públicos. Usa PostgreSQL e armazenamento S3, e foi o que se portou melhor nos testes. Não tem contas para quem descarrega, por isso nunca pode ficar aberto à internet. O Dependably já tem espaços separados e as regras mais completas, mas é novo e depende de uma pessoa. Vale a pena voltar a vê-lo nessa altura. O Appwrite guarda contas, regras e avisos; não serve de registo de pacotes.

| Pode ir para a cloud, se a pessoa ligar a sincronização | Nunca se mistura entre pessoas |
|---|---|
| As regras escolhidas: dias de espera, exceções | A lista de pacotes de cada projeto |
| A lista pública de denúncias, igual para todos | Os pedidos feitos e o registo de atividade |
| Os avisos do próprio, cifrados, para os ver no telemóvel | Senhas de registos privados e pacotes privados |
| Pacotes públicos, numa cache comum | A informação de que outra pessoa já pediu um pacote |

Os pacotes guardados no computador não precisam de sincronizar: cada lado vai buscá-los ao registo e confere a mesma soma.

## 8. A ordem do trabalho

Cada passo já dá algo a quem usa a aplicação.

1. **Three.js incluído**, para os jogos e as aplicações do chat funcionarem sem internet.
2. **Saber o que se usa:** ler os lockfiles, comparar com a lista incluída na aplicação e mostrar um ecrã simples. Ainda sem armazém.
3. **O armazém:** os três registos, somas, recusa de denunciados, Privado e registo de atividade. Fica desligado até ao passo 4.
4. **As regras e as perguntas:** os 7 dias, lockfiles, nomes duvidosos e limites. Aqui liga-se para todos.
5. **Avisos:** atualizar a lista e tratar denúncias tardias.
6. **O ecrã completo**, com espaço e limpeza.

Os passos 1 a 6 vêm antes da versão 1, como decidiste. Os clones, os registos privados, outras linguagens e a cloud vêm depois.

## Fontes

Lidas a 30/12/2026. As ligações da tabela contam também como fontes.

- git-pkgs/proxy: [configuração da 0.13.0](https://github.com/git-pkgs/proxy/blob/v0.13.0/docs/configuration.md), [versões](https://github.com/git-pkgs/proxy/releases)
- NORA: [regras de entrada](https://getnora.dev/configuration/curation/), [definições](https://getnora.dev/configuration/settings/)
- Dependably: [pacotes maliciosos](https://dependably.ca/solutions/malicious-packages)
- OSV: [dados e licenças](https://google.github.io/osv.dev/data/); [pacotes maliciosos da OpenSSF](https://github.com/ossf/malicious-packages)
- Espera por versões novas nas próprias ferramentas: [cooldowns.dev](https://cooldowns.dev). O npm só a tem a partir da 11.10; a versão usada nos testes foi a 10.9.9.
- Nomes inventados: [Spracklen e outros, USENIX Security 2025](https://www.usenix.org/system/files/usenixsecurity25-spracklen.pdf)
