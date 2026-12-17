# SPEC.md — `vpsqa`: контракт результата (что делаем)

> Единственный источник истины по «что». Порядок работ — [PLAN.md](PLAN.MD).
> Версия контракта v3.6 — Q1–Q10 и D1–D6 закрыты grill-интервью 2026-12-12; v3.2
> добавила `vlooper_db`/`vlooper_user` (общий Postgres), v3.3 — сервис `vlooper`,
> изолированную сеть `vlooper_net` и egress-прокси `vlooper-egress`, v3.4 — Ansible-
> провижининг и локальный `ansible-vault`-файл вне git как единственный источник секретов,
> v3.5 — приложение `huefy` (`huefy-bot` + `huefy-llama`, модель на хосте), v3.6 —
> host-бот `aw_devops_bot`: root-shell по Telegram, без Docker/БД/HTTP; старые команды
> деплоя/отката и Docker API-прокси убраны; v3.7 — `tg_ws_proxy` и Xray
> (VLESS + REALITY + Vision) для OneXray, два published-порта (9999/443), SNI
> маскировки и клиентская ссылка — из локального vault.

## 1. Границы

`vpsqa` = единый IaC-стек одного VPS: общий Postgres, host-бот `aw_devops_bot` с root-shell по Telegram, мониторинг (Prometheus, без Grafana), бэкапы, MTProto-прокси для телефона (`tg_ws_proxy`) и общесистемный VLESS + REALITY + Vision прокси для телефона (Xray/OneXray). Разворачивание — идемпотентный Ansible-плейбук с control-машины админа; секреты существуют только в локальном `ansible-vault`-файле вне git (в репо — шаблон с плейсхолдерами), plaintext-значений нет ни в git, ни в переписке.

**Осознанно НЕ входит** (вернуть по запросу): Grafana, Loki/Dozzle, WireGuard, MTProto для ботов, ComfyUI/tts (llama.cpp используется только как `huefy-llama`), домен/реверс-прокси, CI для самого vpsqa, авто-откат при упавшем health, отдельные рендер-скрипты конфигов (материализацию файлов делает Ansible).

## 2. Хост и топология

- VPS: текущие провайдер, площадка, железо и альтернативы — [docs/HOSTING.md](docs/HOSTING.md). Контрактный минимум — 4 vCPU / **16 ГБ** RAM / 100 ГБ; 16 ГБ — под vlooper с OpenCode и тестами, 8 ГБ для стека мало. Поддержаны **Ubuntu 24.04/26.04 LTS** amd64, KVM, IPv4, без GPU. Нужны 22/tcp (SSH), 9999/tcp (tg_ws_proxy) и 443/tcp (xray); SMTP/SIP стек не использует.
- Provisioning: `ansible-playbook ansible/site.yml` с control-машины (ноутбук) по SSH; поддержаны Ubuntu LTS 24.04/26.04 amd64; повторный прогон — `no-op` (идемпотентность), любая другая машина = новый `inventory` + тот же плейбук.
- Ресурсный бюджет (оценка, уточняется в Phase 8): лимиты сейчас включённых контейнеров ≈ 15.5 ГиБ (из них **vlooper 12 ГиБ** — основная нагрузка, huefy ≈ 2.25 ГиБ, прокси ≈ 0.38 ГиБ). Это потолки, а не резервы: на 16 ГиБ (фактически ≈15) сумма намеренно упирается в swap 4.5 ГиБ как аварийный буфер; при одной задаче vlooper остальные сервисы обычно не на пике. CPU-квоты у vlooper нет — доступны все 8 vCPU. При первом реальном C++ задании измерить пик; первый рычаг при давлении — снизить параллелизм CMake/Ninja, а не поднимать лимит. При включении новых сервисов пересчитать сумму; `tg_ws_proxy` (+256M) и `xray` (+128M) уже учтены. Диск: ОС+образы+кэш ≈ 10–13 ГиБ, данные/логи/воркспейсы/бэкапы и модель huefy (≈ 0.4 ГиБ) — переменная; 100 ГиБ минимум, 200+ предпочтительно. Swap 4.5 ГиБ — страховка, не замена RAM.
- Один Docker Engine, один compose-проект `name: vpsqa`.
- Шесть сетей: `vpsqa_net` — прикладной контур, **ноль published-портов**; `tgws_net` — только `tg_ws_proxy` (изолирован от стека); `xray_net` — только `xray` (изолирован от стека); `vlooper_net` (`internal: true`) — `vlooper`, `postgres` (для `vlooper_db`) и `prometheus`, без прямого выхода наружу; `egress_net` — обычный bridge только для `vlooper-egress` (выход в интернет, доступа к стеку нет); `huefy_net` (`internal: true`) — только `huefy-bot` и `huefy-llama`.
- Агент vlooper выходит в интернет **только** через `vlooper-egress` (HTTP-прокси с allowlist доменов); `postgres` (только для `vlooper_db`) и `prometheus` подключены к `vlooper_net` вторыми сетями — БД и scrape.
- Наружу: **22/tcp (SSH)** и два published-порта compose — **9999/tcp (tg_ws_proxy)** и **443/tcp (xray)**. UFW-правила для них декларативны (Docker публикует порты в обход UFW), защита — секрет MTProto и REALITY-аутентификация; других published-портов нет.
- Боты ходят в Telegram **напрямую** («пока» — путь расширения в §11). `aw_devops_bot` — host systemd-сервис вне Docker: Docker API и `docker.sock` ему не нужны, публичных портов он не открывает.
- Внешние зависимости: Telegram API (исходящий), внешний LLM API (chat — vlooper/smlq/notekeeper, embeddings — smlq/notekeeper), Hugging Face (модель huefy при деплое, закреплена по ревизии и SHA-256), GitHub API и GHCR (ветки/PR vlooper, образы), ConanCenter `center2.conan.io` (публичный Conan-реестр для C++ задач), конкретные хосты загрузки исходников Conan-зависимостей, приватный vault-репо (SSH deploy key RW).

```
Docker compose `name: vpsqa`:
  vpsqa_net: postgres, prometheus, node-exporter, smlq_sfw, notekeeper-*,
             huefy-bot
  vlooper_net (internal): vlooper, postgres, prometheus
  egress_net: vlooper-egress
  huefy_net (internal): huefy-bot, huefy-llama
  tgws_net: tg_ws_proxy
  xray_net: xray

Host systemd: aw_devops_bot — вне Docker, исходящий long polling к Telegram;
docker.sock и Docker API ему не нужны.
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

`postgres` (для `vlooper_db`) и `prometheus` дополнительно подключены к
`vlooper_net` (БД и scrape); сам `vlooper` в `vpsqa_net` не входит и наружу
выходит только через `vlooper-egress` — в allowlist также `api.telegram.org`, хосты
провайдеров моделей из `providers.yaml` (`api.deepseek.com`, `api.z.ai`, `tokenplan.su`)
публичный ConanCenter `center2.conan.io` и конкретные хосты загрузки исходников Conan-зависимостей (список — `allowed_domains` в `squid.conf`).

`huefy-bot` входит в `vpsqa_net` для Telegram и в `huefy_net` для модели; `huefy-llama`
доступен только из `huefy_net`, порт наружу не публикуется, модель читается с хоста
read-only.

## 3. Инвентарь портов

| Порт | Кто | Наружу? |
|---|---|---|
| 22/tcp | sshd | да (UFW allow + fail2ban) |
| 9999/tcp | tg_ws_proxy (контейнер :1443) | да (UFW allow; один из двух `ports:` в compose; защита — секрет) |
| 443/tcp | xray (VLESS + REALITY, контейнер :443) | да (UFW allow; published; защита — REALITY) |
| 5432 | postgres | нет |
| 9090 | prometheus | нет |
| 9100 | node-exporter | нет |
| 9090 | smlq_sfw (/metrics + /health) | нет |
| 4242 | notekeeper-mcp (/health + /metrics) | нет |
| 8080 | notekeeper-bot (/health + /metrics, задача N8) | нет |
| 8080 | huefy-llama (/health, только `huefy_net`) | нет |
| 8090 | vlooper (/health + /metrics) | нет |
| 1443 | tg_ws_proxy (внутренний listen) | нет (наружу через 9999) |

UFW-правила для 22/9999/443 — декларативны: Docker публикует 9999 и 443 в обход UFW.
`DOCKER-USER` не добавляем: порты публичны по назначению, защита — секреты и REALITY.

## 4. Контракты сервисов (compose.yml, `name: vpsqa`)

| Сервис | Образ | Сеть | Объёмы / маунты | Ключевые env | Healthcheck | depends_on |
|---|---|---|---|---|---|---|
| `postgres` | `pgvector/pgvector:pg17` (digest) | vpsqa_net + vlooper_net | `pg_data:/var/lib/postgresql/data`; `db/init:…/docker-entrypoint-initdb.d:ro` | `POSTGRES_PASSWORD`, `SMLQ_DB_PASSWORD`, `NOTEKEEPER_DB_PASSWORD`, `VPSQA_DB_PASSWORD`, `VLOOPER_DB_PASSWORD` | `pg_isready` | — |
| `prometheus` | `prom/prometheus:v3.16.0` (digest) | vpsqa_net + vlooper_net | `prometheus_data:/prometheus`; `observability/prometheus.yml:ro` | `--storage.tsdb.retention.time=15d`, scrape 5s / timeout 4s | `/-/healthy` | — |
| `node-exporter` | `prom/node-exporter` (digest) | vpsqa_net | `/proc`, `/sys`, `/` → RO, `--path.rootfs=/host` | — | HTTP `/health` | — |
| `smlq_sfw` | `ghcr.io/ai-warevo/smlq_sfw:${SMLQ_VERSION}` (образ публичный) | vpsqa_net | `smlq_data:/var/lib/smlq` (TDLib-сессия); `configs/smlq/config.json:/app/config.json:ro` | `TZ=Asia/Krasnoyarsk` | из образа (`tg_health_authorized 1` + `tg_health_connected 1`) | postgres(healthy) |
| `notekeeper-mcp` | `ghcr.io/ai-warevo/notekeeper-mcp:${NOTEKEEPER_VERSION}` (public после N1) | vpsqa_net | `${VAULT_HOST_PATH}:/vault` (RW); deploy key RO `/vault-ssh/id_ed25519` | `DB_DSN`, `AI_EMBED_*`, `VAULT_ROOT=/vault`, `GIT_SSH_COMMAND` | `:4242/health` | postgres(healthy) |
| `notekeeper-bot` | `ghcr.io/ai-warevo/notekeeper-bot:${NOTEKEEPER_VERSION}` | vpsqa_net | — | `TG_BOT_TOKEN`, `TG_ALLOWED_USER_IDS`, `DB_DSN`, `MCP_URL`, `AI_LLM_*` (N8: один порт, `TG_METRICS_PORT` удалён) | `:8080/health` + `:8080/metrics` | postgres(healthy), mcp(started) |
| `tg_ws_proxy` | `build: https://github.com/Flowseal/tg-ws-proxy.git#22e3bb111c68856f873bd1514be59afadc07e605` | **tgws_net** | — | `TG_WS_PROXY_HOST=0.0.0.0`, `TG_WS_PROXY_PORT=1443`, `TG_WS_PROXY_SECRET` (обязателен — иначе random при каждом старте), `TG_WS_PROXY_DC_IPS` (дефолт) | по логам (`tg://proxy`) | — |
| `xray` | `ghcr.io/xtls/xray-core@sha256:9812e382e229e9ed63fd179bf1a4e3fe244c12ff3ae4fd8128745d79c87575ab` (v26.11.9) | **xray_net** | `configs/xray/config.json:/usr/local/etc/xray/config.json:ro` | — (конфиг `config.json`) | — (нет healthcheck) | — |
| `vlooper` | `ghcr.io/ai-warevo/vlooper:${VLOOPER_VERSION}` (public после V1) | **vlooper_net** (второй сетью у postgres/prometheus) | `vlooper_data:/data`; `vlooper_conan:/opt/conan2`; `vlooper_ccache:/opt/ccache`; `configs/vlooper/env` через `env_file` | `DB_DSN`, `VLOOPER_*` из `configs/vlooper/env`, `CONAN_HOME=/opt/conan2`, `CCACHE_DIR=/opt/ccache`, `TZ` | `:8090/health` + `:8090/metrics` | postgres(healthy) |
| `vlooper-egress` | `ubuntu/squid` (digest, пин при генерации) | vlooper_net + **egress_net** | `configs/vlooper/squid.conf:ro` | `--foreground` | `squid -k check` | — |
| `huefy-llama` | `ghcr.io/ggml-org/llama.cpp:server` (digest) | **huefy_net** (internal) | `models/huefy:/models:ro` | `--model`, `--alias huefy`, `--ctx-size 512` | `:8080/health` | — |
| `huefy-bot` | `ghcr.io/ai-warevo/huefy-bot:${HUEFY_VERSION}` (public после H1) | vpsqa_net + **huefy_net** | — | `BOT_TOKEN`, `LLM_BASE_URL=http://huefy-llama:8080/v1`, `GROUP_*` из `configs/huefy/env` | — (long polling; `restart: unless-stopped`) | huefy-llama(healthy) |

Политика запуска: `restart: unless-stopped` у всех; `smlq_sfw`, `vlooper`, `vlooper-egress`, `huefy-bot`, `tg_ws_proxy`, `xray` — `read_only: true` + tmpfs `/tmp`; `vlooper` и `huefy-bot` — uid 10001, `cap_drop: ALL`, `no-new-privileges`; `xray` — uid `65532:65532`, `cap_drop: ALL`, `no-new-privileges`; `tg_ws_proxy` — non-root пользователь образа, `cap_drop: ALL`, `no-new-privileges`; `vlooper` volumes — `/data`, writable-кэш `/opt/conan2` и ccache `/opt/ccache`. `huefy-llama` — без публикации порта, только в `huefy_net`, `cap_drop: ALL`, `no-new-privileges`, модель read-only. Лимиты памяти: postgres 768M, prometheus 512M, node-exporter 64M, smlq_sfw 2G, notekeeper-mcp 384M, notekeeper-bot 384M, tg_ws_proxy 256M, xray 128M, **vlooper 12G (pids 2048, без CPU-квоты), vlooper-egress 128M, huefy-llama 2G, huefy-bot 256M**. Готовность — только через healthcheck-условия, не порядок запуска; у `tg_ws_proxy` и `xray` healthcheck нет — готовность по Up/порту/логам и телефону.

## 5. Docker API

Docker socket не монтируется ни в один контейнер. `aw_devops_bot` — host systemd-сервис и
Docker API не использует. Обновление стека остаётся ручной операцией владельца:
`make deploy` / `docker compose`; автоматического деплоя из Telegram нет.

## 6. Маунты и права доступа

| Путь на хосте | В какой контейнер | Режим | Права |
|---|---|---|---|
| `/etc/aw-devops-bot/config.json` | host-сервис aw_devops_bot (не контейнер) | — | **0600**, root:root |
| `/opt/vpsqa/configs/smlq/config.json` | smlq_sfw → `/app/config.json` | **RO** | **0600** |
| `/opt/vpsqa/secrets/vault_ed25519` | notekeeper-mcp → `/vault-ssh/id_ed25519` | **RO** | **0600** |
| `/opt/vpsqa/vault` | notekeeper-mcp → `/vault` | **RW** | dir `chown 10001:10001` (uid образа) |
| `/opt/vpsqa/configs/vlooper/env` | vlooper (compose `env_file`) | — | **0600** |
| `/opt/vpsqa/configs/vlooper/providers.yaml` | vlooper → `/etc/vlooper/providers.yaml` | **RO** | 0644 |
| `/opt/vpsqa/configs/vlooper/squid.conf` | vlooper-egress → `/etc/squid/squid.conf` | **RO** | 0644 |
| `/opt/vpsqa/configs/huefy/env` | huefy-bot (compose `env_file`) | — | **0600** |
| `/opt/vpsqa/configs/xray/config.json` | xray → `/usr/local/etc/xray/config.json` | **RO** | **0640**, root:65532 |
| `/opt/vpsqa/models/huefy` | huefy-llama → `/models` | **RO** | dir 0755, файл **0444** |
| `vlooper_data` (named volume) | vlooper → `/data` | **RW** | — |
| `vlooper_conan` (named volume) | vlooper → `/opt/conan2` | **RW** | — |
| `vlooper_ccache` (named volume) | vlooper → `/opt/ccache` | **RW** | — |

`aw_devops_bot` работает от root и вне контейнеров, поэтому видит весь хост. В его
собственный процесс передаются только `PATH`, `HOME`, `LANG`, `USER`, `TERM`; токен и
пароль в окружение shell-команд не попадают.

## 7. БД: роли, базы, инициализация, миграции

**Инициализация** (`db/init/` → `docker-entrypoint-initdb.d`, исполняется один раз на пустом `pg_data`):
- `01-roles.sh`: роли `smlq_user`, `notekeeper_user`, `vpsqa_user`, `vlooper_user` — LOGIN, пароли из env, без суперправ.
- `02-databases.sh`: БД `smlq_db` (owner `smlq_user`), `notekeeper_db` (owner `notekeeper_user`), `vpsqa_db` (owner `vpsqa_user`), `vlooper_db` (owner `vlooper_user`); `CREATE EXTENSION vector` в `smlq_db` и `notekeeper_db` (в `vpsqa_db` и `vlooper_db` не нужен).

**Миграции схем — на приложениях** (инициализация БД схемы не создаёт):
| БД | Владелец схемы | Механизм |
|---|---|---|
| `smlq_db` | smlq_sfw | свои миграции при старте (задача S1, шов `IMemoryStore`) |
| `notekeeper_db` | notekeeper-mcp | `apply_migrations()` при старте (уже есть) |
| `vpsqa_db` | — | зарезервирована под будущие бэкапы; приложение её пока не использует |
| `vlooper_db` | vlooper | свои SQL-миграции при старте (`schema_migrations`, advisory lock) |

У `aw_devops_bot` нет БД и миграций: всё состояние (парольная сессия и признак занятости)
живёт в памяти процесса и сбрасывается при рестарте.

**Ротация паролей**: `ALTER ROLE … WITH PASSWORD` + синхронная правка `.env`/`config.json` (RUNBOOK). `initdb.d` повторно не исполняется.

## 8. Секреты и конфиги (нативные формы, источник — локальный `ansible-vault`)

**Источник истины — локальный `ansible/group_vars/all/vault.yml`, зашифрованный `ansible-vault` (в `.gitignore`, только на control-машине).** В репо лежит только шаблон `ansible/group_vars/all/vault.example.yml` с плейсхолдерами `CHANGE_ME`. Плейбуки Ansible материализуют значения в нативные файлы на хосте. Plaintext-секретов нет ни в git, ни в чате, ни в переписке с агентом; в примерах — только плейсхолдеры.

**Нативные файлы на хосте, каждый в форме своего потребителя:**

| Файл на VPS | Читают | Содержимое |
|---|---|---|
| `/opt/vpsqa/.env` (0600) | compose, backup.sh | инфра + notekeeper + прокси (таблица ниже); vlooper — только версия и пароль БД |
| `/etc/aw-devops-bot/config.json` (0600) | только root-сервис aw_devops_bot | `bot_token`, `admin_id` = `telegram_owner_ids[0]`, `password` (>= 16 символов); `EnvironmentFile` у systemd нет |
| `/opt/vpsqa/configs/smlq/config.json` (0600) | только smlq_sfw | все секреты smlq в его формате: `telegram.api_id/api_hash/tdlib_db_key/husband_user_id`, `telegram.proxy=""`, `llm.endpoint/api_key/model`, `embedding_*`, `storage.dsn`, `metrics_bind=0.0.0.0:9090` |
| `/opt/vpsqa/configs/vlooper/env` (0600) | только vlooper (compose `env_file`) | `TG_BOT_TOKEN`, `TG_ALLOWED_USER_IDS`, `TG_CHAT_ID`, `GH_TOKEN_ENGINEER`, `GH_TOKEN_REVIEWER`, `DEEPSEEK_API_KEY`, `TOKENPLAN_API_KEY`, `ZAI_API_KEY`, `MODEL_PROVIDERS_PATH`, `DB_DSN` (пароль = `VLOOPER_DB_PASSWORD`), `CONAN_HOME=/opt/conan2`, `CCACHE_DIR=/opt/ccache`, `CMAKE_C_COMPILER_LAUNCHER`/`CMAKE_CXX_COMPILER_LAUNCHER=ccache`, `HTTP_PROXY`/`HTTPS_PROXY=http://vlooper-egress:3128`, `ORG/BOT_LOGIN/REVIEWER_LOGIN`, `TZ` |
| `/opt/vpsqa/configs/huefy/env` (0600) | только huefy-bot (compose `env_file`) | `BOT_TOKEN`, `LLM_BASE_URL=http://huefy-llama:8080/v1`, `LLM_API_KEY` пустой, `LLM_MODEL=huefy`, `GROUP_REPLY_PROB`, `GROUP_COOLDOWN_SEC`, `GROUP_MIN_TEXT_LEN`, `GROUP_MAX_TEXT_LEN`, `GROUP_MIN_WORD_LEN`, `TZ` |
| `/opt/vpsqa/configs/xray/config.json` (0640, root:65532) | только xray (RO в `/usr/local/etc/xray/config.json`) | VLESS-инбаунд: UUID, `flow=xtls-rprx-vision`, REALITY `target`/`serverNames` (SNI), `privateKey`, `shortIds`; outbound `freedom`; routing блокирует `geoip:private`. Приватный ключ и UUID — только здесь |
| `/opt/vpsqa/configs/vlooper/providers.yaml` (0644) | только vlooper → `/etc/vlooper/providers.yaml` (RO) | `default_model`/`escalated_model`, карта `providers` с `api`, `base_url`, `api_key_env`, `models`; без секретов |

**Почему секреты vlooper отдельно:** `.env` читают compose и будущий `backup.sh`. GitHub-PAT (запись в форк, создание PR) и ключи модели (`DEEPSEEK_API_KEY`, `TOKENPLAN_API_KEY`, `ZAI_API_KEY`) в этот файл не кладутся; в общем `.env` остаются только `VLOOPER_VERSION` и `VLOOPER_DB_PASSWORD` (нужны postgres/инициализации и деплою). Токен huefy (`BOT_TOKEN`) лежит только в `configs/huefy/env`, в общем `.env` остаётся лишь `HUEFY_VERSION`.

**Контракт `.env.example`** (секреты ≠ версии):

| Группа | Ключи | Тип |
|---|---|---|
| Версии (не секреты) | `SMLQ_VERSION`, `NOTEKEEPER_VERSION`, `VLOOPER_VERSION`, `HUEFY_VERSION` (голые semver-теги; откат = правка пина в `vars.yml`/`.env` владельцем, автоматического деплоя нет) | пины |
| Инфра-секреты | `TZ=Asia/Krasnoyarsk`, `POSTGRES_PASSWORD`, `SMLQ_DB_PASSWORD`, `NOTEKEEPER_DB_PASSWORD`, `VPSQA_DB_PASSWORD`, `VLOOPER_DB_PASSWORD` | секреты |
| notekeeper | `TG_BOT_TOKEN`, `TG_ALLOWED_USER_IDS` (плейсхолдер), `AI_LLM_URL`, `AI_API_KEY`, `AI_LLM_MODEL`, `AI_EMBED_URL`, `AI_EMBED_API_KEY`, `AI_EMBED_MODEL`, `VAULT_HOST_PATH=/opt/vpsqa/vault`, `VAULT_REPO_URL`, `VAULT_SSH_KEY_PATH=/opt/vpsqa/secrets/vault_ed25519`, `VAULT_GIT_SYNC_INTERVAL_SEC=300` | секреты + адреса |
| Прокси для телефона | `TG_PROXY_PORT=9999`, `TG_WS_PROXY_SECRET` (значение из vault, пинуется — иначе random при каждом старте), `VPS_PUBLIC_IP` (публичный IPv4 для ссылок обоих прокси), `XRAY_PORT=443` (внешний порт Xray; внутри Reality слушает 443) | секрет + адреса/порты |

Клиентская `vless://`-ссылка для OneXray на хосте не хранится: владелец получает её локально
через `make xray-link` (читает localhost + vault, печатает в терминал). Серверный
`configs/xray/config.json` — единственный Xray-файл на хосте.

Секреты `aw_devops_bot` (`aw_devops_bot_token`, `aw_devops_bot_password`) в `.env` не входят:
роль `aw_devops_bot` пишет их в `/etc/aw-devops-bot/config.json`. Пароль — не короче 16
символов; токен и пароль не печатаются (`no_log`).

**Правила vault:**

- `ansible/group_vars/all/vault.yml` — локальный, зашифрован `ansible-vault`, в `.gitignore`: в git не попадает **даже шифртекстом**. Значения вносит владелец на control-машине (`make vault-new`, `make vault-edit`).
- Схема ключей — `ansible/group_vars/all/vault.example.yml` с плейсхолдерами `CHANGE_ME`; плейбук `ansible/secrets.yml` фейл-фаст, если значение не заполнено.
- Пароль vault — в менеджере паролей админа и/или файле `0600` вне репо; передаётся плейбуку через `--ask-vault-pass` или `--vault-password-file`. В git, чат, CI и на VPS он не попадает.
- Без пароля `vault.yml` не читается; `git grep` по репо не находит ни одного значения из списка ключей.
- `.env.example` и `vault.example.yml` содержат плейсхолдеры (`<...>` / `CHANGE_ME`), никогда — рабочие значения.
- Репозиторий `vpsqa` — **public** (планируется): поэтому в нём нет и шифртекста секретов.
- Значения **не** генерируются на хосте: `tg_ws_proxy_secret`, `vps_public_ip`, `xray_vless_uuid`, `xray_reality_private_key`, `xray_reality_public_key`, `xray_reality_short_id`, `xray_reality_sni`, пароли БД и токены приходят из vault, чтобы пересоздание машины было детерминированным. `xray_reality_sni` — домен без схемы/порта; в репозитории хранится только факт наличия ключа и критерии, реального домена нет.

**Согласованность пароля БД**: `SMLQ_DB_PASSWORD` живёт в `.env` (нужен `01-roles.sh` и compose) **и** в `storage.dsn` внутри `config.json`; `VLOOPER_DB_PASSWORD` — в `.env` и в `DB_DSN` внутри `configs/vlooper/env`; плейбук фейл-фаст при расхождении (проверка вместо генерации). Ротация — оба места.

**GHCR-креды не нужны**: образы публичные (smlq_sfw проверен — анонимный manifest 200; notekeeper — public после первого пуша, задача N1). GitHub Actions Secrets — только в репо-источниках образов; для GHCR-push хватает встроенного `GITHUB_TOKEN` + `packages: write`.

## 9. aw_devops_bot — контракт

Host systemd-сервис на Rust (`teloxide` + `tokio`) вне Docker, работает от root. Код —
`bot/`; бинарь собирается на control-машине (`make bot-build`) и копируется Ansible, на VPS
rustc/cargo не ставятся. Конфиг `/etc/aw-devops-bot/config.json`, 0600 root:
`bot_token`, `admin_id`, `password` (не короче 16 символов). `EnvironmentFile` у systemd нет.

- **Доступ.** Только `from.id == admin_id` в private-чате с тем же id. Остальные
  пользователи, группы, каналы и нетекстовые сообщения молча отбрасываются; ни id, ни
  текст в лог не пишутся.
- **Сессия.** Два состояния: заблокирован / разблокирован. `login` запоминает момент входа
  на монотонных часах; TTL ровно 30 минут, команды его не продлевают, повторный успешный
  логин начинает новый интервал, `/lock` сбрасывает, рестарт всегда заблокирован.
  Неудачный логин открытую сессию не закрывает.
- **Команды.** `/start`, `/help` — справка и статус; `/login <пароль>` — разблокировать;
  `/lock` — заблокировать. В разблокированном состоянии любой другой текст (включая
  строки, начинающиеся с `/`) — bash-команда. В заблокированном состоянии любой другой
  текст — попытка пароля. Пароль при успешном входе удаляется из чата best-effort;
  удаление не блокирует разблокировку.
- **Одновременно одна команда.** Новая команда во время выполнения получает ответ
  «занято» и не ставится в очередь. `/lock` и `/login` обрабатываются независимо и не
  ждут shell. Команда, принятая до истечения TTL, дорабатывает и присылает результат
  даже после TTL или `/lock`.
- **Shell.** `bash -lc <команда>` от root, cwd `/root`, stdin `/dev/null`, stdout и stderr
  в один pipe, отдельная process group. Окружение собирается явно: `PATH`, `HOME`, `LANG`,
  `USER`, `TERM`. Лимит — 10 минут и 20 МиБ вывода; при таймауте/переполнении группа
  получает SIGKILL, после выхода shell оставшиеся процессы группы тоже завершаются.
- **Ответ.** Всегда статус и длительность: `exit N`, `signal N`, `timeout`, `output limit`,
  `spawn failed`. Короткий вывод (не более 3500 UTF-16-единиц вместе с заголовком,
  валидный UTF-8, без NUL и управляющих символов кроме `\n`, `\r`, `\t`) — текстом без
  `parse_mode`. Иначе — `.log` через `sendDocument`, имя `command-<message_id>.log`, в
  подписи статус/длительность/пометка обрезки. Пустой вывод — короткое сообщение со
  статусом.
- **Telegram.** Long polling с timeout 30 секунд, `drop_pending_updates()` на старте,
  штатный backoff/429 teloxide для `getUpdates`. `sendMessage`/`sendDocument` повторяются
  до 5 попыток с backoff/`retry_after`; 4xx кроме 429 не повторяются. Токен, URL с
  токеном, команда и вывод не логируются; `default_handler` и `error_handler` диспетчера
  пустые, логгер не инициализируется.
- **Обновление.** `make bot-build` на control-машине, затем `make deploy`; роль
  `aw_devops_bot` копирует бинарь, пишет конфиг/unit и перезапускает сервис. Роль ставится
  всегда и не зависит от `vpsqa_enabled_apps`; при отсутствии бинаря падает до изменений
  на сервере с подсказкой `make bot-build`.

Старые `/status`, `/logs`, `/deploy`, `/rollback`, `/backup`, `/proxy`, БД-состояние,
HTTP-health, подтверждения и белый список команд не входят в контракт. Алерты (пуш)
остаются отдельной будущей задачей 4.3, не частью этого бота; `ADMIN_TG_ID` и
`AW_DEVOPS_BOT_TOKEN` из общего `.env` удалены.

## 10. Бэкапы и восстановление

- **Ежедневно 04:00** (Asia/Krasnoyarsk, host cron `/etc/cron.d/vpsqa-backup` → `backup/backup.sh`):
  `pg_dump -Fc` × 4 (`smlq_db`, `notekeeper_db`, `vpsqa_db`, `vlooper_db`) → `backups/db/`; `tar czf` TDLib-сессии из `smlq_data` (`tdlib_db/`) → `tdlib/`; `tar czf /opt/vpsqa/vault` → `vault/`; ротация **7 daily + 4 weekly**. Статус можно писать в `vpsqa_db` (таблица `backups` появится вместе с 4.1; бот её не создаёт).
- **Еженедельно (воскресенье)**: тот же скрипт дополнительно собирает консолидированный архив на диске. Доставка бэкапов в Telegram не входит: старые `/backup` и `sendDocument` из `backup.sh` удалены.
- **`restore.sh`**: стоп приложений → `pg_restore --clean` × 4 → распаковка tdlib-объёма и vault → `up -d`.
- **Принятые риски**: бэкапы на том же NVMe; offsite-бэкапы **не делаем** (решение владельца 2026-12-14) — риск потери VPS принят; дампы и TDLib-сессия остаются на хосте.
- **Секреты не бэкапятся**: `.env`, `configs/*`, `secrets/*`, `/etc/aw-devops-bot/config.json` в архивы не входят; их источник — локальный зашифрованный `ansible/group_vars/all/vault.yml` на control-машине, пароль vault — в менеджере паролей. Пересоздание VPS = плейбук + restore БД.

## 11. tg_ws_proxy — спецификация

**Факты** (проверены по репо Flowseal/tg-ws-proxy, MIT, Python):
- «Локальный MTProto-прокси»: преобразует MTProto-трафик в WebSocket к Telegram DC; серверный режим официально поддержан (`-p 1443:1443`, ссылка `tg://proxy?server=…&port=1443&secret=dd…`).
- Готового образа нет (build.yml собирает только бинарники релизов; GHCR 401) → **сборка из исходников, пин commit-sha**: `build: https://github.com/Flowseal/tg-ws-proxy.git#22e3bb111c68856f873bd1514be59afadc07e605`.
- Dockerfile: `python:3.12-slim`, non-root `app`, tini, `EXPOSE 1443`, конфиг только через env; готовность — по логам (`tg://proxy`).
- Конфиг — env: `TG_WS_PROXY_HOST/PORT/SECRET/DC_IPS/CF_WORKER/NO_SECURE/PROXY_PROTOCOL/FAKE_TLS_DOMAIN`.
- **Пустой `TG_WS_PROXY_SECRET` → random при каждом старте** → секрет из vault пинуется в `.env` плейбуком (иначе ссылка протухает после рестарта). Секрет — ровно 32 hex; лог печатает `tg://proxy` с контейнерным IP/1443 и секретом с префиксом `dd`; телефонная ссылка подставляет публичный IPv4 и 9999.
- Роль: **только телефон** (Q1); сеть `tgws_net`; порт публикации 9999 (Q3); метрики не снимаем (YAGNI). UFW allow декларативен (Docker публикует в обход), защита — секрет.

**Путь расширения «пока напрямую»**:
- smlq_sfw через прокси = правка `config.json` (`telegram.proxy=tg://proxy?server=tg_ws_proxy&port=1443&secret=…`) — архитектура не меняется;
- notekeeper-bot через MTProto **невозможен** (HTTPS Bot API) — при блокировках понадобится SOCKS5-сайдкар = задача **N7** (вне v1).

### 11.1. Xray (VLESS + REALITY + Vision) для OneXray — спецификация

**Факты** (проверены по XTLS/Xray-core v26.11.9 и официальному образу):
- Сервер — `ghcr.io/xtls/xray-core@sha256:9812e382e229e9ed63fd179bf1a4e3fe244c12ff3ae4fd8128745d79c87575ab` (v26.11.9), rootless, без shell, бинарь `/usr/local/bin/xray`, uid `65532`, конфиг `/usr/local/etc/xray/config.json`. Готовность — по Up/порту, healthcheck нет.
- Инбаунд: VLESS на `0.0.0.0:443`, `flow=xtls-rprx-vision`, `decryption=none`, транспорт RAW (`type=tcp` в клиентской ссылке), REALITY с `target`/`serverNames` = SNI, `privateKey` и `shortIds`; outbound `freedom`; routing блокирует `geoip:private`.
- SNI/target (`xray_reality_sni`) — **секретное значение в vault**, в репозитории конкретного домена нет. Критерии выбора: TLS 1.3 + H2 + X25519MLKEM768, без редиректа, желательно не общий CDN. Владелец вносит через `make vault-edit`.
- Клиент — OneXray (iOS 16+, официальный App Store), системный VPN; Chrome на iPhone идёт через него. Ссылка `vless://` с UUID, публичным ключом, shortId, SNI и fingerprint `chrome`; генерируется локально `make xray-link` из vault и на хосте не хранится.
- Сеть `xray_net`, публикация `${XRAY_PORT:-443}:443/tcp`; защита — REALITY-аутентификация, порт публичен по назначению. Только телефон/браузер владельца, не для ботов; с `tg_ws_proxy` не смешивается (Telegram-only MTProto vs общесистемный прокси). При включённом VPN OneXray MTProto-прокси в Telegram лучше не включать.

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

1. `make check` и `make bot-check` зелёные: `docker compose config -q`, shellcheck всех скриптов, `ansible-lint`, `ansible-playbook --syntax-check`, Rust fmt/clippy/tests.
2. `docker ps --format '{{.Names}} {{.Ports}}'`: только два published-порта — `0.0.0.0:9999→1443` (tg_ws_proxy) и `0.0.0.0:443→443` (xray); больше ничего.
3. 12/12 сервисов Up/healthy (`docker compose ps`), включая `huefy-llama`; `huefy-bot` работает без HTTP-health, `tg_ws_proxy` и `xray` — по Up/порту/логам.
4. Prometheus: 5/5 целей `up` (`smlq_sfw:9090`, `notekeeper-bot:8080`, `notekeeper-mcp:4242`, `vlooper:8090`, `node-exporter:9100`).
5. Health-эндпоинты: smlq `/health` = authorized+connected; notekeeper-bot `:8080/health` и `:8080/metrics` (один порт); mcp `:4242/health`; vlooper `:8090/health` и `:8090/metrics`; huefy-llama `:8080/health`; `/metrics` всех приложений отвечают 200. У huefy-bot HTTP-эндпоинта нет: готовность — Up и ответ в Telegram.
6. `aw_devops_bot` для владельца: `/start`/`/help` показывают справку; неверный пароль даёт
   ошибку, верный (`/login` и plain-text) разблокирует и удаляет сообщение с паролем;
   `id`, `false`, длинный вывод и `/lock` работают; чужой аккаунт/группа — silent drop;
   после рестарта сервис снова требует пароль, старые Telegram-сообщения не выполняются.
7. Обновление бота: `make bot-build` + `make deploy` копирует бинарь, роль пишет config/unit
   и перезапускает `aw_devops_bot`; повторный `make deploy` даёт `changed=0`, сервис
   `active`, в журнале нет пароля, токена и команд. Автоматического deploy/rollback из
   Telegram нет.
8. Бэкап: ручной `backup.sh` → 4 дампа + 2 tar; **restore-тест на локальной машине** из
   скопированных файлов (pg_restore --clean + распаковка) — validates оба механизма.
9. Телефон: Telegram подключается по `tg://proxy`-ссылке (публичный IPv4, 9999, `dd`+секрет); после рестарта контейнера ссылка не меняется (секрет пинован). OneXray импортирует `vless://` из `make xray-link`, системный VPN поднят, Chrome на iPhone видит IPv4 VPS и открывает заблокированный ресурс.
10. `ansible-playbook` повторный запуск идемпотентен (no-op не ломает стек).
11. Изоляция vlooper: из контейнера `vlooper` прямой запрос наружу не проходит; через `vlooper-egress` проходит только allowlist (`api.telegram.org`, GitHub, `api.deepseek.com`, `tokenplan.su`, `api.z.ai`, `center2.conan.io`, источники Conan-зависимостей и реестры); `vlooper` не достигает `notekeeper-*` и `smlq_sfw`. Сети `tgws_net` и `xray_net` содержат только свои контейнеры; стек не достигает прокси, Xray не достигает приватных сетей.
12. Чистая машина: новый `inventory` + `ansible-playbook` с паролем vault поднимает стек с нуля; без пароля `ansible/group_vars/all/vault.yml` не читается; `git grep` не находит значений из списка ключей.
13. Алерты (будущая 4.3): остановленный контейнер из белого списка и имитация заполнения диска дают сообщение в Telegram владельцу; повторная проверка не спамит; восстановление приходит отдельным сообщением.
