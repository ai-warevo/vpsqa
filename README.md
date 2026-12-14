# vpsqa

Инфраструктура VPS как код: хост настраивает Ansible, сервисы поднимает Docker Compose.

- Пошаговый прогон с нуля — [docs/RUNBOOK.md](docs/RUNBOOK.md).
- Контракт результата — [SPEC.md](SPEC.md).
- Порядок работ и проверки — [PLAN.md](PLAN.md).
- Как приводится хост — [docs/BOOTSTRAP.md](docs/BOOTSTRAP.md).
- SSH-доступ к серверу — [docs/SSH.md](docs/SSH.md).
- Провайдер, железо и альтернативы — [docs/HOSTING.md](docs/HOSTING.md).
- Выход в сеть через сервер (SOCKS5 + Chrome) — [docs/PROXY.md](docs/PROXY.md).
- Секреты (ansible-vault) — [docs/SECRETS.md](docs/SECRETS.md).

## Хост

```bash
make setup                                 # один раз: ansible-core + коллекции
make provision HOST=vpsqa                   # ключ берётся из ~/.ssh/config
make vault-new                              # один раз: локальный зашифрованный vault.yml (вне git) из шаблона
make vault-edit                             # вписать значения вместо CHANGE_ME
make secrets HOST=vpsqa ARGS=--ask-vault-pass
```

Повторный прогон идемпотентен (`changed=0`) — это и есть проверка, что хост не разъехался с кодом.

Статус: Фаза 1.4 — плейбук хоста (`base`, `docker`, `host`, `ufw`). Compose, БД, бот и бэкапы — следующие шаги PLAN.md.
