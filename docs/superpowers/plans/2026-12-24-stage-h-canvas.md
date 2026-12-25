# Etapa H: o Canvas

**Goal:** uma página do menu, ao lado de Home, Discover e Progress, onde a pessoa organiza as ideias como quiser: anota, desenha, cola adesivos, traz obras da lista, liga umas às outras com setas e junta em grupos.

**Architecture:** a folha é a mesma das Notes (`Board.svelte` e `board.ts`), agora com um modo `free`: sem bordas, com zoom e com as peças novas. `NoteEditor.svelte` continua a cuidar de salvar. `src-tauri/src/canvas.rs` guarda as folhas; a migração 018 cria `canvas` e `canvas_work`.

**Dependência nova:** nenhuma. Nenhum pedido novo sai para a internet.

**Spec:** [2026-12-05-mylarplist-v2-design.md](../specs/2026-12-05-mylarplist-v2-design.md), linha H de "Construção". O desenho foi mostrado numa maquete e aprovado pela pessoa em 2026-12-24.

## O que entra

- **Várias folhas, cada uma com um nome.** A página abre nos cartões de todas elas (o nome, as primeiras capas e quantas obras), a última usada primeiro (você, 2026-12-24, depois de ver a primeira versão). Cada folha abre onde a pessoa parou. Criar fica nos cartões e no menu do nome; renomear, trocar e apagar, no menu do nome. Apagar tem Undo.
- **Folha sem bordas:** arrastar o fundo anda, a roda do mouse aproxima, e um botão mostra tudo.
- **Obras da lista,** com capa, título e nota sempre atuais. Dois cliques, ou Enter, abrem a página da obra; Back volta à folha no mesmo lugar.
- **Setas e linhas presas:** a que começa ou termina sobre uma peça acompanha essa peça, e pode ter um texto no meio.
- **Grupos:** uma área com nome. Arrastar o grupo leva o que está dentro dele.
- **Adesivos** desenhados para o app, nas cores do tema.
- **O que as Notes já têm:** texto, post-it, caneta, marca-texto, formas, borracha, fotos, desfazer e refazer.
- **Tudo salvo sozinho,** dentro das cópias de segurança.

## Decisões deste plano

- **O corpo da folha é JSON, como o das Notes.** `canvas_work` diz quais obras estão nela, com chave estrangeira: o SQLite dá o número de uma obra apagada à próxima, e só essa tabela impede que uma obra nova apareça no lugar da antiga.
- **Uma obra apagada deixa o título na folha,** apagado e sem nota, com as setas dela. O que a pessoa pensou continua legível.
- **Uma obra de um tipo desligado** também mostra só o título, e volta quando o tipo volta.
- **As pontas das setas são refeitas a cada mudança** por uma função só (`tied`), então desenhar, apagar com a borracha e mostrar tudo não precisam saber que elas são presas. Apagar uma peça apaga as setas presas nela; Undo traz tudo.
- **Uma ferramenta de seta, não duas:** a mesma seta fica presa sobre uma peça e solta no vazio.
- **Ligar duas obras na folha não mexe nas "Related Works"** **(aprovado)**.
- **O grupo é geométrico:** pertence a ele o que tem o centro dentro dele na hora de arrastar. Nada a manter em dia.
- **O lugar e o zoom de cada folha ficam só na memória do programa.** Ao abrir de novo, a folha mostra tudo.
- **As Notes não mudam:** nem ferramentas novas, nem zoom.

## Fica de fora

- Exportar a folha como imagem, modelos prontos e uma folha dentro de outra **(aprovado)**.
- Selecionar várias peças de uma vez: o grupo faz isso.
- Mandar uma obra para uma folha a partir da página dela.

## Verificação

- Rust: criar, abrir, salvar, renomear, apagar e desfazer; obra apagada; fotos na limpeza e na cópia; restaurar uma cópia antiga e uma nova; o menu salvo antes ganha a página depois de Progress.
- Telas: cada peça e cada gesto, teclado, zoom, falha ao salvar, fechar a janela, Back.
- O percurso automático no programa de verdade, e imagens em 1280 e 480, claro, escuro e alto contraste.
