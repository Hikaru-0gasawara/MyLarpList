# Etapa E: importar

**Goal:** trazer o histórico de outros serviços pelos arquivos que eles mesmos exportam, sem redigitar, sem segunda cópia e sem perder nada do que já está na lista.

**Spec:** [2026-12-05-mylarplist-v2-design.md](../specs/2026-12-05-mylarplist-v2-design.md), seção "Importar".

## Serviços

Formatos lidos em 23/12/2026 em exportações públicas e no código dos próprios serviços. Nenhuma linha desses arquivos entra no repositório: todo exemplo de teste é inventado.

| Serviço | Arquivo | Como a obra é achada |
|---|---|---|
| Letterboxd | zip | título e ano |
| MyAnimeList (e Kitsu, Taiga, outros no mesmo formato) | xml ou xml.gz | código MAL |
| Goodreads | csv | ISBN; sem ele, título e autor |
| StoryGraph | csv | ISBN; sem ele, título e autor |
| Hardcover | csv | ISBN; sem ele, título e autor |
| IMDb | csv (notas, watchlist, listas, check-ins) | código IMDb |
| Trakt | zip | códigos TMDB e IMDb |
| Simkl | zip ou json | códigos TMDB, IMDb e MAL |
| HowLongToBeat | csv | título (o arquivo não tem código nem ano) |
| BoardGameGeek | csv | código BGG |
| Podcasts (Pocket Casts, AntennaPod e outros) | opml | endereço do feed |
| Audiobookshelf | o servidor da pessoa, com endereço e chave | título e autor |

**Ficaram fora, e por quê:** Skoob não tem exportação oficial. TV Time fechou. Steam, Backloggd, GOG, MangaUpdates, MangaDex, AniDB e Last.fm não dão um arquivo. AniList, Playnite, LibraryThing e Discogs dependem de ver um arquivo de verdade antes.

## O que a pesquisa corrigiu

- **Letterboxd:** `Date` é o dia em que a pessoa marcou, não o dia em que viu; só `Watched Date` conta. `deleted/` e `orphaned/` repetem os nomes dos arquivos e ficam de fora. `profile.csv` tem o e-mail e nunca é aberto.
- **IMDb:** `Title Type` vem no idioma da conta. Um tipo que não se reconhece fica fora, com o motivo, em vez de virar filme. `Date Rated` é o dia da nota, não de quando viu.
- **Trakt:** as partes são `nome.json` e `nome-N.json`, em qualquer quantidade. 1970 quer dizer "sem data". `user-*` e `network-*` nunca são abertos.
- **MyAnimeList:** o arquivo de mangá escreve YES e NO onde o de anime escreve 1 e 0, e não diz o que é novel. Quem separa é o Kitsu, pelo código.
- **Goodreads:** o ISBN vem como `="..."`. "Read Count" de quem está lendo conta a leitura de agora.
- **StoryGraph:** situação vazia não é "planejado". Datas podem ter só o ano: não viram 1º de janeiro.
- **HowLongToBeat:** as três abas da pessoa mudam o cabeçalho, então essas colunas são lidas pela posição.

## Como funciona

1. **Ler** (`import/read.rs` e um arquivo por família). O formato é reconhecido pelo conteúdo, nunca pelo nome. Limites: 64 MB por arquivo, 256 MB já descompactados (contados de verdade, não pelo que o zip diz), 200 mil linhas. XML com DOCTYPE é recusado. HTML de resenha vira texto.
2. **Casar** (`import/place.rs`). Primeiro contra a lista, sem internet: por código, ou por título e ano exatos. O mesmo título e ano em outro tipo (um filme que está na lista como anime) vai para "em dúvida", e não vira segunda cópia. O que sobra é procurado nas Sources prontas, numa thread que mostra o progresso e pode ser parada. ISBN vai em lotes à Open Library e código MAL em lotes ao Kitsu.
3. **Revisar.** Três grupos: casadas, em dúvida (até 5 candidatas) e não achadas (adicionar à mão ou pular). Um botão aceita de uma vez as candidatas com o mesmo título.
4. **Gravar** (`import/write.rs`). Cópia de segurança e depois uma transação só. A obra nova entra com título, ano, Source e código; a verificação em segundo plano, que já existe, traz capa, sinopse e o resto.
5. **Relatório:** o que entrou, o que foi completado, o que já estava igual, o que ficou de fora e por quê.

**Obra que já está na lista:** só o que está vazio é preenchido (nota, resenha, datas, progresso, tags). Uma vez que o arquivo conta e a lista não tem vira passada nova. A Situação nunca muda. A única exceção é uma opção, desligada: "Take the Status of the file" para as obras que na lista estão só como Planned.

**Decisões minhas:**

- Livro, audiolivro e podcast casam por título e autor, porque o ano muda com a edição.
- "On hold" não existe no app: a obra entra como In progress, com a tag "On hold".
- `changed_at` é o último dia que o arquivo conta da obra, e não o da importação. Assim a biblioteca não vira de cabeça para baixo.
- O Journal só ganha o que tem dia no arquivo. Importar 2.000 filmes não escreve 2.000 linhas hoje.
- Audiolivro que vem de Goodreads, StoryGraph ou Hardcover entra como Book: esses arquivos falam de livros, e só alguns dizem a edição.
- Filme de anime que vem de Letterboxd, IMDb ou Trakt entra como Movie. Se a lista já o tem como Anime, fica em dúvida e a pessoa decide.
- Plataforma e abas próprias do HowLongToBeat, e as marcas do BoardGameGeek (tenho, quero), viram tags.
- As notas particulares de Goodreads e Hardcover entram junto da resenha.
- O Skoob fica fora, porque não tem exportação oficial. O TV Time fechou em 15/07/2026.
- Audiobookshelf: duas chamadas ao servidor da pessoa, minutos como progresso, e um começo igual ao dia do fim não conta.
- Um número do MyAnimeList que o Kitsu não pôde responder espera outra busca. Sem o título dele, a mesma obra poderia entrar duas vezes.
- Duas obras escolhidas juntas que podem ser a mesma, como um anime e um filme de mesmo título e ano: a segunda fica fora, com o motivo no relatório. Importar de novo deixa a pessoa escolher.
- Uma vez terminada que pode ser a que está aberta na lista não entra, e o relatório conta.
- Uma Source desligada durante a busca não recebe mais nada.
- A chave do Audiobookshelf é usada uma vez e esquecida. `http` sem segurança só vale para um endereço da rede da casa.

## O que sai do computador

O que já saía numa busca: título, ano, autor (nos livros), ISBN e códigos, só para as Sources ligadas. O endereço de um feed de podcast nunca sai, porque pode ter um segredo dentro. Notas, datas, resenhas, tags e nomes de listas nunca saem.

## Testes

Cada formato com um exemplo inventado; arquivo quebrado ou hostil; o mesmo arquivo duas vezes não acrescenta nada; nada do que a pessoa registrou muda; a mesma vez vinda de dois serviços não se repete.
