# Etapa F: os Catalogs do VNDB e do Podcast Index

**Goal:** quando a pessoa pede, o app baixa a cópia do VNDB (visual novels) e a do Podcast Index (podcasts), e a busca desses dois tipos também roda na máquina. É o que faltava da etapa F: os sete tipos novos e as Sources ao vivo deles foram adiantados em 2026-12-22.

**Architecture:** a mesma da [etapa B3](2026-12-07-stage-b3-catalogs.md), com três peças novas em `src-tauri/src/catalog/`:
- `tar.rs`: lê um tar arquivo por arquivo, sem extrair nada para o disco;
- `vndb.rs`: lê as tabelas do banco do VNDB enquanto descompacta;
- `podcastindex.rs`: descompacta o banco SQLite do Podcast Index ao lado do Catalog, lê e apaga.

**Dependência nova:** `zstd` 0.14.5 (com `zstd-safe` 8.4.0, `zstd-sys` 2.2.0 e `jobserver`), porque o VNDB só publica em zstd. Não usar versão mais antiga: a 0.14.5 traz a correção do CVE-2026-124851. O tar é lido por código próprio, sem pacote novo.

**Spec:** [2026-12-05-mylarplist-v2-design.md](../specs/2026-12-05-mylarplist-v2-design.md), "Catálogos baixados".

## Termos

- **VNDB**, em `https://vndb.org/d14`: ODbL 1.0 com DbCL 1.0, livre para uso não comercial, com crédito. O crédito está em Settings, Data.
- **Podcast Index**, termos v2.0 de 2026-10-04: permitem baixar, guardar e redistribuir a cópia pública. Não pedem crédito, e o app dá mesmo assim.

## Formatos lidos

Nenhum dos dois arquivos foi baixado: os formatos vêm das páginas oficiais e do código aberto dos dois projetos. Os exemplos dos testes são inventados.

- **VNDB**, `https://dl.vndb.org/dump/vndb-db-latest.tar.zst`, 196 MB, renovado todo dia:
  - Cada tabela é um arquivo `db/<nome>`, no texto do `COPY` do PostgreSQL. Os nomes das colunas estão em `db/<nome>.header`, que vem **depois** dos dados. Por isso o arquivo é lido duas vezes: primeiro os nomes, depois as linhas.
  - Tabelas lidas: `extlinks`, `producers`, `releases`, `releases_extlinks`, `releases_producers`, `releases_vn`, `vn` e `vn_titles`. As que falam de pessoas (votos, listas, etiquetas) nunca são lidas.
- **Podcast Index**, `https://public.podcastindex.org/podcastindex_feeds.db.tgz`, 1,86 GB, renovado toda semana:
  - Dentro há um banco SQLite de cerca de 5,2 GB, com uma tabela, `podcasts`. Um número que falta vem como texto vazio.
  - O banco vem de fora: é aberto só para leitura, sem confiar em nada que esteja escrito nele, e só serve se `podcasts` for uma tabela de verdade.

## Decisões deste plano

- **As regras do VNDB são as da Source ao vivo** **(minha)**: título oficial em inglês ou o principal em letras latinas; ano do primeiro lançamento oficial que não é demonstração; obra adulta quando tem lançamento erótico e nenhum completo limpo; código da Steam só do lançamento de um único romance.
- **O Catalog do VNDB é só uma parte dos jogos** **(minha)**: a tela diz "visual novels", ele não dá lista de mais conhecidos, e a importação não o usa, porque outro jogo pode ter o nome de um romance.
- **Um podcast que a Apple conhece vem sem total e sem gêneros** **(minha)**: a Apple dá os dois melhores, e o que o Catalog traz ficaria no lugar. O ano nunca vem, porque muitos feeds só guardam os episódios mais novos.
- **Dois podcasts com o mesmo número na Apple são um só** **(minha)**: fica o mais conhecido.
- **O que falta num Catalog é pedido primeiro à Source dele** **(minha)**: a Steam vem antes do VNDB na ordem dos jogos, mas só conhece a edição dela, que pode nem ter saído. Isso vale também para a Open Library.
- **Uma Source que pede calma não é mais perguntada na conferência ao abrir** **(minha)**, nem para completar obras de outra Source. O que ela daria fica para outro dia.
- **Podcast não é marcado como adulto** **(minha)**: o `explicit` de um podcast fala de palavrão, e marcar esconderia muitos.
- **O endereço do feed e o nome do dono não são guardados.** Na importação, um podcast com feed continua sendo reconhecido só pelo endereço dele, na Apple.
- **As capas vêm numa chamada por busca** **(minha)**: o VNDB e a Apple aceitam poucas chamadas, e uma por capa travaria a tela.
- **As outras Sources marcadas para a etapa F** (SteamGridDB, Deezer, Discogs, Steam Web API, fanart.tv e Audnexus) não têm uso no app, e o cartão delas agora diz "Not planned".

## Não verificado

- A montagem do VNDB foi medida só com linhas inventadas, na quantidade estimada do arquivo de verdade (62 mil romances, 135 mil edições e 250 mil links): cerca de 1 s depois da leitura.
- Os dois arquivos de verdade: a primeira construção real vai medir o tempo, o tamanho do Catalog pronto e o espaço usado, que aqui são estimativas.
