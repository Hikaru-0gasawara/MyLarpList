# A lista de melhorias do dono, plano de construção

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** fazer os pedidos do dono de 2026-12-18 e 2026-12-19, na ordem em que um não refaz o outro.

**Architecture:** quase tudo é tela. Três tarefas mexem no Rust: faixas (regra de validação), pessoas e banner (uma migração cada) e mais resultados (páginas nas Sources). O Discover tem plano próprio, com maquete antes.

**Tech Stack:** a do B5. Nenhum pacote novo.

**Spec:** [2026-12-05-mylarplist-v2-design.md](../specs/2026-12-05-mylarplist-v2-design.md). Os dois estudos, com medidas, linhas e testes, estão em `.superpowers/sdd/2026-12-19-owner-list/study-1.json` e `study-2.json` (fora do Git). As correções do cético em `study-2.json` (`check.verdicts`) valem mais que o texto do estudo.

## Já feito antes deste plano

- Barra de cima mais baixa e só com a busca; Add na página de cada tipo.
- O clique num resultado só abre a página dele; a pessoa escolhe a situação ali.

## Escolhas do dono

Cada uma tem a recomendação. Uma tarefa que depende de escolha aberta espera por ela; as outras seguem.

| # | Escolha | Recomendação | Tarefa |
|---|---|---|---|
| E1 | Perguntar a todas as Sources prontas, e não só a duas. Manda o texto da busca a mais sites | sim | 7 |
| E2 | Mandar o código dos resultados do Catalog que aparecem na tela a uma Source ligada, para trazer a capa | sim | 8 |
| E3 | Banner: faixa nítida no topo com o texto abaixo, ou a imagem borrada atrás do texto | faixa nítida | 6 |
| E4 | Limites de cada letra (A+, A, A-): só mostrar, ou também mudar | só mostrar; as faixas já mudam | 4 |
| E5 | Versão e créditos dentro da aba Data | sim | 3 |
| E6 | Discover logo depois desta lista, antes da etapa C | sim | plano próprio |

## Global Constraints

- "Tudo 100% local": só saem da máquina o texto da busca, os códigos das obras e os endereços de capas e miniaturas, só pelo Rust e só para Sources ligadas.
- Nenhum teste usa a internet nem dados reais. Nunca rodar nada com `--ignored`. Nunca abrir o `.env`. Nunca ler `%APPDATA%` nem o cofre do Windows.
- O repositório é público: nenhuma chave, nenhum caminho pessoal, nenhum e-mail.
- Código de concorrentes é AGPL/GPL: só ideias.
- Todo texto da tela fica em `src/lib/strings.ts`, em inglês simples, com as palavras do GLOSSARY: Work, Source, Catalog, Topic, Tier, Status. Nunca "provider", nunca "band".
- Tamanhos de texto em `em`; nenhuma cor fixa; o foco nunca cai no `body`; contagem de um no singular; milhares com `toLocaleString("en-US")`.
- `npm run check` sem aviso. Commits por caminho, terminados por `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Push de `feat/stage-b` depois dos testes e da procura por segredos; merge e `main` só com um sim.
- Nenhuma Source nova entra sem ler os termos dela. O Google Books fica fora: os termos das APIs do Google proíbem guardar cópias permanentes.

## Review Focus

1. **Janela entre 721 e 1180 px com texto 18**: nada cortado, nada por baixo da placa (Task 1).
2. **Nota dada em outro formato e vista em estrelas** (98, 89, 5): a leitura é a do bloco exato, e a nota guardada não muda (Task 1).
3. **Voltar e avançar depois de apagar uma obra ou desligar um tipo**: nunca cair numa página que não existe (Task 2).
4. **Uma cópia de segurança antiga, com as 10 faixas originais**, restaura igual; uma com faixas removidas também (Task 4).
5. **Uma página a mais que só traz o que já está na fileira**: o botão continua, com uma frase (Task 7).

---

### Task 1: Toda tela cabe na janela, e as estrelas viram uma só, em quartos

**Files:** `src/lib/parts/ScoreInput.svelte`, `src/lib/score.ts`, `src/lib/strings.ts`, `src/app.css`, `src/lib/parts/{Stub,Plate,SideMenu,TopBar}.svelte`, `src/App.svelte`, `src/screens/{WorkPage,Library}.svelte`, `src/screens/work/Scores.svelte`, `src/screens/stats/{Days,ScoreGroups}.svelte`, `scripts/smoke.mjs`. Testes: `score.test.ts`, `ScoreInput.test.ts`, `WorkPage.test.ts`, `Settings.test.ts`.

**Interfaces — Produces:** `starsOf(v: number): number` em `score.ts`, `Math.floor(v / 5) / 4`. Toda leitura de estrela usa esta função: 4.5★ é 90 a 94, 5★ é só 100.

- [x] O bilhete da página da obra segue a própria largura (container query), com 1, 2 ou 3 colunas: estudo 2, `small-windows` item 1.
- [x] Letras: sempre 6 colunas que encolhem. `.num` sem px.
- [x] Estrelas: 5 formas com `clip-path` e um `<input type="range" min=0 max=20>` por cima (estudo 1, estrelas, itens 1 e 2), com `starsOf`. O botão 0 fica. `.long` para "2.25★" no canhoto e na placa.
- [x] O menu só mostra os nomes acima de 900 px (`App`, `SideMenu`, `TopBar`), e o comentário do smoke acompanha.
- [x] `.seg button` quebra um nome comprido; os números de "Score and ratings" cabem no cartão (3 e 2 cartões); `Days.svelte` troca a classe `empty` por `zero`; a tabela esconde colunas em `em`; datas e coleções não são espremidas.
- [x] Testes: `starsOf` nas bordas (0, 4, 5, 89, 90, 94, 95, 99, 100); uma seta muda um quarto; Home é 0 e End é 5; "4★ to 4.25★" para Great; o leitor de tela ouve "2.25 stars, Bad".
- [x] Smoke: em letras e em estrelas, a 1280, 1101, 901, 861 e 480 px, nada do controle passa da borda da placa. Fotos a 901 e 1101 px.
- [x] Varredura com dados inventados em todas as telas, com a página de um resultado incluída, e também em janela baixa (720 px de altura).

### Task 2: Voltar e avançar com os botões do mouse, e "See all" em Everything

**Files:** `src/lib/state.svelte.ts`, `src/App.svelte`, `src/screens/{Settings,Home}.svelte`. Testes: `state.test.ts`, `App.test.ts`, `Settings.test.ts`, `Home.test.ts`, smoke.

**Interfaces — Produces:** `back()` e `forward()`; uma pilha `future` ao lado de `past`. Um lugar novo esvazia `future`. Só lugares: nenhuma ação é desfeita.

- [x] Estudo 1, navegação, item 1, inteiro: as abas de Settings são lugares, `drop()` limpa as duas pilhas, `onKey` de Settings ignora Alt, Ctrl e Meta.
- [x] `mouseup` com botão 3 volta, com botão 4 avança; Alt+Direita avança.
- [x] "See all" de In progress e de Up next abre Everything sem filtro.
- [x] Testes do estudo. A página de um resultado também é um lugar: Forward a reabre, e some das pilhas quando o resultado vira obra.

### Task 3: Settings com cinco abas, e o filtro das Sources em uso

**Files:** `src/lib/{state.svelte,strings,sources}.ts`, `src/screens/Settings.svelte`, `src/screens/settings/*.svelte`. Testes: `Settings.test.ts`, `sources.test.ts`, smoke.

- [x] Abas: Appearance (com Dates), Menu and pages (com Home e Work page), Scores, Sources, Data (com About, se E5). Estudo 2, `bands-settings` item 4, com as correções (a), (c) e (e).
- [x] `inUse(info, live, typesOn, installed)` em `sources.ts` e a caixa "In use now" ao lado dos filtros; Clear também a desmarca. Estudo 1, Sources, item 1.

### Task 4: Faixas de nota que a pessoa cria, remove, encolhe e aumenta

**Files:** `src-tauri/src/settings.rs`, `src/lib/{tier,score,strings,types}.ts`, `src/screens/settings/ScoresTab.svelte`, `GLOSSARY.md`, `README.md`, as duas specs. Testes: `settings.rs`, `backup.rs`, `tier.test.ts`, `Settings.test.ts`, `state.test.ts`.

- [x] Regra: uma faixa é a sua nota mais baixa e vai até logo abaixo da de cima; a mais baixa começa em 0. De 1 a 101 faixas. Six Seven fica fora da escada, em 67, com o interruptor. Sem migração.
- [x] O limite é escolhido no formato em uso: em estrelas e letras, numa lista só com os passos que cabem; nos outros, num campo. Ao lado, a faixa no formato e as notas exatas ("90 to 96").
- [x] Add, Remove com Undo, Reset (o `reset_tiers` que existe). Duas linhas por faixa quando a lista é estreita, por container query.
- [x] Uma frase diz que, com a faixa da piada ligada, 67 é dela.
- [x] Letras conforme E4: cada botão de letra diz o que cobre ("A, 93 to 96").
- [x] "Great and up" e "Bad and down" das sugestões futuras viram notas fixas (80 e 59), na spec.

### Task 5: Pessoas em destaque

**Files:** `src-tauri/migrations/007.sql`, `src-tauri/src/{db,works,backup}.rs`, `src-tauri/src/sources/{tmdb,tvmaze,order}.rs`, `src/screens/work/Cast.svelte`, `src/screens/WorkPage.svelte`, `src/lib/{types,strings}.ts`.

- [x] O elenco vira uma fileira de retratos altos (`PosterRow`, do tamanho das capas), com o nome em negrito e o papel embaixo. Sem rosto redondo. De 12 para 20 pessoas. Vale também na página de um resultado.
- [x] "Crew", na mesma forma: direção, roteiro, música, fotografia e arte (e Creator em séries). Sem produtores. `Extra::Crew` e a migração 007.
- [x] O cartão da Kitsu deixa de prometer elenco até ser verdade.

### Task 6: Banner da obra

**Files:** `src-tauri/migrations/008.sql`, `src-tauri/src/{db,works,commands,covers,lib}.rs`, `src/screens/work/Frame.svelte`, `src/screens/WorkPage.svelte`, `src/lib/{api,types,strings}.ts`.

- [x] Estudo 1, página, item 2, no visual de E3. A Sync nunca escreve o banner; a cópia de segurança o leva.

### Task 7: Mais resultados por busca

**Files:** `src-tauri/src/sources/*.rs`, `src-tauri/src/catalog/find.rs`, `src-tauri/src/{commands,lib}.rs`, `src/screens/Search.svelte`, `src/lib/{api,types,state.svelte,strings}.ts`, README e spec se E1.

- [x] A primeira resposta cresce sem pedir mais: 50 nas Sources que deixam, 100 no Catalog.
- [x] "Show more" por fileira, com a página seguinte (`search_more`). Quando ela não traz nada novo, o botão continua e uma frase diz por quê.
- [x] Se E1: uma fileira por Source pronta, com as duas frases de privacidade da tela corrigidas junto.

### Task 8: Capas para toda obra que tiver uma

**Files:** `src-tauri/src/sources/order.rs`, `src-tauri/src/{check,commands,net,sync,lib}.rs`, `src/lib/parts/{Thumb,FoundPoster}.svelte`, `src/screens/{Search,WorkPage}.svelte`, `src/lib/{api,strings}.ts`.

- [x] Ao salvar uma chave, as obras dos tipos dela são conferidas de novo, e ganham capa e elenco.
- [x] Sem TMDB pronto, uma frase diz por que um filme não tem capa, com o botão Open Sources.
- [x] O Sync diz "Cover added" quando só a capa veio.
- [x] Se E2: a capa de um resultado do Catalog vem pelo código, só quando ele aparece na tela.

## Fora deste plano

- **Discover:** plano próprio, com a maquete antes. "Add the first one" passa a abrir o Discover no tipo da tela quando ele existir.
- **Os sete tipos novos** (jogos, música, quadrinhos, podcasts, audiolivros, jogos de tabuleiro, vídeos): etapa F.
- **Catalog da TVmaze:** estudado, entra junto com o Discover.
- **Banner automático das Sources, páginas de pessoa, pessoas dos animes:** depois.
