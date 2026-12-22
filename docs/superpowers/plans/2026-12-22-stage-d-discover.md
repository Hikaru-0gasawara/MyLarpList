# Etapa D: o resto do Discover

Base: spec v1 "Sugestões" e "New for you"; spec v2 "Lançamentos", "Discover", "Manter em dia" e "Home". A maquete aprovada em 2026-12-21 (`docs/mockups/2026-12-07-discover.html`) dá a linguagem visual: fileiras de capas, três ações sobre a capa, a origem ao lado do título.

## O que entra

1. **Sugestões** com motivo e aviso, pelas regras da versão 1 e com os 7 exemplos dela como teste.
2. **"Hide from Discover"** em toda capa do Discover, com Undo, e a prateleira **"Not interested"** nos ajustes.
3. **"New for you"**: mais de uma obra terminada (já gravado na tabela `news` desde a etapa B) e continuação de anime terminado.
4. **New releases**, com listas por tipo.
5. **Fileiras** em "All": destaque, "New for you", sugeridas, "Because you liked…", lançamentos, mais bem avaliados, temas de que a pessoa gosta e os populares de cada tipo.
6. **Um tipo**: Popular, Best rated e A to Z, com gênero e, no catálogo do IMDb, década.
7. **Home**: fileiras "New for you" e "Suggested from your scores".
8. **Ajustes**, "Menu and pages", "Discover": sugestões ligadas ou não, as com aviso, a prateleira.

## Decisões

- **O motor fica na tela** (`src/lib/suggest.ts`, funções puras) **(minha)**. Uma nota nova reordena na hora, sem internet, e as notas do motivo saem no formato da pessoa. O Rust só busca e guarda as candidatas.
- **As candidatas ficam em arquivo**, uma por tipo, em `<dados>/discover/`, e não no banco **(minha)**: são refeitas todo dia, não são da pessoa e não vão para a cópia de segurança. Passados 30 dias um arquivo não é mais lido, o que cumpre o prazo do TMDB.
- **De onde vêm** (por tipo, da primeira Source pronta que sabe): recomendações a partir de até 5 obras de que a pessoa gostou, listas dos até 4 temas de que ela mais gosta, e os mais bem avaliados do tipo. O catálogo do IMDb responde quando nenhuma Source ao vivo sabe o tema.
- **O que sai do computador:** o código público da obra (já permitido) e o nome de um tema, como "horror", que é uma busca por gênero. O README e a tela passam a dizer isso.
- **Discos novos sem o Deezer** **(minha)**: o ListenBrainz, que a Source do MusicBrainz já usa, tem a lista de todos os lançamentos do mês, igual para todo mundo. Os artistas da pessoa são procurados nela aqui no computador, então nome nenhum sai, e nenhuma Source nova entra.
- **"New for you" só fala do que saiu depois** que a pessoa terminou, como diz o glossário. A continuação que já existia vira candidata a sugestão pela recomendação das Sources, não novidade.
- **Continuações** só pelo Kitsu, sem chave, 20 animes por chamada, uma vez por semana **(minha)**. O MyAnimeList não diz a data da continuação.
- **Uma série terminada pela pessoa e pelo canal** passa a ser conferida a cada 7 dias, e não 30, quando a fonte dela é o TVmaze ou o TMDB: a lista do que mudou poupa a chamada.
- **Avisos** olham os 3 temas em destaque da candidata: os mais específicos, com um gênero amplo.
- **Sem maquete nova** **(minha)**: a pessoa mandou seguir, as partes novas usam as peças já aprovadas, e as telas prontas vão no relatório.

## O que cada Source passa a responder

| Source | Mais bem avaliados | Por tema | Parecidas com uma obra | Lançamentos |
|---|---|---|---|---|
| TMDB (chave) | filme, série | filme, série (só gêneros) | filme, série | em cartaz, em breve |
| MyAnimeList (chave) | anime, mangá | | anime, mangá | temporada e a próxima |
| Kitsu | anime, mangá | anime, mangá | | temporada e a próxima |
| MangaDex | | | mangá | mangás novos, capítulos novos |
| Open Library | livro | livro | | em alta na semana |
| IGDB (chave) | jogo | jogo | jogo | novos, em breve |
| Steam | jogo | jogo | | novos, em breve |
| TVmaze | | | | estreias e temporadas novas |
| MusicBrainz (ListenBrainz) | | | | discos novos dos artistas da lista |

O VNDB ficou fora dos mais bem avaliados: só tem visual novels, e elas sairiam com o nome de melhores jogos.

Quadrinhos, podcasts, audiolivros, jogos de tabuleiro e vídeos não têm lista de lançamentos em fonte nenhuma que o app use. A tela não os mostra em "New releases".

## Partes

1. **Rust, Sources:** `Found` ganha `genres` e `on`; as funções da tabela, cada uma com teste de resposta gravada.
2. **Rust, núcleo:** migração 013 (`hidden`, `news.found`, `news.closed`, `work.sequels_at`), `discover.rs` (candidatas, lançamentos, arquivos), `hidden.rs`, `news.rs`, comandos, ajustes, checagem semanal.
3. **Tela:** `suggest.ts` e testes; `discover.svelte.ts`; `Discover.svelte` com três abas; Home; ajustes; textos.
4. **Fechar:** README, glossário, spec; smoke com semente própria; fotos; checagem com Sources de verdade; revisão independente; varredura de dados pessoais.
