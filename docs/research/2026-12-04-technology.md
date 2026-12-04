# Tecnologia: o que as referências usam e o que escolher

Levantamento de 2026-12-04, a partir dos arquivos de dependências de cada projeto e das páginas oficiais das ferramentas.

## O que cada referência usa

| App | Servidor | Tela | Banco | O que precisa rodar |
|---|---|---|---|---|
| Yamtrack | Python (Django) | páginas do próprio Django | SQLite ou PostgreSQL | Docker + Redis |
| Floppy | Python (Django, nasceu do Yamtrack) | páginas do próprio Django | SQLite ou PostgreSQL | Docker |
| NeoDB | Python (Django) | páginas do próprio Django | PostgreSQL | Docker |
| MediaTracker | TypeScript (Express) | React | SQLite ou PostgreSQL | Node ou Docker |
| Watcharr | Go | Svelte | SQLite | Docker |
| Ryot | **Rust** (axum + GraphQL) | React, com cerca de 50 bibliotecas | PostgreSQL | Docker + PostgreSQL |

## O que isso ensina

- **Todos são servidores.** Contas, sessão, fila de tarefas e banco separado existem porque várias pessoas acessam pela rede. Um programa local de uma pessoa não precisa de nada disso.
- **Python pesa na memória.** O Floppy foi relatado com [cerca de 1 GB parado](https://github.com/dannyvfilms/Floppy/issues/534), depois cerca de 600 MB.
- **Rust sozinho não garante rapidez.** O Ryot é em Rust e mesmo assim recebeu relatos de [lentidão](https://github.com/IgnisDa/ryot/issues/1511) e [resposta demorada](https://github.com/IgnisDa/ryot/issues/579), já encerrados. Nele, cada clique passa por rede, GraphQL e PostgreSQL.
- **O Watcharr é o mais enxuto.** Svelte com duas bibliotecas na tela e SQLite em arquivo.

## Opções para um programa de Windows

| Opção | A favor | Contra |
|---|---|---|
| **Tauri 2 + Rust + Svelte** | lógica em Rust; tela em CSS, ideal para trocar fonte, cor e layout; mesmo código serve para celular | duas linguagens |
| Electron | só uma linguagem | leva um navegador inteiro junto; não gera app de celular; sem Rust |
| Dioxus | tudo em Rust | também desenha a tela com navegador embutido, então não ganha velocidade; ecossistema menor |
| Slint, Iced, egui | Rust do começo ao fim, sem navegador | trocar fonte, cor e layout dá bem mais trabalho sem CSS |

**Escolha:** Tauri 2, com Rust para dados, busca, notas e sugestões; Svelte para a tela; SQLite em um arquivo local.

## Limites conhecidos

- A versão de iPhone [só pode ser gerada em um Mac](https://v2.tauri.app/start/prerequisites/). A de Android pode ser gerada no Windows.
- Não medi velocidade nem memória de nenhuma opção. A escolha se apoia na arquitetura e nos relatos acima.
