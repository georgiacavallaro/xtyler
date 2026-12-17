# Como o xtyler nasceu

Este é o diário de bordo do xtyler, do primeiro pedido até o PR #5. Ele foi
feito a quatro mãos, numa conversa: a Georgia testava no Linux Mint e dizia o
que sentia, e o Claude escrevia o código, testava e propunha ajustes.

---

## 1. A ideia

Tudo começou com um pedido simples e bem específico:

> No Mint Cinnamon (X11), quero que **Super+←** reduza a janela ativa em uma
> coluna, e o mesmo para →, ↑ e ↓. A grade tem que ser configurável (6x6,
> 8x8…), com margens entre as janelas e na borda do monitor, e com auto-tiling
> se possível. Em Rust.

Os gerenciadores de tiling que existem costumam fazer "metade da tela" e
"um quarto da tela". A ideia aqui era outra: **a janela anda pela grade
uma célula por vez**, num controle fino e previsível.

## 2. As primeiras decisões técnicas

- **Rust + x11rb**: conversa direto com o servidor X, sem depender de
  bibliotecas pesadas.
- **EWMH**: o xtyler não substitui o gerenciador de janelas. Ele *pede* ao
  Muffin, ao Openbox ou a outro gerenciador que mova e redimensione as
  janelas. Por isso funciona com qualquer gerenciador compatível.
- **Daemon + CLI**: um processo fica ouvindo os atalhos, e o comando `xtyler`
  manda ordens para ele por uma propriedade na janela raiz do X.
- **Configuração em TOML**: número de colunas e linhas, margens e atalhos.

Logo no começo, uma pergunta importante: *"O que é daemon?"*. A resposta
ficou registrada no README: é um programa que fica rodando em segundo plano,
esperando os atalhos.

## 3. Primeiro contato com a realidade

Para testar no computador de verdade, apareceram os primeiros obstáculos,
que não eram de código:

- **Super+setas já eram atalhos do Cinnamon.** Nasceu o
  `scripts/cinnamon-liberar-atalhos.sh`, que faz backup e remove só os
  atalhos que conflitam (com `--ver` para conferir antes e `--restaurar` para
  desfazer).
- **O `git clone` pediu senha**, e o GitHub não aceita mais senha. Foi aí que
  entrou o `gh` (a ferramenta de linha de comando do GitHub).

## 4. A primeira rodada de ajustes

O primeiro teste de verdade trouxe uma lista de impressões preciosas:

| O que a Georgia sentiu | O que mudou |
|---|---|
| A janela precisava encostar na borda para reduzir | A seta passou a indicar **para onde a borda anda**, em qualquer posição |
| No tamanho mínimo, nada acontecia | No mínimo, a próxima redução **volta para a largura/altura toda** (opção `cycle`) |
| Super+Enter precisava de dois toques | Agora tira a janela do estado maximizado e reposiciona de uma vez |
| Alt e Ctrl pareciam trocados | **Ctrl aumenta, Alt move**, o que ficou mais intuitivo |
| O auto-tiling deixava tudo igual e "desfazia" o ajuste | A janela ajustada fica **fixa** e as outras se organizam em volta |

Essa última foi a mudança mais profunda: o espaço livre ao redor da janela
fixa é dividido em retângulos, e as outras janelas vão para o lugar mais
próximo de onde já estavam, para que nada "pule" sem necessidade.

## 5. O mistério do primeiro toque

Tudo funcionava, mas **era preciso apertar o atalho duas vezes**. O log do
daemon mostrou a pista: caracteres como `T` e `^[[B` vazando para o terminal.

A causa: o Cinnamon "segura" a tecla Super para decidir se abre o menu, e a
tecla seguinte reenviada não chega a quem está ouvindo os atalhos pela janela
raiz. A solução foi **cadastrar os atalhos no próprio Cinnamon**, com o
`scripts/cinnamon-instalar-atalhos.sh`. Assim o Cinnamon chama o `xtyler` direto.

Ainda deu um último tropeço: o `gsettings` reclamou de *"expected end of
input"* por causa das aspas no comando. Resolvido com aspas no formato que o
GVariant espera. A lição: passar a testar com o `gsettings` de verdade, e não
com uma imitação.

## 6. "Quaaaase perfeito!!!!"

Com tudo funcionando, veio um pedido novo: **arrastar uma janela sobre a outra
para trocar as duas de lugar**, por exemplo para mudar qual é a janela
principal sem mexer no layout.

O xtyler passou a observar quando uma janela é arrastada com o mouse e, ao
soltar:

- se ela caiu sobre outra janela, **as duas trocam de lugar**;
- se caiu num lugar vazio, **volta para onde estava**;
- se foi redimensionada com o mouse, **encaixa na grade** e fica fixa.

## 7. O susto que virou aprendizado

Depois do arraste, parecia que tudo tinha quebrado de uma vez:

> "O auto tiling voltou com aquele problema… só retrocedemos."

Na hora, o Claude reagiu adicionando código: uma notificação na tela para
mostrar quando o auto-tiling ligava e desligava. A Georgia interrompeu e
pediu para **desfazer**. Antes de mexer em mais coisa, ela quis entender o
que tinha acontecido.

Indo atrás, ela mesma achou a causa: tinha apertado **Super+T** (reorganizar
as janelas) no lugar de **Super+Shift+T** (ligar/desligar o auto-tiling). O
log, que só mostrava comandos `retile`, confirmou. Não havia bug nenhum.

As decisões da Georgia nesse momento deixaram três aprendizados:

- **Investigar antes de consertar.** Uma "regressão" pode ser um passo
  diferente de quem está usando. Conferir o que foi feito é mais rápido do
  que reescrever código.
- **Não acrescentar recursos no susto.** A notificação resolveria um
  problema que não existia e ainda poluiria a tela. Desfazer foi a escolha
  certa.
- **Atalhos parecidos se confundem.** Super+T e Super+Shift+T ficam a um
  dedo de distância e fazem coisas bem diferentes. Vale lembrar disso ao
  desenhar e documentar os atalhos.

Com a dúvida resolvida, o veredito foi: *"impecável, amei mesmo, de
verdade!"*.

## 8. Do computador da Georgia para o mundo

Com o programa pronto, o foco virou **deixar qualquer pessoa instalar**:

- auto-tiling **ligado por padrão**;
- **licença MIT**;
- README em português com instalação do zero (pré-requisitos, `git clone`,
  `cargo install`), atualização e desinstalação;
- **daemon em segundo plano de verdade**: `xtyler start`, `stop`,
  `restart`, `status` e `xtyler autostart`, que cria a entrada de
  inicialização automática. Foi testado com logout e login;
- **configuração padrão**: grade **8x8** e margens de **10 px**, que são os
  números que importam, mantendo tudo funcional em qualquer ambiente.

Os PRs **#1** e **#2** levaram tudo isso para o `main`.

## 9. Mostrar em vez de contar

> "Você consegue fazer aqueles gifs que mostram o programa funcionando?"

Foi montado um pequeno estúdio de gravação: um X virtual (Xvfb) com Openbox,
janelas coloridas de mentira ("Navegador", "Editor", "Terminal", "Música"),
um letreiro que mostra a tecla apertada e o `ffmpeg` gravando a tela. Saíram
três cenas:

1. **redimensionar**: reduzir, aumentar e mover com o teclado;
2. **autotiling**: abrir, fechar e minimizar janelas;
3. **arrastar**: trocar janelas de lugar com o mouse.

Na primeira gravação do arraste, a janela não saía do lugar, porque o
`xdotool` informava a posição errada da barra de título. Trocar para o
`xwininfo` resolveu. Os GIFs entraram no README pelo **PR #3**.

## 10. Um rosto para o projeto

Inspirada pelo README do Kubik, a Georgia pediu um logo. O processo foi assim:

1. **Primeira versão**: três janelas lado a lado num quadrado escuro. Linda,
   mas…
2. *"Tenho quase certeza que já vi uma MUUUUUITO PARECIDA por aí."* E tinha
   razão: o layout "uma janela alta e duas empilhadas" é muito comum (o ícone
   `space_dashboard` do Material, o FancyZones do PowerToys…).
3. **Três caminhos novos**: a grade 8x8 visível, um X formado pelas margens e
   uma janela encolhendo em degraus.
4. **A combinação**: a grade 8x8 com uma das janelas no estilo de degraus, e
   **fundo transparente**.
5. **As cores**: janela grande em preto, a de cima em cinza-chumbo e a que
   encolhe em amarelo-gema, com a seta em laranja.
6. **O ajuste fino**: o preto sumia no tema escuro do GitHub. Primeiro veio um
   contorno cinza, depois o preto clareou para um **grafite** (`#25292f`),
   mais claro que o fundo do GitHub e mais escuro que o chumbo.

O logo e o cabeçalho centralizado entraram pelo **PR #4**.

## 11. Tudo combinando

Por fim, os GIFs foram **regravados com as cores do logo**: grafite, chumbo,
amarelo-gema e laranja, num fundo cinza-claro. Isso entrou pelo **PR #5**.

---

## O que aprendemos no caminho

- **Ouvir a sensação de uso vale ouro.** Quase todas as melhores decisões
  ("a seta indica para onde a borda anda", "Ctrl aumenta", "a janela ajustada
  fica fixa") vieram de alguém dizendo *"isso está estranho"*.
- **Os logs contam a verdade.** O primeiro toque perdido e o "auto-tiling
  quebrado" só foram entendidos olhando o log do daemon.
- **Entender antes de mexer.** No susto do item 7, a melhor decisão foi
  desfazer a mudança apressada e investigar. O problema estava no atalho
  apertado, não no código.
- **Testar no ambiente real.** Uma imitação do `gsettings` deixou passar um
  erro que o de verdade pegou na hora.
- **Familiar não é o mesmo que próprio.** O primeiro logo era bonito, mas
  genérico. O definitivo conta a história do programa: uma grade e uma janela
  encolhendo célula por célula.

## Linha do tempo

| Etapa | O que aconteceu |
|---|---|
| Ideia | Reduzir janelas célula por célula com Super+setas |
| Versão 1 | Grade configurável, margens, auto-tiling, Rust + x11rb |
| Ajustes | Bordas livres, ciclo no mínimo, Ctrl/Alt invertidos, janela fixa |
| Cinnamon | Atalhos cadastrados no próprio Cinnamon (fim do "toque duplo") |
| Mouse | Arrastar para trocar janelas de lugar |
| PR #1 | Primeira versão pública |
| PR #2 | Daemon em segundo plano, início automático, grade 8x8 |
| PR #3 | GIFs de demonstração |
| PR #4 | Logo e cabeçalho do README |
| PR #5 | GIFs nas cores do logo |
