# MyLarpList: documento do projeto (versão 2)

Data: 2026-12-05. Estado: rascunho para aprovação.

Este documento **amplia** a [versão 1](2026-12-04-mylarplist-design.md). Tudo o que está lá continua valendo, exceto o que a seção "O que muda" lista. Marcas: **(você)** é decisão da pessoa dona do projeto; **(minha)** é decisão de quem escreveu, aberta a correção; o que não tem marca decorre das duas.

Leitura de apoio:

- [Versão 1](2026-12-04-mylarplist-design.md), [GLOSSARY.md](../../../GLOSSARY.md), [ADR 0003](../../adr/0003-anime-and-manga-from-myanimelist-not-anilist.md).
- [Fontes, ajustes e cores dos concorrentes](../../research/2026-12-05-providers-and-settings.md), [o código dos concorrentes, desejo por desejo](../../research/2026-12-05-competitors-inside.md) e [dados sem chave e provedores](../../research/2026-12-05-keyless-metadata-and-providers.md).
- [Protótipo da versão 1](../../mockups/2026-12-04-prototype.html): continua sendo a referência de estilo, menos na página da obra, que muda.

## Por que existe uma versão 2

A etapa 1 ficou pronta e a pessoa testou. Gostou do conjunto, mas sentiu falta de polimento e de funções que os concorrentes têm, e de algumas que nenhum tem. A versão 2 transforma o MyLarpList no lugar único de **tudo** o que a pessoa vê, lê, ouve e joga, com um menu que ela monta do jeito dela.

**Deu certo quando**, além do que a versão 1 já pede:

- a pessoa deixa no menu só o que usa (por exemplo, só anime e mangá) e o resto some
- ela traz o histórico do Letterboxd, MyAnimeList, Goodreads e outros sem redigitar nada
- ela sabe quanto falta de cada obra e quanto tempo já gastou com tudo, mesmo que seja uma estimativa
- ela acompanha o que sai toda semana num calendário que ela mesma monta
- quase todos os tipos funcionam sem chave nenhuma, com título, capa e pessoas, e cada chave mostra o que destrava
- ela vê os lançamentos de todos os tipos, e o que sai toda semana aparece sem ela pedir

**Daria errado, mesmo funcionando, se** (somam-se aos da versão 1):

- o menu virasse o do Floppy: páginas importantes escondidas atrás de um clique extra
- uma estimativa de tempo aparecesse como se fosse medida
- uma importação apagasse ou sobrescrevesse algo que a pessoa já registrou
- ligar um tipo novo obrigasse a pessoa a criar contas que ela não quer
- um catálogo de gigabytes fosse baixado sem a pessoa pedir
- o app dependesse de um arquivo parado para saber o que saiu nesta semana

## O que muda da versão 1

| Versão 1 | Versão 2 |
|---|---|
| Cinco tipos; jogo, quadrinho e música "para depois" | Doze tipos, cada um opcional **(você)** |
| Anime e mangá pelo AniList, sem chave | Sem chave pelo Kitsu, MangaDex e MangaUpdates; com a chave da pessoa, o MyAnimeList oficial dá a nota oficial e as relações ([ADR 0003](../../adr/0003-anime-and-manga-from-myanimelist-not-anilist.md)) |
| Toda busca vai a uma fonte ao vivo | Catálogos baixados para o acervo antigo, com busca no computador; fontes ao vivo para o que sai na semana e para os lançamentos **(você)** |
| Chaves numa lista de ajustes | Página de provedores com um cartão para cada fonte conhecida, como a do Floppy, inclusive as que não funcionam **(você)** |
| Notas do IMDb e Rotten Tomatoes pela OMDb | IMDb pelos arquivos oficiais do IMDb; Rotten Tomatoes, Metacritic e Letterboxd pelo MDBList; OMDb opcional |
| Menu ao lado ou no topo | Menu em duas ilhas, à esquerda ou à direita, começando à direita **(você)**; a opção "topo" sai **(minha)** |
| Página "Suggestions" | Página "Discover", com as sugestões e o "New for you" **(você)** |
| Etiquetas, listas próprias, calendário e importação "para depois" | Tags, coleções, calendário montado pela pessoa e importação entram **(você)** |
| Horas e páginas nunca se somam | Continua valendo para unidades. Mas toda obra passa a ter um **tempo gasto**, medido ou estimado, e os tempos se somam, sempre com o selo de estimativa quando houver estimativa **(você)** |
| Cor de destaque nos ajustes | Todas as cores da interface, com temas prontos e importação de paleta **(você)** |
| Página da obra parecida com a do Floppy | Página nova, misturando IMDb, Metacritic, Letterboxd e MyAnimeList **(você)** |

## O menu

O menu lateral tem **duas ilhas** e um pé fixo **(você)**.

| Parte | Itens, na ordem inicial | O que a pessoa pode mudar |
|---|---|---|
| Ilha de cima | Home, Discover, Progress, Calendar, Statistics, Journal, Collections | esconder e reordenar cada item |
| Ilha de baixo | Everything e os doze tipos | esconder e reordenar cada item |
| Pé | Settings | nada |

- O menu fica à esquerda ou à direita. Começa à direita **(você)**.
- Pelo menos um item da ilha de cima fica visível **(você)**. Pelo menos um tipo fica ligado **(minha)**: sem tipo nenhum, o app não tem o que mostrar.
- Esconder um item da ilha de cima só tira o atalho; a página continua existindo e os links internos levam a ela **(minha)**.
- **Desligar um tipo** tira esse tipo de todo lugar: menu, busca, Everything, Home, Discover, Progress, Journal, calendário, estatísticas, tags e coleções. Nada é apagado: as obras continuam nas coleções, só escondidas, e ligar de novo traz tudo de volta. Esta regra vem do Floppy.
- A ordem e a visibilidade se mudam nos ajustes, com uma lista de arrastar. Arrastar no próprio menu é desejável, mas não obrigatório **(minha)**.
- **Páginas dos tipos em janela estreita (você, 2026-12-25)**: All, Planned, Watching, Watched e Dropped ficam atrás de um botão só, que mostra o que está em uso com a contagem e abre os outros, para a barra não quebrar em duas linhas. Vale quando a linha inteira não cabe ao lado dos outros botões, conte ou não o menu **(minha)**.
- Cada item mostra ícone e nome, como hoje. A contagem de obras aparece só nos tipos.
- **`Ctrl+S` esconde o menu inteiro e traz de volta**, como no navegador Zen **(você, 2026-12-25)**. A página fica com a largura toda, e o menu continua escondido ao reabrir o app **(minha)**. Escondido, um botão no canto da barra de cima, do lado do menu, também o traz de volta, para quem apertou sem querer; com o menu à vista, a barra de cima segue só com a busca **(minha)**. A chave "Show the menu", nos ajustes, faz o mesmo com o mouse **(minha)**.
- **Atalhos (você, 2026-12-25; a escolha das teclas é minha):** `Ctrl+K` busca; `Ctrl+N` adiciona à mão, já no tipo da página; `Ctrl+1` a `Ctrl+8` abrem as páginas da ilha de cima e `Alt+1` a `Alt+9` os itens da ilha de baixo, na ordem do menu e só os visíveis; `Ctrl+,` abre os ajustes; `Ctrl+Z` faz o Undo do último aviso, a menos que a pessoa tenha digitado num campo depois dele, quando desfaz o texto, e num Canvas, onde desfaz o que foi feito ali. Funcionam com o menu escondido. Com uma janela ou um menu aberto sobre a página, nenhum age. A dica de cada item do menu diz a tecla dele, e a lista inteira fica em Settings, "Menu and pages". As teclas não se trocam **(minha)**.
- Voltar e avançar funcionam como num navegador **(você)**: Alt+Esquerda e Alt+Direita, ou os botões laterais do mouse. Só andam por lugares, e as abas dos ajustes também são lugares. Filtro, ordem e o que a pessoa fez nunca são desfeitos por eles.
- A barra de cima tem só a busca, e é baixa **(você)**. O botão Add fica na página de cada tipo e abre o formulário já nesse tipo **(você)**; a página Everything também tem um **(minha)**.

## Os doze tipos

Os cinco da versão 1 começam ligados. Os sete novos começam desligados; ao ligar um que precisa de chave, o app explica qual é e onde criar **(você)**.

| Tipo | Uma obra é | Partes com nota própria | Progresso | Palavras da situação "em andamento" e "terminado" |
|---|---|---|---|---|
| Filme | um filme | nenhuma | nada | Watching / Watched |
| Série | uma série | temporadas e episódios | episódios vistos | Watching / Watched |
| Anime | uma entrada do MyAnimeList ([ADR 0002](../../adr/0002-anime-follow-myanimelist-entries.md)) | episódios | episódios vistos | Watching / Watched |
| Mangá | uma série | volumes ou capítulos | capítulos lidos | Reading / Read |
| Livro | um livro | atos ou capítulos | páginas lidas | Reading / Read |
| Quadrinho | uma série, ou uma graphic novel avulsa (obra de uma parte só) | edições **(minha)** | edições lidas | Reading / Read |
| Música | um álbum, EP ou single; o artista é o criador | faixas | nenhum | Listening / Listened |
| Jogo | um jogo; DLC e expansões ficam em Related **(minha)** | nenhuma | horas jogadas, ao lado do tempo médio para zerar | Playing / Played |
| Podcast | o programa | episódios | episódios ouvidos | Listening / Listened |
| Audiolivro | uma edição em áudio, ligada ao livro impresso em Related | capítulos | minutos ouvidos | Listening / Listened |
| Jogo de tabuleiro | um jogo | nenhuma | partidas jogadas; cada partida é uma passada com data **(minha)** | Playing / Played |
| Vídeo | um vídeo do YouTube, adicionado colando o link | nenhuma | nada | Watching / Watched |

- As quatro situações da versão 1 valem para todos os tipos.
- Um quadrinho, um mangá ou um podcast em publicação podem não ter total. O progresso então aparece sem total, nunca como "0 restantes".
- A migração 002, na etapa A, já aceita os doze tipos, para a lista mudar uma vez só. A busca dos tipos novos, planejada para a etapa F, foi adiantada em 2026-12-22 **(você)**.
- O vídeo é o único tipo sem busca: a pessoa cola o link, e o app lê título, canal e miniatura pelo oEmbed do YouTube, que não pede chave **(minha)**.

## Fontes e provedores

Substitui a tabela de fontes da versão 1. As escolhas mais novas, os termos lidos e o que ficou de fora estão no [estudo das fontes dos doze tipos](../../research/2026-12-22-sources-for-all-twelve-types.md). Limites e passo a passo de cada fonte estão no [relatório de dados sem chave](../../research/2026-12-05-keyless-metadata-and-providers.md) e no [relatório de fontes](../../research/2026-12-05-providers-and-settings.md).

**A regra (você):** o máximo possível funciona sem chave. Para cada caso, o app usa o melhor caminho:

- **o acervo antigo** vem de um **catálogo baixado** no computador da pessoa, quando a fonte oferece arquivo para isso;
- **o que muda toda semana** (capítulo de mangá, episódio de anime, temporada nova) e **os lançamentos** vêm de uma **fonte ao vivo**;
- **a chave** entra só onde não há fonte aberta, e o app diz o que cada chave destrava.

### Tipo por tipo

| Tipo | Sem chave | O que uma chave acrescenta | Catálogo baixado | Semana e lançamentos | Nota do público |
|---|---|---|---|---|---|
| Filme | arquivos do IMDb: título, ano, duração, gêneros, elenco por nome, nota. A sinopse e a capa vêm da **Wikipedia**, com o crédito e o link; da **Wikidata**, o elenco com foto e as notas do Rotten Tomatoes e do Metacritic | **TMDB**: pôster, fundo, logo, elenco com foto, sinopse em português, onde assistir. **MDBList**: Rotten Tomatoes, Metacritic, Letterboxd | IMDb | TMDB: em breve e em cartaz (chave) | IMDb; crítica pela Wikidata ou pelo MDBList |
| Série | **TVmaze**: episódios com resumo, elenco com foto, pôster, fundo, agenda. IMDb: nota por título e por episódio | TMDB: logo e sinopse em português. MDBList | IMDb | TVmaze: agenda e lista do que mudou | IMDb |
| Anime | **Kitsu**: busca, sinopse, capa, personagens, dubladores, temporadas. Arquivo do manami, parado desde julho de 2026: busca de títulos antigos e códigos cruzados | **MyAnimeList**: nota oficial, relações, recomendações, dia e hora de exibição | manami | Kitsu; MyAnimeList com chave | MyAnimeList com chave; sem ela, a do Kitsu, marcada como tal |
| Mangá | **MangaDex**: capa, autores, últimos capítulos, nota. **MangaUpdates**: busca, nota, lançamentos. **MangaBaka**: busca, sinopse, volumes, nota | MyAnimeList: nota oficial e relações | nenhum; o MangaBaka tem um arquivo diário | MangaDex e MangaUpdates | MyAnimeList com chave; sem ela, a do MangaUpdates |
| Livro | **Open Library**: busca, capa, autores com foto, nota. **BrasilAPI**: sinopse em português pelo ISBN. **NeoDB**: nota | Hardcover, opcional | Open Library | Open Library "em alta"; não existe lista de livros futuros | Open Library, depois NeoDB |
| Quadrinho | **Grand Comics Database**: séries, edições, capas e criadores, cerca de dez obras por hora. Wikipedia: busca e sinopse | **Comic Vine**: sinopses, capas, personagens, criadores | nenhum | nenhuma lista | nenhuma |
| Música | **MusicBrainz** e **Cover Art Archive**: álbum, faixas, gêneros, gravadora, capa. **ListenBrainz**: discos em alta. **Apple Music**: a segunda busca, com faixas e gravadora. Wikipedia: sinopse, produtores e Metacritic. **NeoDB**: nota | nenhuma; fanart.tv e Discogs não estão previstos | nenhum: o do MusicBrainz exige um banco de 7 GB | ListenBrainz | Metacritic, depois NeoDB e MusicBrainz |
| Jogo | **Steam**: busca, texto em português, capa, avaliações e Metacritic. **VNDB** para visual novels. Wikipedia e Wikidata: jogos fora da Steam, direção, produção, Metacritic e OpenCritic. **NeoDB**: nota | **IGDB**: jogos de console e antigos, personagens, trailer, tempo para zerar. SteamGridDB e Steam Web API não estão previstos | VNDB | Steam: novos e "em breve"; IGDB com chave | Metacritic, depois OpenCritic, VNDB, IGDB, Steam e NeoDB |
| Podcast | **Apple Podcasts** e o feed RSS do programa, com todos os episódios. **NeoDB**: nota | nenhuma | Podcast Index | o RSS de cada programa | NeoDB, quando tem |
| Audiolivro | **LibriVox**: domínio público, com capítulos e leitores. **Apple Books**: os comerciais. Wikipedia: o livro que é lido, com sinopse, autor e personagens | nenhuma | nenhum | os mais ouvidos da Apple; os futuros não têm lista | nenhuma |
| Jogo de tabuleiro | Wikipedia e Wikidata: os mais conhecidos | **BoardGameGeek** (token): tudo | nenhum | nenhuma lista | BoardGameGeek |
| Vídeo | **YouTube**, colando o link na busca: título, canal, miniatura | YouTube Data API: duração e data | nenhum | não se aplica | nenhuma |

- **Sem chave nenhuma** os doze tipos têm busca **(2026-12-22)**. Filme é achado pela Wikidata quando não há chave do TMDB nem catálogo do IMDb; com o catálogo, funciona com o esqueleto do IMDb mais a sinopse, a capa e o elenco da Wikipedia e da Wikidata; a tela diz que uma chave do TMDB traz o pôster. Jogo de tabuleiro acha só os mais conhecidos.
- Cada tipo tem uma **ordem de fontes** que a pessoa pode mudar arrastando. Todas as que estiverem prontas respondem à busca, uma depois da outra, cada uma numa fileira própria, mesmo quando uma falha **(2026-12-22; antes eram duas, decisão do dono de 2026-12-11)**. Quando a obra é adicionada, a escolhida é a base e as outras completam o que faltar, como o logo do TMDB sobre os dados do TVmaze **(minha)**.
- Onde não existe lista de lançamentos (livros futuros, quadrinhos, audiolivros comerciais, tabuleiro), a pessoa põe a data na página da obra, como uma agenda de uma data só, e ela vai para o calendário.
- **A nota do público** é a do site que as pessoas de cada tipo olham **(você, 2026-12-22)**; sem ela, vale a próxima da coluna. Quadrinho e audiolivro não têm nenhuma, porque nenhuma fonte permitida dá.
- **Ligar um tipo** que tem fonte com chave mostra, nos ajustes, qual chave melhora aquele tipo e um botão que abre o cartão dela **(você)**.
- **On the web:** a página da obra leva à página dela em cada site que a conhece. O NeoDB e o Comic Vine pedem esse link em troca dos dados **(minha, 2026-12-22)**.
- O app não usa endereço não oficial que os termos proíbem: a busca escondida do IMDb, a raspagem do Rotten Tomatoes e do HowLongToBeat, a Audible e o Audnexus.
- **Sinopses em português** quando a fonte tiver (TMDB, Wikipedia e as edições em português da Open Library têm); senão, em inglês **(você)**. O português só cede quando tem menos de 500 caracteres e o inglês tem pelo menos o dobro **(minha, 2026-12-22)**: assim uma linha solta não substitui uma sinopse inteira.
- **Da Wikipedia entra só a seção de sinopse** (Premise, Overview, Sinopse), cortada antes de falar de temporadas seguintes; nunca a seção do enredo, que conta o final. Um filme sem essa seção fica com a sinopse curta do TMDB, nunca com o começo do enredo **(você, 2026-12-22)**. O começo do artigo só preenche uma obra sem nenhuma outra sinopse **(minha, 2026-12-22)**.
- **O título público de uma obra pode sair do computador** para NeoDB (com quem a fez), Steam, IGDB, MangaDex e Wikidata, só quando a fonte não conhece nenhum código dela **(você, 2026-12-22)**. É o título como a primeira fonte o escreveu, nunca como a pessoa o mudou, e nunca o de uma obra feita à mão.
- Toda nota externa guarda a fonte e a data, e mostra "via MDBList" quando vier de lá.
- Toda consulta se identifica com o nome e a versão do app e, como contato, o endereço do repositório, nunca o e-mail da pessoa. Cada fonte tem seu freio: 1 por segundo no MusicBrainz, 20 a cada 10 segundos no TVmaze, 4 por segundo no IGDB, e controle diário no MDBList e na OMDb.
- Chaves e segredos ficam no cofre de credenciais do Windows **(minha)**. Nenhuma chave aparece em cópia de segurança, exportação ou registro de erro, como na versão 1.
- Continua valendo da versão 1: só o Rust fala com as fontes, e só envia texto de busca, temas e códigos de obras.

### Catálogos baixados

Um catálogo é a cópia de uma fonte guardada no computador. Com ele, a busca daquele tipo também roda na máquina; o texto ainda vai às fontes prontas, cada uma numa fileira própria (ver abaixo).

| Catálogo | Serve para | Tamanho baixado | A fonte renova |
|---|---|---|---|
| IMDb | filme e série: títulos, episódios, notas | cerca de 825 MB, com os títulos do Brasil e de Portugal; o elenco por nome acrescenta cerca de 1,1 GB | todo dia |
| Open Library | livro: obras, autores, notas | cerca de 3,4 GB | todo mês |
| VNDB | visual novel | cerca de 196 MB | todo dia |
| Podcast Index | podcast | cerca de 1,9 GB, e cerca de 8,7 GB livres no disco durante a construção | toda semana |
| manami | anime antigo | cerca de 60 MB | parado desde julho de 2026 |

- **Nada é baixado sem a pessoa pedir.** O cartão da fonte mostra o tamanho e um botão de baixar. Ao ligar um tipo pela primeira vez, o app oferece o catálogo daquele tipo **(minha)**. O IMDb permite a cópia para uso pessoal; baixar só quando a pessoa pede é a leitura mais prudente dos termos dele.
- O app guarda só os campos que usa, num arquivo SQLite próprio dentro da pasta de dados. Esse arquivo fica **fora da cópia de segurança**, porque dá para baixar de novo **(minha)**.
- A busca olha primeiro o catálogo e depois cada fonte pronta, cada uma numa fileira própria **(2026-12-22)**. A fonte ao vivo também é chamada para os detalhes da obra escolhida (imagens, sinopse).
- Renovação ao abrir o app, em segundo plano, com o andamento visível no cartão: no máximo uma vez por semana para IMDb, VNDB e Podcast Index, e uma vez por mês para a Open Library. A pessoa pode desligar a renovação **(minha)**.
- Do que um catálogo acha, só saem os códigos dos resultados, para a fonte ligada que dá a capa. Ao abrir ou adicionar um resultado, os códigos, o título e quem fez a obra vão às fontes ligadas que a completam, como em qualquer obra. Nada tirado dele entra no repositório.

### Manter em dia

O app confere as obras que a pessoa acompanha **ao abrir**, em segundo plano; nada roda com o app fechado. Isto substitui o agendamento de atualização da versão 1. A regra vem do MediaTracker **(minha)**: uma obra é conferida de novo quando a última checagem passou de

- **1 dia** para o que sai toda semana: anime e mangá em andamento, série em exibição, podcast;
- **3 dias** para filme e jogo que ainda não saíram;
- **7 dias** para livro, quadrinho, música e audiolivro, e para a série que a pessoa terminou, vinda do TVmaze ou do TMDB, para avisar da temporada nova;
- **30 dias** para obra terminada e para jogo de tabuleiro.

Mais regras:

- Onde a fonte tem uma lista do que mudou (TVmaze, TMDB), o app pergunta primeiro o que mudou e só busca as obras da lista. Se o app ficou fechado mais tempo do que essa lista cobre, ele confere todas.
- Vale a mesma regra do botão de sincronizar: nunca mexe no que a pessoa registrou. Temporada nova de obra terminada vai para "New for you". Capítulo novo atualiza o total provisório.
- A checagem também cumpre os prazos de guarda das fontes: o que veio do TMDB é renovado antes de 6 meses, e a duração vinda da API do YouTube antes de 30 dias.
- Salvar uma chave confere de novo, na mesma hora e em segundo plano, as obras dos tipos daquela fonte, para ganharem capa, elenco e notas.
- Um ajuste desliga a checagem ao abrir e a de depois da chave; o botão de sincronizar continua funcionando.

### Lançamentos

O Discover ganha uma aba **"New releases"** com listas por tipo. A pessoa quer ver os lançamentos de todos os tipos **(você)**; o lugar da aba é decisão minha **(minha)**. As listas:

- filmes em breve e em cartaz, pelo TMDB (com chave);
- a agenda de séries, pelo TVmaze;
- a temporada de anime, pelo Kitsu ou pelo MyAnimeList;
- capítulos recentes de mangá, pelo MangaDex;
- jogos novos e "em breve", pela Steam;
- livros em alta, pela Open Library;
- discos novos dos artistas que estão na lista, pelo Deezer.

Essas listas são iguais para todo mundo, então pedi-las não revela nada sobre a pessoa. Cada item tem "Add" e "Not interested", como as sugestões.

### Página de provedores

Fica em Settings, na aba Sources, e se inspira na do Floppy, que a pessoa testou e aprovou **(você)**.

- **Um cartão para cada fonte conhecida**, inclusive as que não funcionam: todas as dos cinco concorrentes e as da pesquisa, cerca de 60 **(você)**.
- O cartão mostra logo, nome, uma frase do que faz, os tipos que serve e um destes estados:
  - **Ready**: funciona;
  - **No key needed**: funciona sem chave;
  - **Needs key**: a chave falta;
  - **Needs attention**: a chave falhou;
  - **Not available**: não dá para usar, com o motivo, por exemplo "os termos proíbem apps de lista", "o serviço acabou" ou "sem API pública";
  - **Not yet supported**: o app ainda não fala com ela; o cartão diz em que etapa chega, ou que não está previsto.
- No topo há busca e três filtros: tipo de mídia, papel (dados ou importação), e "In use now" **(você)**. Este mostra só as fontes que funcionam agora: ligadas, com a chave salva quando precisam de uma, com pelo menos um dos seus tipos ligado e, quando a fonte é só um catálogo (IMDb, manami e Podcast Index), com ele baixado. Uma chave recusada continua na lista, com o aviso.
- Ao abrir um cartão, aparece **o que a fonte dá para cada tipo**: busca, detalhes, capa, logo, fundo, elenco, nota, lançamentos. Cada item vem marcado como ativo ou como dependente da chave. A ideia vem do Floppy.
- Ao abrir um cartão também aparece **a conexão**:
  - o campo da chave, mascarado;
  - um link para criar a chave e o passo a passo;
  - **Save**, que faz uma consulta de prova; erro 400, 401 ou 403 recusa a chave e mostra o motivo, e sem resposta da fonte a chave é salva com um aviso;
  - **Remove**;
  - a data da última checagem e o último erro.
- Cada fonte que funciona tem um **interruptor**. Ele serve para quem não quer que nada vá a um certo site. Desligar não apaga obras: elas ficam com os dados que já têm **(minha)**. O Floppy não tem esse interruptor.
- O cartão de uma fonte com catálogo mostra o tamanho, a data e os botões de baixar, atualizar e apagar.
- A ordem de fontes de cada tipo se muda na mesma aba **(minha)**.
- Os importadores (Letterboxd, Goodreads e os outros da seção Importar) aparecem na mesma página, no filtro de importação, e levam à tela de importação.
- Servidores de mídia e plataformas que o Floppy liga aparecem como "Not yet supported": Plex, Jellyfin, Kodi, Xbox, PlayStation, Kavita, Komga e outros. Cada um é um trabalho próprio, para conversar depois **(minha)**.

**Créditos.** Uma tela em Settings reúne os créditos que as fontes exigem:

- o logo e a frase do TMDB;
- JustWatch, para "onde assistir";
- a frase do IMDb;
- o link do TVmaze;
- o crédito do MangaDex;
- MyAnimeList, Kitsu, MangaUpdates, Open Library, MusicBrainz, Steam, IGDB e as outras que estiverem ligadas.

O Comic Vine pede ainda "Data: Comic Vine", com link, em cada página de quadrinho.

## Página da obra

Substitui a página da versão 1, que lembrava demais o Floppy **(você)**. Mistura IMDb, Metacritic, Letterboxd e MyAnimeList. De cima para baixo:

1. **Faixa de topo:** a capa desfocada ao fundo ou, quando a pessoa escolheu um banner, a imagem dela atrás de todo o cabeçalho (capa, título e bilhete), sumindo num degradê na parte de baixo **(você, 2026-12-22)**; a capa à esquerda, o título, o tipo, o ano, o criador e até 3 temas.
2. **A sua parte:** situação, progresso, nota e o botão de sincronizar. Fica sempre aqui.
3. **Três números lado a lado**, como no IMDb: a sua nota, a nota do público e a popularidade na fonte (posição ou número de membros). Abaixo, a frase de comparação da versão 1. A crítica (Rotten Tomatoes, Metacritic) fica numa linha própria, como no Metacritic. O Rotten Tomatoes mostra sempre a crítica e o público juntos, cada um com a figura do seu estado: tomate, mancha, balde cheio ou tombado, e um selo quando o site certificou **(você, 2026-12-24)**. As figuras foram desenhadas para o app, porque as dos sites são deles **(minha)**. Quando falta uma nota que uma chave traria, a página diz qual chave.
4. **Sinopse na largura toda** **(você)**, em duas colunas quando é longa. A sua nota e a sua resenha dividem uma linha, e as notas das fontes vêm embaixo, na largura toda, em linhas que terminam juntas **(você, 2026-12-24)**. A resenha é uma caixa de tamanho fixo, com até 500 caracteres. Uma resenha antiga mais longa fica inteira **(você, 2026-12-22)**.
5. **Ficha de fatos**, como no MyAnimeList: formato (TV, filme, OVA, capa dura…), episódios ou páginas, situação de publicação, datas, estúdio ou editora, **obra de origem** (mangá, light novel, original…), gêneros e títulos alternativos.
6. Onde assistir.
7. O bloco do tipo: grade de episódios, quadrados de capítulos, faixas do álbum, partidas do jogo de tabuleiro. Na série, o bloco tem duas partes **(você)**:
   - **Episódios vistos:** uma grade por temporada, um quadrado por episódio, que mostra de longe o que já foi visto e o que falta. Escolher um episódio deixa marcar tudo até ele, ou desmarcar dele em diante.
   - **Notas dos episódios**, como no SeriesGraph, em quatro visões **(você)**: Grid (temporadas em colunas, episódios em linhas), Wrapped (cada temporada num bloco), Timeline (as notas na ordem dos episódios, com uma linha por temporada) e List. Cada uma mostra as suas notas, as do público ou as duas lado a lado, com a cor da faixa de nota. Escolher um episódio abre um painel com a nota e uma resenha curta.
   - Vale para tudo que tem partes **(você)**: episódios, volumes de mangá, atos de livro, edições de quadrinho, faixas de música e capítulos de audiolivro. Mangá alterna entre volumes e capítulos, e livro entre atos e capítulos, na própria página; os ajustes dizem qual abre primeiro **(você, 2026-12-22)**.
   - Sempre há uma parte escolhida, e a Timeline deixa escolher qualquer uma, mesmo sem nenhuma nota **(você, 2026-12-22)**.
   - **Volumes que você tem**, só no mangá: um quadrado por volume, para marcar os da estante **(você, 2026-12-22)**.
   - As notas do público vêm do TVmaze, na mesma resposta que já trazia a ficha: nenhum pedido novo sai **(minha)**. As do IMDb por episódio pediriam baixar o catálogo dele de novo, então ficam para depois.
   - Quando nenhuma fonte lista as partes, o total da obra diz quantas são; sem isso, a pessoa diz. A nota de uma parte nunca muda a nota da obra.
8. Pessoas, trailer (abre no navegador) e histórico de passadas. O elenco e a equipe são duas fileiras de retratos altos, do tamanho das capas, com o nome em negrito e o papel embaixo, sem rosto redondo **(você)**. Da equipe entram criação, direção, roteiro, música, fotografia e arte; produtores não, porque são muitos.
9. **Related** e **Recommendations**, em blocos separados.
10. Suas tags e coleções.

**Notes** **(você, 2026-12-22; numa página própria desde 2026-12-24)**: a entrada fica na página da obra, na mesma linha de Tags, Collections e Calendar, e abre uma página só para as notas daquela obra, com um botão que volta para a obra e o menu sempre à mão. quantas notas a pessoa quiser em cada obra. Cada nota é uma folha livre, no espírito do Paint e do OneNote: texto em qualquer lugar, post-its, caneta, marca-texto, linhas, setas, formas, borracha e fotos (escolhidas, coladas ou soltas na folha), com desfazer e refazer. A folha tem largura fixa e cresce para baixo; as cores são da pessoa e não mudam com o tema. As fotos vão para as cópias de segurança **(minha)**.

- As partes 1 e 2 são fixas. As outras podem ser escondidas e reordenadas nos ajustes, numa lista só, que vale para todos os tipos **(minha)**.
- Seção sem dado não aparece.
- Uma maquete clicável é mostrada à pessoa antes de construir a página.

## Progress

Uma página com tudo o que está em andamento, de todos os tipos ligados **(você)**.

- Cada linha mostra a capa, o feito sobre o total, a porcentagem, quanto falta na unidade do tipo e quanto tempo falta.
- Ordem: menos tempo restante, menos unidades restantes, mais perto do fim, ou atividade mais recente. Filtro por tipo.
- O tempo restante soma a duração de cada parte não vista. Sem duração de algumas, usa a média das que têm; sem nenhuma, usa 30 minutos por episódio, ou 23 para anime. A cadeia vem do Floppy.
- Para leitura, o tempo restante usa as regras de "Tempo gasto".
- Sem total conhecido, a linha diz "no total yet" e não mostra porcentagem. Se a sincronização souber o último capítulo disponível, a linha usa esse número como total provisório, marcado como tal.
- **Na etapa A** ainda não existem partes nem durações. Por isso a migração 002 dá a cada passada um número "feito" e a cada obra um "total", que a pessoa digita. A Progress da etapa A mostra feito, total, porcentagem e quanto falta na unidade, sem tempo restante. Na etapa C, os episódios marcados passam a preencher o feito, e o +1 soma um a ele **(minha)**.

## Calendário

Na versão 2, o calendário montado pela pessoa é a forma principal de acompanhar anime semanal e mangá, porque nenhuma fonte informa a data de cada capítulo e as fontes de anime estão fechando **(você)**.

**Agenda da pessoa.** Ela cria uma regra com:

- título;
- repetição: dias da semana, a cada N dias, ou uma data só;
- hora e fuso;
- data de começo e, se quiser, de fim;
- pausa até uma data, para hiato;
- obra ligada, opcional.

Exemplo: "One Piece, todo domingo, 00:00 de Tóquio". As datas seguintes são calculadas na hora, sem guardar uma por uma **(minha)**. "A cada N dias" conta a partir da data de começo. Cada regra guarda o próprio fuso, e a conversão para o fuso da pessoa respeita o horário de verão dos dois lados **(minha)**.

**Datas das fontes.** As obras da lista ganham datas automáticas, que aparecem como "esperadas":

- próximos episódios de série, pelo TMDB ou TVmaze;
- dia e hora de exibição de anime, pelo Kitsu (sem chave) ou pelo MyAnimeList (com chave), convertidos do horário do Japão para o fuso da pessoa; o Shikimori ficou de fora, porque a API dele pede um aplicativo registrado com conta **(minha, 2026-12-22)**;
- lançamento de filmes, jogos e livros planejados. Onde nenhuma fonte dá a data, a pessoa põe uma agenda de uma data só na obra **(minha, 2026-12-22)**.

**Quando as duas falam da mesma obra (minha, 2026-12-22).** A agenda da pessoa vale mais: enquanto ela repete, as datas das fontes para aquela obra somem. O dia de um anime só é estimado de hoje em diante, por até 90 dias ou até o fim conhecido, e só quando a fonte dá o próximo episódio, o fim ou o total; sem isso, o app não chuta. Episódios que saem juntos aparecem numa linha só. Obras largadas não entram.

**Tela.** Visão de mês, em lista e por Season. No alto ficam só o mês, a busca por título e um botão, "Options", que abre um painel com a visão, o que aparece, "Save for another calendar" e "New schedule" **(você, 2026-12-25)**; um número no botão diz quantas coisas estão desligadas, e em Season e In theaters um botão "All dates" volta às datas **(minha)**. No painel, um botão por tipo mostra ou esconde cada um, e é o único filtro de tipo **(você, 2026-12-24)**. A chave "Planned" mostra ou esconde as obras planejadas, também entre os lançamentos, e um campo deixa só o que tem aquele título no mês da tela **(você, 2026-12-24)**. Clicar numa data abre a obra. A página da obra mostra a próxima data e as agendas dela **(minha, 2026-12-22)**. Na página de um filme, a pessoa escreve até quando ele fica em cartaz ("In theaters until"), porque nenhuma fonte informa isso; o dia aparece no calendário como "Last day in theaters", com linha cheia, por ser uma data dela **(você, 2026-12-24)**. A pessoa pode salvar os próximos 12 meses num arquivo `.ics` para o Google Calendar ou o Outlook, no botão "Save for another calendar"; é um arquivo salvo uma vez, não um endereço que fica no ar. Aviso do Windows na hora de um lançamento fica para depois **(minha)**.

**Em cartaz (você, 2026-12-24).** A visão "In theaters" do calendário tem só filmes: os que estão em cartaz e até quando, em lista, com a data editável na própria linha. Sem cidade, vale quem estreou no país nas últimas 6 semanas, pelo TMDB, mais quem tem último dia escrito **(minha)**. No Brasil, a pessoa escolhe a cidade e, nela, redes, cinemas públicos ou cinemas avulsos **(você)**.

O que cada cinema exibe vem dos dados abertos da ANCINE: a [bilheteria diária informada pelas exibidoras](https://www.gov.br/ancine/pt-br/oca/dados-abertos) e o registro de salas e complexos, sem chave **(minha)**. O arquivo tem 1,2 GB, e o app lê só o fim dele, umas 15 MB: a lista do que há dentro e as últimas 5 semanas. Termos lidos em 2026-12-24: a página pede crédito e o mesmo tipo de licença ao compartilhar, e o rodapé do site diz CC BY-ND 3.0; o app mostra os dados só para a pessoa, dá o crédito na tela e em Settings, e não os redistribui. Nada é lido antes de a pessoa pedir, e a cidade não sai do computador. Um filme conta como em cartaz se passou na última semana de programação (de quinta a quarta) que aquele cinema informou. Ficaram de fora: a API da Ingresso.com, que exige código de parceiro e proíbe cópia automática; as APIs pagas de sessões; e as páginas de cinemas que não informam à ANCINE, como o MASP. Nenhuma delas dá o último dia de um filme.

**Cinemas da pessoa (você, 2026-12-24).** Quem não informa à ANCINE, como o MASP, a pessoa cadastra à mão, em qualquer país. O cadastro tem só o nome; o país e a cidade são os que estão escolhidos na hora, e sem cidade o cinema vale para o país todo **(minha)**. A pessoa marca quais filmes da lista dela passam ali, na janela "Your cinemas" ou na página do filme, e o cinema entra no filtro com os outros. Escolhidos só cinemas da pessoa, aparece só o que ela marcou. Um filme sai de lá quando o último dia dele passa ou quando é desmarcado; marcar de novo apaga um último dia que já passou **(minha)**. O último dia é do filme, e não de cada cinema **(minha)**. Tabelas `cinema` e `cinema_work`, na migração 019: apagar um cinema não mexe nos filmes.

**Lançamentos fora da lista (você, 2026-12-23).** O calendário mostra também o que sai em cada dia, mesmo que não esteja na lista, com uma chave para ligar e desligar tudo e um botão por tipo. A visão de 3 semanas saiu **(você, 2026-12-24)**. Filmes, séries e jogos ficam no calendário; anime e mangá têm ainda a visão **Season**, com as obras de cada estação do ano. Ela fica dentro do Calendar e abre na estação de hoje, com a anterior e a próxima a um clique **(você, 2026-12-24)**. Cada capa tem um cronômetro até o próximo episódio ou a estreia, segundo a segundo quando a fonte dá a hora e em dias quando não dá **(você, 2026-12-24)**. Desenho e fontes em [2026-12-23-release-calendar.md](../plans/2026-12-23-release-calendar.md).

## Sincronizar

Um botão na página de cada obra que veio de uma fonte **(você)**.

- Busca de novo os dados da obra, ignorando o agendamento de atualização da versão 1.
- Conta o que mudou: "2 new chapters, latest is 1,131", "status: finished airing", ou "Nothing new".
- **Nunca mexe** em nota, resenha, situação, progresso, datas ou temas da pessoa, como já vale para a atualização na versão 1.
- Série usa o último episódio já exibido. Mangá usa o último capítulo disponível no MangaDex ou no MangaUpdates, guardado como texto (existem capítulos como "12.5"), com a fonte e a data da checagem. O total do MyAnimeList só vale quando a obra termina.
- Um segundo clique na mesma obra em menos de 10 segundos é ignorado **(minha)**.
- Obra terminada que ganha continuação ou temporada nova aparece em "New for you"; a situação dela não muda sozinha, como na versão 1.
- Obras de cadastro manual não têm o botão.

## Tempo gasto

Cada passada guarda até três números, e a tela mostra o melhor que houver **(você)**:

1. **o tempo real** que a pessoa digitou, por exemplo "47 min" em O Hobbit; sempre vence;
2. **a duração da fonte**, como a duração de um filme ou de cada episódio visto;
3. **uma estimativa**, feita pelo app.

Estimativas iniciais. São suposições, editáveis nos ajustes **(minha, aceita por você)**:

| Tipo | Estimativa |
|---|---|
| Livro | páginas × 275 palavras por página ÷ 250 palavras por minuto (a média de leitura de adultos fica entre 238 e 260) |
| Mangá | 6 minutos por capítulo |
| Quadrinho | 12 minutos por edição |
| Jogo | o tempo médio para zerar do IGDB, se a pessoa não digitar horas |
| Audiolivro | a duração da edição |
| Podcast, música | a duração de cada episódio ou faixa |
| Jogo de tabuleiro | a duração média de uma partida no BoardGameGeek |
| Vídeo | a duração do vídeo, se o oEmbed não der, nada |

- Toda estimativa aparece com "about" e uma faixa de 80% a 120% do valor, por exemplo "about 7–9 h" **(minha)**. Duração da fonte e tempo real aparecem como número exato.
- O tempo entra nas estatísticas por tipo, por tema e no total geral. Uma obra conta inteira em cada tema que tem, e a tela avisa que a soma dos temas passa do total.
- Páginas, capítulos e edições continuam contados à parte, como na versão 1.
- Tempo real é por passada, porque reler custa outro tempo; na página da obra aparece somado **(minha)**.
- O tempo gasto não existe na etapa A. Ele começa na etapa C, com as durações das partes e o campo de tempo real, e fica completo na etapa G **(minha)**.

## Tags e coleções

**Tag** é uma etiqueta livre da pessoa, como "DVD" ou "terror muito foda" **(você)**.

- Não diferencia maiúscula de minúscula. Cor opcional. É criada ao digitar.
- Clicar numa tag abre a biblioteca filtrada por ela.
- Tag não é tema: tema vem da lista do app e alimenta as sugestões; tag é só da pessoa e não alimenta nada **(minha)**.
- Tags se põem em obras, não em temporadas ou episódios. Filtrar por várias tags mostra as obras que têm todas, como os temas. O filtro de tags fica na mesma barra de filtros da biblioteca **(minha)**.

**Coleção** é um grupo com nome e descrição, que mistura tipos e aceita ordem manual **(você)**. A página "Collections" lista todas. Coleção automática por regra e tier list ficam para depois.

- Uma obra pode estar em várias coleções. A ordem é de cada coleção. Uma coleção pode ficar vazia. Apagar uma obra a tira das coleções **(minha)**.

## Discover

É a página "Suggestions" da versão 1, com o "New for you" junto e sem um motor novo **(você)**. Mantém todas as regras de sugestão, motivo e aviso da versão 1. Também ganha:

- abas por tipo, só dos tipos ligados;
- "Not interested" com uma prateleira para desfazer, que vem do Floppy;
- a aba "New releases", descrita em [Lançamentos](#lançamentos).

**Navegar como num streaming (você).** O Discover é também o lugar de passar o olho por filmes, séries e os outros tipos, como no catálogo da Netflix ou do Telecine:

- No alto, filtros por tipo (All e os tipos ligados).
- Abaixo, fileiras de capas que correm de lado: populares, mais bem avaliados, lançamentos, "Because you liked <obra>" e gêneros.
- Cada capa oferece três ações:
  - **Bookmark:** põe a obra na lista como Planned, num clique;
  - **Add to list:** a pessoa escolhe a situação;
  - **Hide from Discover:** a obra vai para a prateleira "Not interested", com Undo.
- Uma obra que já está na lista mostra a situação dela no lugar do Bookmark.
- Os dados:
  - As listas de populares e de lançamentos vêm das Sources ao vivo que estiverem ligadas: TMDB com chave para filmes e séries, IGDB e BoardGameGeek com chave, e Kitsu, MyAnimeList, Open Library, Steam, VNDB, MusicBrainz e Apple para os outros tipos. Essas chamadas não levam nada da pessoa.
  - Um catálogo baixado preenche no computador as fileiras de mais bem avaliados, por gênero e por ano. Ele não tem imagens; a capa vem pelo código, de uma Source ligada, ou é desenhada.
- Uma maquete é mostrada antes de construir.

**O que já está construído (maquete aprovada em 2026-12-21, você).** A primeira parte do Discover veio antes da etapa D ([maquete](../../mockups/2026-12-07-discover.html)):

- "All" tem uma fileira de populares por tipo, com "See all"; cada tipo tem uma grade grande que cresce conforme a pessoa desce.
- Os populares vêm da primeira fonte pronta que tem essa lista, na ordem da pessoa: TMDB, Kitsu, MyAnimeList, Open Library, IGDB, Steam, VNDB, MusicBrainz, Apple ou BoardGameGeek. O TVmaze e o MangaDex não entram: não têm lista de populares que sirva. Quadrinhos e vídeos não têm lista em fonte nenhuma, por isso o Discover não os mostra. Sem o TMDB pronto, o catálogo do IMDb responde por filmes e séries, com os mais votados.
- Com o catálogo do IMDb ou da Open Library no computador, filmes, séries e livros também aparecem **de A a Z**: os 5.000 mais conhecidos, com uma barra de letras. "The", "A" e "An" não contam. Uma letra faz a lista começar nela, em vez de rolar até ela: desenhar milhares de capas acima travaria a tela **(minha)**.
- Uma obra que já está na lista fica no lugar dela, com a situação e a nota.
- As listas ficam na memória até o programa fechar, os ajustes abrirem ou outra fonte ou catálogo ficar pronto, para o Voltar ser imediato **(minha)**.

**O resto do Discover (etapa D, construída em 2026-12-22; [plano](../plans/2026-12-22-stage-d-discover.md)):**

- Três partes: **Browse**, **Suggestions** e **New releases**. "All" abre com um destaque e as fileiras "New for you", sugeridas, "Because you liked", lançamentos, populares por tipo, mais bem avaliados e um gênero de que a pessoa gosta. Fileira sem nada não aparece.
- **Um filtro só (você, 2026-12-24).** O funil abre uma janela pequena com caixas de marcar: tipos, gêneros e, no catálogo do IMDb, décadas, mais a ordem (Popular, Best rated ou A to Z). Dá para marcar vários de cada. Nada muda até "Show"; o que está em uso fica na página, cada um com o seu X, e Voltar traz a escolha anterior. A mesma janela serve às páginas de cada tipo. Vários tipos juntos dividem uma grade, um de cada por vez, e a janela diz quais deles têm uma lista assim **(minha)**.
- O motor das sugestões roda na tela, com as notas da pessoa; o Rust só busca as candidatas, uma vez por dia (de novo na abertura seguinte se alguma fonte não respondeu), e as guarda em arquivo por até 30 dias **(minha)**.
- **O que passa a sair do computador:** os códigos de até 5 obras de cada tipo com nota 80 ou mais e, para cada tipo, o nome de até 4 gêneros do app. O gênero escolhido em Browse também vai para a fonte. Um tema criado pela pessoa nunca sai. Nota nenhuma sai. Desligar as sugestões para o envio **(minha)**.
- Uma temporada seguinte de anime não é sugerida a quem não tem a primeira na lista **(minha)**.
- Livros não têm lista de lançamentos em fonte nenhuma: a Open Library diz o que está sendo lido na semana. Isso aparece em New releases com esse nome, e não na fileira "New releases" de "All" **(minha)**.
- Discos novos vêm do ListenBrainz, e não do Deezer da versão 1 **(minha)**.
- "Hide from Discover" em toda capa, com Undo, e a prateleira "Not interested" em Settings, Menu and pages.
- **A fila (você, 2026-12-23).** O destaque de "All" é uma fila, como a de descobertas da Steam: 12 sugestões, uma por vez. "Next" passa adiante sem esconder; a obra pulada fica fora das próximas filas por 30 dias e depois pode voltar **(você; o prazo é meu)**. No fim, a pessoa pode começar outra na hora **(você)**. A incompleta se renova em 7 dias **(você)**, e a terminada, no dia seguinte **(minha)**. Ela fica num arquivo da pasta de dados, e nada dela sai do computador.

**A busca no mesmo estilo (você).** O resultado da barra de busca também vira fileiras de capas, com as mesmas três ações. "In your list" vem primeiro, e depois uma fileira por fonte pronta de cada tipo, com o catálogo primeiro. Quando a fonte ao vivo tem mais resultados, "Show more" pede a página seguinte só a ela. Um resultado que já está na lista aparece em "In your list", mesmo quando só a Source reconheceu o título digitado. Clicar na capa de um resultado abre a página dele só para olhar: nada entra na lista até a pessoa escolher a situação ali, ou usar o Bookmark ou o "Add as" da capa **(você)**. Abrir uma página e voltar mantém os resultados **(você)**. Capa vem antes do texto; o texto fica curto: título, ano e o tipo.

## Importar

Traz o histórico de outros serviços sem redigitar **(você)**. A ordem de construção é a da lista:

| Serviço | Como | Notas |
|---|---|---|
| Letterboxd | arquivo zip exportado pelo site | sem código de obra: casa por título e ano |
| MyAnimeList | arquivo XML exportado | traz o código MAL; casa exato. O mesmo formato serve para o Kitsu e outros programas |
| Goodreads | arquivo CSV | casa por ISBN, depois por título e autor |
| StoryGraph | arquivo CSV | casa por ISBN, depois por título e autor |
| IMDb | arquivo CSV de notas, de "watchlist" e de listas | traz o código IMDb |
| Trakt | arquivo zip exportado | traz códigos TMDB e IMDb |
| Audiobookshelf | endereço e token do servidor da pessoa | o servidor é dela; nada sai da rede dela |
| Simkl, Hardcover, HowLongToBeat, BoardGameGeek, podcasts (OPML) | arquivo exportado | entraram depois da pesquisa de 2026-12-23 **(minha)** |
| Skoob | fora | não tem exportação oficial, e o app não pede a senha da pessoa |

**Regras de toda importação (minhas):**

- O arquivo é lido no computador. Para achar a obra nas fontes, só o título, o ano e os códigos saem dele, como em qualquer busca.
- O app faz uma cópia de segurança antes de importar.
- Antes de gravar, uma tela de revisão mostra três grupos: casadas, em dúvida (a pessoa escolhe entre candidatas) e não achadas (a pessoa adiciona à mão ou pula).
- **Nunca cria uma segunda cópia** de uma obra que já está na lista, e **nunca sobrescreve** o que a pessoa registrou. Só preenche o que está vazio.
- Conta como casada só a obra achada por código (MAL, IMDb, TMDB), por ISBN, ou por título e ano exatos (título e autor em livro, audiolivro e podcast, cujo ano muda com a edição). Todo o resto vai para "em dúvida" **(minha)**.
- Nota é convertida para 0 a 100: escalas de 5 estrelas vezes 20, escalas de 10 vezes 10. Vazio ou zero significa "sem nota", não nota zero.
- A Situação de uma obra que já está na lista não muda. Uma opção, desligada, deixa o arquivo decidir a das que estão só como Planned.
- Situação, datas, revisões (como passadas novas) e resenhas são trazidas. Listas do serviço viram coleções e "shelves" viram tags, se a pessoa quiser.
- No fim, um relatório diz o que entrou, o que foi pulado e por quê.

## Cores e aparência

A cor de faixa continua só nas notas, como na versão 1. Esta seção trata das outras cores da interface.

**A regra das três cores (você).** Cada tema usa duas cores de base que combinam entre si e chamam pouca atenção: fundo, painéis, linhas e texto secundário, o que a pessoa não precisa ler. Uma terceira cor, o destaque, combina com essas duas mas contrasta muito com elas. O destaque vai só no que a pessoa deve ler primeiro: títulos de seção e o item ativo. Ele é usado com pouca frequência, para não perder a força. Os temas prontos escolhem o destaque por essa regra, e o cálculo das 5 cores segue a mesma combinação.

- **A cor que chama (você, 2026-12-24).** Só o destaque não bastava: em alguns temas ele fica perto do texto. Uma cor de contraste vai no que a pessoa deve ver antes de tudo: os números grandes, a ação principal e o último dia de um cronômetro. O app a calcula de cada tema: entre poucas cores vivas, a mais longe do destaque, do texto e do fundo, sempre legível (4,5:1) **(minha)**.
- A pessoa escolhe **4 cores**: fundo, painéis, texto e destaque. O app calcula as outras 5: menu, realce, linhas, texto secundário e texto sobre o destaque. Um modo avançado deixa editar as 9 **(você)**.
- Cada cor tem campo em hexadecimal, como nas faixas. Aceita `#rgb` e `#rrggbb`, com ou sem `#`.
- **Temas prontos:** Dark (o atual), Light, Catppuccin Mocha, Catppuccin Latte, Dracula, Nord e Gruvbox Dark. Todos têm licença livre (MIT).
- **Contraste:** o app confere texto sobre fundo e sobre painel, texto secundário sobre painel, texto sobre destaque e destaque sobre fundo, pelas regras do WCAG 2 (4,5:1 para texto, 3:1 para partes da interface). Contraste ruim gera um aviso, **sem bloquear**.
- **Importar e exportar:** um JSON próprio, mais paletas Base16 e Base24. Ao importar, aparece uma prévia com "Apply" e "Undo". O app nunca aceita CSS, porque CSS pode carregar coisas da internet.
- Temas importados ou criados ficam numa lista "My themes", ao lado dos prontos, e podem ser apagados. Depois de aplicar um tema, "Undo" volta ao anterior uma vez, até o app fechar **(minha)**.

O JSON próprio **(minha)**, em que só as 4 primeiras cores são obrigatórias:

```json
{
  "name": "My theme",
  "base": "dark",
  "colors": {
    "background": "#161512",
    "panel": "#201e1a",
    "text": "#f2f0eb",
    "accent": "#a7adff",
    "sidebar": "#0f0e0c",
    "raised": "#2c2a26",
    "border": "#34312c",
    "textMuted": "#9c9890",
    "textOnAccent": "#131428"
  }
}
```

Base16 e Base24 viram esse formato assim: `base00` vira background, `base01` panel, `base02` raised, `base04` textMuted, `base05` text e `base0D` accent. O sidebar vem de `base10` no Base24; no Base16, é calculado. O campo `variant` vira `base`.

## Ajustes

Continuam todos os da versão 1, menos "menu no topo". Entram estes, agrupados em cinco abas, com os parecidos juntos **(você)**:

| Aba | Ajustes |
|---|---|
| Appearance | tema e cores; fonte; tamanho do texto; densidade; cantos; tamanho das capas; temas por cartão |
| Appearance, "Dates and time" | formato de data; hora em 12 ou 24 h; primeiro dia da semana; formato de duração ("1h 30m" ou "90 min"); e o tempo gasto: palavras por página, palavras por minuto, minutos por capítulo, minutos por edição |
| Menu and pages, "Menu" | menu à vista ou escondido; lado (esquerda ou direita); ordem e visibilidade das duas ilhas, que também liga e desliga os tipos; nome e logo no topo (logo, nome, os dois ou nenhum) |
| Menu and pages, "Keyboard shortcuts" | a lista dos atalhos, só para ler |
| Menu and pages, "Home" | fileiras, como na versão 1 |
| Menu and pages, "Work page" | ordem e visibilidade das seções; esconder nomes de episódios não vistos |
| Menu and pages, "Library" | título original, em inglês ou romaji; esconder a sinopse de temporadas não vistas. Fica para depois da etapa G **(minha)** |
| Menu and pages, "Discover" | sugestões ligadas ou não; mostrar as com aviso; prateleira de "Not interested" |
| Scores | formato e faixas, que a pessoa cria, remove e muda |
| Sources | a [página de provedores](#página-de-provedores), com as chaves, os catálogos e a ordem de fontes de cada tipo; checagem ao abrir o app ligada ou não; país para "onde assistir"; sinopse em português; conteúdo adulto |
| Data | pasta da cópia de segurança; exportar e restaurar; importar; abrir a pasta de dados; limpar cache de capas; apagar os dados de um tipo, com confirmação escrita |
| Data, "About" | versão e créditos **(minha)** |

Tudo vale na hora, sem botão de salvar, como na versão 1. Cada aba mostra só os ajustes que já funcionam na etapa em que o app está; Settings fica sempre no pé do menu, mesmo com tudo o mais escondido **(minha)**.

## Home, Journal e Statistics

- **Home**, de cima para baixo: Continue, Popular now, Suggested from your scores, New for you, as fileiras em andamento de cada tipo, Recently finished e Planned **(você, 2026-12-24)**.
  - **Continue**: a barra de cartões baixos no alto, com as obras em andamento mexidas por último **(você)**. Fica numa linha só, que anda pelas setas ou arrastando com o mouse **(você, 2026-12-25; antes eram 6, em quantas linhas coubessem)**: são as 12 últimas, e "See all" no fim; as setas ficam na linha do título, para não cobrir o +1 de um cartão **(minha)**. O cartão inteiro abre a obra **(você, 2026-12-25)**.
  - **Arrastar com o mouse** vale em todas as fileiras do app, não só na Continue; soltar rápido dá um embalo, menos com as animações desligadas, e o que estava sob o mouse não é clicado **(minha)**.
  - **O +1** é uma pílula ao lado do texto, sempre à vista na Continue e na Progress, e sobre a capa só com o mouse nela. Vira "Finish" quando não falta nada **(você pediu um desenho melhor, 2026-12-25; o desenho é meu)**. O clique é uma cena de 0,9 s: o botão amassa e pula, a cor inunda a partir do ponto do clique, o ✓ se desenha, o "+1" salta para fora com faíscas, e volta por baixo **(você pediu, 2026-12-25; a cena é minha)**.
  - **[Tipo] in progress**: uma fileira de capas para cada tipo com obra em andamento, com a barra de progresso e o +1 **(você)**. Cada tipo tem a sua linha, mesmo com uma obra só **(você, 2026-12-25)**.
  - **Recently finished** e **Planned**, com todos os tipos juntos **(você)**. A Planned começa pelas de melhor nota do público **(você)**, mostrada em cada capa **(minha)**.
  - **Popular now**, com o que está em alta e ainda não está na lista **(você)**. Sem internet ou sem Source pronta, a fileira não aparece. A seta dela abre no Discover só o que está em alta **(você, 2026-12-24)**.
  - Cada fileira tem uma seta discreta ao lado do título, até 30 obras e, no fim, um cartão "See all" **(você)**. O botão "Pick one for me" saiu **(você)**.
  - **New for you** e **Suggested from your scores** entraram na etapa D. Sem nada para mostrar, não aparecem **(minha)**.
- **Movimento** **(você, 2026-12-25)**: tudo é fluido, todo clique responde, e nada aparece nem some de uma vez. Isto muda a versão 1, que seguia a opção do Windows, e a regra antiga de não animar o que o teclado começa.
  - A ação acontece na hora e o movimento é só desenhado por cima: nenhum clique, tecla ou foco espera por ele, e um segundo clique recomeça a cena **(minha)**.
  - Em Settings, Appearance, "Animations": On, Same as Windows ou Off. Começa em On, porque um Windows com os efeitos desligados escondia tudo **(minha)**.
  - Sem biblioteca nova: `src/lib/motion.ts` para o que precisa de script e `src/app.css` para o resto. Considerei uma biblioteca de animação, que pesa e repete o que o Svelte e o navegador já fazem, e as View Transitions, que seguram os cliques enquanto a tela troca **(minha)**.
- **Botões** **(você, 2026-12-22)**: sem borda, com um tom leve da cor do texto que escurece sob o ponteiro, e a mesma forma em todo o app. O botão principal de uma tela continua cheio **(minha)**.
- **Títulos** **(você, 2026-12-24)**: nenhuma página mostra o próprio nome, porque o menu já diz onde a pessoa está. O nome continua para quem usa leitor de tela **(minha)**.
- **Selo de situação** **(você, 2026-12-24)**: onde aparecem obras de situações misturadas, cada capa tem uma fita no canto direito, como a de um livro, com a cor e o símbolo da situação. O nome dela aparece sob o ponteiro **(minha)**.
- **Páginas de cada tipo** **(você, 2026-12-24)**: as situações à esquerda e, à direita, o funil, os três modos de ver e o Add. Ordem, temas e tags ficam na janela do funil, um botão quadrado que diz quantos filtros estão em uso; a mesma janela serve ao Discover. Numa lista vazia, "Add the first one" abre o Discover já no tipo, e "Add by hand" fica ao lado.
- **Jogos** **(você, 2026-12-24)**: as horas são só um campo opcional, sem total nem barra. Quem diz que acabou é o botão "I finished it", que leva à nota. Situação, datas, horas e o botão ficam na mesma linha; em janela estreita, dois a dois. Voltar para Playing põe o botão no lugar da data de fim, e apertá-lo de novo grava o dia de hoje.
- **Collections** **(você, 2026-12-24)**: cada coleção é um cartão largo, com o nome grande, a descrição e as primeiras capas em leque.
- **Journal** continua como na versão 1.
- **Statistics** ganha os blocos de tempo gasto: o total, por tipo e por tema, com o selo de estimativa, e quanto do total é medido e quanto é estimado. Os outros blocos da versão 1 continuam, aplicados aos tipos novos quando fizer sentido.
- **A página Statistics de 2026-12-23 e 2026-12-24 (você):** abre com o número grande, "You spent 4,000 hours with 357 different titles", que cabe em uma linha só e muda com o tipo filtrado ("…with 30 different movies"); "You finished…" vem abaixo, menor, e diz o período. As horas contam as obras terminadas pela duração das fontes, as em andamento até onde a pessoa foi e os jogos pelas horas escritas **(minha)**. À direita, um só botão de funil abre a janela de filtros, a mesma do Discover e das listas, com o tempo e o tipo. A palavra "period" saiu. Os números são cinco cartões: média diária, Completion, nota média, dia mais ativo e sequência atual **(você, 2026-12-25)**; os da pilha ficam no painel dela. Menos o dia mais ativo, que já diz tudo **(minha)**, cada um é um botão que abre uma janela **(você, 2026-12-25)**: a média diária, com o tipo e os temas que mais levam horas; a Completion, com todos os títulos e o que falta de cada um; a nota média, com a de cada tema e tipo; e a sequência, com a de cada tipo. A média diária divide pelos dias que passaram, também os parados, e deixa de fora a obra sem data; a Completion é da lista de hoje, qualquer que seja o tempo escolhido **(minha)**. Logo abaixo vem o ano inteiro, um quadrado por dia. Depois vêm os destaques em capas, **Top content** e **Top interests**, a história de cada mês, os líderes de cada função com as obras deles, a atividade por mês, dia da semana e hora, a atividade por tipo, e todos os gráficos que já existiam. A referência é a página do Floppy, da qual só as ideias foram usadas.
- As cores dos tipos num gráfico são oito, sempre as mesmas, conferidas para daltonismo sobre o painel claro e o escuro; os quatro tipos mais raros dividem um cinza **(minha)**.
- Na etapa A, essas três páginas funcionam com o que o app já guarda: situação, nota, passadas e eventos. Os blocos que dependem de partes ou de fontes aparecem quando elas chegam.

## Dados

- A migração 002 amplia a lista de tipos de obra (no SQLite isso exige recriar a tabela `work`) e cria as tabelas de tags e coleções, mais o "feito" de cada passada e o "total" de cada obra. Agenda do calendário, códigos externos, notas externas e tempo gasto ganham tabelas nas etapas que os usam **(minha)**.
- Uma cópia de segurança da versão 1 tem de ser restaurável na versão 2, com capas. Um teste permanente cobre isso, como já pede a nota de pendências da etapa 1.
- Chaves ficam fora das cópias de segurança. Cópia de segurança e restauração usam a mesma lista de tabelas.
- Tags, coleções, agenda e tempo real entram na cópia de segurança e na exportação.
- Os catálogos baixados ficam num arquivo SQLite separado, fora da cópia de segurança e da exportação **(minha)**.
- Toda informação vinda de fonte guarda a data em que veio, para a checagem cumprir os prazos de guarda (6 meses no TMDB, 30 dias na API do YouTube).

## Construção

Cada etapa termina utilizável e testada, e ganha o próprio plano antes de começar.

| Etapa | O que entra | Internet |
|---|---|---|
| A | menu em duas ilhas; Home, Journal, Statistics e Progress com o que já existe; cores e paletas; ajustes pequenos; tags e coleções; migração 002 | não |
| B | página de provedores com todos os cartões; busca e adição de filme, série, anime, mangá e livro, sem chave onde der; TMDB, MyAnimeList e MDBList para quem colar a chave; catálogos do IMDb, da Open Library e do manami, com busca local; página da obra nova, Home nova, busca em capas e regra das três cores (maquetes primeiro); créditos; sincronizar e checagem ao abrir; lista de testes com umas 100 obras conhecidas | sim |
| C | temporadas, episódios e volumes com nota; +1; grade de episódios vistos e mapa de notas dos episódios; Progress completo; calendário | sim |
| D | o resto do Discover: sugestões, avisos, "New for you", "New releases" e a navegação em fileiras de capas | sim |
| E | importação | só para casar obras |
| F | os sete tipos novos, com as fontes deles e os catálogos do VNDB e do Podcast Index | sim |
| G | estatísticas completas com tempo gasto; polimento, logo e animações | não |
| H | **Canvas** **(você, 2026-12-24)**: uma página na ilha de cima, ao lado de Home, Discover e Progress, para organizar as ideias de forma livre, como uma mistura de Paint, Obsidian e Miro: anotar, desenhar com o mouse, pôr adesivos e setas, trazer obras da lista para a folha, ligar uma obra a outra e juntar obras em grupos. Parte da folha que as Notes de cada obra já usam. É uma página geral: as Notes de cada obra continuam só dela. **Como ficou (você, 2026-12-24):** folha sem bordas (arrastar o fundo anda, a roda do mouse aproxima); várias folhas, cada uma com um nome, e a página abre num cartão para cada uma, com o nome e as capas das obras dela, a última usada primeiro; a obra na folha mostra sempre a capa, o título e a nota de agora, e dois cliques abrem a página dela; as setas ficam presas às peças e aceitam um texto; a ligação vale só na folha e não mexe em Related Works; o grupo é uma área com nome que leva junto o que está dentro e não vira Collection; os adesivos são desenhados para o app, nas cores do tema; tudo é salvo sozinho, só no computador e nas cópias de segurança. Ficaram de fora: exportar a folha como imagem, modelos prontos e uma folha dentro de outra | não |

O polimento visual acontece em cada tela à medida que ela é feita, com as skills de design do projeto. A etapa G é a passada final.

**Testes automáticos, no mínimo** (além dos da versão 1):

- esconder e reordenar as ilhas, incluindo a regra de "pelo menos um";
- desligar um tipo o tira de todo lugar sem apagar nada;
- as estimativas de tempo, a faixa de 80% a 120% e "o real vence";
- a cadeia de tempo restante da Progress, incluindo obra sem total;
- as datas geradas pela agenda, com fuso, pausa e data de fim;
- a conversão de horário do Japão;
- a leitura de cada arquivo de importação a partir de exemplos salvos, e as regras de "nunca duplicar, nunca sobrescrever";
- a conversão de Base16 e do JSON próprio, e o cálculo de contraste;
- restaurar uma cópia da versão 1 na versão 2;
- o estado de cada cartão de provedor, e a consulta de prova ao salvar uma chave (com respostas gravadas, sem internet);
- a busca local num catálogo pequeno de exemplo;
- a regra de checagem ao abrir: 1, 3, 7 e 30 dias, e conferir tudo quando o app ficou fechado demais;
- a ordem de fontes: cada fonte pronta responde numa fileira própria, também depois de uma que falhou, e na obra adicionada as outras só completam.

## Fica com quem constrói

- Estrutura das tabelas e dos módulos novos.
- As fórmulas das 5 cores calculadas.
- O desenho dos estados que a maquete não mostrar.
- O ícone de cada tipo novo.
- Os textos de erro e os textos de ajuda de cada chave.
- O limite exato de consultas de cada fonte, dentro das regras de cada uma.

## O que a pessoa precisa fazer

- Nenhuma chave é obrigatória. Antes da etapa B, vale criar a do **TMDB**, a única que dá imagens a filmes. A do MyAnimeList (nota oficial de anime e mangá) e a do MDBList (Rotten Tomatoes e Metacritic) melhoram o que já funciona.
- Só para os tipos que for ligar: IGDB pela Twitch (jogos de console), token do BoardGameGeek (tabuleiro, com aprovação que pode levar uma semana ou mais) e Comic Vine (sinopses e capas de quadrinho). YouTube, Steam Web API, fanart.tv, SteamGridDB e Discogs são opcionais e ainda não têm uso.
- O passo a passo de cada chave, na ordem sugerida, está no [relatório de dados sem chave](../../research/2026-12-05-keyless-metadata-and-providers.md); a página de provedores do app repete cada um.
- Exportar os arquivos dos serviços de que quiser importar, quando a etapa E chegar.
- Colar as chaves direto nos ajustes do app, ou ler todas de um arquivo de texto com uma linha `NOME=chave` por fonte **(você, 2026-12-22)**. Nunca no chat, e nenhuma chave vai dentro do programa nem do repositório, que é público **(minha)**.
