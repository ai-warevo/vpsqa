# RUNBOOK — воспроизводимый прогон

Одна последовательность от пустой рабочей машины до настроенного хоста. В каждом шаге:
команда → ожидаемый вывод → проверка. Ручных действий **на сервере** нет; единственный
человеческий ввод — пароль root из панели провайдера (шаг 1), пароль ansible-vault и
значения секретов в vault (шаг 4).

Рабочая машина: WSL/ноутбук с доступом к GitHub и к VPS.
Сервер: [HOSTING.md](HOSTING.md) — провайдер, железо и альтернативы.

## Статус шагов

| Шаг | Что делает | Состояние |
| --- | --- | --- |
| 1 | SSH-доступ по ключу + алиас `vpsqa` | готово у владельца |
| 2 | Клон репозитория на рабочую машину | готово 2026-12-14 |
| 3 | `ansible-core` + коллекция `community.general` | готово 2026-12-14 (`core 2.21.7`) |
| 4 | Vault: общие ключи и ключи активных приложений (сейчас vlooper) | в работе: нужны пароли PostgreSQL, `vlooper_db_dsn` и секреты vlooper |
| 5 | Полный деплой: `make deploy HOST=vpsqa` | ещё не выполнялся; до 1.4 хост поднимался старым `site.yml` (роли base/docker/host/ufw) |
| 6 | Повторный `make deploy`: `changed=0` | ждёт шага 5 |
| 7 | Проверка хоста и стека по контракту | ждёт шага 5 |
| 8 | Phase 0 spike OpenCode (vlooper) | готово 2026-12-14 |

Шаги 5–7 объединяют первый деплой, идемпотентность и проверку: с 1.4 `site.yml` сам
материализует секреты, клонирует код и поднимает compose.

## Шаг 1. SSH-доступ с рабочей машины (один раз)

```bash
VPS_IP="<IPv4 сервера>"
mkdir -p ~/.ssh && chmod 700 ~/.ssh
ssh-keygen -t ed25519 -f ~/.ssh/id_ed25519_vpsqa -C "vpsqa" -N ""
ssh-copy-id -i ~/.ssh/id_ed25519_vpsqa.pub "root@${VPS_IP}"   # один раз спросит пароль root из панели
cat <<EOF >> ~/.ssh/config

Host vpsqa
    HostName ${VPS_IP}
    User root
    IdentityFile ~/.ssh/id_ed25519_vpsqa
    IdentitiesOnly yes
EOF
chmod 600 ~/.ssh/config
```

Проверка:

```bash
ssh vpsqa 'uname -m; . /etc/os-release && echo "$PRETTY_NAME"'
```

Ожидаемо: `x86_64`, `Ubuntu 26.04 LTS`. Детали, второй (агентский) ключ, ротация — [SSH.md](SSH.md).

## Шаг 2. Клон репозитория

```bash
git clone https://github.com/ai-warevo/vpsqa.git ~/vpsqa
cd ~/vpsqa
```

Проверка: `git log --oneline -1` печатает коммит, `ls` — `Makefile`, `ansible/`, `docs/`.
Код, который попадёт на хост, должен быть в `origin/main`.

## Шаг 3. Ansible на рабочей машине (один раз)

```bash
bash scripts/control-machine-setup.sh
```

Ставит `ansible-core` (через `uv`/`pipx`/`apt` — что найдётся), коллекцию `community.general`,
и прогоняет `--syntax-check`. Проверка: в конце печатается `playbook: site.yml` и
`playbook: secrets.yml` без ошибок.

Если `make` не установлен, скрипт об этом скажет: `sudo apt-get install -y make`.

## Шаг 4. Vault

`vault.yml` живёт только локально на control-машине (в `.gitignore`); в git — лишь
шаблон `vault.example.yml` с `CHANGE_ME`.

```bash
EDITOR=nano make vault-new     # только если vault.yml ещё нет; иначе пропустить
EDITOR=nano make vault-edit    # ключи активных приложений и общие
```

Сейчас в `vpsqa_enabled_apps` только `vlooper`, поэтому обязательны:

- Telegram user id владельца (`telegram_owner_ids`), пять паролей PostgreSQL и
  `vlooper_db_dsn`.
- Секреты vlooper: Telegram-токен, оба GitHub-токена, ключи провайдеров DeepSeek/TokenPlan/Z.AI.

Отдельный deploy-ключ для клонирования `vpsqa` не нужен: репозиторий публичный, роль
`compose` клонирует его по HTTPS. Deploy keys в организации `ai-warevo` отключены.

Остальные секреты шаблона (smlq, notekeeper, `aw_devops_bot`, `tg-ws-proxy`,
`vault_deploy_key`, `smlq_db_dsn`) можно оставить `CHANGE_ME`: пока приложение
выключено, роль `files` их не требует и не материализует. Как создать deploy-ключ для
vault-репозитория и куда положить публичную часть — [SECRETS.md](SECRETS.md).

Проверка (локально; вывод не вставляй в чат и PR):

```bash
ansible-vault view ansible/group_vars/all/vault.yml   # спросит пароль; без пароля не читается
```

Пароль vault сохрани в менеджере паролей. Значения не должны попадать в переписку,
коммиты и PR.

## Шаг 5. Полный деплой

### Сначала опубликуй образ vlooper

Сервис `vlooper` тянет `ghcr.io/ai-warevo/vlooper:${VLOOPER_VERSION}` (сейчас `2.0.1`).
Это отдельный репозиторий `vlooper`, не `vpsqa`:

1. На `origin/main` репозитория `vlooper` должен быть `VERSION` и workflow
   `on_wfd__release`.
2. Запусти в GitHub Actions `on_wfd__release` из ветки `main`; workflow соберёт образ,
   прогонит smoke и запушит `2.0.1` и `latest`.
3. Сделай пакет `ghcr.io/ai-warevo/vlooper` публичным в Package settings. Без этого
   VPS не сможет его скачать без логина.
4. Проверь pull на control-машине (можно без `docker login ghcr.io`):
   `docker run --rm --entrypoint sh ghcr.io/ai-warevo/vlooper:2.0.1 -c 'opencode --version && python -c "import vlooper"'`.

Пока пакет не опубликован, `docker compose up` упадёт на `pull access denied` — это не
ошибка vpsqa.

### Деплой хоста и стека

```bash
make deploy HOST=vpsqa
```

Команда спросит пароль vault. Что произойдёт: роль `base` (пакеты, fail2ban, swap),
`docker` (Engine + daemon.json), `ufw` (22 + 9999), `files` (каталоги, секреты, `.env`,
`configs/vlooper/env`, `squid.conf`), `cron` (бэкап 04:00) и
`compose` (git-клон/обновление `/opt/vpsqa` и `docker compose up -d`).

Ожидаемо: recap без `failed>0`; `postgres`, `docker-socket-proxy`, `vlooper` и
`vlooper-egress` подняты; `vlooper` healthy. На существующем хосте с каталогами от
1.1–1.3 роль `compose` сама добавляет git-метаданные и origin, поэтому руками
`/opt/vpsqa` удалять не нужно.

Если ssh просит пароль вместо ключа — `make deploy HOST=vpsqa ASK=-k`.
Если упало на проверке vault, значит в локальном `vault.yml` не заполнен обязательный
ключ активного приложения или `vlooper_db_dsn` не содержит `vlooper_db_password`:
дополни `vault.yml` и повтори.

## Шаг 6. Идемпотентность (обязательный чек)

```bash
make deploy HOST=vpsqa
```

Ожидаемо: `changed=0` и `failed=0`. Любой `changed` — повод разобраться, что расходится
с кодом. Первый прогон после 1.4 почти наверняка будет с изменениями; это нормально.

## Шаг 7. Проверка хоста и стека по контракту

Read-only проверки на сервере; секретные файлы не печатаем.

```bash
ssh vpsqa 'set -e
cd /opt/vpsqa
docker compose ps
git log --oneline -1
systemctl is-active docker fail2ban cron
ufw status | head -8
stat -c "%a %U:%G %n" \
  /opt/vpsqa /opt/vpsqa/secrets /opt/vpsqa/configs/vlooper /opt/vpsqa/backups /opt/vpsqa/vault \
  /opt/vpsqa/.env /opt/vpsqa/configs/vlooper/env /opt/vpsqa/configs/vlooper/squid.conf
cat /etc/cron.d/vpsqa-backup'
```

Ожидаемо: `postgres` healthy, `docker-socket-proxy` Up, `vlooper` healthy,
`vlooper-egress` Up; `/opt/vpsqa` — git-клон; сервисы `docker`, `fail2ban`, `cron`
активны; UFW разрешает только 22 и 9999; `vlooper` обслуживает `:8090/health` и
`:8090/metrics` внутри `vlooper_net`. `configs/vlooper/env` — `0600`; `.env`,
`squid.conf` и deploy-ключ на месте с режимами из [SECRETS.md](SECRETS.md). Каталог
`backups` и `.env` принадлежат uid `10001` (пользователи контейнеров по соглашению
стека). `configs/smlq/config.json` и `secrets/vault_ed25519` сейчас отсутствуют — их
приложения ещё не включены.

Проверка vlooper и egress (read-only; ответы без секретов):

```bash
ssh vpsqa 'cd /opt/vpsqa && docker compose exec -T vlooper curl -fsS --noproxy "*" http://127.0.0.1:8090/health'
ssh vpsqa 'cd /opt/vpsqa && docker compose exec -T vlooper curl -sS -o /dev/null -w "vlooper egress allowlist: %{http_code}\n" https://api.github.com/'
ssh vpsqa 'cd /opt/vpsqa && docker compose exec -T vlooper sh -c "curl --noproxy \"*\" -sS -m 5 -o /dev/null https://api.github.com/ && echo direct: reachable || echo direct: blocked"'
```

Ожидаемо: `/health` — `{"status": "ok"}`, через egress GitHub доступен, прямой запрос
заблокирован (внутренняя сеть без выхода). Если egress не работает, бот не сможет
общаться с Telegram, хотя `/health` останется зелёным.

Локальные проверки перед пушем (без VPS): `make check`, `ansible-lint ansible/`,
`squid -k parse` на `ansible/roles/files/files/squid.conf`, `git diff --check`.

## Шаг 8. Phase 0: контракт OpenCode на целевом хосте

```bash
ssh vpsqa 'curl -fsSL https://raw.githubusercontent.com/ai-vibeqodez/vlooper/spike/opencode-contract/scripts/spike-opencode.sh -o /tmp/spike.sh && bash /tmp/spike.sh'
```

Скрипт берёт ключ из `/opt/vpsqa/secrets/deepseek_api_key` (шаг 5), пинит
`@opencode/cli@2.5.1` и печатает: видимые deepseek-модели, типы событий NDJSON,
`cost`/`tokens`, продолжение сессии, поведение `SIGTERM`, работу `external_directory deny`,
модель эскалации. Артефакты — `/tmp/oc-spike/*.log`. Ввод ключа не требуется, если шаг 5
выполнен.

## Шаг 9. Дальше по PLAN.md

- 1.1–1.3 закрыты (2026-12-14): `.env.example`, `compose.yml` (`postgres` +
  `docker-socket-proxy`), Makefile-цели, `db/init/` (4 роли и 4 базы).
- 1.4 реализован локально 2026-12-14 (роли `base`/`docker`/`ufw`/`files`/`cron`/`compose`,
  `vault.example.yml`, `make deploy` с vault). Шаги 5–7 выше — его live-проверка;
  до её выполнения шаг не отмечен `[x]`.
- 1.5 в локальной версии поднимает только `vlooper` + `vlooper-egress` плюс инфраструктуру:
  `vpsqa_enabled_apps: [vlooper]`, остальные боты временно выключены. Для запуска нужен
  опубликованный образ `ghcr.io/ai-warevo/vlooper:2.0.1` (release workflow в репозитории
  `vlooper`, пакет public).
- Дальше — live 1.4/1.5, затем остальные боты, бэкапы и мониторинг по PLAN.md.

## Если что-то упало

1. Не править руками на сервере — это ломает воспроизводимость.
2. Прислать `recap`/фрагмент с `fatal:` — правка идёт в роль, затем шаг 5 повторяется.
3. Проверка после правки: шаги 5 и 6 (второй обязан дать `changed=0`).
