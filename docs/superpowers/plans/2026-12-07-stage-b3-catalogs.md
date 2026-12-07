# Etapa B3: os Catalogs do IMDb, da Open Library e do manami, com busca local, plano de construção

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** quando a pessoa pede, o app baixa para o computador a cópia do IMDb (filme e série), da Open Library (livro) e do manami (anime). Com um Catalog baixado, a busca daquele tipo roda na máquina, e nada do que a pessoa busca sai dela. A Source ao vivo só é chamada para completar a obra escolhida, pelo código, ou quando o Catalog não acha nada. O Catalog se renova ao abrir o app, se a pessoa deixar.

**Architecture:** Um módulo novo, `src-tauri/src/catalog/`:
- `mod.rs`: as definições e a prateleira (`Shelf`), que sabe onde estão os arquivos, em que estado cada Catalog está e qual tarefa está rodando;
- `fetch.rs`: os downloads, que passam por `Fetch::stream`;
- `build.rs`: o arquivo novo, a leitura linha a linha e a troca;
- `imdb.rs`, `openlibrary.rs` e `manami.rs`: os importadores;
- `find.rs`: a busca local.

Cada Catalog é um arquivo SQLite próprio, `<data>/catalogs/<id>.db`, nunca anexado ao arquivo da lista. Uma tarefa (baixar, ler, indexar) roda numa thread própria, uma de cada vez, sem a trava da lista. A tela lê o andamento perguntando a cada segundo. A ordem de Sources (`sources/order.rs`) pergunta primeiro ao Catalog. Na adição, a linha do Catalog é a base, e as Sources ao vivo completam o que falta, pelo código.

**Tech Stack:** a do B2, mais `flate2 = "1"`. O `flate2` 1.1 já está no `Cargo.lock`, por causa do ureq e do zip, então nenhum pacote novo entra. O SQLite embutido do `libsqlite3-sys` 0.40 já vem com FTS5: o `build.rs` dele passa `-DSQLITE_ENABLE_FTS5`.

**Spec:** [2026-12-05-mylarplist-v2-design.md](../specs/2026-12-05-mylarplist-v2-design.md). Valem estas partes:
- "Catálogos baixados" (linhas 130-146);
- "Página de provedores": o cartão com tamanho, data e botões, e a frase do IMDb;
- "Dados": o arquivo separado, fora da cópia de segurança e da exportação;
- "Construção": o teste "a busca local num catálogo pequeno de exemplo".

Leia o [GLOSSARY](../../../GLOSSARY.md): Work, Source, Catalog, External Rating. O plano anterior é o [B2](2026-12-06-stage-b2-search-and-add.md).

## Formatos lidos

As páginas oficiais foram lidas em 2026-12-07. Nenhum arquivo de dados foi baixado. As fixtures são escritas à mão, no formato descrito.

- **IMDb**, em `https://developer.imdb.com/non-commercial-datasets/`, que redireciona para `data.imdb.com`:
  - Os arquivos ficam em `https://datasets.imdbws.com/<nome>`. São TSV em UTF-8 comprimidos com gzip, com uma linha de cabeçalho, e `\N` quer dizer vazio.
  - Campos usados:
    - `title.basics`: `tconst titleType primaryTitle originalTitle isAdult startYear endYear runtimeMinutes genres`;
    - `title.ratings`: `tconst averageRating numVotes`;
    - `title.episode`: `tconst parentTconst seasonNumber episodeNumber`;
    - `title.principals`: `tconst ordering nconst category job characters`;
    - `name.basics`: `nconst primaryName birthYear deathYear primaryProfession knownForTitles`.
  - O uso permitido é pessoal e não comercial.
  - **Não verificado:**
    - o separador das listas: a página não o diz, e o plano supõe vírgula;
    - a caixa dos valores de `titleType`: a página escreve "tvseries", e os dados usam camelCase. A comparação ignora a caixa.
- **Open Library**, em `https://openlibrary.org/developers/dumps`:
  - Os endereços são `https://openlibrary.org/data/ol_dump_{works,authors,ratings}_latest.txt.gz`.
  - Os arquivos principais têm 5 colunas separadas por tab: tipo, chave, revisão, data e JSON. Saem todo mês.
  - **Não verificado:**
    - o separador do arquivo de notas: o plano supõe tab, com as colunas Work Key, Edition Key (opcional), Rating e Date;
    - os campos do JSON de obra e de autor. Foram deduzidos de `works/<id>.json` ao vivo. O autor pode vir como `{"author":{"key":…}}` ou `{"key":…}`, e o importador aceita os dois;
    - para onde o redirecionamento leva. Segundo a pesquisa, vai para `archive.org/download/ol_dump_<data>/…` e depois para `ia*.us.archive.org`;
    - a licença, que a página não diz.
- **manami**, no README e nas releases do repositório `manami-project/anime-offline-database`:
  - O repositório foi arquivado em 4 jul 2026, e a última tag é `2026-27`.
  - Arquivos: `anime-offline-database.jsonl` (59,4 MB) e `.jsonl.zst` (5,75 MB).
  - A primeira linha do JSONL são metadados. Depois vem uma obra por linha, com `sources`, `title`, `type`, `episodes`, `status`, `animeSeason {season, year}`, `picture`, `thumbnail`, `duration`, `score`, `synonyms`, `studios`, `producers`, `relatedAnime` e `tags`.
  - A licença é ODbL 1.0 com DbCL 1.0.
  - **Não verificado:**
    - os campos da primeira linha;
    - "hentai" como a tag de conteúdo adulto;
    - os sites do redirecionamento do GitHub, supostos `objects.githubusercontent.com` e `release-assets.githubusercontent.com`.
- **Nos três:**
  - o tamanho do Catalog pronto e do rascunho são estimativas, a medir na primeira construção real feita pela pessoa;
  - não foi verificado se cada site aceita `Range` e manda `ETag`.

## Decisões deste plano

Cabem a quem constrói. Cada uma diz o que custa se estiver errada.

- **A busca no Catalog roda só no Enter, nunca enquanto a pessoa digita.** Rodaria sem nada sair do computador, mas há três motivos para esperar o Enter:
  - quando o Catalog não acha nada, o mesmo Enter passa a busca para a Source ao vivo, e isso nunca pode acontecer por tecla;
  - um gatilho só mantém a regra do B2, "só o Enter olha fora da sua lista", fácil de testar, e a busca não muda de jeito conforme haja um Catalog baixado ou não;
  - uma busca por começo de palavra num índice de dezenas de milhões de livros, a cada tecla, pesa no disco.

  "In your list" continua na hora. Se estiver errado, acrescenta-se depois uma chamada só ao Catalog, depois de uma pausa na digitação, mudando só a tela.
- **O Catalog responde primeiro, antes da ordem da pessoa.** Isso vale quando ele está baixado e a Source dele está ligada, porque a spec diz "a busca olha primeiro o catálogo".
  - Se ele não acha nada, ou não pode ser lido, a primeira Source ao vivo pronta responde, no mesmo Enter.
  - Achados que já estão na lista contam como achados: a busca não vai à Source ao vivo só para achar de novo as mesmas obras.
  - Cada tipo tem no máximo um Catalog: filme e série usam o IMDb, anime usa o manami, livro usa a Open Library.

  Se estiver errado, muda só `plan_catalog`.
- **O interruptor da Source vale para o Catalog dela**, porque é um cartão com um interruptor só. Com a Source desligada, o Catalog:
  - não é buscado;
  - não é renovado;
  - não pode ser baixado;
  - e uma tarefa dele em andamento para.

  O arquivo fica até a pessoa apagar.
- **Resultado do Catalog não tem miniatura** (`thumb: None`, capa desenhada). Baixar a imagem de cada resultado contaria ao site o que a pessoa buscou. A capa chega na adição, por quem completa.
- **Adicionar um resultado do Catalog:**
  - A linha do Catalog é a base.
  - Toda Source pronta do tipo que sabe completar é consultada, na ordem e em qualquer posição, porque o Catalog não tem capa nem sinopse.
  - A Open Library ao vivo completa o livro da Open Library pelo próprio código.
  - Se a linha sumiu (o Catalog foi apagado ou renovado entre a busca e a adição), a base começa vazia e quem completa preenche. Se o título continua vazio, a adição falha com "<Source> no longer has this work. Search again."
  - Sai só o código da obra escolhida, como no B2.

  Com uma resposta ao vivo, a regra do B2 fica: só completa quem vem depois na ordem. Um Catalog baixado nessa posição completa na máquina, pelo código, como a nota do IMDb numa série do TVmaze.
- **Um arquivo SQLite por Catalog**, em `<data>/catalogs/<id>.db`. A spec diz "um arquivo próprio" e não diz se é um para todos. Um por Catalog deixa cada um ser renovado e apagado sozinho.
  - O arquivo é construído como `<id>.next.db`, com um rascunho `<id>.scratch.db` anexado a ele (nunca à lista).
  - Só no fim ele é renomeado por cima do velho, com a trava de escrita da prateleira. O velho responde até a troca.
  - No Windows, um arquivo aberto não pode ser substituído. Por isso, quem lê segura a trava de leitura enquanto o arquivo está aberto.
- **Downloads** vão para `<data>/catalogs/downloads/<arquivo>.part`, com `<arquivo>.part.tag`, que guarda o ETag ou o Last-Modified.
  - Retomar usa `Range` com `If-Range`, e só quando há tag. Um 200 recomeça do zero. Um 416 recomeça uma vez, sem `Range`.
  - Cada chamada dura no máximo 10 minutos, porque o ureq não tem prazo por leitura, e assim uma conexão parada não segura a tarefa para sempre. Depois de um corte, o download continua sozinho. Ele desiste depois de 3 chamadas seguidas sem nenhum byte novo. Sem tag, o site não deixa retomar, e um corte encerra a tarefa com uma frase.
  - O arquivo está completo quando o tamanho bate com o total, se o total é conhecido. Aí ele é renomeado, sem o `.part`.
  - Depois de uma construção boa, os downloads do Catalog são apagados.
  - Parar guarda o `.part`. Delete apaga tudo.
  - Um arquivo completo que sobrou é reusado se for mais novo que o prazo de renovação do Catalog. No manami, é sempre reusado.

  Se 10 minutos for pouco para uma conexão lenta sem retomada, aumenta-se a constante.
- **O espaço em disco é conferido antes de começar**, com `GetDiskFreeSpaceExW` do `kernel32`, declarada à mão, sem crate nova. É o único `unsafe` do app.
  - Precisa: os bytes que faltam baixar, mais o Catalog estimado, mais o rascunho, mais 500 MB de folga.
  - Se o espaço livre não puder ser lido, segue.
  - Disco cheio no meio é dito com todas as letras. Conta como disco cheio: `ErrorKind::StorageFull`, os erros 112 e 39 do Windows e `SQLITE_FULL`.
  - O arquivo meio construído sai, e os downloads ficam.
- **IMDb:**
  - Guarda `movie` e `tvMovie` como filme, e `tvSeries` e `tvMiniSeries` como série, sem diferenciar caixa. Ficam fora curtas, episódios, especiais, vídeos e jogos.
  - O `id` é o número do `tt`, e o código é `format!("tt{:07}", id)`.
  - Episódios entram só como contagem, no `total`. As linhas de episódio chegam na etapa C.
  - `isAdult` marca adulto. Os gêneros são separados por vírgula.
  - A opção de elenco, `imdb_cast`, vem desligada e acrescenta `name.basics` e `title.principals` (cerca de 1,1 GB). Ela põe até 3 diretores como criador de filme e até 5 nomes com `category` igual a `actor` ou `actress` em `also`. Os dois entram na busca.
  - O IMDb não separa animação japonesa. Por isso `anime_like` é falso, e um anime pode aparecer em série quando o IMDb responde.
- **Open Library:**
  - Guarda as obras (`/type/work`; o `id` é o número do `OL…W`).
  - Cada obra leva até 3 nomes de autor, achados no arquivo de autores pelo rascunho, e o ano de `first_publish_date`.
  - As notas viram média em 5 e contagem, por obra.
  - O arquivo de edições não é baixado. Sinopse, capa, temas e páginas vêm da Open Library ao vivo, na adição.
- **manami usa o `.jsonl` (59,4 MB) em vez do `.jsonl.zst` (5,75 MB).** O zstd pediria uma crate nova, e o arquivo é baixado uma vez só, porque está parado. O cartão mostra 59 MB, não os 6 MB da spec. O endereço é fixo na tag `2026-27`.
  - O código próprio é o primeiro endereço de `sources`, sem `https://`.
  - Códigos de outras Sources: `myanimelist` vira `anime/<n>` e `kitsu` vira `anime/<n>`, só quando o `<n>` é número.
  - `synonyms` vai para `also`. `episodes` vira o total, e 0 vira nada. `animeSeason.year` vira o ano.
  - `tags` vira gêneros. Só os que batem com um tema sobrevivem, por `from_genres`.
  - O criador fica vazio, porque `studios` vem em minúscula.
  - É adulto se `tags` tem "hentai".
  - O `score` não vira External Rating, porque é uma média de outros sites e não a nota de um site.
- **Renovação ao abrir:**
  - O IMDb renova a cada 7 dias, a Open Library a cada 30, e o manami nunca.
  - Só renovam Catalogs já baixados, com `catalog_refresh` ligado (o padrão) e a Source ligada.
  - Roda uma tarefa por vez. As outras esperam na fila.
  - A tela lê o andamento perguntando `catalogs_state` a cada segundo enquanto há tarefa, sem eventos.
- **A oferta do Catalog aparece uma vez por Catalog**, guardada em `catalogs_offered`.
  - Ela só aparece quando a pessoa liga um tipo em Settings › Menu, como uma linha com "Download" e "Not now".
  - Ela nunca aparece na primeira abertura, nem com a Source desligada, nem com o Catalog já baixado.
- **Linhas ruins** são puladas e contadas. Linha acima de 4 MiB conta como ruim. A importação falha:
  - se as ruins passam de max(100, 1% das linhas);
  - se um cabeçalho é diferente do documentado;
  - ou se o gzip está cortado.

  Quando falha, o Catalog velho fica, e o arquivo baixado com problema é apagado, para vir de novo. O importador olha os bytes `1f 8b` do começo: um arquivo que chegou já descomprimido é lido como está.
- **Kitsu e Open Library ganham `lookup` pelo próprio código** e entram em `COMPLETE`. Por isso, o Kitsu passa a completar também um mangá adicionado pelo MangaDex que traga código do Kitsu. Isso custa uma consulta a mais, sem chave, e o freio do Kitsu cobre.
- **A nota do IMDb do Catalog** (origem `imdb`, sem `via`) e a do MDBList (origem `imdb`, `via` mdblist) disputam a mesma origem. Ganha a que vem antes na ordem, por `merge`. Na ordem padrão de filme e de série, o IMDb vem antes do MDBList.
- **Importação:**
  - O arquivo novo usa `journal_mode=OFF` e `synchronous=OFF`, porque, se o app cair, ele é jogado fora de qualquer jeito.
  - Grava 50 000 linhas por transação e olha o pedido de parar entre os lotes.
  - O índice FTS5 é montado no fim, com `'rebuild'`.
  - Parar marca a bandeira e chama `InterruptHandle::interrupt()`.
  - Quem lê abre o arquivo só para leitura.
- **Busca local:**
  - As palavras são sequências de letras e números Unicode, em minúscula, até 8. Sem palavra, não há resultado.
  - Cada palavra é buscada inteira. A última também é buscada como começo de palavra, se tem 3 caracteres ou mais, porque um começo de 1 ou 2 letras em dezenas de milhões de linhas é lento.
  - O tokenizador `unicode61 remove_diacritics 2` ignora acento e caixa.
  - Os filtros são o tipo e, salvo pedido, o conteúdo adulto.
  - A busca pega os 200 melhores por `bm25`. Depois ordena: título exato primeiro (por `fold`), depois mais votos. Devolve 20.

## Global Constraints

- Toda frase da tela em inglês, em `src/lib/strings.ts`. Nomes das Sources vêm de `src/lib/sources.ts`. Nenhum texto visível escrito dentro de um componente.
- Nomes no código seguem o GLOSSARY: Work, Media Type, Source, Catalog, Topic, External Rating. Não use provider, API ou dump em nomes. O nome do arquivo baixado, como `ol_dump_works_latest.txt.gz`, é o do site e fica.
- **Só o Rust fala com a internet**, e todo download passa por `Fetch::stream`: só `https`, só os sites da lista do Catalog (o redirecionamento também), com limite de tamanho por arquivo, retomável e com parada. A CSP não muda.
- **Nada é baixado sem a pessoa pedir**, exceto a renovação de um Catalog que ela já baixou e não desligou.
- **Nada tirado de um Catalog sai do computador.** Resultados, títulos e listas do Catalog nunca vão a site nenhum. Na adição sai só o código da obra escolhida, como no B2.
- Os Catalogs ficam em `<data>/catalogs/`. Nunca entram na cópia de segurança, na exportação, no repositório ou num `ATTACH` do arquivo da lista.
- **Nenhuma trava da lista durante um download, uma importação ou uma busca no Catalog.** A busca roda em `spawn_blocking`, e as tarefas rodam numa thread própria.
- Uma trava envenenada continua funcionando (`unwrap_or_else(|e| e.into_inner())`), como em `a_poisoned_lock_still_works`.
- **Testes nunca usam a internet nem dados reais.** As fixtures são amostras pequenas, escritas à mão no formato real de cada arquivo, e comprimidas na hora do teste. Nenhum teste baixa um arquivo de dados.
- O smoke roda com `MYLARPLIST_OFFLINE=1` e não baixa nada.
- O IMDb só é baixado quando a pessoa pede, para uso pessoal. A frase de crédito do IMDb continua no cartão e em About.
- Nenhuma chave e nenhum caminho pessoal no repositório. `flate2` é a única dependência nova. TypeScript fixo em `^6.0.3`.
- Não copie código de Yamtrack, Floppy, Ryot, Watcharr ou MediaTracker (GPL/AGPL). Use só as ideias.
- Tudo funciona só com teclado, com foco visível e posto de propósito depois de uma mudança, e respeita `prefers-reduced-motion`. Estado nunca só por cor. A barra de andamento tem texto.
- Antes de editar tela, leia `.claude/skills/impeccable/reference/craft-floor.md`. Reuse os tokens e as partes do app (`Icon`, `Cover`, `Confirm`, `.btn`, `.field`).
- Testes de tela: `npx vitest run src`. Rust: `cargo test --manifest-path src-tauri/Cargo.toml`. No Git Bash, rode antes `export PATH="$HOME/.cargo/bin:$PATH"`.
- Não instale o programa. Rode-o só por `node scripts/smoke.mjs`. Uma tarefa, um commit ou mais, nunca `push`.

## Review Focus

1. **Um download cortado no meio** só retoma se o arquivo do site é o mesmo (`If-Range`); senão, recomeça. Depois de 3 chamadas sem byte novo, desiste e guarda o pedaço. O Catalog velho continua respondendo o tempo todo. Testes nas Tasks 1, 2 e 7.
2. **Um disco que enche:** a tarefa é recusada antes de começar, ou para dizendo isso com clareza. O arquivo meio construído sai, e o Catalog velho e os downloads ficam. Testes nas Tasks 2, 3 e 7.
3. **Uma linha malformada ou um formato que mudou:** a linha é pulada. Um cabeçalho diferente, linhas ruins demais ou um gzip cortado mantêm o Catalog velho e fazem o arquivo vir de novo. Testes nas Tasks 3, 4 e 7.
4. **O app fechado ou a tarefa parada durante uma importação:** o `next.db` e o rascunho são apagados, agora ou na próxima abertura, e o Catalog velho continua respondendo. Testes nas Tasks 2, 3 e 7.
5. **Um Catalog e uma Source ao vivo discordam de um código.** O código do Catalog fica, e a obra é gravada uma vez só. Obras da lista não são achadas de novo por nenhum dos seus códigos. Testes nas Tasks 5 e 6.

## Estrutura de arquivos

```
src-tauri/
  Cargo.toml                    + flate2 = "1"
  src/net.rs                    + Fetch::stream, Opened, host_allowed, next_hop; Recorded::serving
  src/catalog/mod.rs     (novo) CatalogDef, CATALOGS, Shelf, CatalogState, CatalogError, a fila de tarefas
  src/catalog/fetch.rs   (novo) fetch_file, espaço em disco
  src/catalog/build.rs   (novo) begin, Lines, Tally, batch, finish
  src/catalog/{imdb,openlibrary,manami}.rs  (novos) importadores
  src/catalog/find.rs    (novo) search, details, lookup
  src/catalog/job.rs     (novo) run_job, is_due
  src/sources/order.rs          Catalog primeiro; Base e Fill
  src/sources/{kitsu,openlibrary}.rs  + lookup
  src/sources/text.rs           + fold (vindo dos testes de order.rs)
  src/settings.rs               + catalog_refresh, imdb_cast, catalogs_offered
  src/commands.rs  src/lib.rs   AppState.shelf; catalogs_state, download_catalog, cancel_catalog, delete_catalog
  tests/fixtures/catalogs/      (novo) amostras escritas à mão, com README
  tests/fixtures/net/           + tvmaze-show-other-imdb.json
src/
  lib/api.ts  lib/types.ts  lib/strings.ts  lib/sources.ts
  screens/settings/CatalogSection.svelte (novo, + teste)
  screens/settings/SourcesTab.svelte  screens/settings/MenuTab.svelte  screens/Search.svelte
scripts/smoke.mjs
README.md
```

---

### Task 1: Rede: baixar um arquivo grande

**Files:**
- Modify: `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/src/net.rs`

**Interfaces:**
- Produces, em `net.rs`:
  - `pub struct Opened { pub restart: bool, pub tag: Option<String>, pub total: Option<u64>, pub body: Box<dyn Read + Send> }`:
    - `restart`: o corpo começa no byte 0, e o pedaço guardado deve ser esvaziado;
    - `tag`: o validador para guardar. `None` quer dizer que não dá para retomar;
    - `total`: o tamanho do arquivo inteiro, quando se sabe.
  - `Fetch` ganha `fn stream(&self, url: &str, hosts: &[&str], from: u64, tag: Option<&str>) -> Result<Opened, NetError>`, com corpo padrão `Err(NetError::Refused)`, para `Same` e os `Spy` dos testes continuarem compilando.
  - `pub fn host_allowed(host: &str, hosts: &[&str]) -> bool`: igual, sem diferenciar caixa. Uma entrada que começa com "." vale para os subdomínios e não para o domínio puro.
  - `pub fn next_hop(current: &str, location: &str, hosts: &[&str]) -> Result<String, NetError>` aceita dois casos:
    - um endereço `https` absoluto num site da lista;
    - um caminho que começa com `/`, juntado à origem atual.

    Qualquer outro volta `Refused`.
  - `fn content_range(v: &str) -> Option<(u64, Option<u64>)>` lê "bytes a-b/total" e "bytes a-b/*".
  - `Web::stream`:
    - Offline, volta `NoAnswer` sem tocar na rede. Usa `require_https`, `host_allowed` e o freio do site.
    - Manda `Accept-Encoding: identity`. Manda `Range: bytes=<from>-` e `If-Range: <tag>` só quando `from > 0` e há tag.
    - Usa `max_redirects(0)` e segue até 5 redirecionamentos à mão, cada um por `next_hop`.
    - Usa `timeout_global` de 10 minutos e lê o corpo por `into_reader()`, sem o limite de 16 MB.
    - 200 marca `restart`. 206 confere que o começo do `Content-Range` é `from`; se não for, volta `Unreadable`. 416 volta `Status(416)` e 429 volta `Busy`, sem esperar.
    - `tag` é o ETag ou, na falta dele, o Last-Modified. Fica `None` quando a resposta tem `Content-Encoding`, ou quando um 200 não traz `Accept-Ranges: bytes`.
    - `total` vem do `Content-Range` (206) ou do `Content-Length` (200). Fica `None` com `Content-Encoding`, porque aí o tamanho escrito não bate com o anunciado.
  - Em `Recorded` (só nos testes):
    - `pub fn serving(self, url: &str, served: Served) -> Self`, com `pub struct Served { pub file: &'static str, pub gzip: bool, pub ranges: bool, pub tag: Option<&'static str>, pub cuts: &'static [u64] }`. O `file` é relativo a `tests/fixtures`, e `gzip` comprime na hora.
    - Uma chamada com `from > 0`, `ranges` ligado e a mesma tag recebe 206 a partir de `from`. As outras recebem 200 desde o 0.
    - A chamada de número i quebra o corpo com um erro de leitura no byte absoluto `cuts[i]`, se existe.
    - Recusa site fora de `hosts`, e entra em pânico com endereço não servido.
    - `pub fn streamed(&self) -> Vec<(String, u64, Option<String>)>` registra endereço, `from` e tag de cada chamada.

- [ ] **Step 1: Testes primeiro:**
  - `hosts_match_exactly_or_by_a_dotted_suffix`: `ia800.us.archive.org` passa por `.archive.org`; `archive.org` não passa só por `.archive.org`; `evilarchive.org` não passa.
  - `a_redirect_must_stay_https_and_on_an_allowed_host`
  - `a_relative_redirect_keeps_the_origin`
  - `content_range_gives_the_start_and_the_total`
  - `offline_streams_nothing`
  - `a_fetch_that_cannot_stream_refuses`
  - `recorded_serves_a_range_only_with_the_same_tag`
- [ ] **Step 2: Implemente.** Acrescente `flate2 = "1"` em `[dependencies]`. Confira com `git diff src-tauri/Cargo.lock` que nenhum pacote novo entrou: só a linha `flate2` na lista do pacote `mylarplist`.
- [ ] **Step 3: Run** `cargo test`. Commit: `feat: net streams big files with resume, a size cap and checked redirects`.

### Task 2: A prateleira dos Catalogs e o download

**Files:**
- Create: `src-tauri/src/catalog/mod.rs`, `src-tauri/src/catalog/fetch.rs`
- Modify: `src-tauri/src/lib.rs` (`mod catalog`), `src-tauri/src/backup.rs` (só um teste)

**Interfaces:**
- Produces, em `catalog/mod.rs`:
  - `pub struct FileDef { pub name: &'static str, pub url: &'static str, pub approx: u64, pub cap: u64, pub cast: bool }`. `cast` marca os arquivos da opção de elenco.
  - `pub struct CatalogDef { pub id: &'static str, pub types: &'static [MediaType], pub files: &'static [FileDef], pub hosts: &'static [&'static str], pub refresh_days: Option<i64>, pub built_approx: u64, pub cast_built_approx: u64, pub scratch_approx: u64 }`. O `id` é o da Source.
  - `pub static CATALOGS: [CatalogDef; 3]`, nesta ordem de arquivos (a ordem do download):

    | Catalog | Arquivo | Tamanho | Limite |
    |---|---|---|---|
    | `imdb` | `title.basics.tsv.gz` | 232 MB | 1 GB |
    | `imdb` | `title.ratings.tsv.gz` | 9 MB | 100 MB |
    | `imdb` | `title.episode.tsv.gz` | 56 MB | 500 MB |
    | `imdb`, elenco | `name.basics.tsv.gz` | 314 MB | 1,5 GB |
    | `imdb`, elenco | `title.principals.tsv.gz` | 794 MB | 3 GB |
    | `openlibrary` | `ol_dump_ratings_latest.txt.gz` | 5 MB | 100 MB |
    | `openlibrary` | `ol_dump_authors_latest.txt.gz` | 0,5 GB | 2 GB |
    | `openlibrary` | `ol_dump_works_latest.txt.gz` | 2,9 GB | 8 GB |
    | `manami` | `anime-offline-database.jsonl` | 59,4 MB | 300 MB |

    - Endereços:
      - IMDb: `https://datasets.imdbws.com/<nome>`;
      - Open Library: `https://openlibrary.org/data/<nome>`;
      - manami: `https://github.com/manami-project/anime-offline-database/releases/download/2026-27/anime-offline-database.jsonl`.
    - Sites:
      - IMDb: `datasets.imdbws.com`;
      - Open Library: `openlibrary.org`, `archive.org` e `.archive.org`;
      - manami: `github.com`, `objects.githubusercontent.com` e `release-assets.githubusercontent.com`.
    - Prazos: 7 dias no IMDb, 30 na Open Library, nunca no manami.
    - Estimativas (Catalog pronto / rascunho): IMDb 0,3 GB, mais 0,3 GB com elenco / 1 GB com elenco; Open Library 4 GB / 1 GB; manami 40 MB / nada.
  - `pub fn def(id: &str) -> Option<&'static CatalogDef>` e `pub fn for_type(t: MediaType) -> Option<&'static CatalogDef>`.
  - `pub struct Shelf { dir: PathBuf, files: RwLock<()>, jobs: Mutex<Jobs> }`. `Jobs` fica vazio até a Task 7. Métodos:
    - `pub fn new(dir: PathBuf) -> Shelf` cria `dir` e `dir/downloads`;
    - `pub fn tidy(&self)` apaga `*.next.db`, `*.scratch.db` e os `-journal` deles, e guarda os downloads;
    - `pub fn path(&self, id: &str) -> PathBuf`;
    - `pub fn installed(&self, id: &str) -> Option<Installed>` lê `meta` com a trava de leitura;
    - `pub fn partial_bytes(&self, def: &CatalogDef) -> u64`;
    - `pub fn delete(&self, id: &str) -> Result<(), CatalogError>` apaga o `.db`, os downloads e os pedaços, com a trava de escrita. Volta `Busy` se há tarefa daquele Catalog;
    - `pub fn state(&self, cast: bool) -> Vec<CatalogState>`.
  - `#[derive(Serialize)] pub struct Installed { pub bytes: u64, pub built_at: NaiveDateTime, pub cast: bool }`
  - `#[derive(Serialize)] pub struct JobView { pub step: Step, pub done: u64, pub total: Option<u64> }` e `pub enum Step { Waiting, Download, Read, Index, Stopping }`, em snake_case.
  - `#[derive(Serialize)] pub struct CatalogState { pub id: &'static str, pub installed: Option<Installed>, pub partial_bytes: u64, pub download_bytes: u64, pub need_bytes: u64, pub job: Option<JobView>, pub problem: Option<String>, pub refresh_days: Option<i64> }`. `download_bytes` soma os arquivos, com os do elenco quando `cast`. `need_bytes` é `room_needed`.
  - `#[derive(Debug, thiserror::Error)] pub enum CatalogError`, com frases em inglês. Nenhuma frase leva endereço, caminho ou texto vindo de um site:
    - `NoRoom { need, free }`: "This needs about {need} free on the disk, and there is {free}.";
    - `DiskFull`: "The disk filled up, so the Catalog was not changed. What was downloaded is kept; free some space and try again.";
    - `Net(&'static str, NetError)`: "{site} did not answer. What arrived is kept, and the next try picks up from there.";
    - `NoResume(&'static str)`: "{site} does not let a download resume, and the file did not arrive in one go.";
    - `Refused(&'static str)`: "{site} sent the download somewhere the app does not trust, so it stopped.";
    - `TooBig(&'static str)`: "{file} is far bigger than expected, so it was not kept.";
    - `BadFile(&'static str)`: "{file} did not read as expected, so the Catalog was not changed. It will be downloaded again next time.";
    - `Stopped`: "Stopped. What arrived is kept for next time.";
    - `Busy`: "That Catalog is already being downloaded.";
    - `Off(&'static str)`: "Turn {Source} on first.";
    - `Unreadable(&'static str)`: "The {Source} Catalog could not be read. Download it again in Settings › Sources.";
    - `Write(String)`: "The Catalog could not be written: {..}", com o texto do erro de disco ou do SQLite e nunca o caminho.
- Produces, em `catalog/fetch.rs`:
  - `pub fn fetch_file(f: &dyn Fetch, def: &CatalogDef, file: &FileDef, downloads: &Path, stop: &AtomicBool, progress: &dyn Fn(u64, Option<u64>), now: SystemTime) -> Result<PathBuf, CatalogError>`. Segue a decisão "Downloads", e mais:
    - copia em blocos de 64 KiB, olhando `stop` a cada bloco;
    - passar de `file.cap` apaga o pedaço e volta `TooBig`;
    - um erro de escrita de disco cheio volta `DiskFull`.
  - `pub fn room_needed(def: &CatalogDef, cast: bool, downloads: &Path) -> u64`
  - `pub fn check_room(need: u64, free: Option<u64>) -> Result<(), CatalogError>`, com 500 MB de folga.
  - `pub fn free_bytes(dir: &Path) -> Option<u64>`: no Windows, por `GetDiskFreeSpaceExW`; nos outros sistemas, `None`.
  - `pub fn is_disk_full(e: &io::Error) -> bool` e `pub fn sql_full(e: &rusqlite::Error) -> bool`.

- [ ] **Step 1: Testes primeiro** (com `Recorded::serving` e pasta temporária; os bytes servidos podem ser qualquer fixture de `tests/fixtures/net`):
  - `a_cut_download_resumes_from_where_it_stopped`: o segundo pedido sai com `from` igual ao tamanho do pedaço e a tag guardada.
  - `a_changed_file_starts_over`: o pedaço tem a tag "old", o site tem "new", vem 200 e o arquivo final é o novo inteiro.
  - `a_site_without_ranges_starts_over_and_a_cut_without_a_tag_fails`
  - `a_file_over_its_cap_is_dropped`
  - `three_calls_in_a_row_with_no_new_byte_give_up_and_keep_the_part`
  - `stop_keeps_the_part`
  - `a_complete_download_younger_than_the_period_is_reused`: nenhum pedido sai. Um mais velho é baixado de novo.
  - `room_needed_counts_what_is_left_to_download_and_build`
  - `no_room_says_how_much_is_needed`
  - `disk_full_errors_are_recognized`: `StorageFull`, os erros 112 e 39 e `SQLITE_FULL`.
  - `tidy_removes_half_built_files_and_keeps_downloads`
  - `delete_frees_the_catalog_and_its_downloads`
  - `every_catalog_belongs_to_a_source_of_its_types`: o `id` está em `SOURCES`, e os tipos batem.
  - `the_backup_never_holds_a_catalog`, em `backup.rs`: com um `catalogs/imdb.db` na pasta de dados, o zip não tem nenhuma entrada `catalogs/`. A exportação (`export_list`) só lê o banco da lista; confira isso lendo o código, sem teste novo.
- [ ] **Step 2: Implemente.** O bloco `extern "system"` de `GetDiskFreeSpaceExW` fica atrás de `#[cfg(windows)]`, com um comentário de uma linha que diz por que não usa crate.
- [ ] **Step 3: Run** `cargo test`. Commit: `feat: the Catalog shelf downloads with room checks, resume and stop`.

### Task 3: Construir um Catalog, e o IMDb

**Files:**
- Create: `src-tauri/src/catalog/build.rs`, `src-tauri/src/catalog/imdb.rs`, `src-tauri/tests/fixtures/catalogs/README.md`, `src-tauri/tests/fixtures/catalogs/imdb/{title.basics,title.ratings,title.episode,name.basics,title.principals}.tsv`

**Interfaces:**
- Produces, em `catalog/build.rs`:
  - `pub const SCHEMA: &str`:
    ```sql
    CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID; -- built_at, cast
    CREATE TABLE work (id INTEGER PRIMARY KEY, media_type TEXT NOT NULL, title TEXT NOT NULL,
      original_title TEXT, year INTEGER, creator TEXT NOT NULL DEFAULT '', also TEXT NOT NULL DEFAULT '',
      genres TEXT NOT NULL DEFAULT '', total INTEGER, rating REAL, votes INTEGER, adult INTEGER NOT NULL DEFAULT 0);
    CREATE TABLE code (source TEXT NOT NULL, code TEXT NOT NULL, work INTEGER NOT NULL, PRIMARY KEY (source, code)) WITHOUT ROWID;
    CREATE INDEX code_work ON code (work);
    CREATE VIRTUAL TABLE work_text USING fts5(title, original_title, creator, also,
      content='work', content_rowid='id', tokenize='unicode61 remove_diacritics 2');
    ```
    - No IMDb e na Open Library, o código sai do `id`, e `code` fica vazia.
    - No manami, `code` guarda o código próprio (`source = 'manami'`) e os do MyAnimeList e do Kitsu.
    - `genres` e `also` guardam um valor por linha, separados por `\n`.
  - `pub struct Build { pub conn: Connection, … }`:
    - `pub fn begin(dir: &Path, id: &'static str) -> Result<Build, CatalogError>`: apaga sobras, cria `<id>.next.db` com `SCHEMA` e as pragmas, e anexa `<id>.scratch.db` como `scratch`;
    - `pub fn interrupt_handle(&self) -> InterruptHandle`.
  - `pub struct Lines`:
    - `pub fn open(path: &Path, header: Option<&str>) -> Result<Lines, CatalogError>` olha `1f 8b` e usa `MultiGzDecoder` ou o arquivo puro, com um buffer de 1 MiB. Com `header`, a primeira linha tem de ser igual a ele; se não for, volta `BadFile`;
    - `pub fn next_line(&mut self) -> Result<Option<&str>, CatalogError>` pula e conta linha acima de 4 MiB ou fora do UTF-8. Um gzip cortado volta `BadFile`;
    - `pub fn read_bytes(&self) -> u64` dá os bytes do arquivo já lidos, para o andamento;
    - `pub fn tally(&self) -> Tally`.
  - `pub struct Tally { pub lines: u64, pub bad: u64 }`, com `pub fn check(&self, file: &'static str) -> Result<(), CatalogError>` pela regra de max(100, 1%).
  - `pub struct Ctx<'a> { pub stop: &'a AtomicBool, pub progress: &'a dyn Fn(Step, u64, Option<u64>) }`
  - `pub fn batch(conn: &Connection, lines: &mut Lines, file: &'static str, ctx: &Ctx, row: impl FnMut(&Connection, &str) -> Result<bool, CatalogError>) -> Result<(), CatalogError>`:
    - `row` devolve `false` para uma linha ruim, que é contada;
    - abre e fecha uma transação a cada 50 000 linhas e olha `stop` entre elas;
    - no fim, chama `tally().check(file)`.

    Os três importadores usam só isso.
  - `pub fn finish(build: Build, shelf: &Shelf, meta: &[(&str, &str)], now: NaiveDateTime) -> Result<(), CatalogError>`:
    1. monta o índice com `INSERT INTO work_text(work_text) VALUES('rebuild')`;
    2. grava `built_at` e `meta`;
    3. solta o rascunho e apaga o arquivo dele;
    4. fecha a conexão;
    5. com a trava de escrita, renomeia `<id>.next.db` para `<id>.db`.

    Qualquer erro apaga `next.db` e o rascunho.
- Produces, em `catalog/imdb.rs`:
  - `pub fn import(build: &Build, files: &HashMap<&'static str, PathBuf>, cast: bool, ctx: &Ctx) -> Result<(), CatalogError>`, nesta ordem:
    1. `title.basics` grava as obras dos tipos guardados. `original_title` só entra quando difere do título.
    2. `title.ratings` atualiza `rating` e `votes` das obras guardadas.
    3. `title.episode` conta os episódios por `parentTconst` numa tabela do rascunho e põe a contagem em `total` das séries.
    4. Só com `cast`:
       - `name.basics` vai para uma tabela do rascunho;
       - `title.principals`, só das obras guardadas, põe os diretores (até 3, por `ordering`) em `creator` dos filmes e os atores e atrizes (até 5) em `also`.
  - Os cabeçalhos exatos são constantes, um por arquivo, iguais à seção "Formatos lidos".
  - `pub fn code_of(id: i64) -> String` e `pub fn id_of(code: &str) -> Option<i64>`.
- Fixtures em `tests/fixtures/catalogs/imdb/`: texto puro, de 5 a 15 linhas por arquivo, escritas à mão. O teste comprime em gzip numa pasta temporária. Elas cobrem:
  - Breaking Bad (`tt0903747`, `tvSeries`, 3 episódios), para casar com as fixtures do TVmaze;
  - um filme com título original acentuado diferente do título;
  - um `tvMovie` e uma `tvMiniSeries`;
  - um curta e um episódio, que ficam fora;
  - um filme adulto inventado;
  - um título com aspas;
  - uma linha com uma coluna a menos;
  - um ano `\N`.
- `tests/fixtures/catalogs/README.md` diz que as amostras são escritas à mão no formato documentado, nunca tiradas dos arquivos de dados. Também diz qual teste usa cada uma.

- [ ] **Step 1: Testes primeiro:**
  - `imdb_keeps_movies_and_series_with_ratings_and_episode_counts`
  - `titles_with_quotes_and_accents_are_kept_as_they_are`
  - `a_malformed_line_is_skipped_and_counted`
  - `too_many_bad_lines_fail_and_change_nothing`
  - `a_changed_header_fails_and_changes_nothing`
  - `a_plain_file_reads_like_a_gzipped_one`
  - `a_cut_gzip_is_a_bad_file`
  - `a_line_over_4_mib_counts_as_bad`
  - `the_cast_option_fills_directors_and_actors`
  - `stop_during_import_drops_the_next_file`, por `stop` e por `interrupt()`
  - `the_old_catalog_answers_until_the_new_one_is_swapped_in`
  - `a_full_disk_while_building_drops_the_next_file`: simule com `PRAGMA max_page_count` baixo no `next.db`, o que dá `SQLITE_FULL`.
- [ ] **Step 2: Implemente.**
- [ ] **Step 3: Run** `cargo test`. Commit: `feat: build Catalog files, and import the IMDb data files`.

### Task 4: Open Library e manami

**Files:**
- Create: `src-tauri/src/catalog/openlibrary.rs`, `src-tauri/src/catalog/manami.rs`, `src-tauri/tests/fixtures/catalogs/openlibrary/{ol_dump_authors,ol_dump_works,ol_dump_ratings}.txt`, `src-tauri/tests/fixtures/catalogs/manami/anime-offline-database.jsonl`
- Modify: `src-tauri/tests/fixtures/catalogs/README.md`

**Interfaces:**
- Consumes: `Build`, `Lines`, `batch`, `Ctx` (Task 3).
- Produces, em `catalog/openlibrary.rs`:
  - `pub fn import(build: &Build, files: &HashMap<&'static str, PathBuf>, ctx: &Ctx) -> Result<(), CatalogError>`, nesta ordem:
    1. Autores: as linhas `/type/author` vão para o rascunho como (número do `OL…A`, `name`).
    2. Obras: as linhas `/type/work` gravam `id`, `title`, até 3 nomes de autor e `year_of(first_publish_date)`. Aceita `authors[].author.key` e `authors[].key`.
    3. Notas: somam e contam por obra no rascunho, e depois põem a média em `rating` e a contagem em `votes`.
  - Linha de outro tipo (`/type/redirect`, `/type/delete`) é pulada sem contar como ruim. Linha sem 5 colunas, com JSON ilegível ou obra sem título conta como ruim.
  - `pub fn code_of(id: i64) -> String` (`OL{id}W`) e `pub fn id_of(code: &str) -> Option<i64>`.
- Produces, em `catalog/manami.rs`:
  - `pub fn import(build: &Build, files: &HashMap<&'static str, PathBuf>, ctx: &Ctx) -> Result<(), CatalogError>`, seguindo a decisão "manami".
  - A primeira linha é pulada quando não tem `sources`. Uma linha sem `sources` ou sem `title` conta como ruim.
- Fixtures:
  - Open Library: 3 autores, 6 obras e 8 notas. As obras incluem:
    - Dune (`OL893414W`), para casar com as fixtures ao vivo;
    - uma obra com autor no formato `{"key":…}`;
    - uma sem `first_publish_date`;
    - um `/type/redirect`;
    - uma linha com JSON quebrado.
  - manami: a linha de metadados e 7 obras, entre elas:
    - One Piece, com `https://kitsu.app/anime/12` e `https://myanimelist.net/anime/21`, para casar com `kitsu-anime-one-piece.json`;
    - uma obra com Kitsu por apelido em vez de número;
    - uma com a tag "hentai";
    - uma com `episodes` 0 e `year` nulo;
    - uma com sinônimos acentuados.

- [ ] **Step 1: Testes primeiro:**
  - `open_library_keeps_works_with_authors_year_and_ratings`
  - `an_author_written_either_way_is_found`
  - `lines_of_other_types_are_skipped_but_not_counted_as_bad`
  - `manami_skips_the_first_line_and_keeps_codes_synonyms_and_episodes`
  - `a_kitsu_slug_is_not_a_code`
  - `hentai_marks_adult`
  - `a_manami_score_is_not_an_external_rating`
- [ ] **Step 2: Implemente.**
- [ ] **Step 3: Run** `cargo test`. Commit: `feat: import the Open Library dumps and the manami database`.

### Task 5: A busca no Catalog

**Files:**
- Create: `src-tauri/src/catalog/find.rs`
- Modify: `src-tauri/src/sources/text.rs` (recebe `fold`), `src-tauri/src/sources/order.rs` (os testes passam a usar `text::fold`)

**Interfaces:**
- Consumes: `Shelf`, os importadores e as fixtures (Tasks 2 a 4); `Found`, `Details`, `text::rating`.
- Produces, em `sources/text.rs`: `pub fn fold(text: &str) -> String`, o mesmo de hoje nos testes de `order.rs`, movido.
- Produces, em `catalog/find.rs`:
  - `pub struct Hit { pub found: Found, pub codes: Vec<(String, String)> }`. `found.source` é o `id` do Catalog. `found.thumb` é sempre `None`, e `anime_like` é sempre falso. `codes` traz os do MyAnimeList e do Kitsu, no manami.
  - `pub fn search(shelf: &Shelf, def: &CatalogDef, t: MediaType, text: &str, adult: bool) -> Result<Vec<Hit>, CatalogError>`, pela decisão "Busca local". O texto nunca entra cru na expressão do `MATCH`: só entram as palavras, cada uma entre aspas.
  - `pub fn details(shelf: &Shelf, def: &CatalogDef, t: MediaType, code: &str) -> Result<Option<Details>, CatalogError>`:
    - lê `title`, `original_title`, `year`, `creator`, `genres`, `total` e `codes`, com sinopse vazia e sem capa;
    - a nota do IMDb sai como `rating("imdb", r, 10, votes, None)`;
    - a da Open Library sai como `rating("openlibrary", r, 5, votes, None)`;
    - o manami não tem nota.
  - `pub fn lookup(shelf: &Shelf, def: &CatalogDef, t: MediaType, codes: &[(String, String)]) -> Result<Option<Details>, CatalogError>`:
    - o IMDb acha pelo código `imdb`;
    - a Open Library acha pelo código `openlibrary`;
    - o manami acha pelo código `myanimelist` ou `kitsu`, na tabela `code`.
  - Um Catalog que não está baixado, ou não abre, volta `Unreadable`. Quem chama trata isso como "não pode ser lido".
  - Só nos testes: `pub fn shelf_with(ids: &[&str]) -> (tempfile::TempDir, Shelf)`. Ela constrói os Catalogs pedidos a partir das fixtures, pelos importadores, e a Task 6 a usa.

- [ ] **Step 1: Testes primeiro** (esta é a "busca local num catálogo pequeno de exemplo" da spec):
  - `search_ignores_case_and_accents`: "amelie" acha "Amélie".
  - `the_last_word_is_also_a_prefix_when_it_has_three_letters`
  - `the_exact_title_comes_first_then_the_most_voted`
  - `adult_works_stay_hidden_unless_asked`
  - `only_the_asked_type_is_found`
  - `odd_text_never_breaks_the_query`: aspas, `*`, `NEAR`, `-`, `^`, `:`, parênteses, emoji, só espaços e texto enorme. Nenhum dá erro, e os vazios não acham nada.
  - `details_read_a_row_with_its_rating_and_codes`
  - `lookup_finds_imdb_by_its_code_and_manami_by_mal_or_kitsu`
  - `results_carry_no_thumbnail`
  - `a_catalog_that_is_not_there_is_an_error_not_a_panic`
- [ ] **Step 2: Implemente.** A leitura abre o arquivo com `SQLITE_OPEN_READ_ONLY` e segura a trava de leitura até fechar a conexão.
- [ ] **Step 3: Run** `cargo test`. Commit: `feat: search a Catalog on this computer`.

### Task 6: A ordem de Sources com Catalogs

**Files:**
- Create: `src-tauri/tests/fixtures/net/tvmaze-show-other-imdb.json`, escrita à mão a partir de `tvmaze-show-breaking-bad.json`, com outro `id` e outro `externals.imdb`
- Modify: `src-tauri/src/sources/order.rs`, `src-tauri/src/sources/kitsu.rs`, `src-tauri/src/sources/openlibrary.rs`, `src-tauri/src/commands.rs` (+ os dois testes que montam `AppState`), `src-tauri/src/lib.rs`, `src-tauri/tests/fixtures/net/README.md`, `src/lib/types.ts`

**Interfaces:**
- Consumes: `catalog::{for_type, def, Shelf}`, `find::{search, details, lookup, Hit}`, `shelf_with` (Tasks 2 e 5).
- Produces:
  - `kitsu::lookup` e `openlibrary::lookup`, com a assinatura de `Lookup`. Cada uma acha o próprio código em `codes` e chama `details`. Sem o código, volta `Ok(None)`. `COMPLETE` passa a ter 6 entradas.
  - `pub fn plan_catalog(settings: &Settings, shelf: &Shelf, t: MediaType) -> Option<&'static CatalogDef>` devolve o Catalog do tipo quando a Source está ligada e o Catalog está baixado.
  - `pub fn finish_catalog_search(conn: &Connection, hits: Vec<Hit>) -> Result<Vec<Found>, SourceError>` tira o que já está na lista, pelo código próprio ou por qualquer código de `hit.codes`.
  - `AddPlan` troca `answer` e `read` por `base: Base`, e `fill` passa a ser `Vec<Fill>`:
    - `enum Base { Live(Asked, Read), Catalog(&'static CatalogDef) }`;
    - `enum Fill { Live(Asked, Lookup), Catalog(&'static CatalogDef) }`.
  - `plan_add(conn, vault, settings, shelf, t, source, code, today)` decide a base:
    - `Base::Catalog` quando a Source tem Catalog e ele está baixado, ou quando ela não tem `details` ao vivo (o IMDb e o manami). Com a Source desligada, recusa como hoje;
    - com `Base::Catalog`, completam todas as Sources prontas do tipo que estão em `COMPLETE`, em qualquer posição. A própria Open Library ao vivo completa o livro da Open Library;
    - com `Base::Live`, completam as que vêm depois na ordem, como no B2. Um Catalog baixado nessa posição entra como `Fill::Catalog`.
  - `run_add(f: &dyn Fetch, shelf: &Shelf, plan: &AddPlan) -> Fetched`:
    - `Base::Catalog` lê `find::details`. Sem a linha, a base começa vazia, com `source` e `code` do resultado.
    - `Fill::Catalog` chama `find::lookup`. Se o Catalog não pode ser lido, ele entra em `missed`.
  - `finish_add` recusa com `SourceError::Refused("<Source> no longer has this work. Search again.")` se o título continua vazio, e nada é gravado.
  - `SearchReply { source, catalog: bool, found }`. `search_sources` roda nestes passos:
    1. com a trava: ajustes e `plan_catalog`;
    2. sem trava: `find::search`;
    3. com a trava: se veio algum achado, `finish_catalog_search` e responde com `catalog: true`;
    4. se não veio nada, ou o Catalog não pôde ser lido, segue o caminho do B2, que conta a consulta só então.
  - `AppState` ganha `shelf: Arc<Shelf>`. `run()` cria `<data>/catalogs`, monta a `Shelf` e chama `tidy()`.
  - Em `types.ts`: `SearchReply.catalog`.

- [ ] **Step 1: Testes primeiro** (com `shelf_with`, `Recorded`, `MemoryVault` e banco temporário):
  - `a_downloaded_catalog_answers_before_the_live_sources`: o `Recorded` não tem entrada nenhuma, e qualquer consulta entra em pânico.
  - `a_catalog_that_finds_nothing_hands_the_search_to_the_first_ready_source`
  - `an_unreadable_catalog_hands_the_search_to_the_first_ready_source`
  - `a_catalog_whose_source_is_off_is_not_searched`
  - `finds_already_in_the_list_do_not_send_the_search_out`
  - `adding_an_imdb_series_takes_cover_and_synopsis_from_tvmaze`
  - `adding_from_a_catalog_with_every_live_source_down_still_adds_the_row`, com elas em `missed`
  - `a_tvmaze_answer_takes_the_imdb_rating_from_the_catalog`
  - `the_catalog_code_wins_when_a_live_source_disagrees`: usa `tvmaze-show-other-imdb.json`. A obra é gravada uma vez, com o `imdb` do Catalog e o `tvmaze` novo. Uma segunda adição pelo TVmaze abre a mesma obra.
  - `a_row_gone_since_the_search_is_filled_by_the_live_sources_or_refused`
  - `works_in_the_list_are_not_found_again_by_any_code`: uma obra do manami cujo código do Kitsu já está na lista some do resultado.
  - `a_book_from_the_catalog_is_completed_by_the_live_open_library`
  - `kitsu_and_openlibrary_look_up_their_own_code`
- [ ] **Step 2: Implemente.** Ajuste os helpers de teste de `order.rs` (`search`, `add`) e os testes do B2 que montam `AddPlan` à mão. Revise que nenhuma trava da lista fica aberta durante a busca no Catalog.
- [ ] **Step 3: Run** `cargo test`, `npx vitest run src` e `npm run check`. Commit: `feat: search asks the Catalog first, and adds fill from live Sources`.

### Task 7: Tarefas, comandos, renovação ao abrir e ajustes

**Files:**
- Create: `src-tauri/src/catalog/job.rs`
- Modify: `src-tauri/src/catalog/mod.rs`, `src-tauri/src/settings.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`, `src/lib/api.ts`, `src/lib/types.ts`, `src/lib/test-settings.ts`

**Interfaces:**
- Consumes: `fetch_file`, `check_room`, `free_bytes` (Task 2); `begin`, `finish` e os importadores (Tasks 3 e 4).
- Produces, em `catalog/job.rs`:
  - `pub fn run_job(shelf: &Shelf, f: &dyn Fetch, def: &CatalogDef, cast: bool, ctx: &Ctx, now: impl Fn() -> NaiveDateTime) -> Result<(), CatalogError>`:
    1. confere o espaço;
    2. baixa cada arquivo, os do elenco só com `cast`;
    3. `begin`, depois o importador do Catalog, depois `finish`;
    4. apaga os downloads.

    Com `BadFile(arquivo)`, apaga aquele download. Com qualquer erro, ou ao parar, apaga `next.db` e o rascunho e guarda downloads e pedaços.
  - `pub fn is_due(def: &CatalogDef, built_at: NaiveDateTime, now: NaiveDateTime) -> bool`
- Produces, em `Shelf`:
  - `pub fn start(self: &Arc<Self>, f: Arc<dyn Fetch>, id: &str, cast: bool) -> Result<(), CatalogError>`:
    - volta `Busy` se o Catalog já está na fila ou rodando;
    - confere o espaço para responder logo;
    - põe na fila e acorda a única thread de tarefas (`std::thread`), criando-a se não existe;
    - quem espera aparece como `Step::Waiting`.
  - `pub fn cancel(&self, id: &str)` tira da fila, ou marca `stop`, chama `interrupt()` e mostra `Step::Stopping` até a thread sair.
  - `pub fn due(&self, s: &Settings, now: NaiveDateTime) -> Vec<&'static CatalogDef>`: os baixados, com prazo vencido, `catalog_refresh` ligado e a Source ligada.
  - O fim de cada tarefa fica em `CatalogState.problem` até a próxima começar. Parar não é problema: é a frase de `Stopped`.
- Produces, em `settings.rs`, cada um reparado sozinho em `load`:
  - `catalog_refresh: bool`, que vale `true` quando falta;
  - `imdb_cast: bool`, que vale `false`;
  - `catalogs_offered: Vec<String>`, que vale `[]` e perde os `id` que não são de Catalog.
- Produces, comandos:
  - `catalogs_state() -> Vec<CatalogState>`;
  - `download_catalog(id) -> Vec<CatalogState>`, que recusa com `Off` se a Source está desligada;
  - `cancel_catalog(id) -> Vec<CatalogState>`;
  - `delete_catalog(id) -> Vec<CatalogState>`.

  A trava da lista só é usada para ler os ajustes. `save_settings` chama `shelf.cancel` para cada Source que ficou desligada.
- Produces, em `run()`: depois do `manage`, inicia `shelf.due(…)`. Com `MYLARPLIST_OFFLINE`, as tarefas falham sem tocar na rede, mas o smoke não tem Catalog baixado e nada vence.
- Produces, em `api.ts` e `types.ts`:
  - `catalogsState`, `downloadCatalog`, `cancelCatalog` e `deleteCatalog`;
  - os tipos `CatalogState`, `JobView` e `Installed`;
  - os campos novos de `Settings`.

- [ ] **Step 1: Testes primeiro:**
  - `a_job_downloads_builds_swaps_and_clears_its_downloads`, com `Recorded::serving` e as fixtures em gzip
  - `a_bad_file_keeps_the_old_catalog_and_is_downloaded_again`
  - `leftovers_of_a_closed_app_are_tidied_and_the_old_catalog_answers`: deixe `next.db` e `scratch.db` na pasta e abra uma `Shelf` nova.
  - `a_second_start_of_the_same_catalog_is_busy`
  - `jobs_run_one_at_a_time_and_wait_in_line`
  - `no_room_refuses_before_anything_is_downloaded`
  - `only_downloaded_catalogs_past_their_period_are_due`: 6 e 7 dias no IMDb, 29 e 30 na Open Library, manami nunca.
  - `refresh_off_or_source_off_starts_nothing`
  - `cancel_stops_a_download_and_keeps_the_part`
  - `cancel_during_import_drops_the_next_file`
  - `turning_a_source_off_stops_its_catalog_job`
  - `download_is_refused_while_the_source_is_off`
  - `settings_without_catalog_fields_open_with_refresh_on_and_cast_off`
- [ ] **Step 2: Implemente.**
- [ ] **Step 3: Run** `cargo test`, `npx vitest run src` e `npm run check`. Commit: `feat: Catalog jobs, commands and refresh at open`.

### Task 8: Os Catalogs na aba Sources

**Files:**
- Create: `src/screens/settings/CatalogSection.svelte`, `src/screens/settings/CatalogSection.test.ts`
- Modify: `src/screens/settings/SourcesTab.svelte` (+ teste), `src/lib/strings.ts`, `src/lib/sources.ts`

**Interfaces:**
- Consumes: os comandos e tipos da Task 7; `Confirm.svelte`; `set` de `settings/set.ts`.

- [ ] **Step 1: Comportamento.**
  - No topo da aba, junto de "Show adult works in search", fica o interruptor "Refresh downloaded Catalogs when the app opens", ligado a `catalog_refresh`. A frase dele: "IMDb at most once a week, Open Library once a month. The manami database no longer changes."
  - No cartão da grade, uma linha diz o estado do Catalog: "On this computer", "Downloading 45%", "Waiting" ou "Needs attention". Fica vazia quando não há nada.
  - No cartão aberto do IMDb, da Open Library e do manami, a seção "Catalog" mostra um destes estados:
    - **Não baixado:** "Search <tipos> on this computer. Nothing you search for leaves it." e o botão "Download (about <tamanho>)". Embaixo vem "Needs about <need_bytes> free on the disk." Se há um pedaço, o botão diz "Resume (<feito> of <tamanho>)".
    - **Só no IMDb:**
      - a caixa "Also download cast and crew names (about 1.1 GB more)", ligada a `imdb_cast`;
      - a frase "IMDb allows this copy for personal, non-commercial use. It is downloaded only when you ask.";
      - o crédito que já existe.
    - **Em andamento:**
      - o passo em texto ("Waiting for another Catalog", "Downloading", "Reading", "Building the index", "Stopping");
      - uma barra com `role="progressbar"`, `aria-valuenow` e o texto "<feito> of <total>", ou só "<feito>" quando o total não é conhecido;
      - o botão "Stop".
    - **Baixado:** "<tamanho> on this computer, from <data>", com os botões "Update" e "Delete". O manami não tem "Update".
    - **Com elenco:** quando `imdb_cast` está ligado e o Catalog foi feito sem elenco, vem a dica "Update to add cast and crew names."
    - **Com problema:** a frase de `problem`, numa linha `role="status"`.
  - "Delete" pergunta antes, com `Confirm`: "Delete the <Source> Catalog? Search for <tipos> goes back to the live Sources. You can download it again." O botão vermelho diz "Delete".
  - Enquanto um Catalog tem tarefa, a seção pergunta `catalogsState` a cada segundo. Ela para quando nenhum tem, e também quando sai da tela.
  - Depois de Download, Stop ou Delete, o foco vai para o botão que ocupa o lugar.
  - O manami ganha um crédito em `sources.ts`: "Anime data from the manami anime database, licensed ODbL 1.0", com o link do repositório.
- [ ] **Step 2: Testes primeiro** (com `../../lib/api` falso e relógio falso):
  - `a_catalog_card_shows_its_size_and_download`
  - `a_part_left_over_offers_resume`
  - `download_shows_progress_and_stop`
  - `the_progress_bar_says_its_numbers_in_text`
  - `installed_shows_size_date_update_and_delete`
  - `manami_has_no_update`
  - `delete_asks_first`
  - `the_cast_box_saves_imdb_cast_and_adds_its_size`
  - `a_problem_shows_its_sentence`
  - `asking_stops_when_no_job_runs`
  - `the_refresh_switch_saves_catalog_refresh`
  - `the_grid_card_shows_the_catalog_line`
- [ ] **Step 3:** Faça uma crítica rápida da tela com a skill `impeccable`, com foto no tema escuro e no claro. **Run** `npx vitest run src`, `npm run check` e `npx tauri build --no-bundle`. Commit: `feat: Catalogs on the Sources cards: download, progress, update and delete`.

### Task 9: A busca diz "on this computer", a oferta ao ligar um tipo, o smoke e o README

**Files:**
- Modify: `src/screens/Search.svelte` (+ teste), `src/lib/parts/FoundCard.svelte` (só se precisar), `src/screens/settings/MenuTab.svelte`, `src/screens/Settings.test.ts`, `src/lib/strings.ts`, `scripts/smoke.mjs`, `README.md`

- [ ] **Step 1: Busca.**
  - Quando `reply.catalog` é verdadeiro, a seção do tipo diz "<Source>, on this computer". Quando não acha: "Nothing found on <Source>, on this computer." Este caso só aparece quando o que foi achado já está na lista; com zero achados, quem responde é a Source ao vivo.
  - O anúncio `aria-live` diz o mesmo.
  - Confira que um `Found` com `thumb: null` nunca chama `searchThumb`.
- [ ] **Step 2: Oferta em Settings › Menu.** Ela aparece numa linha embaixo da lista de tipos quando a pessoa liga um tipo que estava desligado e quando, ao mesmo tempo:
  - o tipo tem Catalog;
  - a Source dele está ligada;
  - o Catalog não está baixado;
  - o `id` não está em `catalogs_offered`.

  A linha diz "<Tipo> can be searched on this computer with the <Source> Catalog (about <tamanho>)." e tem os botões "Download" e "Not now". Os dois acrescentam o `id` a `catalogs_offered`. "Download" chama `downloadCatalog` e diz "Downloading. Follow it in Settings › Sources." Ligar filme e série juntos oferece o IMDb uma vez só.
- [ ] **Step 3: Smoke.**
  - Ele nunca clica em Download, Resume nem Update.
  - Acrescente uma foto do cartão do IMDb aberto, `settings-sources-imdb`, no tema escuro e no claro.
  - No fim, confira que `<data>/catalogs/downloads` está vazia ou não existe e que não há nenhum `*.db` em `<data>/catalogs`. Se houver, o smoke falha.
- [ ] **Step 4: README.** Uma subseção "Catalogs" em "What Stage B adds" diz:
  - o que é um Catalog e quais existem (IMDb para filme e série, Open Library para livro, manami para anime), com os tamanhos;
  - que nada é baixado sem a pessoa pedir, e o IMDb só para uso pessoal;
  - que ficam na pasta de dados, em `catalogs`, fora da cópia de segurança e da exportação, e podem ser apagados no cartão;
  - que com um Catalog a busca roda no computador. A Source ao vivo recebe só o código da obra escolhida, ou o texto quando o Catalog não acha nada;
  - como funciona a renovação ao abrir e como desligá-la.

  Atualize também "What leaves your computer from stage B on": nada de um Catalog sai do computador, e o download de um Catalog só fala com o site dele.
- [ ] **Step 5: Testes primeiro:**
  - `a_catalog_answer_is_labelled_on_this_computer`
  - `a_catalog_result_asks_for_no_thumbnail`
  - `turning_a_type_on_offers_its_catalog_once`
  - `no_offer_when_downloaded_source_off_or_already_offered`
  - `download_from_the_offer_starts_the_catalog`
- [ ] **Step 6: Run** `cargo test`, `npx vitest run src`, `npm run check`, `npx tauri build --no-bundle` e `node scripts/smoke.mjs`. Commit: `feat: search says when it answered on this computer, and turning a type on offers its Catalog`.
