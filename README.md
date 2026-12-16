# xtyler

Tiling em grade para X11, escrito em Rust. Feito para o Linux Mint Cinnamon
(Muffin), mas funciona com qualquer gerenciador de janelas compatível com EWMH
(Openbox, Xfwm, Marco, KWin no X11…).

- **Super+←**: a janela fica presa na **esquerda** e perde uma coluna da direita.
- **Super+→**: a janela fica presa na **direita** e perde uma coluna da esquerda.
- **Super+↑**: a janela fica presa em **cima** e perde uma linha de baixo.
- **Super+↓**: a janela fica presa em **baixo** e perde uma linha de cima.

Os eixos são independentes, então dá para combinar: `Super+←` duas vezes e
depois `Super+↑` três vezes deixa a janela no canto superior esquerdo com
4×3 células numa grade 6×6. Quando a janela chega a 1 célula, a próxima
redução volta ao tamanho total (opção `cycle`). Se a janela ainda não estiver
encostada no lado pedido, o primeiro toque só a encosta, mantendo o tamanho.

Também tem: crescer (`grow-*`), mover uma célula (`move-*`), maximizar na
grade, **auto-tiling** (master-stack, colunas, linhas ou grade), margens entre
janelas e na borda do monitor, grade por monitor e suporte a vários monitores.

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

O Cinnamon já usa `Super+setas` para o tiling dele. Libere essas teclas primeiro
(o script guarda um backup e só remove as combinações que conflitam).
Para ver antes o que seria removido, sem alterar nada:

```bash
scripts/cinnamon-liberar-atalhos.sh --ver
```

Para liberar:

```bash
scripts/cinnamon-liberar-atalhos.sh
```

Para desfazer:

```bash
scripts/cinnamon-liberar-atalhos.sh --restaurar
```

Dá para fazer à mão também, em *Configurações do Sistema › Teclado › Atalhos ›
Janelas › Posicionamento/Lado a lado*.

### Opção A — daemon (recomendado)

O daemon captura os atalhos do arquivo de configuração e faz o auto-tiling:

```bash
xtyler daemon
```

Para iniciar junto com a sessão:

```bash
cp contrib/xtyler.desktop ~/.config/autostart/
```

### Opção B — atalhos personalizados do Cinnamon

Sem daemon: em *Teclado › Atalhos › Atalhos personalizados*, crie um atalho
para cada ação, por exemplo `Super+Left` → `xtyler shrink-left`. Nesse modo
não há auto-tiling automático (mas `xtyler retile` organiza na hora).

## Comandos

```
xtyler daemon                       atalhos + auto-tiling
xtyler shrink-left|right|up|down    presa no lado indicado, perde uma célula
xtyler grow-left|right|up|down      presa no lado indicado, ganha uma célula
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
| Super+←/→/↑/↓ | shrink (reduz, preso no lado da seta) |
| Super+Alt+←/→/↑/↓ | grow (aumenta, preso no lado da seta) |
| Super+Ctrl+←/→/↑/↓ | move uma célula |
| Super+Enter | maximiza na grade |
| Super+T | reorganiza agora (retile) |
| Super+Shift+T | liga/desliga auto-tiling |
| Super+F | tira/põe a janela ativa do auto-tiling |
| Super+Shift+R | recarrega a configuração |

## Auto-tiling

Com `autotile.enabled = true` (ou `Super+Shift+T`), as janelas normais da área
de trabalho atual são reorganizadas sempre que uma janela abre, fecha, é
minimizada/restaurada ou muda de área de trabalho. Cada monitor é organizado
separadamente. Ficam de fora: diálogos, janelas minimizadas, em tela cheia,
fixas em todas as áreas de trabalho, as marcadas com `Super+F` e as listadas
em `autotile.exclude` (pelo `WM_CLASS`, veja com `xprop WM_CLASS`).

Maximizar ou redimensionar uma janela à mão não dispara reorganização; só
mudanças no conjunto de janelas.

## Problemas comuns

- **"estes atalhos já são usados por outro programa"**: outro programa
  (normalmente o Cinnamon) já usa a combinação. Rode o script acima ou troque o
  atalho no `config.toml`.
- **A janela cobre o painel / sobra espaço**: rode `xtyler info` e veja a
  "área de trabalho". Com vários monitores e painéis em lugares diferentes, use
  `use_workarea = false` e compense o painel com `gaps.top`/`gaps.bottom`.
- **Terminal não encosta exatamente na borda**: terminais só mudam de tamanho
  em múltiplos do tamanho do caractere; pode sobrar alguns pixels.
- **Diagnóstico**: `XTYLER_DEBUG=1 xtyler daemon` mostra atalhos e comandos
  recebidos.
