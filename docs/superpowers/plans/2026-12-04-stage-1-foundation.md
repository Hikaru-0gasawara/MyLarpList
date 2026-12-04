# Etapa 1: base do MyLarpList, plano de construção

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** um programa de Windows que abre, guarda obras cadastradas à mão, dá nota em cinco formatos com faixas, filtra a biblioteca e faz cópia de segurança sozinho.

**Architecture:** Tauri 2. O Rust guarda tudo em um arquivo SQLite, valida e decide regras de situação, data e cópia. A tela em Svelte pede e envia dados por comandos do Tauri, nunca pela rede. Ler e escrever a nota no formato escolhido, achar a faixa e filtrar a lista são funções puras em TypeScript, porque acontecem a cada tecla.

**Tech Stack:** Rust estável (mínimo 1.92), tauri 2.13, rusqlite 0.43 (`bundled`), chrono 0.4, zip 9, Svelte 5, TypeScript 6, Vite 8, Vitest 5.

**Spec:** [2026-12-04-mylarplist-design.md](../specs/2026-12-04-mylarplist-design.md). Leia também [GLOSSARY.md](../../../GLOSSARY.md) e abra o [protótipo](../../mockups/2026-12-04-prototype.html).

## As cinco etapas

O projeto é grande demais para um plano só. Cada etapa tem o seu, escrito quando a anterior termina, e cada uma entrega um programa que já dá para usar.

1. **Base** (este plano).
2. Busca nas fontes, capas, notas externas e comparação com o público.
3. Temporadas, episódios, volumes, grade, +1, Home e Journal.
4. Sugestões e avisos.
5. Estatísticas, novidades e o restante dos ajustes.

A etapa 2 herda duas obrigações daqui: guardar as chaves das fontes em uma tabela que `backup::write_zip` ignora, e testar a restauração de uma cópia da versão 1 do banco.

Na etapa 1, o app abre na biblioteca, porque a Home depende do +1. O menu mostra só o que funciona: biblioteca por tipo e Settings. A busca no topo acha na lista e oferece "Add by hand"; a parte das fontes entra na etapa 2.

## Global Constraints

- Toda frase da tela em inglês, e todas em `src/lib/strings.ts`. Nenhum texto visível escrito dentro de um componente.
- Nomes no código seguem o GLOSSARY: Work, Media Type, Part, Topic, Pass, Status, Score, Score Format, Tier, Review. Não use item, rating, tag ou shelf.
- A nota é um inteiro de 0 a 100 ou nada. Trocar o formato nunca altera uma nota gravada.
- A tela não acessa a internet. CSP: `default-src 'self'; img-src 'self' asset: http://asset.localhost data:; style-src 'self' 'unsafe-inline'; connect-src ipc: http://ipc.localhost`.
- Nenhum uso de `{@html}`.
- Nenhuma dependência além das citadas neste plano.
- TypeScript fixo em `^6.0.3`: o `svelte-check` 4.7.9 não aceita o 7.
- Datas são dias locais, gravados como `YYYY-MM-DD`. Toda função que depende de "hoje" recebe `now: NaiveDateTime`.
- Aparência: copie as variáveis de cor, a letra e os tamanhos do CSS do protótipo. Cor de faixa só em nota, e nunca sem o número ou o nome. O resto usa `--accent`.
- Tudo funciona só com teclado, com foco visível, e respeita `prefers-reduced-motion`.
- Nunca use os dados reais da pessoa em teste: `MYLARPLIST_DATA_DIR` aponta para uma pasta temporária.
- Não copie código de Yamtrack, Floppy, Ryot ou Watcharr (GPL/AGPL). Este repositório é MIT.

## Review Focus

1. **Banco corrompido ou salvo por versão mais nova do app.** O app não cria um banco novo por cima nem altera o arquivo. Mostra o que houve e onde ele está. Teste na Task 2.
2. **Pasta de cópia sumiu** (pendrive fora, pasta apagada). O app abre normalmente e avisa que a cópia falhou. Teste na Task 5.
3. **Restaurar um arquivo errado**: zip cortado, zip de outro programa, JSON com tabela desconhecida. Nada muda na lista. Teste na Task 5.
4. **Fechar a janela logo depois de escrever a resenha.** O texto já foi salvo meio segundo após a última tecla. Teste na Task 9.
5. **Títulos com aspas, acento, japonês, emoji ou `<b>`.** Aparecem como digitados, e a busca por "pokemon" acha "Pokémon". Testes nas Tasks 2 e 8.

## Estrutura de arquivos

```
package.json  vite.config.ts  svelte.config.js  tsconfig.json  index.html
scripts/smoke.mjs            abre o programa pronto e confere por fora
src/
  main.ts  App.svelte  app.css
  lib/strings.ts             todas as frases
  lib/types.ts  lib/api.ts   tipos e chamadas ao Rust
  lib/score.ts  lib/tier.ts  lib/library.ts     funções puras
  lib/state.svelte.ts        lista, ajustes e tela atual
  lib/parts/                 Plate, Stub, ScoreInput, Cover, Poster, TopicPicker, Icon, TopBar, SideMenu
  screens/                   Library, Search, WorkPage, Settings, Problem
src-tauri/
  Cargo.toml  build.rs  tauri.conf.json  capabilities/default.json  icons/
  migrations/001.sql
  src/main.rs  src/lib.rs    abertura do programa
  src/db.rs                  conexão e estrutura do banco
  src/works.rs               obras, situações, passadas, notas, temas
  src/topics.rs              lista inicial de temas
  src/settings.rs            ajustes e faixas
  src/backup.rs              cópia, exportar, restaurar
  src/covers.rs              capas escolhidas de arquivo
  src/commands.rs            ponte fina entre tela e módulos
```

Testes de Rust ficam no próprio módulo (`#[cfg(test)] mod tests`). Testes de TypeScript ficam ao lado do arquivo (`score.test.ts`).

Comandos, sempre da raiz do repositório:

- Rust: `cargo test --manifest-path src-tauri/Cargo.toml`
- Tela: `npx vitest run` e `npm run check`

---

### Task 1: programa vazio que abre

**Files:**
- Create: `package.json`, `vite.config.ts`, `svelte.config.js`, `tsconfig.json`, `index.html`, `src/main.ts`, `src/App.svelte`, `src/app.css`, `src/lib/strings.ts`, `scripts/smoke.mjs`
- Create: `src-tauri/Cargo.toml`, `build.rs`, `tauri.conf.json`, `capabilities/default.json`, `src/main.rs`, `src/lib.rs`, `icons/icon.svg` e os ícones gerados
- Modify: `.gitignore`, `README.md`

**Interfaces:**
- Produces: scripts npm `dev`, `build`, `check`, `test`, `tauri`; crate `mylarplist` com biblioteca `mylarplist_lib` e `pub fn run()`; `t` em `strings.ts`; `node scripts/smoke.mjs`, que sai com 0 se tudo passar.

- [ ] **Step 1: criar o projeto à mão**, sem `create-tauri-app`, com estes valores:
  - Dependência npm: `@tauri-apps/api@^2.13`. De desenvolvimento: `@tauri-apps/cli@^2.13`, `svelte@^5.60`, `@sveltejs/vite-plugin-svelte@^7.3`, `vite@^8.4`, `typescript@^6.0.3`, `svelte-check@^4.7`, `vitest@^5.1`, `jsdom@^31`, `@testing-library/svelte@^5.4`.
  - Vitest: ambiente `jsdom` e o plugin `svelteTesting()` de `@testing-library/svelte/vite`.
  - `npm run check` roda `svelte-check --fail-on-warnings`. Assim, avisos de acessibilidade do Svelte reprovam.
  - Crates: `tauri` 2.13 com `protocol-asset`; `tauri-plugin-dialog` 2.9; `tauri-plugin-single-instance` 2.5; `rusqlite` 0.43 com `bundled`; `chrono` 0.4 com `serde`; `serde`; `serde_json`; `thiserror` 2; `zip` 9 só com `deflate`. De teste: `tempfile` 3. De build: `tauri-build` 2.8.
  - `tauri.conf.json`: `productName` "MyLarpList", `version` "0.1.0", `identifier` "dev.mylarplist.desktop", porta 1420, janela 1280×800 (mínimo 480×500), a CSP acima com `dangerousDisableAssetCspModification: ["style-src"]` (sem isso, o Tauri troca o `'unsafe-inline'` por um código e os estilos das faixas somem no programa pronto), `assetProtocol.enable: true` com `scope: []` (a pasta é liberada em tempo de execução na Task 6), `bundle.targets: ["nsis"]`.
  - `capabilities/default.json`: só `core:default`.
  - `.gitignore`: some `node_modules/`, `dist/`, `src-tauri/target/`, `src-tauri/gen/`.
- [ ] **Step 2: ícone.** Desenhe `icon.svg` (512×512): um bilhete com picote e canhoto em `#a9efff`, fundo `#15171c`. Rode `npx tauri icon src-tauri/icons/icon.svg`. Esperado: `icon.ico` criado. Apague as pastas `android` e `ios` geradas.
- [ ] **Step 3: tela mínima.** `App.svelte` mostra `<h1>{t.appName}</h1>` (`"MyLarpList"`). `app.css` recebe as variáveis `:root` e `[data-theme=light]` do protótipo e as regras globais (foco, botão, campo).
- [ ] **Step 4: escrever `scripts/smoke.mjs`**, sem bibliotecas. Ele cria uma pasta temporária, abre `src-tauri/target/release/mylarplist.exe` com `MYLARPLIST_DATA_DIR` nessa pasta e `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333`, espera até 15 s por `http://127.0.0.1:9333/json`, conecta pelo `WebSocket` do Node e expõe `evaluate(js)`. Primeira verificação: `document.querySelector('h1').textContent === 'MyLarpList'`. Fecha o processo e apaga a pasta sempre, mesmo quando falha.
- [ ] **Step 5: gerar e conferir.** `npm install && npm run check && npx tauri build --no-bundle && node scripts/smoke.mjs`. Esperado: `smoke: ok` e saída 0.
- [ ] **Step 6: README** em inglês: o que é, o que precisa estar instalado (Node, Rust, VS Build Tools), como rodar (`npm run tauri dev`), testar e gerar o instalador.
- [ ] **Step 7: commit** `feat: empty desktop app that opens`. Inclua `package-lock.json` e `Cargo.lock`.

---

### Task 2: banco e obras

**Files:**
- Create: `src-tauri/migrations/001.sql`, `src-tauri/src/db.rs`, `src-tauri/src/works.rs`, `src-tauri/src/topics.rs`

**Interfaces:**
- Produces, em `db.rs`:
  - `pub const FILE: &str = "mylarplist.db"`
  - `pub fn open(data_dir: &Path) -> Result<Connection, OpenError>`: cria a pasta, conecta, liga `foreign_keys` e WAL, aplica as migrações que faltam.
  - `pub fn migrate(conn: &mut Connection, to: usize) -> rusqlite::Result<()>`, `pub fn version(&Connection) -> rusqlite::Result<usize>`, `pub const LATEST: usize`
  - `enum OpenError { Damaged(String), Newer { found: usize }, Io(..), Sql(..) }`
- Produces, em `works.rs` (tudo `Serialize`/`Deserialize`, enums em `snake_case`):
  - `enum MediaType { Movie, Series, Anime, Manga, Book }`, `enum Status { Planned, InProgress, Finished, Dropped }`
  - `struct NewWork { media_type, title: String, year: Option<i32>, creator: String, synopsis: String, topics: Vec<String>, status: Status, finished_on: Option<NaiveDate> }`
  - `struct WorkEdit { title, year, creator, synopsis, topics }`, com os mesmos tipos
  - `struct Pass { id: i64, started_on: Option<NaiveDate>, finished_on: Option<NaiveDate> }`
  - `struct Work { id: i64, media_type, title, year, creator, synopsis, cover: Option<String>, status, score: Option<u8>, review: String, topics: Vec<String>, passes: Vec<Pass>, added_on: NaiveDate }`
  - `struct WorkCard { id, media_type, title, year, creator, cover, status, score, topics, changed_at: String }`
  - `pub fn create(&mut Connection, &NewWork, now) -> Result<i64, Error>`, `get(&Connection, id) -> Result<Work, Error>`, `list(&Connection) -> Result<Vec<WorkCard>, Error>`, `edit(&mut Connection, id, &WorkEdit, now) -> Result<(), Error>`, `delete(&mut Connection, id) -> Result<(), Error>`, `all_topics(&Connection) -> Result<Vec<String>, Error>`
  - `enum Error { EmptyTitle, BadYear, NotFound, DatesReversed, BadScore, Sql(..) }`

Estrutura (`001.sql`):

```sql
CREATE TABLE work (
  id INTEGER PRIMARY KEY,
  media_type TEXT NOT NULL CHECK (media_type IN ('movie','series','anime','manga','book')),
  title TEXT NOT NULL CHECK (trim(title) <> ''),
  year INTEGER CHECK (year BETWEEN 1 AND 9999),
  creator TEXT NOT NULL DEFAULT '',
  synopsis TEXT NOT NULL DEFAULT '',
  cover TEXT,
  status TEXT NOT NULL CHECK (status IN ('planned','in_progress','finished','dropped')),
  score INTEGER CHECK (score BETWEEN 0 AND 100),
  review TEXT NOT NULL DEFAULT '',
  added_on TEXT NOT NULL,
  changed_at TEXT NOT NULL
);
CREATE TABLE topic (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE COLLATE NOCASE);
CREATE TABLE work_topic (
  work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  topic_id INTEGER NOT NULL REFERENCES topic(id),
  position INTEGER NOT NULL,
  PRIMARY KEY (work_id, topic_id)
);
CREATE TABLE pass (
  id INTEGER PRIMARY KEY,
  work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  started_on TEXT,
  finished_on TEXT,
  finished_time TEXT -- HH:MM do momento em que a pessoa marcou; vazio se a data foi escolhida à mão
);
-- O Journal só aparece na etapa 3, mas o histórico começa agora.
CREATE TABLE event (
  id INTEGER PRIMARY KEY,
  work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('planned','dropped','scored')),
  on_date TEXT NOT NULL,
  score INTEGER CHECK (score BETWEEN 0 AND 100),
  UNIQUE (work_id, kind, on_date)
);
CREATE TABLE settings (id INTEGER PRIMARY KEY CHECK (id = 1), json TEXT NOT NULL);
```

Temas iniciais (`pub const STARTER: &[&str]`), inseridos por `open` só quando o arquivo acabou de ser criado. `migrate` não os insere, para que restaurar uma cópia não misture temas: Action, Adventure, Comedy, Drama, Fantasy, Horror, Mystery, Romance, Sci-fi, Thriller, Crime, History, War, Western, Musical, Documentary, Family, Sports, Slice of life, Supernatural, Psychological, Dark comedy, Dark fantasy, Satire, Body horror, Cosmic horror, Gothic, Dystopia, Post-apocalyptic, Cyberpunk, Space, Time travel, Alternate history, Artificial intelligence, Superheroes, Martial arts, Samurai, Vikings, Pirates, Magic, Mythology, Vampires, Zombies, Ghosts, Monsters, Detective, Heist, Spies, Serial killer, Politics, Society, Philosophy, Religion, Survival, Revenge, Grief, Friendship, Coming of age, School, Work, Music, Food, Biography, True crime.

- [ ] **Step 1: escrever os testes de `db.rs`**

```rust
fn creates_and_reopens()      // open(dir), version == LATEST, fecha, open(dir) de novo funciona
fn damaged_file_is_kept()     // grava b"not a database" em FILE; open => Err(Damaged); bytes do arquivo iguais aos de antes
fn newer_file_is_kept()       // PRAGMA user_version = 999; open => Err(Newer { found: 999 }); user_version continua 999
```

- [ ] **Step 2: escrever os testes de `works.rs`**

```rust
fn keeps_text_exactly() // cria com título `O'Brien <b>"進撃" 🎬`; get e list devolvem igual
fn trims_title_and_rejects_empty() // "  Dune " => "Dune"; "   " => Err(EmptyTitle)
fn year_is_optional_and_checked()  // None => ok; Some(0) e Some(10000) => Err(BadYear)
fn topics_keep_order_and_merge_case() // ["Grief","horror","Horror","  "] => ["Grief","Horror"], e a grafia do banco vence
fn new_topic_is_created()   // ["Moral decay"] passa a constar em all_topics()
fn finished_without_date_stays_blank() // status Finished, finished_on None => passes == [Pass { finished_on: None, .. }]
fn delete_removes_everything() // depois de delete: 0 linhas em work, pass, event e work_topic daquela obra; a segunda obra continua
fn missing_work_is_not_found() // get, edit e delete de id 999 => Err(NotFound)
fn planned_work_records_event() // create com Planned => 1 evento 'planned' na data de now; com Finished => nenhum
```

- [ ] **Step 3: rodar e ver falhar.** `cargo test --manifest-path src-tauri/Cargo.toml`. Esperado: erro de compilação por função inexistente.
- [ ] **Step 4: implementar.** Migrações em `const MIGRATIONS: &[&str] = &[include_str!("../migrations/001.sql")]`, uma transação por versão, controladas por `PRAGMA user_version`. Toda obra nasce com uma passada. `create`, `edit` e `delete` usam uma transação cada. `list` devolve do mais recente para o mais antigo por `changed_at` e busca os temas em uma consulta só, não uma por obra.
- [ ] **Step 5: rodar e ver passar.** Mesmo comando. Esperado: todos `ok`.
- [ ] **Step 6: commit** `feat: store works in a local database`.

---

### Task 3: situação, datas, nota e resenha

**Files:**
- Modify: `src-tauri/src/works.rs`

**Interfaces:**
- Consumes: tipos e erros da Task 2.
- Produces: `set_status(&mut Connection, id, Status, now)`, `set_pass_dates(&mut Connection, pass_id, Option<NaiveDate>, Option<NaiveDate>, now)`, `start_again(&mut Connection, id, now)`, `set_score(&mut Connection, id, Option<u8>, now)`, `set_review(&mut Connection, id, &str, now)`, todas `-> Result<(), Error>` e todas atualizando `changed_at`.

- [ ] **Step 1: escrever os testes**

```rust
fn starting_sets_today()      // Planned -> InProgress: started_on == now.date(); se já havia data, ela fica
fn finishing_sets_today()     // InProgress -> Finished: finished_on == now.date(); se já havia data, ela fica
fn finishing_now_keeps_the_time() // InProgress -> Finished às 22:40: finished_time == "22:40"; mudar finished_on com set_pass_dates para outro dia: finished_time NULL; para o mesmo dia: continua
fn leaving_finished_keeps_dates() // Finished -> Dropped: started_on e finished_on iguais; score e review também
fn reversed_dates_are_refused()   // started 2026-05-02, finished 2026-05-01 => Err(DatesReversed), nada muda
fn again_opens_a_new_pass()   // start_again em Finished: status InProgress, 2 passes, a nova com started_on hoje e finished_on None; score e review iguais
fn score_limits()             // Some(0) e Some(100) ok; Some(101) => Err(BadScore); None apaga
fn score_does_not_need_finished() // Planned com score 90: status continua Planned
fn same_day_score_is_one_event()  // 80 e depois 90 no mesmo dia: 1 evento 'scored' com 90; no dia seguinte 95: 2 eventos
fn removing_score_same_day_removes_event() // 80 e None no mesmo dia: 0 eventos; None em outro dia: o evento antigo fica
fn dropping_records_event()   // -> Dropped cria evento 'dropped'; repetir no mesmo dia não duplica
fn review_keeps_line_breaks() // "a\n\nb <i>" volta igual
```

- [ ] **Step 2: rodar e ver falhar.** `cargo test --manifest-path src-tauri/Cargo.toml works`
- [ ] **Step 3: implementar.** Situação e datas sempre se referem à passada mais nova, a de maior `id`.
- [ ] **Step 4: rodar e ver passar.**
- [ ] **Step 5: commit** `feat: status, dates, score and review rules`.

---

### Task 4: ajustes e faixas

**Files:**
- Create: `src-tauri/src/settings.rs`

**Interfaces:**
- Produces:
  - `enum ScoreFormat { Ten, Hundred, Percent, Letters, Stars }`, `enum Theme { System, Dark, Light }`
  - `struct Tier { key: String, name: String, min: u8, color: String }`
  - `struct Settings { score_format, theme, tiers: Vec<Tier>, joke_tier: bool, backup_folder: Option<PathBuf> }` com `#[serde(default)]` e `Default`
  - `pub fn load(&Connection) -> Result<Settings, SettingsError>`, `pub fn save(&Connection, &Settings) -> Result<(), SettingsError>`
  - `enum SettingsError { TierOrder, TierName, TierColor, TierKeys, Sql(..) }`

Valores iniciais: `Ten`, `System`, `joke_tier: true`, sem pasta, e as faixas nesta ordem (chave, nome, mínimo, cor):

| key | name | min | color |
|---|---|---|---|
| `cinema` | Absolute Cinema | 100 | `#a9efff` |
| `peak` | Peak Fiction | 97 | `#2273b5` |
| `awesome` | Awesome | 90 | `#1d7a45` |
| `great` | Great | 80 | `#55b56f` |
| `good` | Good | 70 | `#e3bf3f` |
| `average` | Average | 60 | `#e08a3c` |
| `six_seven` | Six Seven | 67 | `#ff6bb0` |
| `bad` | Bad | 40 | `#c23b2b` |
| `garbage` | Garbage | 1 | `#7a3d9e` |
| `juice` | Pure Dumpster Juice | 0 | `#48450f` |

- [ ] **Step 1: escrever os testes**

```rust
fn defaults_when_empty()       // banco novo: load == Settings::default()
fn round_trip()                // salva Letters + Dark + tier renomeada; load devolve igual
fn unknown_and_missing_fields() // json {"theme":"dark","future":1} carrega com Dark e o resto padrão
fn broken_json_falls_back()    // json "{{" => Settings::default(), sem erro: ajuste quebrado não impede abrir a lista
fn tier_order_is_checked()     // great.min = 90 (igual a awesome) => TierOrder; awesome.min = 100 => TierOrder
fn fixed_cuts_cannot_move()    // six_seven.min != 67 ou juice.min != 0 => TierOrder
fn tier_name_and_color()       // nome "  " ou com 41 letras => TierName; cor "red" ou "#12" => TierColor
fn tier_keys_are_fixed()       // faltando uma, repetida ou fora de ordem => TierKeys
```

- [ ] **Step 2: rodar e ver falhar.** `cargo test --manifest-path src-tauri/Cargo.toml settings`
- [ ] **Step 3: implementar.** Sem contar `six_seven`, os mínimos são estritamente decrescentes. Um JSON que carrega, mas traz faixas inválidas, volta só as faixas ao padrão.
- [ ] **Step 4: rodar e ver passar.**
- [ ] **Step 5: commit** `feat: settings and editable tiers`.

---

### Task 5: cópia, exportar e restaurar

**Files:**
- Create: `src-tauri/src/backup.rs`
- Modify: `src-tauri/src/db.rs`

**Interfaces:**
- Consumes: `db::migrate`, `db::version`, `db::LATEST`, `db::open`.
- Produces:
  - `pub fn write_zip(conn: &Connection, data_dir: &Path, dest: &Path) -> Result<(), BackupError>`
  - `pub fn daily(conn: &Connection, data_dir: &Path, folder: &Path, now: NaiveDateTime) -> Result<Option<PathBuf>, BackupError>` (`None` quando a de hoje já existe)
  - `pub fn restore(conn: &mut Connection, data_dir: &Path, zip: &Path, now: NaiveDateTime) -> Result<(), BackupError>`
  - `enum BackupError { FolderMissing(PathBuf), NotABackup, NewerApp { found: usize }, Io(..), Zip(..), Json(..), Sql(..) }`
  - `db::open` passa a gravar `backups/before-update-v<versão antiga>-<AAAA-MM-DD>.zip` antes de migrar um banco existente. O corpo passa para `pub(crate) fn open_with(data_dir: &Path, migrations: &[&str])`, para o teste usar uma segunda migração. `open` a chama com `MIGRATIONS`.

Um formato só serve para cópia e exportação: um zip com `mylarplist.json` e as capas próprias em `covers/own-*`.

```json
{ "app": "MyLarpList", "schema": 1, "tables": { "work": [ { "id": 1, "title": "Dune" } ] } }
```

- [ ] **Step 1: escrever os testes**

```rust
fn round_trip_keeps_everything() // 2 obras com temas, 2 passes (uma com finished_time), eventos, ajustes e 1 capa own-*; restaura em outra pasta; toda linha de toda tabela igual e bytes da capa iguais
fn restore_replaces_and_saves_first() // lista atual A, zip com B: depois só B; existe backups/before-restore-*.zip que, restaurado, devolve A
fn bad_files_change_nothing() // arquivo de texto, zip cortado ao meio, zip sem mylarplist.json, "app" diferente, tabela "x", coluna "x" em work, score 500 => Err, e a lista atual fica idêntica
fn newer_backup_is_refused()  // schema 999 => Err(NewerApp { found: 999 })
fn odd_cover_names_are_ignored() // entradas "covers/../../evil.png" e "covers/own-1.exe" não são gravadas em lugar nenhum
fn daily_once_per_day()       // 1ª chamada Some(mylarplist-2026-12-04.zip); 2ª no mesmo dia None
fn keeps_ten_daily_copies()   // 12 dias seguidos: sobram as 10 mais novas; before-restore-*.zip e foto.zip na mesma pasta ficam
fn missing_folder_is_an_error() // pasta inexistente => Err(FolderMissing); ela não é criada
fn update_saves_a_copy_first() // db::open_with(dir, &[m1]) com 1 obra; depois open_with(dir, &[m1, "CREATE TABLE extra (id INTEGER)"]): existe backups/before-update-v1-*.zip, e restaurado em outra pasta traz a obra
fn half_written_copy_never_appears() // a escrita usa nome .part e renomeia no fim: após sucesso não existe *.part
```

- [ ] **Step 2: rodar e ver falhar.** `cargo test --manifest-path src-tauri/Cargo.toml backup`
- [ ] **Step 3: implementar.** O conteúdo sai de forma genérica: as tabelas vêm de `sqlite_master` (menos `sqlite_%`) e viram linhas `{coluna: valor}`. Assim, as próximas etapas criam tabelas sem mexer aqui. Para restaurar:
  1. Ler e validar o zip inteiro. Só aceitar tabelas e colunas que existem na estrutura da versão indicada.
  2. Carregar em um banco em memória criado naquela versão e migrar até `LATEST`. Os `CHECK` do banco barram valores inválidos.
  3. Gravar `before-restore-<data e hora>.zip` em `data_dir/backups`.
  4. Copiar as capas com nome no padrão `own-[0-9-]+\.(png|jpg|webp)`.
  5. Em uma única transação, com `PRAGMA defer_foreign_keys = ON`, apagar tudo e inserir o que está no banco em memória.
- [ ] **Step 4: rodar e ver passar.** Rode a suíte inteira, porque `db::open` mudou.
- [ ] **Step 5: commit** `feat: backup, export and restore`.

---

### Task 6: capas, comandos e abertura

**Files:**
- Create: `src-tauri/src/covers.rs`, `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`, `src-tauri/src/works.rs`

**Interfaces:**
- Consumes: tudo das Tasks 2 a 5.
- Produces, para a tela (argumentos em camelCase, como o Tauri espera; campos devolvidos em `snake_case`, como no Rust; todo erro chega como frase em inglês, pronta para mostrar):

| Comando | Argumentos | Devolve |
|---|---|---|
| `boot` | | `{ problem: string \| null, backup_problem: string \| null, covers_dir: string }` |
| `list_works` | | `WorkCard[]` |
| `get_work` | `id` | `Work` |
| `create_work` | `new` | `Work` |
| `edit_work` | `id, edit` | `Work` |
| `delete_work` | `id` | |
| `set_status` | `id, status` | `Work` |
| `set_pass_dates` | `id, passId, startedOn, finishedOn` | `Work` |
| `start_again` | `id` | `Work` |
| `set_score` | `id, score` | `Work` |
| `set_review` | `id, review` | `Work` |
| `pick_cover` | `id` | `Work \| null` (cancelou) |
| `remove_cover` | `id` | `Work` |
| `list_topics` | | `string[]` |
| `get_settings`, `save_settings` | `settings` | `Settings` |
| `reset_tiers` | | `Settings` |
| `pick_backup_folder` | | `Settings \| null` |
| `backup_now` | | caminho do arquivo |
| `export_list` | | caminho \| `null` |
| `restore_list` | | `boolean` (cancelou = `false`) |

- `covers.rs`: `pub fn import(data_dir: &Path, work_id: i64, source: &Path, now) -> Result<String, CoverError>` e `pub fn remove(data_dir: &Path, name: &str)`; `enum CoverError { NotAnImage, TooBig, Io(..) }`
- `works.rs` ganha `set_cover(&mut Connection, id, Option<&str>, now) -> Result<Option<String>, Error>`, que devolve o nome antigo.

- [ ] **Step 1: escrever os testes de `covers.rs`**

```rust
fn accepts_by_content() // PNG, JPEG e WebP válidos, com qualquer extensão => "own-<id>-<milissegundos>.<png|jpg|webp>" pelo conteúdo
fn refuses_disguised_file() // "cover.jpg" com bytes de um .exe ("MZ...") => NotAnImage, nada gravado
fn refuses_big_file()   // 10 MB + 1 byte => TooBig
fn remove_only_own()    // remove("../mylarplist.db") não apaga nada
```

- [ ] **Step 2: rodar e ver falhar; implementar; ver passar.** Reconheça o tipo pelos primeiros bytes: `\x89PNG\r\n\x1a\n`; `\xFF\xD8\xFF`; `RIFF....WEBP`.
- [ ] **Step 3: abertura em `lib.rs`.**
  - `tauri-plugin-single-instance` é o primeiro plugin. Uma segunda abertura só traz a janela existente para a frente.
  - Pasta de dados: `MYLARPLIST_DATA_DIR` se existir; senão, `app_data_dir()`.
  - `app.asset_protocol_scope().allow_directory(<dados>/covers, false)`.
  - Se `db::open` falhar, o programa abre mesmo assim e `boot.problem` traz a frase e o caminho do arquivo. Os outros comandos respondem com o mesmo erro.
  - Depois de abrir, `backup::daily` na pasta escolhida ou em `<dados>/backups`, que é criada se for a padrão. Uma falha vira `boot.backup_problem` e não impede nada.
- [ ] **Step 4: comandos.** Cada um pega a conexão, chama uma função de módulo e devolve o resultado. Nenhuma regra mora aqui. As janelas de escolher arquivo abrem no Rust, em comandos `async`, para que a tela nunca informe um caminho.
- [ ] **Step 5: ampliar o smoke** para chamar, pela página, `window.__TAURI_INTERNALS__.invoke('create_work', …)` e `list_works`, e conferir 1 obra. Rode `npx tauri build --no-bundle && node scripts/smoke.mjs`. Esperado: `smoke: ok`.
- [ ] **Step 6: commit** `feat: commands, covers and startup`.

---

### Task 7: nota e faixa na tela

**Files:**
- Create: `src/lib/types.ts`, `src/lib/score.ts`, `src/lib/score.test.ts`, `src/lib/tier.ts`, `src/lib/tier.test.ts`
- Create: `src/lib/parts/Plate.svelte`, `Stub.svelte`, `ScoreInput.svelte`, `ScoreInput.test.ts`
- Modify: `src/lib/strings.ts`

**Interfaces:**
- Produces:
  - `types.ts`: os tipos da Task 6, com os mesmos nomes de campo do Rust em `snake_case` (`media_type`, `finished_on`).
  - `score.ts`: `formatScore(v: number | null, f: ScoreFormat): string`, `parseTyped(text: string, f: 'ten' | 'hundred' | 'percent'): number | null`, `LETTERS: { label: string; from: number; value: number }[]`, `letterOf(v: number): string`
  - `tier.ts`: `tierOf(v: number | null, s: Settings): Tier | null`, `tierRange(key: string, s: Settings): string`, `inkOn(hex: string): '#15171c' | '#ffffff'`
  - `<Plate score settings size />`, `<Stub score settings />`, `<ScoreInput score settings onlive onsave />`. `onlive(v)` a cada movimento; `onsave(v: number | null)` quando a escolha termina.

- [ ] **Step 1: escrever os testes das funções**

```ts
expect([100, 94, 90, 0, null].map(v => formatScore(v, 'ten'))).toEqual(['10', '9.4', '9.0', '0', '–'])
expect(formatScore(94, 'hundred')).toBe('94')
expect(formatScore(94, 'percent')).toBe('94%')
expect([100, 98, 94, 67, 0].map(v => formatScore(v, 'letters'))).toEqual(['S', 'A+', 'A', 'D+', 'F-'])
expect([100, 94, 5, 0].map(v => formatScore(v, 'stars'))).toEqual(['5★', '4.5★', '0.5★', '0★'])

expect(['8.7', '8,7', ' 8.7 ', '10', '10.0', '0', '7'].map(x => parseTyped(x, 'ten'))).toEqual([87, 87, 87, 100, 100, 0, 70])
for (const x of ['', '11', '8.75', 'abc', '-1', '.5', '10.1', '1e1']) expect(parseTyped(x, 'ten')).toBeNull()
expect(['94', '100', '0'].map(x => parseTyped(x, 'hundred'))).toEqual([94, 100, 0])
for (const x of ['101', '9.4', '-1', '']) expect(parseTyped(x, 'hundred')).toBeNull()
expect(parseTyped('94%', 'percent')).toBe(94)

// toda letra volta para ela mesma, e os limites são os da tabela do documento
for (const l of LETTERS) expect(letterOf(l.value)).toBe(l.label)
expect([72, 73, 66, 67, 59, 60, 40, 39, 1, 0].map(letterOf)).toEqual(['C-', 'C', 'D', 'D+', 'E+', 'D-', 'E-', 'F', 'F', 'F-'])

const keys = (vs: number[], s = DEFAULTS) => vs.map(v => tierOf(v, s)!.key)
expect(keys([0, 39, 40, 66, 67, 68, 96, 97, 99, 100])).toEqual(
  ['juice', 'garbage', 'bad', 'average', 'six_seven', 'average', 'awesome', 'peak', 'peak', 'cinema'])
expect(keys([67], { ...DEFAULTS, joke_tier: false })).toEqual(['average'])
expect(tierOf(null, DEFAULTS)).toBeNull()
expect(tierRange('peak', DEFAULTS)).toBe('9.7 to 9.9')
expect(tierRange('cinema', DEFAULTS)).toBe('10')
expect(['#a9efff', '#e3bf3f', '#1d7a45', '#48450f'].map(inkOn)).toEqual(['#15171c', '#15171c', '#ffffff', '#ffffff'])
```

`DEFAULTS` é um objeto `Settings` no teste, com os valores da tabela da Task 4.

- [ ] **Step 2: rodar e ver falhar; implementar; ver passar.** `npx vitest run src/lib`. `LETTERS` usa a tabela de letras do documento. `inkOn` escolhe a cor de maior contraste pela fórmula da WCAG.
- [ ] **Step 3: escrever os testes de `ScoreInput`** com `@testing-library/svelte`

```ts
// formato ten, nota 90
// digitar "11": aria-invalid="true", aparece t.score.invalidTen, onsave não é chamado; ao sair do campo volta "9.0" e a mensagem some
// digitar "8,7" e Enter: onsave(87) uma vez
// mover a barra para 6.7: onlive(67) e a tela mostra "Six Seven"; soltar (change): onsave(67)
// sem nota: a placa mostra "–" e "No score yet", e não existe botão "Remove score"
// clicar em "Remove score": onsave(null)
// formato letters: clicar "B+" => onsave(88); o botão fica aria-pressed="true"
// formato stars: botão "0 stars" => onsave(0); "4.5 stars" => onsave(90)
```

- [ ] **Step 4: implementar os três componentes** seguindo `scoreInput`, `plate` e `stub` do protótipo. O brilho da Absolute Cinema (`.t-cinema`) só aparece se a cor da faixa for a original. Textos: `invalidTen` = "Use 0 to 10, with one decimal at most. Example: 8.7"; `invalidHundred` = "Use a whole number from 0 to 100."
- [ ] **Step 5: rodar tudo.** `npx vitest run && npm run check`. Esperado: sem falhas nem avisos.
- [ ] **Step 6: commit** `feat: scores and tiers on screen`.

---

### Task 8: menu, busca e biblioteca

**Files:**
- Create: `src/lib/api.ts`, `src/lib/state.svelte.ts`, `src/lib/library.ts`, `src/lib/library.test.ts`, `src/lib/parts/Cover.svelte`, `Poster.svelte`, `Icon.svelte`, `SideMenu.svelte`, `TopBar.svelte`, `TopBar.test.ts`, `src/screens/Library.svelte`, `Search.svelte`, `Problem.svelte`
- Modify: `src/App.svelte`, `src/app.css`, `src/lib/strings.ts`

**Interfaces:**
- Consumes: comandos da Task 6, `Plate` e `tierOf` da Task 7.
- Produces:
  - `api.ts`: uma função por comando, em camelCase (`createWork(new_: NewWork): Promise<Work>`), e `coverUrl(name: string): string`, feita com `convertFileSrc`.
  - `state.svelte.ts`: `app` com `works`, `settings`, `route`, `filters`, `search: { text: string; type: MediaType | 'all' }`, `toast`; `start()`, `go(route)`, `back()`, `setSearch(text: string)`, `refreshWorks()`, `fail(error)`. `type Route = { screen: 'library' } | { screen: 'work'; id: number } | { screen: 'search' } | { screen: 'settings' }`
  - `library.ts`: `type Filters = { type: MediaType | 'all'; status: Status | 'all'; topics: string[]; sort: 'recent' | 'score' | 'title' | 'year'; view: 'covers' | 'wall' | 'table' }`, `filterWorks(works: WorkCard[], f: Filters): WorkCard[]`, `searchWorks(works: WorkCard[], text: string, type: MediaType | 'all'): WorkCard[]`, `topTopics(works: WorkCard[], limit: number): string[]`, `statusName(s: Status, t: MediaType | 'all'): string`

- [ ] **Step 1: escrever os testes de `library.ts`**

```ts
// works: Pokémon (anime, Adventure), Hereditary (movie, Horror+Grief, 92), The Shining (book, Horror, 90), Dune (book, Sci-fi, sem nota, planned)
// searchWorks "pokemon" => [Pokémon]; "HORROR" => os dois de terror; "aster" => [Hereditary], pelo criador; "进" => []; "  " => []
// título que começa com o texto vem antes: com "The Dune Book" e "Dune", "dune" => [Dune, The Dune Book]
// type "book" + "horror" => [The Shining]
// topics ["Horror","Grief"] => [Hereditary]           (precisa ter todos)
// sort "score" => Hereditary, The Shining, depois os sem nota
// sort "title" ignora maiúscula e acento; sort "year" do mais novo ao mais antigo, sem ano por último
// type "book" + status "planned" => [Dune]
// topTopics(works, 2)[0] === "Horror"
// statusName("in_progress","manga") === "Reading"; "anime" => "Watching"; "all" => "In progress"
```

- [ ] **Step 2: rodar e ver falhar; implementar; ver passar.**
- [ ] **Step 3: escrever os testes da busca no topo** (`TopBar.test.ts`), com `api.ts` simulado

```ts
// Ctrl+K em qualquer tela: o campo recebe o foco e o texto fica selecionado
// na biblioteca com filtro "Horror", digitar "dune": route.screen === 'search'; apagar tudo: volta à biblioteca com "Horror" ainda marcado
// Esc no campo faz o mesmo que apagar tudo; Esc com o campo vazio não muda nada
// trocar o tipo no campo refaz o resultado e mantém o texto
// abrir uma obra pelo resultado limpa a busca; Back volta ao resultado com o texto
```

- [ ] **Step 4: `TopBar`, `SideMenu`, `Icon` e `App.svelte`.** Chama `boot`. Com `problem`, mostra só `Problem.svelte`: a frase, o caminho do arquivo e "Your list was not changed.". Com `backup_problem`, mostra um aviso no topo, que pode ser dispensado. Barra do topo do protótipo, em todas as telas: campo de busca centralizado com o tipo dentro. Menu lateral com ícone e nome: Everything e os cinco tipos com contagem. A entrada Settings chega na Task 10, com a tela. Enquanto a página da obra não existe, a rota `work` mostra só o título em um `h1` e o botão Back. Como o `h1` da Task 1 sai, troque a primeira verificação do smoke por `document.title`. `Icon` copia os traços de `IC` no protótipo. Tema por `data-theme`; `system` segue `prefers-color-scheme`. `Alt+←` e o botão Back voltam mantendo filtros e rolagem.
- [ ] **Step 5: `Search.svelte`.** "In your list" com os cartões. Sem resultado: `Nothing in your list matches “<texto>”.` O botão "Add by hand" e o botão Add da barra entram na Task 9, junto com o formulário.
- [ ] **Step 6: `Library.svelte`** conforme o protótipo: abas por situação com contagem, até 14 temas mais comuns, ordem, e os três modos. Cartão: capa, título, tipo, ano, até 3 temas e a nota. Sem capa, ou se a imagem falhar, `Cover` desenha o título. Lista vazia: "Your list is empty." e o botão "Add the first one". Filtro sem resultado: "Nothing here with these filters." e "Clear filters". Sem obra nenhuma, "Add the first one" leva à busca com o campo em foco. Use `content-visibility: auto` nos cartões e `loading="lazy"` nas capas.
- [ ] **Step 7: conferir no programa.** Amplie o smoke: com 3 obras criadas pelo comando, a biblioteca mostra 3 cartões; digitar "pokemon" no topo mostra 1, e Esc volta aos 3. Rode `npm run check && npx vitest run && npx tauri build --no-bundle && node scripts/smoke.mjs`.
- [ ] **Step 8: commit** `feat: library, menu and search bar`.

---

### Task 9: adicionar e página da obra

**Files:**
- Create: `src/lib/parts/WorkForm.svelte`, `src/screens/WorkPage.svelte`, `src/lib/parts/TopicPicker.svelte`, `src/lib/parts/TopicPicker.test.ts`, `src/lib/autosave.ts`, `src/lib/autosave.test.ts`
- Modify: `src/App.svelte`, `src/screens/Search.svelte`, `src/lib/parts/TopBar.svelte`, `src/lib/strings.ts`

**Interfaces:**
- Consumes: `api.ts`, `state.svelte.ts`, `ScoreInput`, `Stub`, `Cover`.
- Produces: `<TopicPicker topics all onchange />`; `autosave(save: (text: string) => Promise<void>, ms = 500): { input(text: string): void; flush(): Promise<void> }`

- [ ] **Step 1: escrever os testes**

```ts
// autosave, com relógio falso: 3 teclas seguidas => 1 gravação, com o último texto, 500 ms depois da última
// flush() grava na hora o que falta, e não grava de novo depois; sem nada pendente, flush() não grava
// se save falha, o próximo input tenta de novo

// TopicPicker: digitar "hor" sugere "Horror"; Enter adiciona; digitar "horror" de novo não duplica
// digitar "Moral decay" e Enter adiciona o tema novo; Backspace no campo vazio remove o último
// as setas ou botões mudam a ordem, porque os 3 primeiros são os que aparecem no cartão
```

- [ ] **Step 2: rodar e ver falhar; implementar; ver passar.**
- [ ] **Step 3: `WorkForm.svelte`**, o formulário manual, mostrado em `Search.svelte` por "Add by hand", quando a busca não acha nada, ou pelo botão Add, que entra agora à direita da barra do topo. O título e o tipo já vêm da busca. Campos: Type, Title, Year, "Author, director or creator", Topics, Synopsis, Status. Com Finished aparece "When did you finish it?" com "I don't remember" (padrão), "Today" e "Another date". Se já existe obra com o mesmo tipo e título (sem diferenciar maiúscula e acento), mostra "You already have this one." e um botão Open, sem impedir. Salvar abre a página da obra.
- [ ] **Step 4: `WorkPage.svelte`** conforme o protótipo, sem o que depende das próximas etapas (notas externas, comparação, elenco, grade, relacionadas):
  - no alto, a capa desfocada como fundo (`.back` do protótipo); sem capa, fundo liso
  - capa com "Choose cover" e "Remove cover"; título; tipo, ano e criador; temas que levam à biblioteca filtrada; sinopse; botão Edit, que abre os mesmos campos do formulário
  - canhoto com a nota e a faixa, que muda enquanto a barra se move
  - Status; Started e Finished da passada atual; "Watched again" ou "Read again" quando terminada; passadas anteriores em uma lista curta
  - `ScoreInput` e resenha com `autosave`, gravada também ao sair do campo, ao trocar de tela e em `visibilitychange`
  - "Delete from list", com confirmação que cita o título e diz o que se perde: "This removes its score, review and dates. It cannot be undone."
- [ ] **Step 5: ampliar o smoke** pela tela, com cliques e teclas de verdade: adicionar "Hereditary", filme, 2018; dar 9.2 digitando; escrever a resenha e encerrar o processo 700 ms depois, sem sair do campo; abrir de novo com a mesma pasta; nota "9.2", faixa "Awesome" e resenha continuam lá.
- [ ] **Step 6: rodar tudo e fazer commit** `feat: add works by hand and work page`.

---

### Task 10: ajustes na tela

**Files:**
- Create: `src/screens/Settings.svelte`, `src/screens/Settings.test.ts`
- Modify: `src/App.svelte`, `src/lib/state.svelte.ts`, `src/lib/parts/SideMenu.svelte` (entrada Settings no fim do menu), `src/lib/strings.ts`

**Interfaces:**
- Consumes: `getSettings`, `saveSettings`, `resetTiers`, `pickBackupFolder`, `backupNow`, `exportList`, `restoreList`, `tierRange`.

- [ ] **Step 1: escrever os testes**, com `api.ts` simulado

```ts
// clicar "Letters" chama saveSettings com score_format "letters", e a faixa Peak Fiction passa a mostrar "A+"
// apagar o nome de uma faixa: mostra o erro vindo do Rust e o campo volta ao nome anterior ao sair
// desligar a piada chama saveSettings com joke_tier false, e a linha Six Seven some
// "Restore" pede confirmação antes; cancelar não chama restoreList
```

- [ ] **Step 2: rodar e ver falhar; implementar; ver passar.** Seções:
  - **Appearance:** Theme (System, Dark, Light).
  - **Scores:** formato; faixas com nome, cor e corte; a piada ligada ou não; "Reset tiers". O corte de Six Seven e o de Pure Dumpster Juice aparecem, mas não mudam.
  - **Backup:** pasta atual e "Change folder"; "Back up now"; "Export"; "Restore". Ao lado: "A copy is made the first time you open the app each day. The last 10 are kept."
  - Confirmação de Restore: "This replaces your whole list with the one in the file. A copy of the current list is saved first."
  - Tudo vale na hora, sem botão de salvar. Depois de Restore, a lista e os ajustes recarregam.
- [ ] **Step 3: ampliar o smoke:** trocar para Letters e ver "A-" no cartão de Hereditary; voltar para 0–10 e ver "9.2", igual a antes.
- [ ] **Step 4: rodar tudo e fazer commit** `feat: settings screen`.

---

### Task 11: medir e fechar a etapa

**Files:**
- Modify: `scripts/smoke.mjs`, `README.md`

- [ ] **Step 1: medir com 5.000 obras.** `node scripts/smoke.mjs --big` cria o banco abrindo o programa uma vez, insere 5.000 obras com 3 temas cada usando `node:sqlite`, abre de novo e imprime: tempo até o primeiro cartão aparecer, tempo de um filtro por tema e tempo de uma tecla na busca.
- [ ] **Step 2: comparar com as metas:** 2 s para abrir e 100 ms por filtro. Se passar do limite, ache a causa e corrija. A primeira suspeita é desenhar cartões demais de uma vez.
- [ ] **Step 3: olhar as telas** no programa, nos temas claro e escuro, a 1280×800 e a 600×700: biblioteca nos três modos, adicionar, página da obra nos cinco formatos e ajustes. Percorra tudo só com o teclado. Corrija o que estiver cortado, sobreposto ou sem foco visível.
- [ ] **Step 4: gerar o instalador.** `npx tauri build`. Esperado: um `.exe` em `src-tauri/target/release/bundle/nsis/`. Anote o tamanho e os números do Step 1 no README. Não instale.
- [ ] **Step 5: rodar a suíte inteira uma última vez:** `cargo test --manifest-path src-tauri/Cargo.toml && npx vitest run && npm run check && node scripts/smoke.mjs`.
- [ ] **Step 6: commit** `chore: measure and document stage 1`.
