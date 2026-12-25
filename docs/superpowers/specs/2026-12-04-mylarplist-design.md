# MyLarpList: documento do projeto (versão 1)

Data: 2026-12-04. Estado: aprovado, com os pedidos finais incluídos: comparação com o público, estatísticas refeitas tendo o Floppy como referência, busca no topo e visual mais caprichado.

Marcas usadas: **(você)** é decisão da pessoa dona do projeto. **(minha)** é decisão de quem escreveu este documento, aberta a correção. O que não tem marca decorre das duas.

Leitura de apoio:

- [GLOSSARY.md](../../../GLOSSARY.md): os nomes usados no código e na tela.
- [ADR 0001](../../adr/0001-local-desktop-app-with-tauri-and-rust.md): por que Tauri, Rust e Svelte.
- [ADR 0002](../../adr/0002-anime-follow-myanimelist-entries.md): por que cada entrada do MyAnimeList é uma obra.
- [Protótipo clicável](../../mockups/2026-12-04-prototype.html): abra no navegador. Vale como referência de telas, textos e comportamento. O código dele é descartável.
- [Comparação dos 5 apps](../../research/2026-12-04-similar-apps.md) e [tecnologia](../../research/2026-12-04-technology.md).

Termos deste documento e do glossário: obra = Work, parte = Part, tema = Topic, situação = Status, nota = Score, formato = Score Format, faixa = Tier, nota externa = External Rating, resenha = Review, sugestão = Suggestion, aviso = Warning.

## Por que existe

Hoje cada tipo de obra mora em um lugar: filme no Letterboxd, série no Trakt, anime e mangá no MyAnimeList, livro no Skoob. Quase todos são redes sociais. MyLarpList junta tudo em um programa só, de uma pessoa só: o que ela quer ver, o que está vendo, o que terminou e o que achou. A partir das notas, ele sugere o que vem depois.

**Deu certo quando:**

- tudo o que a pessoa vê e lê está em um lugar, e não em quatro sites
- registrar um episódio custa um clique
- toda sugestão diz por que apareceu

**Daria errado, mesmo funcionando, se:**

- virasse rede social (perfil, seguidores, comentários)
- alguma nota ou resenha saísse do computador
- precisasse de servidor, Docker ou conta
- ficasse carregado como o Floppy, com dezenas de telas e opções na frente da pessoa

## O que entra e o que não entra

**Entra na versão 1:** filme, série, anime, mangá e livro; as telas do protótipo; sugestões com avisos; personalização; cópia de segurança e exportação.

**Fica para depois:** jogo, quadrinho e música (nessa ordem provável); celular; tradução da interface; importação de outros serviços; listas próprias, etiquetas e tier list; calendário de estreias; páginas de pessoas e estúdios; retrospectiva para compartilhar; trocar a capa de uma obra encontrada na busca.

**Não entra:** contas, partes sociais, conexão com Plex e parecidos, reprodução de vídeo ou leitura dentro do app, telemetria, atualização automática.

## Limites

- Programa de computador, para uma pessoa **(você)**. Windows 11, que é o sistema do seu computador.
- Todos os dados ficam no computador **(você)**. O app só fala com as fontes listadas em "Fontes", e só envia o texto da busca, temas e códigos de obras. Nunca envia notas, resenhas, situações ou datas.
- Interface em inglês, com os textos separados do código para traduzir depois **(você)**.
- O repositório é público. Nenhuma chave de acesso pode entrar nele.
- O celular, no futuro, deve funcionar com o computador desligado **(você)**. Na versão 1 isso só pede uma coisa: toda a lógica fica no Rust, separada da tela.

## Obras e partes

| Tipo | Partes com nota própria | Só progresso |
|---|---|---|
| Filme | nenhuma | nada |
| Série | temporadas e episódios | episódios vistos |
| Anime | episódios | episódios vistos |
| Mangá | volumes | capítulos lidos |
| Livro | nenhuma | páginas lidas |

- Cada temporada de anime é uma obra separada, como no MyAnimeList, ligada às demais em "Related" **(você)**. Filme de anime também é do tipo anime, pelo mesmo motivo **(minha)**.
- Cada livro de uma saga é uma obra.
- Mangá em publicação vem da fonte sem número de volumes nem de capítulos. A pessoa acrescenta volumes com um botão, e o progresso aparece sem total.
- O total de páginas de um livro varia por edição, então a pessoa pode corrigi-lo **(minha)**.
- Especiais ("season 0") ficam fora da grade e não contam para terminar a série **(minha)**.
- A pessoa pode mudar os temas de uma obra, e a atualização dos dados não desfaz essa mudança **(minha)**. Ela escolhe da lista do app ou cria um tema novo. Tema criado por ela vale para filtro, estatísticas, motivo e aviso, mas não serve para buscar candidatas nas fontes **(minha)**.
- **Related** vem das relações do AniList (anime e mangá) e das coleções do TMDB (filmes). Qualquer outra ligação, como o livro e o filme de Duna, a pessoa faz à mão entre obras da lista. Ligação manual vale nos dois sentidos e a atualização não a apaga **(minha)**.

**Cadastro manual:** título, tipo, ano (opcional), autor, diretor ou criador (opcional), temas, sinopse e capa opcional tirada de um arquivo. Sem capa, o app desenha uma com o título. Séries e animes manuais deixam acrescentar temporadas e episódios à mão.

**Apagar uma obra** remove notas, resenhas e histórico dela, depois de confirmar **(minha)**.

## Situação e progresso

Quatro situações **(você)**: planejado, em andamento, terminado, abandonado. A palavra muda com o tipo ("Watching", "Reading"). Sugestão é uma aba, não uma situação.

**O que é "visto" (minha).** Cada episódio tem a própria marca de visto, com data opcional. Assim dá para pular um episódio ou desmarcar um errado. Capítulo e página são só um número.

- **+1** marca o próximo episódio não visto, passa sozinho para a próxima temporada e grava a data de hoje. Em mangá, soma um capítulo. Em livro, a pessoa digita a página. Um aviso rápido permite desfazer.
- **Começar no meio:** no editor de cada episódio há "Watched" e "Watched up to here", que marca todos os anteriores sem data. O capítulo também pode ser digitado.
- Dar nota a um episódio o marca como visto. Remover a nota não o desmarca.
- +1 em uma obra planejada a muda para "em andamento".
- No último episódio de uma obra encerrada, o botão vira "Finish". Nada termina sozinho.
- **Em dia:** se a obra ainda está saindo e não há episódio novo exibido, o botão dá lugar a "Caught up", com a data do próximo episódio quando a fonte informa. Não é uma situação nova, só um texto.
- Marcar como terminada marca todos os episódios já exibidos como vistos, sem data.
- Voltar de "terminado" para outra situação não apaga nada.

**Datas (minha).**

- Terminar algo que estava em andamento grava hoje.
- Adicionar uma obra direto como terminada deixa a data em branco, com atalhos: hoje, dia do lançamento, outra data. Isso evita datas falsas quando a pessoa cadastra o que viu há anos.
- Toda data pode ser corrigida ou apagada.

**Ver de novo (minha).** "Watched again" abre uma nova passada: a obra volta para "em andamento" e o progresso recomeça do zero. As passadas anteriores ficam guardadas com suas datas. Nota e resenha continuam sendo uma só por nível e podem ser mudadas. Nomes de episódios já vistos em qualquer passada não voltam a ser escondidos.

## Notas

Cada nível tem a sua nota, dada pela pessoa: obra, temporada, episódio, volume. Nenhuma é calculada a partir de outra **(você)**. A média das partes aparece ao lado, só como referência. Resenha é opcional em todos os níveis. Nota não depende da situação: dá para dar nota a algo em andamento ou abandonado. Toda nota pode ser removida.

**Formato.** Internamente, a nota é um número inteiro de 0 a 100. O formato é uma escolha única nos ajustes e só muda como a nota aparece e é dada **(você)**. Trocar o formato nunca altera uma nota já dada.

| Formato | Aparece | Como se dá |
|---|---|---|
| 0 a 10 | 9.4 | barra deslizante ou número, com até uma casa decimal; aceita ponto e vírgula |
| 0 a 100 | 94 | barra deslizante ou número inteiro |
| Porcentagem | 94% | barra deslizante ou número inteiro |
| Letras | A | clique na letra |
| Estrelas **(você)** | 2.25★ | clique ou setas, em quartos de estrela, mais um botão 0. A leitura arredonda para baixo: 5★ é só 100 |

Número fora do formato é recusado na hora, com uma frase que explica o que vale, e a nota anterior continua **(você)**.

Letras **(minha, com exceção de A+ e B-, que são exemplos seus)**. A letra guarda o valor da última coluna:

| Letra | Cobre | Guarda | | Letra | Cobre | Guarda |
|---|---|---|---|---|---|---|
| S | 100 | 100 | | C- | 70–72 | 71 |
| A+ | 97–99 | 98 | | D+ | 67–69 | 68 |
| A | 93–96 | 95 | | D | 63–66 | 65 |
| A- | 90–92 | 91 | | D- | 60–62 | 61 |
| B+ | 87–89 | 88 | | E+ | 53–59 | 56 |
| B | 83–86 | 85 | | E | 47–52 | 50 |
| B- | 80–82 | 81 | | E- | 40–46 | 43 |
| C+ | 77–79 | 78 | | F | 1–39 | 20 |
| C | 73–76 | 75 | | F- | 0 | 0 |

**Faixas.** Dão nome e cor à nota em todo o app. Nos ajustes a pessoa cria e remove faixas, e muda nome, cor e onde cada uma começa **(você, 2026-12-19)**. Uma faixa vai da sua nota mais baixa até logo abaixo da de cima, e a mais baixa começa sempre em 0, então não há buraco nem sobreposição. As cores originais ficaram mais vivas **(você, 2026-12-21)**; quem ainda usava as antigas passa para as novas, e uma cor escolhida pela pessoa fica. Em letras e estrelas, o começo é escolhido numa lista com os passos que cabem. Six Seven fica fora da escada. As faixas originais:

| Faixa | Nota (0 a 10) | Cor | Origem |
|---|---|---|---|
| Absolute Cinema | só 10 | `#a9efff` com brilho | você |
| Peak Fiction | 9.7 a 9.9 | `#2e9bff` | corte seu, nome meu |
| Awesome | 9.0 a 9.6 | `#05843b` | corte meu, aceito por você |
| Great | 8.0 a 8.9 | `#25cb62` | corte meu, aceito por você |
| Good | 7.0 a 7.9 | `#ffdc2b` | corte meu, aceito por você |
| Average | 6.0 a 6.9 | `#ff8a14` | você |
| Six Seven | só 6.7 | `#ff5cb5` | piada sua, nome meu; pode ser desligada |
| Bad | 4.0 a 5.9 | `#e4271b` | corte meu |
| Garbage | 0.1 a 3.9 | `#962be0` | você |
| Pure Dumpster Juice | só 0 | `#524d00` | ideia sua, nome em inglês meu |

**Gostou** é nota 80 para cima. **Não gostou** é 59 para baixo. O que fica no meio é neutro. São notas fixas, e não acompanham as faixas, porque uma faixa pode ser removida **(minha, 2026-12-19)**.

**Grade de episódios.** Temporadas nas colunas, episódios nas linhas, como no Series Graph **(você)**. Três modos: suas notas, IMDb, lado a lado. Embaixo, a média de cada temporada e a nota que você deu à temporada. Clicar em uma célula abre o editor ao lado. Anime e mangá usam uma sequência simples de quadrados, sem colunas.

## Você e o público

Quando a obra tem nota da pessoa e nota do público, a página mostra as duas lado a lado e uma frase curta que diz se elas combinam **(você)**. Exemplo: nota 0 e IMDb 6.5 dão "You hated it. Most people find it fine."

**Quem é o público:** IMDb para filme e série, MyAnimeList para anime e mangá (AniList sem a chave), Open Library para livro. A nota do público é convertida para 0 a 100 só para comparar, e continua aparecendo no formato original.

**Crítica é outra coisa.** O número do Rotten Tomatoes é a porcentagem de críticos que gostaram, não uma nota média. Por isso não entra na conta e aparece em uma linha própria: "81% of critics liked it, unlike you." A crítica gostou quando passa de 60%, que é o corte do próprio site. O trecho "like you" ou "unlike you" só aparece se a pessoa gostou (Great para cima) ou não gostou (Bad para baixo).

**A frase (minha)** usa estes níveis, fixos, que não mudam com as faixas:

| Sua nota | Você | Nota do público | O público |
|---|---|---|---|
| 90 a 100 | loved it | 80 a 100 | love it |
| 80 a 89 | liked it | 70 a 79 | like it |
| 60 a 79 | thought it was fine | 60 a 69 | find it fine |
| 40 a 59 | did not like it | 40 a 59 | do not like it |
| 0 a 39 | hated it | 0 a 39 | hate it |

- Diferença de até 5 pontos, ou os dois na mesma linha da tabela: "You and most people agree."
- Nos outros casos: "You {você}. Most people {público}."
- O público começa antes em "love it" porque a média de muita gente raramente passa de 9.
- A diferença em número segue o formato da pessoa: "you gave 1.9 more". Em letras e estrelas aparece só a frase.
- Com menos de 50 votos, a nota do público aparece, mas sem comparação **(minha)**.

Também vale para cada episódio de série com nota no IMDb. Anime e mangá não têm nota do público por episódio ou volume. A comparação não influencia as sugestões: elas usam só as notas da pessoa.

| Você | Público | Frase |
|---|---|---|
| 9.8 | 9.5 | You and most people agree. |
| 10 | 8.5 | You and most people agree. |
| 9.2 | 7.3 | You loved it. Most people like it. |
| 9.0 | 3.5 | You loved it. Most people hate it. |
| 6.7 | 8.5 | You thought it was fine. Most people love it. |
| 3.5 | 4.1 de 5 | You hated it. Most people love it. |
| 0 | 6.5 | You hated it. Most people find it fine. |

## Telas

O protótipo mostra todas. Aqui fica o que ele não diz sozinho.

**Home** é a opção B, em prateleiras **(você)**. Fileiras, nesta ordem inicial: In progress, New for you, Suggested from your scores, Recently finished, Planned e Your highest scores (desligada). A pessoa liga, desliga e reordena nos ajustes. Fileira vazia não aparece, exceto In progress, que oferece escolher algo do planejado. "Pick one for me" sorteia uma obra planejada. No primeiro uso, sem obras, a Home mostra só como adicionar a primeira.

**Journal** é o feed pedido no início **(você)**, agora em página própria **(minha)**: o que foi feito, do mais novo ao mais antigo, agrupado por dia. Nota, término e abandono viram um bilhete com a nota no canhoto. Progresso e planejamento viram uma linha, uma por obra por dia. Nota e resenha do mesmo dia ficam juntas. Mudar a nota em outro dia cria uma entrada nova. A entrada de término fica no dia em que a obra foi terminada e acompanha a data se ela for corrigida; sem data, não aparece no Journal nem em Recently finished. Uma entrada pode ser apagada sem afetar a obra.

**Busca** fica no topo, no centro, em todas as telas **(você)**. É uma só para as duas coisas: achar na lista e adicionar algo novo **(minha)**.

- O tipo (tudo, filme, série…) é escolhido dentro do próprio campo.
- `Ctrl+K` leva ao campo. Ao digitar, a tela vira o resultado. `Esc` ou apagar tudo volta para onde a pessoa estava, com filtros e rolagem.
- O resultado tem duas partes: "In your list", na hora, por título, criador e tema, sem diferenciar maiúscula nem acento; e "Add to your list", com o que vem das fontes.
- No fim há sempre "Add by hand", já com o texto digitado no título. O botão Add, ao lado do campo, abre a mesma tela vazia.

**Nas fontes**, a busca vai a todas ao mesmo tempo, ou só às do tipo escolhido. Os resultados aparecem conforme cada fonte responde. O que já está na lista não se repete na segunda parte. Anime não pode aparecer duas vezes: título japonês de animação vindo do TMDB é omitido, porque vem do AniList. Conteúdo adulto fica oculto, com opção nos ajustes **(minha)**.

**Biblioteca**: tudo junto ou por tipo. Abas por situação, incluindo abandonado **(você)**. Filtro por tema, com vários ao mesmo tempo (a obra precisa ter todos). Ordem por mais recente, nota, título ou ano. Três modos: capas, parede de capas e tabela. A capa de uma obra em andamento mostra o progresso na borda de baixo.

**Página da obra**: capa, título, tipo, ano, autor, diretor ou criador, até 3 temas em destaque (os demais ao abrir), sinopse, notas externas, comparação com o público, onde assistir, elenco principal (até 6 nomes, só texto), trailer (abre no navegador), situação, datas, nota, resenha, grade e obras relacionadas.

**Cartão de obra** em qualquer tela: capa, nome, ano, tipo e no máximo 3 temas **(você)**. A quantidade de temas pode ser reduzida.

**Suggestions**: ver a seção própria.

**Statistics**: ver a seção própria.

**Settings**: tema claro, escuro ou o do Windows; cor de destaque (cores prontas ou qualquer cor); fonte (as quatro do protótipo ou qualquer uma instalada no Windows); tamanho do texto; cantos; menu ao lado ou no topo; fileiras da Home; tamanho das capas; temas por cartão; esconder nomes de episódios não vistos; esconder tipos de obra; formato de data; título em inglês ou original; país para "onde assistir" (Brasil de início); sugestões ligadas ou não; formato e faixas de nota; chaves das fontes; pasta da cópia de segurança; exportar e restaurar. Tudo vale na hora, sem botão de salvar.

**Aparência (minha, a partir do pedido de melhorar o visual).** O protótipo é a referência.

- Cor de faixa só aparece em nota. Todo o resto usa uma única cor de destaque, que a pessoa pode trocar. A inicial é `#9aa0ff` no escuro e `#4a4fd0` no claro, a única região do círculo de cores que nenhuma faixa ocupa.
- O colorido vem das capas: fundo desfocado nos cartões de In progress, nos destaques das estatísticas e no alto da página da obra.
- Menu com ícone e nome, desenhados no próprio app. Blocos de conteúdo em painéis com título e uma linha de explicação.

A interface é compacta, funciona só com teclado, com foco visível, e respeita a opção do Windows de reduzir animações. A cor da faixa nunca aparece sem o número ou o nome.

## Estatísticas

A versão anterior foi recusada por ser pobre **(você)**. Esta parte do Floppy **(você)**, usa o que há de melhor nos outros quatro e acrescenta comparações que nenhum deles tem. A lista de blocos e as regras abaixo são **(minhas)**.

**Controles:** período (este ano, últimos 12 meses, cada ano anterior com registro, tudo) e tipo. Valem para a página toda, menos "Your pile", que é sempre o estado atual. Com registro no mesmo intervalo de um ano antes, os números mostram a diferença. Sem registro, a comparação não aparece.

| Bloco | O que mostra | De onde veio |
|---|---|---|
| Frase de abertura | "You watched 355 hours and read 2,825 pages in 2026." | Floppy |
| Números | terminadas, nota média, episódios vistos, dias seguidos (atual e recorde), dia da semana mais ativo | Floppy e Yamtrack |
| Destaques com capa | primeira e última terminada, maior e menor nota, o que terminou há um ano, a mais vista | Floppy, menos a menor nota |
| Every day | um quadrado por dia; clicar abre o dia no Journal | Floppy e Yamtrack |
| Finished each month | cada obra é um bloco da cor da faixa; um traço marca o mesmo mês do ano anterior | próprio |
| When you watch and read | dia da semana por hora | Floppy e Ryot |
| Works in each tier | obras por faixa; clicar abre a biblioteca | versão anterior |
| What you score high and low | temas, criadores, tipos ou décadas, com cada nota como uma marca; ordem por maior, menor ou mais dividido | próprio |
| You and the public | obras pela diferença entre a sua nota e a do público, e as maiores discordâncias dos dois lados | próprio |
| Same story, two ways | livro e filme, mangá e anime da mesma história, lado a lado | próprio |
| Season by season | nota de cada temporada, e se a série caiu ou subiu | próprio |
| By type | obras terminadas e quanto isso foi em horas, páginas ou capítulos | Floppy e Watcharr |
| Your pile | quantas por situação, quanto tempo dura o que está planejado no seu ritmo, de quantas você desiste | próprio |

**Regras**

- **Horas** só para o que se assiste: duração de cada filme terminado e de cada episódio com data de visto. Leitura conta páginas e capítulos. Os dois nunca são somados. Sem duração na fonte, a obra fica fora das horas.
- O que não tem data não entra em período nenhum, só em "tudo". Nunca se inventa uma data.
- Nas contas de nota, a obra entra no período pela data de término ou abandono e, sem ela, pela data da última nota.
- Dia com atividade é dia com progresso ou término. Dar nota ou planejar não conta. A sequência de dias vale até hoje ou até ontem, para não zerar de manhã.
- Horário é o do momento em que a pessoa registrou. Data escolhida à mão não tem horário e fica fora desse gráfico.
- Mínimos: tema com 3 notas, criador com 2, série com 3 temporadas com nota. Par de obras: ligadas em Related, de tipos diferentes, as duas com nota.
- A diferença com o público usa as regras de "Você e o público", incluindo o mínimo de 50 votos. Diferença de até 5 pontos conta como concordar.
- Acima de 24 meses, o gráfico por mês passa a ser por ano. Se não couber um bloco por obra, a altura dos blocos diminui.
- Bloco sem dado não aparece. Sem nada no período, uma frase diz isso.
- Cor de faixa para nota, cor de destaque para quantidade. Todo bloco, marca ou barra mostra nome e valor ao passar o mouse ou focar, e cada gráfico tem um resumo em texto para leitor de tela.
- O Rust faz as contas e devolve pronto, em até 100 ms com 5.000 obras.

## Sugestões

Cruzam todos os tipos **(você)**: cinco livros de terror bem avaliados puxam filme, série e mangá de terror.

**Temas.** O app tem uma lista própria de temas em inglês, comum a todos os tipos, e uma tabela que liga os gêneros e palavras de cada fonte a ela. Comece com cerca de 60 temas **(minha)**. Palavra sem correspondência é ignorada. Os 3 temas em destaque são os mais específicos que a obra tem, com pelo menos um gênero amplo.

**O que entra na conta de cada tema:** as notas das obras, quantas obras daquele tema a pessoa viu e quão recentes são. Uma nota isolada pesa pouco, e várias na mesma direção pesam muito. Ponto de partida **(minha)**:

- gosto do tema = soma de (nota − 65) ÷ (quantidade + 2), e obra com data de término nos últimos 90 dias conta em dobro
- nota da candidata = média do gosto dos temas que ela tem, mais um reforço se a fonte a recomenda a partir de uma obra de que a pessoa gostou
- obra abandonada sem nota conta como 50

Os números podem mudar. Os exemplos abaixo, não.

**De onde vêm as candidatas:** recomendações das fontes a partir das obras de que a pessoa gostou, e busca pelos temas de que ela mais gosta em cada tipo. Obras já na lista ou marcadas "Not interested" nunca aparecem.

**Motivo.** Toda sugestão tem um motivo que cita obras e notas reais da pessoa, no formato dela. Exemplo: "You gave Severance 9.5 and Steins;Gate 9.3."

**Avisos (você).** Valem quando um dos 3 temas em destaque da candidata é um tema de que a pessoa não costuma gostar. Só contam temas com **pelo menos 2 obras com nota (minha)**: uma nota baixa sozinha não condena um tema inteiro. Ter outro tema de que a pessoa gosta não cancela o aviso.

1. **Misto:** mais da metade das obras com nota nesse tema está em "não gostou", mas pelo menos uma está em "gostou". Texto: "You scored 2 of your 3 supernatural Works low (…), but you gave Death Note 8.5. You may like this one."
2. **Só notas baixas:** todas as obras com nota nesse tema estão em "não gostou". Texto: "Every romance you scored was low: (…). You may not like it."

Uma sugestão mostra no máximo um aviso, e o segundo tipo tem prioridade. Sugestões com aviso ficam abaixo das demais e são no máximo 1 em cada 5 **(minha)**. Dá para escondê-las. O protótipo mostra uma de cada tipo em uma lista curta só para exibir os dois textos.

**Quando atualiza:** ao abrir a aba se a lista tiver mais de um dia, e por um botão. Nota nova reordena a lista na hora, sem internet. Com menos de 3 obras com nota, a aba explica que precisa de mais notas **(minha)**.

**Exemplos que precisam passar como teste:**

| Situação | Resultado |
|---|---|
| 5 livros de terror com nota 9 | mangá e filme de terror entre as primeiras sugestões |
| um tema com uma nota 10 e outro com seis notas 9 | o segundo tema pesa mais |
| romance com 3.5 e 5.0, nenhuma nota alta | romance aparece pouco e sempre com o aviso 2 |
| sobrenatural com 5.2, 5.8 e 8.5 | aparece com o aviso 1, citando a obra de nota 8.5 |
| tema com notas 6.5 e 7.0 | sem aviso |
| tema com uma única nota, 3.0 | sem aviso, mas o tema pesa contra |
| tema com notas 2.0 e 9.0 | sem aviso, porque não é mais da metade |

Sugestão de livro será mais fraca que as outras, porque os assuntos da Open Library são desorganizados. Isso é aceito na versão 1.

## Fontes

Testadas em 2026-12-04. Detalhes na comparação dos apps.

| Fonte | Para quê | Chave | Cuidado |
|---|---|---|---|
| TMDB | filme e série: busca, dados, capas, temporadas, onde assistir, trailer, recomendações | grátis, da pessoa | exibir a atribuição pedida; atualizar dados guardados em até 6 meses |
| OMDb | IMDb e Rotten Tomatoes; nota do IMDb por episódio | grátis, da pessoa | 1.000 consultas por dia |
| AniList | anime e mangá: busca, dados, capas, relações, recomendações e código do MyAnimeList | não precisa | 30 consultas por minuto |
| MyAnimeList (API oficial) | nota do MyAnimeList | grátis, da pessoa | |
| Open Library | livro: busca, dados, capas e nota | não precisa | lenta, de 3 a 18 segundos; às vezes falha |

- **A confirmar antes de construir a grade do IMDb:** se a OMDb devolve a nota de cada episódio em uma consulta por temporada. Se não devolver, use os arquivos oficiais do IMDb (cerca de 65 MB), baixados só quando a pessoa pedir.
- Nota externa aparece no formato original: 9.5/10, 96%, 4.2/5 **(você)**. Se uma fonte não tem a nota, ela não aparece.
- Sem chave do MyAnimeList, o app mostra a nota do AniList, com o nome do AniList **(minha)**.
- Sem chave do TMDB, filme e série só por cadastro manual. Anime, mangá e livro funcionam sem chave nenhuma.
- As chaves são coladas nos ajustes, com link para criar cada uma e botão de teste. Nunca aparecem em exportação ou registro de erro.
- Capa e dados são salvos no disco ao adicionar. Depois disso, a obra abre sem internet.
- **Onde assistir:** série e filme usam o TMDB, por país. Anime usa os links do AniList, que não informam o país, e a tela avisa que pode não estar disponível no seu **(minha)**. Mangá e livro não têm esse campo.
- Dados com mais de 30 dias são atualizados quando a obra é aberta, e todos antes de 6 meses. Obra em andamento que ainda está saindo é atualizada uma vez por dia, ao abrir o app, para o +1 da Home achar o episódio novo **(minha)**. Atualizar nunca mexe em nota, resenha, situação, datas ou temas mudados pela pessoa.
- **New for you:** uma vez por semana, ao abrir, o app verifica se saiu temporada nova das séries terminadas ou continuação dos animes terminados. O item fica até ser aberto ou dispensado. A situação da obra não muda sozinha.

**Quando algo falha:** uma fonte fora do ar não trava as outras, e a tela diz qual falhou, com botão de tentar de novo. Limite atingido pausa e tenta depois. Sem internet, tudo o que já está na lista funciona, inclusive dar nota.

## Dados e segurança

- Um arquivo SQLite e uma pasta de capas, na pasta de dados do app no Windows. Cada gravação é feita na hora.
- O horário de cada término e de cada progresso é guardado desde o começo, porque as estatísticas precisam dele e não dá para recuperar depois.
- **Cópia de segurança:** automática na primeira abertura do dia, guarda as 10 últimas, em pasta que a pessoa escolhe **(minha)**. O app também faz uma antes de qualquer mudança de estrutura do banco. Se a pasta não existir, o app abre normalmente e avisa.
- **Exportar** gera o mesmo tipo de arquivo da cópia: um zip com um JSON e as capas que a pessoa escolheu de arquivo, que não podem ser baixadas de novo **(minha)**. O JSON traz o que ela registrou e também os dados das obras (sinopse, episódios, temas, notas externas), para a lista abrir completa sem internet. As chaves ficam de fora.
- **Restaurar** aceita qualquer um desses zips. As capas das fontes são baixadas de novo aos poucos. Restaurar substitui tudo, pede confirmação e faz uma cópia antes.
- A tela não acessa a internet. Só o Rust consulta as fontes, e a tela lê as capas do disco. Na busca e nas sugestões, o Rust baixa as capas para uma pasta temporária.
- Texto vindo das fontes é mostrado como texto, nunca como HTML.
- Links externos abrem no navegador padrão, só quando clicados.

## Construção

**Decidido:** Tauri 2, núcleo em Rust, Svelte com CSS puro, SQLite em um arquivo. O Rust concentra banco, fontes, notas, faixas, sugestões e avisos. A tela só mostra e envia ações, com uma exceção: escrever e ler a nota no formato escolhido, achar a cor da faixa e filtrar a lista acontecem na tela, porque mudam a cada tecla.

**Metas (minha, ainda sem medição):** abrir pronto para uso em até 2 segundos; biblioteca com 5.000 obras rola sem travar; filtro responde em até 100 ms.

**Testes automáticos, no mínimo:** conversão e validação em todos os formatos; limites de cada faixa, incluindo 0, 3.9, 4.0, 6.6, 6.7, 6.8, 9.6, 9.7, 9.9 e 10; os exemplos de sugestão e os de comparação com o público; cada regra da seção Estatísticas; +1 entre temporadas e o desfazer; leitura das respostas de cada fonte a partir de exemplos salvos; exportar e restaurar sem perda do que foi registrado, incluindo capas próprias e ligações manuais; datas de término e o Journal; atualização de dados sem mexer no que é da pessoa.

**Ordem sugerida**, cada etapa já utilizável:

1. App abrindo, banco, cadastro manual, biblioteca, página da obra, nota em todos os formatos e cópia de segurança.
2. Busca nas fontes, capas, notas externas e comparação com o público.
3. Temporadas, episódios, volumes, grade, +1, Home e Journal.
4. Sugestões e avisos.
5. Estatísticas, novidades e o restante dos ajustes.

**Fica com quem constrói:** estrutura das tabelas, divisão dos módulos, bibliotecas pequenas, textos de erro, a lista inicial de temas e o desenho de estados que o protótipo não mostra (carregando, vazio, erro).

**O que a pessoa precisa fazer:** autorizar a instalação do Rust no computador e criar as contas grátis no TMDB, na OMDb e no MyAnimeList para obter as chaves.
