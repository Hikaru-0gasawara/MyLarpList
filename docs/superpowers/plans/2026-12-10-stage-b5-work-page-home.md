# Etapa B5: página da obra, Home, busca em capas e regra das três cores, plano de construção

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a página da obra fica como a maquete (faixa de topo, a parte da pessoa, e seções que a pessoa esconde e reordena), a Home ganha cartões baixos para o que está em andamento, a busca vira fileiras de capas com Bookmark e Add to list, e o app inteiro segue a regra das três cores, sem nunca mexer no que a pessoa registrou.

**Architecture:**
- **Primeiro os dados (Tasks 1 a 4).** As seções que vêm das Sources (elenco, onde assistir, trailer, ficha de fatos, popularidade) ficam numa tabela nova, `work_extra`: uma linha por obra e por seção, com a Source, o dia em que veio e o conteúdo em JSON. A adição e o Sync gravam por um caminho só. As imagens nunca são guardadas: só o endereço `https://`, que a tela pede ao Rust pelo caminho das miniaturas da busca.
- **Depois a regra das três cores (Task 5),** para as telas novas já nascerem nela.
- **Por fim as telas (Tasks 6 a 11).** A página da obra se divide em seções desenhadas na ordem dos ajustes. A Home e a busca dividem uma fileira de capas com foco itinerante (`PosterRow`), que a etapa D reaproveita no Discover.

**Tech Stack:** a do B4. Nenhum pacote novo.

**Spec:** [2026-12-05-mylarplist-v2-design.md](../specs/2026-12-05-mylarplist-v2-design.md). Valem estas partes:
- "Página da obra" (linhas 215-234);
- "Home, Journal e Statistics" (430-431) e a Home da [versão 1](../specs/2026-12-04-mylarplist-design.md) (184);
- "Discover", só as três ações e "A busca no mesmo estilo" (334-344);
- "Cores e aparência" (372-405);
- "Créditos" (204-213) e "Dados" (436-443);
- "Você e o público" da versão 1 (144-172), para a frase de comparação.

Leia também:
- as maquetes: [página da obra](../../mockups/2026-12-06-work-page.html), [Home](../../mockups/2026-12-07-home.html) e [busca](../../mockups/2026-12-07-discover.html) com `?screen=search`;
- as notas delas, `.superpowers/design/2026-12-07-mockups/notes.md`;
- os três mapas, em `.superpowers/design/2026-12-10-b5-planning/`: `map-spec-mockups.md`, `map-screens.md` e `map-data.md`;
- o [GLOSSARY](../../../GLOSSARY.md) e o plano anterior, o [B4](2026-12-07-stage-b4-sync.md).

## Escolhas do dono

O dono pediu um plano que segue as maquetes e marca as escolhas em aberto. Por isso o plano segue as maquetes nas decisões 7, 9 e 10 das notas (teclado e ações das capas); o dono pode mudar qualquer uma ao revisar o plano. A 5 e a 6 são das etapas D e C, a 8 é da etapa D, a 12 (selos de etapa) é só da maquete, e a 11 já está resolvida pelo código (ver Decisões). As outras, e os pontos em que maquete, spec e GLOSSARY discordam, ficam abaixo.

Os planos seguem a recomendação. Onde a outra resposta é uma linha, a linha está dita.

1. **Bases quentes ou o azul-acinzentado de hoje** (notas, decisão 1; spec:380 diz "Dark (o atual)").
   - Opções: (a) as paletas quentes das notas; (b) as de hoje.
   - Recomendo (a). O azul-acinzentado fica perto da faixa "peak" e do destaque; o cinza quente deixa azul e violeta só para o destaque. A spec:380 e o JSON de exemplo (spec:392-401) passam a ter os valores novos.
   - Muda: Task 5. Com (b), a Task 5 pula o passo das paletas: as linhas Dark e Light de `PRESETS` (`themes.ts:14-15`), as paletas de `app.css:2` e `:13`, e os hex fixados nos testes (`App.test.ts:515`, `themes.test.ts:69,114`, `ThemeEditor.test.ts:79,110`).
2. **Latte com os papéis trocados** (notas, decisão 2).
   - Opções: (a) fundo Base `#eff1f5`, painel e menu Mantle `#e6e9ef`, realce Crust `#dce0e8`; (b) como hoje.
   - Recomendo (a). Com (b), o Mauve fica a 4,45:1 sobre o fundo (Mantle) e falha a conferência nova de "destaque sobre o fundo" da Task 5. Então (b) também pede um Mauve mais escuro, que não é o oficial.
   - Muda: uma linha, `themes.ts:17`.
3. **Lado do menu numa instalação nova** (notas, decisão 3; spec:44 e 61; `settings.rs:229`).
   - Opções: (a) à direita, como a spec, que guarda a decisão da própria pessoa; (b) à esquerda, como as três maquetes.
   - Recomendo (a). As maquetes desenharam à esquerda porque o coordenador pediu. Só muda para instalação nova: quem já salvou fica com o seu lado.
   - Muda, com (b): `menu_side: Side::Right` vira `Side::Left` em `settings.rs:229`, e `menu_side: "right"` vira `"left"` em `test-settings.ts:18` (Task 5). A spec:61 também muda.
4. **Destaques perto de uma faixa de nota.** As notas pedem que nenhum destaque lembre uma faixa. Pela distância em OKLab, o Nord `#88c0d0` fica a 0,137 de Absolute Cinema, o Gruvbox `#83a598` a 0,099 de Great, o Latte `#8839ef` a 0,127 de Garbage e o Light novo `#4b48ce` a 0,112 de Garbage.
   - Opções: (a) manter todos, pois a regra da spec pede contraste, não distância das faixas; (b) trocar os quatro por cores da mesma paleta, cada uma conferida contra as 10 faixas e contra o par novo de 4,5:1. O Nord `#b48ead` não serve (4,41:1 sobre `#2e3440`), e o Gruvbox `#d3869b` fica a 0,100 de Six Seven.
   - Recomendo (a).
   - Muda, com (b): um valor por linha, `themes.ts:15`, `:17`, `:19` e `:20`, e a tabela da Task 5.
5. **"Scores", "MyAnimeList score" e "Related and recommendations" contra o GLOSSARY** (mapa 1, D5). A maquete chama a seção de "Scores", o número do anime de "MyAnimeList score" e a seção `links` de "Related and recommendations" (wp:458). O GLOSSARY chama a nota dos outros de External Rating e diz para evitar "score" nela; também diz para evitar "Recommendation", que é a palavra errada para Suggestion (GLOSSARY:103-105).
   - Opções: (a) as palavras do GLOSSARY: seção "Score and ratings", cartão "{Source} rating", linha do ajuste "Score and ratings"; (b) as da maquete: "Scores", "MyAnimeList score", "Scores side by side"; e (c) a seção `links`: "Related and recommendations" (maquete) ou "Related works" (GLOSSARY:105).
   - Recomendo (a), e "Related works" em (c).
   - Muda: três textos, `t.work.sections.scores`, `t.work.scores.title` e `t.work.scores.rating` (Tasks 6 e 7). Com a maquete em (c), um texto a mais, `t.work.sections.links` (Task 6).
6. **"In progress": fileira ou grade** (D6). A spec:431 diz "uma fileira de cartões baixos, lado a lado"; a maquete de 12-07 quebra linha.
   - Recomendo a grade da maquete: tudo o que está em andamento fica à vista sem rolar, e com um ou dois cartões é a mesma fileira.
   - Muda: uma regra de CSS da Task 9. A grade é `.cards{grid-template-columns:repeat(auto-fill,minmax(300px,1fr))}`; a fileira é `.cards{grid-auto-flow:column;grid-auto-columns:300px;overflow-x:auto}`.
7. **As fileiras que a maquete da Home não desenha** (D7): Up next (spec:430), Planned (versão 1, ligada) e Your highest scores (versão 1, desligada).
   - Opções: (a) as três ficam como hoje; (b) Up next e Planned começam desligadas.
   - Recomendo (a). A spec e a versão 1 as listam, e a maquete mostra só uma amostra.
   - Muda, com (b): `ROWS` em `settings.rs:35` e `home_rows` em `test-settings.ts:22`, uma linha cada (Task 9).
8. **A capa desfocada atrás dos cartões da Home** (D8). A spec pede (v1:212; v2:431 manda seguir o protótipo, que tem); a maquete de 12-07 tirou, pela regra calma.
   - Recomendo sim: o dono pediu uma Home mais perto do protótipo, e a spec pede o mesmo.
   - Muda: o `NowCard` da Task 9 ganha a camada `.back` da página da obra. A camada não se move, então `prefers-reduced-motion` não muda nada nela.
   - Com não: tirar a camada, cerca de 5 linhas. A spec:431 e a v1:212 mudam.
9. **"Hide from Discover" nas capas da busca antes da etapa D** (D13; spec:337 e 344; notas, decisão 10). Na busca, a obra escondida continua aparecendo ("Search still finds them", disc:378-383). Então, antes da D, o botão só mostraria um aviso.
   - Opções: (a) Hide entra com a D; (b) a guarda de "Not interested" vem agora.
   - Recomendo (a).
   - Com (b): uma task a mais depois da 11, com a tabela `not_interested(source, code)`, dois comandos e o Undo.
10. **Imagens para as capas de Catalog** (notas, decisão 4). Um resultado de Catalog não tem imagem (`catalog/find.rs:81`).
    - Opções: (a) capa desenhada; (b) buscar a imagem pelo código numa Source ao vivo para as capas visíveis, uma chamada por capa.
    - Recomendo (a).
    - Com (b): uma task a mais, com o comando `thumb_by_code`.
11. **Related e Recommendations no B5 ou na D** (spec:229).
    - Só o MyAnimeList dá essas listas, e só com chave.
    - O "Add to planned" delas repete as ações das capas.
    - O MyAnimeList põe light novels entre os mangás relacionados, e a regra do B2 tira light novel de mangá.
    - O "New for you" da D precisa dos mesmos relacionados para avisar de continuação.
    - Recomendo a D. O espaço `links` já existe na ordem das seções desde a Task 6 e fica escondido sem dado.
    - Com o B5: uma task a mais, com os campos `related_anime,related_manga,recommendations`, uma seção `links` em `work_extra` (com `'links'` no `CHECK` da 006, decidido antes da Task 1: depois que a 006 sair, o SQLite não muda um `CHECK`, e uma 007 teria de refazer a tabela), uma variante `Extra::Links` e a seção na tela.
12. **Títulos em outra língua e outra escrita.** O teste ao vivo de 2026-12-10 (`.superpowers/design/2026-12-10-b5-planning/live-test-2026-12-10.md`) achou a obra certa com o título original: na TVmaze, "La Casa de Papel" para Money Heist e "Gomorra: La Serie" para Gomorrah; na Open Library, "Преступление и наказание" para Crime and Punishment e "Ostatnie Życzenie" para The Last Wish. O B2 manda o título em inglês quando a Source tem um, e um título numa escrita que a pessoa não lê é o pior caso.
    - Opções: (a) fica para a task do ajuste "título original, em inglês ou romaji", logo depois do B5, como diz Decisões; (b) uma task a mais no B5, só para TVmaze (`/shows/{id}/akas`, uma chamada a mais na adição e no Sync) e Open Library (o título de uma edição em inglês).
    - Recomendo (a), porque os formatos dessas duas respostas ainda não foram vistos ao vivo e a task do ajuste mexe nas mesmas telas.
    - Com (b): uma task a mais depois da 4, que começa por uma checagem ao vivo dos dois formatos, com o OK do dono.
13. **Popularidade fora do MyAnimeList** (spec:221; wp:388). A spec pede três números: a nota da pessoa, a do público e a popularidade na Source (posição ou número de membros). A maquete mostra os votos do IMDb como popularidade da série; o MangaDex já baixa `follows` nas estatísticas (`mangadex.rs:100`).
    - Opções: (a) só o MyAnimeList; (b) também "{n} follows via MangaDex" no mangá; (c) também os votos do IMDb como popularidade de filme e série, como a maquete.
    - Recomendo (b) e (c) juntas: os dois números já chegam ao app (o `follows` vem na chamada que o MangaDex já faz, e os votos do IMDb já ficam guardados na nota), e a maquete mostra os votos como a popularidade da série.
    - Custo de (a): filme, série e mangá sem chave do MyAnimeList nunca mostram o terceiro número.
    - Muda: o `mangadex.rs` grava `Popularity { rank: None, members: Some(follows) }` (Task 4); o cartão Popularity da Task 7 mostra "{n} votes" e "via IMDb" em filme e série com nota do IMDb com votos e sem outra popularidade, e esses votos saem do cartão da nota.
    - Com (a): o `mangadex.rs` não grava `Popularity`, e o cartão Popularity só lê `popularity`, uma linha em cada.
14. **A frase da crítica** (v1:150; wp:540). A versão 1 pede "81% of critics liked it, unlike you." (corte de 60%; "like you" ou "unlike you" só de Great para cima ou de Bad para baixo); a maquete mostra só a lista. A spec:221 mantém a comparação da versão 1 e põe a crítica numa linha própria.
    - Opções: (a) a lista da maquete; (b) a lista, mais a frase quando há Rotten Tomatoes.
    - Recomendo (b), porque a spec não tirou a frase da versão 1.
    - Muda: `criticsSentence` em `compare.ts` e o teste `the_critics_sentence_says_like_or_unlike_only_at_the_ends` (Task 7).
    - Com (a): sem `criticsSentence` nem o teste dela; a linha Critics fica só com a lista.
15. **A busca pergunta também à próxima Source pronta** (decidido pelo dono em 2026-12-11, depois da aprovação do plano). Hoje só a primeira Source pronta responde, e o Catalog, quando acha qualquer coisa, impede a Source ao vivo de ser perguntada (spec:144). Assim um filme novo de título comum, ou um mangá brasileiro que só o MangaDex tem, ficava escondido.
    - Decidido: cada tipo pergunta à primeira Source pronta, como hoje, e depois à próxima pronta na ordem da pessoa, e mostra a resposta dela numa fileira própria. Só o texto buscado sai, e só para Sources ligadas.
    - Muda: a Task 10 (o comando `search_sources` ganha `skip`, a resposta ganha `asked`, e a tela pede a segunda resposta) e a spec:144.

## Formatos lidos

Tirados da documentação pública. Nenhuma chamada ao vivo foi feita; as fixtures são escritas à mão nesse formato, e cada mudança é anotada em `src-tauri/tests/fixtures/net/README.md`.

- **TMDB:** o detalhe passa a pedir `append_to_response=external_ids,translations,credits,videos,watch/providers`.
  - `credits.cast[] {name, character, profile_path, order}`.
  - `videos.results[] {site, key, type, official, name}`.
  - `"watch/providers".results.<país> {flatrate, free, ads, rent, buy}`. Cada um é uma lista de `{provider_name, logo_path, display_priority}`.
  - Filme: `runtime`, `original_language`, `production_companies[].name` e `release_date`.
  - Série: `type`, `networks[].name`, `episode_run_time[]`, `original_language`, `first_air_date` e `last_air_date`.
  - Imagens: `https://image.tmdb.org/t/p/w185<path>` para pessoas e `w92` para logos.
- **TVmaze:** `/shows/<id>?embed[]=episodes&embed[]=crew&embed[]=previousepisode&embed[]=cast`.
  - `_embedded.cast[] {person {name, image {medium}}, character {name}}`.
  - `type`, `language`, `runtime`, `averageRuntime`, `premiered`, `ended`, `schedule {time, days[]}`, `network {name}` e `webChannel {name}`.
- **Kitsu:** em `attributes`: `youtubeVideoId`, `subtype`, `startDate`, `endDate`, `episodeLength` e `ageRating`. Nenhuma mudança de endereço.
- **MyAnimeList:** `fields` ganha `popularity,num_list_users,source,end_date,broadcast,average_episode_duration,rating`. `alternative_titles {ja, synonyms[]}` já vem.
- **MangaDex:** `attributes.originalLanguage` e `attributes.altTitles[] {<língua>: <título>}`; `statistics.<id>.follows`, da chamada de estatísticas que o detalhe já faz (a fixture `mangadex-stats-one-piece.json`, gravada ao vivo, tem `"follows": 142766`).
- **MangaUpdates:** `type`.
- **Open Library:** `first_publish_year` no `docs[0]` que o detalhe já pede.
- **Não verificado:**
  - todos os campos acima, ao vivo;
  - se `watch/providers` funciona como entrada de `append_to_response`;
  - se as listas do que mudou do TMDB incluem mudança em onde assistir;
  - se `embed[]=cast` convive com os outros três `embed`;
  - se o `broadcast.start_time` do MyAnimeList vem em horário do Japão.

## Decisões deste plano

Cabem a quem constrói. Cada uma diz o que custa se estiver errada.

- **Uma tabela JSON só, `work_extra`,** em vez de tabelas por tipo de dado. Fica uma migração, um laço de gravação, uma limpeza e um "via X" por seção. Custo: não dá para consultar por pessoa do elenco. Se a etapa G quiser estatística por ator, uma migração desempacota com `json_each`.
- **Quem preenche cada seção.** A base vence; as Sources que completam só trazem o tipo de seção que a base não tem, como as notas por origem.

  | Seção | Sources |
  |---|---|
  | `cast` | TMDB (filme e série), TVmaze (série) |
  | `watch` | TMDB, só um país |
  | `trailer` | TMDB, Kitsu |
  | `facts` | todas as Sources de detalhe, cada uma com a sua lista (Tasks 2 a 4) |
  | `popularity` | MyAnimeList: posição e membros; MangaDex: `follows` (escolha 13) |

- **As imagens vão por endereço.** A tela chama `search_thumb(source, url)` com a Source da seção. O arquivo fica em `<data>/search`, que é esvaziada a cada abertura. Assim não há arquivo para apagar com a obra, nem para a cópia de segurança, nem prazo de 6 meses. Custo: a mesma foto é baixada de novo a cada sessão, e não aparece sem internet.
- **`search_thumb` passa a recusar uma Source desligada.** Os endereços guardados sobrevivem a desligar a Source. Sem essa recusa, a página mandaria um pedido de imagem para um site que a pessoa desligou.
- **Onde assistir guarda um país só**, o do ajuste novo `watch_country`, que começa em "BR". Custo: trocar o país só aparece em cada obra no Sync seguinte. A página diz o país que está guardado.
- **As obras de antes do B5 são buscadas uma vez.** A migração 006 zera `checked_at` das obras com Source, e a checagem ao abrir busca cada uma uma vez, em segundo plano. Custo: cerca de 10 minutos para 500 obras do TMDB, que tem freio de 1 chamada por segundo. O MDBList para em silêncio no limite diário dele. Uma obra largada (dropped) fica de fora, como no B4: ganha as seções no Sync dela ou no prazo do TMDB.
- **Prazo do TMDB.**
  - Uma seção do TMDB com 150 dias torna a obra devida, como a nota do TMDB já faz.
  - Uma seção do TMDB com 180 dias é apagada ao abrir o app, com ou sem checagem, com ou sem chave.
- **Uma seção cujo JSON não se lê é deixada de fora**, sem erro. A obra continua abrindo, e o próximo Sync grava a seção de novo.
- **Fica fora do B5:**
  - fundo e logo, que nenhuma maquete usa;
  - personagens e dubladores do Kitsu, cujo formato não foi verificado;
  - os nomes do elenco do Catalog do IMDb: eles venceriam o elenco com foto do TMDB, e o ajuste começa desligado;
  - duração e miniatura do trailer, que pedem a API do YouTube;
  - os títulos por país da TVmaze, que pedem outra chamada;
  - a editora: a Open Library a dá por edição, outra chamada;
  - o ajuste "título original, em inglês ou romaji", que o B2 deixou para o B5. Ele mexe em cerca de 20 telas que mostram título, e merece uma task própria numa etapa seguinte;
  - o ajuste "sinopse em português": hoje a sinopse em português sempre vence, como a spec manda.
- **"via".**
  - Cada seção da Source diz "via {Source}" pela linha que a gravou.
  - Uma External Rating diz "via MDBList" quando veio de lá (spec:125).
  - A sinopse não diz de onde veio, porque isso não é guardado e uma sinopse em português do TMDB pode ter trocado a da base.
  - O "Data from {Source}" da faixa sai. A linha do Sync no bilhete diz "Last synced {dia}, from {Source}." Custo: a pessoa não vê de qual Source veio a capa quando ela difere da base.
- **A comparação** segue os níveis fixos da versão 1. Com menos de 50 votos, a nota aparece sem frase; votos desconhecidos comparam.
- **O destaque, fora do que a regra lista:**
  - O mapa de calor e as barras das estatísticas usam a cor do texto misturada ao painel, nos mesmos passos de hoje (`--ramp-*`). São centenas de marcas, e a regra pede o destaque "com pouca frequência". Custo: as estatísticas ficam mais cinzentas. Voltar é trocar `--ink` por `--accent` nas quatro variáveis.
  - Links de texto ficam na cor do texto, sublinhados.
  - O chip pressionado continua no destaque: é o item ativo.
  - `.btn.main` fica só no "Add" da barra de cima, a ação principal de toda tela.
  - O título de seção dentro de `.panel` ou de `<dialog>` fica na cor do texto. Custo: Statistics e Settings ficam sem título no destaque. Motivo: o destaque sobre painel fica abaixo de 4,5:1 no Latte (4,45) e no Gruvbox (4,31).
  - `derive()` não muda, porque já calcula as 5 cores só das bases e do texto. Um teste fixa isso.
- **Busca:**
  - Clicar na capa de um resultado de Source adiciona como Planned e abre a página, como o B2 já faz. Não existe página de prévia. Custo: olhar a capa adiciona; o Delete da página tira. **Trocado em 2026-12-18 (você):** o clique só abre a página do resultado, e a situação escolhida ali é que adiciona.
  - Bookmark e "Add as" têm Undo, que apaga a obra recém-adicionada. Uma obra que já estava na lista não ganha Undo nem troca de situação.
  - "Change status" não tem Undo, porque voltar a situação não desfaz as datas que ela mexeu. O mesmo menu muda de novo.
  - Um aviso com Undo some ao mudar de tela, para o Undo nunca apagar uma obra que a pessoa já abriu e mudou.
  - As fileiras de cada tipo mostram tudo o que a Source ou o Catalog deu, até 20, então não ganham "Show all" (disc:392). Custo: até 20 capas numa fileira que só se percorre de lado, sem a grade.
  - Cada tipo tem até duas fileiras: a da primeira Source pronta e a da próxima (escolha 15). A segunda só é pedida quando a primeira respondeu, achando ou não; quando a primeira falha, sem internet a segunda falharia também, e o Try again repete as duas. Uma obra achada pelas duas aparece nas duas fileiras. Custo: uma consulta a mais por tipo em cada busca, e uma obra repetida entre fileiras, porque as Sources não dão códigos em comum na busca.
- **Textos pequenos:**
  - O botão de nova passada diz "Watch again" (maquete), não "Watched again" (D17).
  - A linha de baixo da capa segue `workMeta`, "{Type}, {year}", em toda tela (D14).
  - Nenhum item do menu acende na busca (D15).
  - A fileira vazia de Catalog não ganha o botão "Search … online" (notas, decisão 11), porque o app já pergunta à Source ao vivo quando o Catalog não acha nada (`search_sources`, `commands.rs:444-445`), e depois à próxima Source pronta (escolha 15).
  - "Earlier times" continua com esse nome e com as datas editáveis. Custo: o título não segue a maquete ("Times watched"), e a passada atual fica só no bilhete.
- **Teclado:** as fileiras de capas usam foco itinerante, inclusive na Home (notas, decisão 7; D12). As setas de rolar ficam fora do Tab. O esmaecido nas pontas fica para a etapa G.

## Global Constraints

- Só saem do computador o texto da busca, códigos de obra e o endereço de uma imagem, sempre pelo Rust e só para Sources ligadas. Imagens são baixadas e guardadas pelo Rust; a tela nunca busca nada na rede.
- Nada do que a pessoa registrou muda: situação, progresso, nota, resenha, datas, passadas, temas, tags e coleções. A migração 006 só cria a tabela e zera `checked_at`.
- Toda informação vinda de Source guarda o dia em que veio. O que veio do TMDB é renovado antes de 150 dias e apagado aos 180 (spec:161, 443).
- A cor de faixa aparece só nas notas. A regra das três cores vale em toda tela e em todo tema pronto: o destaque vai só em título de seção fora de painel e de diálogo, número principal de um bloco, ação principal, item ativo, aviso (spec:376) e anel de foco (notas:103).
- Os testes nunca usam a internet nem dados reais. `MYLARPLIST_DATA_DIR` aponta para uma pasta temporária, e as respostas são gravadas à mão (`net::Recorded`). Nunca se roda nada com `--ignored`. O smoke roda com `MYLARPLIST_OFFLINE=1`.
- O texto da tela fica em inglês, com palavras simples, todo em `src/lib/strings.ts`. As palavras de domínio vêm do GLOSSARY (Work, Source, Catalog, Topic, External Rating). Nunca "provider"; "shelf", não.
- Toda região que fala (`role=status`, `role=alert`) existe antes do texto chegar. Quando uma ação tira o controle de onde veio, o foco vai de propósito para um lugar dito. `npm run check` falha com qualquer aviso de acessibilidade.
- `prefers-reduced-motion` desliga transições e rolagem suave.
- Para as etapas seguintes: os espaços `parts` (etapa C) e `links` (etapa D) existem na ordem das seções desde já. O bilhete e o cartão da Home guardam o lugar do +1 (etapa C).
- O repositório é público: nada de chave nem de caminho pessoal. Nenhum pacote novo.
- Os comandos: `cargo test --manifest-path src-tauri/Cargo.toml`, `npx vitest run src` (nunca `npx vitest run` puro), `npm run check`, `npx tauri build --no-bundle` e `node scripts/smoke.mjs`.

## Review Focus

1. **Uma obra de antes do B5, ainda sem seções.** A página mostra só o que tem dado, sem título de seção vazio. A primeira checagem ao abrir busca a obra uma vez. → `migration_006_clears_the_last_check_of_works_from_a_source_and_touches_nothing_else` (Task 1) e `a_section_without_data_is_left_out` (Task 6).
2. **Uma Source desligada depois que os endereços das imagens foram guardados.** Nenhum pedido sai, e a tela mostra iniciais ou duas letras. → `a_thumb_from_a_source_that_is_off_is_never_fetched` (Task 1) e `a_cast_photo_comes_through_rust_and_falls_back_to_initials` (Task 8).
3. **Undo depois que a pessoa seguiu em frente, ou de uma obra que já estava na lista.** Nada é apagado. → `an_undo_is_dropped_when_the_person_goes_elsewhere` e `a_work_that_was_already_there_says_so_with_no_undo` (Task 11).
4. **Um Sync em que uma Source que completa falha.** As seções dela ficam; as da Source que respondeu são trocadas, e um trailer que sumiu vai embora. → `sync_replaces_the_sections_of_the_sources_that_answered_and_keeps_those_of_a_filler_that_failed` (Task 1).
5. **Progresso sem total, completo ou com total provisório**, no bilhete e no cartão da Home. Nunca "0 left"; "All done"; "so far". → `the_progress_line_says_left_all_or_no_total_yet_and_never_0_left` (Task 6) e `in_progress_cards_say_how_far_and_how_much_is_left` (Task 9).

---

### Task 1: As seções das Sources ficam guardadas por obra

**Files:**
- Create: `src-tauri/migrations/006.sql`
- Modify:
  - `src-tauri/src/db.rs` (`MIGRATIONS`), `src-tauri/src/found.rs`;
  - os doze construtores de `Details`: `tmdb.rs`, `tvmaze.rs`, `myanimelist.rs`, `kitsu.rs`, `mangadex.rs`, `mangaupdates.rs`, `openlibrary.rs`, `mdblist.rs`, `order::empty`, `catalog/find.rs`, e os testes `backup.rs:1059` e `works.rs:1344`;
  - `src-tauri/src/sources/order.rs` (`merge`, `AddPlan::sources`, `thumb`);
  - `src-tauri/src/works.rs` (`Work`, `ExternalRating`, `get`, `create_from_source`, `refresh_from_source`);
  - `src-tauri/src/sync.rs` (`finish_sync`), `src-tauri/src/check.rs` (`due`), `src-tauri/src/lib.rs` (a limpeza ao abrir), `src-tauri/src/backup.rs` (o construtor de teste e o teste de restaurar uma cópia do B4);
  - `src-tauri/src/settings.rs` (`watch_country`), `src-tauri/src/commands.rs` (`search_thumb`);
  - `src/lib/types.ts`, `src/lib/test-works.ts`, `src/lib/test-settings.ts`;
  - `src/screens/WorkPage.test.ts` (os três `ExternalRating` de `external_ratings_show_in_their_own_format_with_via` ganham `value`, `out_of` e `votes`).

**Interfaces:**
- Produces:
  - A migração 006:
    ```sql
    -- Display-only sections from a Source, one row per work and kind, with who gave it and when (the TMDB 6-month rule).
    CREATE TABLE work_extra (
      work_id INTEGER NOT NULL REFERENCES work(id) ON DELETE CASCADE,
      kind TEXT NOT NULL CHECK (kind IN ('cast','watch','trailer','facts','popularity')),
      source TEXT NOT NULL,
      json TEXT NOT NULL,
      fetched_on TEXT NOT NULL,
      PRIMARY KEY (work_id, kind)
    );
    UPDATE work SET checked_at = NULL WHERE source IS NOT NULL; -- every work from a Source is fetched once at the next opening
    ```
  - Em `found.rs`, com os mesmos `derive` de `Details` e serde em snake_case. A coluna `json` guarda só o conteúdo da seção, sem o tipo; para `watch`, o `Watch` de um país:
    ```rust
    pub struct Person { pub name: String, pub role: String, pub photo: Option<String> }
    pub enum OfferKind { Stream, Free, Rent, Buy }
    pub struct Offer { pub kind: OfferKind, pub name: String, pub logo: Option<String> }
    pub struct Watch { pub country: String, pub offers: Vec<Offer> }
    pub struct Trailer { pub url: String, pub name: String }
    pub struct Fact { pub key: String, pub value: String }
    pub struct Popularity { pub rank: Option<u32>, pub members: Option<u32> }
    #[serde(tag = "kind", content = "data", rename_all = "snake_case")]
    pub enum Extra { Cast(Vec<Person>), Watch(Vec<Watch>), Trailer(Trailer), Facts(Vec<Fact>), Popularity(Popularity) }
    impl Extra { pub fn kind(&self) -> &'static str }
    pub const CAST_MAX: usize = 12;
    pub const FACT_KEYS: [&str; 11] = ["format", "network", "studio", "schedule", "runtime", "language", "start", "end", "based_on", "age_rating", "also_known_as"];
    ```
  - `Details.extras: Vec<(String, Extra)>`, a Source e a seção. `Extra::Watch` traz um `Watch` por país; a gravação guarda só o do ajuste.
  - Em `works.rs`:
    - `pub struct Shown<T> { pub source: String, pub fetched_on: NaiveDate, pub data: T }`.
    - `Work` ganha `fetched_on: Option<NaiveDate>` (o dia de `fetched_at`), `cast: Option<Shown<Vec<Person>>>`, `watch: Option<Shown<Watch>>`, `trailer: Option<Shown<Trailer>>`, `facts: Option<Shown<Vec<Fact>>>` e `popularity: Option<Shown<Popularity>>`.
    - `ExternalRating` ganha `value: f64`, `out_of: u16` e `votes: Option<u32>`.
    - `pub(crate) fn write_extras(tx: &Transaction, id: i64, extras: &[(String, Extra)], answered: &[&str], today: NaiveDate) -> rusqlite::Result<()>`:
      - apaga as linhas da obra cuja `source` está em `answered`;
      - grava cada seção por `(work_id, kind)`;
      - o `watch` guarda só o `Watch` do país lido com `settings::load(tx).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?.watch_country` (o `load` só falha por SQL); sem ele, não grava linha;
      - lista vazia (elenco, fatos, ofertas) não grava linha.
    - `create_from_source` chama `write_extras` com `answered = &[]`.
    - `refresh_from_source(tx, id, d, cover, now, answered: &[&str])`: um parâmetro a mais.
    - `pub fn purge_tmdb_extras(conn: &Connection, today: NaiveDate) -> rusqlite::Result<usize>` apaga as linhas do TMDB com 180 dias ou mais.
  - Em `order.rs`:
    - `AddPlan::sources(&self) -> Vec<&'static str>` dá a base e as Sources que completam.
    - `merge` acrescenta um `(source, extra)` de `more` só quando `base` não tem seção daquele tipo.
    - `thumb(f, data_dir, off: &[String], source, url)` responde `Err("That Source is off.")` sem chamada quando `source` está em `off`. O `search_thumb` passa `settings.sources_off`.
  - `finish_sync` passa `answered`: `p.plan.sources()` menos as Sources de `fetched.failed`. Leia as falhas antes de elas serem consumidas.
  - `due` conta `(SELECT min(fetched_on) FROM work_extra x WHERE x.work_id = w.id AND x.source = 'tmdb')` como velho aos 150 dias, junto com a nota do TMDB.
  - `lib.rs` chama `purge_tmdb_extras` ao abrir, ao lado de `covers::clear_thumbs`.
  - `Settings.watch_country: String`, padrão `"BR"`. `check` recusa tudo que não for duas letras ASCII maiúsculas, com `SettingsError::Country`: "The country must be two capital letters, like BR."
  - TS: os mesmos tipos em `types.ts` (`Person`, `OfferKind`, `Offer`, `Watch`, `Trailer`, `Fact`, `Popularity`, `Shown<T>`), os campos novos de `Work`, `ExternalRating` e `Settings`. `work()` de `test-works.ts` responde `null` nos campos novos; `DEFAULTS` tem `watch_country: "BR"`.

- [ ] **Step 1: Testes primeiro.** Os detalhes são montados à mão, sem rede.
  - `migration_006_clears_the_last_check_of_works_from_a_source_and_touches_nothing_else`: num banco em `db::migrate(.., 5)`, com uma obra com Source e uma feita à mão, lê as linhas de `work` (menos `checked_at`), `pass`, `event`, `work_topic` e `work_tag`; depois de `db::migrate(.., 6)`, as mesmas linhas são iguais, e `checked_at` é nulo só na obra com Source.
  - `extras_are_written_with_their_source_and_today`.
  - `only_the_chosen_country_of_where_to_watch_is_kept`: com BR e US, o país "US" guarda US, e "JP" não grava linha `watch`.
  - `merge_takes_an_extra_only_when_the_base_has_none_of_its_kind`.
  - `sync_replaces_the_sections_of_the_sources_that_answered_and_keeps_those_of_a_filler_that_failed`. A TVmaze respondeu sem elenco, e o elenco antigo dela some. O TMDB falhou, e o `watch` dele fica. Um trailer do TMDB que não veio num Sync em que o TMDB respondeu some.
  - `get_reads_the_sections_the_rating_numbers_and_the_day_of_the_last_fetch`.
  - `a_section_that_does_not_read_is_left_out`: uma linha com JSON quebrado não impede `get`.
  - `tmdb_sections_older_than_150_days_make_the_work_due`: 149 dias não vence; 150 vence.
  - `tmdb_sections_older_than_180_days_are_deleted_at_open`: 180 apaga, 179 fica, e uma linha da TVmaze com 400 dias fica.
  - `a_thumb_from_a_source_that_is_off_is_never_fetched`: `Recorded` sem entradas, e a resposta é `Err`.
  - `work_extra_rides_in_a_backup_and_a_v1_backup_still_restores`.
  - `a_schema_5_backup_restores_and_its_works_from_a_source_are_fetched_again`: um banco em `db::migrate(.., 5)` com uma obra com Source e `checked_at` (por `INSERT`), restaurado, dá `checked_at` nulo e `work_extra` vazia.
  - `the_country_must_be_two_capital_letters`: `save` recusa "br", "BRA" e "B1"; `load` volta a "BR" com um valor salvo ruim.
  - Estenda `error_texts_are_whole_sentences` (`settings.rs:745-746`) com `SettingsError::Country`.
- [ ] **Step 2: Rode e veja falhar.**
- [ ] **Step 3: Implemente.** Por enquanto todo adaptador responde `extras: vec![]`; as Tasks 2 a 4 preenchem. A cópia de segurança já copia toda tabela, então `work_extra` entra sem código novo.
- [ ] **Step 4: Rode** `cargo test`, `npx vitest run src`, `npm run check` e `node scripts/smoke.mjs`. Commit: `feat: works keep the cast, where to watch, trailer, facts and popularity their Sources give`.

### Task 2: O TMDB traz elenco, onde assistir, trailer e fatos

**Files:**
- Modify: `src-tauri/src/sources/tmdb.rs`, `src-tauri/src/sources/text.rs`, os endereços de teste do TMDB em `sources/mod.rs`, `order.rs`, `sync.rs` e `check.rs`, as fixtures `tmdb-movie-details.json` e `tmdb-tv-details.json`, e `tests/fixtures/net/README.md`.

**Interfaces:**
- Consumes: `Extra` e os tipos dele, `CAST_MAX` (Task 1).
- Produces:
  - `pub(crate) fn details_path(kind: &str, id: &str) -> String`, que dá `"{kind}/{id}?append_to_response=external_ids,translations,credits,videos,watch/providers&language=en-US"`. O `details` usa essa função; os endereços de teste continuam literais e ganham `,videos,watch/providers` à mão (os que já são `format!` podem usar a função).
  - Em `text.rs`: `pub fn youtube(key: &str) -> Option<String>` dá `https://www.youtube.com/watch?v=<key>` só para 11 caracteres de `[A-Za-z0-9_-]`. É a fronteira de confiança, porque a tela abre esse endereço.
  - O que o `details` lê:
    - **Elenco:** `credits.cast`, na ordem de `order`, até `CAST_MAX`. Nome vazio fica de fora; `role` é `character`; a foto usa `w185`.
    - **Onde assistir:** um `Watch` por país de `results`. `flatrate` vira `Stream`, `free` e `ads` viram `Free`, `rent` vira `Rent` e `buy` vira `Buy`. As ofertas vêm por tipo, na ordem Stream, Free, Rent, Buy; dentro do tipo, por `display_priority`, e um nome entra uma vez por tipo. O logo usa `w92`.
    - **Trailer:** o primeiro vídeo com `site` "YouTube" e `type` "Trailer", com os `official` primeiro. O endereço sai de `youtube(key)`, e o nome é `name`.
    - **Fatos de filme:** `runtime` ("117 min"), `language` (o código, como "en"), `studio` (as duas primeiras `production_companies`, separadas por ", ") e `start` (`release_date`).
    - **Fatos de série:** `format` (`type`), `network` (a primeira de `networks`), `runtime` (o primeiro de `episode_run_time`), `language`, `start` (`first_air_date`), e `end` (`last_air_date`) só com `status` "Ended" ou "Canceled".

- [ ] **Step 1: Testes primeiro.** As fixtures ganham à mão, com nomes inventados:
  - 14 pessoas no elenco, uma sem `profile_path`;
  - BR com dois `flatrate`, um `ads`, um `rent` e um `buy`, e US;
  - um Trailer oficial, um Teaser, um Trailer não oficial e um Trailer do Vimeo.

  Os testes:
  - `tmdb_movie_reads_cast_watch_trailer_and_facts`:
    - `cast.len() == 12`;
    - a primeira pessoa tem `photo == Some("https://image.tmdb.org/t/p/w185/<path>")`; a sem `profile_path` tem `None`;
    - os tipos de BR são `[Stream, Stream, Free, Rent, Buy]`;
    - o trailer é `youtube(<chave do oficial>)`;
    - os fatos têm `("runtime", "117 min")`, `("language", "en")`, `("studio", "<a>, <b>")` e `("start", "<release_date>")`.
  - `tmdb_tv_reads_network_runtime_and_end_only_when_it_ended`.
  - `a_youtube_key_must_be_eleven_safe_characters`: "dQw4w9WgXcQ" passa; "short" e "abc/def?ghi" não passam.
  - `a_reply_without_the_new_parts_gives_no_sections`, com `tmdb-tv-returning.json`.
- [ ] **Step 2: Rode e veja falhar.**
- [ ] **Step 3: Implemente.**
- [ ] **Step 4: Rode** `cargo test`. Commit: `feat: TMDB brings the cast, where to watch, the trailer and the facts`.

### Task 3: TVmaze e Kitsu trazem elenco, trailer e fatos

**Files:**
- Modify: `src-tauri/src/sources/tvmaze.rs`, `src-tauri/src/sources/kitsu.rs`, `src-tauri/src/sources/text.rs`, os endereços de teste da TVmaze (10 lugares), o teste `sync.rs:413`, as fixtures `tvmaze-show-breaking-bad.json` e `kitsu-anime-one-piece.json`, e o README das fixtures.

**Interfaces:**
- Consumes: os tipos da Task 1 e `youtube` (Task 2).
- Produces:
  - `pub(crate) fn show_path(code: &str) -> String`, que dá `/shows/{code}?embed%5B%5D=episodes&embed%5B%5D=crew&embed%5B%5D=previousepisode&embed%5B%5D=cast`. O `details` usa essa função; os endereços de teste continuam literais (`EMBED`, `TVMAZE_SHOW` e os outros `const`) e ganham `&embed%5B%5D=cast` à mão (os que já são `format!` podem usar a função).
  - Em `text.rs`:
    - `pub fn schedule(days: &[&str], time: &str, zone: Option<&str>) -> Option<String>`. Dá "Thursdays at 21:00", "Mondays and Thursdays at 21:00" e "Sundays at 00:30 (JST)". Sem dias, `None`; sem hora, "Thursdays". O dia chega com qualquer caixa ("sunday").
    - `pub fn pretty(s: &str) -> String`. Até 3 letras, tudo maiúsculo ("tv" dá "TV", "ova" dá "OVA"). Senão, a primeira letra maiúscula e "_" vira espaço ("light_novel" dá "Light novel").
  - **TVmaze:**
    - Elenco: `_embedded.cast`, até `CAST_MAX`. `name` é `person.name`, `role` é `character.name`, e a foto é `person.image.medium`.
    - Fatos: `format` (`type`), `network` (`network.name`, ou `webChannel.name`), `schedule`, `runtime` (`averageRuntime` ou `runtime`, "47 min"), `language`, `start` (`premiered`) e `end` (`ended`, só com `status` "Ended").
  - **Kitsu (anime):**
    - Trailer: `youtube(youtubeVideoId)`, com o nome "Trailer".
    - Fatos: `format` (`pretty(subtype)`), `start` (`startDate`), `end` (`endDate`), `runtime` (`episodeLength`, "24 min") e `age_rating` (`ageRating`).

- [ ] **Step 1: Testes primeiro.**
  - `tvmaze_reads_the_cast_and_the_facts_of_a_show`, com os valores que a edição da fixture escreve.
  - `a_show_without_cast_schedule_or_end_gives_no_empty_sections`, com `tvmaze-show-running.json`: sem seção `cast`, sem os fatos `schedule` e `end`.
  - `the_schedule_reads_as_a_sentence`: os quatro casos acima.
  - `pretty_names_a_format`.
  - `kitsu_reads_the_trailer_and_the_facts`.
  - `kitsu_ignores_a_video_id_that_is_not_youtube_shaped`.
  - Estenda `a_work_deleted_during_the_check_is_left_alone` (`sync.rs:413`): o Sync trouxe elenco, e `work_extra` continua vazia.
- [ ] **Step 2: Rode e veja falhar.**
- [ ] **Step 3: Implemente.**
- [ ] **Step 4: Rode** `cargo test`. Commit: `feat: TVmaze and Kitsu bring the cast, the trailer and the facts`.

### Task 4: MyAnimeList e MangaDex trazem a popularidade, e as Sources de anime, mangá e livro trazem fatos

**Files:**
- Modify: `src-tauri/src/sources/myanimelist.rs`, `mangadex.rs`, `mangaupdates.rs` e `openlibrary.rs`, `src-tauri/src/sources/mod.rs` (o endereço do MyAnimeList na linha 481), as fixtures `myanimelist-anime.json`, `myanimelist-manga.json`, `mangadex-manga-one-piece.json`, `mangaupdates-series-one-piece.json` e `openlibrary-extra-dune.json`, e o README das fixtures.

**Interfaces:**
- Consumes: os tipos da Task 1; `schedule` e `pretty` (Task 3).
- Produces:
  - `pub(crate) const DETAILS_FIELDS: &str`, o `fields` de hoje mais `popularity,num_list_users,source,end_date,broadcast,average_episode_duration,rating`. O `details` e os testes usam essa constante.
  - **MyAnimeList:**
    - Popularidade: `Popularity { rank: popularity, members: num_list_users }`, só quando um dos dois é maior que zero. A posição vem de `popularity`, a posição por membros que o MyAnimeList chama de Popularity; o `rank` dele é a posição pela nota e fica de fora (revisão da Task 4).
    - Fatos:
      - `format`: `pretty(media_type)`;
      - `based_on`: `pretty(source)`;
      - `start` e `end`: `start_date` e `end_date`;
      - `schedule`: `schedule(&[day_of_the_week], start_time, Some("JST"))`;
      - `runtime`: `average_episode_duration` dividido por 60, "24 min";
      - `age_rating`: `rating` em maiúsculas com "_" virando "-" ("pg_13" dá "PG-13");
      - `also_known_as`: `alternative_titles.ja` e `synonyms`, separados por "; ".
  - **MangaDex:**
    - Popularidade (escolha 13): `Popularity { rank: None, members: Some(follows) }`, só com `follows` maior que zero. A posição é `None`, nunca `0`.
    - Fatos: `language` (`originalLanguage`) e `also_known_as` (os três primeiros valores de `altTitles`, separados por "; ").
  - **MangaUpdates:** `format` (`type`).
  - **Open Library:** `start` (`first_publish_year`, do `docs[0]` que o detalhe já pede).

- [ ] **Step 1: Testes primeiro.**
  - `myanimelist_anime_reads_popularity_and_facts`:
    - `Popularity { rank: Some(1284), members: Some(241530) }`;
    - os fatos `("format", "TV")`, `("based_on", "Light novel")`, `("schedule", "Sundays at 00:30 (JST)")`, `("runtime", "24 min")` e `("age_rating", "PG-13")`;
    - `start`, `end` e `also_known_as`.
  - `myanimelist_manga_reads_format_dates_and_other_titles`.
  - `a_myanimelist_work_without_rank_or_members_has_no_popularity`.
  - `mangadex_reads_follows_as_popularity`: One Piece dá `Popularity { rank: None, members: Some(142766) }`; a obra de `mangadex-stats-hand.json` não tem seção `popularity`.
  - `mangadex_mangaupdates_and_openlibrary_read_their_facts`.
- [ ] **Step 2: Rode e veja falhar.**
- [ ] **Step 3: Implemente.**
- [ ] **Step 4: Rode** `cargo test`. Commit: `feat: MyAnimeList and MangaDex bring popularity, and anime, manga and book Sources bring their facts`.

### Task 5: A regra das três cores

**Files:**
- Modify:
  - `src/app.css`, `src/lib/themes.ts` (+ teste), `src/lib/strings.ts`;
  - `src/lib/parts/{Poster,ScoreInput,SlotList,WorkForm,SideMenu,ThemeEditor,TopicPicker}.svelte`;
  - `src/screens/{Progress,Home,Library,Collections,WorkPage}.svelte`;
  - `src/screens/settings/{AppearanceTab,CatalogSection,ScoresTab,SourcesTab,AboutTab}.svelte`, `src/screens/stats/Bars.svelte`;
  - os testes que fixam hex: `App.test.ts:515`, `themes.test.ts:69,114` e `ThemeEditor.test.ts:79,110`.

**Interfaces:**
- Produces:
  - `checks()` ganha o par `[t.theme.pairs.accentOnBackground, p.accent, p.background, 4.5]`, com o texto "Accent text on the background".
  - Em `app.css`: `h2{color:var(--accent)}` e `.panel h2,dialog h2{color:var(--ink)}`. O `dialog h2` cobre o título do `Confirm`, que não precisa mudar. `--ramp-1..4` misturam `--ink`, não `--accent`, nos mesmos passos.
  - As paletas, pelas escolhas 1 e 2 do dono:

    | Papel | Dark | Light |
    |---|---|---|
    | sidebar | `#0f0e0c` | `#fbfaf7` |
    | background | `#161512` | `#f4f2ee` |
    | panel | `#201e1a` | `#fffefd` |
    | raised | `#2c2a26` | `#e9e7e1` |
    | border | `#34312c` | `#dcd9d2` |
    | text | `#f2f0eb` | `#181611` |
    | textMuted | `#9c9890` | `#67635a` |
    | accent | `#a7adff` | `#4b48ce` |
    | textOnAccent | `#131428` | `#ffffff` |

    Latte: background `#eff1f5`, panel `#e6e9ef`, sidebar `#e6e9ef`, raised `#dce0e8`, border `#bcc0cc`, text `#4c4f69`, textMuted `#5c5f77`, accent `#8839ef`.
  - O destaque sai destes lugares:

    | Onde | Passa a usar |
    |---|---|
    | barra de progresso de `Poster`, `Progress` (barra e porcentagem), `CatalogSection` | `--dim` na barra; `--ink` no número |
    | barras de `stats/Bars.svelte` | `--dim` |
    | `accent-color` dos sliders e caixas de marcar (`ScoreInput`, `AppearanceTab`, `SlotList`, `WorkForm`, `CatalogSection`, `ScoresTab`, `SourcesTab`) | `--ink` |
    | ícones de situação (`:344`) e de "works" (`:373`) de `SourcesTab` | `--ink` |
    | cartões escolhidos de `TopicPicker` (`:165`) | `--raise`, sem destaque |
    | ícone da marca em `SideMenu` | `currentColor` |
    | links de texto (`AboutTab`, `SourcesTab`) | `--ink`, sublinhados |
    | `.btn.main` fora da barra de cima: `Home`, `Library`, `WorkForm`, `Collections`, `WorkPage`, `SourcesTab`, `CatalogSection` e `ThemeEditor` | `.btn` |

- [ ] **Step 1: Testes primeiro** (`themes.test.ts`, `App.test.ts`).
  - `every_preset_passes` continua, agora com o par novo.
  - `accent_text_is_checked_on_the_background`: fundo `#ffffff` e destaque `#8f8fff` listam o par, com `needed` 4.5.
  - `the_derived_colors_never_take_the_accent`: `derive` com as mesmas bases e texto, e destaques `#ff0000` e `#00ff00`, dá o mesmo sidebar, raised, border e textMuted.
  - `dark_light_and_latte_follow_the_rule`: fixa os hex acima.
  - `a_title_on_a_panel_or_dialog_is_in_the_text_color` (`themes.test.ts`): o `app.css`, lido com `?raw`, dá `color:var(--accent)` ao `h2` e tem a regra `.panel h2,dialog h2{color:var(--ink)}`.
  - O teste de `--bg` do App espera `#161512`.
- [ ] **Step 2: Rode e veja falhar.**
- [ ] **Step 3: Implemente.** O vermelho de erro, os pontos das tags e as cores de faixa não mudam.
- [ ] **Step 4: Confira com** `grep -rn "var(--accent)" src --include=*.svelte --include=*.css`. Só podem sobrar:
  - em `app.css`: o anel de foco, `h2`, `.btn.main`, o chip pressionado e o `:hover` de `.btn.main`;
  - o foco de `TopBar` e de `DateInput`, e o foco de `.link` em `AboutTab` (ou apague a linha: a regra de `app.css` já faz o mesmo);
  - o item atual de `SideMenu`, a aba de `Settings`, a seleção de `Collection`, o item ativo da lista de `TopicPicker` (`:176`) e o arrastar de `SlotList`;
  - os avisos de `App` (cópia de segurança), `WorkForm` (obra repetida) e `Problem`.

  `grep -rn "btn main" src --include=*.svelte` mostra só `TopBar.svelte`.
- [ ] **Step 5: Rode** `npx vitest run src` e `npm run check`. Commit: `feat: the three-color rule: warm bases, the accent only where it is read first`.

### Task 6: A página da obra na ordem nova

**Files:**
- Create: `src/lib/work.ts` (+ `work.test.ts`), `src/screens/settings/WorkTab.svelte`
- Modify:
  - `src-tauri/src/settings.rs` (`SECTIONS`, `work_sections`);
  - `src/lib/types.ts`, `src/lib/test-settings.ts`, `src/lib/state.svelte.ts` (aba "work"), `src/lib/progress.ts` (+ teste), `src/lib/strings.ts`, `src/lib/parts/Icon.svelte` (`info`);
  - `src/screens/Settings.svelte` (+ teste), `src/screens/WorkPage.svelte` (+ teste).

**Interfaces:**
- Consumes: os campos novos de `Work` (Task 1).
- Produces:
  - Rust:
    - `const SECTIONS: &[(&str, bool)] = &[("scores", true), ("story", true), ("facts", true), ("watch", true), ("parts", true), ("people", true), ("links", true), ("mine", true)]`;
    - `Settings.work_sections: Vec<Slot>`, normalizada em `load` e conferida em `check_lists` como `home_rows`.
  - TS, em `work.ts`:
    - `export type SectionKey = "scores" | "story" | "facts" | "watch" | "parts" | "people" | "links" | "mine"`.
    - `export function sectionsOf(w: Work, s: Settings): SectionKey[]` dá as ligadas, na ordem salva, que têm dado:

      | Seção | Tem dado quando |
      |---|---|
      | `scores` | `ratings.length > 0` ou `popularity` |
      | `story`, `mine` | sempre |
      | `facts` | `facts`, `release`, `total`, mais de 3 temas, ou `original_title` diferente do título |
      | `watch` | `watch` com alguma oferta |
      | `people` | `cast`, `trailer`, ou mais de uma passada |
      | `parts`, `links` | nunca no B5 |

  - `export function numbersOf(w: Pick<WorkCard, "media_type" | "done" | "total" | "latest">): Omit<Line, "work">` em `progress.ts`. É o corpo do `map` de `progressLines`, que passa a usá-la.
  - Aba "Work page" em `SETTINGS_TABS`, depois de "menu". O `WorkTab` é uma `SlotList` sobre `work_sections`, com `keep={() => true}`. A nota de `parts` e `links` é "Nothing to show yet."
  - O desenho:
    - **Faixa de topo:** a camada `.back` com a capa desfocada (spec:219), o botão Back e a grade. À esquerda, a capa, com Choose cover, Remove cover e Edit embaixo. À direita:
      - o h1;
      - a linha `{Type} · {year} · {creator}`;
      - os chips de tema;
      - o bilhete `.mine`.
    - **O bilhete** tem o `Stub` na borda direita e, nesta ordem:
      - situação, com o rótulo "Status · {2nd time}" a partir da segunda passada;
      - `PassDates`, e o botão "again" logo abaixo da data de fim;
      - progresso: Done, Total, uma barra em `--dim` e a linha. O lugar do +1 da etapa C fica marcado num comentário;
      - `ScoreInput solo`;
      - o bloco do Sync: o botão Sync, a linha "Last synced …" e o `<p role="status">` com o ícone `info` no destaque.
    - **As seções** vêm depois, cada uma num `<section aria-label={t.work.sections[key]}>`, na ordem de `sectionsOf`. Cada bloco dentro tem um h2.
      - `scores`: a lista de notas de hoje, até a Task 7.
      - `story`: a sinopse ao lado da resenha. Sem sinopse, a resenha fica sozinha.
      - `people`: "Earlier times", até a Task 8.
      - `mine`: Tags e Collections, como hoje.
      - As outras chaves não desenham nada até as Tasks 7 e 8.
    - Delete fica no fim. As larguras seguem a maquete (wp:290-323).
  - Textos:
    - `t.work.sections`: "Score and ratings" (escolha 5), "Synopsis and review", "Details", "Where to watch", "Episodes and other parts", "People, trailer and times", "Related works" (escolha 5) e "Tags and collections".
    - `t.settings.tabs.work`: "Work page". `t.settings.workHint`: "The cover, the title and your status, progress and score always stay on top."
    - `t.work.left(amount)`: "{4 episodes} left"; `t.work.all(amount)`: "All {13 episodes}"; `t.work.noTotalYet(amount)`: "{40 episodes}, no total yet". O total provisório usa `t.progress.ofSoFar`.
    - `t.work.lastSynced(day, source)`: "Last synced {day}, from {Source}.", com o dia de `formatDay`. `t.work.syncHint`: "Sync brings in what came out since. It never changes your status, progress, score or review."
    - `t.verbs.*.again`: "Watch again", "Read again", "Listen again" e "Play again".

- [ ] **Step 1: Testes primeiro.**
  - Rust: `work_sections_are_normalized_and_checked_like_the_other_lists`.
  - `work.test.ts`:
    - `sections_follow_the_saved_order_and_leave_out_the_hidden`;
    - `a_section_without_data_is_left_out`: uma obra feita à mão dá `["story", "mine"]`; com uma passada a mais, entra `people`; com notas, entra `scores`;
    - `parts_and_links_never_show_in_b5`.
  - `progress.test.ts`: `numbers_of_a_work_match_its_progress_line`.
  - `WorkPage.test.ts`:
    - `the_ticket_holds_status_dates_progress_score_and_sync`: dentro de `.mine` estão o rótulo Status, o campo Done, o campo da nota e o botão Sync, e o bloco do Sync, o pai do botão Sync, tem o `<p role="status">`;
    - `from_the_second_pass_the_status_label_says_which_time`: "Status · 2nd time";
    - `the_progress_line_says_left_all_or_no_total_yet_and_never_0_left`: 40 de 44 dá "4 episodes left"; 13 de 13 dá "All 13 episodes"; sem total dá "40 episodes, no total yet";
    - `the_last_sync_line_names_the_day_and_the_source`;
    - `sections_follow_the_order_in_settings`: as regiões aparecem na ordem salva;
    - `the_review_sits_beside_the_synopsis_and_still_saves_on_blur`;
    - `tags_and_collections_are_at_the_bottom`.
  - Atualize os testes que fixavam o que mudou de lugar: a linha "Movie · 2018 · Ari Aster" e o texto de "again". Tire a asserção de `t.work.dataFrom` de `external_ratings_show_in_their_own_format_with_via`.
  - `Settings.test.ts`: `the_work_page_tab_moves_and_hides_sections`, que salva `work_sections` e mostra "Nothing to show yet." em `parts` e `links`.
- [ ] **Step 2: Rode e veja falhar.**
- [ ] **Step 3: Implemente.** O script da página fica como está: carregar, `change`/`tell`, autosave da resenha, `unsaved`, Sync, Edit, Delete, tags e coleções. Muda só onde cada parte é desenhada. Cada seção é um `{#snippet}` da página, escolhido pela chave.
- [ ] **Step 4: Rode** `cargo test`, `npx vitest run src` e `npm run check`. Os testes de fechar a janela (`App.test.ts:560-740`) continuam verdes. Commit: `feat: the work page in its new order, with sections the person hides and moves`.

### Task 7: A seção de notas: você e o público

**Files:**
- Create: `src/lib/compare.ts` (+ `compare.test.ts`), `src/screens/work/Scores.svelte`
- Modify: `src/screens/WorkPage.svelte` (+ teste), `src/lib/strings.ts`, `src/lib/sources.ts` (crédito do MDBList), `src/screens/settings/AboutTab.test.ts`

**Interfaces:**
- Consumes: `ExternalRating.value`, `out_of` e `votes`, e `Work.popularity` (Task 1).
- Produces:
  - Em `compare.ts`:
    ```ts
    export const PUBLIC: Partial<Record<MediaType, string[]>> = { movie: ["imdb", "tmdb"], series: ["imdb", "tvmaze", "tmdb"], anime: ["myanimelist", "kitsu"], manga: ["myanimelist", "mangaupdates", "mangadex"], book: ["openlibrary"] };
    export const CRITICS = ["rotten_tomatoes", "metacritic"];
    export function publicRating(w: Pick<Work, "media_type" | "ratings">): ExternalRating | null; // the first origin of PUBLIC it has
    export const toHundred = (r: Pick<ExternalRating, "value" | "out_of">) => Math.round((r.value * 100) / r.out_of);
    export function compare(score: number, pub: ExternalRating, f: ScoreFormat): { sentence: string; gap: string | null } | null;
    export function criticsSentence(score: number | null, rt: number): string; // rt: the Rotten Tomatoes percentage
    ```
  - `compare` responde `null` com `votes` abaixo de 50. Os níveis são fixos, da versão 1:
    - **Você:** 90 ou mais, "loved it"; 80, "liked it"; 60, "thought it was fine"; 40, "did not like it"; abaixo, "hated it".
    - **O público:** 80 ou mais, "love it"; 70, "like it"; 60, "find it fine"; 40, "do not like it"; abaixo, "hate it".
    - Com diferença de até 5 pontos, ou com os dois na mesma linha da tabela: "You and most people agree." Senão: "You {você}. Most people {público}."
    - `gap` é "you gave {formatScore(|d|, f)} more", ou "less", ou "the same as yours". Em letras e estrelas, `gap` é `null`. Em `percent`, a diferença sai como em `hundred` ("you gave 13 more"), para não ler como variação relativa (emenda da revisão da Task 7).
  - `criticsSentence` (escolha 14) dá "{rt}% of critics liked it." Termina em ", like you." quando a pessoa gostou (80 ou mais, Great para cima nas faixas padrão) e em ", unlike you." quando não gostou (abaixo de 60, Bad para baixo), pelos mesmos níveis fixos de `compare`; entre os dois, ou sem nota, a frase acaba em "liked it.". O sujeito da frase são os críticos que gostaram, então o final segue só a opinião da pessoa (emenda da revisão da Task 7: o corte de 60 da crítica fazia "60% of critics liked it, like you." para quem deu 30).
  - `Scores.svelte`, com as props `{ work: Work; score: number | null }`, em que `score` é a nota viva da página:
    - o h2 `t.work.scores.title`;
    - três cartões:
      - "Your score": o `Plate` grande, mais o nome da faixa ou "No score yet";
      - "{Name} rating": `shown`, mais "{n} votes" e "via MDBList" quando houver; os votos ficam de fora quando vão para o cartão Popularity;
      - "Popularity" (escolha 13):
        - com `popularity`: "#1,284" só com `rank`, "241,530 members" (MyAnimeList) ou "142,766 follows" (MangaDex), e "via {Source}";
        - sem `popularity`, num filme ou série com nota do IMDb com votos: "61,204 votes" e "via IMDb";
        - sem nenhum dos dois, o cartão não aparece;
    - a frase e a linha "You {8.4}" · "{IMDb} {7.9}, {gap}", com uma faixa decorativa de dois pontos (`aria-hidden`);
    - sem nota: "Give it a score to see how you compare with {IMDb voters | MyAnimeList members | Open Library readers | {Name} raters}.";
    - a linha "Critics": "Rotten Tomatoes 91%", "Metacritic 74/100" (o `shown` de cada nota), "via MDBList", a `criticsSentence` quando há Rotten Tomatoes, e "Kept apart from the comparison above." só quando a comparação ou o convite aparecem acima;
    - a linha "Other ratings": as que não são nem o público nem a crítica.
    - Um bloco desenhado sobre `--panel` sem a classe `.panel` segue a regra da Task 5: o h2 dele fica em `--ink`.
  - `SOURCE_CATALOG` do MDBList ganha `credit: { text: "Ratings from MDBList.", link: "https://mdblist.com" }`.

- [ ] **Step 1: Testes primeiro.**
  - `compare.test.ts`:
    - `the_spec_examples`: 98 e 95 concordam; 100 e 85 concordam; 92 e 73 dão "You loved it. Most people like it."; 90 e 35 dão "You loved it. Most people hate it."; 67 e 85 dão "You thought it was fine. Most people love it."; 35 contra 4.1 de 5 dá "You hated it. Most people love it."; 0 e 65 dão "You hated it. Most people find it fine.";
    - `the_gap_follows_the_score_format`: 84 contra 79 dá "you gave 0.5 more" em `ten`, "you gave 5 more" em `hundred`, e `null` em `letters` e `stars`; iguais dão "the same as yours";
    - `fewer_than_50_votes_give_no_comparison`: 49 votos dão `null`; votos `null` comparam;
    - `the_public_is_imdb_for_movies_and_myanimelist_for_anime_with_fallbacks`;
    - `a_rating_out_of_5_is_compared_out_of_100`: 3.7 de 5 dá 74;
    - `the_critics_sentence_says_like_or_unlike_only_at_the_ends`: com 81, a nota 90 dá "81% of critics liked it, like you.", 40 dá "81% of critics liked it, unlike you.", e 70 ou `null` dão "81% of critics liked it."; com 60, a nota 30 dá "60% of critics liked it, unlike you." e 85 dá "60% of critics liked it, like you.".
  - `WorkPage.test.ts`:
    - `the_scores_show_yours_the_public_rating_and_the_comparison`;
    - `without_a_score_the_comparison_invites_one`;
    - `critics_sit_on_their_own_line_and_never_enter_the_comparison`: a linha Critics tem a frase da crítica;
    - `popularity_shows_the_rank_and_members`: o anime do MyAnimeList mostra "#1,284" e "241,530 members"; o mangá do MangaDex mostra "142,766 follows", sem posição;
    - `a_movie_without_popularity_shows_its_imdb_votes_there_and_not_in_the_rating_card`;
    - `a_rating_from_mdblist_says_via_mdblist`;
    - `a_live_score_moves_the_comparison`;
    - `external_ratings_show_in_their_own_format_with_via` passa a conferir os cartões e a linha Critics.
  - `AboutTab.test.ts`: `mdblist_is_credited_when_it_is_on`.
- [ ] **Step 2: Rode e veja falhar.**
- [ ] **Step 3: Implemente.**
- [ ] **Step 4: Rode** `npx vitest run src` e `npm run check`. Commit: `feat: your score beside the public rating, with the comparison and the critics apart`.

### Task 8: Ficha de fatos, onde assistir, elenco e trailer

**Files:**
- Create: `src/lib/parts/Thumb.svelte`, `src/screens/work/Facts.svelte`, `src/screens/work/Watch.svelte`, `src/screens/work/Cast.svelte`
- Modify:
  - `src/lib/work.ts` (+ teste), `src/screens/WorkPage.svelte` (+ teste), `src/lib/parts/FoundCard.svelte` (usa `Thumb`), `src/lib/parts/Icon.svelte` (`play`);
  - `src/lib/sources.ts`, `src/screens/settings/SourcesTab.svelte` (+ teste), `src/lib/strings.ts`, `README.md`.

**Interfaces:**
- Consumes: `Work.facts`, `watch`, `cast` e `trailer` (Task 1); `sectionsOf` (Task 6).
- Produces:
  - `Thumb.svelte`, com as props `{ source: string; url: string | null; children: Snippet }`. Ela pede `api.searchThumb(source, url)` quando a caixa chega à tela. O código do `IntersectionObserver` sai do `FoundCard` e vem para cá. Ela mostra `<img alt="">`, ou `children` até lá e quando falha.
  - `export function factRows(w: Work, s: Settings): { label: string; value: string }[]` em `work.ts`, nesta ordem:
    - `format`;
    - o total, com o rótulo da unidade: "Episodes", "Chapters", "Pages", "Issues", "Hours" ou "Minutes";
    - "Status", pela `release`:
      - filme: "Not out yet" ou "Released";
      - série e anime: "Not out yet", "Airing" ou "Finished airing";
      - os outros: "Not out yet", "Publishing" ou "Finished";
    - `start`, com o rótulo "Released" (filme), "Published" (mangá), "First published" (livro) ou "Premiered" (os outros);
    - `end`, com o rótulo "Finished" (mangá e livro) ou "Ended";
    - `schedule` ("Schedule"), `network` ("Network"), `studio` ("Studio"), `runtime` ("Runtime");
    - `language` ("Language"): um código de duas letras vira nome por `Intl.DisplayNames(["en"], { type: "language" })`;
    - `based_on` ("Based on"), `age_rating` ("Age rating");
    - "Original title", quando difere do título;
    - "Topics", com todos os temas, quando há mais de 3;
    - `also_known_as` ("Also known as").

    Uma data inteira (`YYYY-MM-DD`) passa por `formatDay`. Uma chave que não está em `FACT_KEYS` fica de fora.
  - `sectionsOf` passa a usar `factRows(w, s).length > 0` para `facts`. A faixa de topo mostra só os 3 primeiros temas.
  - `Watch.svelte`:
    - o h2 "Where to watch";
    - a linha "In {Brazil} · via TMDB, data from JustWatch · as of {day}";
    - os grupos "Stream", "Free", "Rent" e "Buy", só os que têm oferta;
    - cada oferta: um `Thumb` do logo, com duas letras como reserva, e o nome.
  - `Cast.svelte`: o h2 "Cast", "via {Source}", e por pessoa um `Thumb` da foto, com iniciais como reserva, o nome e "as {role}".
  - O trailer é um botão na seção `people`: "{name}", "Opens in your browser" e "via {Source}". Ele chama `api.openLink(url).catch(fail)`.
  - Um bloco desenhado sobre `--panel` sem a classe `.panel` segue a regra da Task 5: o h2 dele fica em `--ink`.
  - `export const WATCH_COUNTRIES = ["BR", "US", "PT", "GB", "CA", "AU", "IE", "DE", "FR", "ES", "IT", "NL", "MX", "AR", "CL", "CO", "JP", "KR", "IN"]` em `sources.ts`, com os nomes de `Intl.DisplayNames(["en"], { type: "region" })`.
  - Em SourcesTab, um `<select>` "Country for where to watch", com a dica "Where to watch lists what streams, rents and sells there. A work gets the new country at its next Sync."
  - No README, em "What leaves your computer from stage B on": "The address of a cast photo or a service logo goes to the Source that gave it (TMDB, TVmaze), only while that Source is on. The pictures are kept until the app opens again. A trailer opens in your browser."

- [ ] **Step 1: Testes primeiro.**
  - `work.test.ts`:
    - `fact_rows_are_labelled_by_type_and_dates_follow_the_settings`: um filme tem "Released"; um livro, "First published"; "ja" vira "Japanese"; "Episodes 44"; um jogo feito à mão com total 40, "Hours 40"; "Finished airing";
    - `topics_past_three_go_to_details`.
  - `WorkPage.test.ts`:
    - `where_to_watch_names_the_country_the_day_and_justwatch`;
    - `a_cast_photo_comes_through_rust_and_falls_back_to_initials`: `searchThumb` é chamado com `("tvmaze", url)`; quando recusa, aparecem as iniciais;
    - `the_trailer_opens_in_the_browser`: `openLink` recebe o endereço;
    - `the_band_shows_three_topics`.
  - `SourcesTab.test.ts`: `the_country_for_where_to_watch_saves_the_setting`.
- [ ] **Step 2: Rode e veja falhar.**
- [ ] **Step 3: Implemente.**
- [ ] **Step 4: Rode** `npx vitest run src` e `npm run check`. Commit: `feat: the work page shows the facts, where to watch, the cast and the trailer`.

### Task 9: A Home nova

**Files:**
- Create: `src/lib/roving.ts` (vem de `src/screens/stats/roving.ts`; ajuste os 4 imports), `src/lib/parts/PosterRow.svelte`, `src/lib/parts/NowCard.svelte`, `src/screens/Home.test.ts`
- Modify: `src/screens/Home.svelte`, `src/lib/parts/Poster.svelte`, `src/lib/home.ts` (+ teste), `src/lib/state.svelte.ts` (`openRow`), `src/lib/parts/Icon.svelte` (`right`), `src/lib/strings.ts`

**Interfaces:**
- Consumes: `numbersOf` (Task 6).
- Produces:
  - `PosterRow.svelte`, com `generics="T"` e as props `{ label: string; items: T[]; key: (item: T) => string | number; item: Snippet<[item: T, i: number, tab: 0 | -1]> }`:
    - O `<ul>` tem o nome `label`.
    - Só o item atual tem `tab = 0`. O `rove` com `byStep(1, 0)` anda pelos `[data-i]`, e o controle de capa do snippet leva `data-i={i}`.
    - As setas de rolar têm `tabindex="-1"` e `aria-hidden="true"`. Elas se escondem quando a fileira não rola, conferido ao montar, ao rolar e ao mudar o tamanho da janela, e rolam 90% da largura.
  - `Poster` ganha `tab?: 0 | -1` e `i?: number`.
  - `NowCard.svelte`, com as props `{ work: WorkCard }`:
    - atrás de tudo, a camada `.back` da página da obra, com a capa desfocada (escolha 8). Ela não se move, então `prefers-reduced-motion` não muda nada nela;
    - a capa `Cover thumb` de 54×81;
    - o título num botão com `data-work` e `title`, cortado com reticências;
    - a linha de números, a barra em `--dim` (`aria-hidden`) e a linha de baixo;
    - a terceira coluna vazia, para o +1 e o campo de página da etapa C;
    - um filme em andamento mostra "{Type}, {year}".
  - `homeRows` dá também `total: number`, o tamanho da fileira antes do corte de 20.
  - Na Home:
    - "In progress" é a grade `.cards` de `NowCard` (escolha 6);
    - as outras fileiras são `PosterRow` de `Poster`;
    - cada h2 traz a contagem em `<span class="n">`;
    - os estados vazios e "Pick one for me" ficam como hoje. New for you e Suggested ficam para a etapa D.
    - "See all" de In progress abre a Progress, como na maquete (home:272): `openRow` manda `in_progress` para a Progress, como já faz com `up_next`.
  - Textos: `t.home.of(done, amount)`: "{40} of {44 episodes}"; `t.home.left(n)`: "{4} left"; `t.home.allDone`: "All done"; `t.home.noTotal`: "No total yet".

- [ ] **Step 1: Testes primeiro.**
  - `home.test.ts`: `each_row_keeps_its_full_count`: 25 planejadas dão 20 obras e total 25.
  - `Home.test.ts`:
    - `in_progress_cards_say_how_far_and_how_much_is_left`: "40 of 44 episodes" com "4 left"; 13 de 13 dá "All done"; sem total dá "No total yet"; o total provisório dá "12 of 1,131 so far";
    - `a_long_title_is_cut_and_kept_whole_in_its_title`;
    - `a_poster_row_is_one_tab_stop_and_the_arrows_walk_it`: um só `tabindex=0`; ArrowRight, ArrowLeft, Home e End mudam o foco e o `tabindex`;
    - `the_row_arrows_are_not_in_the_tab_order`;
    - `row_titles_show_how_many_there_are`;
    - `see_all_on_in_progress_opens_progress`.
  - Os testes da Home em `App.test.ts:742-791` e os das estatísticas continuam verdes.
- [ ] **Step 2: Rode e veja falhar.**
- [ ] **Step 3: Implemente.**
- [ ] **Step 4: Rode** `npx vitest run src` e `npm run check`. Commit: `feat: Home shows what is in progress as low cards, and its rows take one Tab stop`.

### Task 10: A busca em fileiras de capas

**Files:**
- Create: `src/lib/parts/FoundPoster.svelte`, `src/lib/search.ts` (+ `search.test.ts`)
- Delete: `src/lib/parts/FoundCard.svelte`
- Modify: `src/screens/Search.svelte` (+ teste), `src/lib/parts/Poster.svelte` (`badge`), `src/lib/parts/Icon.svelte` (`here`, `live`), `src/lib/strings.ts`, `src/App.test.ts` (o teste de paginação da linha 263)
- Modify (escolha 15): `src-tauri/src/sources/order.rs` (`SearchReply`, `search_catalog`, `plan_search`), `src-tauri/src/commands.rs` (`search_sources`), `src/lib/api.ts` (`searchSources`), `src/lib/types.ts` (`SearchReply`), `docs/superpowers/specs/2026-12-05-mylarplist-v2-design.md:144`

**Interfaces:**
- Consumes: `PosterRow` e `Poster` com `tab`/`i` (Task 9); `Thumb` (Task 8).
- Produces:
  - `export function whereSent(rows: { type: MediaType; source: string; catalog: boolean }[]): string` em `search.ts`. A frase é `"{Movies and books} were searched on this computer. For {series, anime and manga}, the text was sent to {TVmaze, Kitsu and MangaDex}."` Cada metade só aparece quando tem fileira; as Sources não se repetem.
  - `FoundPoster.svelte`, com as props `{ found: Found; i: number; tab: 0 | -1 }`:
    - o botão de capa (`data-i`) com `Thumb`, e `Cover` desenhada como reserva;
    - o nome `t.found.openLabel(title, workMeta(found))`: "{title}, {Type}, {year}. Adds it as Planned and opens it.";
    - o clique adiciona como o `FoundCard` fazia, com o mesmo foco de volta quando falha;
    - o título em duas linhas e `workMeta` embaixo.
  - `Poster` ganha `badge?: boolean`. Ele mostra "✓ {Status}" no alto à esquerda (`aria-hidden`), e o nome da capa ganha " In your list: {Status}."
  - A tela, de cima para baixo:
    - o h1 `t.found.results(text)`: "Results for “{text}”";
    - `whereSent`, em texto apagado;
    - "In your list {n}" (`#in-list`), uma `PosterRow` com selos. Com mais de 20, "Show all {n}" vira a grade `.posters` de até `app.limit`;
    - uma `<section aria-labelledby>` por tipo, com o h2 `#found-<type>` (o nome do tipo) e a linha de origem: o ícone `here` ou `live`, o nome da Source, ", on this computer" para Catalog, e " · {n} results";
    - o corpo de cada tipo, conforme o estado: buscando, erro com Try again, sem Source com Open Sources, vazio numa caixa tracejada com o ícone e `t.found.nothing`, ou a `PosterRow` de `FoundPoster`;
    - no fim, "Not what you were looking for?" e o "Add by hand" (ou o formulário, pela regra de hoje).

    Antes do Enter, a tela fica como hoje.
  - A lógica de `Search.svelte` não muda: `search`, `ask`, `retry`, `gen` e as regiões sempre presentes. A única mudança é a segunda pergunta da escolha 15, abaixo.
  - **A próxima Source (escolha 15):**
    - `search_sources(media_type, text, skip: Vec<String>)`. `skip` lista as Sources já perguntadas por esse texto e esse tipo: um Catalog ou uma Source ao vivo que está em `skip` é pulado. `search_catalog` e `plan_search` ganham `skip: &[String]` no fim.
    - `SearchReply` ganha `asked: Vec<String>`: todas as Sources que essa resposta consultou, em ordem. Um Catalog que não achou nada entra, seguido da Source ao vivo que respondeu.
    - Em `asked` e em `skip`, um Catalog entra como `catalog:<id>` e uma Source ao vivo como `<id>`. O Catalog da Open Library e a Open Library ao vivo têm o mesmo id, e a busca ao vivo dela é o único caminho de livro que acha um título em português ("Cem Anos de Solidão" acha "Cien años de soledad"). Com o id puro, pular o Catalog pularia também a Source ao vivo (estudo de 2026-12-11, `.superpowers/design/2026-12-11-cross-language-search/design.md`, T3).
    - Com `skip` vazio, sem Source pronta, a resposta é o erro de hoje. Com `skip` cheio e nenhuma Source pronta sobrando, é `Ok` com `source: None`, `found` vazio e `asked` vazio, e a tela não desenha a segunda fileira.
    - Na tela, `searchSources(type, text, skip = [])`. Depois de cada primeira resposta que chegou (achando ou não), a tela pede `searchSources(type, text, reply.asked)` uma vez, com o mesmo `gen`: uma resposta de uma busca velha é jogada fora. A segunda fileira fica em "buscando" enquanto espera, com o estado próprio dela (erro com Try again, vazio ou capas), e nunca mexe na primeira.
    - `whereSent` recebe as duas fileiras de cada tipo. Um tipo pode aparecer nas duas metades: "Movies were searched on this computer. For movies, the text was sent to TMDB."
    - A spec:144 passa a dizer: a busca olha primeiro o catálogo e também a próxima fonte pronta, numa fileira própria (decisão do dono, 2026-12-11); a fonte ao vivo também é chamada para os detalhes da obra escolhida.

- [ ] **Step 1: Testes primeiro.**
  - `search.test.ts`: `where_the_text_went_in_one_sentence`. Catalog de filme e livro, com séries, anime e mangá ao vivo, dá a frase inteira acima. Só ao vivo dá só a segunda metade. Nada respondido dá "".
  - `Search.test.ts`:
    - `each_type_is_a_row_of_covers_with_its_source_and_count`;
    - `an_empty_row_says_nothing_was_found_on_its_source`;
    - `a_catalog_hit_gets_a_drawn_cover_and_a_live_one_its_picture_through_rust`;
    - `clicking_a_source_cover_adds_it_as_planned_and_opens_it`;
    - `in_your_list_comes_first_with_status_badges`;
    - `show_all_turns_in_your_list_into_a_grid`.
  - Os testes de hoje de buscando, erro (o foco vai a `#found-<type>`), sem Source, nenhum tipo servido e ordem das chamadas continuam, ajustados à marcação nova e à segunda chamada.
  - Escolha 15, em `order.rs`:
    - `a_search_passes_over_the_sources_already_asked`: com o Catalog do IMDb achando e o TMDB pronto, `skip` vazio dá o Catalog com `asked == ["catalog:imdb"]`; `skip == ["catalog:imdb"]` pergunta ao TMDB (fixture gravada) e dá `asked == ["tmdb"]`.
    - `a_catalog_that_found_nothing_is_asked_with_the_live_source`: o Catalog vazio e o TMDB respondendo dão `asked == ["catalog:imdb", "tmdb"]`.
    - `the_live_open_library_is_asked_after_its_own_catalog`: com o Catalog da Open Library achando, `skip == ["catalog:openlibrary"]` pergunta à Open Library ao vivo (fixture gravada).
    - `with_no_source_left_the_next_search_is_empty_not_an_error`.
  - Escolha 15, em `Search.test.ts`:
    - `each_type_asks_the_next_ready_source_once_and_shows_its_own_row`: a segunda chamada recebe `skip` igual ao `asked` da primeira, e o tipo mostra duas fileiras, cada uma com a linha de origem dela.
    - `a_failed_first_source_asks_no_second`.
    - `a_slow_or_failing_second_source_leaves_the_first_row_as_it_is`.
    - `a_second_reply_from_an_old_search_is_dropped`.
  - Em `search.test.ts`: `where_the_text_went_in_one_sentence` ganha o caso de um tipo nas duas metades.
- [ ] **Step 2: Rode e veja falhar.**
- [ ] **Step 3: Implemente.**
- [ ] **Step 4: Rode** `cargo test`, `npx vitest run src` e `npm run check`. Commit: `feat: search results are rows of covers that say where the text went, and each type also asks the next ready Source`.

### Task 11: Bookmark e Add to list nas capas, com Undo

**Files:**
- Create: `src/lib/parts/PosterActions.svelte`, `src/lib/parts/StatusMenu.svelte` (+ `StatusMenu.test.ts`)
- Modify: `src/lib/state.svelte.ts` (+ teste), `src/App.svelte` (+ teste), `src/screens/Search.svelte` (+ teste), `src/lib/parts/FoundPoster.svelte`, `src/lib/parts/Icon.svelte` (`bookmark`), `src/lib/strings.ts`

**Interfaces:**
- Consumes: `FoundPoster` e a `PosterRow` da busca (Task 10).
- Produces:
  - Aviso com Undo:
    - `type Toast = { kind: "error" | "notice"; text: string; undo?: () => unknown }` e `notify(text: string, undo?: () => unknown)`. Um aviso com `undo` substitui um erro que esteja aberto; sem `undo`, ele continua sem cobrir erro;
    - `open()` e `back()` largam o aviso que tem `undo`;
    - no App, o aviso dura 6 s, ou 8 s com `undo`. O tempo para enquanto o ponteiro está sobre o aviso ou o foco está dentro dele, e recomeça ao sair. O botão "Undo" roda `undo` e fecha o aviso;
    - o texto do aviso com Undo termina em "Undo is at the bottom of the window." só para leitor de tela (`.sr`).
  - `StatusMenu.svelte`, com as props `{ label: string; header: string; type: MediaType; current: Status | null; onpick: (s: Status) => void; onclose: () => void }`:
    - `role="menu"`, com itens `menuitemradio` por `statusName` e o atual marcado;
    - abre com o foco no item marcado, ou em Planned;
    - Up, Down, Home e End andam; Escape e Tab fecham e devolvem o foco ao botão.
  - `PosterActions.svelte`, com as props `{ title: string; type: MediaType; tab: 0 | -1; status: Status | null; onbookmark: () => unknown; onstatus: (s: Status) => unknown }`. Os botões redondos aparecem ao passar o mouse e com o foco dentro, e levam o `tab` da capa:
    - Bookmark, só com `status` nulo: o nome "Bookmark {t}: add it as Planned" e a dica "Bookmark: add as Planned";
    - o botão do menu (`data-act="status"`, `aria-haspopup="menu"`): "Add {t} to your list" com a dica "Add to list", ou "Change the status of {t}" com a dica "Change status";
    - o menu tem o nome "Add as {t}" ou "Status of {t}", e o cabeçalho "Add as" ou "Change status".
  - Em `Search.svelte`, `added = $state<Record<string, number>>({})`, com a chave `${source}/${code}`. Uma `FoundPoster` cuja obra já entrou se mostra como obra da lista: selo, "Change status", e a capa abre a página.
    - Só uma obra nova põe a chave em `added`; uma que já existia fica de fora. `bookmark`, `addAs` e `changeStatus` chamam `refreshWorks()`. A `FoundPoster` de uma chave em `added` lê a situação em `app.works.find((w) => w.id === added[key])`. A fileira "In your list" deixa de fora os ids que estão em `added` enquanto a busca é a mesma.
    - `bookmark(found)`: `addFromSource`.
      - Se já existia, `notify(t.found.already(title))`, sem Undo.
      - Senão, `notify("Bookmarked: {t} is in Planned.", undo)`, e o foco vai ao `[data-act=status]` da mesma capa. Com `missed`, o aviso é `t.found.missed(..)`, com o mesmo Undo.
      - Se `addFromSource` falha, `fail(error)`, e o foco volta ao Bookmark da capa.
    - `addAs(found, status)`: `addFromSource`.
      - Se já existia, `notify(t.found.already(title))`, sem `setStatus` e sem Undo.
      - Senão, `inOrder(setStatus)` quando não é Planned, e `notify("{t} added as {Status}.", undo)`. Com `missed`, o aviso é `t.found.missed(..)`, com o mesmo Undo.
      - Se `addFromSource` falha, `fail(error)`, e o foco volta ao botão do menu (`[data-act=status]`) da capa.
    - `changeStatus(work, status)`: `inOrder(setStatus)`, e `notify("{t}: {Status}.")` sem Undo.
    - O `undo` faz `inOrder(deleteWork(id))`, tira a chave de `added`, chama `refreshWorks` e `dropWork(id)`, diz "Undone." e devolve o foco ao Bookmark da capa.
  - As capas de "In your list" ganham `PosterActions` com a situação da obra.

- [ ] **Step 1: Testes primeiro.**
  - `StatusMenu.test.ts`:
    - `the_menu_opens_on_the_checked_status_and_the_arrows_walk_it`;
    - `escape_and_tab_close_it_and_return_focus`.
  - `Search.test.ts`:
    - `bookmark_adds_as_planned_with_undo_and_focus_goes_to_change_status`;
    - `undo_deletes_only_the_work_just_added_and_focus_returns_to_bookmark`;
    - `add_to_list_sets_the_chosen_status_after_adding`;
    - `a_work_that_was_already_there_says_so_with_no_undo`: com Bookmark e com "Add as", `addFromSource` responde `existing`; o aviso é `t.found.already(title)`, sem Undo, e nem `setStatus` nem `deleteWork` são chamados;
    - `a_bookmarked_work_shows_once_with_its_status`: depois do Bookmark e do `refreshWorks`, a obra aparece só na fileira da Source, com o selo de Planned, e não em "In your list";
    - `a_failed_bookmark_says_why_and_keeps_the_focus_on_the_cover`;
    - `a_source_that_did_not_answer_is_named_and_undo_still_works`;
    - `change_status_of_a_work_in_the_list_has_no_undo`;
    - `the_actions_follow_the_row_focus`.
  - `state.test.ts`:
    - `an_undo_is_dropped_when_the_person_goes_elsewhere`: com `go` e com `back`;
    - `an_undo_notice_replaces_an_open_error`.
  - `App.test.ts`:
    - `an_undo_notice_stays_eight_seconds_and_its_button_runs_it`;
    - `an_undo_notice_waits_while_it_has_the_focus_or_the_pointer`.
- [ ] **Step 2: Rode e veja falhar.**
- [ ] **Step 3: Implemente.**
- [ ] **Step 4: Rode** `cargo test`, `npx vitest run src`, `npm run check`, `npx tauri build --no-bundle` e `node scripts/smoke.mjs`. Commit: `feat: Bookmark and Add to list on search covers, with Undo`.
