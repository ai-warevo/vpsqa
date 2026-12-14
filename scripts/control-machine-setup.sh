#!/usr/bin/env bash
# Один раз на машине, откуда управляем VPS (WSL/ноутбук): ставит ansible-core и коллекции.
# Ничего на сервере не меняет.
set -euo pipefail
cd "$(dirname "$0")/.."

have() { command -v "$1" >/dev/null 2>&1; }

if have ansible-playbook; then
  echo "ansible-playbook уже есть: $(ansible-playbook --version 2>/dev/null | head -1)"
else
  echo "ставлю ansible-core..."
  if have uv; then
    uv tool install ansible-core
  elif have pipx; then
    pipx install ansible-core
  elif have apt-get; then
    sudo apt-get update && sudo apt-get install -y ansible-core
  elif have python3; then
    python3 -m pip install --user ansible-core
  else
    echo "не нашёл ни uv, ни pipx, ни apt, ни python3 — поставь ansible-core вручную" >&2
    exit 1
  fi
fi

export PATH="$HOME/.local/bin:$PATH"
if ! have ansible-playbook; then
  echo "ansible-playbook установлен, но не в PATH. Добавь ~/.local/bin в PATH и повтори." >&2
  exit 1
fi

echo "коллекции..."
ansible-galaxy collection install -r ansible/requirements.yml

if ! have make; then
  echo "ВНИМАНИЕ: make не найден. Поставь: sudo apt-get install -y make" >&2
fi

echo
echo "проверка синтаксиса:"
cd ansible && ansible-playbook --syntax-check site.yml secrets.yml

cat <<'EOF'

Готово. Дальше:
  make vault-new                         # один раз, если vault.yml ещё нет
  make vault-edit                        # вписать все ключи из vault.example.yml
  make deploy HOST=vpsqa                 # хост + код + секреты + compose (спросит пароль vault)
EOF
