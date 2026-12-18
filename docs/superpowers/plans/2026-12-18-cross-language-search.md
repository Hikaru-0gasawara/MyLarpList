# Busca entre idiomas, plano de construção

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a pessoa digita o título em português e acha a obra, na lista dela e nos Catalogs: "Cidade de Deus" acha City of God, e "Obsessão" acha Obsession.

**Architecture:** a lista passa a procurar também pelo título original. O Catalog trata qualquer título igual ao texto como título exato, e o Catalog do IMDb ganha os títulos do Brasil e de Portugal, do arquivo `title.akas`. Um resultado que já está na lista deixa de sumir: volta como a obra da lista, em "In your list".

**Tech Stack:** a do B5. Nenhum pacote novo, nenhuma migração.

**Spec:** [2026-12-05-mylarplist-v2-design.md](../specs/2026-12-05-mylarplist-v2-design.md), a busca (linhas 112-146) e "A busca no mesmo estilo" (334-344). O pedido do dono é de 2026-12-11. O estudo está em `.superpowers/design/2026-12-11-cross-language-search/design.md` (T1, T2, T4 e T5; a T3 já entrou no B5).

## Decisões

- **D1 (dono, 2026-12-18: "Sempre ligados").** Os títulos em português do IMDb vêm em todo download do Catalog, sem interruptor. O download vai de 297 MB para 825 MB.
- **`build::VERSION` não muda.** Ela é de todos os Catalogs: subir obrigaria a baixar de novo os 3,4 GB da Open Library. Um Catalog do IMDb já baixado continua funcionando e ganha os títulos no próximo download ou na renovação semanal.
- **Um título do IMDb em português só serve para achar.** A tela continua mostrando o título do IMDb ("Obsession"). Qual título a tela mostra é o ajuste da escolha 12 do B5, uma etapa à parte.
- **Com a opção de elenco, os atores e os títulos dividem a coluna `also`.** Por isso um nome de ator digitado inteiro também conta como título exato na ordem. Fica assim, com um comentário `shortcut:`.
- **Fora deste plano:** guardar outros títulos na lista (T6) e usar o ano nas Sources ao vivo (T7).

## Global Constraints

- "Tudo 100% local": só saem da máquina o texto da busca, os códigos das obras e os endereços de capas e miniaturas, só pelo Rust e só para Sources ligadas. Este plano não manda nenhum dado novo para fora.
- Nenhum teste usa a internet nem dados reais. As fixtures são escritas à mão. Nunca baixar um arquivo do IMDb. Nunca rodar nada com `--ignored`. Nunca abrir o `.env`.
- O repositório é público: nenhuma chave, nenhum caminho pessoal.
- Código de concorrentes é AGPL/GPL: só ideias.
- Todo texto da tela fica em `src/lib/strings.ts`, em inglês simples, com as palavras do GLOSSARY: Work, Source, Catalog, Topic, External Rating. Nunca "provider".
- Contagem de um no singular, milhares agrupados com `toLocaleString("en-US")`, tamanhos de texto em `em`.
- Uma resposta atrasada é descartada depois de uma busca nova ou de sair da tela. O foco nunca cai no `body`.
- `npm run check` sem nenhum aviso. Commits por caminho, terminados por `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Nunca dar push.

## Review Focus

1. **Um Catalog do IMDb baixado antes desta mudança** continua instalado e responde (Task 3, `a_catalog_built_before_the_portuguese_titles_still_answers`).
2. **Texto sem acento ou em maiúsculas** ("obsessao", "OBSESSÃO") acha e ordena como "Obsessão" (Tasks 1 e 2).
3. **A obra que a pessoa acabou de adicionar numa fileira** volta como "já na lista" pela fileira seguinte: ela aparece uma vez só (Task 4, `a_work_added_here_is_not_repeated_in_your_list`).
4. **Uma Source que só achou obras da lista** não diz "Nothing found" (Task 4, `a_row_that_found_only_listed_works_says_so`).
5. **Um filme estrangeiro com muitos títulos em português** não enche a coluna: no máximo 5, primeiro os que o IMDb mostra no país (Task 3, `at_most_five_portuguese_titles_per_work`).

---

### Task 1: A lista procura também pelo título original

**Files:**
- Modify: `src-tauri/src/works.rs` (`WorkCard`, `list`)
- Modify: `src/lib/types.ts` (`WorkCard`), `src/lib/test-works.ts` (`card`), `src/lib/library.ts` (`foldedOf`)
- Test: `src-tauri/src/works.rs`, `src/lib/library.test.ts`

**Interfaces:**
- Produces: `WorkCard.original_title: Option<String>` no Rust e `original_title: string | null` no TypeScript. Só é procurado, nunca mostrado no cartão.

- [ ] **Step 1: Write the failing tests**
  - Rust, `the_list_card_carries_the_original_title_for_search`: uma obra criada de uma Source com título "City of God" e título original "Cidade de Deus" dá `list()[0].original_title == Some("Cidade de Deus")`; uma feita à mão dá `None`.
  - TS, `search also matches the original title`:

```ts
const works = [card("City of God", { original_title: "Cidade de Deus" }), card("Dune")];
for (const text of ["cidade de deus", "Cidade", "CIDADE DE DEUS"]) expect(searchWorks(works, text, "all").map((w) => w.title)).toEqual(["City of God"]);
expect(searchWorks([card("Amélie", { original_title: "Le Fabuleux Destin" })], "amelie le", "all")).toEqual([]); // never across two fields
```

- [ ] **Step 2: Run them and see them fail**
- [ ] **Step 3: Implement.** `list` seleciona `w.original_title`. Em `foldedOf`, o título original entra em `all`, logo depois do título, separado por quebra de linha como os outros campos. Um título que começa com o texto continua vindo primeiro. `card()` tem `original_title: null` por padrão.
- [ ] **Step 4: Run the Rust and Vitest suites and `npm run check`.** Expected: tudo passa.
- [ ] **Step 5: Commit** `feat: the list is also searched by the original title`

### Task 2: No Catalog, qualquer título igual ao texto conta como título exato

**Files:**
- Modify: `src-tauri/src/catalog/find.rs` (`search`, e uma função `named`)
- Test: `src-tauri/src/catalog/find.rs`

**Interfaces:**
- Consumes: as colunas `title`, `original_title` e `also` (um título por linha) da tabela `work` do Catalog.
- Produces: a assinatura de `search` não muda.

- [ ] **Step 1: Write the failing tests**, com um helper `titled(rows: &[(&str, Option<&str>, &str, Option<i64>)])` (título, título original, `also`, votos), no molde de `small`:
  - `an_original_title_that_is_the_text_comes_first_by_votes`: linhas `("City of God", Some("Cidade de Deus"), "", Some(800_000))` e `("Cidade de Deus", None, "", Some(50))`. "Cidade de Deus" dá `["City of God", "Cidade de Deus"]`.
  - `an_other_title_that_is_the_text_comes_first_by_votes`: linhas `("Obsession", None, "Obsessão", Some(40_000))`, `("Obsessão", None, "", Some(12))` e `("Obsessão Maldita", None, "", Some(90_000))`. "Obsessão", "obsessao" e "OBSESSÃO" dão `["Obsession", "Obsessão", "Obsessão Maldita"]`.
  - `an_other_title_reaches_past_the_candidate_limit`: `CANDIDATES + 50` linhas "Obsessão Fatal" com mais de 10.000 votos, e `("Obsession", None, "Amor\nObsessão", Some(1))`. O primeiro resultado de "Obsessão" é "Obsession".
  - `part_of_an_other_title_is_not_an_exact_title`: `("Alpha", None, "Obsessão Fatal", Some(10))` e `("Obsessão", None, "", Some(1))`. "Obsessão" dá `["Obsessão", "Alpha"]`.
- [ ] **Step 2: Run them and see them fail**
- [ ] **Step 3: Implement.** A ordem do SQL e a reordenação no Rust mudam juntas, com as mesmas três chaves de hoje (texto inteiro, ano, texto sem o ano). No SQL:

```rust
/// The Work has a title equal to parameter `p`: its title, its original title or a line of `also`.
// shortcut: with the cast option IMDb's `also` holds actors too, so a whole actor name counts as a title; split the column if that ever misranks.
fn named(p: &str) -> String {
    format!("(w.title = {p} COLLATE NOCASE OR ifnull(w.original_title = {p} COLLATE NOCASE, 0) OR instr(char(10) || lower(w.also) || char(10), char(10) || lower({p}) || char(10)) > 0)")
}
```

  No Rust, o `SELECT` também lê `original_title` e `also`, e cada linha guarda os títulos já passados por `fold`, que é a comparação exata (acentos e pontuação não contam). O SQL só precisa manter a obra certa dentro de `CANDIDATES`.
- [ ] **Step 4: Run `cargo test --manifest-path src-tauri/Cargo.toml`.** Expected: tudo passa, e nenhum teste de ordem que já existia muda.
- [ ] **Step 5: Commit** `feat: a Catalog puts first the Work that has the text as any of its titles`

### Task 3: O Catalog do IMDb traz os títulos do Brasil e de Portugal

**Files:**
- Modify: `src-tauri/src/catalog/mod.rs` (`CATALOGS`, e os testes de tamanho), `src-tauri/src/catalog/imdb.rs`
- Create: `src-tauri/tests/fixtures/catalogs/imdb/title.akas.tsv`
- Modify: `src-tauri/tests/fixtures/catalogs/README.md`, `README.md` (a tabela de Catalogs e a frase da renovação), `docs/superpowers/specs/2026-12-05-mylarplist-v2-design.md:136`
- Test: `src-tauri/src/catalog/imdb.rs`, `src-tauri/src/catalog/find.rs`, `src-tauri/src/catalog/mod.rs`

**Interfaces:**
- Consumes: `batch`, `fields`, `present`, `id_of` e `open`, como em `import_cast`. A ordem da Task 2 usa os títulos em `also`.
- Produces: em `also`, os atores (se houver) e depois até 5 títulos em português, um por linha.

- [ ] **Step 1: Write the fixture**, com tabulações de verdade:

```
titleId	ordering	title	region	language	types	attributes	isOriginalTitle
tt0100001	1	Le Fabuleux Destin d’Amélie Poulain	\N	\N	original	\N	1
tt0100001	2	O Fabuloso Destino de Amélie Poulain	BR	\N	imdbDisplay	\N	0
tt0100001	3	O Fabuloso Destino de Amélie	PT	\N	imdbDisplay	\N	0
tt0100001	4	Die fabelhafte Welt der Amélie	DE	\N	imdbDisplay	\N	0
tt0100001	5	Amelie	BR	\N	alternative	\N	0
tt0903747	1	Breaking Bad: A Química do Mal	BR	\N	imdbDisplay	\N	0
tt0100002	1	Uma Noite Tranquila	\N	pt	\N	\N	0
tt0100005	1	Piloto	BR	\N	\N	\N	0
```

- [ ] **Step 2: Write the failing tests**
  - `portuguese_titles_from_brazil_and_portugal_go_in_also` (sem elenco): `also` de 100001 é `"O Fabuloso Destino de Amélie Poulain\nO Fabuloso Destino de Amélie"` (o título alemão fica de fora, e o "Amelie" igual ao título não se repete), de 903747 é `"Breaking Bad: A Química do Mal"`, de 100002 é `"Uma Noite Tranquila"`. Continuam 7 obras, e `MATCH 'quimica'` acha 1.
  - `the_cast_option_fills_directors_and_actors` (já existe, muda o esperado): os cinco atores e depois os dois títulos em 100001; `"Kit Brandt\nBreaking Bad: A Química do Mal"` em 903747. `a_missing_name_never_breaks_the_cast` muda do mesmo jeito. Todo outro `also` vazio esperado que a fixture nova preencha muda também.
  - `at_most_five_portuguese_titles_per_work`: 7 linhas BR, fora de ordem no arquivo, dão as 5 de menor `ordering`.
  - `a_repeated_portuguese_title_is_kept_once`: a mesma linha com região BR e PT dá um título só.
  - `a_changed_header_fails_and_changes_nothing` (já existe) ganha a falta do arquivo `title.akas`, que dá `BadFile(AKAS)`.
  - `a_catalog_built_before_the_portuguese_titles_still_answers`: um Catalog do IMDb com `also` vazio, no esquema e na versão de hoje, aparece em `installed` e acha "Amelie".
  - Em `find.rs`, `a_portuguese_title_finds_the_imdb_work`: "o fabuloso destino" acha `["Amelie"]` em Movie, "A Química do Mal" acha `["Breaking Bad"]` em Series, e "die fabelhafte" não acha nada.
  - Em `mod.rs`, `download_bytes` do IMDb é `(232 + 9 + 56 + 528) * MB` sem elenco e `(232 + 9 + 56 + 528 + 314 + 794) * MB` com ele.
- [ ] **Step 3: Run them and see them fail**
- [ ] **Step 4: Implement**
  - `CATALOGS`, depois de `title.episode`: `FileDef { name: "title.akas.tsv.gz", url: "https://datasets.imdbws.com/title.akas.tsv.gz", approx: 528 * MB, cap: 2 * GB, cast: false }`. `built_approx` do IMDb vai para `330 * MB`. O host já é permitido.
  - `import_akas(conn, files, ctx)`, chamada no fim de `run`, **depois** de `import_cast`, que escreve `also` por cima. Uma tabela de rascunho `scratch.aka (work, ord, title)`, com `PRIMARY KEY (work, title)`, e um `UPDATE` só, que junta os títulos depois do que já está em `also`, sem quebra de linha sobrando no começo nem no fim.
  - Entra a linha com região `BR` ou `PT`, ou com língua `pt`, de uma obra que ficou no Catalog, com título diferente de `title` e de `original_title`. As outras linhas são lidas e deixadas de lado, sem contar como ruins. `types` e `attributes` não filtram. `AKAS_MAX: u32 = 5`: primeiro os títulos com `imdbDisplay` em `types`, depois os outros, cada grupo pela ordem de `ordering`.
  - `ctx.check_stop()?` antes da leitura e antes do `UPDATE`, como em `import_cast`.
- [ ] **Step 5: Update the docs.** README: "about 825 MB, with the Brazilian and Portuguese titles (1.1 GB more for cast and crew names, if you choose them)". Na frase da renovação, diga que a do IMDb baixa o arquivo inteiro de novo, uns 825 MB por semana. Diga também que um Catalog do IMDb baixado antes ganha os títulos na próxima renovação ou ao apertar Download. Spec, linha 136: "cerca de 825 MB, com os títulos do Brasil e de Portugal; o elenco por nome acrescenta cerca de 1,1 GB".
- [ ] **Step 6: Run the Rust suite.** Expected: tudo passa.
- [ ] **Step 7: Commit** `feat: the IMDb Catalog also finds a movie or series by its Brazilian or Portuguese title`

### Task 4: O que uma Source achou e já está na lista aparece em "In your list"

**Files:**
- Modify: `src-tauri/src/works.rs` (`codes_in_list`), `src-tauri/src/sources/order.rs` (`SearchReply`, `finish_search`, `live_reply`, `finish_catalog_search`), `src-tauri/src/commands.rs` (`search_sources`)
- Modify: `src/lib/types.ts` (`SearchReply`), `src/screens/Search.svelte`, `src/lib/strings.ts`
- Modify: `docs/superpowers/specs/2026-12-05-mylarplist-v2-design.md` (uma frase perto da linha 344)
- Test: `src-tauri/src/sources/order.rs`, `src/screens/Search.test.ts`

**Interfaces:**
- Produces, no Rust:
  - `codes_in_list(conn) -> Result<HashMap<(String, String), i64>, Error>`: de (Source, código) para o id da obra;
  - `SearchReply.in_list: Vec<i64>`: os ids das obras da lista que a resposta achou, na ordem dela, sem repetir;
  - `finish_search(..) -> Result<(Vec<Found>, Vec<i64>), SourceError>` e `live_reply(before, asked, found, in_list)`.
- Produces, no TypeScript: `SearchReply.in_list: number[]` e `t.found.onlyListed(source: string, here = false)`.

- [ ] **Step 1: Write the failing Rust tests**
  - `a_hit_already_in_the_list_comes_back_as_that_work`: a lista tem "Obsession" com o código TMDB `movie/1339713`. Uma busca gravada por "Obsessão" traz esse código e outro filme. `found` só tem o outro, e `in_list == [id]`.
  - `a_catalog_hit_already_in_the_list_comes_back_as_that_work`: o mesmo por `finish_catalog_search`, uma vez pelo código próprio e outra por um código que o Catalog conhece (o do MyAnimeList, no manami). Dois resultados da mesma obra dão um id só.
- [ ] **Step 2: Write the failing screen tests** em `Search.test.ts`
  - `a_list_work_a_source_found_joins_in_your_list`: a lista tem "Obsession", o texto é "Obsessão" e a resposta é `{ found: [], in_list: [id] }`. "In your list 1" mostra Obsession com o selo de Status.
  - `source_matches_come_after_text_matches_and_leave_with_a_new_text`: os achados pelo texto vêm antes, uma obra achada dos dois jeitos aparece uma vez, e mudar o texto tira os da Source.
  - `a_work_added_here_is_not_repeated_in_your_list`: a obra adicionada pela primeira fileira volta em `in_list` da segunda e continua só na fileira dela.
  - `a_listed_work_of_another_type_stays_out`: com o tipo Movies escolhido, um id de anime em `in_list` não aparece.
  - `a_row_that_found_only_listed_works_says_so`: com `found` vazio e `in_list` cheio, a fileira diz "Everything found on TMDB was already in your list.", e não "Nothing found on TMDB.".
- [ ] **Step 3: Run them and see them fail**
- [ ] **Step 4: Implement**
  - Rust: `in_list` tem todo resultado cujo código está na lista, também um que a regra de anime deixaria de fora das séries.
  - `Search.svelte`: cada `Row` guarda o `in_list` da resposta dela, zerado com `found` quando a fileira pergunta de novo. Assim uma busca nova, uma repetição ou uma resposta atrasada já limpam ou descartam tudo pelo caminho de hoje. "In your list" é `searchWorks(...)` seguido das obras de `shownWorks()` que estão no `in_list` de alguma fileira e são do tipo pedido, na ordem da lista, sem repetir. Só enquanto `current`. As obras de `added` continuam de fora.
  - `strings.ts`: `onlyListed` dá `Everything found on ${source}${here ? ", on this computer," : ""} was already in your list.`
  - Spec, em português: um resultado que já está na lista aparece em "Na sua lista", mesmo quando só a Source reconheceu o título digitado.
- [ ] **Step 5: Run everything:** Rust, Vitest, `npm run check`, `npx tauri build --no-bundle` e `node scripts/smoke.mjs --shots <pasta da task>`. Expected: tudo passa, e os nomes dos prints não mudam.
- [ ] **Step 6: Commit** `feat: what a Source found that is already in your list shows in your list`

### Task 5: Abrir uma obra e voltar mantém os resultados da busca

Pedido do dono depois das quatro partes: "Guardar resultados".

**Decisões**
- Os resultados passam a morar em `app.search`, ao lado do texto e do formulário, que já voltam pelo histórico. Nada é gravado no disco: o programa esquece tudo ao fechar.
- Voltar não pergunta de novo às Sources. Só a fileira que ainda esperava resposta quando a pessoa saiu pergunta outra vez.
- Um resultado clicado vira obra e abre a página dela, como antes. Agora o Voltar dali leva à busca, com a capa já mostrando a Status, e não ao lugar de antes da busca. O formulário de adicionar à mão continua fora do histórico.
- Abrir Settings esquece os resultados guardados, porque lá a pessoa liga Sources, cola chaves e desliga tipos. A volta mostra o texto e o botão de buscar, como hoje.
- O SQLite dá o id de uma obra apagada à próxima. Por isso `dropWork` tira o id dos resultados guardados.

**Files:**
- Modify: `src/lib/state.svelte.ts`, `src/screens/Search.svelte`, `src/lib/parts/FoundPoster.svelte`, `scripts/smoke.mjs`, uma frase na spec
- Test: `src/App.test.ts`, `src/screens/Search.test.ts`

**Interfaces:**
- `type Answers = { ran: { text: string; type: string } | null; sections: Section[]; showAll: boolean }` e `blankAnswers()`, em `app.search.answers`. Uma resposta que chega para outro `answers` é descartada.
- `app.added: Record<string, number>`: as obras adicionadas pelos resultados, por `source/code`. Fica fora do histórico, para que um Bookmark que termina depois de a pessoa sair também apareça na volta.

- [ ] **Step 1: Write the failing tests** em `App.test.ts`
  - `Back from a work finds the search as it was, and asks no Source again`
  - `a result that was opened is a work of the list on Back, with the focus, and one more Back leaves the search`
  - `a Source still asked when the person left is asked again on Back, and its old answer is dropped`
  - `a Bookmark that ends after the person left shows on its cover on Back`
  - `opening Settings forgets the answers, as the Sources may change there`
  - `a work deleted from its page is a result again, and the next work with its id does not take its cover`
  - `Show all is still open on Back`
- [ ] **Step 2: Implement, run everything, and add to the smoke:** abrir "Orbit of Ash" achado por "cinza", voltar e ver a mesma tela.
- [ ] **Step 3: Commit** `feat: coming back from a work keeps what the search found`
