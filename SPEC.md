# SPEC.md — `vpsqa`: контракт результата (что делаем)

> Единственный источник истины по «что». Порядок работ — [PLAN.md](PLAN.MD).
> Версия контракта v3.5 — Q1–Q10 и D1–D6 закрыты grill-интервью 2026-12-12; v3.2
> добавила `vlooper_db`/`vlooper_user` (общий Postgres), v3.3 — сервис `vlooper`,
> изолированную сеть `vlooper_net` и egress-прокси `vlooper-egress`, v3.4 — Ansible-
> провижининг и локальный `ansible-vault`-файл вне git как единственный источник секретов,
> v3.5 — приложение `huefy` (`huefy-bot` + `huefy-llama`, модель на хосте).

## 1. Границы

`vpsqa` = единый IaC-стек одного VPS: общий Postgres, мониторинг (Prometheus, без Grafana), деплой/откат кнопкой из Telegram, бэкапы с доставкой в чат, MTProto-прокси для телефона. Разворачивание — идемпотентный Ansible-плейбук с control-машины админа; секреты существуют только в локальном `ansible-vault`-файле вне git (в репо — шаблон с плейсхолдерами), plaintext-значений нет ни в git, ни в переписке.

**Осознанно НЕ входит** (вернуть по запросу): Grafana, Loki/Dozzle, WireGuard, MTProto для ботов, ComfyUI/tts (llama.cpp используется только как `huefy-llama`), домен/реверс-прокси, CI для самого vpsqa, авто-откат при упавшем health, отдельные рендер-скрипты конфигов (материализацию файлов делает Ansible).

## 2. Хост и топология

- VPS: текущие провайдер, площадка, железо и альтернативы — [docs/HOSTING.md](docs/HOSTING.md). Контрактный минимум — 4 vCPU / **16 ГБ** RAM / 100 ГБ; 16 ГБ — под vlooper с OpenCode и тестами, 8 ГБ для стека мало. Поддержаны **Ubuntu 24.04/26.04 LTS** amd64, KVM, IPv4, без GPU. Нужны 22/tcp (SSH) и 9999/tcp (tg-ws-proxy); SMTP/SIP стек не использует.
- Provisioning: `ansible-playbook ansible/site.yml` с control-машины (ноутбук) по SSH; поддержаны Ubuntu LTS 24.04/26.04 amd64; повторный прогон — `no-op` (идемпотентность), любая другая машина = новый `inventory` + тот же плейбук.
- Ресурсный бюджет (оценка, уточняется в Phase 8): лимиты контейнеров ≈ 11.1 ГиБ (из них huefy ≈ 2.25 ГиБ); ожидаемый пик при одной задаче vlooper ≈ 5.5–6 ГиБ в контейнерах + ~0.7 ГиБ хост; на 16 ГиБ остаётся ~4–5 ГиБ под page cache, на 8 ГиБ сумма лимитов и хост уже не помещаются. Диск: ОС+образы+кэш ≈ 10–13 ГиБ, данные/логи/воркспейсы/бэкапы и модель huefy (≈ 0.4 ГиБ) — переменная; 100 ГиБ минимум, 200+ предпочтительно. Swap 4 ГиБ — страховка, не замена RAM.
- Один Docker Engine, один compose-проект `name: vpsqa`.
- Пять сетей: `vpsqa_net` — весь стек, **ноль published-портов**; `tgws_net` — только `tg-ws-proxy` (изолирован от стека); `vlooper_net` (`internal: true`) — только `vlooper`, без прямого выхода наружу; `egress_net` — обычный bridge только для `vlooper-egress` (выход в интернет, доступа к стеку нет); `huefy_net` (`internal: true`) — только `huefy-bot` и `huefy-llama`.
- Агент vlooper выходит в интернет **только** через `vlooper-egress` (HTTP-прокси с allowlist доменов); `postgres` (только для `vlooper_db`), `aw_devops_bot` и `prometheus` подключены к `vlooper_net` вторыми сетями — БД, health и scrape.
- Наружу: **22/tcp (SSH)** и **9999/tcp (tg-ws-proxy)** — единственный published-порт compose.
- Боты ходят в Telegram **напрямую** («пока» — путь расширения в §11).
- Внешние зависимости: Telegram API (исходящий), внешний LLM API (chat — vlooper/smlq/notekeeper, embeddings — smlq/notekeeper), Hugging Face (модель huefy при деплое, закреплена по ревизии и SHA-256), GitHub API и GHCR (ветки/PR vlooper, образы), приватный vault-репо (SSH deploy key RW).

```
                    ┌────────────── vpsqa_net (без публикации портов) ──────────────────────┐
 Телефон            │                                                                       │
 (TG-клиент)        │  ┌──────────────┐    ┌─────────────────────┐                          │
    │  tg://proxy   │  │ aw_devops_bot│◄──►│ docker-socket-proxy │◄── docker.sock (RO)      │
    └───────────────┼─►│ :health      │    │ tcp:2375 (allowlist)│                          │
      9999 (извне)  │  └──▲────┬──────┘    └─────────────────────┘                          │
                    │     │    │ compose-управление (docker CLI + compose plugin):          │
                    │     │    │ pull / up -d --no-deps / rollback                          │
                    │     │    │ цели: smlq_sfw, notekeeper-mcp, notekeeper-bot, vlooper    │
                    │     │    │ (бот/инфраструктура — НИКОГДА)                             │
                    │     │                                                            │
                    │  ┌──┴─────────┐   ┌────────────┐  ┌───────────────┐  ┌───────────┐ │
                    │  │  postgres  │   │ prometheus │  │ node-exporter │  │ smlq_sfw  │ │
                    │  │ pg17+vector│   │ v3.16.0    │  │ host metrics  │◄─┤ :9090     │ │
                    │  │ :5432      │   │ :9090, 15d │  │ :9100         │  └─────▲─────┘ │
                    │  └─▲────▲──▲──┘   └──▲────▲────┘  └───────▲───────┘        │       │
                    │    │    │  │ scrape: smlq_sfw:9090, notekeeper-bot:8080,        │       │
                    │    │    │  │         notekeeper-mcp:4242, node-exporter:9100    │       │
                    │    │    │  │         vlooper:8090                               │       │
                    │  ┌─┴────┴──┴───┐  ┌─────────────────┐                   │       │
                    │  │notekeeper-  │◄─│ notekeeper-bot  │  MCP_URL → mcp    │       │
                    │  │mcp :4242    │  │ :8080 h+m       │                   │       │
                    │  └─▲───────────┘  └─────────────────┘                   │       │
                    └────┼────────────────────────────────────────────────────┼───────┘
                         │ vault bind (RW, uid 10001) + deploy key RO          │ DSN (внутр.)
                         ▼                                                    ▼
                /opt/vpsqa/vault ⇄ приватный Git-репо (SSH deploy key RW)   внешний LLM API
                                                                 ┌──────────────────────┐
                    ┌──── tgws_net (изолированная) ──┐            │ HTTPS chat/completions│
 Телефон ──9999──►  │  tg-ws-proxy :1443             │──WS/TLS──► │ и /v1/embeddings      │
                    │  (MTProto↔WebSocket, пин SHA)  │  (наружу)  └──────────────────────┘
                    └────────────────────────────────┘
```

`vlooper` живёт вне основного контура, в собственной внутренней сети:

```
┌──────────── vlooper_net (internal, без выхода наружу) ─────────────┐
│  vlooper :8090  ── HTTP(S)_PROXY ──►  vlooper-egress :3128          │
│  (данные в vlooper_data)                    │  allowlist доменов    │
└─────────────────────────────────────────────┼───────────────────────┘
                                              ▼
                                       egress_net ──► интернет
```

`postgres` (для `vlooper_db`), `aw_devops_bot` и `prometheus` дополнительно подключены к
`vlooper_net` (БД, health и scrape); сам `vlooper` в `vpsqa_net` не входит и наружу
выходит только через `vlooper-egress` — в allowlist также `api.telegram.org`, хосты
провайдеров моделей из `providers.yaml` (`api.deepseek.com`, `api.z.ai`, `tokenplan.su`).

`huefy-bot` входит в `vpsqa_net` для Telegram и в `huefy_net` для модели; `huefy-llama`
доступен только из `huefy_net`, порт наружу не публикуется, модель читается с хоста
read-only.

## 3. Инвентарь портов

| Порт | Кто | Наружу? |
|---|---|---|
| 22/tcp | sshd | да (UFW allow + fail2ban) |
| 9999/tcp | tg-ws-proxy (контейнер :1443) | да (UFW allow; единственный `ports:` в compose) |
| 5432 | postgres | нет |
| 9090 | prometheus | нет |
| 9100 | node-exporter | нет |
| 2375 | docker-socket-proxy | нет |
| 9090 | smlq_sfw (/metrics + /health) | нет |
| 4242 | notekeeper-mcp (/health + /metrics) | нет |
| 8080 | notekeeper-bot (/health + /metrics, задача N8) | нет |
| 8080 | huefy-llama (/health, только `huefy_net`) | нет |
| 8090 | vlooper (/health + /metrics) | нет |
| 1443 | tg-ws-proxy (внутренний listen) | нет (наружу через 9999) |

## 4. Контракты сервисов (compose.yml, `name: vpsqa`)

| Сервис | Образ | Сеть | Объёмы / маунты | Ключевые env | Healthcheck | depends_on |
|---|---|---|---|---|---|---|
| `postgres` | `pgvector/pgvector:pg17` (digest) | vpsqa_net + vlooper_net | `pg_data:/var/lib/postgresql/data`; `db/init:…/docker-entrypoint-initdb.d:ro` | `POSTGRES_PASSWORD`, `SMLQ_DB_PASSWORD`, `NOTEKEEPER_DB_PASSWORD`, `VPSQA_DB_PASSWORD`, `VLOOPER_DB_PASSWORD` | `pg_isready` | — |
| `docker-socket-proxy` | `tecnativa/docker-socket-proxy` (digest) | vpsqa_net | `/var/run/docker.sock:ro` | allowlist (§5) | `/ping` (по докам образа) | — |
| `aw_devops_bot` | `build: ./bot` (сборка только на VPS, без GHCR) | vpsqa_net + vlooper_net | `compose.yml:ro`, `.env:ro` (file-bind), `backups:ro` | `AW_DEVOPS_BOT_TOKEN`, `ADMIN_TG_ID`, `DOCKER_HOST=tcp://docker-socket-proxy:2375`, `VPSQA_DB_DSN` | собственный HTTP `/health` | postgres(healthy), socket-proxy(started) |
| `prometheus` | `prom/prometheus:v3.16.0` (digest) | vpsqa_net + vlooper_net | `prometheus_data:/prometheus`; `observability/prometheus.yml:ro` | `--storage.tsdb.retention.time=15d`, scrape 5s / timeout 4s | `/-/healthy` | — |
| `node-exporter` | `prom/node-exporter` (digest) | vpsqa_net | `/proc`, `/sys`, `/` → RO, `--path.rootfs=/host` | — | HTTP `/health` | — |
| `smlq_sfw` | `ghcr.io/ai-warevo/smlq_sfw:${SMLQ_VERSION}` (образ публичный) | vpsqa_net | `smlq_data:/var/lib/smlq` (TDLib-сессия); `configs/smlq/config.json:/app/config.json:ro` | `TZ=Asia/Krasnoyarsk` | из образа (`tg_health_authorized 1` + `tg_health_connected 1`) | postgres(healthy) |
| `notekeeper-mcp` | `ghcr.io/ai-warevo/notekeeper-mcp:${NOTEKEEPER_VERSION}` (public после N1) | vpsqa_net | `${VAULT_HOST_PATH}:/vault` (RW); deploy key RO `/vault-ssh/id_ed25519` | `DB_DSN`, `AI_EMBED_*`, `VAULT_ROOT=/vault`, `GIT_SSH_COMMAND` | `:4242/health` | postgres(healthy) |
| `notekeeper-bot` | `ghcr.io/ai-warevo/notekeeper-bot:${NOTEKEEPER_VERSION}` | vpsqa_net | — | `TG_BOT_TOKEN`, `TG_ALLOWED_USER_IDS`, `DB_DSN`, `MCP_URL`, `AI_LLM_*` (N8: один порт, `TG_METRICS_PORT` удалён) | `:8080/health` + `:8080/metrics` | postgres(healthy), mcp(started) |
| `tg-ws-proxy` | `build: https://github.com/Flowseal/tg-ws-proxy.git#<commit-sha>` | **tgws_net** | — | `TG_WS_PROXY_HOST=0.0.0.0`, `TG_WS_PROXY_PORT=1443`, `TG_WS_PROXY_SECRET` (обязателен — иначе random при каждом старте), `TG_WS_PROXY_DC_IPS` (дефолт) | по логам (`tg://proxy`) | — |
| `vlooper` | `ghcr.io/ai-warevo/vlooper:${VLOOPER_VERSION}` (public после V1) | **vlooper_net** (второй сетью у postgres/aw_devops_bot/prometheus) | `vlooper_data:/data`; `configs/vlooper/env` через `env_file` | `DB_DSN`, `VLOOPER_*` из `configs/vlooper/env`, `TZ` | `:8090/health` + `:8090/metrics` | postgres(healthy) |
| `vlooper-egress` | `ubuntu/squid` (digest, пин при генерации) | vlooper_net + **egress_net** | `configs/vlooper/squid.conf:ro` | `--foreground` | `squid -k check` | — |
| `huefy-llama` | `ghcr.io/ggml-org/llama.cpp:server` (digest) | **huefy_net** (internal) | `models/huefy:/models:ro` | `--model`, `--alias huefy`, `--ctx-size 512` | `:8080/health` | — |
| `huefy-bot` | `ghcr.io/ai-warevo/huefy-bot:${HUEFY_VERSION}` (public после H1) | vpsqa_net + **huefy_net** | — | `BOT_TOKEN`, `LLM_BASE_URL=http://huefy-llama:8080/v1`, `GROUP_*` из `configs/huefy/env` | — (long polling; `restart: unless-stopped`) | huefy-llama(healthy) |

Политика запуска: `restart: unless-stopped` у всех; `smlq_sfw`, `vlooper`, `vlooper-egress`, `huefy-bot` — `read_only: true` + tmpfs `/tmp`; `vlooper` и `huefy-bot` — uid 10001, `cap_drop: ALL`, `no-new-privileges`; `vlooper` volume только `/data`. `huefy-llama` — без публикации порта, только в `huefy_net`, `cap_drop: ALL`, `no-new-privileges`, модель read-only. Лимиты памяти: postgres 768M, prometheus 512M, node-exporter 64M, socket-proxy 64M, aw_devops_bot 256M, smlq_sfw 2G, notekeeper-mcp 384M, notekeeper-bot 384M, tg-ws-proxy 256M, **vlooper 4G, vlooper-egress 128M, huefy-llama 2G, huefy-bot 256M** (сумма лимитов ≈ 11.1 ГиБ на 16 ГБ; уточнение на генерации контракт не меняет). Готовность — только через healthcheck-условия, не порядок запуска.

## 5. docker-socket-proxy — allowlist (deny-by-default)

**Разрешено:** `PING`, `VERSION`, `INFO`, `CONTAINERS` (list/inspect/logs/start/stop), `IMAGES` (pull/inspect), `NETWORKS`, `VOLUMES`, `POST`.
**Запрещено:** `EXEC`, `ARCHIVE`, `BUILD`, `SWARM`, `SECRETS`, `CONFIGS`.
Смысл: бот тянет образы и пересоздаёт контейнеры стека, но не исполняет команды в контейнерах, не читает их ФС и не трогает хост. Точные имена переменных сверяются с документацией образа при генерации.

## 6. Маунты и права доступа

| Путь на хосте | В какой контейнер | Режим | Права |
|---|---|---|---|
| `/var/run/docker.sock` | docker-socket-proxy | **RO** | — |
| `/opt/vpsqa/compose.yml` | aw_devops_bot | **RO** (file-bind) | 0644 |
| `/opt/vpsqa/.env` | aw_devops_bot | **RO** (file-bind) | **0600** |
| `/opt/vpsqa/backups` | aw_devops_bot | **RO** (для `/backup`) | dir **0700** |
| `/opt/vpsqa/configs/smlq/config.json` | smlq_sfw → `/app/config.json` | **RO** | **0600** |
| `/opt/vpsqa/secrets/vault_ed25519` | notekeeper-mcp → `/vault-ssh/id_ed25519` | **RO** | **0600** |
| `/opt/vpsqa/vault` | notekeeper-mcp → `/vault` | **RW** | dir `chown 10001:10001` (uid образа) |
| `/opt/vpsqa/configs/vlooper/env` | vlooper (compose `env_file`) | — | **0600** |
| `/opt/vpsqa/configs/vlooper/providers.yaml` | vlooper → `/etc/vlooper/providers.yaml` | **RO** | 0644 |
| `/opt/vpsqa/configs/vlooper/squid.conf` | vlooper-egress → `/etc/squid/squid.conf` | **RO** | 0644 |
| `/opt/vpsqa/configs/huefy/env` | huefy-bot (compose `env_file`) | — | **0600** |
| `/opt/vpsqa/models/huefy` | huefy-llama → `/models` | **RO** | dir 0755, файл **0444** |
| `vlooper_data` (named volume) | vlooper → `/data` | **RW** | — |

Бот видит **только** `compose.yml`, `.env`, `backups/` — `vault/`, `configs/` (включая `configs/vlooper/env`), `secrets/` ему недоступны.

## 7. БД: роли, базы, инициализация, миграции

**Инициализация** (`db/init/` → `docker-entrypoint-initdb.d`, исполняется один раз на пустом `pg_data`):
- `01-roles.sh`: роли `smlq_user`, `notekeeper_user`, `vpsqa_user`, `vlooper_user` — LOGIN, пароли из env, без суперправ.
- `02-databases.sh`: БД `smlq_db` (owner `smlq_user`), `notekeeper_db` (owner `notekeeper_user`), `vpsqa_db` (owner `vpsqa_user`), `vlooper_db` (owner `vlooper_user`); `CREATE EXTENSION vector` в `smlq_db` и `notekeeper_db` (в `vpsqa_db` и `vlooper_db` не нужен).

**Миграции схем — на приложениях** (инициализация БД схемы не создаёт):
| БД | Владелец схемы | Механизм |
|---|---|---|
| `smlq_db` | smlq_sfw | свои миграции при старте (задача S1, шов `IMemoryStore`) |
| `notekeeper_db` | notekeeper-mcp | `apply_migrations()` при старте (уже есть) |
| `vpsqa_db` | aw_devops_bot | `bot/migrations/0001_state.sql` при старте |
| `vlooper_db` | vlooper | свои SQL-миграции при старте (`schema_migrations`, advisory lock) |

**Схема state бота (`vpsqa_db`):**
```sql
CREATE TABLE deploys (
    id BIGSERIAL PRIMARY KEY,
    project TEXT NOT NULL,          -- smlq_sfw | notekeeper
    old_version TEXT, new_version TEXT NOT NULL,
    status TEXT NOT NULL,           -- pending | approved | done | failed | rolled_back
    ts TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE backups (
    id BIGSERIAL PRIMARY KEY,
    started_at TIMESTAMPTZ NOT NULL,
    kind TEXT NOT NULL,             -- daily | weekly | restore_test
    status TEXT NOT NULL,           -- ok | failed | sent | send_failed
    size_bytes BIGINT, detail TEXT
);
```

**Ротация паролей**: `ALTER ROLE … WITH PASSWORD` + синхронная правка `.env`/`config.json` (RUNBOOK). `initdb.d` повторно не исполняется.

## 8. Секреты и конфиги (нативные формы, источник — локальный `ansible-vault`)

**Источник истины — локальный `ansible/group_vars/all/vault.yml`, зашифрованный `ansible-vault` (в `.gitignore`, только на control-машине).** В репо лежит только шаблон `ansible/group_vars/all/vault.example.yml` с плейсхолдерами `CHANGE_ME`. Плейбук `ansible/secrets.yml` материализует значения в четыре нативных файла на хосте. Plaintext-секретов нет ни в git, ни в чате, ни в переписке с агентом; в примерах — только плейсхолдеры.

**Четыре файла на хосте, каждый в форме своего потребителя:**

| Файл на VPS | Читают | Содержимое |
|---|---|---|
| `/opt/vpsqa/.env` (0600) | compose, aw_devops_bot, backup.sh | инфра + notekeeper + бот + прокси (таблица ниже); vlooper — только версия и пароль БД |
| `/opt/vpsqa/configs/smlq/config.json` (0600) | только smlq_sfw | все секреты smlq в его формате: `telegram.api_id/api_hash/tdlib_db_key/husband_user_id`, `telegram.proxy=""`, `llm.endpoint/api_key/model`, `embedding_*`, `storage.dsn`, `metrics_bind=0.0.0.0:9090` |
| `/opt/vpsqa/configs/vlooper/env` (0600) | только vlooper (compose `env_file`) | `TG_BOT_TOKEN`, `TG_ALLOWED_USER_IDS`, `TG_CHAT_ID`, `GH_TOKEN_ENGINEER`, `GH_TOKEN_REVIEWER`, `DEEPSEEK_API_KEY`, `TOKENPLAN_API_KEY`, `ZAI_API_KEY`, `MODEL_PROVIDERS_PATH`, `DB_DSN` (пароль = `VLOOPER_DB_PASSWORD`), `HTTP_PROXY`/`HTTPS_PROXY=http://vlooper-egress:3128`, `ORG/BOT_LOGIN/REVIEWER_LOGIN`, `TZ` |
| `/opt/vpsqa/configs/huefy/env` (0600) | только huefy-bot (compose `env_file`) | `BOT_TOKEN`, `LLM_BASE_URL=http://huefy-llama:8080/v1`, `LLM_API_KEY` пустой, `LLM_MODEL=huefy`, `GROUP_REPLY_PROB`, `GROUP_COOLDOWN_SEC`, `GROUP_MIN_TEXT_LEN`, `GROUP_MAX_TEXT_LEN`, `GROUP_MIN_WORD_LEN`, `TZ` |
| `/opt/vpsqa/configs/vlooper/providers.yaml` (0644) | только vlooper → `/etc/vlooper/providers.yaml` (RO) | `default_model`/`escalated_model`, карта `providers` с `api`, `base_url`, `api_key_env`, `models`; без секретов |

**Почему секреты vlooper отдельно:** `.env` читают compose, `aw_devops_bot` и `backup.sh`. GitHub-PAT (запись в форк, создание PR) и ключи модели (`DEEPSEEK_API_KEY`, `TOKENPLAN_API_KEY`, `ZAI_API_KEY`) в этот файл не кладутся, чтобы компрометация deploy-бота не давала доступ к GitHub; в общем `.env` остаются только `VLOOPER_VERSION` и `VLOOPER_DB_PASSWORD` (нужны postgres/инициализации и деплою). Токен huefy (`BOT_TOKEN`) лежит только в `configs/huefy/env`, в общем `.env` остаётся лишь `HUEFY_VERSION`.

**Контракт `.env.example`** (секреты ≠ версии):

| Группа | Ключи | Тип |
|---|---|---|
| Версии (не секреты) | `SMLQ_VERSION`, `NOTEKEEPER_VERSION`, `VLOOPER_VERSION`, `HUEFY_VERSION` (голые semver-теги; откат = env-override процесса, `.env` бот не редактирует) | пины |
| Инфра-секреты | `TZ=Asia/Krasnoyarsk`, `POSTGRES_PASSWORD`, `SMLQ_DB_PASSWORD`, `NOTEKEEPER_DB_PASSWORD`, `VPSQA_DB_PASSWORD`, `VLOOPER_DB_PASSWORD` | секреты |
| notekeeper | `TG_BOT_TOKEN`, `TG_ALLOWED_USER_IDS` (плейсхолдер), `AI_LLM_URL`, `AI_API_KEY`, `AI_LLM_MODEL`, `AI_EMBED_URL`, `AI_EMBED_API_KEY`, `AI_EMBED_MODEL`, `VAULT_HOST_PATH=/opt/vpsqa/vault`, `VAULT_REPO_URL`, `VAULT_SSH_KEY_PATH=/opt/vpsqa/secrets/vault_ed25519`, `VAULT_GIT_SYNC_INTERVAL_SEC=300` | секреты + адреса |
| aw_devops_bot | `AW_DEVOPS_BOT_TOKEN`, `ADMIN_TG_ID` (whitelist, остальным silent drop) | секреты |
| tg-ws-proxy | `TG_PROXY_PORT=9999`, `TG_WS_PROXY_SECRET` (значение из vault, пинуется — иначе random при каждом старте), `TG_PROXY_PUBLIC_IP` | секрет + адрес |

**Правила vault:**

- `ansible/group_vars/all/vault.yml` — локальный, зашифрован `ansible-vault`, в `.gitignore`: в git не попадает **даже шифртекстом**. Значения вносит владелец на control-машине (`make vault-new`, `make vault-edit`).
- Схема ключей — `ansible/group_vars/all/vault.example.yml` с плейсхолдерами `CHANGE_ME`; плейбук `ansible/secrets.yml` фейл-фаст, если значение не заполнено.
- Пароль vault — в менеджере паролей админа и/или файле `0600` вне репо; передаётся плейбуку через `--ask-vault-pass` или `--vault-password-file`. В git, чат, CI и на VPS он не попадает.
- Без пароля `vault.yml` не читается; `git grep` по репо не находит ни одного значения из списка ключей.
- `.env.example` и `vault.example.yml` содержат плейсхолдеры (`<...>` / `CHANGE_ME`), никогда — рабочие значения.
- Репозиторий `vpsqa` — **public** (планируется): поэтому в нём нет и шифртекста секретов.
- Значения **не** генерируются на хосте: `TG_WS_PROXY_SECRET`, пароли БД и токены приходят из vault, чтобы пересоздание машины было детерминированным.

**Согласованность пароля БД**: `SMLQ_DB_PASSWORD` живёт в `.env` (нужен `01-roles.sh` и compose) **и** в `storage.dsn` внутри `config.json`; `VLOOPER_DB_PASSWORD` — в `.env` и в `DB_DSN` внутри `configs/vlooper/env`; плейбук фейл-фаст при расхождении (проверка вместо генерации). Ротация — оба места.

**GHCR-креды не нужны**: образы публичные (smlq_sfw проверен — анонимный manifest 200; notekeeper — public после первого пуша, задача N1). GitHub Actions Secrets — только в репо-источниках образов; для GHCR-push хватает встроенного `GITHUB_TOKEN` + `packages: write`.

## 9. aw_devops_bot — контракт

Python 3.12 / aiogram 3 (стек и паттерны notekeeper: клавиатуры `dp:` ≤64 байта, silent-drop middleware). State — `vpsqa_db` (§7). Команды:

| Команда | Действие |
|---|---|
| `/status` | хост (CPU/RAM/диск — PromQL к node-exporter через Prometheus API); контейнеры (state+health через proxy); версии запущенных образов; последний деплой и возраст последнего бэкапа |
| `/logs <service> [n]` | логи контейнера через socket-proxy (`GET /containers/{id}/logs?tail=n`), дефолт 50, cap 200 |
| `/deploy <project> [tag]` | двухфазный деплой (ниже) |
| `/rollback <project>` | тот же флоу на предыдущий тег из `deploys` |
| `/backup` | свежие бэкапы файлами в чат (`sendDocument`); >50 МБ — отчёт + подсказка SSH |
| `/proxy` | готовая ссылка `tg://proxy?server=${TG_PROXY_PUBLIC_IP}&port=${TG_PROXY_PORT}&secret=${TG_WS_PROXY_SECRET}` |

**Деплой-флоу** (скоуп — `smlq_sfw`, `notekeeper-mcp`, `notekeeper-bot`, `vlooper`; notekeeper — **атомарная пара** mcp+bot, один `NOTEKEEPER_VERSION`; vlooper — один сервис, `VLOOPER_VERSION`):
1. Резолв тега → `docker compose pull <services>` с env-override версии (env процесса > `.env`).
2. Inline `✅ Deploy vX.Y.Z / ❌ Cancel`, callback `dp:<32hex>:<action>`, TTL 10 мин, state в `vpsqa_db` (переживает рестарт бота).
3. Approve → `docker compose up -d --no-deps <services>` (инфраструктура не пересоздаётся).
4. Health-gate: poll `smlq_sfw:9090/health`, `notekeeper-bot:8080/health`, `notekeeper-mcp:4242/health`, `vlooper:8090/health`, таймаут 120 с + Docker health-статусы.
5. Отчёт (тег was→now, health, длительность) + запись в `deploys` (точка отката). Упавший health не откатывается автоматически — ручной `/rollback`.

**Митигации безопасности (Q8, приняты):**
1. Regex тега `^v?[0-9]+\.[0-9]+\.[0-9]+$|latest` — произвольный образ/тег невозможен;
2. Фиксированный белый список сервисов; subprocess без shell;
3. RO-маунты (`compose.yml`, `.env`, `backups`), callback TTL, silent-drop не-admin;
4. `DEPLOY_BOT.md`: «токен бота = административный ключ VPS; при компрометации — revoke через BotFather».

**Живучесть**: `restart: unless-stopped`; `depends_on` только postgres/socket-proxy; vlooper деплоится этим ботом (откат — `/rollback vlooper`), поэтому падение vlooper не требует SSH; сам бот в деплой-скоуп не входит; **обновление бота — только SSH** (`git pull && docker compose build bot && docker compose up -d aw_devops_bot`, Q7).

**Алерты (пуш)**: отдельный host systemd-timer `vpsqa-alerts.timer` раз в 5 минут запускает `scripts/alerts.sh` (не зависит от живости Docker): свободно < 10 ГиБ на `/`; RAM > 90%; контейнер из белого списка не `Up`; возраст последнего бэкапа > 26 ч. Отправка — `sendMessage` в `ADMIN_TG_ID`, токен из `.env` (0600), в лог не пишется; дедупликация — не чаще одного сообщения в час на тип, отдельное сообщение «восстановилось».

## 10. Бэкапы и восстановление

- **Ежедневно 04:00** (Asia/Krasnoyarsk, host cron `/etc/cron.d/vpsqa-backup` → `backup/backup.sh`):
  `pg_dump -Fc` × 4 (`smlq_db`, `notekeeper_db`, `vpsqa_db`, `vlooper_db`) → `backups/db/`; `tar czf` TDLib-сессии из `smlq_data` (`tdlib_db/`) → `tdlib/`; `tar czf /opt/vpsqa/vault` → `vault/`; ротация **7 daily + 4 weekly**; строка в `backups` (через `docker compose exec -T postgres psql`).
- **Еженедельно (воскресенье)**: тот же скрипт дополнительно собирает консолидированный архив → `split -b 45m` → части отправляются **самим backup.sh через curl** `sendDocument` → `ADMIN_TG_ID` (токен из `.env`), статус в `backups`. Доставка не зависит от живости бота.
- **`/backup` (бот)**: свежие файлы по категориям в чат; лимит Bot API **50 МБ/файл** (превышение — отчёт + SSH).
- **`restore.sh`**: стоп приложений → `pg_restore --clean` × 4 → распаковка tdlib-объёма и vault → `up -d`.
- **Принятые риски**: бэкапы на том же NVMe; offsite-бэкапы **не делаем** (решение владельца 2026-12-14) — риск потери VPS принят; TDLib-сессия и дампы транзитируют Telegram — только в приватный чат админа.
- **Секреты не бэкапятся**: `.env`, `configs/*`, `secrets/*` в архивы не входят; их источник — локальный зашифрованный `ansible/group_vars/all/vault.yml` на control-машине, пароль vault — в менеджере паролей. Пересоздание VPS = плейбук + restore БД.

## 11. tg-ws-proxy — спецификация

**Факты** (проверены по репо Flowseal/tg-ws-proxy, MIT, Python):
- «Локальный MTProto-прокси»: преобразует MTProto-трафик в WebSocket к Telegram DC; серверный режим официально поддержан (`-p 1443:1443`, ссылка `tg://proxy?server=…&port=1443&secret=dd…`).
- Готового образа нет (build.yml собирает только бинарники релизов; GHCR 401) → **сборка из исходников, пин commit-sha**: `build: https://github.com/Flowseal/tg-ws-proxy.git#<sha>`.
- Конфиг — env: `TG_WS_PROXY_HOST/PORT/SECRET/DC_IPS/CF_WORKER/NO_SECURE/FAKE_TLS_DOMAIN`.
- **Пустой `TG_WS_PROXY_SECRET` → random при каждом старте** → секрет из vault пинуется в `.env` плейбуком (иначе ссылка протухает после рестарта).
- Роль: **только телефон** (Q1); сеть `tgws_net`; порт публикации 9999 (Q3); метрики не снимаем (YAGNI).

**Путь расширения «пока напрямую»**:
- smlq_sfw через прокси = правка `config.json` (`telegram.proxy=tg://proxy?server=tg-ws-proxy&port=1443&secret=…`) — архитектура не меняется;
- notekeeper-bot через MTProto **невозможен** (HTTPS Bot API) — при блокировках понадобится SOCKS5-сайдкар = задача **N7** (вне v1).

## 12. Первый вход smlq (QR) — только SSH

Проверено: у smlq нет интерактивного stdin, QR печатается in-process (не в логи). Процедура:
```bash
docker compose stop smlq_sfw
docker compose run --rm --no-deps -it smlq_sfw   # сканировать QR другим устройством
docker compose up -d smlq_sfw
```

## 13. Зависимости от соседних репо (блокируют части стека)

**smlq_sfw (C++):**
- **S1** — SQLite→Postgres: PG-бэкенд за `IMemoryStore`, миграции `smlq_db` при старте, ключ `storage.dsn`, закрыть ADR. Блокирует деплой smlq в vpsqa.
- **S2** — `llm.api_key` (+embed-ключ) → `Authorization: Bearer` в `llama_client` (поле отсутствует, wire-формат уже OpenAI-совместимый).
- **S3** — `config.prod.json.example`: внешний API, `storage.dsn`, `proxy=""`, `metrics_bind=0.0.0.0:9090`.
- **S4** — доки: прод переезжает в vpsqa; K4: тег образа в его compose.yml отстаёт от `VERSION` (1.0.0 vs 1.5.0).
- **S5** (опц., вне v1) — метрики пула PG.

**notekeeper (на диске пока `../batrak`; CI PR/push уже есть — todo/023 закрыт):**
- **N1** — релизный воркфлоу GHCR (блокирует деплой notekeeper): `VERSION` (голый semver) + `on_wfd__release.yml` по образцу smlq_sfw (`resolve_version`, сборка двух образов `notekeeper-{mcp,bot}:{<ver>,latest}`, smoke до push, `packages: write` через `GITHUB_TOKEN`); после первого пуша — пакеты вручную в **public**.
- **N2** — `image:` к обоим `build:`-сервисам в `docker-compose.yml`.
- **N3** — внешний LLM API: `api_key="local"` захардкожен (`notekeeper_bot/__main__.py`) → `ai_llm_api_key` (env `AI_API_KEY`); в `embedder.py` нет auth → `AI_EMBED_API_KEY`.
- **N4** — `openssh-client` в `Dockerfile.mcp` (git без recommends его не тянет) + контракт `GIT_SSH_COMMAND`/known_hosts.
- **N5** — env-нейминг: `DB_NAME=notekeeper_db`, `DB_USER=notekeeper_user`, `AI_API_KEY`, `VAULT_REPO_URL`.
- **N6** — маркировка local-only (его compose/prometheus/grafana).
- **N8** — **один порт бота**: `/metrics` в aiohttp-приложение через `generate_latest()` (без новых зависимостей), удалить `MetricsServer`/`tg_metrics_port`/`TG_METRICS_PORT`/публикацию 9091; цель его локального prometheus → `notekeeper-bot:8080`.
- **N7** (будущее, вне v1) — SOCKS5-сайдкар, если боты потеряют прямой доступ к Telegram.

**vlooper (контракт — в его репо: README.md):**
- **V1** — релизный воркфлоу GHCR (блокирует деплой vlooper): `VERSION` + образ `ghcr.io/ai-warevo/vlooper:{<ver>,latest}`, public после первого пуша.
- **V2** — egress: OpenCode должен уважать `HTTP(S)_PROXY`; если нет — прокси заменяется iptables-правилом по IP контейнера, SPEC §2.

**huefy (контракт — в его репо: README.md):**
- **H1** — релизный воркфлоу GHCR (блокирует деплой huefy): `VERSION` + образ `ghcr.io/ai-warevo/huefy-bot:{<ver>,latest}`, public после первого пуша. Модель в образ не входит; vpsqa скачивает её по закреплённым ревизии и SHA-256.

## 14. Критерии приёмки стека (final gate)

1. `make check` зелёный: `docker compose config -q`, shellcheck всех скриптов, `ansible-lint` и `ansible-playbook --syntax-check`.
2. `docker ps --format '{{.Names}} {{.Ports}}'`: **единственный** published-порт — `0.0.0.0:9999→1443` (tg-ws-proxy); больше ничего.
3. 13/13 сервисов Up/healthy (`docker compose ps`), включая `huefy-llama`; `huefy-bot` работает без HTTP-health.
4. Prometheus: 5/5 целей `up` (`smlq_sfw:9090`, `notekeeper-bot:8080`, `notekeeper-mcp:4242`, `vlooper:8090`, `node-exporter:9100`).
5. Health-эндпоинты: smlq `/health` = authorized+connected; notekeeper-bot `:8080/health` и `:8080/metrics` (один порт); mcp `:4242/health`; vlooper `:8090/health` и `:8090/metrics`; huefy-llama `:8080/health`; `/metrics` всех приложений отвечают 200. У huefy-bot HTTP-эндпоинта нет: готовность — Up и ответ в Telegram.
6. Бот для `ADMIN_TG_ID`: `/status` (метрики хоста + контейнеры + версии), `/logs`, `/proxy` (ссылка совпадает с env), `/backup` (файл ≤50 МБ приходит); чужой Telegram — silent drop.
7. Деплой E2E: `/deploy <project> <текущий тег>` → Approve → health-gate → отчёт; `/rollback` → предыдущий тег → обратно; notekeeper перекатывается парой; vlooper деплоится и откатывается отдельным сервисом (health-gate `:8090`).
8. Бэкап: ручной `backup.sh` → 4 дампа + 2 tar + строка в `backups`; `/backup` доставляет файл; **restore-тест на локальной машине** из файлов, полученных через `/backup` (pg_restore --clean + распаковка) — validates оба механизма.
9. Телефон подключается по `tg://proxy`-ссылке; после рестарта контейнера ссылка не меняется (секрет пинован).
10. `ansible-playbook` повторный запуск идемпотентен (no-op не ломает стек).
11. Изоляция vlooper: из контейнера `vlooper` прямой запрос наружу не проходит; через `vlooper-egress` проходит только allowlist (`api.telegram.org`, GitHub, `api.deepseek.com`, `tokenplan.su`, `api.z.ai`, реестры); `vlooper` не достигает `notekeeper-*`, `smlq_sfw` и `docker-socket-proxy`.
12. Чистая машина: новый `inventory` + `ansible-playbook` с паролем vault поднимает стек с нуля; без пароля `ansible/group_vars/all/vault.yml` не читается; `git grep` не находит значений из списка ключей.
13. Алерты: остановленный контейнер из белого списка и имитация заполнения диска дают сообщение в Telegram; повторная проверка не спамит; восстановление приходит отдельным сообщением.
