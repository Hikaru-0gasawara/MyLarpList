# Etapa B2: busca e adição pelas Sources, plano de construção

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a pessoa acha e adiciona filme, série, anime, mangá e livro pelas Sources ao vivo, sem chave onde der. Com a chave do TMDB, do MyAnimeList ou do MDBList, ganha o que cada uma destrava. A obra adicionada guarda os códigos das Sources e as notas externas e abre sem internet.

**Architecture:** Cada Source ao vivo vira um módulo Rust em `src-tauri/src/sources/`, com as mesmas três funções: `search`, `details` e, nas que completam, `lookup`. Um motor (`sources/order.rs`) aplica a ordem de Sources de cada tipo. A primeira Source pronta responde; as seguintes, se estiverem prontas, só completam o que faltar, achando a obra por um código que já se conhece (o do IMDb, o do MyAnimeList). Como no B1, cada operação tem três passos: planejar com o banco travado, consultar sem trava numa thread própria, e gravar com o banco travado. A tela não fala com a internet. Ela pede ao Rust, recebe texto e mostra as capas que o Rust baixou para a pasta de dados.

**Tech Stack:** o do B1. Nenhuma crate e nenhum pacote npm novos.

**Spec:** [2026-12-05-mylarplist-v2-design.md](../specs/2026-12-05-mylarplist-v2-design.md), seções "Fontes e provedores" ("Tipo por tipo", a ordem de fontes, sinopse em português, notas externas, freios) e "Construção" (a lista de testes). A versão 1 continua valendo onde a v2 não muda nada: [2026-12-04-mylarplist-design.md](../specs/2026-12-04-mylarplist-design.md), "Busca" (linhas 191-195) e "Dados e segurança". Leia o [GLOSSARY](../../../GLOSSARY.md): Work, Source, External Rating, Topic. O plano anterior é o [B1](2026-12-06-stage-b1-sources.md).

## Decisões deste plano

Cabem a quem constrói. Cada uma diz o que custa se estiver errada.

- **As Sources só são consultadas no Enter**, ou no botão "Search sources". Digitar continua filtrando "In your list" na hora, sem nada sair do computador. Assim, só sai o texto que a pessoa decidiu buscar, e os freios de 1 consulta por segundo não enchem fila. Se estiver errado, troca-se o Enter por uma pausa na digitação, só na tela.
- **A primeira Source pronta responde, e as seguintes só completam.** "Pronta" quer dizer: ligada, com a chave salva quando precisa, sem chave recusada, e capaz daquele papel. Completar só preenche campo vazio e soma códigos e notas. A exceção é a sinopse em português, que substitui uma em inglês, porque esta é decisão **(você)** da spec e a ordem é decisão **(minha)**.
- **O B2 guarda só o que a página atual da obra mostra**: título, título original, ano, criador, sinopse, capa, temas e total. Guarda também os códigos das Sources e as notas externas. Fundo, logo, elenco, onde assistir e trailer chegam com a página nova (B5).
- **O título vem em inglês** quando a Source tem um. O título original fica guardado, para o ajuste "inglês ou original" da v1, que fica para o B5.
- **A capa de uma Source** é salva como `src-<id da obra>-<milissegundos>.<ext>` em `covers/`. Ela não entra na cópia de segurança nem na exportação, porque dá para baixar de novo: a v1 já diz isso, e o B4 faz o download de novo. As miniaturas da busca ficam em `<pasta de dados>/search/`, que é esvaziada a cada abertura.
- **Códigos levam o tipo quando a Source repete números entre tipos**: `tmdb` usa `movie/603` e `tv/1399`; `myanimelist` e `kitsu` usam `anime/1` e `manga/1`. Os outros usam o código puro, como `169` no TVmaze, `OL45883W` na Open Library e o UUID no MangaDex. O IMDb guarda `tt0903747`.
- **Uma obra não entra duas vezes.** Se qualquer código da obra encontrada já está na lista, nada é gravado e a obra existente abre.
- **Anime não aparece duas vezes.** Filme ou série de animação japonesa some dos resultados de filme e de série enquanto o tipo anime estiver ligado.
- **Light novel e novel não são mangá.** Saem dos resultados de mangá. Livro vem da Open Library.
- **Conteúdo adulto fica oculto** até a pessoa ligar "Show adult works in search", na aba Sources. O padrão é desligado.
- **Os gêneros das Sources viram temas só quando batem** com um tema da lista, depois de uma tabela de apelidos ("Science Fiction" vira "Sci-fi"). Os outros são descartados, para a lista da pessoa não se encher de duplicatas.
- **Uma obra adicionada pela busca começa como Planned**, e a página dela abre.
- **429 (o site pediu calma):** o cliente espera o tempo que o site pediu, se for até 10 s, e tenta uma vez mais. Se de novo vier 429, a tela diz que o site pediu calma.
- **Modo sem internet para o smoke:** com `MYLARPLIST_OFFLINE=1`, o cliente real responde "sem resposta" a tudo, sem tocar na rede. O smoke sempre roda assim.
- **As respostas gravadas**, como no B1, são de dois tipos. Para Sources sem chave, podem ser buscadas uma vez, com o User-Agent do app, e cortadas para até 3 resultados e os campos usados. Para Sources com chave, são escritas a partir da documentação oficial, nunca buscadas com chave.
- **A lista de umas 100 obras conhecidas** é um teste ao vivo marcado `#[ignore]`. Ele nunca roda na suíte normal, e ninguém o roda sem a pessoa concordar.

## Global Constraints

- Toda frase da tela em inglês, em `src/lib/strings.ts`. Nomes das Sources vêm do catálogo `src/lib/sources.ts`. Nenhum texto visível escrito dentro de um componente.
- Nomes no código seguem o GLOSSARY: Work, Media Type, Source, Catalog, Topic, External Rating. Não use provider, API ou dump em nomes.
- **Só o Rust fala com a internet**, e só envia o texto da busca, códigos de obras e o endereço de uma capa. Nunca envia nota, resenha, situação, data, nome ou e-mail da pessoa. A CSP não muda.
- Toda consulta se identifica com `MyLarpList/<versão> (+https://github.com/Hikaru-0gasawara/MyLarpList)`.
- **Nenhuma chave** em banco, ajustes, cópia de segurança, exportação, registro, texto de erro, resposta de comando, valor `Found` ou `Details`, fixture ou repositório.
- **Nenhuma trava do banco durante uma consulta.** Toda consulta roda em `tauri::async_runtime::spawn_blocking`, como `save_key` faz.
- Texto vindo de uma Source é mostrado como texto, nunca como HTML. Nenhum `{@html}`.
- **Testes nunca usam a internet nem o cofre real.** Usam `Recorded` e `MemoryVault`, e `MYLARPLIST_DATA_DIR` aponta para uma pasta temporária.
- Nenhuma dependência nova. TypeScript fixo em `^6.0.3`.
- Não copie código de Yamtrack, Floppy, Ryot, Watcharr ou MediaTracker (GPL/AGPL). Use só as ideias.
- Tudo funciona só com teclado, com foco visível e posto de propósito depois de uma mudança, e respeita `prefers-reduced-motion`. Estado nunca só por cor.
- Antes de editar tela, leia `.claude/skills/impeccable/reference/craft-floor.md`. Reuse os tokens (`--line`, `--panel`, `--raise`, `--dim`, `--accent`, `--r`, `--space`) e as partes do app (`Icon`, `Cover`, `Confirm`, `.btn`, `.field`).
- Testes de tela: `npx vitest run src`, nunca `npx vitest run` puro. Rust: `cargo test --manifest-path src-tauri/Cargo.toml`. No Git Bash, rode antes `export PATH="$HOME/.cargo/bin:$PATH"`.
- Não instale o programa. Rode-o só por `node scripts/smoke.mjs`. Uma tarefa, um commit ou mais, nunca `push`.

## Review Focus

1. **Digitar não manda nada para fora.** Só o Enter ou o botão consultam as Sources. Trocar o tipo ou o texto depois de uma busca não consulta de novo. O smoke nunca aperta Enter no campo de busca e roda com `MYLARPLIST_OFFLINE=1`. Testes nas Tasks 2 e 7.
2. **Uma Source que falha numa busca de "All"**, por falta de resposta, 429, 500 ou resposta ilegível. Os outros tipos aparecem normalmente. A seção dela diz qual Source falhou e oferece "Try again", que consulta só aquele tipo. Erro que não é de chave não muda o estado do cartão. Testes nas Tasks 6 e 7.
3. **A mesma obra adicionada duas vezes**, por clique duplo ou por outro resultado que divide um código com ela. Não pode surgir uma segunda cópia: a obra existente abre. Testes nas Tasks 1, 6 e 7.
4. **Texto estranho de uma Source**: HTML, `<script>`, entidades, sinopse enorme, ou obra sem ano, sem capa ou sem título em inglês. Tudo aparece como texto, e a obra entra com o que existe. Testes nas Tasks 3, 4 e 5.
5. **Uma chave salva recusada no meio do uso (401).** O cartão passa a "Needs attention" e a busca diz isso. A adição não grava nada, e a chave não aparece em erro, registro ou tela. Testes nas Tasks 5 e 6.

## Estrutura de arquivos

```
src-tauri/
  migrations/004.sql   (novo)   work.source, work.original_title, work.fetched_at; work_code; external_rating
  src/found.rs         (novo)   Found, Details, Rating: o que toda Source devolve
  src/net.rs                    + post_json, Unreadable, Busy, 429, modo offline, freio das capas, fetch_image
  src/covers.rs                 + capa de Source (src-…), miniaturas da busca
  src/works.rs  src/topics.rs   + create_from_source, notas na Work, gêneros → temas
  src/settings.rs               + show_adult
  src/sources.rs → src/sources/mod.rs   (movido)
  src/sources/text.rs  (novo)   HTML → texto, ano, nota no formato original
  src/sources/{tvmaze,openlibrary,kitsu,mangadex,mangaupdates,tmdb,myanimelist,mdblist}.rs  (novos)
  src/sources/order.rs (novo)   a ordem: responder, completar, juntar, gravar
  src/commands.rs  src/lib.rs   search_sources, add_from_source, search_thumb
  tests/fixtures/net/           + respostas gravadas; known-works.json
src/
  lib/api.ts  lib/types.ts  lib/strings.ts  lib/state.svelte.ts
  lib/parts/FoundCard.svelte (novo)   um resultado de Source
  lib/parts/TopBar.svelte  screens/Search.svelte  screens/WorkPage.svelte  screens/settings/SourcesTab.svelte
scripts/smoke.mjs              MYLARPLIST_OFFLINE=1, foto da busca
README.md
```

---

### Task 1: Códigos, notas externas e a obra vinda de uma Source

**Files:**
- Create: `src-tauri/migrations/004.sql`, `src-tauri/src/found.rs`
- Modify: `src-tauri/src/db.rs`, `src-tauri/src/works.rs`, `src-tauri/src/topics.rs`, `src-tauri/src/settings.rs`, `src-tauri/src/backup.rs` (só se a restauração precisar), `src-tauri/src/lib.rs`, `src/lib/types.ts`, `src/lib/test-settings.ts`, `src/lib/test-works.ts`

**Interfaces:**
- Produces, em `found.rs` (com `Serialize`, `Deserialize`, `Clone`, `Debug`, `PartialEq`):
  - `pub struct Found { pub source: String, pub code: String, pub media_type: MediaType, pub title: String, pub year: Option<i32>, pub creator: String, pub thumb: Option<String>, pub adult: bool, pub anime_like: bool }`. `thumb` é um endereço `https://` de imagem: o Rust o baixa, a tela nunca. `anime_like` marca animação japonesa vinda de filme ou série.
  - `pub struct Rating { pub origin: String, pub value: f64, pub out_of: u16, pub shown: String, pub votes: Option<u32>, pub via: Option<String> }`. `origin` diz de quem é a nota: `imdb`, `rotten_tomatoes`, `metacritic`, `letterboxd`, `myanimelist`, `kitsu`, `mangadex`, `mangaupdates`, `openlibrary`, `tmdb` ou `tvmaze`. `out_of` é 5, 10 ou 100. `shown` é o formato original, como "8.7/10", "96%", "81/100" ou "4.2/5". `via` é `Some("mdblist")` quando veio de lá.
  - `pub struct Details { pub source: String, pub code: String, pub media_type: MediaType, pub title: String, pub original_title: Option<String>, pub year: Option<i32>, pub creator: String, pub synopsis: String, pub synopsis_pt: bool, pub cover: Option<String>, pub genres: Vec<String>, pub total: Option<u32>, pub codes: Vec<(String, String)>, pub ratings: Vec<Rating> }`. `codes` traz os códigos de outras Sources, como `("imdb", "tt0903747")`.
- Produces, na migração 004:
  - `work` ganha `source TEXT` (NULL quando a obra foi feita à mão), `original_title TEXT` e `fetched_at TEXT`.
  - `work_code(work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE, source TEXT NOT NULL, code TEXT NOT NULL CHECK (trim(code) <> ''), PRIMARY KEY (work_id, source), UNIQUE (source, code))`
  - `external_rating(work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE, origin TEXT NOT NULL, value REAL NOT NULL, out_of INTEGER NOT NULL CHECK (out_of IN (5, 10, 100)), shown TEXT NOT NULL, votes INTEGER, via TEXT, fetched_on TEXT NOT NULL, PRIMARY KEY (work_id, origin))`
- Produces, em `works.rs`:
  - `pub enum Created { New(i64), Existing(i64) }`
  - `pub fn create_from_source(conn: &mut Connection, d: &Details, now: NaiveDateTime) -> Result<Created, Error>`. Se `(d.source, d.code)` ou qualquer par de `d.codes` já está em `work_code`, devolve `Existing` com o id daquela obra e não grava nada. Senão, numa transação, grava:
    - a obra como Planned, com a passagem e o evento `planned`, como `create` faz;
    - `source`, `original_title` e `fetched_at`;
    - o `total` só quando `media_type.has_progress()`;
    - os temas, por `topics::from_genres`;
    - o código próprio e os de `d.codes`, menos os de Sources que já têm um código;
    - as notas, com `fetched_on` igual ao dia de `now`.
  - `pub fn codes_in_list(conn: &Connection) -> Result<HashSet<(String, String)>, Error>`
  - `Work` ganha `source: Option<String>`, `original_title: Option<String>` e `ratings: Vec<ExternalRating>`, com `pub struct ExternalRating { pub origin: String, pub shown: String, pub via: Option<String>, pub fetched_on: NaiveDate }`, na ordem de gravação.
- Produces, em `topics.rs`: `pub fn from_genres(tx: &Transaction, genres: &[String]) -> rusqlite::Result<Vec<String>>`. Ele passa cada gênero por uma tabela de apelidos e guarda só os que batem, sem diferenciar maiúscula, com um tema da tabela `topic`. Cada um volta com a grafia guardada, sem repetição e na ordem recebida. A tabela de apelidos cobre pelo menos:
  - Science Fiction, Science-Fiction, Sci-Fi → Sci-fi
  - Action & Adventure → Action e Adventure
  - War & Politics → War e Politics
  - Sci-Fi & Fantasy → Sci-fi e Fantasy
  - Historical → History
  - Suspense → Thriller
  - Vampire → Vampires
  - Super Power, Superhero → Superheroes
  - Gourmet → Food
  - Slice of Life → Slice of life
- Produces, em `settings.rs`: `show_adult: bool`, que vale `false` quando o campo falta.

- [ ] **Step 1: Testes primeiro:**
  - `create_from_source_writes_codes_ratings_and_topics`
  - `the_same_code_again_answers_the_existing_work`: pelo código próprio e por um código de `codes`. A contagem de obras não muda.
  - `deleting_a_work_deletes_its_codes_and_ratings`
  - `genres_become_known_topics_and_unknown_ones_are_dropped`: "Science Fiction" vira "Sci-fi", "Mecha" sai, "action" vira "Action".
  - `total_is_kept_only_for_types_with_progress`: o total de um filme é descartado.
  - `a_work_made_by_hand_has_no_source_and_no_ratings`
  - `settings_without_show_adult_open_with_it_off`
  - `a_backup_from_before_migration_004_restores`, além dos testes de restauração que já existem
- [ ] **Step 2: Implemente.** A migração segue o padrão de `003.sql` em `db.rs`. A cópia de segurança já leva todas as tabelas. Confira que a exportação leva `work_code` e `external_rating` e que a restauração de uma cópia de 003 funciona. Atualize `types.ts` (`Work.source`, `Work.original_title`, `Work.ratings`, `Settings.show_adult`) e as fixtures de teste da tela.
- [ ] **Step 3: Run** `cargo test`, `npx vitest run src` e `npm run check`. Commit: `feat: works keep their Source codes and external ratings`.

### Task 2: Rede: POST, 429, modo offline, capas e miniaturas

**Files:**
- Modify: `src-tauri/src/net.rs`, `src-tauri/src/covers.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/commands.rs` (onde uma obra apagada tem os arquivos de capa apagados), `src/lib/api.ts`, `scripts/smoke.mjs`, `src-tauri/tests/fixtures/net/README.md`

**Interfaces:**
- Produces, em `net.rs`:
  - `Fetch` ganha `fn post_json(&self, url: &str, headers: &[(&str, &str)], body: &str) -> Result<Reply, NetError>`. Ele segue as regras de `get`: só `https`, o freio do site e o limite de 16 MB. Manda `Content-Type: application/json` e nunca segue redirecionamento. `Recorded` aceita entradas de POST escritas como `"POST <endereço> <corpo>"`.
  - `NetError` ganha:
    - `Unreadable`: "The site's answer could not be read. Try again later.";
    - `Busy`: "The site asked the app to slow down. Try again in a minute."
  - 429: espera `Retry-After` quando for até 10 s (2 s sem o cabeçalho) e tenta uma vez mais. Um segundo 429 vira `Busy`. A regra fica numa função testável, com a espera injetável.
  - `Web::new(version: &str, offline: bool)`. Com `offline`, toda consulta volta `NoAnswer` sem tocar na rede. `run()` passa `offline` quando `MYLARPLIST_OFFLINE` existe.
  - Freio de 5 por segundo para os sites de imagem: `image.tmdb.org`, `static.tvmaze.com`, `media.kitsu.app`, `cdn.myanimelist.net`, `uploads.mangadex.org`, `cdn.mangaupdates.com` e `covers.openlibrary.org`.
  - `pub fn image_hosts(source: &str) -> &'static [&'static str]`: os sites de imagem de cada Source, os mesmos da linha acima. Confira cada um numa resposta real ou na documentação, e acrescente o que faltar.
  - `pub fn fetch_image(f: &dyn Fetch, source: &str, url: &str) -> Result<(Vec<u8>, &'static str), NetError>`. Recusa (`Refused`) um site que não é da Source. Nunca manda cabeçalho. Aceita só PNG, JPEG ou WebP, pelos primeiros bytes (use `covers::extension`, agora `pub(crate)`). Acima de 10 MB volta `TooBig`. Devolve os bytes e a extensão.
- Produces, em `covers.rs`:
  - `pub fn save_source_cover(data_dir: &Path, work_id: i64, bytes: &[u8], ext: &str, now: NaiveDateTime) -> io::Result<String>`, com o nome `src-<id>-<milissegundos>.<ext>`, sem sobrescrever, como `import`.
  - `pub fn save_thumb(data_dir: &Path, url: &str, bytes: &[u8], ext: &str) -> io::Result<String>`, com o nome `<16 dígitos hex de um hash do endereço>.<ext>`, em `<data>/search/`.
  - `pub fn clear_thumbs(data_dir: &Path)`, chamada ao abrir. `run()` libera `<data>/search` no `asset_protocol_scope`, como faz com `covers`.
  - `is_cover_name` continua aceitando só `own-…`. Apagar uma obra apaga também o arquivo `src-…` dela.
- Produces, em `api.ts`: `thumbUrl(name: string)`, como `coverUrl`.

- [ ] **Step 1: Testes primeiro:**
  - `post_json_follows_the_same_rules_as_get`
  - `a_429_waits_and_tries_once_more_then_says_busy`
  - `offline_web_answers_no_answer_without_a_call` (o teste só monta o cliente offline, que não abre conexão)
  - `gate_lets_5_image_calls_a_second`
  - `an_image_from_a_site_the_source_does_not_use_is_refused`
  - `an_image_that_is_not_png_jpeg_or_webp_is_refused`
  - `source_covers_never_go_into_a_backup_or_an_export`
  - `thumbs_are_cleared_at_start`
  - `deleting_a_work_deletes_its_source_cover_file`
- [ ] **Step 2: Implemente.** No `smoke.mjs`, abra o programa com `MYLARPLIST_OFFLINE=1`. O README das fixtures explica as entradas de POST.
- [ ] **Step 3: Run** `cargo test`, `npx vitest run src`, `npx tauri build --no-bundle` e `node scripts/smoke.mjs`. Commit: `feat: POST, a polite 429, offline mode for the smoke, and Source covers on disk`.

### Task 3: TVmaze e Open Library

**Files:**
- Move: `src-tauri/src/sources.rs` → `src-tauri/src/sources/mod.rs` (`git mv`; nada muda dentro dele)
- Create: `src-tauri/src/sources/text.rs`, `src-tauri/src/sources/tvmaze.rs`, `src-tauri/src/sources/openlibrary.rs`, as fixtures `tvmaze-*.json` e `openlibrary-*.json`

**Interfaces:**
- Produces: toda Source ao vivo tem estas funções, com estes nomes e tipos, para o motor da Task 6 montar uma tabela:
  - `pub fn search(f: &dyn Fetch, key: Option<&str>, t: MediaType, text: &str, adult: bool) -> Result<Vec<Found>, NetError>`
  - `pub fn details(f: &dyn Fetch, key: Option<&str>, t: MediaType, code: &str) -> Result<Details, NetError>`
  - Só nas Sources que completam: `pub fn lookup(f: &dyn Fetch, key: Option<&str>, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, NetError>`. Volta `None` quando nenhum código serve.
  - Uma resposta que não é o JSON esperado volta `NetError::Unreadable`. Campo que falta vira vazio ou `None`, nunca erro. A busca devolve no máximo 20 resultados. O texto vai no endereço com codificação percentual.
- Produces, em `text.rs`:
  - `pub fn plain(html: &str) -> String`: tira as tags e o conteúdo inteiro de `<script>` e `<style>`. Troca `<br>` e `</p>` por quebra de linha. Decodifica `&amp; &lt; &gt; &quot; &#39; &nbsp;` e as entidades numéricas. Junta linhas em branco repetidas e apara as pontas.
  - `pub fn year_of(date: &str) -> Option<i32>`: lê os 4 primeiros dígitos.
  - `pub fn rating(origin: &str, value: f64, out_of: u16, votes: Option<u32>, via: Option<&str>) -> Rating`. O `shown` segue esta regra:
    - `rotten_tomatoes` e `kitsu`: porcentagem, como "96%" ou "82.5%";
    - os outros com escala 100: "81/100";
    - escalas 10 e 5: uma casa decimal, como "8.7/10" e "4.2/5".
- TVmaze (série; sem chave):
  - `search`: `GET https://api.tvmaze.com/search/shows?q=<texto>`. O código é o `id` do show, a miniatura é `image.medium` e o ano vem de `premiered`. `anime_like` vale quando `language` é "Japanese" e o `type` é "Animation" ou os `genres` têm "Anime".
  - `details`: `GET https://api.tvmaze.com/shows/<id>?embed[]=episodes&embed[]=crew`, com os colchetes codificados. Lê:
    - sinopse: `plain(summary)`;
    - capa: `image.original`;
    - total: o número de episódios;
    - criador: os nomes da equipe com tipo "Creator", separados por ", ";
    - códigos: `("imdb", externals.imdb)`;
    - nota: `rating.average`, como `tvmaze`, em 10.
  - `lookup`: pelo código `imdb`, `GET https://api.tvmaze.com/lookup/shows?imdb=<tt>`. A resposta redireciona para o show. Depois chama `details` pelo `id`.
- Open Library (livro; sem chave):
  - `search`: `GET https://openlibrary.org/search.json?q=<texto>&limit=20&fields=key,title,author_name,first_publish_year,cover_i`. O código é a `key` sem `/works/`. A miniatura é `https://covers.openlibrary.org/b/id/<cover_i>-M.jpg`. O criador são os 3 primeiros `author_name`, separados por ", ".
  - `details`: duas consultas.
    - `GET https://openlibrary.org/works/<código>.json` dá a `description`, que vem como texto ou como `{ "value": … }`, os `subjects`, que vão para gêneros, e a capa: `covers[0]` vira `-L.jpg`.
    - `GET https://openlibrary.org/search.json?q=key:/works/<código>&fields=author_name,first_publish_year,number_of_pages_median,ratings_average,ratings_count` dá autores, ano, total em páginas e a nota `openlibrary` em 5.
  - Confira numa resposta real que a forma `key:` funciona. Se não funcionar, use a busca pelo título e escolha a `key` igual.

- [ ] **Step 1: Respostas gravadas.** Busque uma vez, sem chave e com o User-Agent do app, `breaking bad` no TVmaze e `dune` na Open Library. Busque também os detalhes de um resultado de cada. Corte para até 3 resultados e os campos usados. Escreva à mão uma resposta com HTML, `<script>`, entidades, sem ano e sem imagem. Registre no README das fixtures a data e o endereço, sem chave.
- [ ] **Step 2: Testes primeiro:**
  - `plain_text_drops_tags_and_scripts_and_decodes_entities`
  - `rating_keeps_the_original_format`: 96 de 100 em `rotten_tomatoes` dá "96%", 81 de 100 em `metacritic` dá "81/100", 8.66 de 10 dá "8.7/10".
  - `tvmaze_search_reads_titles_years_and_thumbs`
  - `tvmaze_marks_japanese_animation_as_anime_like`
  - `tvmaze_details_count_episodes_name_the_creators_and_strip_html`
  - `tvmaze_lookup_finds_a_show_by_imdb_code`
  - `openlibrary_search_reads_works_and_authors`
  - `openlibrary_details_read_a_description_given_as_text_or_as_value`
  - `a_work_without_year_cover_or_synopsis_still_comes_back`
  - `a_reply_that_is_not_json_is_unreadable`
- [ ] **Step 3: Implemente.** **Step 4: Run** `cargo test`. Commit: `feat: TVmaze and Open Library search and details`.

### Task 4: Kitsu, MangaDex e MangaUpdates

**Files:**
- Create: `src-tauri/src/sources/kitsu.rs`, `src-tauri/src/sources/mangadex.rs`, `src-tauri/src/sources/mangaupdates.rs`, as fixtures de cada uma

**Interfaces:**
- Consumes: as funções e as regras de `search`/`details` da Task 3, `text.rs`, `Fetch::post_json` (Task 2).
- Kitsu (anime e mangá; sem chave). Toda consulta leva `Accept: application/vnd.api+json`.
  - `search`: `GET https://kitsu.app/api/edge/<anime|manga>?filter[text]=<texto>&page[limit]=20`. O código é `anime/<id>` ou `manga/<id>`. O título é `titles.en` quando existe, senão `canonicalTitle`. O título original é `canonicalTitle`. A miniatura é `posterImage.small`, e o ano vem de `startDate`.
  - Adulto: `nsfw` verdadeiro ou `ageRating` "R18". Um mangá de `subtype` "novel" sai.
  - `details`: `GET https://kitsu.app/api/edge/<anime|manga>/<id>?include=categories,mappings`. Lê:
    - `synopsis` e a capa `posterImage.large`;
    - total: `episodeCount` ou `chapterCount`;
    - gêneros: os títulos das `categories`;
    - códigos: dos `mappings` com `externalSite` "myanimelist/anime" ou "myanimelist/manga", como `("myanimelist", "anime/<externalId>")`;
    - nota: `averageRating`, que vem como texto, como `kitsu` em 100.
- MangaDex (mangá; sem chave):
  - `search`: `GET https://api.mangadex.org/manga?title=<texto>&limit=20&includes[]=cover_art&includes[]=author&contentRating[]=safe&contentRating[]=suggestive`. Com `adult`, acrescente `erotica` e `pornographic`.
  - O código é o UUID. O título é `title.en`, ou o primeiro `altTitles` em `en`, ou o primeiro valor de `title`. O título original é o `ja-ro`.
  - A miniatura é `https://uploads.mangadex.org/covers/<id do mangá>/<fileName>.256.jpg`. O criador são os nomes de `author`.
  - `details`: `GET https://api.mangadex.org/manga/<id>?includes[]=cover_art&includes[]=author` e `GET https://api.mangadex.org/statistics/manga/<id>`. Lê:
    - sinopse: `description` em `pt-br`, que liga `synopsis_pt`, senão em `en`;
    - gêneros: os nomes `en` das tags dos grupos "genre" e "theme";
    - total: `lastChapter`, quando é um número inteiro;
    - capa: `<fileName>.512.jpg`;
    - códigos: `links.mal` vira `("myanimelist", "manga/<n>")`, e `links.kt` vira `("kitsu", "manga/<n>")` só quando é número;
    - nota: `rating.bayesian`, como `mangadex` em 10.
- MangaUpdates (mangá; sem chave):
  - `search`: `POST https://api.mangaupdates.com/v1/series/search` com `{"search":"<texto>","perpage":20}`. O código é `series_id`, em texto. A miniatura é `image.url.thumb`.
  - Sai o `type` "Novel". É adulto quando os gêneros têm "Adult", "Hentai" ou "Smut".
  - `details`: `GET https://api.mangaupdates.com/v1/series/<id>`. Lê:
    - sinopse: `plain(description)`;
    - gêneros: `genres[].genre`;
    - criador: os nomes em `authors` de tipo "Author";
    - capa: `image.url.original`;
    - total: `latest_chapter`;
    - nota: `bayesian_rating`, como `mangaupdates` em 10.

- [ ] **Step 1: Respostas gravadas**, como na Task 3: `one piece` no Kitsu (anime e mangá), no MangaDex e no MangaUpdates, mais os detalhes de um resultado de cada. Escreva à mão um resultado adulto, uma light novel e uma obra sem título em inglês.
- [ ] **Step 2: Testes primeiro:**
  - `kitsu_search_prefers_the_english_title_and_keeps_the_original`
  - `kitsu_details_read_the_myanimelist_code_from_mappings`
  - `kitsu_sends_the_json_api_accept_header`
  - `mangadex_search_builds_the_cover_address_and_names_the_authors`
  - `mangadex_details_prefer_the_portuguese_description`
  - `mangadex_reads_mal_and_kitsu_codes_from_links`
  - `mangaupdates_search_posts_the_text`
  - `adult_works_are_dropped_unless_the_person_shows_them` (as três Sources)
  - `light_novels_are_not_manga` (Kitsu e MangaUpdates)
- [ ] **Step 3: Implemente.** **Step 4: Run** `cargo test`. Commit: `feat: Kitsu, MangaDex and MangaUpdates search and details`.

### Task 5: TMDB, MyAnimeList e MDBList, com a chave da pessoa

**Files:**
- Create: `src-tauri/src/sources/tmdb.rs`, `src-tauri/src/sources/myanimelist.rs`, `src-tauri/src/sources/mdblist.rs`, as fixtures de cada uma
- Modify: `src-tauri/src/sources/mod.rs` (`probe` passa a usar a regra de autenticação do TMDB de `tmdb.rs`)

**Interfaces:**
- Consumes: as funções da Task 3 e `text.rs`. A chave chega em `key`. Se `key` for `None`, a função volta `Refused` sem consultar.
- Produces: `pub fn tmdb_auth(key: &str) -> (Option<(String, String)>, Vec<(String, String)>)`. Ele devolve o parâmetro de endereço (`api_key`) ou o cabeçalho `Authorization: Bearer`, pela regra do B1: 32 dígitos hex vão no endereço; o resto, no cabeçalho.
- TMDB (filme e série):
  - `search`: `GET https://api.themoviedb.org/3/search/<movie|tv>?query=<texto>&include_adult=<adult>&language=en-US&page=1`. O código é `movie/<id>` ou `tv/<id>`. A miniatura é `https://image.tmdb.org/t/p/w185<poster_path>`. O ano vem de `release_date` ou `first_air_date`. `anime_like` vale quando `original_language` é "ja" e `genre_ids` tem 16.
  - `details`: `GET https://api.themoviedb.org/3/<movie|tv>/<id>?append_to_response=external_ids,translations,credits&language=en-US`. Lê:
    - sinopse: o `overview` da tradução `pt-BR`, quando não está vazio, liga `synopsis_pt`; senão, o `overview` em inglês;
    - capa: `w500` do `poster_path`;
    - criador: no filme, os diretores de `credits.crew`; na série, `created_by`;
    - total da série: `number_of_episodes`;
    - código: `("imdb", imdb_id)`;
    - nota: `vote_average`, como `tmdb` em 10, só com `vote_count` acima de 0.
  - `lookup`: pelo código `imdb`, `GET https://api.themoviedb.org/3/find/<tt>?external_source=imdb_id`. Pega o primeiro de `movie_results` ou de `tv_results`, conforme o tipo, e chama `details`.
- MyAnimeList (anime e mangá). Toda consulta leva `X-MAL-CLIENT-ID`.
  - `search`: `GET https://api.myanimelist.net/v2/<anime|manga>?q=<texto>&limit=20&nsfw=<adult>&fields=id,title,main_picture,alternative_titles,start_date,media_type,nsfw`. O código é `anime/<id>` ou `manga/<id>`. O título é `alternative_titles.en`, quando não está vazio, senão `title`, que também é o título original. A miniatura é `main_picture.medium`.
  - Adulto: `nsfw` "black". Mangá de `media_type` "light_novel" ou "novel" sai.
  - Leia na documentação o tamanho mínimo de `q`. Se o MyAnimeList recusar texto curto, devolva sem consultar a frase "MyAnimeList needs at least 3 letters to search." (em `NetError` ou no erro que o motor mostra).
  - `details`: `GET https://api.myanimelist.net/v2/<anime|manga>/<id>?fields=id,title,main_picture,alternative_titles,start_date,synopsis,mean,num_scoring_users,genres,media_type,num_episodes,studios,num_chapters,authors{first_name,last_name}`. Lê:
    - sinopse, sem a nota final "[Written by MAL Rewrite]";
    - nota: `mean`, como `myanimelist` em 10, com `num_scoring_users` como votos;
    - criador: os estúdios, ou os autores como "Nome Sobrenome";
    - total: episódios ou capítulos; 0 vira `None`.
  - `lookup`: pelo código `myanimelist` em `codes`.
- MDBList (filme e série; só completa):
  - `lookup`: pelo código `imdb`. Confira o endereço em docs.mdblist.com; o esperado é `GET https://api.mdblist.com/imdb/<movie|show>/<tt>?apikey=<chave>`.
  - Devolve um `Details` sem campos, só com `ratings`, cada uma com `via: Some("mdblist")`:
    - `imdb` em 10;
    - `rotten_tomatoes`, a crítica, em 100;
    - `metacritic` em 100;
    - `letterboxd` em 5.
  - Nota vazia ou zero sai.

- [ ] **Step 1: Respostas gravadas escritas à mão** a partir da documentação oficial de cada uma, nunca buscadas com chave. Registre isso no README das fixtures.
- [ ] **Step 2: Testes primeiro:**
  - `tmdb_uses_a_v3_key_in_the_address_and_a_v4_token_in_a_header`
  - `tmdb_marks_japanese_animation_as_anime_like`
  - `tmdb_details_prefer_the_portuguese_synopsis_when_there_is_one`
  - `tmdb_lookup_finds_a_series_by_imdb_code`
  - `mal_title_is_english_when_there_is_one`
  - `mal_synopsis_loses_the_rewrite_note`
  - `mal_drops_light_novels_from_manga`
  - `mdblist_ratings_keep_each_original_format_and_say_via_mdblist`
  - `a_keyed_source_without_a_key_calls_nothing`
  - `no_key_ever_appears_in_found_or_details`: serializa tudo o que as três devolvem e procura a chave.
  - Os testes de `probe` do B1 continuam passando.
- [ ] **Step 3: Implemente.** **Step 4: Run** `cargo test`. Commit: `feat: TMDB, MyAnimeList and MDBList with the person's key`.

### Task 6: A ordem das Sources: responder, completar e gravar

**Files:**
- Create: `src-tauri/src/sources/order.rs`
- Modify: `src-tauri/src/sources/mod.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`, `src/lib/api.ts`, `src/lib/types.ts`

**Interfaces:**
- Consumes: as funções das Tasks 3, 4 e 5; `create_from_source`, `codes_in_list` e `set_cover` (Task 1); `fetch_image`, `save_source_cover` e `save_thumb` (Task 2); `count_call` e o registro de estado do B1.
- Produces, em `order.rs`:
  - Papéis: respondem `tmdb`, `tvmaze`, `myanimelist`, `kitsu`, `mangadex`, `mangaupdates` e `openlibrary`. Completam `tmdb`, `tvmaze`, `myanimelist` e `mdblist`. `imdb` e `manami` são Catalogs, ficam para o B3 e são pulados.
  - Pronta: ligada, com a chave salva quando pede chave, sem `auth_failed`, e capaz do papel.
  - Busca, em três passos:
    - `plan_search(conn, vault, settings, t, today) -> Result<Option<Asked>, SourceError>`: a primeira Source pronta que responde, na ordem do tipo. Conta a consulta.
    - `run_search(fetch, &Asked, t, text, adult) -> Result<Vec<Found>, NetError>`
    - `finish_search(conn, &Asked, result, anime_on, now) -> Result<Vec<Found>, SourceError>`. Tira o que já está na lista (por `codes_in_list`). Tira `anime_like` enquanto anime está ligado. Com 401 ou 403, grava `auth_failed` e devolve "<Nome> refused the saved key. Check it in Settings › Sources."
  - Adição, em três passos:
    - `plan_add(conn, vault, settings, t, source, code, today) -> Result<AddPlan, SourceError>`: a Source do resultado e as Sources prontas que completam, depois dela na ordem. Se a do resultado não está mais pronta, recusa com uma frase. Conta todas as consultas.
    - `run_add(fetch, &AddPlan) -> Fetched`: busca os `details` da Source do resultado. Depois chama o `lookup` de cada Source que completa, com os códigos juntados até ali. Por fim busca a capa do resultado juntado.
    - `finish_add(conn, data_dir, &AddPlan, Fetched, now) -> Result<Added, SourceError>`: registra chave recusada, junta tudo, chama `create_from_source`, salva a capa como `src-…` e devolve `Added`.
  - `pub fn merge(base: Details, more: Details) -> Details`: preenche só o vazio. A sinopse com `synopsis_pt` troca uma sem. O código próprio de `more` (`more.source`, `more.code`) e os de `more.codes` entram, quando aquela Source ainda não tem código. As notas de uma `origin` nova entram. `source` e `code` de `base` nunca mudam.
  - `#[derive(Serialize)] pub struct Added { pub id: i64, pub existing: bool, pub missed: Vec<String> }`. `missed` são as Sources que completariam mas não responderam.
  - Uma Source que completa e falha não impede a adição. Se a Source do resultado falha, a adição falha com a frase dela e nada é gravado. Uma capa ruim deixa a obra sem capa.
- Produces, comandos `async` (a consulta em `spawn_blocking`; a trava só em `plan_*` e `finish_*`):
  - `search_sources(media_type, text) -> SearchReply { source: Option<String>, found: Vec<Found> }`. `source: None` quer dizer que nenhuma Source do tipo está pronta. Texto em branco é recusado.
  - `add_from_source(media_type, source, code) -> Added`
  - `search_thumb(source, url) -> String`: o nome do arquivo em `<data>/search/`. Um endereço já baixado não é buscado de novo.
- Produces, em `api.ts` e `types.ts`: `searchSources`, `addFromSource`, `searchThumb`, e os tipos `Found`, `SearchReply` e `Added`.

- [ ] **Step 1: Testes primeiro** (`Recorded`, `MemoryVault` e banco temporário):
  - `the_first_ready_source_answers_the_search`: na série, o TVmaze responde. Com o TVmaze desligado e a chave do TMDB salva, responde o TMDB.
  - `off_keyless_or_refused_sources_are_skipped`
  - `no_ready_source_answers_none`: filme sem chave do TMDB.
  - `the_sources_after_the_answer_only_fill_what_is_missing`: o título do TVmaze fica. A sinopse em português do TMDB troca a inglesa. As notas do MDBList entram com "via mdblist".
  - `a_completing_source_that_fails_is_named_in_missed_and_the_work_is_added`
  - `the_answer_failing_fails_the_add_and_writes_nothing`
  - `works_already_in_the_list_are_not_found_again`
  - `japanese_animation_is_left_out_of_series_while_anime_is_on`, e volta com anime desligado
  - `a_refused_key_during_search_marks_the_source_as_needing_attention`
  - `adding_twice_answers_the_same_work`
  - `the_cover_is_saved_as_a_source_cover_and_a_bad_image_leaves_none`
  - `mdblist_completions_count_toward_its_daily_cap`
  - `a_thumb_from_a_site_the_source_does_not_use_is_refused`
- [ ] **Step 2: Implemente.** Revise que nenhuma trava do banco fica aberta durante `run_*` e que a chave lida do cofre não vai para nenhum valor devolvido.
- [ ] **Step 3: Run** `cargo test`, `npx vitest run src` e `npm run check`. Commit: `feat: search answers from the first ready Source, and the next ones fill the gaps`.

### Task 7: A busca na tela

**Files:**
- Create: `src/lib/parts/FoundCard.svelte`
- Modify: `src/screens/Search.svelte` (+ teste), `src/lib/parts/TopBar.svelte` (+ teste), `src/lib/state.svelte.ts`, `src/lib/strings.ts`, `scripts/smoke.mjs`

**Interfaces:**
- Consumes: `searchSources`, `addFromSource`, `searchThumb`, `thumbUrl` (Tasks 2 e 6); `sourcesState` e o catálogo `src/lib/sources.ts` (nomes das Sources e tipos que cada uma serve); `inOrder`, `openAdded`, `notify`, `say` e `refreshWorks`; `Cover.svelte` para a capa desenhada.

- [ ] **Step 1: Comportamento.**
  - "In your list" continua igual, na hora.
  - Abaixo dele, a parte "Add to your list". Enquanto o texto não foi buscado, ela mostra a dica "Press Enter to search your Sources too." e o botão "Search sources".
  - O Enter no campo, ou o botão, busca o texto atual. Com um tipo escolhido, busca esse tipo. Com "All", busca cada tipo ligado que alguma Source serve.
  - Faz uma chamada por tipo, todas ao mesmo tempo. Cada tipo tem uma seção com o nome do tipo e da Source que respondeu. A seção mostra um destes estados:
    - buscando, com `aria-busy`;
    - os resultados;
    - "Nothing found on <Source>.";
    - a frase do erro com "Try again", que busca de novo só aquele tipo;
    - "No Source for <tipo> is ready." com o botão "Open Sources", que leva a Settings › Sources.
  - Mudar o texto ou o tipo depois de uma busca não busca de novo: a parte volta à dica. Respostas de uma busca antiga são ignoradas, por um contador de geração.
  - O foco fica no campo depois do Enter. Cada seção anuncia, numa região `aria-live` educada, quantos resultados vieram.
  - "Add by hand" continua no fim.
- [ ] **Step 2: `FoundCard.svelte`.**
  - Mostra a capa, o título, o ano e o criador, quando há.
  - A capa usa `Cover` desenhada até `searchThumb` responder, só para os cartões que aparecem na tela. Depois usa `thumbUrl`. Se a miniatura falhar, a capa desenhada fica.
  - O botão "Add" tem `aria-label` "Add <título> (<ano>)" e fica desabilitado enquanto a adição corre.
  - A adição passa por `inOrder(() => api.addFromSource(…))`, depois `refreshWorks`. Em seguida abre a obra, com `openAdded`, se a pessoa ainda está na busca; senão, `notify`.
  - Se a obra já existe, abre a existente e avisa "<título> is already in your list."
  - Se `missed` não está vazio, avisa "Added. <Sources> did not answer, so some details are missing."
- [ ] **Step 3: Smoke.** Confira cada uso de `enter(...)` em `scripts/smoke.mjs`: nenhum pode cair no campo de busca. Acrescente um passo que digita na busca e fotografa a dica, sem apertar Enter.
- [ ] **Step 4: Testes primeiro** (com `../lib/api` falso):
  - `typing_alone_asks_no_source`
  - `enter_asks_each_turned_on_type_with_a_source_once`
  - `a_failing_source_shows_its_sentence_and_try_again_asks_only_that_type`
  - `no_ready_source_offers_to_open_sources`
  - `changing_the_text_after_a_search_shows_the_hint_not_the_old_results`
  - `answers_for_an_older_search_are_ignored`
  - `add_opens_the_new_work`
  - `an_existing_work_opens_with_a_notice`
  - `missed_sources_are_named_in_the_notice`
- [ ] **Step 5:** Uma crítica rápida da tela com a skill `impeccable`, com foto no tema escuro e no claro. **Run** `npx vitest run src`, `npm run check`, `npx tauri build --no-bundle` e `node scripts/smoke.mjs`. Commit: `feat: search the Sources with Enter and add what they find`.

### Task 8: Notas na página da obra, o ajuste de conteúdo adulto, as 100 obras e o README

**Files:**
- Create: `src-tauri/tests/fixtures/known-works.json`
- Modify: `src/screens/WorkPage.svelte` (+ teste), `src/screens/settings/SourcesTab.svelte` (+ teste), `src/lib/strings.ts`, `src-tauri/src/sources/order.rs` (o teste ao vivo), `README.md`, `scripts/smoke.mjs`

- [ ] **Step 1: Página da obra** (provisória; o B5 a redesenha).
  - Quando `work.ratings` não está vazio, uma linha "External ratings" mostra cada nota assim: nome da origem e `shown`, mais "via MDBList" quando `via` é `mdblist`.
  - Nomes das origens, em `strings.ts`: IMDb, Rotten Tomatoes, Metacritic, Letterboxd, MyAnimeList, Kitsu, MangaDex, MangaUpdates, Open Library, TMDB, TVmaze.
  - Quando `work.source` existe, uma linha discreta diz "Data from <Source>".
- [ ] **Step 2: Aba Sources.** No topo, um interruptor "Show adult works in search", ligado a `show_adult`, com a frase "Off by default. Applies to TMDB, MyAnimeList, Kitsu, MangaDex and MangaUpdates."
- [ ] **Step 3: As umas 100 obras conhecidas.**
  - `known-works.json` tem 20 obras por tipo (filme, série, anime, mangá e livro), cada uma com `{ "type", "title", "year" }`.
  - A lista mistura obras de vários países, títulos com acento ou fora do inglês, continuações e obras de mesmo nome em tipos diferentes.
  - O teste `#[ignore] known_works_are_found_live` usa `Web` e só Sources sem chave: TVmaze, Kitsu, MangaDex e Open Library. O TMDB entra só se a pessoa puser `MYLARPLIST_TMDB_KEY` no próprio terminal.
  - Para cada obra, busca a primeira Source sem chave do tipo. A obra conta como achada quando um resultado tem o mesmo título (sem diferenciar maiúscula nem acento) e o ano com até 1 de diferença, entre os 5 primeiros.
  - O teste imprime as que faltaram e falha se faltarem mais de 10%.
  - Um teste comum, `known_works_list_is_well_formed`, confere: de 95 a 110 obras, pelo menos 15 por tipo, nenhuma repetida.
- [ ] **Step 4: README.** Atualize "What Stage B adds":
  - o texto da busca sai só no Enter;
  - na adição, saem os códigos da obra e o endereço da capa;
  - o conteúdo adulto fica oculto por padrão;
  - como rodar a checagem ao vivo das 100 obras, e que ela usa a internet.
- [ ] **Step 5: Testes primeiro:**
  - `external_ratings_show_in_their_own_format_with_via`
  - `a_work_made_by_hand_shows_no_ratings_and_no_source_line`
  - `the_adult_switch_saves_show_adult`
  - `known_works_list_is_well_formed`
- [ ] **Step 6: Run** `cargo test`, `npx vitest run src`, `npm run check`, `npx tauri build --no-bundle` e `node scripts/smoke.mjs`. Commit: `feat: external ratings on the work page, the adult switch, and 100 known works to check live`.
