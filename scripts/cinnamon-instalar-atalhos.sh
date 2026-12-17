#!/usr/bin/env bash
# Cadastra os atalhos do xtyler como "atalhos personalizados" do Cinnamon.
#
# Por que: no Cinnamon, a tecla Super é tratada de um jeito especial (ela
# abre o menu), e o primeiro atalho com Super apertado não chega a programas
# que capturam o teclado por conta própria, como o daemon do xtyler. Com os
# atalhos cadastrados no próprio Cinnamon, todo toque funciona.
#
#   scripts/cinnamon-instalar-atalhos.sh            cadastra (ou atualiza)
#   scripts/cinnamon-instalar-atalhos.sh --remover  remove os atalhos do xtyler
#
# Rode de novo sempre que mudar a seção [keybindings] do config.toml.
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
LIST_SCHEMA=org.cinnamon.desktop.keybindings
ITEM_SCHEMA=org.cinnamon.desktop.keybindings.custom-keybinding
ITEM_PATH=/org/cinnamon/desktop/keybindings/custom-keybindings

# Onde está o xtyler: $XTYLER, no PATH, em ~/.cargo/bin ou compilado aqui.
find_xtyler() {
    if [[ -n "${XTYLER:-}" ]]; then echo "$XTYLER"; return; fi
    if command -v xtyler >/dev/null 2>&1; then command -v xtyler; return; fi
    if [[ -x "$HOME/.cargo/bin/xtyler" ]]; then echo "$HOME/.cargo/bin/xtyler"; return; fi
    if [[ -x "$DIR/target/release/xtyler" ]]; then echo "$DIR/target/release/xtyler"; return; fi
    echo "Não encontrei o xtyler. Instale com:  cargo install --path \"$DIR\"" >&2
    exit 1
}
XTYLER="$(find_xtyler)"

# Lista atual de atalhos personalizados, sem os do xtyler.
current_list_without_ours() {
    gsettings get "$LIST_SCHEMA" custom-list | python3 -c '
import ast, sys
v = sys.stdin.read().strip().removeprefix("@as ")
items = ast.literal_eval(v) if v else []
print("\n".join(i for i in items if not i.startswith("xtyler-")))
'
}

ours_in_list() {
    gsettings get "$LIST_SCHEMA" custom-list | python3 -c '
import ast, sys
v = sys.stdin.read().strip().removeprefix("@as ")
items = ast.literal_eval(v) if v else []
print("\n".join(i for i in items if i.startswith("xtyler-")))
'
}

to_gvariant_list() {
    python3 -c '
import sys
items = [l for l in sys.stdin.read().split("\n") if l]
print("[" + ", ".join(repr(i) for i in items) + "]")
'
}

# Texto no formato que o gsettings entende: 'texto', com ' e \ protegidos.
gv_str() {
    python3 -c 'import sys; print("\x27" + sys.argv[1].replace("\\", "\\\\").replace("\x27", "\\\x27") + "\x27")' "$1"
}

set_grab_keys() {
    local value="$1" cfg
    cfg="$("$XTYLER" config-path)"
    if [[ ! -f "$cfg" ]]; then
        "$XTYLER" init-config >/dev/null
    fi
    if grep -q '^grab_keys *=' "$cfg"; then
        sed -i "s/^grab_keys *=.*/grab_keys = $value/" "$cfg"
    else
        printf '\n[daemon]\ngrab_keys = %s\n' "$value" >> "$cfg"
    fi
    echo "config: daemon.grab_keys = $value  ($cfg)"
}

remove_ours() {
    local name
    while read -r name; do
        [[ -z "$name" ]] && continue
        for key in name command binding; do
            gsettings reset "$ITEM_SCHEMA:$ITEM_PATH/$name/" "$key" 2>/dev/null || true
        done
    done < <(ours_in_list)
    gsettings set "$LIST_SCHEMA" custom-list "$(current_list_without_ours | to_gvariant_list)"
}

reload_daemon() {
    # Se o daemon estiver rodando, ele relê a configuração; se não, tudo bem.
    "$XTYLER" reload-config >/dev/null 2>&1 || true
}

if [[ "${1:-}" == "--remover" ]]; then
    remove_ours
    set_grab_keys true
    reload_daemon
    echo "Atalhos do xtyler removidos do Cinnamon. O daemon volta a capturar os atalhos."
    exit 0
fi

# 1. Tira as combinações conflitantes do Cinnamon (guarda backup).
"$DIR/scripts/cinnamon-liberar-atalhos.sh"
echo

# 2. Recria os atalhos do xtyler.
remove_ours
names=()
while IFS=$'\t' read -r accel action; do
    [[ -z "$accel" ]] && continue
    name="xtyler-$action"
    path="$ITEM_PATH/$name/"
    gsettings set "$ITEM_SCHEMA:$path" name "$(gv_str "xtyler $action")"
    gsettings set "$ITEM_SCHEMA:$path" command "$(gv_str "\"$XTYLER\" $action")"
    # Versões recentes guardam uma lista de teclas; as antigas, um texto.
    gsettings set "$ITEM_SCHEMA:$path" binding "[$(gv_str "$accel")]" 2>/dev/null \
        || gsettings set "$ITEM_SCHEMA:$path" binding "$(gv_str "$accel")"
    names+=("$name")
    printf '  %-24s %s\n' "$accel" "$action"
done < <("$XTYLER" list-bindings)

# 3. Publica a lista por último, para o Cinnamon carregar tudo de uma vez.
new_list="$({ current_list_without_ours; printf '%s\n' "${names[@]}"; } | to_gvariant_list)"
gsettings set "$LIST_SCHEMA" custom-list "$new_list"

# 4. O daemon para de capturar os atalhos (quem cuida agora é o Cinnamon).
set_grab_keys false
reload_daemon

echo
echo "${#names[@]} atalhos cadastrados no Cinnamon (comando: $XTYLER)."
echo "Eles aparecem em Configurações › Teclado › Atalhos › Atalhos personalizados."
echo "Para o auto-tiling, deixe o daemon rodando em segundo plano:"
echo "  \"$XTYLER\" autostart   (inicia junto com a sessão)"
echo "  \"$XTYLER\" start       (inicia agora)"
