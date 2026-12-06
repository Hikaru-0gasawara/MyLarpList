# Etapa B1: fontes, chaves e a aba Sources, plano de construção

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** o app ganha a camada de internet do Rust, o cofre de chaves do Windows, a aba Settings › Sources com um cartão para cada Source conhecida, os créditos, e a maquete da página nova da obra para a pessoa aprovar.

**Architecture:** Só o Rust fala com a internet, por um único cliente (`net.rs`). Ele se identifica, respeita o freio de cada site, recusa `http://` e nunca põe chave em texto de erro. Nos testes, o cliente é trocado por respostas gravadas em arquivo. As chaves ficam no Gerenciador de Credenciais do Windows (`vault.rs`), nunca no banco, nos ajustes, na cópia de segurança, na exportação ou na tela. O Rust conhece só as Sources que o app usa na etapa B (`sources.rs`): os tipos de cada uma, se pede chave, a consulta de prova, o interruptor e a ordem por tipo. A tela guarda o catálogo descritivo das cerca de 60 Sources (`src/lib/sources.ts`) e calcula o estado de cada cartão juntando esse catálogo ao que o Rust informa.

**Tech Stack:** o da etapa A, mais três crates: `ureq` 3 com TLS do Windows (`native-tls`; sem `aws-lc-rs`), `keyring` 3 (`windows-native`) e `tauri-plugin-opener` 2, usado só pelo Rust. Nenhum pacote npm novo.

**Spec:** [2026-12-05-mylarplist-v2-design.md](../specs/2026-12-05-mylarplist-v2-design.md), seções "Fontes e provedores" (sobretudo "Página de provedores") e "Página da obra". A lista de Sources, o que cada uma dá e o passo a passo das chaves estão no [relatório de dados sem chave](../../research/2026-12-05-keyless-metadata-and-providers.md). Leia também o [GLOSSARY](../../../GLOSSARY.md): no código e na tela, a palavra é **Source**, nunca "provider".

## A etapa B em cinco planos

A linha B da tabela "Construção" é grande demais para um plano só. Cada parte termina testada e é a base da seguinte:

- **B1 (este):** a camada de internet, o cofre, a aba Sources, os créditos e a maquete da página da obra.
- **B2:** a busca e a adição de filme, série, anime, mangá e livro pelas Sources ao vivo, incluindo TMDB, MyAnimeList e MDBList para quem colar a chave. Inclui a migração dos códigos externos e das notas externas, a ordem de Sources aplicada e a lista de testes com umas 100 obras conhecidas.
- **B3:** os Catalogs do IMDb, da Open Library e do manami, com busca local.
- **B4:** Sync e a checagem ao abrir (1, 3, 7 e 30 dias).
- **B5:** a página nova da obra, depois que a pessoa aprovar a maquete da Task 1.

## Decisões deste plano

Cabem a quem constrói, pela spec ("Fica com quem constrói").

- **Sem logos de terceiros nos cartões.** Cada cartão mostra um monograma neutro com as iniciais da Source. Logos são marcas, e cada uma tem regras próprias. O logo do TMDB, que os termos dele pedem, vai só na tela de créditos, e só depois de a pessoa aprovar o download do arquivo oficial. Até lá, o crédito do TMDB fica em texto.
- **Catálogo na tela, operação no Rust.** O catálogo de cerca de 60 Sources (nome, frase, tipos, papel, o que dá, motivo de não estar disponível, etapa em que chega, link e passos da chave) é dado de tela, em `src/lib/sources.ts`. O Rust lista só as Sources que o app usa. Um cartão é "Not yet supported" quando o Rust não lista a Source dele.
- **O cofre separa por pasta de dados.** O nome de cada credencial inclui a pasta de dados. Assim, testes e o smoke, que usam `MYLARPLIST_DATA_DIR`, nunca tocam nas chaves reais.
- **Save com prova.** Só as respostas 400, 401 ou 403 recusam a chave. Nesse caso, a chave anterior, se houver, continua guardada. Sem resposta, ou com qualquer outra resposta, a chave é salva com um aviso que diz o que aconteceu.
- **"Needs attention"** aparece só quando a última resposta da Source à chave foi 400, 401 ou 403. A falta de resposta não é culpa da chave.
- **Um sétimo estado, "Off",** aparece quando a pessoa desliga uma Source que funciona. Desligar não apaga obras.
- **TMDB aceita os dois formatos:** a "API Key" (v3, vai no parâmetro `api_key`) e o "API Read Access Token" (v4, que começa com `eyJ` e vai em `Authorization: Bearer`).
- **Links abrem no navegador** por um comando do Rust que aceita só endereços `https://`.
- **Créditos ficam na aba About**, numa seção "Credits", junto dos créditos de paletas que já estão lá.

## Global Constraints

- Toda frase da tela em inglês. Os textos da interface ficam em `src/lib/strings.ts`. Nomes, frases e passos das Sources ficam no catálogo `src/lib/sources.ts`. Nenhum texto visível escrito dentro de um componente.
- Nomes no código seguem o GLOSSARY: Work, Media Type, Source, Catalog, Sync, External Rating. Não use provider, API ou dump em nomes.
- **Só o Rust fala com a internet**, e só envia texto de busca, temas e códigos de obras. Nunca envia nota, resenha, situação, data, nome ou e-mail da pessoa. A CSP não muda.
- Toda consulta se identifica com `MyLarpList/<versão> (+https://github.com/Hikaru-0gasawara/MyLarpList)`.
- **Nenhuma chave** em banco, ajustes, cópia de segurança, exportação, registro, texto de erro, resposta de comando, fixture de teste ou repositório. Depois de salva, a chave nunca volta para a tela.
- **Testes nunca usam a internet.** Usam respostas gravadas em `src-tauri/tests/fixtures/net/`. Uma resposta gravada é inventada, a partir da documentação da Source, ou buscada uma vez numa Source sem chave, com o User-Agent do app. Nunca com chave.
- Dependências novas: só as três do Tech Stack. TypeScript fixo em `^6.0.3`. Nenhum `{@html}`.
- Nunca use os dados reais da pessoa em teste: `MYLARPLIST_DATA_DIR` aponta para uma pasta temporária.
- Não copie código de Yamtrack, Floppy, Ryot, Watcharr ou MediaTracker (GPL/AGPL). Use só as ideias.
- Tudo funciona só com teclado, com foco visível e posto de propósito depois de uma mudança, e respeita `prefers-reduced-motion`. Estado nunca só por cor.
- Antes de editar tela, leia `.claude/skills/impeccable/reference/craft-floor.md`. Reuse os tokens (`--line`, `--panel`, `--raise`, `--dim`, `--accent`, `--r`, `--space`) e as partes do app (`Icon`, `Confirm`, `SlotList`, `.btn`, `.field`). Toda tela nova passa por uma crítica rápida com a skill `impeccable` antes do commit.
- Testes de tela: `npx vitest run src`, nunca `npx vitest run` puro. Rust: `cargo test --manifest-path src-tauri/Cargo.toml`. No Git Bash, rode antes `export PATH="$HOME/.cargo/bin:$PATH"`.
- Uma tarefa, um commit ou mais, nunca `push`.

## Review Focus

1. **Uma chave que vaza.** Depois do Save, a chave não pode aparecer nos ajustes, no banco, na cópia de segurança, na exportação, num texto de erro ou na resposta de algum comando. Testes na Task 4.
2. **Salvar sem internet.** A chave é salva com o aviso de falta de resposta, e o cartão fica "Ready", não "Needs attention". Testes na Task 4.
3. **Chave recusada (401).** Nada muda no cofre: a chave antiga continua. O motivo aparece, e o foco fica no campo. Testes nas Tasks 4 e 6.
4. **Ajustes sem os campos novos, ou com Sources que não existem.** Ajustes salvos pela etapa A abrem com os padrões. Uma Source desconhecida some da lista; uma que falta volta na posição padrão. Uma cópia de segurança de antes da migração 003 continua restaurável. Testes na Task 3.
5. **Rajada de consultas.** Num site com freio de 20 a cada 10 segundos, a 21ª consulta espera. Testes na Task 2, com relógio falso.

## Estrutura de arquivos

```
docs/mockups/2026-12-06-work-page.html   (novo) maquete clicável da página da obra
src-tauri/
  Cargo.toml                    + ureq, keyring, tauri-plugin-opener
  migrations/003.sql   (novo)   source_status
  src/net.rs           (novo)   cliente, freio, respostas gravadas, erros sem chave
  src/vault.rs         (novo)   cofre do Windows e cofre em memória
  src/sources.rs       (novo)   Sources usadas, ordem padrão, consulta de prova, estado
  src/settings.rs               + sources_off, source_order
  src/db.rs                     + migração 003
  src/commands.rs  src/lib.rs   comandos novos; o cliente e o cofre entram no AppState
  tests/fixtures/net/  (novo)   respostas gravadas
src/
  lib/sources.ts       (novo)   catálogo das ~60 Sources e o estado de cada cartão
  lib/api.ts  lib/types.ts  lib/strings.ts  lib/state.svelte.ts
  screens/settings/SourcesTab.svelte  (novo)  grade, filtros, cartão aberto, ordem por tipo
  screens/settings/AboutTab.svelte    + Credits
README.md                       o que sai do computador a partir da etapa B
```

---

### Task 1: Maquete da página da obra

**Files:**
- Create: `docs/mockups/2026-12-06-work-page.html`

**Interfaces:**
- Consumes: a seção "Página da obra" da spec; o estilo de `docs/mockups/2026-12-04-prototype.html` e os tokens de `src/app.css`.
- Produces: a maquete que a pessoa aprova antes do plano B5.

- [ ] **Step 1:** Rode o setup da skill `impeccable` (modo Operate) e leia `craft-floor.md`.
- [ ] **Step 2:** Escreva um único arquivo HTML estático, com CSS e JS embutidos. Ele não carrega nada da internet: sem fonte externa, sem imagem de fora. As capas são gradientes ou SVG embutido.
- [ ] **Step 3:** O arquivo mostra as 10 partes, na ordem da spec, para três obras **inventadas**, com títulos e sinopses criados agora:
  - uma série, com grade de episódios e "onde assistir";
  - um anime, com ficha de fatos completa, obra de origem, Related e Recommendations;
  - um livro com poucos dados, onde as seções sem dado não aparecem.
- [ ] **Step 4:** Cada dado de fora traz a Source em letra pequena (por exemplo "via MDBList"). Os três números ficam lado a lado: a sua nota, a nota do público com a Source dela, e a popularidade. Embaixo vem a frase de comparação. A crítica (Rotten Tomatoes, Metacritic) fica numa linha própria.
- [ ] **Step 5:** A maquete é clicável:
  - troca entre as três obras;
  - um painel simula o ajuste "esconder e reordenar" das partes 3 a 10;
  - situação, progresso e nota respondem na própria página;
  - Sync mostra um aviso.
  
  Tem tema claro e escuro, e funciona só com teclado.
- [ ] **Step 6:** Olhe o resultado renderizado em 1280×800 e em 640×900, nos dois temas. Corrija o que aparecer e olhe de novo. Salve as capturas na pasta do plano (`.superpowers/sdd/<plano>/shots/`).
- [ ] **Step 7: Commit** com `docs: clickable mockup of the new work page`.

### Task 2: O cliente de internet

**Files:**
- Modify: `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs` (só `mod net;`)
- Create: `src-tauri/src/net.rs`, `src-tauri/tests/fixtures/net/README.md`

**Interfaces:**
- Produces:
  - `pub struct Reply { pub status: u16, pub body: Vec<u8> }`
  - `pub trait Fetch: Send + Sync { fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<Reply, NetError>; }`
  - `pub struct Web`: o cliente real, `Web::new(version: &str)`. Ele tem o próprio `Gate` e espera nele antes de cada consulta.
  - `#[cfg(test)] pub struct Recorded`: liga um endereço (sem chave) a um status e a um arquivo de `tests/fixtures/net/`. Um endereço que não está na lista faz o teste falhar com o endereço já sem chave.
  - `pub enum NetError { NoAnswer, Status(u16), TooBig, Refused }`. `Refused` é para endereço que não começa com `https://`. O `Display` é uma frase em inglês sem endereço, sem cabeçalho e sem chave.
  - `pub fn redact(url: &str) -> String` apaga o valor dos parâmetros `api_key`, `apikey`, `key`, `token`, `client_id` e `access_token`, sem diferenciar maiúscula.
  - `pub struct Gate`: o freio por site, com relógio e espera injetáveis. `Gate::wait(&self, host: &str)`.

- [ ] **Step 1: Testes primeiro** (todos sem internet):
  - `refuses_plain_http`: `http://` volta `Refused` sem chamar nada.
  - `redact_hides_every_key_param`
  - `error_text_never_holds_the_url`: um `NetError` vindo de um endereço com `api_key=SEGREDO` não tem "SEGREDO" no `Display` nem no `Debug`.
  - `gate_lets_20_tvmaze_calls_in_10_seconds_and_holds_the_21st`
  - `gate_spaces_unknown_hosts_one_per_second`
  - `recorded_answers_known_urls_and_fails_loudly_on_unknown_ones`
- [ ] **Step 2: Implemente.**
  - User-Agent da Global Constraints, com a versão do `Cargo.toml`.
  - Conexão em até 10 s; a consulta inteira, em até 30 s. Resposta acima de 16 MB vira `TooBig`. Redirecionamento só para `https://`.
  - Freio inicial: `api.tvmaze.com` 20 a cada 10 s; `api.mangadex.org` 5 por segundo; outro site, 1 por segundo. O B2 acerta o resto.
  - O cliente real só é criado em `run()`. Nenhum teste o constrói.
- [ ] **Step 3:** O `README.md` das fixtures diz de onde vem cada resposta gravada: inventada a partir da documentação, ou buscada uma vez sem chave, com a data. E diz que nenhuma chave entra ali.
- [ ] **Step 4: Run** `cargo test`. Confira que `npx tauri build --no-bundle` compila com as crates novas no Windows. Commit: `feat: one web client with identity, per-site pacing and recorded replies for tests`.

### Task 3: O cofre, as Sources do app e os ajustes

**Files:**
- Create: `src-tauri/src/vault.rs`, `src-tauri/src/sources.rs`, `src-tauri/migrations/003.sql`
- Modify: `src-tauri/src/db.rs`, `src-tauri/src/settings.rs`, `src-tauri/src/backup.rs` (só se a restauração precisar), `src-tauri/src/lib.rs`, `src/lib/types.ts`, `src/lib/test-settings.ts`

**Interfaces:**
- Produces:
  - `pub trait Vault: Send + Sync { fn get(&self, source: &str) -> Result<Option<String>, VaultError>; fn set(&self, source: &str, secret: &str) -> Result<(), VaultError>; fn remove(&self, source: &str) -> Result<(), VaultError>; }`
  - `WindowsVault::new(data_dir: &Path)` (keyring; o nome de cada credencial inclui a pasta de dados) e `MemoryVault` para teste.
  - `pub enum KeyKind { None, Key }` e `pub struct SourceDef { pub id: &'static str, pub types: &'static [MediaType], pub key: KeyKind }`.
  - `pub const SOURCES: &[SourceDef]` com os ids da etapa B: `tmdb`, `tvmaze`, `imdb`, `mdblist`, `myanimelist`, `kitsu`, `manami`, `mangadex`, `mangaupdates`, `openlibrary`. Os tipos de cada uma vêm da tabela "Tipo por tipo" da spec. TMDB serve filme e série; MDBList, filme e série.
  - `pub fn default_order(t: MediaType) -> Vec<&'static str>`:
    - filme: `tmdb, imdb, mdblist`
    - série: `tvmaze, tmdb, imdb, mdblist`
    - anime: `myanimelist, kitsu, manami`
    - mangá: `myanimelist, mangadex, mangaupdates, kitsu`
    - livro: `openlibrary`
    - os outros sete tipos: lista vazia
  - Ajustes: `sources_off: Vec<String>` e `source_order: BTreeMap<MediaType, Vec<String>>`, que se consertam sozinhos como as listas do menu. Id desconhecido sai. Id que falta volta na posição padrão. Uma Source só entra na lista de um tipo que ela serve.
  - Migração 003: `source_status(source TEXT PRIMARY KEY, checked_at TEXT, problem TEXT, auth_failed INTEGER NOT NULL DEFAULT 0, calls_on TEXT, calls INTEGER NOT NULL DEFAULT 0)`.
  - `pub fn count_call(conn, source, today) -> Result<(), SourceError>`: o controle diário. MDBList para em 1.000 consultas por dia e recusa a seguinte com uma frase.

- [ ] **Step 1: Testes primeiro:**
  - `memory_vault_sets_gets_and_removes`
  - `vault_names_differ_between_data_folders` (só o nome; o teste não toca no cofre real)
  - `settings_from_stage_a_open_with_the_default_source_order`
  - `an_unknown_source_leaves_the_order_and_a_missing_one_comes_back`
  - `a_source_never_enters_a_type_it_does_not_serve`
  - `mdblist_refuses_call_1001_of_the_day_and_resets_the_next_day`
  - `a_stage_a_backup_restores_after_migration_003`, além dos testes de restauração que já existem
- [ ] **Step 2: Implemente.** `cargo test` passa. Commit: `feat: Windows key vault, the sources the app uses, and their order per type`.

### Task 4: Salvar e tirar chaves, e os comandos

**Files:**
- Modify: `src-tauri/src/sources.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`, `src/lib/api.ts`, `src/lib/types.ts`
- Create: as respostas gravadas da prova de TMDB, MyAnimeList e MDBList em `tests/fixtures/net/`

**Interfaces:**
- Consumes: `Fetch`, `Vault`, `SOURCES`, `source_status`.
- Produces:
  - `pub fn probe(source: &str, key: &str) -> (String, Vec<(String, String)>)`, a consulta de prova:
    - TMDB: `GET https://api.themoviedb.org/3/configuration`, com a chave no formato que ela tiver;
    - MyAnimeList: `GET https://api.myanimelist.net/v2/anime?q=one&limit=1`, com o cabeçalho `X-MAL-CLIENT-ID`;
    - MDBList: a consulta autenticada mais barata da documentação em `docs.mdblist.com`. Diga no relatório qual foi.
  - `pub enum Saved { Ok, NoAnswer, Odd(u16) }` e `pub fn save_key(conn, fetch, vault, source, key, now) -> Result<Saved, SourceError>`.
    - A chave é aparada. Vazia é recusada com "Paste the key first.", e acima de 512 caracteres também.
    - 400, 401 ou 403: `SourceError::Refused` com a frase da Source, sem a chave. O cofre não muda.
    - O resultado vai para `source_status` (`checked_at`, `problem`, `auth_failed`).
  - `pub fn remove_key(...)`.
  - Comandos:
    - `sources_state() -> Vec<SourceState>`, com `SourceState { id, types, needs_key, key_saved, on, checked_at, problem, auth_failed }`. Nunca a chave.
    - `save_key(source, key) -> Saved` e `remove_key(source)`.
    - `open_link(url)`: só `https://`. Qualquer outro endereço é recusado com uma frase.
  - `AppState` ganha `fetch: Arc<dyn Fetch>` e `vault: Arc<dyn Vault>`.

- [ ] **Step 1: Testes primeiro** (com `Recorded` e `MemoryVault`):
  - `a_good_key_is_saved_and_the_card_reads_ready`
  - `a_401_refuses_the_key_and_keeps_the_old_one`
  - `no_answer_saves_the_key_with_a_warning_and_no_attention`
  - `a_500_saves_the_key_and_names_the_code`
  - `tmdb_token_goes_in_the_bearer_header_and_v3_key_in_api_key`
  - `the_key_never_leaves`: salve a chave `SEGREDO-123`. Ela não aparece em `sources_state`, no JSON dos ajustes, numa cópia de segurança, numa exportação ou no texto de um erro.
  - `open_link_refuses_anything_but_https`
- [ ] **Step 2: Implemente.** Registre os comandos e o plugin opener. Na tela, `api.ts` ganha `sourcesState`, `saveKey`, `removeKey` e `openLink`. Commit: `feat: save keys with a test call, remove them, and read each source's state`.

### Task 5: O catálogo das Sources na tela

**Files:**
- Create: `src/lib/sources.ts`, `src/lib/sources.test.ts`

**Interfaces:**
- Consumes: `SourceState` (Task 4) e `MediaType`.
- Produces:
  - `type Give = { what: "search" | "details" | "cover" | "logo" | "backdrop" | "cast" | "score" | "releases"; key: boolean }`
  - `type SourceInfo = { id: string; name: string; blurb: string; types: MediaType[]; roles: ("data" | "import")[]; connect: "none" | "key" | "account" | "paid" | "optional"; unavailable?: string; arrives?: "B" | "C" | "D" | "E" | "F" | null; gives?: Partial<Record<MediaType, Give[]>>; keyLink?: string; keySteps?: string[]; credit?: { text: string; link?: string } }`
  - `export const SOURCE_CATALOG: SourceInfo[]`
  - `type CardState = "ready" | "no_key" | "needs_key" | "attention" | "off" | "unavailable" | "later"`
  - `export function cardState(info: SourceInfo, live: SourceState | undefined): CardState`

- [ ] **Step 1:** Monte o catálogo a partir das três tabelas do relatório de dados sem chave: "Fontes de metadados…", "Provedores inativos…" e "Importadores…". São cerca de 60 Sources, uma linha cada, sem repetir.
  - Frase de uma linha, em inglês.
  - Motivo de "Not available" em inglês e curto, por exemplo "Its terms forbid list-tracking apps.", "The service has shut down." ou "No public API."
  - `arrives`: a etapa em que o app passa a falar com a Source, pela tabela "Construção" da spec. Os importadores chegam em `"E"`. Use `null` quando não está previsto (Plex, Jellyfin, Kodi, Xbox, PlayStation, Kavita, Komga e afins).
  - Link e passos de chave só para TMDB, MyAnimeList e MDBList, a partir da seção "Chaves que ainda faltam".
  - Créditos: TMDB ("This product uses the TMDB API but is not endorsed or certified by TMDB."), JustWatch, a frase do IMDb ("Information courtesy of IMDb (https://www.imdb.com). Used with permission."), TVmaze com link, MangaDex, MyAnimeList, Kitsu, MangaUpdates e Open Library.
- [ ] **Step 2: Testes:**
  - `every_state_from_the_live_list`: cada um dos sete estados sai da combinação certa de catálogo e estado vivo;
  - `ids_are_unique_and_types_are_real`
  - `every_source_the_app_uses_is_in_the_catalog`, com a lista de ids da Task 3;
  - `a_source_with_a_key_has_a_link_and_steps`, para as três.
- [ ] **Step 3: Run** `npx vitest run src` e `npm run check`. Commit: `feat: the catalog of every known source and each card's state`.

### Task 6: A aba Sources

**Files:**
- Create: `src/screens/settings/SourcesTab.svelte`, `src/screens/settings/SourcesTab.test.ts`
- Modify: `src/lib/state.svelte.ts` (`SETTINGS_TABS` e a rota), `src/screens/Settings.svelte`, `src/lib/strings.ts`, `scripts/smoke.mjs`

**Interfaces:**
- Consumes: `SOURCE_CATALOG`, `cardState`, `api.sourcesState/saveKey/removeKey/openLink`, `saveSettings` (para `sources_off` e `source_order`), `SlotList`.
- Produces: a aba `"sources"`, entre `"scores"` e `"data"`. A rota de ajustes ganha `source?: string`, para que Back volte do cartão aberto para a grade.

- [ ] **Step 1: A grade.**
  - No topo: busca por nome e frase, e dois filtros, tipo de mídia (os doze) e papel (Data, Import). Ao lado, a contagem do que aparece.
  - Cada cartão mostra o monograma, o nome, a frase, os tipos e o estado com ícone e texto.
  - Sem grupos: ordem alfabética.
- [ ] **Step 2: O cartão aberto.**
  - "What it gives", por tipo: cada item marcado "Works now", "Needs a key" ou "Not provided".
  - Para Source que o app usa e que pede chave:
    - um campo mascarado com rótulo;
    - "Get a key from {name}" (abre pelo `openLink`) e os passos;
    - Save e Remove (Remove pede confirmação com `Confirm`);
    - a data da última checagem e o último problema.
  - Para Source que o app usa: o interruptor "Use this source".
  - Para as outras: o motivo de "Not available", ou "Arrives in stage {X}", ou "Not planned".
- [ ] **Step 3: Ordem por tipo.** Uma seção "Source order" lista, para cada tipo com duas ou mais Sources em uso, a ordem com `SlotList`. Mudar salva `source_order`.
- [ ] **Step 4: Comportamento.**
  - Save anuncia o resultado numa região viva: "Saved.", ou "Saved, but {name} did not answer. It will be checked again.", ou o motivo da recusa.
  - Na recusa, o foco fica no campo e o texto digitado continua lá.
  - Depois do Save aceito, o campo se esvazia e mostra "A key is saved."
- [ ] **Step 5: Testes** (com `../../lib/api` falso):
  - `filters_by_type_and_role_and_searches_names`
  - `a_refused_key_shows_the_reason_and_keeps_focus_and_text`
  - `a_saved_key_turns_the_card_ready_and_clears_the_field`
  - `remove_asks_first`
  - `turning_a_source_off_saves_sources_off_and_shows_off`
  - `reordering_saves_source_order`
  - `back_from_an_open_card_returns_to_the_grid`
- [ ] **Step 6:** O smoke abre Settings › Sources e tira capturas da grade e de um cartão aberto (TMDB) no tema escuro, larguras normal e estreita. Ele não salva chave nenhuma.
- [ ] **Step 7:** Crítica rápida com a skill `impeccable`. Corrija o que ela achar e olhe as capturas. Run `npx vitest run src`, `npm run check`, `npx tauri build --no-bundle` e `node scripts/smoke.mjs`. Commit: `feat: Sources tab with every known source, keys and order per type`.

### Task 7: Créditos e README

**Files:**
- Modify: `src/screens/settings/AboutTab.svelte` (e o teste dele), `src/lib/strings.ts`, `README.md`

**Interfaces:**
- Consumes: `SOURCE_CATALOG[].credit`, `api.sourcesState`, `openLink`.

- [ ] **Step 1:** A aba About ganha "Credits". Ela lista o crédito de cada Source que o app usa e que está ligada, com link quando houver. Os créditos de paletas continuam onde estão. O do TMDB fica em texto até haver o logo aprovado.
- [ ] **Step 2:** O README ganha a seção "What Stage B adds". Ela diz o que passa a sair do computador (texto de busca, temas e códigos de obras, só pelo Rust, só para as Sources ligadas), que as chaves ficam no Gerenciador de Credenciais do Windows e nunca nas cópias, e que nenhuma chave é obrigatória.
- [ ] **Step 3: Testes:**
  - `credits_list_only_sources_in_use_and_on`
  - `the_imdb_sentence_is_exact`
- [ ] **Step 4: Run** `npx vitest run src` e `npm run check`. Commit: `feat: source credits in About; README says what leaves the computer`.
