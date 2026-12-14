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
| Не-секретные константы | `ansible/group_vars/all.yml` (версии, пути, логины, лимиты vlooper, список включённых приложений `vpsqa_enabled_apps`) |
| Материализованные файлы на хосте | `/opt/vpsqa/.env`, `/opt/vpsqa/configs/**`, `/opt/vpsqa/secrets/**`, `/root/.ssh/vpsqa_deploy_ed25519` |

`vault.example.yml` лежит рядом с `vault.yml` и подхватывается Ansible как переменные с
плейсхолдерами. Реальный `vault.yml` перекрывает значения. Роль `files` проверяет
общие ключи и ключи приложений из `vpsqa_enabled_apps`; ключ выключенного приложения
может остаться `CHANGE_ME`. Сейчас в `vpsqa_enabled_apps` только `vlooper`.

## Что нужно сейчас (только vlooper)

- `telegram_owner_ids`.
- Пароли PostgreSQL: `postgres_password`, `smlq_db_password`,
  `notekeeper_db_password`, `vpsqa_db_password`, `vlooper_db_password` — их требуют
  compose и инициализация четырёх БД, даже пока приложения этих БД не запущены.
- `vpsqa_deploy_key` — read-only deploy key репозитория `ai-warevo/vpsqa`.
- `vlooper_db_dsn` (пароль совпадает с `vlooper_db_password`).
- `vlooper_tg_bot_token`, `vlooper_gh_token_engineer`, `vlooper_gh_token_reviewer`,
  `deepseek_api_key`.

Остальные ключи шаблона (smlq, notekeeper, aw_devops_bot, tg-ws-proxy, `vault_deploy_key`,
`smlq_db_dsn`) можно оставить `CHANGE_ME` до включения соответствующего приложения.
Они не попадут в `.env`/конфиги, пока приложение выключено.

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
  `ADMIN_TG_ID`, `TG_CHAT_ID` vlooper и `husband_user_id` smlq).
- Пароли PostgreSQL и DSN: сейчас `vlooper_db_dsn`; `smlq_db_dsn` — когда включён smlq.
  Пароль внутри DSN должен совпадать с `vlooper_db_password` / `smlq_db_password`; роль
  `files` проверяет это литерально. Используйте URL-безопасные пароли (например,
  `openssl rand -hex 32`), иначе символы вроде `@`, `/`, `#` придётся percent-кодировать
  в DSN.
- Секреты vlooper (Telegram, оба GitHub-токена, ключ DeepSeek) — нужны сейчас. Секреты
  smlq, notekeeper, `aw_devops_bot`, `tg-ws-proxy` — при включении соответствующих
  приложений.
- Приватные deploy-ключи:
  - `vpsqa_deploy_key` — read-only deploy key репозитория `ai-warevo/vpsqa`; плейбук
    кладёт его в `/root/.ssh/vpsqa_deploy_ed25519` и им роль `compose` тянет код.
    Нужен сейчас.
  - `vault_deploy_key` — deploy key приватного vault-репозитория notekeeper; плейбук
    кладёт его в `/opt/vpsqa/secrets/vault_ed25519`. Нужен при включении notekeeper.

Deploy-ключи создаются владельцем один раз на control-машине (приватная часть — только
в vault, публичная — в настройках репозитория GitHub):

```bash
ssh-keygen -t ed25519 -N "" -C "vpsqa-deploy" -f ~/.ssh/vpsqa_deploy_ed25519
ssh-keygen -t ed25519 -N "" -C "vault-deploy" -f ~/.ssh/vault_deploy_ed25519
```

Публичный `vpsqa_deploy_ed25519.pub` — в Deploy keys репозитория `ai-warevo/vpsqa` с
read-only. Публичный `vault_deploy_ed25519.pub` — в Deploy keys приватного vault-репозитория
с правом записи (когда включается notekeeper). Приватные ключи вставляются в
`vpsqa_deploy_key` и `vault_deploy_key` через `make vault-edit`.

## Материализовать на хост

```bash
make deploy HOST=vpsqa                    # полный прогон: хост + репозиторий + секреты + compose
make secrets HOST=vpsqa ARGS=--ask-vault-pass   # только секреты/конфиги (роль files, без git/compose)
```

Роль `files` пишет только после проверок:

| Файл | Режим | Владелец | Кто читает |
| --- | --- | --- | --- |
| `/opt/vpsqa/.env` | 0600 | 10001:10001 | compose (root), `aw_devops_bot` (uid 10001) |
| `/opt/vpsqa/configs/smlq/config.json` | 0600 | 10001:10001 | `smlq_sfw` (uid 10001), только при включённом smlq |
| `/opt/vpsqa/configs/vlooper/env` | 0600 | root | compose `env_file` |
| `/opt/vpsqa/configs/vlooper/squid.conf` | 0644 | root | `vlooper-egress` |
| `/opt/vpsqa/secrets/vault_ed25519` | 0600 | 10001:10001 | `notekeeper-mcp`, только при включённом notekeeper |
| `/opt/vpsqa/secrets/deepseek_api_key` | 0600 | root | OpenCode probe (RUNBOOK шаг 8) |
| `/root/.ssh/vpsqa_deploy_ed25519` | 0600 | root | git в роли `compose` |

`vault_deploy_key`, `vpsqa_deploy_key` и `deepseek_api_key` пишутся с `no_log`; значения не печатаются.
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
