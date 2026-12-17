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
| 4 | Vault: общие ключи и ключи активных приложений (сейчас vlooper, huefy) | в работе: нужны пароли PostgreSQL, `vlooper_db_dsn` и секреты vlooper и huefy |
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

Сейчас в `vpsqa_enabled_apps` `vlooper`, `huefy`, `tg_ws_proxy` и `xray`, поэтому
обязательны:

- Telegram user id владельца (`telegram_owner_ids`), пять паролей PostgreSQL,
  `vlooper_db_dsn` и `huefy_bot_token`.
- Секреты vlooper: Telegram-токен, оба GitHub-токена, ключи провайдеров DeepSeek/TokenPlan/Z.AI.
- Секрет huefy: токен отдельного Telegram-бота от @BotFather. Не используй токен
  vlooper и останови локальный экземпляр huefy с тем же токеном перед деплоем — иначе
  Telegram long polling вернёт 409.
- Секреты `aw_devops_bot`: `aw_devops_bot_token` (отдельный бот) и
  `aw_devops_bot_password` (не короче 16 символов). Бот ставится всегда, поэтому ключи
  обязательны уже сейчас; пароль не должен повторять пароль vault.
- Прокси для телефона (`tg_ws_proxy`, `xray`): `vps_public_ip`, `tg_ws_proxy_secret`
  (32 hex), `xray_vless_uuid`, `xray_reality_private_key`, `xray_reality_public_key`,
  `xray_reality_short_id`, `xray_reality_sni` (домен без схемы/порта; критерии —
  SPEC §11.1).

Отдельный deploy-ключ для клонирования `vpsqa` не нужен: репозиторий публичный, роль
`compose` клонирует его по HTTPS. Deploy keys в организации `ai-warevo` отключены.

Остальные секреты шаблона (smlq, notekeeper, `vault_deploy_key`, `smlq_db_dsn`) можно
оставить `CHANGE_ME`: пока приложение выключено, роль `files` их не требует и не
материализует. Как создать deploy-ключ для vault-репозитория и куда положить публичную
часть — [SECRETS.md](SECRETS.md). Проверка обоих прокси — шаг 10.

Проверка (локально; вывод не вставляй в чат и PR):

```bash
ansible-vault view ansible/group_vars/all/vault.yml   # спросит пароль; без пароля не читается
```

Пароль vault сохрани в менеджере паролей. Значения не должны попадать в переписку,
коммиты и PR.

## Шаг 5. Полный деплой

### Сначала опубликуй образы vlooper и huefy

Сервис `vlooper` тянет `ghcr.io/ai-warevo/vlooper:${VLOOPER_VERSION}` (сейчас `2.0.13`),
`huefy-bot` — `ghcr.io/ai-warevo/huefy-bot:${HUEFY_VERSION}` (сейчас `0.1.0`).
Это отдельные репозитории, не `vpsqa`.

Для `vlooper`:

1. На `origin/main` репозитория `vlooper` должен быть `VERSION` и workflow
   `on_wfd__release`. Сборка идёт из `ghcr.io/ai-warevo/ci-cpp23:gcc-15-clang-22`;
   сначала опубликуй этот образ workflow `on_wfd__docker_build_cpp23` в `template_cpp`,
   если его ещё нет или он устарел.
2. Запусти в GitHub Actions `on_wfd__release` из ветки `main`; workflow соберёт образ,
   прогонит smoke и запушит `2.0.13` и `latest`.
3. Сделай пакет `ghcr.io/ai-warevo/vlooper` публичным в Package settings. Без этого
   VPS не сможет его скачать без логина.
4. Проверь pull на control-машине (можно без `docker login ghcr.io`):
   `docker run --rm --entrypoint sh ghcr.io/ai-warevo/vlooper:2.0.13 -c 'opencode --version && python -c "import vlooper"'`.

Для `huefy`:

1. На `origin/main` репозитория `huefy` должны быть `VERSION` и workflow
   `on_wfd__release`.
2. Запусти `on_wfd__release` из ветки `main`; workflow соберёт `Dockerfile.bot`,
   прогонит smoke под uid `10001` и запушит `0.1.0` и `latest`.
3. Сделай пакет `ghcr.io/ai-warevo/huefy-bot` публичным в Package settings.
4. Проверь pull на control-машине:
   `docker run --rm --entrypoint sh ghcr.io/ai-warevo/huefy-bot:0.1.0 -c 'python -c "import huefy_bot, huefy_core"'`.

Модель huefy в образ не входит: роль `files` скачает GGUF из закреплённой ревизии HF в
`/opt/vpsqa/models/huefy/huefy.q4_k_m.gguf` при первом деплое (около 380 МБ). Хост должен
иметь доступ к `huggingface.co`.

Пока пакет не опубликован, `docker compose up` упадёт на `pull access denied` — это не
ошибка vpsqa.

### Соберите бинарь бота (на control-машине)

`make deploy` не компилирует Rust и не ставит тулчейн на VPS. На control-машине нужен
Rust 1.96+ (проверено на 1.100.1); перед первым деплоем и после изменений в `bot/`:

```bash
make bot-check                     # fmt + clippy + тесты
make bot-build                     # bot/target/release/aw-devops-bot
```

Если бинаря нет, роль `aw_devops_bot` упадёт до изменений на сервере с подсказкой
`make bot-build`.

### Деплой хоста и стека

```bash
make deploy HOST=vpsqa
```

Команда спросит пароль vault. Что произойдёт: роль `base` (пакеты, fail2ban, swap),
`docker` (Engine + daemon.json), `ufw` (22 + 9999 + 443), `files` (каталоги, секреты,
`.env`, `configs/vlooper/env`, `configs/huefy/env`, `squid.conf`, модель huefy; при
включённом `xray` — `configs/xray/config.json`), `cron`
(бэкап 04:00), `compose` (git-клон/обновление `/opt/vpsqa` и
`docker compose up -d --remove-orphans`) и `aw_devops_bot` (бинарь, config, systemd unit).

Ожидаемо: recap без `failed>0`; `postgres`, `vlooper`, `vlooper-egress`, `huefy-llama` и
`huefy-bot` подняты; `vlooper` и `huefy-llama` healthy; `systemctl is-active aw_devops_bot`
= `active`. На существующем хосте с каталогами от 1.1–1.3 роль `compose` сама добавляет
git-метаданные и origin, поэтому руками `/opt/vpsqa` удалять не нужно. `--remove-orphans`
удаляет старые контейнеры выключенных сервисов на первом прогоне.

Если ssh просит пароль вместо ключа — `make deploy HOST=vpsqa ASK=-k`.
Если упало на проверке vault, значит в локальном `vault.yml` не заполнен обязательный
ключ активного приложения или `vlooper_db_dsn` не содержит `vlooper_db_password`:
дополни `vault.yml` и повтори. Если упало скачивание модели — проверь доступ хоста к
`huggingface.co` и SHA-256 из `vars.yml`.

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
systemctl is-active docker fail2ban cron aw_devops_bot
ufw status | head -8
stat -c "%a %U:%G %n" \
  /opt/vpsqa /opt/vpsqa/secrets /opt/vpsqa/configs/vlooper /opt/vpsqa/configs/huefy \
  /opt/vpsqa/configs/xray /opt/vpsqa/models/huefy /opt/vpsqa/backups /opt/vpsqa/vault \
  /etc/aw-devops-bot /etc/aw-devops-bot/config.json /usr/local/bin/aw-devops-bot \
  /opt/vpsqa/.env /opt/vpsqa/configs/vlooper/env /opt/vpsqa/configs/huefy/env \
  /opt/vpsqa/configs/vlooper/squid.conf /opt/vpsqa/models/huefy/huefy.q4_k_m.gguf
cat /etc/cron.d/vpsqa-backup'
```

Ожидаемо: `postgres` healthy, `vlooper` healthy, `vlooper-egress` Up, `huefy-llama`
healthy, `huefy-bot` Up; `/opt/vpsqa` — git-клон; сервисы `docker`, `fail2ban`, `cron`,
`aw_devops_bot` активны; UFW разрешает только 22, 9999 и 443; `vlooper` обслуживает
`:8090/health` и `:8090/metrics` внутри `vlooper_net`. `configs/vlooper/env` и
`configs/huefy/env` — `0600`; `.env`, `squid.conf`, модель huefy на месте с режимами из
[SECRETS.md](SECRETS.md). `/etc/aw-devops-bot` — `0700 root:root`,
`/etc/aw-devops-bot/config.json` — `0600 root:root`, `/usr/local/bin/aw-devops-bot` —
`0755 root:root`. Каталог `backups` и `.env` принадлежат uid `10001` (пользователи
контейнеров по соглашению стека). `configs/smlq/config.json`, `secrets/vault_ed25519` и
`configs/xray/config.json` сейчас отсутствуют — их приложения ещё не включены.

Проверка vlooper и egress (read-only; ответы без секретов):

```bash
ssh vpsqa 'cd /opt/vpsqa && docker compose exec -T vlooper curl -fsS --noproxy "*" http://127.0.0.1:8090/health'
ssh vpsqa 'cd /opt/vpsqa && docker compose exec -T vlooper sh -c "conan --version && conan remote list"'
ssh vpsqa 'cd /opt/vpsqa && docker compose exec -T vlooper curl -sS -o /dev/null -w "vlooper egress allowlist: %{http_code}\n" https://api.github.com/'
ssh vpsqa 'cd /opt/vpsqa && docker compose exec -T vlooper sh -c "curl --noproxy \"*\" -sS -m 5 -o /dev/null https://api.github.com/ && echo direct: reachable || echo direct: blocked"'
```

Ожидаемо: `/health` — `{"status": "ok"}`, через egress GitHub доступен, прямой запрос
заблокирован (внутренняя сеть без выхода). Если egress не работает, бот не сможет
общаться с Telegram, хотя `/health` останется зелёным.

Кэш Conan живёт в named volume `vpsqa_vlooper_conan` и наполняется при первой сборке
зависимостей. Образ не засевает его пакетами: он задаёт только каталог и права. Volume
переживает рестарты, задачи и обновления образа; удаление volume сбрасывает кэш, после
чего следующий build соберёт зависимости заново (первый build будет дольше):

```bash
docker compose --env-file .env down
docker volume rm vpsqa_vlooper_conan
docker compose --env-file .env up -d
```

Компиляторный кэш ccache живёт в `vpsqa_vlooper_ccache` → `/opt/ccache`; образ задаёт
`CCACHE_DIR`, CMake launcher'ы и `/etc/ccache.conf` (20 GiB, LRU, сжатие). Каждый
task-workspace получает свой `CCACHE_BASEDIR`, поэтому одинаковые объекты
переиспользуются между разными задачами, хотя пути workspace'ов различаются. Volume
переживает рестарты и обновления образа; сброс — как у Conan: остановить stack, удалить
`vpsqa_vlooper_ccache`, поднять снова.

Проверить статистику можно через `docker compose --env-file .env exec -T vlooper ccache -s`.

Проверка huefy (read-only; без секретов):

```bash
ssh vpsqa 'cd /opt/vpsqa && sha256sum /opt/vpsqa/models/huefy/huefy.q4_k_m.gguf'
ssh vpsqa 'cd /opt/vpsqa && docker compose exec -T huefy-llama curl -fsS http://127.0.0.1:8080/health'
ssh vpsqa 'cd /opt/vpsqa && docker compose exec -T huefy-bot python -c "import urllib.request; print(urllib.request.urlopen(\"http://huefy-llama:8080/health\").read().decode())"'
ssh vpsqa 'cd /opt/vpsqa && docker compose port huefy-llama 8080'
```

Ожидаемо: SHA-256 совпадает с `huefy_model_sha256` из `vars.yml`; оба health-запроса
возвращают `{"status":"ok"}`; `docker compose port` печатает пустую строку. Затем
вручную напиши боту в личку и проверь `/chance`, `/mute`, `/unmute` в группе; для групп
в @BotFather должен быть выключен Group Privacy. Для huefy нет HTTP-health: признак
готовности — контейнер Up и ответ в Telegram.

Проверка `aw_devops_bot` (read-only; значения не печатать):

```bash
ssh vpsqa 'systemctl status aw_devops_bot --no-pager'
ssh vpsqa 'journalctl -u aw_devops_bot -n 20 --no-pager'
```

Ожидаемо: сервис `active (running)`; в журнале только generic-строки запуска/остановки
(`aw-devops-bot: started` / `stopped`). Токен, пароль, команды и вывод в журнале не
должны появляться.

Ручной smoke в Telegram (владелец, только личный чат): `/start`; неверный пароль; верный
пароль (сообщение с паролем исчезает); `id`; `false`; длинный вывод (приходит
`command-<message_id>.log`); `/lock`; после `/lock` команда снова просит пароль. С чужого
аккаунта и из группы бот должен молчать. После `systemctl restart aw_devops_bot` бот
снова заблокирован, старые Telegram-команды не выполняются.

Локальные проверки перед пушем (без VPS): `make check`, `make bot-check`,
`ansible-lint ansible/`, `squid -k parse` на `ansible/roles/files/files/squid.conf`,
`git diff --check`.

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

- 1.1–1.3 закрыты (2026-12-14): `.env.example`, `compose.yml`, Makefile-цели,
  `db/init/` (4 роли и 4 базы). Docker API-прокси удалён 2026-12-16.
- 1.4 реализован локально (роли `base`/`docker`/`ufw`/`files`/`cron`/`compose`/
  `aw_devops_bot`, `vault.example.yml`, `make deploy` с vault, prebuilt бинарь бота).
  Шаги 5–7 выше — его live-проверка; до её выполнения шаг не отмечен `[x]`.
- 1.5 в локальной версии поднимает `vlooper` + `vlooper-egress`, `huefy-bot` +
  `huefy-llama` и оба прокси (`tg_ws_proxy`, `xray`), плюс инфраструктуру, и ставит
  host-сервис `aw_devops_bot`: `vpsqa_enabled_apps: [vlooper, huefy, tg_ws_proxy, xray]`;
  `smlq` и `notekeeper` пока выключены. Для запуска нужны опубликованные образы
  `ghcr.io/ai-warevo/vlooper:2.0.13` и `ghcr.io/ai-warevo/huefy-bot:0.1.0`; модель huefy
  скачивается ролью `files` при деплое.
- Дальше — live 1.4/1.5, live-проверка прокси (шаг 10), затем остальные приложения,
  бэкапы и мониторинг по PLAN.md.

## Шаг 10. Прокси для телефона (PLAN 2.4/2.7)

Прокси добавлены в `compose.yml` и включены в `vpsqa_enabled_apps`; `make deploy` поднимает
их. Владелец на control-машине:

```bash
openssl rand -hex 16        # tg_ws_proxy_secret
docker run --rm ghcr.io/xtls/xray-core@sha256:9812e382e229e9ed63fd179bf1a4e3fe244c12ff3ae4fd8128745d79c87575ab uuid
docker run --rm ghcr.io/xtls/xray-core@sha256:9812e382e229e9ed63fd179bf1a4e3fe244c12ff3ae4fd8128745d79c87575ab x25519
openssl rand -hex 8         # xray_reality_short_id
```

В `make vault-edit` внести (в чат не вставлять): `tg_ws_proxy_secret`, `vps_public_ip`,
`xray_vless_uuid`, `xray_reality_private_key`, `xray_reality_public_key` (публичный ключ
из вывода `x25519`), `xray_reality_short_id`, `xray_reality_sni`. SNI — домен без схемы/порта,
выбранный по критериям SPEC §11.1 (TLS 1.3 + H2 + X25519MLKEM768, без редиректа,
желательно не общий CDN). Перед деплоем проверить, что провайдер пропускает
443/tcp и порт свободен, а SNI проходит критерии.

После `make deploy`:

```bash
make xray-link                                  # пароль vault; ссылка — секрет
ssh vpsqa 'cd /opt/vpsqa && docker compose ps xray tg_ws_proxy'
ssh vpsqa 'cd /opt/vpsqa && docker compose port xray 443 && docker compose port tg_ws_proxy 1443'
ssh vpsqa 'cd /opt/vpsqa && docker compose run --rm --no-deps xray run -test -c /usr/local/etc/xray/config.json'
```

Ожидаемо: оба Up; порты `0.0.0.0:443` и `0.0.0.0:9999`; `xray run -test` без ошибок.
Ссылку `make xray-link` импортировать в OneXray (App Store, iOS 16+) и включить
системный VPN; в Chrome `ifconfig.me` показывает IPv4 VPS. Telegram — по ссылке из
[PROXY_TGWS.md](PROXY_TGWS.md) (публичный IPv4, 9999, секрет с `dd`). При включённом
OneXray MTProto-прокси в Telegram лучше не включать.

## Если что-то упало

1. Не править руками на сервере — это ломает воспроизводимость.
2. Прислать `recap`/фрагмент с `fatal:` — правка идёт в роль, затем шаг 5 повторяется.
3. Проверка после правки: шаги 5 и 6 (второй обязан дать `changed=0`).
