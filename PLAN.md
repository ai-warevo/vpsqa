# PLAN.md — `vpsqa`: как идём до прода (пошагово)

> Контракт результата — [SPEC.md](SPEC.md) («что»). Этот файл — порядок работ («как»).
> Выполненный шаг помечается `[x]`. Текущее состояние — по чекбоксам ниже.
> Нумерация ссылок на задачи соседних репо (S1–S5, N1–N8, V1–V2) — по SPEC.md §13.
> `vlooper` — отдельный репозиторий со своим контрактом; здесь только его деплой
> (`SPEC.md` §2–4, §9) и зависимости (V1–V2 в §13).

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
  *Сделано 2026-12-14:* `.env.example` на 26 ключей SPEC §8 (27 с `HUEFY_VERSION`); `scripts/check-env-example.sh` сверяет состав и вызывается из `make check`.
- [x] **1.2. Базовый compose + Makefile.**
  *Файлы:* `compose.yml` (пока 2 сервиса: `postgres`, `docker-socket-proxy`; сети `vpsqa_net`, `vlooper_net` (`internal: true`), `egress_net` (bridge), `tgws_net`; `name: vpsqa`; **без** `ports:`), `Makefile` (цели: `deploy up down ps logs pull backup restore check` — все сразу, скрипты подтянутся в следующих шагах).
  *Зависит от:* 1.1.
  *Проверка:* `make check` → `docker compose config -q` ок; локальный `docker compose up -d` поднимает оба; из сети `vpsqa_net` `curl http://docker-socket-proxy:2375/_ping` = OK, а `POST /containers/{id}/exec` = 403 (deny-by-default работает); в `vlooper_net` нет выхода наружу.
  *Сделано 2026-12-14:* compose с digest-пинами и 4 сетями, без `ports:`; Makefile-цели `deploy up down ps logs pull backup restore check` и `ENV_FILE`; `backup`/`restore` пока завершаются понятной ошибкой до Фазы 4. Локально: оба контейнера healthy; `_ping` и `/containers/json` = 200; `POST .../exec`, `archive`, `export`, `kill` = 403; `logs` = 200; `start`/`DELETE` проходят до Docker (404 на несуществующем id); `pg_isready` из обеих сетей; из `vlooper_net` наружу не пускает; `make check` зелёный.
  *Отклонение:* релизный `tecnativa/docker-socket-proxy:lts` при `CONTAINERS=1` пропускает `/containers/{id}/exec` и `/archive`, его env-флаги это не закрывают. Образ закреплён на digest сборки upstream PR #186 (`lts-pr-186`) с гранулярными `ALLOW_*`; открыты `ALLOW_LOGS=1` и `DELETE=1` (нужен Compose при пересоздании сервиса). Вернуть релизный тег после мержа PR.
- [x] **1.3. Инициализация БД.**
  *Файлы:* `db/init/01-roles.sh` (4 роли, пароли из env), `db/init/02-databases.sh` (4 БД, `CREATE EXTENSION vector` в `smlq_db` и `notekeeper_db`) — см. SPEC §7.
  *Зависит от:* 1.2.
  *Проверка:* `docker compose exec -T postgres psql -U postgres -c '\du'` → 4 роли без суперправ; `\l` → `smlq_db`, `notekeeper_db`, `vpsqa_db`, `vlooper_db`; в `smlq_db` и `notekeeper_db` — `SELECT extname FROM pg_extension WHERE extname='vector'` возвращает строку.
  *Сделано 2026-12-14:* `db/init/01-roles.sh` и `db/init/02-databases.sh`, маунт `./db/init:/docker-entrypoint-initdb.d:ro` в `postgres`. Роли `LOGIN`, без `SUPERUSER`/`CREATEDB`/`CREATEROLE`; пароли читает psql через `\getenv`, в argv не попадают. Проверено на чистом `pg_data` через entrypoint: 4 роли, 4 БД с владельцами, `vector` в `smlq_db` и `notekeeper_db`, вход каждой роли по TCP; повторный запуск скриптов идемпотентен. `make check` и `shellcheck` зелёные.
- [ ] **1.4. Ansible-провижининг + секреты.**
  *Файлы:* `ansible/inventory.example.ini` (host, ssh user/key), `ansible/site.yml` (base packages, Docker Engine, `/etc/docker/daemon.json` json-file 10m×3, UFW: только 22 + `${TG_PROXY_PORT}`, fail2ban, каталоги `/opt/vpsqa/{configs/smlq,configs/vlooper,secrets,vault,backups}` с правами из SPEC §6, **клон репо `vpsqa` в `/opt/vpsqa` (git module; код compose/bot/backup обновляется прогоном)**, cron `/etc/cron.d/vpsqa-backup` 04:00, `docker compose up -d`), `ansible/group_vars/all/vars.yml` (не-секретные переменные), `ansible/group_vars/all/vault.example.yml` (плейсхолдеры), локальный `ansible/group_vars/all/vault.yml` (ansible-vault, в `.gitignore`), `ansible/secrets.yml` (плейбук материализации), роли `ansible/roles/{base,docker,ufw,files,cron,compose}`, `Makefile` цель `deploy` (`ansible-playbook -i ansible/inventory.ini ansible/site.yml --ask-vault-pass`). Плейбук материализует `.env`, `configs/smlq/config.json`, `configs/vlooper/env`, `configs/vlooper/squid.conf` из vault-переменных; значения на хосте не генерируются.
  *Зависит от:* 1.1, 0.1 (VPS), control-машина с `ansible-core` + коллекция `community.general`.
  *Сделано 2026-12-14 (локально, live-прогон не выполнялся):* роли `base` (в т.ч. fail2ban + sshd jail, обработчики), `docker` (обработчики, применение до compose), `ufw` (22 + `tg_proxy_port`), `files` (каталоги/права, `.env`, `configs/vlooper/env`, `squid.conf`, deploy-ключ vault-репозитория для notekeeper; fail-fast по vault и DSN), `cron` (`/etc/cron.d/vpsqa-backup` 04:00, guard до 4.1), `compose` (adoption/git-клон и обновление `/opt/vpsqa`, `docker compose up -d`), `group_vars/all/vars.yml`, полный `vault.example.yml`, `make deploy` с `--ask-vault-pass`. `community.docker` не нужна: compose вызывается CLI. Локально: `make check` и `ansible-lint 26.11.1` — 0 нарушений; `squid -k parse` (Squid 7.7) — ок, пробный read-only запуск: `api.github.com` 200, `example.com` 403; шаблоны отрендерены с фиктивными значениями, состав ключей `.env`/`configs/vlooper/env` совпадает с контрактами, проверка DSN падает при несовпадении пароля.
  *Отклонение (решение владельца 2026-12-14):* приложения кроме `vlooper` временно выключены через `vpsqa_enabled_apps: [vlooper]`. Секреты и конфиги `smlq`, `notekeeper`, `aw_devops_bot`, `tg-ws-proxy` не требуются и не материализуются; `.env` сохраняет контракт из 26 ключей (27 после добавления `HUEFY_VERSION`), но секреты выключенных приложений в нём пустые. Конфиги и проверки вернутся при включении приложения. С 2026-12-16 в список добавлен `huefy`.
  *Изменение (2026-12-14):* Deploy keys в организации `ai-warevo` отключены. Репозиторий `vpsqa` публичный, поэтому `compose` клонирует его по HTTPS, а `vpsqa_deploy_key` удалён из шаблона vault, проверок и роли `files`.
  *Проверка:* `ansible-lint` и `ansible-playbook --syntax-check` зелёные; на чистой машине прогон с паролем vault поднимает Docker/UFW/каталоги; повторный прогон — `changed=0`; `ansible-vault view` без пароля падает; `git grep` не находит значений; фейл-фаст для активных приложений при расхождении пароля DSN (сейчас `VLOOPER_DB_PASSWORD`); `configs/vlooper/env` — 0600; `squid -k parse` на конфиге проходит. *Осталось (владелец):* заполнить обязательные ключи vault, `make deploy HOST=vpsqa`, повторный прогон `changed=0`, проверки RUNBOOK шагов 5–7.
- [ ] **1.5. Первый подъём: инфраструктура, vlooper и huefy.**
  *Действие:* `make deploy HOST=<host>` (ansible-playbook) — ставит хост и поднимает `postgres`, `docker-socket-proxy`, `vlooper`, `vlooper-egress`, `huefy-llama` и `huefy-bot`; `make up` — ручной compose для отладки.
  *Зависит от:* 1.2–1.4, **0.5** (публичный образ vlooper), **0.6** (публичный образ huefy).
  *Проверка:* `docker compose ps` — postgres healthy, socket-proxy Up, vlooper healthy, vlooper-egress Up, huefy-llama healthy, huefy-bot Up, других ботов нет; `pg_isready` внутри сети; vlooper отвечает на `:8090/health`; модель huefy совпадает по SHA; повторный `make deploy` — `changed=0`.

---

## Фаза 2 — сервисы приложений: секреты, конфиги, прокси, мониторинг

> Решение владельца 2026-12-14: первым приложением в 1.5 становится `vlooper`; с
> 2026-12-16 рядом с ним в стек добавлен `huefy` (модель на хосте, CPU-инференс).
> `smlq_sfw`, `notekeeper`, `aw_devops_bot` и `tg-ws-proxy` временно выключены
> (`vpsqa_enabled_apps: [vlooper, huefy]`) и включаются по одному после live-проверки.
> Шаги 2.1–2.5 остаются в силе для последующих включений.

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
- [ ] **2.4. tg-ws-proxy.**
  *Файлы:* `compose.yml` + сервис `tg-ws-proxy` (`build: https://github.com/Flowseal/tg-ws-proxy.git#<пин SHA>`, сеть `tgws_net`, `ports: "${TG_PROXY_PORT:-9999}:1443"`, env из `.env`) — SPEC §11.
  *Зависит от:* 1.4 (секрет в `.env`), 1.4 (UFW-правило).
  *Проверка:* `docker compose logs tg-ws-proxy | grep tg://proxy` — ссылка содержит **пинованный** секрет; `docker compose port tg-ws-proxy 1443` = `0.0.0.0:9999`; телефон подключается по ссылке (ручная проверка); стек при этом не имеет доступа к прокси-контейнеру (`tgws_net` изолирован).
- [ ] **2.5. Мониторинг.**
  *Файлы:* `observability/prometheus.yml` (4 цели: `smlq_sfw:9090`, `notekeeper-bot:8080`, `notekeeper-mcp:4242`, `node-exporter:9100`), `compose.yml` + `prometheus` (15d, маунт конфига, сеть `vpsqa_net`) и `node-exporter` (host-маунты RO) — SPEC §4.
  *Зависит от:* 2.1–2.3 (цели существуют).
  *Проверка:* `docker compose exec prometheus curl -fsS 'http://localhost:9090/api/v1/targets?state=active'` → 4/4 `"health":"up"`; retention-флаг в `docker compose config`.
- [ ] **2.6. vlooper в полном контуре (сервис уже в 1.5).**
  *Файлы:* `vlooper` и `vlooper-egress` уже в `compose.yml` (1.5); `postgres` уже в `vlooper_net`; `prometheus` и (когда появится в 3.1) `aw_devops_bot` получают вторую сеть `vlooper_net`; в `observability/prometheus.yml` — 5-я цель `vlooper:8090`.
  *Зависит от:* 1.5, **0.5** (публичный образ), 1.3 (`vlooper_db`), 2.5 (Prometheus).
  *Проверка:* `docker compose ps` — vlooper healthy; `curl :8090/health` и `:8090/metrics` из `vlooper_net` — 200; изнутри vlooper `curl -m 5 https://example.com` не проходит, а `HTTPS_PROXY=http://vlooper-egress:3128 curl -fsS https://api.github.com` — 200; `postgres:5432` доступен, `notekeeper-bot:8080` и `smlq_sfw:9090` — нет; Prometheus: 5/5 целей `up`.

---

## Фаза 3 — aw_devops_bot и команды деплоя/отката

- [ ] **3.1. Скелет бота.**
  *Файлы:* `bot/Dockerfile` (python3.12-slim + docker CLI + compose plugin, non-root), `bot/pyproject.toml` (aiogram 3, asyncpg, httpx) + `uv.lock`, `bot/migrations/0001_state.sql` (таблицы `deploys`, `backups` — SPEC §7), `bot/src/aw_devops_bot/db.py` (пул к `vpsqa_db`, применение миграции), `config.py` (токен, `ADMIN_TG_ID`, `DOCKER_HOST`, пути, proxy-env).
  *Зависит от:* 1.5 (postgres).
  *Проверка:* локальная сборка `docker compose build aw_devops_bot` проходит; контейнер стартует, применяет миграцию (таблицы в `vpsqa_db`), self-`/health` отвечает.
- [ ] **3.2. Инспекция Docker: /status и /logs.**
  *Файлы:* `bot/src/aw_devops_bot/docker_api.py` (state/health/logs через socket-proxy), `status.py` (PromQL к Prometheus + контейнеры + версии + возраст бэкапа из `backups`), `telegram/handlers.py` (+ whitelist, silent drop), `telegram/keyboards.py` (`dp:` ≤64 байта).
  *Зависит от:* 3.1, 2.5 (Prometheus для /status).
  *Проверка:* `/status` возвращает метрики хоста (CPU/RAM/диск ≠ пусто), 13 сервисов с health и версиями; `/logs smlq_sfw 20` присылает хвост; чужой аккаунт — тишина.
- [ ] **3.3. Деплой и откат.**
  *Файлы:* `compose_runner.py` (pull / `up -d --no-deps`, env-override версий, **subprocess без shell**, белый список сервисов: `smlq_sfw`, `notekeeper-mcp`, `notekeeper-bot`, `vlooper`), `deploy.py` (двухфазный флоу, health-gate 120 с, отчёт, запись в `deploys`, атомарная пара notekeeper, отдельный vlooper, regex тега — SPEC §9).
  *Зависит от:* 3.2, 2.1–2.3, 2.6 (цели деплоя подняты).
  *Проверка:* `/deploy smlq_sfw <текущий тег>` → Approve → health-gate зелёный → отчёт was→now; `/rollback smlq_sfw` откатывает на предыдущий тег и обратно; `/deploy notekeeper <тег>` пересоздаёт **пару** mcp+bot; `/deploy vlooper <тег>` пересоздаёт один сервис с health-gate `:8090`; попытка `/deploy smlq_sfw ;rm -rf` или невалидного тега — отказ по regex; во время pending-аппрува `docker compose restart aw_devops_bot` — аппрув после рестарта работает (state в PG).
- [ ] **3.4. /backup и /proxy.**
  *Файлы:* `backup_send.py` (отбор свежих файлов, лимит 50 МБ, `sendDocument`), обработчики `/backup`, `/proxy`.
  *Зависит от:* 3.2, 4.1 (для реальных файлов; можно проверить после 4.1 или на тестовых файлах).
  *Проверка:* `/proxy` возвращает ссылку, совпадающую с `TG_PROXY_*` из `.env`; `/backup` присылает файл ≤50 МБ; файл-заглушка >50 МБ → отчёт о размере + подсказка SSH.

---

## Фаза 4 — бэкапы, документация, финальный прогон

- [ ] **4.1. Бэкапы.**
  *Файлы:* `backup/backup.sh` (4 × `pg_dump -Fc` + tar tdlib + tar vault, ротация 7d/4w, строка в `backups`, воскресная ветка: консолидированный архив → `split -b 45m` → curl `sendDocument` — SPEC §10), cron ставит плейбук (`/etc/cron.d/vpsqa-backup`, 04:00, Asia/Krasnoyarsk).
  *Зависит от:* 1.4 (cron, каталог), 1.5, 2.1 (tdlib-объём), 3.1 (таблица backups).
  *Проверка:* ручной запуск → 4 дампа + 2 tar на диске + свежая строка `status=ok` в `backups` (`SELECT * FROM backups ORDER BY id DESC LIMIT 1`); повторный запуск на следующий день — daily-ротация сдвигается; имитация воскресенья (`--weekly`) → части приходят в чат админа.
- [ ] **4.2. Restore.**
  *Файлы:* `backup/restore.sh` (стоп приложений → `pg_restore --clean` × 4 → распаковка tdlib/vault → `up -d`).
  *Зависит от:* 4.1.
  *Проверка:* **на локальной машине** (не на VPS): взять файлы, полученные через `/backup`, поднять чистый postgres + postgres с пустыми БД → `pg_restore --clean` возвращает строки (`SELECT count(*)` из таблиц приложений), tdlib/vault распаковываются. На VPS restore не репетировать.
- [ ] **4.3. Алерты.**
  *Файлы:* `scripts/alerts.sh` (диск < 10 ГиБ, RAM > 90%, контейнеры не Up, возраст бэкапа > 26 ч → `sendMessage` в `ADMIN_TG_ID`, дедупликация 1 сообщение/час на тип, отдельное «восстановилось», токен из `.env` не логируется), systemd unit+timer `vpsqa-alerts` в `ansible/roles/alerts` (раз в 5 минут, независим от Docker).
  *Зависит от:* 1.4 (`.env`, токен), 2.1–2.6 (цели проверок), 4.1 (таблица `backups`).
  *Проверка:* `systemctl start vpsqa-alerts` с искусственно остановленным контейнером → одно сообщение; повторный запуск в течение часа → тишина; поднятый контейнер → «восстановилось»; имитация диска (порог в env) → сообщение; в логах нет токена.
- [ ] **4.4. Документация.**
  *Файлы:* `docs/ARCHITECTURE.md` (топология из SPEC §2–3, пины, порт-инвентарь, сети), `docs/RUNBOOK.md` (control-машина: ansible + где лежит пароль vault; пересоздание VPS с нуля; секреты → `ansible/secrets.yml`; up → QR-логин → проверка; ротация паролей/ключей; restore; offsite-бэкапы не делаем), `docs/DEPLOY_BOT.md` (контракт §9: команды, state, митигации, «токен = админ-ключ», SSH-обновление бота).
  *Зависит от:* 1.1–4.3 (доки фиксируют фактическое состояние).
  *Проверка:* свежий оператор проходит RUNBOOK с нуля на чистом VPS без подсказок (репетиция на втором контуре — опционально).
- [ ] **4.5. Финальная приёмка — по чеклисту SPEC §14.**
  *Действие:* прогнать все 13 пунктов (ports, 13/13 health, 5/5 targets, команды бота, deploy/rollback E2E включая vlooper, backup/restore-тест, ссылка прокси, изоляция/egress, идемпотентность плейбука, пересоздание на чистой машине, алерты).
  *Зависит от:* всё выше + 0.2, 0.3, 0.5.
  *Проверка:* чеклист закрыт полностью; стек считается продом.

---

## Правила ведения плана

- Шаг закрывается только выполненной «Проверкой»; `[x]` не ставится «почти готово».
- Секреты живут только в локальном `ansible/group_vars/all/vault.yml` (вне git, зашифрован) и в пароле vault у владельца; в репо — только `vault.example.yml` с плейсхолдерами; plaintext-значений нет в репо, чате и логах, агенту они не передаются.
- Фаза 1 и шаги 2.2, 2.4, 2.5 не зависят от 0.2/0.3/0.5; шаги 2.1, 2.3, 2.6 ждут свои образы (0.2/0.3/0.5).
- Любое изменение контракта (сети, порты, маунты, env, права) сначала правится в SPEC.md, затем в коде шагов.
- Контракт кнопки деплоя `notekeeper` — SPEC §13 (N1–N8); `vlooper` — SPEC §13 (V1–V2) и контракт в его репо; `smlq_sfw` S1–S3 — задачи в его репо.
