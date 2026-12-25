# Etapa B4: sincronizar e checagem ao abrir, plano de construção

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** uma obra que veio de uma Source ganha o botão "Sync", que busca de novo os dados dela e diz o que mudou. Ao abrir, o app confere em segundo plano as obras que a pessoa acompanha, no ritmo de 1, 3, 7 ou 30 dias, sem nunca mexer no que a pessoa registrou.

**Architecture:**
- O sincronizar reaproveita o caminho da adição (`sources/order.rs`): planejar com a lista travada, perguntar sem trava e gravar com a lista travada. A diferença está na gravação, que atualiza a obra que já existe em vez de criar uma.
- Um módulo novo, `src-tauri/src/sync.rs`, guarda a regra do que muda e a frase. Outro, `src-tauri/src/check.rs`, guarda a regra de quando conferir, as listas do que mudou (TVmaze e TMDB) e a thread da checagem ao abrir.
- As Sources passam a dizer em que situação de lançamento a obra está (`Release`) e qual é o último episódio exibido ou o último capítulo disponível (`latest`).

**Tech Stack:** a do B3. Nenhum pacote novo.

**Spec:** [2026-12-05-mylarplist-v2-design.md](../specs/2026-12-05-mylarplist-v2-design.md). Valem estas partes:
- "Manter em dia" (a checagem ao abrir);
- "Sincronizar";
- "Progress": o total provisório;
- "Dados": a data de cada informação vinda de fonte e os prazos de guarda.

Leia o [GLOSSARY](../../../GLOSSARY.md). Os planos anteriores são o [B2](2026-12-06-stage-b2-search-and-add.md) e o [B3](2026-12-07-stage-b3-catalogs.md). A Task 1 fecha o resíduo N1 do B3 (`.superpowers/sdd/2026-12-07-stage-b3-catalogs/final-rereview.md`).

## Formatos lidos

Tirados da documentação pública de cada Source. Nenhuma chamada ao vivo foi feita, e as fixtures são escritas à mão no formato descrito.

- **TVmaze:**
  - `GET /shows/<id>?embed[]=episodes&embed[]=crew&embed[]=previousepisode` (o B2 já usa os dois primeiros). `status` pode ser "Running", "Ended", "To Be Determined" ou "In Development". `_embedded.previousepisode.id` é o último episódio exibido.
  - `GET /updates/shows?since=day|week|month` responde um objeto `{ "<id da série>": <segundos desde 1970> }`.
- **TMDB:**
  - Filme: `status` pode ser "Rumored", "Planned", "In Production", "Post Production", "Released" ou "Canceled".
  - Série: `status` pode ser "Returning Series", "Planned", "In Production", "Pilot", "Ended" ou "Canceled". Vêm também `last_episode_to_air {season_number, episode_number}` e `seasons[] {season_number, episode_count}`.
  - `GET /tv/changes?start_date=AAAA-MM-DD&end_date=AAAA-MM-DD&page=N` e `/movie/changes` respondem `{results: [{id}], page, total_pages}`. A janela é de 14 dias no máximo.
- **MyAnimeList:** o `status` de anime é `finished_airing`, `currently_airing` ou `not_yet_aired`. O de mangá é `finished`, `currently_publishing`, `not_yet_published`, `on_hiatus` ou `discontinued`. O campo tem de ser pedido em `fields`.
- **Kitsu:** `attributes.status` é `current`, `finished`, `tba`, `unreleased` ou `upcoming`.
- **MangaDex:**
  - `attributes.status` é `ongoing`, `completed`, `hiatus` ou `cancelled`.
  - `GET /manga/<id>/aggregate` responde `{volumes: {<v>: {chapters: {<c>: {chapter: "<c>"}}}}}`.
- **MangaUpdates:** `GET /series/<id>` traz `latest_chapter` (número) e `completed` (verdadeiro ou falso).
- **Não verificado:**
  - todos os campos acima, ao vivo;
  - se o `/updates/shows` do TVmaze cobre mudança de episódio (o plano supõe que sim);
  - quantas páginas o `/tv/changes` tem num dia.

## Decisões deste plano

Cabem a quem constrói. Cada uma diz o que custa se estiver errada.

- **O que o Sync atualiza.**
  - **Sempre:** `release`, `latest` (com a Source e a data), as notas externas (cada origem é trocada pela nova, com `fetched_on` de hoje) e `fetched_at`.
  - **O total:** muda quando a Source dá um, exceto se ficasse abaixo do progresso da pessoa; nesse caso o total antigo fica. O total do MyAnimeList só vale para obra terminada, e quem garante isso é o adaptador.
  - **Os códigos:** entram os de Sources que a obra ainda não tem. Um código que outra obra já usa é pulado, sem erro.
  - **A capa:** só quando falta, ou seja, a obra não tem capa, ou tem um `src-…` cujo arquivo sumiu (depois de restaurar uma cópia). Uma capa `own-…` nunca é trocada.
  - **Título, título original, ano, criador e sinopse:** só são preenchidos quando estão vazios. Assim uma correção feita pela pessoa nunca se perde. Custo se estiver errado: uma correção de título feita na Source não chega.
  - **Nunca mexe** em nota, resenha, situação, progresso, datas, temas, tags e coleções, como a spec manda.
- **Quais obras a checagem ao abrir confere:** as que têm Source, menos as Dropped. Custo: uma obra largada que ganha temporada nova não aparece em "New for you".
- **De quanto em quanto tempo** (`check::days`):

  | Situação | Dias |
  |---|---|
  | `Ended`, e todo jogo de tabuleiro | 30 |
  | `Upcoming`, de qualquer tipo | 3 |
  | Série, anime, mangá e podcast `Running`, ou sem situação conhecida | 1 |
  | Livro, quadrinho, música e audiolivro | 7 |
  | Filme, jogo e vídeo `Running` ou sem situação | 30 |

  Obra sem situação conhecida é tratada como em andamento quando é série, anime ou mangá, para a primeira checagem vir logo. Custo: uma rodada maior na primeira abertura depois do B4.
- **As listas do que mudou** valem por obra, não por rodada:
  - Uma obra da TVmaze ou do TMDB que está no prazo e cuja última checagem cabe na janela da lista só é buscada se estiver na lista. Se não estiver, ela ganha `checked_at` de hoje sem nenhuma chamada.
  - A janela da TVmaze é `day` (1 dia), `week` (7) ou `month` (30): a menor que cobre a checagem mais antiga entre essas obras.
  - No TMDB, `start_date` é a checagem mais antiga, até 14 dias. O app pede a primeira página. Se `total_pages` for maior ou igual ao número de obras do TMDB no prazo, ele larga a lista e confere cada obra, porque sai mais barato.
  - Obra checada há mais tempo do que a janela cobre é conferida.
- **Prazo de guarda do TMDB:** uma obra com dado do TMDB (Source `tmdb`, código `tmdb` ou nota de origem `tmdb`) cujo `fetched_at` passou de **150 dias** é buscada, com ou sem lista.
- **Os catálogos não dizem a situação de lançamento.** O esquema do catálogo não muda no B4. Uma obra que veio de um catálogo ganha a situação pelas Sources ao vivo que completam a obra. Custo: uma obra do IMDb sem TMDB nem TVmaze prontos fica sem situação e é conferida no ritmo de "sem situação".
- **"New for you" é gravado agora e mostrado na etapa D.** Isso acontece quando uma obra que a pessoa terminou volta de `Ended` para `Running` ou `Upcoming`, ou quando o total dela cresce. Uma linha entra na tabela `news`. Custo: uma tabela que ninguém lê até a D.
- **A checagem ao abrir** roda numa thread própria, uma obra por vez, da mais atrasada para a menos atrasada. Cada obra passa pelos mesmos três passos do Sync.
  - Ela não roda com o ajuste desligado nem com `MYLARPLIST_OFFLINE`.
  - A falha de uma obra não para as outras.
  - Uma chave recusada marca a Source, como na adição. "Sem resposta" não grava nada.
  - O ritmo por site já vem do `Gate` de `net.rs`.
- **Um segundo Sync da mesma obra em menos de 10 segundos é ignorado.** O comando responde `None`, e a tela mantém a frase anterior.
- **O botão "Sync" fica na página atual da obra**, a provisória do B2, perto de "Data from <Source>". O B5 redesenha a página.
- **A frase do Sync.** As partes, nesta ordem e ligadas por "; ":
  - "{n} new episodes", ou "1 new episode", quando o `latest` de uma série ou anime cresce;
  - "{n} new chapters, latest is {latest}", ou "1 new chapter, latest is {latest}", quando o `latest` de um mangá cresce. Os números levam separador de milhar ("1,131"). Um `latest` que não é número inteiro dá "New chapters, latest is 12.5";
  - "Status: {situação}" quando `release` muda. A situação é:
    - "not out yet" para `Upcoming`;
    - "airing" para `Running` de série e anime, e "publishing" para os outros;
    - "finished airing" para `Ended` de série e anime, e "finished" para os outros;
  - "Now {n} in total" quando o total muda sem episódio novo;
  - sem nenhuma parte: "Nothing new".

  A primeira letra da frase é maiúscula.

## Global Constraints

- Tudo é local. Só saem do computador o texto da busca, códigos de obra e o endereço de uma capa ou miniatura, sempre pelo Rust e só para Sources ligadas. A checagem ao abrir manda só códigos. As listas do que mudou não levam nada da pessoa.
- Uma Source desligada não recebe chamada nenhuma. Uma Source com chave e sem chave salva também não.
- Os testes nunca usam a internet nem dados reais. `MYLARPLIST_DATA_DIR` aponta para uma pasta temporária, e o cofre real do Windows nunca é tocado. As respostas são gravadas à mão (`net::Recorded`).
- Nunca se roda nada com `--ignored`. O smoke roda com `MYLARPLIST_OFFLINE=1` e nunca baixa nada.
- O texto da tela fica em inglês, com palavras simples. As palavras de domínio vêm do GLOSSARY (Work, Source, Catalog, External Rating). Nunca "provider"; "shelf", não.
- O repositório é público: nada de chave nem de caminho pessoal.
- O código dos concorrentes (AGPL/GPL) não é copiado; só as ideias.
- Os comandos: `cargo test --manifest-path src-tauri/Cargo.toml`, `npx vitest run src` (nunca `npx vitest run` puro), `npm run check`, `npx tauri build --no-bundle` e `node scripts/smoke.mjs`.

## Review Focus

1. **A Source da obra foi desligada ou perdeu a chave.** O Sync diz isso numa frase e não chama nada. A checagem ao abrir pula a obra em silêncio. → testes `sync_of_a_work_whose_source_is_off_calls_nothing_and_says_so` (Task 5) e `the_check_skips_works_whose_source_is_not_ready` (Task 7).
2. **A Source manda um total menor que o progresso da pessoa.** O total antigo fica e nada falha. → `a_total_below_the_progress_is_not_taken` (Task 5).
3. **Um código que outra obra já tem.** É pulado; o resto do Sync grava. → `a_code_another_work_owns_is_skipped` (Task 5).
4. **A obra é apagada enquanto a checagem pergunta às Sources.** A gravação não faz nada e não dá erro. → `a_work_deleted_during_the_check_is_left_alone` (Task 5).
5. **Depois de restaurar uma cópia, a obra aponta para um `src-…` que não existe.** O próximo Sync baixa a capa de novo. Uma `own-…` nunca é trocada. → `a_missing_source_cover_comes_back_and_an_own_cover_stays` (Task 5).

---

### Task 1: Todo arquivo de um Catalog pode ser apagado pelo cartão

**Files:**
- Modify: `src-tauri/src/catalog/mod.rs` (`CatalogState`, `state`), `src/lib/types.ts`, `src/screens/settings/CatalogSection.svelte` (+ teste), `src/lib/strings.ts`, `src-tauri/src/commands.rs` (frase do `off_thread`)

**Interfaces:**
- Produces: `CatalogState.on_disk: bool`. É verdadeiro quando existe `<id>.db`, ou qualquer arquivo do Catalog em `downloads` (um pedaço, uma etiqueta ou um arquivo terminado), seja qual for a escolha do elenco ou a idade.

- [ ] **Step 1: Testes primeiro.**
  - Rust: `on_disk_sees_an_old_schema_db_an_expired_download_and_cast_leftovers`. O teste cria três situações numa pasta temporária: um `.db` de outra versão, um arquivo terminado com mais de 30 dias e um arquivo de elenco com `imdb_cast` desligado. Nas três, `on_disk` é verdadeiro e `installed` é `None`.
  - TS (`CatalogSection.test.ts`): `delete_shows_for_any_file_on_disk`. Com `installed: null, partial_bytes: 0, problem: null, on_disk: true` e sem tarefa, aparece Delete.
  - TS: `the_delete_confirm_of_a_catalog_never_installed_does_not_mention_search`.
- [ ] **Step 2: Rode e veja falhar.**
- [ ] **Step 3: Implemente.**
  - O Delete aparece com `installed || on_disk || problem` e sem tarefa.
  - O texto do Confirm sem Catalog instalado é "This removes what was downloaded for the {name} Catalog." O texto de hoje continua para um Catalog instalado.
  - O pânico no `off_thread` passa a dizer "Something went wrong. Try again." em vez de "The Catalogs could not be read.".
- [ ] **Step 4: Rode** `cargo test`, `npx vitest run src` e `npm run check`. Commit: `fix: every file of a Catalog can be deleted from its card`.

### Task 2: A situação de lançamento e o último episódio ou capítulo ficam guardados

**Files:**
- Create: `src-tauri/migrations/005.sql`
- Modify: `src-tauri/src/db.rs` (`MIGRATIONS`), `src-tauri/src/found.rs`, `src-tauri/src/works.rs` (`create_from_source`, `Work`, `WorkCard`), `src-tauri/src/sources/order.rs` (`merge`), todos os adaptadores e `catalog/find.rs` (os campos novos), `src/lib/types.ts`, `src/lib/test-*.ts` (as obras de teste)

**Interfaces:**
- Produces:
  - Em `found.rs`: `pub enum Release { Upcoming, Running, Ended }`, com serde em snake_case.
  - `Details.release: Option<Release>` e `Details.latest: Option<String>`.
  - Em `Work` e `WorkCard`: `release: Option<Release>` e `latest: Option<String>`.
  - Em TS: `type Release = "upcoming" | "running" | "ended"`, e os mesmos campos em `Work` e `WorkCard`.
  - A migração 005:
    ```sql
    ALTER TABLE work ADD COLUMN release TEXT CHECK (release IN ('upcoming','running','ended'));
    ALTER TABLE work ADD COLUMN latest TEXT CHECK (latest IS NULL OR trim(latest) <> '');
    ALTER TABLE work ADD COLUMN latest_from TEXT;
    ALTER TABLE work ADD COLUMN latest_on TEXT;
    ALTER TABLE work ADD COLUMN checked_at TEXT;
    CREATE TABLE news (id INTEGER PRIMARY KEY, work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE, said TEXT NOT NULL CHECK (trim(said) <> ''), found_on TEXT NOT NULL);
    ```
  - `merge`: `release = base.release.or(more.release)`, e `latest` igual. `latest_from` é a Source que deu o `latest`.

- [ ] **Step 1: Testes primeiro.**
  - `create_from_source_keeps_release_latest_and_when` grava `release`, `latest`, `latest_from`, `latest_on` (hoje) e `checked_at` (agora).
  - `merge_keeps_the_base_release_and_takes_latest_from_whoever_has_it`.
  - `a_v1_backup_still_restores_and_news_rides_in_the_backup`: o teste de restauração da versão 1 continua verde, e uma linha de `news` sai e volta numa cópia.
- [ ] **Step 2: Rode e veja falhar.**
- [ ] **Step 3: Implemente.** Por enquanto, todo adaptador e o `find::details` respondem `release: None` e `latest: None`; as Tasks 3 e 4 preenchem. A cópia de segurança já copia toda tabela, então `news` entra sem código novo.
- [ ] **Step 4: Rode** `cargo test`, `npx vitest run src` e `npm run check`. Commit: `feat: works keep their release state and the latest episode or chapter`.

### Task 3: TVmaze e TMDB dizem a situação e o último episódio exibido

**Files:**
- Modify: `src-tauri/src/sources/tvmaze.rs`, `src-tauri/src/sources/tmdb.rs`, as fixtures deles em `src-tauri/tests/fixtures/`

**Interfaces:**
- Consumes: `Release` e `Details.latest` (Task 2).
- Produces: `latest` de série é o número de episódios já exibidos, em texto ("62").

- [ ] **Step 1: Testes primeiro**, com as fixtures mudadas à mão:
  - `tvmaze_reads_the_status_and_counts_aired_episodes_to_the_previous_one`:
    - "Running" dá `Running`, "Ended" dá `Ended`, "To Be Determined" dá `Running` e "In Development" dá `Upcoming`.
    - `latest` é a posição do `previousepisode` na lista de episódios, mais 1.
    - Sem `previousepisode`, `latest` é `None`.
  - `tmdb_tv_reads_the_status_and_sums_aired_episodes`:
    - `latest` é a soma de `episode_count` das temporadas de 1 até a anterior à de `last_episode_to_air`, mais `episode_number`. A temporada 0 nunca conta.
    - "Returning Series" dá `Running`. "Ended" e "Canceled" dão `Ended`.
    - "Planned", "In Production" e "Pilot" dão `Upcoming` sem `last_episode_to_air`, e `Running` com ele.
  - `tmdb_movie_reads_released_as_ended_and_the_rest_as_upcoming`: "Released" e "Canceled" dão `Ended`; o resto dá `Upcoming`. `latest` é `None`.
- [ ] **Step 2: Rode e veja falhar.**
- [ ] **Step 3: Implemente.** O endereço de detalhe da TVmaze ganha `&embed%5B%5D=previousepisode`. Atualize as URLs gravadas dos testes do B2.
- [ ] **Step 4: Rode** `cargo test`. Commit: `feat: TVmaze and TMDB say whether a work is out and how many episodes aired`.

### Task 4: MyAnimeList, Kitsu, MangaDex e MangaUpdates dizem a situação e o último capítulo

**Files:**
- Modify: `src-tauri/src/sources/{myanimelist,kitsu,mangadex,mangaupdates}.rs`, as fixtures deles

**Interfaces:**
- Consumes: `Release` e `Details.latest` (Task 2).
- Produces: `latest` de mangá é o último capítulo disponível, em texto, como a Source escreve ("1131", "12.5"). Só o MangaDex e o MangaUpdates dão o `latest` de mangá.

- [ ] **Step 1: Testes primeiro.**
  - `myanimelist_reads_status_and_gives_a_total_only_when_finished`:
    - Anime: `currently_airing` dá `Running` sem total, mesmo com `num_episodes` 24. `finished_airing` dá `Ended` com o total. `not_yet_aired` dá `Upcoming`.
    - Mangá: `on_hiatus` dá `Running`; `discontinued` e `finished` dão `Ended`.
    - O `FIELDS` pede `status`.
  - `kitsu_reads_status`: `current` dá `Running`; `finished` dá `Ended`; `tba`, `unreleased` e `upcoming` dão `Upcoming`.
  - `mangadex_reads_status_and_the_highest_chapter_of_the_aggregate`:
    - `ongoing` e `hiatus` dão `Running`; `completed` e `cancelled` dão `Ended`.
    - Com capítulos "12", "12.5" e "100", `latest` é "100". O maior é o maior número; texto que não é número fica de fora.
    - Um aggregate que falha deixa `latest` `None` e não derruba o detalhe.
  - `mangaupdates_latest_chapter_is_latest_and_total_only_when_completed`: `latest_chapter` 1131 com `completed: false` dá `latest` "1131", `Running` e total `None`. Com `completed: true`, dá `Ended` e total 1131.
- [ ] **Step 2: Rode e veja falhar.**
- [ ] **Step 3: Implemente.** O detalhe do MangaDex faz uma chamada a mais: `{API}/manga/{id}/aggregate`.
- [ ] **Step 4: Rode** `cargo test`. Commit: `feat: anime and manga Sources say whether a work is out and the latest chapter`.

### Task 5: O motor do Sync

**Files:**
- Create: `src-tauri/src/sync.rs`
- Modify: `src-tauri/src/sources/order.rs` (a parte comum de `plan_add`), `src-tauri/src/works.rs` (a gravação), `src-tauri/src/lib.rs` (`mod sync`)

**Interfaces:**
- Consumes: `plan_add`, `run_add`, `Fetched`, `failure`, `merge` e `fetch_image` (B2/B3); `Release` e `latest` (Task 2).
- Produces:
  - `pub struct SyncPlan { pub work_id: i64, pub plan: AddPlan, pub need_cover: bool }`. `need_cover` segue a regra de "faltando" das Decisões.
  - `pub fn plan_sync(conn: &Connection, vault: &dyn Vault, settings: &Settings, catalogs: &Catalogs, data_dir: &Path, work_id: i64, today: NaiveDate) -> Result<SyncPlan, SyncError>`. Lê `work.source` e o código daquela Source em `work_code`. Monta o plano com a mesma parte comum da adição, sem a volta antecipada de "já está na lista". O Catalog entra como base quando está baixado ou quando a Source só existe como Catalog.
  - `pub fn run_sync(f: &dyn Fetch, catalogs: &Catalogs, p: &SyncPlan) -> Fetched` chama o mesmo `run_fetch(f, catalogs, plan, cover: bool)` que o `run_add` passa a usar com `true`. Aqui ele recebe `p.need_cover`.
  - `pub fn finish_sync(conn: &mut Connection, data_dir: &Path, p: &SyncPlan, fetched: Fetched, now: NaiveDateTime) -> Result<Synced, SyncError>`. Lê o "antes" da obra com a trava, na hora de gravar.
  - `Asked` ganha `pub(crate) fn key(&self) -> Option<&str>`, para a Task 7 pedir a lista do TMDB. A chave nunca sai do crate.
  - `pub struct Synced { pub said: String, pub changed: bool }`
  - `pub fn sentence(t: MediaType, before: &Snapshot, after: &Snapshot) -> String`, onde `Snapshot { release, latest, total }`.
  - `SyncError` dá as frases:
    - "This work was made by hand, so it has nothing to sync.";
    - "{Source} is off. Turn it on in Settings › Sources to sync this work.";
    - "{Source} needs its key. Add it in Settings › Sources.";
    - "This work is not in your list any more." (`SyncError::Gone`, que a checagem ao abrir ignora em silêncio);
    - e as de `SourceError` para falhas de rede.

- [ ] **Step 1: Testes primeiro**, com `Recorded` e uma lista temporária:
  - `sync_refreshes_release_latest_total_ratings_and_fetched_at_and_never_the_persons_fields`. Antes há nota, resenha, situação, progresso, temas, tags e coleção. Depois do Sync, nada disso mudou.
  - `sync_fills_empty_text_fields_and_keeps_filled_ones`.
  - `a_total_below_the_progress_is_not_taken`.
  - `a_code_another_work_owns_is_skipped`.
  - `a_work_deleted_during_the_check_is_left_alone`: a obra é apagada entre o `run_sync` e o `finish_sync`. A resposta é `Err(SyncError::Gone)`, e nada é gravado: nem capa, nem código, nem nota.
  - `a_missing_source_cover_comes_back_and_an_own_cover_stays`.
  - `sync_of_a_work_whose_source_is_off_calls_nothing_and_says_so`, e o mesmo para uma Source sem chave e para uma obra feita à mão.
  - `the_sentence_names_each_change`. Todos os exemplos das Decisões, entre eles "2 new chapters, latest is 1,131", "Status: finished airing", "3 new episodes; Status: finished airing", "New chapters, latest is 12.5", "Now 24 in total" e "Nothing new".
  - `a_finished_work_that_comes_back_or_grows_writes_news`: uma situação `finished` com `Ended` → `Running` grava uma linha em `news`; o mesmo vale para total 10 → 12. Uma situação `in_progress` não grava nada.
- [ ] **Step 2: Rode e veja falhar.**
- [ ] **Step 3: Implemente.**
  - Extraia de `plan_add` a parte que monta base e completantes, `fn plan_fetch(…) -> Result<AddPlan, SourceError>`. `plan_add` a chama depois de olhar `work_code`. Os testes do B2 e do B3 continuam verdes sem mudança.
  - A gravação:
    - faz tudo numa transação;
    - troca as notas externas por origem;
    - faz `INSERT OR IGNORE` dos códigos;
    - grava `fetched_at` e `checked_at` como agora.
- [ ] **Step 4: Rode** `cargo test`. Commit: `feat: Sync fetches a work again and says what changed, never touching what the person recorded`.

### Task 6: O botão Sync e o total provisório na Progress

**Files:**
- Modify: `src-tauri/src/commands.rs` (`sync_work`), `src-tauri/src/lib.rs` (registro e `AppState.synced`), `src/lib/api.ts`, `src/screens/WorkPage.svelte` (+ teste), `src/lib/progress.ts` (+ teste), `src/screens/Progress.svelte`, `src/lib/strings.ts`

**Interfaces:**
- Consumes: `plan_sync`, `run_sync` e `finish_sync` (Task 5).
- Produces:
  - `#[tauri::command] async fn sync_work(id: i64) -> Result<Option<String>, String>`. `None` quer dizer que foi ignorado por estar dentro dos 10 segundos.
  - `AppState.synced: Mutex<HashMap<i64, Instant>>`.
  - `api.syncWork(id): Promise<string | null>`.

- [ ] **Step 1: Testes primeiro.**
  - Rust: `a_second_sync_within_ten_seconds_is_ignored`. Use a regra pura `fn too_soon(last: Option<Instant>, now: Instant) -> bool`, testada em 9,9 s e 10 s.
  - TS (`WorkPage.test.ts`):
    - `the_sync_button_shows_only_for_a_work_from_a_source`;
    - `sync_says_the_sentence_politely_and_reloads_the_work`;
    - `the_button_is_disabled_while_syncing_and_keeps_focus`;
    - `a_refused_sync_shows_its_sentence`.
  - TS (`progress.test.ts`):
    - `latest_is_a_provisional_total_marked_so_far`: sem total e com `latest` "1131", a linha diz "12 of 1,131 so far";
    - `a_non_integer_latest_uses_its_whole_part`: "12.5" dá 12;
    - `a_real_total_wins_over_latest`.
- [ ] **Step 2: Rode e veja falhar.**
- [ ] **Step 3: Implemente.**
  - O comando planeja com a lista travada, pergunta em `spawn_blocking` sem trava e grava com a trava, como `add_from_source`.
  - O botão "Sync" fica ao lado de "Data from {Source}". Enquanto roda, diz "Syncing…". A frase vai numa região `role="status"`.
  - Na Progress, a frase "so far" é `t.progress.ofSoFar(done, latest)`.
- [ ] **Step 4: Rode** `cargo test`, `npx vitest run src`, `npm run check`, `npx tauri build --no-bundle` e `node scripts/smoke.mjs`. Commit: `feat: a Sync button on the work page, and Progress uses the latest chapter as a total so far`.

### Task 7: A checagem ao abrir

**Files:**
- Create: `src-tauri/src/check.rs`
- Modify: `src-tauri/src/sources/tvmaze.rs` (`updates`), `src-tauri/src/sources/tmdb.rs` (`changes`), `src-tauri/src/settings.rs` (`check_at_open`), `src-tauri/src/lib.rs` (a thread na abertura), `src-tauri/src/commands.rs`, `src/lib/types.ts`, `src/lib/test-settings.ts`, `src/screens/settings/SourcesTab.svelte` (+ teste), `src/lib/strings.ts`, `scripts/smoke.mjs`, `README.md`

**Interfaces:**
- Consumes: `plan_sync`, `run_sync` e `finish_sync` (Task 5); `ready` (B2).
- Produces:
  - `pub fn days(t: MediaType, release: Option<Release>) -> i64`, a tabela das Decisões.
  - `pub struct Due { pub work_id: i64, pub source: String, pub code: String, pub checked_at: Option<NaiveDateTime>, pub keep_by: bool }`. `keep_by` vale quando o prazo de guarda do TMDB venceu.
  - `pub fn due(conn: &Connection, now: NaiveDateTime) -> Result<Vec<Due>, rusqlite::Error>`, em ordem: a mais atrasada primeiro; nunca checada antes de tudo.
  - `pub fn tvmaze::updates(f: &dyn Fetch, since: &str) -> Result<HashSet<String>, NetError>`.
  - `pub fn tmdb::changes(f: &dyn Fetch, key: Option<&str>, kind: &str, from: NaiveDate, to: NaiveDate, page: u32) -> Result<(HashSet<String>, u32), NetError>`, que responde os códigos e o `total_pages`.
  - `pub struct Lists { pub tvmaze: Option<(HashSet<String>, i64)>, pub tmdb: Option<(HashSet<String>, NaiveDate)> }`. Cada lista vem com o que ela cobre: os dias da janela da TVmaze, e a `start_date` do TMDB. `None` quer dizer que não houve lista; aí as obras daquela Source são buscadas.
  - `pub fn to_fetch(due: &[Due], lists: &Lists, now: NaiveDateTime) -> (Vec<i64>, Vec<i64>)`, que responde o que buscar e o que só ganha `checked_at`.
  - `pub fn check_all(conn: &Mutex<Connection>, f: &dyn Fetch, vault: &dyn Vault, catalogs: &Catalogs, data_dir: &Path, now: NaiveDateTime) -> Result<(), String>`. É o corpo da checagem, testável sem o Tauri.
  - `pub fn run_at_open(app: tauri::AppHandle)` abre a thread, que usa `app.state::<AppState>()` e chama `check_all`. É chamado em `lib.rs`, depois de `refresh_at_open`, só quando `check_at_open` está ligado e `MYLARPLIST_OFFLINE` não existe.
  - `Settings.check_at_open: bool`, padrão `true`.

- [ ] **Step 1: Testes primeiro.**
  - `days_follow_the_table`: um caso por linha da tabela, mais série sem situação (1) e filme sem situação (30).
  - `due_skips_dropped_and_hand_made_works_and_orders_the_most_late_first`.
  - `tmdb_data_older_than_150_days_is_due_even_when_the_list_says_nothing_changed`: 149 dias não vence, 150 vence.
  - `the_tvmaze_list_decides_only_inside_its_window`: uma obra checada há 2 dias com janela `week` fora da lista só ganha `checked_at`; checada há 40 dias, é buscada.
  - `the_tmdb_list_is_dropped_when_it_costs_more_pages_than_works`: `total_pages` 3 com 2 obras confere as 2 sem pedir a página 2.
  - `tvmaze_updates_and_tmdb_changes_read_their_codes`, com fixtures.
  - `the_check_skips_works_whose_source_is_not_ready`: Source desligada, ou Source com chave sem chave, não recebe chamada nenhuma (`Recorded` sem entradas).
  - `the_check_does_not_run_offline_or_when_turned_off`.
  - `one_failed_work_does_not_stop_the_check`.
  - TS: `the_check_at_open_switch_saves_the_setting`, em `SourcesTab.test.ts`, com o texto "Check for news when the app opens" e a dica "Works from a Source are checked in the background: shows and manga airing now every day, finished works every month."
- [ ] **Step 2: Rode e veja falhar.**
- [ ] **Step 3: Implemente.**
  - A thread pega `due` com a lista travada. Ela pergunta as listas sem trava, para cada Source pronta que tem lista e alguma obra no prazo. Depois, para cada obra a buscar: `plan_sync` com trava, `run_sync` sem trava e `finish_sync` com trava.
  - As obras puladas ganham `checked_at` numa transação só.
  - A capa que falta vem junto, como no Sync.
- [ ] **Step 4: Smoke.** O smoke confere que nenhum `checked_at` mudou e que nenhuma linha entrou em `news`. Sem rede, a checagem não roda.
- [ ] **Step 5: README.** Em "What Stage B adds", uma subseção "Sync and the check at open" diz:
  - o botão Sync e o que ele nunca muda;
  - o ritmo de 1, 3, 7 e 30 dias e o ajuste que desliga a checagem;
  - que a checagem manda só os códigos das obras para as Sources ligadas, e as listas do que mudou da TVmaze e do TMDB, que não levam nada da pessoa.

  Atualize também "What leaves your computer from stage B on".
- [ ] **Step 6: Rode** `cargo test`, `npx vitest run src`, `npm run check`, `npx tauri build --no-bundle` e `node scripts/smoke.mjs`. Commit: `feat: works from a Source are checked in the background when the app opens`.
