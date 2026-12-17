# Секреты

Правило одно: plaintext-значений нет ни в git, ни в чате, ни в логах, ни в PR.
В репозитории — только шаблон с плейсхолдерами; реальные значения — в локальном
зашифрованном файле на control-машине. `vpsqa` становится публичным, поэтому
`vault.yml` в git не попадает **даже шифртекстом**.

## Где что живёт

| Что | Где |
| --- | --- |
| Значения секретов и адресов | локальный `ansible/group_vars/all/vault.yml`, зашифрован ansible-vault, в `.gitignore` |
| Схема ключей | `ansible/group_vars/all/vault.example.yml` с `CHANGE_ME`, коммитится |
| Пароль vault | менеджер паролей владельца, вводится руками при `make vault-*` и `make deploy` |
| Не-секретные константы | `ansible/group_vars/all/vars.yml` (версии, пути, логины, лимиты vlooper и huefy, список включённых приложений `vpsqa_enabled_apps`) |
| Материализованные файлы на хосте | `/opt/vpsqa/.env`, `/opt/vpsqa/configs/**`, `/opt/vpsqa/secrets/**`, `/etc/aw-devops-bot/config.json` |

`vault.example.yml` лежит рядом с `vault.yml` и подхватывается Ansible как переменные с
плейсхолдерами. Реальный `vault.yml` перекрывает значения. Роль `files` проверяет
общие ключи и ключи приложений из `vpsqa_enabled_apps`; ключ выключенного приложения
может остаться `CHANGE_ME`. Сейчас в `vpsqa_enabled_apps` `vlooper`, `huefy`,
`tg_ws_proxy` и `xray`.

## Что нужно сейчас (vlooper, huefy, aw_devops_bot, прокси)

- `telegram_owner_ids`.
- Пароли PostgreSQL: `postgres_password`, `smlq_db_password`,
  `notekeeper_db_password`, `vpsqa_db_password`, `vlooper_db_password` — их требуют
  compose и инициализация четырёх БД, даже пока приложения этих БД не запущены.
- `vlooper_db_dsn` (пароль совпадает с `vlooper_db_password`).
- `vlooper_tg_bot_token`, `vlooper_gh_token_engineer`, `vlooper_gh_token_reviewer`,
  `deepseek_api_key`, `tokenplan_api_key` (TokenPlan) и `zai_api_key`
  (Z.AI GLM Coding Plan). Имена env-переменных для этих ключей задаёт
  `providers.yaml` (`api_key_env`).
- `huefy_bot_token` — токен отдельного Telegram-бота huefy от @BotFather. Это не токен
  vlooper: два процесса long polling с одним токеном конфликтуют (409).
- `aw_devops_bot_token` — токен отдельного Telegram-бота для root-shell на VPS.
- `aw_devops_bot_password` — пароль входа, не короче 16 символов. Хранится только в vault
  и root-only `/etc/aw-devops-bot/config.json`; в `.env` не попадает.
- Прокси для телефона (`tg_ws_proxy`, `xray`): `vps_public_ip`, `tg_ws_proxy_secret`
  (32 hex), `xray_vless_uuid`, `xray_reality_private_key`, `xray_reality_public_key`,
  `xray_reality_short_id`, `xray_reality_sni` (домен без схемы/порта; критерии —
  SPEC §11.1). SNI в репозиторий не переносится. Клиентскую `vless://`-ссылку владелец
  получает локально: `make xray-link` (спрашивает пароль vault, читает только localhost,
  на хост не пишет).

Остальные ключи шаблона (smlq, notekeeper, `vault_deploy_key`, `smlq_db_dsn`) можно
оставить `CHANGE_ME` до включения соответствующего приложения. Они не попадут в
`.env`/конфиги, пока приложение выключено. `aw_devops_bot` ставится всегда, поэтому его
два ключа нужны уже сейчас.

## Создать / поправить

```bash
make vault-new     # первый раз: шифрует шаблон в локальный vault.yml (спросит новый пароль vault)
make vault-edit    # вписать значения вместо CHANGE_ME (спросит пароль vault)
make vault-view    # посмотреть (спросит пароль vault)
```

`make vault-new` не перезаписывает существующий `vault.yml`. Пароль vault безвозвратно
восстановить нельзя — он хранится в менеджере паролей владельца.

Внутри — плоский YAML по ключам `vault.example.yml`:

- `telegram_owner_ids` — список Telegram user id владельца (первый id является
  `admin_id` у `aw_devops_bot`, `TG_CHAT_ID` vlooper и `husband_user_id` smlq).
- Пароли PostgreSQL и DSN: сейчас `vlooper_db_dsn`; `smlq_db_dsn` — когда включён smlq.
  Пароль внутри DSN должен совпадать с `vlooper_db_password` / `smlq_db_password`; роль
  `files` проверяет это литерально. Используйте URL-безопасные пароли (например,
  `openssl rand -hex 32`), иначе символы вроде `@`, `/`, `#` придётся percent-кодировать
  в DSN.
- Секреты vlooper (Telegram, оба GitHub-токена, ключи провайдеров DeepSeek/TokenPlan/Z.AI) — нужны сейчас. Токен huefy (`huefy_bot_token`) — отдельный бот, тоже нужен сейчас. Токен и пароль `aw_devops_bot` нужны сейчас: бот ставится всегда. Секреты smlq, notekeeper — при включении соответствующих приложений; `tg_ws_proxy` и `xray` уже включены.
- Приватный deploy-ключ:
  - `vault_deploy_key` — deploy key приватного vault-репозитория notekeeper; плейбук
    кладёт его в `/opt/vpsqa/secrets/vault_ed25519`. Нужен при включении notekeeper.

Для `vpsqa` deploy-ключ не нужен: репозиторий публичный, роль `compose` клонирует его
по HTTPS. Deploy keys в организации `ai-warevo` отключены.

Ключ vault-репозитория создаётся владельцем один раз на control-машине (приватная часть —
только в vault, публичная — в настройках репозитория GitHub):

```bash
ssh-keygen -t ed25519 -N "" -C "vault-deploy" -f ~/.ssh/vault_deploy_ed25519
```

Публичный `vault_deploy_ed25519.pub` — в Deploy keys приватного vault-репозитория
с правом записи (когда включается notekeeper). Приватный ключ вставляется в
`vault_deploy_key` через `make vault-edit`.

## Материализовать на хост

```bash
make deploy HOST=vpsqa                    # полный прогон: хост + репозиторий + секреты + compose
make secrets HOST=vpsqa ARGS=--ask-vault-pass   # только секреты/конфиги (роль files, без git/compose)
```

`make secrets` применяет только `files`; `/etc/aw-devops-bot/config.json` обновляет роль
`aw_devops_bot` в составе `make deploy` (вместе с бинарём и systemd unit).

Роль `files` и роль `aw_devops_bot` пишут только после проверок:

| Файл | Режим | Владелец | Кто читает |
| --- | --- | --- | --- |
| `/opt/vpsqa/.env` | 0600 | 10001:10001 | compose (root), будущий backup.sh |
| `/etc/aw-devops-bot/config.json` | 0600 | root:root | только `aw_devops_bot` (host systemd, root) |
| `/opt/vpsqa/configs/smlq/config.json` | 0600 | 10001:10001 | `smlq_sfw` (uid 10001), только при включённом smlq |
| `/opt/vpsqa/configs/vlooper/env` | 0600 | root | compose `env_file` |
| `/opt/vpsqa/configs/vlooper/providers.yaml` | 0644 | root | `vlooper` (read-only mount) |
| `/opt/vpsqa/configs/vlooper/squid.conf` | 0644 | root | `vlooper-egress` |
| `/opt/vpsqa/configs/xray/config.json` | 0640 | root:65532 | `xray` (только при включённом xray) |
| `/opt/vpsqa/secrets/vault_ed25519` | 0600 | 10001:10001 | `notekeeper-mcp`, только при включённом notekeeper |
| `/opt/vpsqa/secrets/deepseek_api_key` | 0600 | root | OpenCode probe (RUNBOOK шаг 8) |

`vault_deploy_key`, `deepseek_api_key` и конфиг `aw_devops_bot` пишутся с `no_log`; значения
не печатаются. Токен и пароль бота также не передаются в `EnvironmentFile`.
Каталоги: `/opt/vpsqa/secrets` — 0700 root, `/opt/vpsqa/backups` — 0700 uid 10001,
`/opt/vpsqa/vault` — 0750 uid 10001 (uid образа notekeeper, SPEC §6).

Проверка без раскрытия значений:

```bash
ssh vpsqa 'ls -l /opt/vpsqa/secrets /opt/vpsqa/configs/vlooper'
```

## Чего не делаем

- Не коммитим `vault.yml` — ни plaintext, ни шифртекст: он в `.gitignore`. В git меняется
  только `vault.example.yml` с плейсхолдерами.
- Не передаём значения в чат, PR, коммиты и issue — ни полностью, ни частями.
- Не генерируем секреты на хосте «на месте»: источник один — vault. `telegram_owner_ids`
  лишь раскладывается в разные форматы файлов.
- Не храним пароль vault в репо, на VPS, в CI и в переменных окружения сервисов.
