# Fontes para os doze tipos: o que entrou, o que ficou de fora e por quê

Em 22 de dezembro de 2026 a busca passou a achar obras dos **doze tipos**, todos com pelo menos uma fonte sem chave. Filme, quadrinho, jogo de console e jogo de tabuleiro ainda ficam bem melhores com uma. Este estudo refaz o de [5 de dezembro](2026-12-05-keyless-metadata-and-providers.md) com três perguntas novas: quais fontes dão o maior número de obras, quais completam a página (sinopse, capa, elenco com foto, equipe, dados) e quais trazem a **nota do público** que as pessoas conhecem.

Foram olhadas mais de cem fontes: as do Floppy, Yamtrack, Ryot, Watcharr e MediaTracker, as de outros apps do ramo (como Kometa, Radarr, Stremio e Playnite) e as que nenhum deles usa. O código dos concorrentes serviu só para saber **a quem perguntam**; nenhuma linha foi copiada.

## Como uma fonte foi escolhida

1. **Quem mantém** é conhecido: empresa, fundação ou projeto aberto com histórico.
2. **Os termos** deixam um app grátis e não comercial usar os dados, ou não dizem que não. Quando pedem crédito ou link, o app mostra.
3. **Respondeu** a uma consulta de teste, quando não exige chave.
4. **É só dado.** O app nunca baixa nem roda programa de uma fonte (ver Segurança).

Quem raspa outro site, copia dados sem permissão ou proíbe apps de terceiros ficou de fora, mesmo funcionando bem.

## O que cada tipo usa agora

| Tipo | Sem chave | Com chave grátis | Nota do público na página |
|---|---|---|---|
| Filme | IMDb (catálogo), Wikipedia e Wikidata (também na busca, quando não há TMDB nem catálogo) | TMDB, MDBList | IMDb, depois TMDB; Rotten Tomatoes e Metacritic pela Wikidata ou MDBList |
| Série | TVmaze, IMDb, Wikipedia e Wikidata | TMDB, MDBList | IMDb, depois TVmaze e TMDB; crítica como nos filmes |
| Anime | Kitsu, manami (catálogo), Wikipedia e Wikidata | MyAnimeList, TMDB | MyAnimeList, depois Kitsu |
| Mangá | MangaDex, MangaUpdates, **MangaBaka**, Kitsu, Wikipedia | MyAnimeList | MyAnimeList, depois MangaUpdates, MangaDex e MangaBaka |
| Livro | Open Library, **BrasilAPI** (sinopse pelo ISBN), **NeoDB**, Wikipedia | nenhuma | Open Library, depois NeoDB |
| Quadrinho | **Grand Comics Database**, Wikipedia e Wikidata | **Comic Vine** | nenhuma fonte permitida tem |
| Música | **MusicBrainz**, **Cover Art Archive**, **ListenBrainz**, **Apple Music**, **NeoDB**, Wikipedia | nenhuma | Metacritic pela Wikipedia, depois NeoDB e MusicBrainz |
| Jogo | **Steam**, **VNDB**, **NeoDB**, Wikipedia e Wikidata | **IGDB** | Metacritic, depois OpenCritic, VNDB, IGDB, Steam e NeoDB |
| Podcast | **Apple Podcasts** e o feed do programa, **NeoDB** | nenhuma | NeoDB, quando tem |
| Audiolivro | **LibriVox**, **Apple Books**, Wikipedia (o livro lido) | nenhuma | nenhuma |
| Jogo de tabuleiro | Wikipedia e Wikidata | **BoardGameGeek** | BoardGameGeek |
| Vídeo | **YouTube**, pelo link | nenhuma | não se aplica |

Em negrito, o que entrou nesta rodada: treze fontes novas com módulo próprio, mais a BrasilAPI dentro da Open Library.

## Os achados que mudaram o app

- **Rotten Tomatoes e Metacritic têm um caminho sem chave.** A Wikidata (domínio público) guarda essas notas: cerca de 26 mil filmes e 8.900 jogos. Numa amostra de 24 filmes, 21 tinham a do Rotten Tomatoes. É fraca em séries (3 de 16 na amostra), e ali o MDBList, com chave, continua sendo o melhor.
- **Elenco com foto também.** Na amostra, 37 de 40 filmes e séries tinham elenco na Wikidata, com foto livre para 69% das pessoas.
- **Quem dirigiu e produziu um jogo** está na ficha da Wikipedia em inglês. O IGDB não documenta nenhuma consulta de pessoas, o que corrige o estudo anterior.
- **A Wikipedia dá o Metacritic de cerca de 12.800 discos**, num formato que dá para ler.
- **O Grand Comics Database agora dá capas e criadores sem chave.** O estudo anterior dizia que não. O limite é de 30 consultas por hora, cerca de dez quadrinhos.
- **O MangaBaka** tem cerca de 310 mil mangás e novels, com nota própria e licença clara.
- **A Steam** lista cerca de 144 mil jogos, com texto em português e a nota do Metacritic.

## As chaves

O programa **não leva nenhuma chave dentro**: o repositório é público, e uma chave publicada é bloqueada ou gasta por outros. Cada chave fica no cofre do Windows da pessoa. Os ajustes aceitam colar uma a uma ou ler todas de um arquivo de texto.

| Chave | O que traz | Observação |
|---|---|---|
| TMDB | pôster, fundo, elenco com foto, sinopse em português e onde assistir | a que mais muda o app |
| MDBList | Rotten Tomatoes e Metacritic, principalmente de séries | |
| MyAnimeList | a nota oficial de anime e mangá | |
| IGDB | jogos de console e antigos | duas metades: Client ID e Client Secret, da Twitch |
| Comic Vine | sinopse, personagens e capas de quadrinhos | |
| BoardGameGeek | tudo de jogos de tabuleiro | aprovação manual, que pode levar uma semana ou mais |

## Termos que pedem algo do app

| Fonte | O que pede | Como o app atende |
|---|---|---|
| NeoDB | crédito, e que a pessoa possa abrir a página da obra lá | crédito em Settings, Data; link em "On the web" na página da obra |
| Comic Vine | link de volta onde os dados aparecem; uso não comercial | igual |
| MangaBaka | crédito e a mesma licença (CC BY-NC-SA 4.0) | crédito com link da licença |
| Grand Comics Database | crédito (CC BY-SA 4.0) | crédito com link |
| VNDB | crédito (Open Database License) | crédito com link |
| MusicBrainz | gêneros e notas em CC BY-NC-SA 3.0; uma consulta por segundo | crédito e freio de consultas |
| Apple | link para a loja junto do conteúdo | link em "On the web"; **sem o selo oficial da Apple** |
| Steam | endereços da loja não documentados; não dizer que a Valve apoia o app | frase no crédito |
| BoardGameGeek | crédito, **o logo "Powered by BGG"** com link, uso não comercial, não treinar inteligência artificial | crédito em texto com link; **falta o logo** |

**BoardGameGeek, lido em 22 de dezembro** ([termos](https://boardgamegeek.com/wiki/page/XML_API_Terms_of_Use), [guia](https://boardgamegeek.com/using_the_xml_api)): o guia diz que um app para o público deve ter o token **do próprio app**, e que não deve pedir a pessoas comuns que criem o seu. Isso não combina com um repositório público, onde o token ficaria à vista. Para o uso do dono, com o app registrado em nome dele, não há conflito. Antes de distribuir o app a outras pessoas é preciso perguntar ao BoardGameGeek como fazer. Sem token, nada é enviado a eles.

**Termos pouco claros**, usados com cuidado e fáceis de desligar nos ajustes: Steam, Apple, YouTube (o endereço público de incorporação) e BrasilAPI.

## Segurança

- **Nada que vem de uma fonte é executado.** Só entram textos (JSON e XML) e imagens. Nenhuma biblioteca, extensão ou programa das fontes foi instalado.
- Só o lado Rust fala com a internet, sempre por **https**, com até 16 MB por resposta.
- Cada fonte só pode mandar imagens de uma **lista de endereços dela**. Uma imagem de outro lugar é recusada.
- Uma consulta com chave **nunca segue redirecionamento**, para a chave não ir parar em outro site.
- Entrou uma biblioteca nova, `quick-xml` 0.42, para ler os feeds de podcast e o BoardGameGeek: projeto aberto de 2016, com mais de 600 milhões de downloads e nenhuma falha conhecida na versão usada, segundo a base pública [OSV](https://osv.dev).
- **O que sai do computador**: o texto da busca, códigos de obras, endereços de imagens e o título público de uma obra (e quem a fez, para o NeoDB), quando a outra fonte não conhece nenhum código dela: NeoDB, Steam, IGDB, MangaDex e Wikidata **(aprovado pelo dono em 2026-12-22)**. É o título como a primeira fonte o escreveu, nunca como a pessoa o mudou. Há também um destino novo a saber: o episódio de um podcast vem do **servidor do próprio podcast**, que vê que alguém pediu o feed.

## O que ficou de fora

**Proibido ou sem permissão:** Cinemeta (os termos limitam ao Stremio), servidores do Radarr, Sonarr e Lidarr (são de outro projeto, sem licença publicada), Jikan, Tenrai e outros espelhos do MyAnimeList, AniList (proíbe apps de lista), Deezer (proíbe cópia local e fechou cadastros), Audnexus e Audible, HowLongToBeat, proxy do Playnite, e qualquer raspagem de Goodreads, Rotten Tomatoes, Metacritic ou Amazon. Por isso **não há nota do Goodreads**: não existe caminho legal até ela.

**Acabou ou virou pago:** API da Marvel, Board Game Atlas, Last.fm (chave paga desde 1º de dezembro de 2026), ISBNdb, MobyGames. **Decisão do dono:** Google Books.

**Bom, para depois:**

| Fonte | O que somaria |
|---|---|
| Arquivos do IMDb que o app já baixa | 53.192 jogos para buscar sem internet, 20.694 com nota |
| Arquivo diário do MangaBaka | 310 mil mangás para buscar sem internet (cerca de 200 MB) |
| Continuação do manami, por cedya77 | animes de julho de 2026 em diante no catálogo |
| Fribb anime-lists | liga um anime do MyAnimeList ao TMDB e ao IMDb |
| Anime News Network | dubladores e equipe de anime, com termos claros |
| RAWG | jogos com foto da equipe; chave grátis |
| Hardcover, AudiobookDB, TheAudioDB, Discogs | notas de livros, audiolivros comerciais, textos de discos em português; pedem conta ou autorização |
| Ludopedia | jogos de tabuleiro em português; API ainda em teste |
| Vimeo | vídeos pelo link, com duração |

## O que ainda falta

- **Pôster de filme sem chave**: só 1 de 40 títulos da amostra tinha na Wikidata. A Wikipedia dá a capa quando o artigo tem uma; o TMDB é o caminho completo.
- **Quadrinhos** não têm nota do público em nenhuma fonte permitida, e a do IMDb não se aplica.
- **Audiolivros comerciais** saem só da Apple, com pouco além de capa, autor e sinopse; a Wikipedia completa com o livro que é lido.
- **A busca do MusicBrainz cai em dias de pico** (visto em 22/12/2026: resposta 503 seguida). A Apple entrou como segunda fonte de álbuns, e uma fonte que falha não impede mais a busca nas seguintes.
- **Jogos de tabuleiro sem token** têm poucas obras: a Wikidata conhece cerca de 5.500, menos de 700 com imagem.
- **Foto de autores de mangá**: a Wikidata quase não tem, mas o Kitsu tinha a do autor principal nas 6 obras testadas. O app completa a foto de uma pessoa com a de outra fonte que escreve o mesmo nome, mesmo em outra ordem ("MIURA Kentaro" e "Kentarou Miura"). Quem não está em nenhuma fica com as iniciais.

## O que não foi verificado

- Nesta rodada nenhuma fonte com chave foi chamada de verdade: TMDB, MDBList, MyAnimeList, IGDB, Comic Vine e BoardGameGeek foram escritas pela documentação de cada uma e testadas com respostas de exemplo.
- As contagens vêm de consultas de 22 de dezembro e de amostras de 16 a 40 obras; servem de ordem de grandeza.
- Os termos do Kitsu, da GOG, da Trakt e da fanart.tv não abriram para leitura. Destas, só o Kitsu é usado, desde a etapa B.
