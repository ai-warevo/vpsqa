# vpsqa

Инфраструктура VPS как код: хост настраивает Ansible, сервисы поднимает Docker Compose.

- Контракт результата — [SPEC.md](SPEC.md).
- Порядок работ и проверки — [PLAN.md](PLAN.md).
- Как приводится хост — [docs/BOOTSTRAP.md](docs/BOOTSTRAP.md).
- SSH-доступ к серверу — [docs/SSH.md](docs/SSH.md).

## Хост

```bash
make deps                                  # один раз: коллекция community.general
make provision HOST=<VPS_IPv4>             # спросит пароль ssh, прогонит ansible/site.yml
```

Повторный прогон идемпотентен (`changed=0`) — это и есть проверка, что хост не разъехался с кодом.

Статус: Фаза 1.4 — плейбук хоста (`base`, `docker`, `host`, `ufw`). Compose, БД, бот и бэкапы — следующие шаги PLAN.md.
