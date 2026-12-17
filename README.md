<p align="center"><img src="assets/xtyler.svg" width="112" alt="xtyler"></p>

<h1 align="center">xtyler</h1>

<p align="center"><b>Tiling em grade para X11, com atalhos que reduzem e aumentam a janela uma célula por vez.</b></p>

<p align="center">
  <a href="#instalação">Instalação</a> ·
  <a href="#configuração">Configuração</a> ·
  <a href="#atalhos-padrão">Atalhos</a> ·
  <a href="LICENSE">Licença MIT</a>
</p>

Tiling em grade para X11, escrito em Rust. Feito para o Linux Mint Cinnamon
(Muffin), mas funciona com qualquer gerenciador de janelas compatível com EWMH
(Openbox, Xfwm, Marco, KWin no X11…).

A seta indica para onde a borda da janela anda; a janela não precisa estar
encostada em nada:

- **Super+←**: reduz, trazendo a borda **direita** uma coluna para a esquerda.
- **Super+→**: reduz, levando a borda **esquerda** uma coluna para a direita.
- **Super+↑**: reduz, subindo a borda **de baixo** uma linha.
- **Super+↓**: reduz, descendo a borda **de cima** uma linha.
- **Super+Ctrl+setas**: aumenta, levando a borda do lado da seta uma célula
  naquela direção (Super+Ctrl+→ leva a borda direita para a direita).
- **Super+Alt+setas**: move a janela uma célula.

Quando a janela já está no mínimo (1 célula, ou o menor tamanho que o programa
aceita — navegadores, por exemplo, não ficam muito estreitos), a próxima
redução faz ela ocupar a largura (ou a altura) toda (opção `cycle`).

Também tem: maximizar na grade, **auto-tiling** (master-stack, colunas, linhas
ou grade), margens entre janelas e na borda do monitor, grade por monitor e
suporte a vários monitores.

## Veja funcionando

**Reduzir, aumentar e mover com o teclado** (grade 8x8, margens de 10 px):

![Super+setas reduzem, Super+Ctrl+setas aumentam, Super+Alt+setas movem](docs/redimensionar.gif)

**Auto-tiling**: as janelas se reorganizam sozinhas ao abrir, fechar ou minimizar:

![Auto-tiling ao abrir, fechar e minimizar janelas](docs/autotiling.gif)

**Arrastar com o mouse**: solte uma janela sobre outra e as duas trocam de lugar:

![Arrastar uma janela sobre outra troca as duas de lugar](docs/arrastar.gif)

## Instalação

### 1. Pré-requisitos

Compilador C (usado pelo Rust para gerar o programa) e `git`:

```bash
sudo apt install build-essential git curl
```

Rust (aceite a opção padrão; depois feche e abra o terminal de novo):

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### 2. Baixar e instalar

```bash
git clone https://github.com/georgiacavallaro/xtyler.git
```

```bash
cd xtyler
```

```bash
cargo install --path .
```

O programa fica em `~/.cargo/bin/xtyler`.

### 3. Atalhos de teclado

**No Cinnamon** (Linux Mint), cadastre os atalhos no próprio Cinnamon (veja
[por quê](#uso-no-cinnamon)):

```bash
scripts/cinnamon-instalar-atalhos.sh
```

**Em outros ambientes** (Openbox, Xfce…), não precisa fazer nada: o daemon
captura os atalhos sozinho.

### 4. Deixar rodando em segundo plano

O daemon (auto-tiling, arraste com o mouse e, fora do Cinnamon, os atalhos)
roda em segundo plano. Para ele iniciar sozinho sempre que você entrar na
sessão:

```bash
xtyler autostart
```

Para iniciar agora, sem sair da sessão (pode fechar o terminal depois):

```bash
xtyler start
```

`xtyler status` mostra se ele está rodando; `xtyler stop` encerra e
`xtyler restart` reinicia. O log fica em `~/.cache/xtyler/daemon.log`.

### Atualizar

Dentro da pasta `xtyler`:

```bash
git pull && cargo install --path . && xtyler restart
```

### Desinstalar

```bash
scripts/cinnamon-instalar-atalhos.sh --remover
```

```bash
scripts/cinnamon-liberar-atalhos.sh --restaurar
```

```bash
xtyler stop; xtyler autostart --remover; cargo uninstall xtyler
```

Os dois primeiros só são necessários no Cinnamon (devolvem os atalhos
originais). A configuração fica em `~/.config/xtyler/` (apague se quiser).

## Configuração

```bash
xtyler init-config
```

Isso cria `~/.config/xtyler/config.toml` (comentado) com a grade, as margens,
o auto-tiling e os atalhos. Sem o arquivo, valem os padrões de
[`config.example.toml`](config.example.toml). Trecho principal:

```toml
[grid]
columns = 8
rows = 8

[gaps]
inner = 10   # entre janelas
outer = 10   # entre as janelas e a borda do monitor
# top = 8 / bottom = 8 / left = 8 / right = 8   (por lado, opcional)

[autotile]
enabled = true
layout = "master-stack"   # "columns" | "rows" | "grid"
```

Depois de editar, recarregue com `Super+Shift+R` ou `xtyler reload-config`.

## Uso no Cinnamon

No Cinnamon, a tecla Super é especial (abre o menu): o primeiro atalho com
Super apertado não chega a programas que capturam o teclado por conta própria.
Por isso, no Cinnamon, os atalhos ficam cadastrados **no próprio Cinnamon**,
como atalhos personalizados que chamam o xtyler. O script
`scripts/cinnamon-instalar-atalhos.sh`:

1. libera as combinações que o Cinnamon já usa (Super+setas etc.), guardando
   um backup (desfaça com `scripts/cinnamon-liberar-atalhos.sh --restaurar`);
2. cadastra cada atalho de `[keybindings]` em *Configurações › Teclado ›
   Atalhos › Atalhos personalizados*;
3. coloca `daemon.grab_keys = false` na configuração, para o daemon não
   disputar as teclas.

Rode o script de novo sempre que mudar a seção `[keybindings]`. Para remover
os atalhos do xtyler do Cinnamon: `scripts/cinnamon-instalar-atalhos.sh --remover`.

Os atalhos funcionam mesmo sem o daemon, mas o auto-tiling precisa dele
rodando (com ele aberto, os atalhos repassam os comandos para ele).

## Comandos

```
xtyler start | stop | restart        daemon em segundo plano (atalhos + auto-tiling)
xtyler status                       o daemon está rodando? inicia com a sessão?
xtyler autostart [--remover]        inicia (ou não) o daemon junto com a sessão
xtyler daemon                       roda o daemon neste terminal, mostrando o log
xtyler shrink-left|right|up|down    reduz uma célula (a borda oposta anda na direção)
xtyler grow-left|right|up|down      aumenta uma célula (a borda do lado anda na direção)
xtyler move-left|right|up|down      move uma célula
xtyler maximize                     ocupa a grade inteira
xtyler retile                       organiza as janelas da área de trabalho atual
xtyler toggle-autotile              liga/desliga o auto-tiling        (daemon)
xtyler toggle-float                 tira/põe a janela ativa do tiling (daemon)
xtyler reload-config                relê a configuração               (daemon)
xtyler info                         monitores, área útil e janela ativa
xtyler init-config | config-path
```

Com o daemon rodando, os comandos da linha de comando são repassados a ele.

## Atalhos padrão

| Atalho | Ação |
|---|---|
| Super+←/→/↑/↓ | reduz (a borda oposta anda na direção da seta) |
| Super+Ctrl+←/→/↑/↓ | aumenta (a borda do lado da seta anda na direção da seta) |
| Super+Alt+←/→/↑/↓ | move uma célula |
| Super+Enter | maximiza na grade |
| Super+T | reorganiza do zero, esquecendo os ajustes manuais (retile) |
| Super+Shift+T | liga/desliga auto-tiling |
| Super+F | tira/põe a janela ativa do auto-tiling |
| Super+Shift+R | recarrega a configuração |

## Auto-tiling

O auto-tiling já vem ligado (`autotile.enabled = true`; `Super+Shift+T` liga
e desliga na hora). As janelas normais da área de trabalho atual são
reorganizadas sempre que uma janela abre, fecha, é
minimizada/restaurada ou muda de área de trabalho. Cada monitor é organizado
separadamente.

**Ajustes manuais são respeitados.** A janela que você reduz, aumenta ou move
fica onde você colocou, e as outras se redistribuem no espaço que sobra em
volta dela, a cada ajuste. Ao ligar o auto-tiling, a janela ativa também fica
como está (a não ser que ocupe a tela toda). Se houver menos janelas do que
"pedaços" de espaço livre (por exemplo, uma janela no meio da tela e só mais
uma aberta), sobra o menor espaço vazio possível. `Super+T` esquece os ajustes
e volta ao layout configurado (`master-stack`, `columns`, `rows` ou `grid`).

Ficam de fora: diálogos, janelas minimizadas, em tela cheia, fixas em todas as
áreas de trabalho, as marcadas com `Super+F` e as listadas em
`autotile.exclude` (pelo `WM_CLASS`, veja com `xprop WM_CLASS`).

**Com o mouse** (auto-tiling ligado):

- **Arrastar uma janela e soltar sobre outra** troca as duas de lugar; o
  layout continua igual (útil para trocar a janela principal).
- **Soltar num lugar vazio**, ou sobre o próprio espaço, faz a janela voltar
  para o lugar dela no mosaico.
- **Redimensionar pela borda** funciona como os atalhos: a janela fica do
  tamanho que você deixou (alinhado à grade) e as outras se adaptam.

## Problemas comuns

- **"estes atalhos já são usados por outro programa"**: outro programa
  (normalmente o Cinnamon) já usa a combinação. No Cinnamon, use
  `scripts/cinnamon-instalar-atalhos.sh`; em outros ambientes, troque o atalho
  no `config.toml`.
- **No Cinnamon, o atalho só funciona no segundo toque**: os atalhos estão
  sendo capturados pelo daemon. Rode `scripts/cinnamon-instalar-atalhos.sh`.
- **A janela cobre o painel / sobra espaço**: rode `xtyler info` e veja a
  "área de trabalho". Com vários monitores e painéis em lugares diferentes, use
  `use_workarea = false` e compense o painel com `gaps.top`/`gaps.bottom`.
- **Terminal não encosta exatamente na borda**: terminais só mudam de tamanho
  em múltiplos do tamanho do caractere; pode sobrar alguns pixels.
- **O auto-tiling parou**: veja `xtyler status`; se o daemon não estiver
  rodando, `xtyler start`. O log fica em `~/.cache/xtyler/daemon.log`.
- **Diagnóstico**: `xtyler stop` e depois `XTYLER_DEBUG=1 xtyler daemon`
  mostra no terminal os atalhos e comandos
  recebidos.

## Licença

[MIT](LICENSE): pode usar, copiar, modificar e distribuir, desde que o aviso
de copyright e a licença sejam mantidos.
