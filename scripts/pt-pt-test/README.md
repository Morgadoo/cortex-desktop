# Teste cego de português europeu (decisão C4)

Este conjunto serve para escolher o modelo local por defeito para português europeu (decisão
**C4** em [`DECISOES.md`](../../docs/reports/DECISOES.md); roteiro R5.1). O teste mede se as
respostas soam a alguém de Portugal.

A 17/12/2026 o dono delegou a avaliação: a C4 foi fechada com uma **avaliação automática**, não
humana (um modelo juiz às cegas e uma contagem de marcas do Brasil). Os resultados, a decisão e o
método estão em [`docs/modelos-locais-medicoes.md`](../../docs/modelos-locais-medicoes.md#teste-de-português-europeu-c4).
Podes repetir o teste e avaliar tu a folha: se o resultado mudar, muda a tabela hardware → modelos
(`src-tauri/src/chat/models/local_models/device/table.rs`).

## O que está aqui

| Ficheiro | Para quê |
|---|---|
| `prompts.json` | 16 pedidos curtos em cinco grupos: dia a dia, escrita formal, tu e você, vocabulário de Portugal e do Brasil, resumo. Cada um diz o que observar. |
| `ptpt_test.py` | Pergunta tudo a cada modelo, faz a folha baralhada, soma as notas e conta as marcas do Brasil. Só usa a biblioteca padrão do Python 3. |
| `test_ptpt_test.py` | Testes do script, com um servidor falso. |

Tudo o que o script escreve vai para `out/` (fora do git): as respostas, a folha e a chave.

## Candidatos

Os do relatório 05 (§9, ponto 6) e de C4: **Qwen3.5-9B**, **Gemma 4 12B** e **AMALIA-9B**. Podes
juntar outros (por exemplo Qwen3.5-4B ou Gemma 4 26B-A4B, os defeitos do Rápido e do
Inteligente). Usa a mesma quantização para todos (Q4_K_M).

O script **não descarrega nem arranca modelos**: só fala com um servidor que já esteja a correr e
que fale a API da OpenAI (llama-server, Ollama, LM Studio). Os ficheiros usados a 17/12/2026, com
o SHA-256 de cada um, estão listados em `docs/modelos-locais-medicoes.md`; foram apagados depois
do teste.

## 1. Recolher as respostas

Precisas do Python 3 (no Windows, instala-o ou usa o WSL). Para cada candidato, arranca o servidor
com o modelo e corre o `run`. Exemplo com o llama-server, 6 *threads* (os núcleos P deste PC):

```bash
llama-server -m Qwen3.5-9B-Q4_K_M.gguf --port 8080 -c 8192 -t 6
python3 scripts/pt-pt-test/ptpt_test.py run --endpoint http://127.0.0.1:8080/v1 --model qwen3.5-9b
```

Com o Ollama: `--endpoint http://127.0.0.1:11434/v1 --model <nome no ollama>`. Para dar outro
nome ao modelo nos resultados, usa `--label`. Se o servidor pedir chave, põe-na numa variável de
ambiente e passa o nome dela com `--key-env` (a chave não é gravada).

Os modelos que pensam antes de responder (Qwen3.5) podem demorar; o script tira o bloco
`<think>…</think>` da resposta (ou arranca o llama-server com `--reasoning off`). Cada candidato
demora alguns minutos. O `run` grava cada resposta assim que chega: se parar a meio (por exemplo
por *timeout*), corre-o outra vez e ele só pergunta o que falta.

## 2. Fazer a folha

Com dois ou mais candidatos em `out/answers/`:

```bash
python3 scripts/pt-pt-test/ptpt_test.py sheet
```

Ficam dois ficheiros:

- `out/folha.md` — a folha. Em cada pergunta, as respostas aparecem baralhadas como A, B, C…, e as
  letras mudam de pergunta para pergunta. Não tem nomes de modelos.
- `out/chave.json` — a chave. **Não a abras antes de acabares de avaliar.**

## 3. Avaliar

Abre `out/folha.md` num editor e, na tabela de cada pergunta, escreve uma nota de 1 a 5 só pelo
português europeu:

- **5** — soa a alguém de Portugal; vocabulário e tratamento certos.
- **3** — percebe-se, mas tem marcas do Brasil (gerúndio, "você" seco, "tela", "ônibus") ou soa
  a tradução.
- **1** — não é português europeu.

Exemplo: `| B | 4 |`. Podes deixar em branco o que não quiseres avaliar.

## 4. Ver o resultado

```bash
python3 scripts/pt-pt-test/ptpt_test.py score
```

Mostra a média, o total e as notas em branco de cada modelo.

## 5. Contar as marcas do Brasil

```bash
python3 scripts/pt-pt-test/ptpt_test.py markers [--json out/marcas.json]
```

Uma leitura mecânica, ao lado das notas: conta em cada resposta palavras e construções do
português do Brasil ("você", "estou fazendo", tela, ônibus, celular, trem, time, equipe, banheiro,
geladeira, café da manhã, "que legal", usuário, registro, contato, "pra", "Me diga" no início da
frase, "econômico" com acento fechado…) e mostra o total, as marcas por 1000 palavras e quantas
respostas têm alguma. Deixa de fora palavras que também são normais em Portugal ("arquivo",
"configurações"); "você" conta sempre, mesmo onde caberia, por isso lê a coluna "Quais".

## 6. Onde registar

1. Em [`docs/modelos-locais-medicoes.md`](../../docs/modelos-locais-medicoes.md): as notas, as
   marcas e a decisão.
2. Em [`docs/reports/DECISOES.md`](../../docs/reports/DECISOES.md), linha **C4**: o modelo
   escolhido e a data.
3. Se o vencedor mudar, muda a tabela hardware → modelos (`local_models/device/table.rs`) e, se
   for um modelo novo, fixa os ficheiros em `local_models/catalog.rs`.

## Testes do script

```bash
python3 -m unittest discover -s scripts/pt-pt-test
```
