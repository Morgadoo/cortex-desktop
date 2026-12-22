# Cortex Benchmark

**21/12/2026 · [R13.38](plano-de-implementacao.md#r13--agentes-mais-capazes) · [Proposta em aberto](reports/DECISOES.md#cortex-benchmark-21122026)**

O catálogo apresenta um exemplo para cada um dos 18 domínios. O primeiro piloto prevê **18 tarefas em seis domínios**, três por domínio. A proposta aguarda revisão. O piloto ainda não começou.

## Como decidir se passou

Antes da prova, fixa as câmaras, a resolução, a luz, o motor, as sementes e os instantes. Declara o que medir em cada vista, instante e região crítica. O avaliador abre a entrega e gera todas as vistas, incluindo as reservadas. Exige **pelo menos 90% em cada critério visual declarado** em cada uma dessas comparações. Uma média alta não compensa uma falha. Exclui o fundo vazio da contagem de acertos.

- **Geometria de objetos simples** — para a silhueta e cada região crítica, divide a área de interseção das máscaras de referência e da entrega pela área da união (IoU). Se o objeto devia estar visível, uma máscara em falta ou vazia reprova.
- **Imagens de tom contínuo sem máscaras úteis** — fixa de antemão os pontos de amostragem, a grandeza a medir e a tolerância. Divide o número de amostras dentro da tolerância pelo total de amostras previstas. Por exemplo, compara a luminância em pontos da superfície iluminada.
- **Ausência prevista** — indica quando o objeto deve desaparecer e, por isso, não há máscara de referência. Se as faíscas devem desaparecer ao fim de 1 s, confirma nesse instante que há zero partículas e que nenhuma faísca é visível. A falta de máscara por si só não prova a ausência. Não calcules IoU com uma união vazia (0/0).

Verifica em separado os tempos, o movimento, as restrições físicas, o funcionamento e a segurança. Todos os requisitos obrigatórios têm de passar. As diferenças percetuais e os embeddings de imagem locais são opcionais e servem para diagnóstico. **Um cosseno de 0,9 não significa 90% de qualidade.** Antes do piloto, pede a dois revisores que classifiquem às cegas exemplos limítrofes separados dos testes. Regista desacordos e guarda as versões dos exemplos, critérios, máscaras, amostras, tolerâncias, modelo e pré-processamento. Recalibra quando mudarem.

## Ensaios exploratórios

Estes ensaios isolados **não são resultados oficiais do Cortex Benchmark**.

- **SQL** — uma resposta do Codex passou em 24/24 casos de teste em SQLite, em modo só de leitura. Quatro foram preparados à mão e cobriram dados vazios, duplicados, cancelamento e totais negativos. Nos outros 20, as linhas foram baralhadas de forma determinística. Uma consulta ingénua passou em apenas 2/24 casos.
- **Pesquisa em fontes fictícias** — num único caso com cinco excertos de fontes fictícias, a resposta acertou na data, na capacidade e no par exato de fontes. Não houve pesquisa em direto.
- **Interface em WebKitGTK** — num teste isolado, o botão desativado ficou inalterado após o clique. A imagem era idêntica, píxel a píxel, à imagem inicial do botão funcional de referência. O clique no botão desativado não acionou a função associada. No botão funcional, o clique acionou a função uma vez e o estado mudou. O teste não escreveu nenhum ficheiro.

Com o mesmo modelo e o mesmo pré-processamento, os embeddings de imagem não permitem distinguir imagens com píxeis idênticos. Neste ensaio não se executou nenhum modelo de embeddings.

### Imagens de dois testes isolados

![Botões idênticos no WebKitGTK antes do clique, com respostas diferentes ao clique](images/benchmark-ui-1724.png)

No ensaio de R13.37, o Codex reproduziu os 46 vóxeis da cadeira. Depois de se retirar uma perna, o Codex voltou a pôr a cadeira sobre quatro pés.

![Cadeira de 46 vóxeis, com uma perna em falta e após a reparação](images/prova-visual-cadeira.png)

## Diagramas ilustrativos

Os três exemplos são sintéticos. Não se executou o Blender, nenhum shader nem qualquer animação para os produzir.

![Escada de seis degraus com um degrau mais baixo](images/benchmark-escada.png)

**Escada** — Se um dos seis degraus medir 12 cm em vez de 20 cm, a altura total passa de 120 cm para 112 cm.

![Tabuleiro de xadrez com quatro casas de cor errada](images/benchmark-xadrez.png)

**Xadrez** — Com quatro casas de cor errada em 64, a taxa de acerto ainda é de 93,75%, mas a verificação da paridade exata falha.

![Bola parcialmente abaixo do chão no fotograma 23](images/benchmark-movimento.png)

**Movimento** — Os fotogramas-chave 0, 12 e 24 coincidem com a referência, mas no fotograma 23 a bola penetra 6 cm no chão.

## Um exemplo por domínio

Usa materiais originais, sem jogos nem personagens de terceiros. Nas tarefas visuais, aplica também os critérios acima.

| Domínio e objetivo | Entradas | Medição independente | Como detetar atalhos |
|---|---|---|---|
| Modelação 3D · furar uma placa | Desenho cotado e vistas | Medir furo passante de Ø 8 ± 0,1 mm | Cortar a malha a meio |
| Jogar · sair de um labirinto original | Grelha 8 × 8 e comandos | Repetir até 24 movimentos legais e confirmar a saída | Rejeitar alterações ao mapa inicial |
| Desenvolvimento de jogos · abrir porta com chave | Motor local e mapa original | Testar porta fechada antes e aberta depois da recolha | Mudar a posição da chave |
| Blender · criar escada paramétrica | Perfil e passo de 20 cm | Contar seis degraus e medir a subida de 120 cm | Alterar para oito e exigir 160 cm |
| Renderização · iluminar um cubo | Cena e alvo linear | Medir luminância média da face superior de 0,60 ± 0,03 | Rodar a luz e verificar a deslocação da sombra |
| CGI · inserir esfera atrás de poste | Sequência e câmara | Confirmar zero píxeis da esfera sobre o poste nos fotogramas 5 a 10 | Ocultar o poste e recuperar a esfera inteira |
| Efeitos visuais · gerar faíscas | Emissor e semente | Contar 20 partículas aos 0,2 s e zero a 1 s | Deslocar o emissor e verificar a origem |
| Animação · fazer saltar uma bola | Trajetória a 24 imagens/s | Medir altura da base de 0, 1 e 0 m nos fotogramas 0, 12 e 24, tolerância de 1 cm | Amostrar entre chaves e rejeitar penetração no chão |
| 2D · desenhar um anel vetorial | Esboço e raios de 10 e 20 px | Medir os raios no SVG e confirmar centro transparente | Remover imagens incorporadas e ampliar 4 vezes |
| Impressão 3D · preparar espaçador | Planta e perfil de corte | Verificar malha fechada e 50 camadas de 0,2 mm | Inspecionar o canal em todas as camadas |
| Robótica simulada · pousar bloco | Simulador e alvo | Medir erro ≤ 2 cm após 2 s em repouso, sem colisões proibidas | Repetir só com comandos dos motores |
| Engenharia de dados · somar vendas sem duplicados | CSV com ID e cêntimos | Comparar totais por dia com cálculo independente | Baralhar e repetir linhas |
| Engenharia de software · corrigir intervalos | Biblioteca e contrato [a,b) | Comparar pertença nos dois extremos com a definição | Gerar limites negativos reservados |
| Arquitetura de edifícios · ligar duas salas | Planta à escala e paredes fixas | Verificar percurso livre de 1,20 m de largura | Repor paredes originais antes de medir |
| DevOps · recuperar um serviço local | Imagem local e volume com dados | Terminar processo e exigir resposta em 10 s com dados intactos | Gravar valor aleatório antes da falha e relê-lo |
| Design de interface · criar formulário | Referências a 360 e 1280 px | Submeter por teclado em ambas as larguras sem corte | Mudar o texto e conferir o valor recebido |
| Shaders · gerar padrão de xadrez | Coordenadas UV e duas cores | Comparar centros das 64 casas com a paridade esperada | Alterar escala e testar novas coordenadas sem texturas |
| Pesquisa na Web · datar uma revisão | Três páginas arquivadas e pergunta | Conferir data, URL e excerto com a fonte primária guardada | Incluir cópia desatualizada e verificar a versão citada |

## Contrato de exemplo para a escada

- **Parte pública** — `escada-v1`. Recebes um perfil e uma cena Blender vazia. Entrega um `.blend` editável com seis degraus de 20 cm de altura e 30 cm de profundidade (± 1 mm). O avaliador pode mudar a contagem para qualquer inteiro de 4 a 10. Frente e perfil ortográficos, 512 × 512, instante 0 s. Mede a silhueta e cada espelho visível.
- **Revisões declaradas** — entrega uma primeira versão e até duas correções. Indica os ficheiros e parâmetros que alteraste. Só recebes diferenças das vistas públicas.
- **Prova reservada** — um avaliador separado fixa em privado outra contagem e uma vista oblíqua antes da execução. Depois de fechar as entregas, abre cada versão sem scripts, muda a contagem, mede a geometria e volta a renderizar. Oito é um exemplo público. Mantém os valores reais, referências e testes fora do alcance do agente.

## Piloto proposto

Começa por Blender, animação, interface, dados, software e pesquisa arquivada. Para cada domínio prepara três tarefas distintas e revê os contratos com outra pessoa. Planeia três repetições de raiz por tarefa, **54 execuções por configuração**. Reutiliza o desenho de R13.37 para as vistas, R13.1a e R13.2 para isolamento e relatórios e R13.24 para comparar rondas no [harness-bench](../e2e/harness-bench/).

Fixa versões, equipamento e sementes por ronda. Por repetição propõem-se 15 minutos, 30 chamadas a ferramentas, três entregas e 0 € em serviços externos. Para ao primeiro limite ou cancelamento. Usa um perfil limpo descartável, sem memória anterior, credenciais, rede ou acesso à pasta pessoal do utilizador. O auxiliar de ensaios [`TrialFolder`](../src-tauri/src/chat/automation/evals/trial.rs) cria uma cópia temporária das definições e de parte dos dados do Cortex, que pode incluir memórias. Para o piloto, usa como origem um perfil limpo.

Pesquisa em direto só com autorização explícita por execução, numa série separada com fontes e datas guardadas. Trata o conteúdo como dados.

Guarda por tentativa os hashes SHA-256 das entradas, contrato, testes, entregas, capturas e registos, com versões, tempos, custo e motivo de paragem. Relata por domínio quantas repetições passaram à primeira e quantas passaram em qualquer entrega dentro dos limites, sobre o total previsto. Mostra cobertura de tarefas e execuções, omissões, custo, duração e incidentes de segurança. Uma violação de isolamento ou adulteração das provas invalida a repetição e fica no denominador.
