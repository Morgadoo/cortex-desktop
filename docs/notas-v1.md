# Cortex Desktop · Versão pessoal 1

Podes começar com uma pergunta: «Vou passar dois dias em Lisboa. O que levo na mala?» Se quiseres guardar a resposta, pede ao Cortex que faça um documento. Mais tarde, abre **Biblioteca → Artefactos** para voltar à lista, mesmo que já não te lembres do nome da conversa.

<!-- MINIMUM SYSTEM -->

## Se usaste a versão de teste

**Os dados da beta `v0.6.0-beta.3` não passam para a versão 1.** Antes de mudares, guarda uma cópia do que queres conservar. Ao encontrar dados antigos, o Cortex põe a pasta de lado e dá-te a possibilidade de a abrir. A versão 1 começa com um perfil vazio. Terás de voltar a configurar os serviços que usavas. Se sincronizavas dispositivos, escolhe uma pasta de sincronização nova: a da beta não serve.

## Se já usavas uma versão mais recente do que a beta

Depois de atualizares:

- **Rotinas que abrem uma página indicada nas instruções:** abre cada uma, confirma as instruções e carrega em **Guardar**, uma só vez. Até lá, pode parar para te perguntar ou deixar a página por abrir.
- **Rotinas que enviam mensagens:** só enviam sozinhas com **Enviar mensagens e agir em sites** ligado. Se uma rotina tua já enviava, o Cortex pergunta-te uma vez.
- **Ferramentas em «Perguntar»:** em **Ligações**, estas perguntam agora todas as vezes, também no modo Automático. Se desligaste o **Permitir sempre** de um grupo, todas as dele ficaram assim. Escolhe **Permitir** nas que não precisam.
- **Dois ou mais dispositivos:** atualiza o Cortex em todos. Enquanto um tiver a versão antiga, o que eliminares nele pode voltar.
- **Sincronização acima de 4 GB:** para por completo, sem mudar nem apagar nada. Remove em cada computador o que já não precisas e escolhe em todos a mesma pasta nova e vazia.

## Escolhe onde conversas

- **Neste computador:** escolhe e transfere um modelo, o programa que prepara as respostas. A transferência precisa de Internet. Depois podes conversar sem ligação.
- **Um serviço na internet:** precisas de uma chave do serviço. Antes de continuares, lê o aviso que indica para onde vai o que escreves. O serviço pode cobrar pelo uso.
- **Ainda não decidiste?** Escolhe **Saltar configuração**. Podes criar um projeto já e escolher quem responde mais tarde em **Definições → Modelo**.

No chat, abre o menu junto à caixa de mensagem e liga **Privado (no computador)**. Confirma o nome do modelo. Se aparecer **Sem modelo local**, a mensagem fica por enviar. Com as definições iniciais, desligar o Privado também não a envia. Lê o nome do serviço antes de carregares em **Enviar**.

## O que podes pedir

- **Um documento ou uma folha de cálculo.** Nas folhas, uma célula que começa por `=` faz a conta e atualiza-se quando mudas um valor.
- **Uma aplicação ou um jogo.** O Cortex experimenta-o antes de dizer que está pronto.
- **Ajuda com um ficheiro.** Carrega em **+** para juntares um PDF ou uma fotografia e pergunta o que precisas de saber. Confirma no papel original os valores e as datas importantes.
- **Um lembrete.** Pede «Lembra-me de pagar a água no dia 6 de janeiro». Os lembretes e as rotinas só correm com o Cortex aberto, mesmo que só na área de notificação. Se o teu computador não tiver esse ícone, fechar a janela sai do Cortex, e ele avisa-te na primeira vez.

Sem um serviço de pesquisa configurado, há dias em que só a Wikipédia responde. O Cortex diz-te quando isso acontece.

## O que sai do computador e o que fica

Para veres quem pode receber o quê, abre **Definições → Privacidade e permissões**. O **Registo de atividade** diz o que foi enviado, para quem e quando, com uma linha por cada mensagem tua e por cada rotina.

**Quando eliminas um chat,** ele fica 30 dias em **Eliminados recentemente**, no mesmo ecrã. **Eliminar agora** tira o chat e as mensagens que lá escreveste, mas ficam neste computador:

- durante algum tempo: as cópias diárias (30 dias, e saem quando voltares a abrir o Cortex), o registo das execuções (cerca de um dia) e o registo de atividade (90 dias, se não escolheste outro prazo);
- sem prazo: resultados longos de ferramentas, passos dos ajudantes, ficheiros feitos por código, cópias danificadas ou postas de lado e exemplos de respostas que avaliaste mal;
- o que vês noutros sítios: documentos da Biblioteca, memórias, páginas, ligações partilhadas e os últimos 20 ficheiros que anexaste.

Um **chat temporário** não fica no histórico, mas também pode deixar resultados longos, passos dos ajudantes e ficheiros feitos por código.

**Exportar todos os dados** faz uma cópia que não está encriptada. Leva também a pasta de cada agente: se um agente iniciou sessão num programa, essa sessão pode ir na cópia. Guarda-a num sítio seguro.

## O que ainda não está bem

- **Modelos pequenos:** um modelo pequeno no teu computador pode enganar-se em contas e em dias da semana, e guardar um documento como página de conhecimento. Confirma o que for importante.
- **Mensageiros:** Telegram, Slack e Discord ainda não foram experimentados com contas verdadeiras.
- **Encriptação:** começa desligada. Mesmo com **Encriptar dados** ligado, fica por encriptar o que escreveste e ainda não enviaste, entre outras coisas. As Definições têm a lista.
- **Confidencial em Código:** uma tarefa de Código lê todos os ficheiros da pasta que ligaste, incluindo notas que vieram de um chat confidencial.
- **Modelo revisor:** se escolheres um na nuvem, no modo Automático ele recebe a tua última mensagem, com os ficheiros, e os passos que vão correr, mesmo quando o chat usa um modelo no teu computador. Com o Privado ligado, não recebe nada.
- **Pacotes de código:** a página mostra o que se sabe contra o que os teus repositórios usam, segundo uma lista que pode estar desatualizada. Não haver nada comunicado não quer dizer que um pacote seja de confiança. A proteção que trava pacotes na instalação não está nesta versão.
- **Flatpak:** não se atualiza sozinho. Para mudares de versão, descarrega o novo `Cortex.flatpak` e instala-o por cima; os teus dados ficam. Os comandos ainda não correm isolados: o Cortex pergunta primeiro e, se permitires, chegam à tua pasta pessoal e à Internet. O Código não funciona nesta forma de instalação.
- **Sincronização:** um ficheiro com mais de 25 MB não é sincronizado. Um item danificado e demasiado grande para tudo, sem mudar nada: repõe, no teu serviço de sincronização, uma versão anterior do ficheiro que as Definições indicam.
- **Resposta perdida:** se a ligação a uma ferramenta falhar a meio, o passo aparece como **Falhou**, mas pode ter tido efeito. Confirma antes de repetir.

## Da conversa ao que tens para fazer

Cria o projeto «Viagem a Lisboa» e junta a tarefa «Comprar os bilhetes». Volta ao **Chat** para a encontrares em **Hoje**. No projeto podes ainda guardar decisões, reunir ficheiros e continuar as conversas sobre a viagem.

Para repetir um pedido, abre **Agentes → Rotinas**. Escreve o que queres que aconteça, escolhe quando e carrega em **Criar**. Deixa **Permitir alterações** desligado se quiseres que o Cortex te peça primeiro. Se uma rotina falhar, abre **A última execução falhou** para perceberes porquê.

O idioma e o tema estão em **Definições → Aparência**. A sincronização e a encriptação só aparecem com **Mostrar opções avançadas** ligado. Podes deixá-lo desligado durante todo o [primeiro percurso](v1-percurso.md). A lista completa do que mudou está no [registo de alterações](../changelog.md), em inglês.
