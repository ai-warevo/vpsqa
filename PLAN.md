# PLAN.md — `vpsqa`: как идём до прода (пошагово)

> Контракт результата — [SPEC.md](SPEC.md) («что»). Этот файл — порядок работ («как»).
> Выполненный шаг помечается `[x]`. Текущее состояние — по чекбоксам ниже.
> Нумерация ссылок на задачи соседних репо (S1–S5, N1–N8, V1–V2) — по SPEC.md §13.
> `vlooper` — отдельный репозиторий со своим контрактом; здесь только его деплой
> (`SPEC.md` §2–4) и зависимости (V1–V2 в §13).

---

## Фаза 0 — внешние зависимости (параллельно, блокируют Фазы 2–3)

- [x] **0.1. VPS получен и доступен.** Куплен 2026-12-14; провайдер, площадка, железо, порты, результаты проверки и альтернативы — [docs/HOSTING.md](docs/HOSTING.md).
  Исполнитель: ты.
  *Проверка:* `ssh root@<VPS_IP>`; параметры хоста, порты и исходящие — по [docs/HOSTING.md](docs/HOSTING.md); бэкапы провайдера включены.
- [ ] **0.2. smlq_sfw: задачи S1–S3** (PG-бэкенд, `llm.api_key`, prod-конфиг под внешний API) — в соседнем репо.
  *Проверка:* релиз smlq_sfw в GHCR с этими изменениями (`ghcr.io/ai-warevo/smlq_sfw:<новый VERSION>`), `/metrics` отдаёт `storage_*`-гейджи, `config.prod.json.example` содержит `storage.dsn` и `api_key`.
- [ ] **0.3. notekeeper: задачи N1–N8** — контракт в SPEC §13, промпт агенту — из SPEC, не из истории чата.
  *Проверка:* `ghcr.io/ai-warevo/notekeeper-mcp` и `notekeeper-bot` существуют, **public**, есть теги `latest` и голый semver; анонимный `curl` manifest = 200; `test_019`/`test_021` зелёные; бот отдаёт `/health` и `/metrics` на одном порту 8080.
- ~~0.4. restic→S3~~ — снято решением владельца 2026-12-14: offsite-бэкапы не делаем.
- [ ] **0.5. vlooper: V1 (релиз в GHCR).**
  *Файлы:* в репо vlooper — release-воркфлоу по образцу notekeeper (`VERSION`, образ `ghcr.io/ai-warevo/vlooper:{<ver>,latest}`), пакет **public** после первого пуша.
  *Сделано локально:* `VERSION` = `2.0.10`, `.github/workflows/on_wfd__release.yml` (сборка, smoke, push только после smoke). 2.0.1 добавил `aiogram[proxy]`; метрики SPEC §15 вошли в 2.0.10. Осталось: push в `main`, ручной запуск workflow, проверить, что пакет public.
  *Проверка:* анонимный `curl` manifest `ghcr.io/ai-warevo/vlooper:latest` = 200; `docker run --rm --entrypoint sh ghcr.io/ai-warevo/vlooper:<ver> -c 'opencode --version && python -c "import vlooper; import vlooper.__main__"'` отвечает.
- [ ] **0.6. huefy: H1 (релиз в GHCR).**
  *Файлы:* в репо huefy — `VERSION`, `on_wfd__release.yml`, образ `ghcr.io/ai-warevo/huefy-bot:{<ver>,latest}`, пакет **public** после первого пуша. Модель в образ не входит.
  *Сделано локально:* `VERSION` = `0.1.0`, сборка `Dockerfile.bot` с pinned base, non-root uid 10001, smoke под read-only контейнером, push только после smoke. Осталось: push в `main`, ручной запуск workflow, проверить, что пакет public.
  *Проверка:* `docker run --rm --entrypoint sh ghcr.io/ai-warevo/huefy-bot:0.1.0 -c 'python -c "import huefy_bot, huefy_core"'`; vpsqa скачивает модель по pinned SHA и поднимает `huefy-llama`.

---

## Фаза 1 — каркас репо, хост-инфраструктура, БД

- [x] **1.1. Скелет репо.**
  *Файлы:* `README.md`, `AGENTS.md` (правила по образцу соседних репо), `.gitignore` (`.env`, `configs/`, `secrets/`, `backups/`, `vault/`, `ansible/inventory.ini`, `*.vault-pass`), `.env.example` (полный контракт — SPEC §8, плейсхолдеры).
  *Зависит от:* —.
  *Проверка:* `git status` не показывает секреты-кандидаты; состав ключей `.env.example` == SPEC §8 (сверка глазами/скриптом в `make check`).
  *Сделано 2026-12-14:* `.env.example` по SPEC §8; `scripts/check-env-example.sh` сверяет состав и вызывается из `make check`. При переходе на host-бота 2026-12-16 удалены `AW_DEVOPS_BOT_TOKEN` и `ADMIN_TG_ID`; после подготовки Xray/прокси добавлены `XRAY_PORT` и общий `VPS_PUBLIC_IP` вместо `TG_PROXY_PUBLIC_IP` — сейчас 26 ключей.
- [x] **1.2. Базовый compose + Makefile.**
  *Файлы:* `compose.yml` (сервисы `postgres`, `vlooper`, `vlooper-egress`, `huefy-llama`, `huefy-bot`; сети `vpsqa_net`, `vlooper_net` (`internal: true`), `egress_net`, `huefy_net`, `tgws_net`; `name: vpsqa`; **без** `ports:`), `Makefile` (цели: `deploy up down ps logs pull backup restore check bot-build bot-check`).
  *Зависит от:* 1.1.
  *Проверка:* `make check` → `docker compose config -q` ок; локальный `docker compose up -d` поднимает текущие сервисы; `docker.sock` не смонтирован ни в один контейнер; в `vlooper_net` нет выхода наружу.
  *Сделано:* compose без Docker API-прокси и без `docker-socket-proxy`; Makefile-цели `deploy up down ps logs pull backup restore check bot-build bot-check` и `ENV_FILE`; `backup`/`restore` пока завершаются понятной ошибкой до Фазы 4. Исторические проверки socket-proxy (`_ping`, `/containers/json`, `exec`=403) удалены вместе с сервисом.
- [x] **1.3. Инициализация БД.**
  *Файлы:* `db/init/01-roles.sh` (4 роли, пароли из env), `db/init/02-databases.sh` (4 БД, `CREATE EXTENSION vector` в `smlq_db` и `notekeeper_db`) — см. SPEC §7.
  *Зависит от:* 1.2.
  *Проверка:* `docker compose exec -T postgres psql -U postgres -c '\du'` → 4 роли без суперправ; `\l` → `smlq_db`, `notekeeper_db`, `vpsqa_db`, `vlooper_db`; в `smlq_db` и `notekeeper_db` — `SELECT extname FROM pg_extension WHERE extname='vector'` возвращает строку.
  *Сделано 2026-12-14:* `db/init/01-roles.sh` и `db/init/02-databases.sh`, маунт `./db/init:/docker-entrypoint-initdb.d:ro` в `postgres`. Роли `LOGIN`, без `SUPERUSER`/`CREATEDB`/`CREATEROLE`; пароли читает psql через `\getenv`, в argv не попадают. Проверено на чистом `pg_data` через entrypoint: 4 роли, 4 БД с владельцами, `vector` в `smlq_db` и `notekeeper_db`, вход каждой роли по TCP; повторный запуск скриптов идемпотентен. `make check` и `shellcheck` зелёные.
- [ ] **1.4. Ansible-провижининг + секреты.**
  *Файлы:* `ansible/inventory.example.ini` (host, ssh user/key), `ansible/site.yml` (base packages, Docker Engine, `/etc/docker/daemon.json` json-file 10m×3, UFW: только 22 + `${TG_PROXY_PORT}` + `${XRAY_PORT}` (9999/443), fail2ban, каталоги `/opt/vpsqa/{configs/smlq,configs/vlooper,configs/xray,secrets,vault,backups}` с правами из SPEC §6, **клон репо `vpsqa` в `/opt/vpsqa` (git module; код compose/backup обновляется прогоном)**, cron `/etc/cron.d/vpsqa-backup` 04:00, `docker compose up -d --remove-orphans`, **host-роль `aw_devops_bot`** с заранее собранным бинарём и `/etc/aw-devops-bot/config.json`), `ansible/group_vars/all/vars.yml` (не-секретные переменные), `ansible/group_vars/all/vault.example.yml` (плейсхолдеры), локальный `ansible/group_vars/all/vault.yml` (ansible-vault, в `.gitignore`), `ansible/secrets.yml` (плейбук материализации), роли `ansible/roles/{base,docker,ufw,files,cron,compose,aw_devops_bot}`, `Makefile` цель `deploy` (`ansible-playbook -i ansible/inventory.ini ansible/site.yml --ask-vault-pass`). Плейбук материализует `.env`, `configs/smlq/config.json`, `configs/vlooper/env`, `configs/vlooper/squid.conf` (и `configs/xray/config.json` при включённом `xray`) из vault-переменных; значения на хосте не генерируются.
  *Зависит от:* 1.1, 0.1 (VPS), control-машина с `ansible-core` + коллекция `community.general`.
  *Сделано 2026-12-14 (локально, live-прогон не выполнялся):* роли `base` (в т.ч. fail2ban + sshd jail, обработчики), `docker` (обработчики, применение до compose), `ufw` (22 + `tg_proxy_port` + `xray_port`), `files` (каталоги/права, `.env`, `configs/vlooper/env`, `squid.conf`, deploy-ключ vault-репозитория для notekeeper; fail-fast по vault и DSN; с 2026-12-17 — Xray-проверки и шаблон `configs/xray/config.json` по флагу `xray`), `cron` (`/etc/cron.d/vpsqa-backup` 04:00, guard до 4.1), `compose` (adoption/git-клон и обновление `/opt/vpsqa`, `docker compose up -d --remove-orphans`), `aw_devops_bot` (копирует заранее собранный бинарь, пишет root-only config/unit, перезапускает сервис), `group_vars/all/vars.yml`, полный `vault.example.yml`, `make deploy` с `--ask-vault-pass`. `community.docker` не нужна: compose вызывается CLI. Локально: `make check` и `ansible-lint` — 0 нарушений; `squid -k parse` — ок; шаблоны отрендерены с фиктивными значениями, состав ключей `.env`/`configs/vlooper/env` совпадает с контрактами, проверка DSN падает при несовпадении пароля; `aw_devops_bot` собирается локально и проверяется `make bot-check`.
  *Отклонение (решение владельца 2026-12-14):* приложения кроме `vlooper` временно выключены через `vpsqa_enabled_apps: [vlooper]`; с 2026-12-16 добавлен `huefy`, с 2026-12-17 — `tg_ws_proxy` и `xray`. Секреты и конфиги `smlq` и `notekeeper` не требуются и не материализуются, но `aw_devops_bot` — host-сервис и ставится всегда: его токен и пароль обязательны в vault. `.env` сейчас 26 ключей; секреты выключенных приложений в нём пустые.
  *Изменение (2026-12-14):* Deploy keys в организации `ai-warevo` отключены. Репозиторий `vpsqa` публичный, поэтому `compose` клонирует его по HTTPS, а `vpsqa_deploy_key` удалён из шаблона vault, проверок и роли `files`.
  *Изменение (2026-12-17):* подготовлены оба телефоных прокси: `tg_ws_proxy` и `xray` в допустимых `vpsqa_enabled_apps`, общий `vps_public_ip`, `XRAY_PORT`, UFW 443, проверки/шаблон `configs/xray/config.json` и локальный `make xray-link` (читает vault, ссылку на хост не пишет). Сервисы добавлены в compose и включены (2026-12-17); live-проверка — шаги 2.4 и 2.7.
  *Проверка:* `ansible-lint` и `ansible-playbook --syntax-check` зелёные; на чистой машине прогон с паролем vault поднимает Docker/UFW/каталоги; повторный прогон — `changed=0`; `ansible-vault view` без пароля падает; `git grep` не находит значений; фейл-фаст для активных приложений при расхождении пароля DSN (сейчас `VLOOPER_DB_PASSWORD`); `configs/vlooper/env` — 0600; `squid -k parse` на конфиге проходит. *Осталось (владелец):* заполнить обязательные ключи vault, `make deploy HOST=vpsqa`, повторный прогон `changed=0`, проверки RUNBOOK шагов 5–7.
- [ ] **1.5. Первый подъём: инфраструктура, vlooper и huefy.**
  *Действие:* `make deploy HOST=<host>` (ansible-playbook) — ставит хост, поднимает `postgres`, `vlooper`, `vlooper-egress`, `huefy-llama` и `huefy-bot` и устанавливает host-сервис `aw_devops_bot`; `make up` — ручной compose для отладки.
  *Зависит от:* 1.2–1.4, **0.5** (публичный образ vlooper), **0.6** (публичный образ huefy), собранный `make bot-build`.
  *Проверка:* `docker compose ps` — postgres healthy, vlooper healthy, vlooper-egress Up, huefy-llama healthy, huefy-bot Up, других ботов нет; `systemctl is-active aw_devops_bot` = active; `pg_isready` внутри сети; vlooper отвечает на `:8090/health`; модель huefy совпадает по SHA; повторный `make deploy` — `changed=0`.

---

## Фаза 2 — сервисы приложений: секреты, конфиги, прокси, мониторинг

> Решение владельца 2026-12-14: первым приложением в 1.5 становится `vlooper`; с
> 2026-12-16 рядом с ним в стек добавлен `huefy` (модель на хосте, CPU-инференс).
> `smlq_sfw` и `notekeeper` временно выключены и включаются по одному после live-проверки.
> `tg_ws_proxy` и `xray` добавлены в compose и включены (2026-12-17); их live-проверка —
> шаги 2.4 и 2.7. `aw_devops_bot` — host-сервис и от этого списка не зависит. Шаги
> 2.1–2.7 остаются в силе для последующих включений.

- [ ] **2.1. smlq_sfw в стеке.**
  *Файлы:* `compose.yml` + сервис `smlq_sfw` (образ `${SMLQ_VERSION}`, `read_only: true` + tmpfs, `smlq_data:/var/lib/smlq`, маунт `configs/smlq/config.json:ro`, лимит 2G) — SPEC §4.
  *Зависит от:* 1.5, **0.2** (S1–S3: без PG-бэкенда и `api_key` деплой бессмыслен).
  *Проверка:* внутри сети `docker compose exec smlq_sfw curl -fsS http://127.0.0.1:9090/metrics | head` отвечает; логи показывают загруженный конфиг; health в состоянии starting (сессии ещё нет).
- [ ] **2.2. Первый QR-логин smlq (один раз, по SSH — SPEC §12).**
  *Действие:* `docker compose stop smlq_sfw && docker compose run --rm --no-deps -it smlq_sfw && docker compose up -d smlq_sfw`, отсканировать QR.
  *Зависит от:* 2.1.
  *Проверка:* `curl http://127.0.0.1:9090/health` внутри контейнера = `tg_health_authorized 1` + `tg_health_connected 1`; контейнер healthy.
- [ ] **2.3. notekeeper в стеке.**
  *Файлы:* `compose.yml` + `notekeeper-mcp` (vault bind `/opt/vpsqa/vault`, deploy key RO, `GIT_SSH_COMMAND` с known_hosts) + `notekeeper-bot` (env из `.env`), healthcheck'и — SPEC §4.
  *Зависит от:* 1.5, **0.3** (образы N1 public, один порт 8080 из N8), 1.3 (БД существует).
  *Проверка:* оба healthy; `curl :8080/health` и `curl :8080/metrics` внутри сети — 200; `curl :4242/health` — 200; в vault-репо появляется коммит синка (или `notekeeper_git_sync_total` в метриках); бот отвечает в Telegram вручную.
- [ ] **2.4. tg_ws_proxy.**
  *Файлы:* `compose.yml` + сервис `tg_ws_proxy` (`build: https://github.com/Flowseal/tg-ws-proxy.git#22e3bb111c68856f873bd1514be59afadc07e605`, сеть `tgws_net`, `ports: "${TG_PROXY_PORT:-9999}:1443"`, env из `.env`, `read_only` + tmpfs, `cap_drop: ALL`, `no-new-privileges`, лимит 256M), `vpsqa_enabled_apps` + `tg_ws_proxy` — SPEC §11.
  *Сделано локально (2026-12-17):* сервис добавлен в `compose.yml`, `tg_ws_proxy` включён в `vpsqa_enabled_apps`; осталась live-проверка на хосте.
  *Зависит от:* 1.4 (секрет `tg_ws_proxy_secret` и `vps_public_ip` в vault, UFW-правило).
  *Проверка:* `docker compose logs tg_ws_proxy | grep tg://proxy` — ссылка содержит **пинованный** секрет; `docker compose port tg_ws_proxy 1443` = `0.0.0.0:9999`; телефон подключается по `tg://proxy?server=<vps_public_ip>&port=9999&secret=dd<секрет>` (ручная проверка); после рестарта контейнера ссылка не меняется; стек при этом не имеет доступа к прокси-контейнеру (`tgws_net` изолирован).
- [ ] **2.5. Мониторинг.**
  *Файлы:* `observability/prometheus.yml` (4 цели: `smlq_sfw:9090`, `notekeeper-bot:8080`, `notekeeper-mcp:4242`, `node-exporter:9100`), `compose.yml` + `prometheus` (15d, маунт конфига, сеть `vpsqa_net`) и `node-exporter` (host-маунты RO) — SPEC §4.
  *Зависит от:* 2.1–2.3 (цели существуют).
  *Проверка:* `docker compose exec prometheus curl -fsS 'http://localhost:9090/api/v1/targets?state=active'` → 4/4 `"health":"up"`; retention-флаг в `docker compose config`.
- [ ] **2.6. vlooper в полном контуре (сервис уже в 1.5).**
  *Файлы:* `vlooper` и `vlooper-egress` уже в `compose.yml` (1.5); `postgres` уже в `vlooper_net`; `prometheus` получает вторую сеть `vlooper_net`; в `observability/prometheus.yml` — 5-я цель `vlooper:8090`.
  *Зависит от:* 1.5, **0.5** (публичный образ), 1.3 (`vlooper_db`), 2.5 (Prometheus).
  *Проверка:* `docker compose ps` — vlooper healthy; `curl :8090/health` и `:8090/metrics` из `vlooper_net` — 200; изнутри vlooper `curl -m 5 https://example.com` не проходит, а `HTTPS_PROXY=http://vlooper-egress:3128 curl -fsS https://api.github.com` — 200; `postgres:5432` доступен, `notekeeper-bot:8080` и `smlq_sfw:9090` — нет; Prometheus: 5/5 целей `up`.
- [ ] **2.7. Xray (VLESS + REALITY + Vision) для OneXray.**
  *Файлы:* `compose.yml` + сервис `xray` (образ `ghcr.io/xtls/xray-core@sha256:9812e382e229e9ed63fd179bf1a4e3fe244c12ff3ae4fd8128745d79c87575ab`, сеть `xray_net`, `ports: "${XRAY_PORT:-443}:443/tcp"`, маунт `configs/xray/config.json:/usr/local/etc/xray/config.json:ro`, uid `65532:65532`, `read_only` + tmpfs, `cap_drop: ALL`, `no-new-privileges`, лимит 128M), `vpsqa_enabled_apps` + `xray` — SPEC §11.1; `files` шаблон `xray-config.json.j2`; локальный `make xray-link` (`ansible/xray-link.yml` + `ansible/xray-client-link.txt.j2`).
  *Сделано локально (2026-12-17):* сервис добавлен в `compose.yml`, `xray` включён в `vpsqa_enabled_apps`; осталась live-проверка на хосте.
  *Зависит от:* 1.4 (`xray_vless_uuid`, пара X25519, `xray_reality_short_id`, `xray_reality_sni` и `vps_public_ip` в vault; UFW-правило 443), шаг 2.4 не обязателен (прокси независимы).
  *Проверка:* владелец заполняет vault и проверяет SNI по критериям SPEC §11.1 (TLS 1.3 + H2 + X25519MLKEM768, без редиректа); `make xray-link` с паролем vault печатает `vless://`; `docker compose ps` — xray Up; `docker compose port xray 443` = `0.0.0.0:443`; `docker compose run --rm --no-deps xray run -test -c /usr/local/etc/xray/config.json` без ошибок; OneXray импортирует ссылку, системный VPN поднят, Chrome на iPhone видит IPv4 VPS и открывает заблокированный ресурс; после рестарта контейнера ссылка/подключение не меняются; стек не достигает `xray_net`, Xray не достигает приватных сетей.

---

## Фаза 3 — aw_devops_bot: host root-shell

- [ ] **3.1. Host-бот.**
  *Файлы:* `bot/Cargo.toml`, `bot/Cargo.lock`, `bot/src/{lib,main,app,commands,config,session,shell,format,telegram}.rs`, `bot/src/handlers/{mod,auth,shell}.rs`, `bot/tests/handlers.rs`, `ansible/roles/aw_devops_bot/{defaults,tasks,handlers}`, цели `make bot-build` / `make bot-check`.
  *Зависит от:* 1.4 (vault-ключи, роль), `make bot-build` на control-машине.
  *Сделано локально:* Rust/teloxide-бот по SPEC §9: доступ только admin в private, парольная сессия 30 минут, `start/help/login/lock`, shell в process group с лимитами 10 минут/20 МиБ, текстовый/файловый ответ, retry отправки, пустые default/error handlers; Ansible-роль с prebuilt бинарём и systemd unit; тесты через `teloxide_tests::MockBot`.
  *Проверка:* `make bot-check` (fmt, clippy `-D warnings`, тесты) и `make check`; live smoke владельцем: `/start`, неверный/верный пароль, `id`, `false`, длинный вывод, `/lock`, чужой аккаунт; `systemctl is-active aw_devops_bot`; в журнале нет пароля/токена/команды; рестарт сервиса снова требует пароль.
- [ ] **3.2. Удаление старого контракта.**
  *Файлы:* `compose.yml` (без Docker API-прокси), `ansible/roles/files` (без `aw_devops` в enabled-apps), `vault.example.yml` (пароль бота), `.env.example`/`scripts/check-env-example.sh` (без `AW_DEVOPS_BOT_TOKEN`/`ADMIN_TG_ID`), `ansible/roles/compose` (`--remove-orphans`), `ansible/site.yml` (роль после compose), `SPEC.md`, `PLAN.md`, `README.md`, `docs/{RUNBOOK,SECRETS,BOOTSTRAP}.md`.
  *Проверка:* `rg` не находит старые `/status`, `/logs`, `/deploy`, `/rollback`, `/backup`, `/proxy`, `docker-socket-proxy`, `AW_DEVOPS_BOT_TOKEN`, `ADMIN_TG_ID` вне явных упоминаний «не входит»; `make check`; `make syntax`; первый `make deploy` удаляет старый orphan-контейнер через `--remove-orphans`.

---

## Фаза 4 — бэкапы, документация, финальный прогон

- [ ] **4.1. Бэкапы.**
  *Файлы:* `backup/backup.sh` (4 × `pg_dump -Fc` + tar tdlib + tar vault, ротация 7d/4w; еженедельный консолидированный архив остаётся на диске; доставка в Telegram не входит — SPEC §10), cron ставит плейбук (`/etc/cron.d/vpsqa-backup`, 04:00, Asia/Krasnoyarsk).
  *Зависит от:* 1.4 (cron, каталог), 1.5, 2.1 (tdlib-объём).
  *Проверка:* ручной запуск → 4 дампа + 2 tar на диске; повторный запуск на следующий день — daily-ротация сдвигается; `--weekly` собирает архив на диске.
- [ ] **4.2. Restore.**
  *Файлы:* `backup/restore.sh` (стоп приложений → `pg_restore --clean` × 4 → распаковка tdlib/vault → `up -d`).
  *Зависит от:* 4.1.
  *Проверка:* **на локальной машине** (не на VPS): скопировать файлы с хоста вручную, поднять чистый postgres + postgres с пустыми БД → `pg_restore --clean` возвращает строки (`SELECT count(*)` из таблиц приложений), tdlib/vault распаковываются. На VPS restore не репетировать.
- [ ] **4.3. Алерты.**
  *Файлы:* `scripts/alerts.sh` (диск < 10 ГиБ, RAM > 90%, контейнеры не Up, возраст бэкапа > 26 ч → `sendMessage` владельцу, получатель — `telegram_owner_ids[0]`, токен — из root-only `/etc/aw-devops-bot/config.json`, не из общего `.env`; дедупликация 1 сообщение/час на тип, отдельное «восстановилось»), systemd unit+timer `vpsqa-alerts` в `ansible/roles/alerts` (раз в 5 минут, независим от Docker).
  *Зависит от:* 1.4 (`.env` для данных), 2.1–2.6 (цели проверок), 4.1 (данные бэкапов).
  *Проверка:* `systemctl start vpsqa-alerts` с искусственно остановленным контейнером → одно сообщение; повторный запуск в течение часа → тишина; поднятый контейнер → «восстановилось»; имитация диска (порог в env) → сообщение; в логах нет токена.
- [ ] **4.4. Документация.**
  *Файлы:* `docs/ARCHITECTURE.md` (топология из SPEC §2–3, пины, порт-инвентарь, сети), `docs/RUNBOOK.md` (control-машина: ansible + где лежит пароль vault; пересоздание VPS с нуля; секреты → `ansible/secrets.yml`; prepare `make bot-build`; up → QR-логин → проверка; ротация паролей/ключей; restore; offsite-бэкапы не делаем), `docs/AW_DEVOPS_BOT.md` или раздел RUNBOOK (контракт SPEC §9: доступ, парольная сессия, shell-лимиты, обновление через `make bot-build`/`make deploy`, «токен и пароль = админ-ключ VPS»).
  *Зависит от:* 1.1–4.3 (доки фиксируют фактическое состояние).
  *Проверка:* свежий оператор проходит RUNBOOK с нуля на чистом VPS без подсказок (репетиция на втором контуре — опционально).
- [ ] **4.5. Финальная приёмка — по чеклисту SPEC §14.**
  *Действие:* прогнать все 13 пунктов (ports, 12/12 health, 5/5 targets, host-бот и его live smoke, backup/restore-тест, ссылки обоих прокси, изоляция/egress, идемпотентность плейбука, пересоздание на чистой машине, алерты).
  *Зависит от:* всё выше + 0.2, 0.3, 0.5.
  *Проверка:* чеклист закрыт полностью; стек считается продом.

---

## Правила ведения плана

- Шаг закрывается только выполненной «Проверкой»; `[x]` не ставится «почти готово».
- Секреты живут только в локальном `ansible/group_vars/all/vault.yml` (вне git, зашифрован) и в пароле vault у владельца; в репо — только `vault.example.yml` с плейсхолдерами; plaintext-значений нет в репо, чате и логах, агенту они не передаются.
- Фаза 1 и шаги 2.2, 2.4, 2.5 не зависят от 0.2/0.3/0.5; шаги 2.1, 2.3, 2.6 ждут свои образы (0.2/0.3/0.5).
- Любое изменение контракта (сети, порты, маунты, env, права) сначала правится в SPEC.md, затем в коде шагов.
- Контракт кнопки деплоя `notekeeper` — SPEC §13 (N1–N8); `vlooper` — SPEC §13 (V1–V2) и контракт в его репо; `smlq_sfw` S1–S3 — задачи в его репо.
