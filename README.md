# xtyler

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

## Instalação

Precisa do Rust (https://rustup.rs). Não há dependências em C.

```bash
cargo install --path .
```

O binário fica em `~/.cargo/bin/xtyler`.

## Configuração

```bash
xtyler init-config
```

Isso cria `~/.config/xtyler/config.toml` (comentado) com a grade, as margens,
o auto-tiling e os atalhos. Sem o arquivo, valem os padrões de
[`config.example.toml`](config.example.toml). Trecho principal:

```toml
[grid]
columns = 6
rows = 6

[gaps]
inner = 8    # entre janelas
outer = 8    # entre as janelas e a borda do monitor
# top = 8 / bottom = 8 / left = 8 / right = 8   (por lado, opcional)

[autotile]
enabled = false
layout = "master-stack"   # "columns" | "rows" | "grid"
```

Depois de editar, recarregue com `Super+Shift+R` ou `xtyler reload-config`.

## Uso no Cinnamon

No Cinnamon, a tecla Super é especial (abre o menu): o primeiro atalho com
Super apertado não chega a programas que capturam o teclado por conta própria.
Por isso, no Cinnamon, o recomendado é cadastrar os atalhos **no próprio
Cinnamon**, como atalhos personalizados que chamam o xtyler:

```bash
cargo install --path .
```

```bash
scripts/cinnamon-instalar-atalhos.sh
```

O script:

1. libera as combinações que o Cinnamon já usa (Super+setas etc.), guardando
   um backup (desfaça com `scripts/cinnamon-liberar-atalhos.sh --restaurar`);
2. cadastra cada atalho de `[keybindings]` em *Configurações › Teclado ›
   Atalhos › Atalhos personalizados*;
3. coloca `daemon.grab_keys = false` na configuração, para o daemon não
   disputar as teclas.

Rode o script de novo sempre que mudar a seção `[keybindings]`. Para remover
os atalhos do xtyler do Cinnamon:

```bash
scripts/cinnamon-instalar-atalhos.sh --remover
```

### Daemon (para o auto-tiling)

Os atalhos funcionam sozinhos, mas o auto-tiling precisa do daemon rodando
(os atalhos repassam os comandos a ele):

```bash
xtyler daemon
```

Para iniciar junto com a sessão:

```bash
cp contrib/xtyler.desktop ~/.config/autostart/
```

Em outros ambientes (Openbox, Xfce…), o daemon captura os atalhos sozinho
(`daemon.grab_keys = true`, o padrão); basta rodar `xtyler daemon`.

## Comandos

```
xtyler daemon                       atalhos + auto-tiling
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

Com `autotile.enabled = true` (ou `Super+Shift+T`), as janelas normais da área
de trabalho atual são reorganizadas sempre que uma janela abre, fecha, é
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
- **Diagnóstico**: `XTYLER_DEBUG=1 xtyler daemon` mostra atalhos e comandos
  recebidos.
