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

## Compose

```bash
make check                         # compose config, контракт .env.example, syntax плейбуков
make up ENV_FILE=.env.example      # локальный подъём postgres + docker-socket-proxy
make ps                            # состояния контейнеров
make logs ARGS="postgres"          # логи
make down
```

На хосте `.env` материализует vault, поэтому там `make up`/`make down` идут без `ENV_FILE`.

`docker-socket-proxy` закреплён на digest сборки upstream PR #186: релизный образ при
`CONTAINERS=1` пропускает `exec`/`archive`, а его env-флаги это не закрывают. Флаги
`ALLOW_*`, `DELETE` и `ALLOW_LOGS` описаны в `compose.yml`; после мержа PR вернуть
релизный тег.

Статус: плейбук хоста (`base`, `docker`, `host`, `ufw`) и шаги 1.1–1.3 (`README.md`,
`AGENTS.md`, `.env.example`, `compose.yml`, `Makefile`, `db/init/`). Остаток 1.4, бот и
бэкапы — следующие шаги PLAN.md.
