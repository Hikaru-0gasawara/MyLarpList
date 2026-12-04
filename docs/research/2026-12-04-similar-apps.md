# Apps parecidos: o que copiar e o que evitar

Levantamento de 2026-12-04. As tabelas vêm do código dos cinco projetos (rotas, modelos de dados, telas e configurações), não dos READMEs. Nenhum app foi executado. O código serviu só para listar funções: Yamtrack e Floppy são AGPL-3.0, Ryot e Watcharr são GPL-3.0, e nada deles deve ser copiado para cá.

Versões lidas: Yamtrack `437a932`, Floppy `7a525c7`, Ryot `7231a02`, Watcharr `bd33700`, MediaTracker `22aedac`.

## Funções, uma a uma

Legenda: ✅ tem · 🟡 parcial · — não encontrei. A última coluna é a proposta para o MyLarpList: **v1** (primeira versão), depois, ou não.

### Biblioteca

| Função | Yamtrack | Floppy | Ryot | Watcharr | MediaTracker | Nós |
|---|---|---|---|---|---|---|
| Filme, série, anime | ✅ | ✅ | ✅ | ✅ | 🟡 anime como série | v1 |
| Mangá | ✅ | ✅ | ✅ | — | — | v1 |
| Livro | ✅ | ✅ | ✅ | — | ✅ | v1 |
| Jogo | ✅ | ✅ | ✅ | ✅ | ✅ | depois |
| Quadrinho | ✅ | ✅ | ✅ | — | — | depois |
| Música | — | ✅ | ✅ | — | — | depois |
| Podcast, audiolivro, jogo de tabuleiro | 🟡 | 🟡 | 🟡 | — | 🟡 | não |
| Cadastro manual | ✅ | ✅ | ✅ | — | — | v1 |
| Ver em grade ou tabela | ✅ | ✅ com colunas escolhidas | ✅ | só grade | só grade | v1 |
| Filtro por gênero | — | ✅ | ✅ | — | — só mostra | v1 |
| Filtro por tema | — | 🟡 tags | — | 🟡 tags | — | v1 |
| Etiquetas próprias | — | ✅ | 🟡 coleções | ✅ | — | depois |
| Listas próprias | ✅ | ✅ | ✅ | 🟡 via etiqueta | ✅ | depois |
| Listas automáticas por regra | — | ✅ | 🟡 filtros salvos (pago) | — | — | depois |
| Tier list | — | ✅ com imagem | — | — | — | depois |
| Coleção física (o que você possui) | — | ✅ | 🟡 | — | — | não |
| Páginas de pessoas e estúdios | — | ✅ | ✅ | 🟡 pessoas | — | depois |

### Acompanhamento

| Função | Yamtrack | Floppy | Ryot | Watcharr | MediaTracker | Nós |
|---|---|---|---|---|---|---|
| Planejado, em andamento, concluído | ✅ | ✅ | ✅ planejado é coleção | ✅ | 🟡 lista de desejos | v1 |
| Pausado | ✅ | ✅ | ✅ | ✅ | — | não, por decisão sua |
| Abandonado | ✅ | ✅ | ✅ | ✅ | — | v1 |
| Botão "+1" na tela inicial | ✅ | ✅ | ✅ | — | ✅ | v1 |
| Datas de início e fim | ✅ | ✅ | ✅ | 🟡 | ✅ | v1 |
| Repetições (rever, reler) | ✅ | ✅ | ✅ | ✅ | ✅ | v1 |
| Data rápida: hoje, estreia ou sem data | ✅ | ✅ | 🟡 | — | ✅ "não lembro" | v1 |
| Diário do que você fez | ✅ | ✅ | ✅ | ✅ por obra | ✅ | v1 |
| Concluir a série marca os episódios | ✅ | ✅ | ✅ | ✅ opcional | ✅ | v1 |
| Esconder episódios não vistos (spoiler) | ✅ | ✅ | — | ✅ | ✅ | v1 |
| Sorteio do que ver | — | — | 🟡 ordem aleatória | — | — | v1 |

### Nota e resenha

| Função | Yamtrack | Floppy | Ryot | Watcharr | MediaTracker | Nós |
|---|---|---|---|---|---|---|
| Nota na obra | ✅ | ✅ | ✅ | ✅ | ✅ | v1 |
| Nota na temporada | ✅ | ✅ | ✅ | ✅ | ✅ | v1 |
| Nota no episódio | 🟡 há campo no banco, o formulário não mostra | ✅ | ✅ | ✅ inteira | ✅ | v1 |
| Nota no volume de mangá | — | 🟡 quadrinho | ✅ | — | — | v1 |
| Formatos | só 0 a 10 | 10, 5, nenhuma, ou critérios próprios com pesos | 10, 5, 100, carinhas | 10, 5, 100, joinha; passo de 1, 0,5 ou 0,1 | 5 estrelas | v1: 0 a 10, 0 a 100, %, letras, 5 estrelas |
| Nota em letras (A+, B-) | — | — | — | — | — | **v1** |
| Resenha em texto | ✅ | ✅ | ✅ | ✅ só na obra | ✅ | v1 |
| Nome para a faixa da nota | — | 🟡 só na grade | — | ✅ "Very Good (8)" | — | v1, editável |
| Grade de episódios com cores | — | ✅ com notas do IMDb ou Trakt | — | — | — | v1 |
| Grade com as **suas** notas | — | — | — | — | — | **v1** |

### Página da obra

| Função | Yamtrack | Floppy | Ryot | Watcharr | MediaTracker | Nós |
|---|---|---|---|---|---|---|
| Capa, ano, sinopse, gêneros | ✅ | ✅ | ✅ | ✅ | ✅ | v1 |
| IMDb, Rotten Tomatoes, Metacritic | — | ✅ | — | — | — | v1 |
| Elenco | ✅ | ✅ | ✅ | ✅ | — | v1, resumido |
| Trailer | — | ✅ | ✅ | ✅ | — | v1, como link |
| Onde assistir | ✅ por país | ✅ por país | — | ✅ por país | ✅ | v1 |
| Obras relacionadas e parecidas | ✅ | ✅ | ✅ | ✅ | — | v1 |
| Trocar a capa | — | ✅ | ✅ manual | — | — | depois |
| Ordem das seções configurável | — | ✅ | — | — | — | v1, simples |

### Sugestões

| Função | Yamtrack | Floppy | Ryot | Watcharr | MediaTracker | Nós |
|---|---|---|---|---|---|---|
| Parecidas com a obra aberta | ✅ | ✅ | ✅ | ✅ | — | v1 |
| Pelo seu gosto | — | ✅ gênero, tag e pessoas, com peso negativo | 🟡 pago; parte de 10 itens sorteados da sua biblioteca, sem olhar a nota | — | — | v1 |
| Explicar por que sugeriu | — | 🟡 por fileira | — | — | — | **v1** |
| Avisar que você deu nota baixa ao tema | — | — | — | — | — | **v1** |
| "Não tenho interesse" | — | ✅ | — | — | — | v1 |
| Em alta no mundo | — | ✅ | ✅ | ✅ | — | depois |

### Estatísticas, calendário e avisos

| Função | Yamtrack | Floppy | Ryot | Watcharr | MediaTracker | Nós |
|---|---|---|---|---|---|---|
| Totais, média e distribuição de notas | ✅ | ✅ | ✅ | 🟡 totais | 🟡 totais | v1 |
| Mapa de atividade por dia e sequência | ✅ | ✅ | ✅ | — | — | v1 |
| Comparar com o período anterior | — | ✅ | 🟡 | — | — | v1 |
| Horário em que se vê ou lê | — | ✅ | ✅ | — | — | v1 |
| Destaques com capa (primeira, última, maior nota) | — | ✅ | — | — | — | v1 |
| Pessoas e estúdios mais vistos | — | ✅ | — | — | — | v1, só criadores |
| Baixar ou compartilhar como imagem | — | — | ✅ | — | — | não entra |
| Diferença entre a sua nota e a do público | — | — | — | — | — | v1 |
| Mesma história em dois formatos, lado a lado | — | — | — | — | — | v1 |
| Nota de cada temporada ao longo da série | — | — | — | — | — | v1 |
| Calendário de estreias | ✅ | ✅ | ✅ | — | ✅ | depois |
| Aviso de temporada ou episódio novo | ✅ | ✅ | ✅ | — | ✅ | v1, na tela inicial |

### Personalização

| Função | Yamtrack | Floppy | Ryot | Watcharr | MediaTracker | Nós |
|---|---|---|---|---|---|---|
| Claro e escuro | — só escuro | ✅ | ✅ | ✅ | ✅ | v1 |
| Temas prontos | — | ✅ 10 além de claro e escuro | — | — | — | v1, poucos |
| Cores próprias | — | ✅ 7 cores, cantos, desfoque, opacidade | — | — | — | v1 |
| Trocar a fonte do app | — | — só a do logotipo | — | — | — | **v1** |
| Esconder tipos de mídia | ✅ | ✅ | ✅ | — | — | v1 |
| Escolher as fileiras da tela inicial | — | ✅ | ✅ | — | — | v1 |
| Formato de data | ✅ | ✅ | — pedido aberto | — | 🟡 por idioma | v1 |
| Idiomas da interface | 2 | 6 | 1 | 1 | 28 | v1: inglês, pronto para outros |

### Dados e conexões

| Função | Yamtrack | Floppy | Ryot | Watcharr | MediaTracker | Nós |
|---|---|---|---|---|---|---|
| Importar de outros serviços | 10 ou mais | 30 ou mais | 16 ou mais | vários | Trakt e Goodreads | depois |
| Exportar | CSV | CSV | JSON | ✅ | — | v1 |
| Cópia de segurança automática | — | ✅ | 🟡 manual, pelo banco | — | — | v1 |
| Capas guardadas no disco | — pedido aberto | ✅ | — | ✅ | ✅ | v1 |
| Plex, Jellyfin, Emby, Kodi | ✅ | ✅ | ✅ | 🟡 | 🟡 | não |
| Contas, perfil público, seguidores | ✅ | ✅ | ✅ | ✅ | ✅ | não |

## Cada um em uma frase

- **Yamtrack:** o mais limpo. Tela inicial só com o que está em andamento e "+1" em cada capa. Falta tema claro, escala de nota e episódio com nota.
- **Floppy:** o mais completo e o mais próximo da sua ideia, com perfil de gosto, grade de episódios, temas e layout. O preço é o excesso: 18 entradas no menu lateral e queixas de memória e de versões quebradas.
- **Ryot:** amplo e com o modelo de resenha mais flexível, incluindo volume de mangá. Mistura treino físico, cobra pela recomendação e não usa a nota para recomendar.
- **Watcharr:** o mais simples de usar. Passar o mouse na capa já mostra sinopse, nota e status. Não tem livro nem mangá.
- **MediaTracker:** parado desde fevereiro de 2025. Tem a melhor tradução (28 idiomas) e nota com resenha nos três níveis.

## O que nenhum dos cinco tem

1. Aviso de que você já deu nota baixa a um tema, junto da sugestão.
2. Motivo claro em cada sugestão ("porque você deu 9,2 a Berserk").
3. Nota em letras.
4. Grade de episódios com as suas notas.
5. Troca da fonte do app.
6. Um programa comum de Windows, sem servidor.
7. Estatística que compara você com o público, o livro com o filme e uma temporada com a outra.

## O que os usuários pedem ou criticam

| Reclamação ou pedido | Onde | Resposta no MyLarpList |
|---|---|---|
| Nota e anotação por episódio | [Yamtrack, +27](https://github.com/FuzzyGrim/Yamtrack/issues/570) | Nota e resenha em cada nível |
| Guardar capas e dados no disco | [Yamtrack, +16](https://github.com/FuzzyGrim/Yamtrack/issues/241) | Capa e ficha ficam salvas ao adicionar |
| Série concluída não avisa quando sai temporada nova | [Yamtrack, +17](https://github.com/FuzzyGrim/Yamtrack/issues/833) | Aviso na tela inicial |
| Progresso de mangá em porcentagem fica errado | [Ryot](https://github.com/IgnisDa/ryot/issues/609) | Progresso em capítulos |
| Memória alta | [Floppy](https://github.com/dannyvfilms/Floppy/issues/534) | Sem servidor |
| Lentidão | [Ryot](https://github.com/IgnisDa/ryot/issues/1511) | Dados locais |
| Poder desligar a descoberta | Pedido do Floppy | Opção nas configurações |
| Limite na versão grátis e preço dobrado | [Trakt](https://alternativeto.net/news/2025/2/trakt-tv-has-set-stricter-limits-for-free-users-and-raised-vip-subscription-prices-by-100-) | Sem conta e sem limite |

## O que não consegui verificar

- IMDb e Simkl bloquearam a leitura. A demonstração do Ryot estava fora do ar.
- Não encontrei discussões do Reddit sobre esses apps. As críticas vêm dos pedidos no GitHub.
- Ler o código mostra que a função existe, não se ela funciona bem.

## Fontes de dados testadas

| Fonte | Para quê | Situação em 2026-12-04 |
|---|---|---|
| TMDB | filme e série | responde; exige chave grátis; guardar dados por no máximo 6 meses sem atualizar |
| OMDb | IMDb, Rotten Tomatoes e Metacritic | responde; exige chave grátis; 1.000 consultas por dia |
| [Arquivos oficiais do IMDb](https://data.imdb.com/non-commercial-datasets) | nota do IMDb por episódio | grátis para uso pessoal, com cópia local permitida; 9 MB de notas + 56 MB de episódios |
| AniList | anime e mangá | responde sem chave; 30 consultas por minuto |
| MyAnimeList (API oficial) | nota do MyAnimeList | exige chave grátis |
| Jikan | alternativa sem chave ao MyAnimeList | não respondeu em 5 tentativas |
| Open Library | livro | responde sem chave; de 3 a 18 segundos, e uma tentativa falhou |
| Google Books | livro | exige chave grátis; sem chave a cota estava esgotada |
