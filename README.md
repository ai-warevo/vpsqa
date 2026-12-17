# vpsqa

Инфраструктура VPS как код: хост настраивает Ansible, сервисы поднимает Docker Compose.

- Пошаговый прогон с нуля — [docs/RUNBOOK.md](docs/RUNBOOK.md).
- Контракт результата — [SPEC.md](SPEC.md).
- Порядок работ и проверки — [PLAN.md](PLAN.md).
- Как приводится хост — [docs/BOOTSTRAP.md](docs/BOOTSTRAP.md).
- SSH-доступ к серверу — [docs/SSH.md](docs/SSH.md).
- Провайдер, железо и альтернативы — [docs/HOSTING.md](docs/HOSTING.md).
- Выход в сеть через сервер (SOCKS5 + Chrome) — [docs/PROXY_NOSOK.md](docs/PROXY_NOSOK.md).
- Общесистемный прокси для телефона (OneXray, VLESS/REALITY) — [docs/PROXY_FOREST.md](docs/PROXY_FOREST.md).
- MTProto-прокси для Telegram на телефоне (tg_ws_proxy) — [docs/PROXY_TGWS.md](docs/PROXY_TGWS.md).
- Секреты (ansible-vault) — [docs/SECRETS.md](docs/SECRETS.md).

## Хост

```bash
make setup                                 # один раз: ansible-core + community.general
make vault-new                             # один раз: локальный зашифрованный vault.yml (вне git) из шаблона
make vault-edit                            # общие ключи и ключи активных приложений (vlooper, huefy) + токен и пароль aw_devops_bot
make bot-build                             # собрать Rust-бинарь бота локально (release, --locked)
make deploy HOST=vpsqa                     # хост + код + секреты + compose + host-бот; спросит пароль vault
make secrets HOST=vpsqa ARGS=--ask-vault-pass   # только перематериализовать секреты/конфиги
make xray-link                             # vless:// для OneXray из локального vault (спросит пароль vault)
```

Сейчас `vpsqa_enabled_apps: [vlooper, huefy, tg_ws_proxy, xray]`: поднимаются `vlooper`
(плюс `vlooper-egress`), `huefy` (`huefy-bot` + `huefy-llama`) и два прокси для телефона:
`tg_ws_proxy` (Telegram) и `xray` (OneXray). `smlq_sfw` и `notekeeper` пока выключены; их
секреты можно не заполнять. `aw_devops_bot` — host-сервис и ставится всегда; его токен и
пароль (`aw_devops_bot_token`, `aw_devops_bot_password`) обязательны в vault. Для деплоя
нужны опубликованные образы `ghcr.io/ai-warevo/vlooper:2.0.10` из репозитория `vlooper`
и `ghcr.io/ai-warevo/huefy-bot:0.1.0` из `huefy` (workflow `on_wfd__release`, пакеты
public). Модель huefy скачивается на хост при деплое из закреплённой ревизии HF; в
репозиторий и образ она не входит.

Прокси включены (PLAN 2.4/2.7): `tg_ws_proxy` — только Telegram, `xray` — общесистемный
для OneXray. Их live-проверка — [docs/RUNBOOK.md](docs/RUNBOOK.md), шаг 10. Клиентскую
ссылку OneXray владелец получает локально: `make xray-link` (читает vault, на хост не
пишет).

`make deploy` сам материализует `.env`/`configs/`, клонирует репозиторий в `/opt/vpsqa`,
поднимает compose и ставит host-бота. Повторный прогон идемпотентен (`changed=0`) — это и
есть проверка, что хост не разъехался с кодом. `make provision` — алиас `make deploy`.
Подробности — [docs/RUNBOOK.md](docs/RUNBOOK.md).

## Compose

```bash
make check                         # compose config, контракт .env.example, syntax плейбуков
docker compose --env-file .env.example up -d postgres   # только инфра локально
make ps                            # состояния контейнеров
make logs ARGS="postgres"          # логи
make down
```

На хосте `.env` материализует vault, поэтому там `make up`/`make down` идут без `ENV_FILE`
и поднимают весь стек, включая `vlooper`, `huefy-bot` и `huefy-llama`. Локально `make up`
с `.env.example` тоже попытается поднять приложения с тегом `CHANGE_ME` — для проверки
инфраструктуры используйте явный список сервисов выше.

## aw_devops_bot

Host systemd-сервис с root-shell по Telegram, исходники в [`bot/`](bot/), контракт —
[SPEC.md §9](SPEC.md). Docker socket ему не нужен; сервис ставится ролью
`aw_devops_bot` из заранее собранного бинаря. На VPS rustc/cargo не устанавливаются.
Для `make bot-build`/`make bot-check` нужен Rust 1.96+ (проверено на 1.100.1) только на
машине сборки.

```bash
make bot-check                     # fmt + clippy + тесты
make bot-build                     # release-бинарь для Ansible
```

Бот отвечает только владельцу в личном чате. `/login <пароль>` (или просто пароль)
разблокирует его на 30 минут, `/lock` закрывает; пароль — не короче 16 символов. В
разблокированном состоянии любой другой текст выполняется как bash от root в `/root`
(лимит 10 минут, 20 МиБ). Короткий вывод приходит текстом, длинный — файлом `.log`.

Статус: шаги 1.1–1.3 закрыты; 1.4 (роли `base`/`docker`/`ufw`/`files`/`cron`/`compose`,
`vault.example.yml`, `make deploy`) и 1.5 (`vlooper` + `vlooper-egress`) реализованы
локально; huefy и host-бот `aw_devops_bot` добавлены в стек локально. Нужны: push,
релиз образов, live-прогон шагов 5–7 [docs/RUNBOOK.md](docs/RUNBOOK.md) и live-проверка
прокси (PLAN 2.4/2.7). Дальше — остальные боты, бэкапы и мониторинг.
