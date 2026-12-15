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
make setup                                 # один раз: ansible-core + community.general
make vault-new                             # один раз: локальный зашифрованный vault.yml (вне git) из шаблона
make vault-edit                            # общие ключи и ключи активных приложений (vlooper, huefy)
make deploy HOST=vpsqa                     # хост + код + секреты + compose; спросит пароль vault
make secrets HOST=vpsqa ARGS=--ask-vault-pass   # только перематериализовать секреты/конфиги
```

Сейчас `vpsqa_enabled_apps: [vlooper, huefy]`: поднимаются `vlooper` (плюс
`vlooper-egress`) и `huefy` (`huefy-bot` + `huefy-llama`). Остальные боты временно
выключены; их секреты можно не заполнять. Для деплоя нужны опубликованные образы
`ghcr.io/ai-warevo/vlooper:2.0.10` из репозитория `vlooper` и
`ghcr.io/ai-warevo/huefy-bot:0.1.0` из `huefy` (workflow `on_wfd__release`, пакеты
public). Модель huefy скачивается на хост при деплое из закреплённой ревизии HF;
в репозиторий и образ она не входит.

`make deploy` сам материализует `.env`/`configs/`, клонирует репозиторий в `/opt/vpsqa` и
поднимает compose. Повторный прогон идемпотентен (`changed=0`) — это и есть проверка, что
хост не разъехался с кодом. `make provision` — алиас `make deploy`. Подробности —
[docs/RUNBOOK.md](docs/RUNBOOK.md).

## Compose

```bash
make check                         # compose config, контракт .env.example, syntax плейбуков
docker compose --env-file .env.example up -d postgres docker-socket-proxy  # только инфра локально
make ps                            # состояния контейнеров
make logs ARGS="postgres"          # логи
make down
```

На хосте `.env` материализует vault, поэтому там `make up`/`make down` идут без `ENV_FILE`
и поднимают весь стек, включая `vlooper`, `huefy-bot` и `huefy-llama`. Локально `make up`
с `.env.example` тоже попытается поднять приложения с тегом `CHANGE_ME` — для проверки
инфраструктуры используйте явный список сервисов выше.

`docker-socket-proxy` закреплён на digest сборки upstream PR #186: релизный образ при
`CONTAINERS=1` пропускает `exec`/`archive`, а его env-флаги это не закрывают. Флаги
`ALLOW_*`, `DELETE` и `ALLOW_LOGS` описаны в `compose.yml`; после мержа PR вернуть
релизный тег.

Статус: шаги 1.1–1.3 закрыты; 1.4 (роли `base`/`docker`/`ufw`/`files`/`cron`/`compose`,
`vault.example.yml`, `make deploy`) и 1.5 (`vlooper` + `vlooper-egress`) реализованы
локально; huefy добавлен в стек локально. Нужны: push, релиз образов и live-прогон
шагов 5–7 [docs/RUNBOOK.md](docs/RUNBOOK.md). Дальше — остальные боты, бэкапы и
мониторинг по PLAN.md.
