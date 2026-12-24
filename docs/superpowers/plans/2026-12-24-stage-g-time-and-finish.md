# Etapa G: o tempo gasto, o acabamento, o logo e as animações

**Goal:** as estatísticas ficam completas com o tempo gasto, medido ou estimado; as promessas pequenas que o desenho fazia e a tela ainda não cumpria são cumpridas; o app ganha o logo dele; e cada tela passa por uma última revisão de acabamento e de movimento.

**Architecture:** nada novo de fora. `src-tauri/src/spent.rs` faz a conta do tempo de cada passada, e `src/lib/spent.ts` a escreve. A migração 016 cria `pass.minutes` (o tempo que a pessoa digitou) e `work_link` (duas obras que a pessoa ligou).

**Dependência nova:** nenhuma. Nenhum pedido novo sai para a internet.

**Spec:** [2026-12-05-mylarplist-v2-design.md](../specs/2026-12-05-mylarplist-v2-design.md), "Tempo gasto", "Progress", "Ajustes" e "Home, Journal e Statistics".

## O que entra

- **Tempo gasto.** Vale o que a pessoa digitou; sem isso, a duração que a Source dá; sem isso, uma estimativa. Aparece na página da obra e, nas Statistics, no bloco "Time spent": o conhecido e o estimado separados, por tipo e por Topic.
- **Blocos novos nas Statistics:** você e o público, nota de cada temporada, e a mesma história em dois formatos (duas obras ligadas, de tipos diferentes).
- **Quanto falta, em tempo,** na página Progress, que agora pode ser ordenada pelo menor tempo.
- **"Caught up"** para o que ainda sai e já foi todo visto, no lugar de "0 left" ou "All done".
- **Related works:** a pessoa liga duas obras da lista, e o elo aparece nas duas páginas.
- **"Log a play today"** num jogo de tabuleiro já jogado.
- **Ajustes:** o formato das durações, os quatro números das estimativas e esconder o nome dos episódios não vistos.
- **Logo:** uma máscara de teatro com um olho de "play" e um olho sorrindo, nos ícones do programa, no menu, em About e no README.
- **Acabamento:** alto contraste do Windows, um vermelho de aviso em cada tema, foco que nunca se perde ao fechar uma janela, e movimento curto onde ele explica o que mudou.

## Decisões deste plano

- **O tempo digitado é por passada** **(minha, do desenho)**. O campo só aparece quando a passada acabou, e aceita "45", "45 min" ou "1h 30m".
- **Um jogo não tem esse campo** **(minha)**: as horas dele já são digitadas no lugar do progresso.
- **A frase que abre as Statistics conta só o tempo conhecido** **(minha)**. O bloco "Time spent" mostra também o estimado, sempre com "about", e na barra ele aparece listrado.
- **Um podcast não tem tempo estimado do que falta** **(minha)**: um episódio pode ter cinco minutos ou cinco horas. Se o feed diz a duração, ela é usada.
- **A duração de um episódio é a duração comum da série** **(minha)**, e não a de cada episódio, que nenhuma Source sem chave dá para todos.
- **Um nome que duas obras têm não é adivinhado** ao ligar: a pessoa escolhe na lista, que diz o tipo e o ano.
- **O nome de um episódio já visto uma vez continua à vista** quando a pessoa recomeça **(minha)**.
- **Esconder nomes fica em "Work page"** **(minha)**, porque é o único ajuste da parte "Library" que existe.
- **O movimento segue o Windows.** Com "Animation effects" desligado nos ajustes do Windows, o app não anima nada. O que começa pelo teclado nunca é animado.

## Fica de fora

- O título original em japonês ou romaji, e esconder a sinopse de temporadas não vistas.
- Limpar as capas que nenhuma obra usa: apaga arquivos, e merece uma decisão própria.
- Uma nota para a temporada inteira: o desenho diz duas coisas diferentes sobre isso, e a decisão é do dono.
- Ligações automáticas entre obras.

## Não verificado

- Se os feeds de podcast de verdade trazem a duração de cada episódio. Sem ela, o tempo do podcast não aparece.
