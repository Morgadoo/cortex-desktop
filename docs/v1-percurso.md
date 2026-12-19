# Primeiro dia com o Cortex · Versão pessoal 1

**Objetivo:** preparar uma viagem a Lisboa. No fim, deves conseguir encontrar a tarefa de comprar os bilhetes e a lista do que levar, sem ter de procurar a conversa original.

## Guião para repetir num perfil novo

1. **Instala e abre.** Escolhe o instalador do teu sistema. No Windows, segue os passos do instalador; no macOS, abre o disco e arrasta o Cortex para Aplicações; no Linux, instala o Flatpak ou dá permissão de execução ao AppImage e abre-o. Num perfil novo aparecem as **Boas-vindas ao Cortex**. Se quiseres apenas explorar, podes **Saltar configuração**.
2. **Escolhe o uso.** Indica que é para uso pessoal. Isto muda as sugestões. No passo seguinte, nenhuma das duas opções vem marcada. Experimenta selecionar cada uma e lê o que acontece ao que escreves antes de prosseguires.
3. **Conversa através de um serviço.** Em **Um serviço na internet**, escolhe o serviço. O aviso passa a indicar o nome de quem recebe as mensagens. Usa a chave fornecida pelo serviço e escolhe **Verificar e seguir**. Em **Sobre ti**, indica como queres que te tratem. Em **Quase pronto**, deixa os interruptores desligados. Escolhe **Começa o teu primeiro chat**, escreve «Em que me podes ajudar?» e carrega em Enter. Vês a pergunta e a resposta por baixo. Se não tiveres chave, segue a alternativa do passo 5.
4. **Confirma antes de enviar.** Num novo chat, abre o menu do modelo junto à caixa de mensagem e liga **Privado (no computador)**. Se ainda não houver modelo, aparece **Sem modelo local**. Escreve «Planeia a minha semana». A mensagem fica na conversa com o aviso **Não enviada**. Escolhe **Desligar o Privado**: o cartão confirma que a mensagem continua no computador. Só agora, se quiseres partilhá-la, escolhe enviar para o serviço indicado.
5. **Conversa no computador.** Nas boas-vindas, escolhe **Neste computador** e transfere um dos modelos sugeridos. Se já terminaste a configuração, abre **Definições → Modelo**. Depois de o modelo estar disponível, liga o Privado e confirma que aparece o nome junto à mensagem. Pergunta «O que levo para Lisboa?». A resposta aparece no chat com o Privado ainda ligado.
6. **Organiza a viagem.** Em **Projetos → Novo projeto**, dá-lhe o nome «Viagem a Lisboa». Abre logo em **Tarefas**. Escreve «Comprar os bilhetes» e carrega em Enter. Volta a **Chat**: a tarefa aparece em **Hoje** e a viagem nos projetos ativos.
7. **Experimenta uma rotina.** Em **Agentes → Rotinas → Nova rotina**, dá-lhe um título e escreve «Resume o que tenho planeado para hoje». Confirma a hora e a frequência em **Repetir**. Deixa **Permitir alterações** desligado. Escolhe **Criar** e depois **Correr agora**. Se vires **A última execução falhou**, carrega no aviso: abre-se a conversa com a explicação. No ensaio provocámos esta falha de propósito.
8. **Volta a abrir um ficheiro.** Num novo chat pede «Cria um documento com a lista do que levar na viagem». Abre **Biblioteca → Artefactos**, escolhe o documento pelo título e confirma que consegues ler a lista. No ensaio, o documento chama-se *Packing list* e inclui *Passport*. Não precisas de anexar ficheiros pessoais.
9. **Encontra as definições.** Abre **Definições** na barra lateral. Percorre **Perfil** (como queres que o assistente te trate), **Aparência** (idioma e tema), **Modelo** (quem responde) e **Privacidade e permissões** (acesso a ficheiros e dados). Deixa **Mostrar opções avançadas** desligado.

## Dois ecrãs do ensaio

No segundo passo, ao escolher um serviço, o aviso explica que também recebe os ficheiros que partilhares. A chave ainda não foi introduzida.

![As duas opções e o aviso antes do envio, em inglês](assets/v1-percurso/escolha.png)

Em **Hoje**, a tarefa aparece com o nome do projeto por baixo. No ensaio em inglês, a tarefa é comprar os voos para Lisboa.

![A tarefa e o projeto ativo no ecrã inicial](assets/v1-percurso/hoje.png)

## O que causou dúvidas

S1 impede concluir o passo ou põe dados em risco. S2 permite continuar, mas a indicação pode induzir em erro. S3 é uma dúvida que se resolve com uma explicação.

| Grau | Dúvida ou problema | Resolução e verificação |
|---|---|---|
| S2 | As boas-vindas mandavam procurar «Fornecedores e modelos». Essa secção não existe. | Corrigidas a indicação local, a mensagem de chave não verificável e a de serviço em falta nas cinco línguas. `first-run` verifica a indicação e `local-day` abre **Modelo**. |
| S2 | A nova rotina pedia um endereço para um «webhook» e falava em «JSON POST». Era obrigatório? | É uma forma opcional de enviar o resultado para outro serviço. Só aparece nas opções avançadas ou quando já há um destino, para poderes vê-lo e retirá-lo. `everyday` verifica que o campo e o termo estão ausentes numa nova rotina. |
| S2 | «Agendamento» abria outro passo ou guardava a rotina? | O botão passou a **Criar**. `everyday` usa-o e confirma que a rotina aparece na lista. |
| S2 | Ao desligar depressa o Privado, o título dizia «desligado», mas o texto dizia «ligado» e o botão de envio desaparecia. | Uma resposta tardia sobre os modelos já não substitui o cartão. `everyday` verifica que o aviso é coerente, que o botão identifica o serviço e que nada sai antes do clique. |
| S3 | «Modelo» e «chave de API» são a mesma coisa? | O modelo prepara a resposta. A chave de API é um código pessoal que dá à aplicação acesso ao serviço. Não o escrevas no chat. Para conversar no computador não precisas dessa chave. |
| S3 | Desligar o Privado envia o texto em espera? | Por defeito, não. `everyday` compara os pedidos recebidos antes e depois de desligar e verifica o texto depois do envio explícito. |
| S3 | O que são «Artefactos»? | São documentos e outros trabalhos criados nos chats. O passo 8 mostra onde os reencontrar. |

## Como se verificou

**19 de dezembro de 2026:** passaram os 11 passos das três jornadas (5 + 4 + 2), incluindo a mudança para o tema escuro e de volta ao claro. A rotina mostrou no chat que o modelo de teste recusou o pedido de propósito. Não se encontrou nenhum problema S1 nem ficou uma correção de maior dimensão por planear.

Guião equivalente, sem participante humano. As [jornadas](../e2e/user-journeys/README.md) usam a aplicação real em inglês num ecrã virtual Linux. Cada uma tem um perfil temporário próprio. `first-run` percorre as boas-vindas e liga um serviço; `everyday` começa com o serviço configurado e sem modelo local; `local-day` começa com um modelo local configurado. O mesmo simulador faz os dois papéis, sem conta nem envio para um serviço real. Os nomes portugueses acima vêm das traduções da aplicação.

Para repetir depois de compilar, corre `e2e/user-journeys/run.sh ci`. As capturas de cada passo ficam em `e2e/user-journeys/out/`. A instalação e a transferência do modelo são instruções manuais: as jornadas usam a compilação de desenvolvimento e não medem a qualidade das respostas. Os ensaios dos instaladores são separados (ver [V1.3](versao-pessoal-1.md#4-o-que-bloqueia-a-publicação)).
