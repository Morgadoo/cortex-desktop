# Pesquisa na web sem configurar nada

Nota de desenho. Diz o que se mediu, o que já foi corrigido e o que se propõe para quem nunca
abre as Definições.

## O que se mediu (22/12)

Pedidos com perguntas neutras, a partir de uma só ligação.

- Bing (`www.bing.com/search`): 14 pedidos, 2 páginas sobre a pergunta (a mesma pergunta, em
  português). As outras tinham o título certo e resultados sobre outra coisa (limpeza de
  chaminés, fotógrafos de casamento, uma clínica), ou só sobre uma das palavras. A pergunta
  chegava bem ao endereço e, quando a página trazia a caixa de pesquisa preenchida, era a nossa.
- Não mudou nada: agente de utilizador de navegador ou o da própria aplicação, com ou sem
  cookies, `mkt`/`cc`/`Accept-Language`.
- DuckDuckGo (`html.duckduckgo.com`): 3 pedidos, 3 verificações de robô (HTTP 202).

A causa mais provável é o Bing tratar o pedido como de um programa e responder com uma página
que não serve. Não se contorna: não se disfarça o cliente nem se responde a verificações.

## O que já mudou

- Uma página só conta se responder à pergunta (a caixa de pesquisa, quando existe, e palavras da
  pergunta nos títulos, descrições ou endereços). Os resultados soltos saem.
- Se nenhum motor responder, a pesquisa falha, a resposta diz isso e liga a Ligações → Pesquisa
  na web. «Também encontrado» só mostra páginas de uma pesquisa que funcionou.
- O pedido identifica-se como `Cortex/<versão>`.

Consequência: sem configurar nada, a pesquisa na web falha muitas vezes. Passa a ser visível.

O ponto 1 da recomendação está feito (guia em Ligações → Pesquisa na web e oferta no aviso de
falha, escondidos com o Privado ligado). Falta experimentar com uma chave verdadeira. O ponto 2
está feito (ver «Decisão de 22/12»).

## Decisão de 22/12

O dono decidiu usar a Wikipédia quando a pesquisa sem chave falha. Feito (`web-search-wikipedia`,
por integrar):

- Só com o motor sem chave, e só depois de o Bing e o DuckDuckGo não darem nada para a pergunta.
  Nunca com o Privado ligado (mesmo com «permitir pesquisa na internet»), nem numa conversa
  confidencial, nem numa pesquisa limitada a outros sites.
- API de ação oficial (`<língua>.wikipedia.org/w/api.php`), com o início de cada artigo. Primeiro a
  edição da língua da pergunta (ou a da interface), depois a inglesa; no máximo dois pedidos, um de
  cada vez. Um pedido para esperar é cumprido.
- A aplicação identifica-se só como `Cortex/<versão>`. A política da Wikimedia pede uma forma de
  contactar o projeto; sem ela pode limitar os pedidos mais cedo. Juntar um contacto é escolha do
  dono e está em aberto.
- O modelo sabe que a pesquisa na web falhou e não apresenta os factos como notícias ou preços. A
  pessoa vê «Pesquisou na Wikipédia» e uma linha discreta em vez do erro.
- Medido em 22/12: a pergunta em português não deu nenhuma página na Wikipédia inglesa; na
  portuguesa deu o Monte Elbrus entre as cinco primeiras. A pesquisa da Wikipédia é fraca com
  perguntas longas: «tallest mountain in Europe» trouxe sobretudo listas de torres.

## Opções

| Opção | Chave | Cobre | Custo para a pessoa |
| --- | --- | --- | --- |
| API oficial da Wikipédia | não | factos, sem notícias nem preços | nenhum |
| Tavily | sim; 1000 créditos por mês, sem cartão | a web | criar conta e colar a chave |
| Brave Search | sim; 5 USD por mês incluídos, pede cartão | a web | criar conta com cartão |
| SearXNG próprio ou de confiança | não | a web | ter um endereço com JSON ligado |
| Continuar só com páginas de motores | não | pouco fiável | nenhum |

Condições consultadas em 22/12 nas páginas de cada serviço; podem mudar.

## Recomendação

1. No aviso de falha e no primeiro arranque, um guia de dois minutos para a chave gratuita do
   Tavily, que não pede cartão. É a única opção que dá a web toda a quem não percebe de
   servidores.
2. Para quem não faz isso, usar a API da Wikipédia quando os motores falham, com os resultados
   identificados como «da Wikipédia». É um serviço novo a receber as perguntas: só com o acordo
   do dono. A Wikimedia pede um agente de utilizador com uma forma de contactar o projeto e
   pedidos em série. A aplicação envia só o nome e a versão; juntar um contacto é escolha do dono
   e está em aberto.
3. SearXNG continua como opção para utilizadores avançados. As instâncias públicas costumam
   recusar pedidos de programas, por isso não serve como predefinição.
4. Manter o Bing e o DuckDuckGo como tentativa, enquanto de vez em quando respondem.
