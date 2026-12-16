#!/usr/bin/env bash
# Libera, no Cinnamon, os atalhos usados pelo xtyler (Super+setas etc.).
#
#   scripts/cinnamon-liberar-atalhos.sh            libera (e guarda um backup)
#   scripts/cinnamon-liberar-atalhos.sh --restaurar  volta como estava
#
# Só remove as combinações que conflitam; outras teclas da mesma ação
# continuam funcionando.
set -euo pipefail

BACKUP="${XDG_CONFIG_HOME:-$HOME/.config}/xtyler/cinnamon-atalhos-backup.txt"
SCHEMAS=(org.cinnamon.desktop.keybindings.wm org.cinnamon.desktop.keybindings.media-keys)

if [[ "${1:-}" == "--restaurar" ]]; then
    [[ -f "$BACKUP" ]] || { echo "Backup não encontrado: $BACKUP"; exit 1; }
    while IFS=$'\t' read -r schema key value; do
        gsettings set "$schema" "$key" "$value"
        echo "restaurado: $schema $key = $value"
    done < "$BACKUP"
    rm -f "$BACKUP"
    exit 0
fi

mkdir -p "$(dirname "$BACKUP")"
# Atalhos padrão do xtyler, no formato do gsettings.
python3 - "$BACKUP" "${SCHEMAS[@]}" <<'PY'
import ast, re, subprocess, sys

backup, schemas = sys.argv[1], sys.argv[2:]
keys = ["Left", "Right", "Up", "Down", "Return", "t", "f", "r"]
mods = ["", "<Alt>", "<Control>", "<Shift>"]

def norm(binding):
    """Normaliza '<Super><Shift>Left' -> (frozenset({'super','shift'}), 'left')."""
    ms = re.findall(r"<([^>]+)>", binding)
    key = re.sub(r"<[^>]+>", "", binding)
    ms = {"control" if m.lower() in ("ctrl", "primary") else m.lower() for m in ms}
    return frozenset(ms), key.lower()

wanted = set()
for k in keys:
    for m in mods:
        if k in ("t", "r") and m not in ("", "<Shift>"):
            continue
        if k in ("Return", "f") and m:
            continue
        wanted.add(norm(f"<Super>{m}{k}"))

saved = []
for schema in schemas:
    try:
        out = subprocess.run(["gsettings", "list-recursively", schema], capture_output=True, text=True, check=True).stdout
    except Exception:
        continue
    for line in out.splitlines():
        _, key, value = line.split(" ", 2)
        if not value.startswith("["):
            continue
        v = value.removeprefix("@as ")
        try:
            items = ast.literal_eval(v)
        except Exception:
            continue
        keep = [b for b in items if norm(b) not in wanted]
        if keep != items:
            saved.append((schema, key, value))
            new = "[" + ", ".join(repr(b) for b in keep) + "]"
            subprocess.run(["gsettings", "set", schema, key, new], check=True)
            removed = [b for b in items if b not in keep]
            print(f"liberado: {schema} {key}: {', '.join(removed)}")

if saved:
    with open(backup, "a") as f:
        for s in saved:
            f.write("\t".join(s) + "\n")
    print(f"\nBackup em {backup} (desfaça com --restaurar)")
else:
    print("Nenhum atalho do Cinnamon conflitava.")
PY
