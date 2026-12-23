# Lançamentos no calendário e temporadas

**Goal:** ver o que sai hoje, amanhã, na semana que vem e nos próximos meses, mesmo fora da lista, com opção de desligar; e uma página com os animes e mangás de cada temporada.

**Spec:** [2026-12-05-mylarplist-v2-design.md](../specs/2026-12-05-mylarplist-v2-design.md), seção "Calendário".

## O que os outros fazem

Lido no código em 23/12/2026 (só ideias; o código deles é AGPL):

- **Floppy e Yamtrack** mostram meses futuros e passados no calendário, mas **só de obras que a pessoa já acompanha**. Nenhum tem página de temporada. O nosso já fazia essa parte.
- Os melhores modelos estão em outro lugar: o calendário pessoal da **Steam** (só jogos com dia exato, por relevância), o mês da **TVmaze** (só as séries conhecidas) e as páginas de temporada do **MyAnimeList** e do **LiveChart**.
- O corte por popularidade é necessário: a busca de "em breve" da Steam deu 19.963 jogos, e 48 dos 50 primeiros eram de um dia só.

## Fontes

| Tipo | Quem diz o dia | O que se pede |
|---|---|---|
| Filme | TMDB, com chave | um mês, no país da pessoa; depois as estreias lá fora |
| Série | TVmaze; TMDB com chave | TVmaze: tudo daqui para a frente; TMDB: um mês |
| Anime | Kitsu ou MyAnimeList, só o primeiro pronto | uma temporada, e o que segue no ar na atual |
| Mangá | MangaBaka | volumes daqui para a frente (edições em inglês); obras que começaram na temporada |
| Jogo | Steam, VNDB, e IGDB com chave | um mês |
| Música | ListenBrainz, pelo cartão do MusicBrainz | um mês; a popularidade do artista vem em outra pergunta |

**Sem fonte honesta:** livro, quadrinho, podcast, audiolivro, jogo de tabuleiro e vídeo; volume de mangá em português; capítulo de mangá. A tela diz isso em vez de inventar data.

**Ficaram fora, e por quê** (pesquisa de 23/12/2026):

- Os termos não deixam: AniList, e o calendário do Simkl (só para quem também sincroniza com ele). Trakt respondeu com bloqueio, e daria o que TMDB e TVmaze já dão.
- Só sabem o ano: BoardGameGeek. Não anunciam nada: LibriVox e as listas da Apple.
- Diriam uma data falsa: MangaDex (o dia em que a página foi criada lá) e MangaUpdates (o dia de uma tradução de fãs).
- Livros da Open Library: faltam os esperados, e alguns dias são duvidosos.
- **Vale testar um dia:** Comic Vine para quadrinhos, com a chave da pessoa, e as listas de jogos da Wikipedia em inglês, que cobrem consoles sem chave.

**Pendente:** as regras de uso do MangaBaka proíbem usar a API para criar um "serviço concorrente". O app é pessoal e aberto, mas vale perguntar a eles.

## Como funciona

- `sources/dated.rs` diz quem responde o quê (`Span`: um mês, uma temporada, ou o que vem pela frente). `released.rs` pergunta uma vez por dia, guarda em `discover/` um arquivo por fonte e trecho (com o país, nos meses), junta quem diz a mesma coisa e corta em 60 por tipo e mês, fora o que é da pessoa.
- Um mês que já passou não é perguntado de novo todo dia. Uma fonte que falha não apaga o que já tinha dito.
- O que vinha pela frente fica guardado por 62 dias depois do dia, mesmo que a página passe um mês fechada, porque TVmaze e MangaBaka não olham para trás.
- Um anime da semana só tem palpite de hoje em diante, como no resto do calendário. Os episódios vêm depois de tudo no dia.
- Dois pedidos do mesmo tipo nunca andam juntos: o segundo espera e acha a resposta guardada.
- O Kitsu escreve 31 de dezembro quando só sabe o ano, com a marca `tba` ou sem ela. Então esse dia nunca vale: a obra fica na última temporada daquele ano, sem dia. Isso também foi corrigido na página da obra.
- O Kitsu começa cada temporada um mês antes (dezembro é do inverno dele). O app pede também a temporada seguinte, por dia, e fica com os meses do nome.
- Fora da lista, sem moldura e por popularidade; da lista, com moldura e primeiro. O `.ics` só leva o que é da pessoa.

## Fica para depois

Lista "sem dia ainda" (jogos de "2027"), volumes em português e aviso do Windows.
