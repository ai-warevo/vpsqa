# PROXY_TGWS.md — MTProto-прокси для Telegram (tg_ws_proxy)

Единственное место, где зафиксированы клиент, запуск и нюансы tg_ws_proxy. Прогоняет
через VPS только трафик самого Telegram (MTProto встроен в клиент Telegram);
общесистемный прокси телефона — [PROXY_FOREST.md](PROXY_FOREST.md) (OneXray), выход в
сеть с рабочей машины — [PROXY_NOSOK.md](PROXY_NOSOK.md), серверный контракт —
[SPEC.md §11](../SPEC.md), шаг включения — [PLAN.md 2.4](../PLAN.md).

## Текущее

- Сервис: **tg_ws_proxy** — https://github.com/Flowseal/tg_ws_proxy (MIT): принимает
  MTProto от клиента, к Telegram DC ходит по WebSocket (TLS).
- Клиент: приложение Telegram (iPhone/Android/Desktop) — MTProto-прокси встроен, ссылка
  `tg://proxy?...` открывается в один тап; отдельный клиент ставить не нужно.
- Апстрим, проверено 2026-12-17: head `22e3bb111c68856f873bd1514be59afadc07e605`
  (2026-12-13). В корне репо есть Dockerfile (python:3.12-slim, non-root `app`, tini,
  `EXPOSE 1443`, конфиг только через env) → compose собирает образ прямо из пина SHA;
  готового образа в GHCR нет.

## Состояние в репо

Каркас готов, сервиса в compose.yml ещё нет (включение — отдельный шаг):

| Готово | Где |
| --- | --- |
| Сеть `tgws_net` (пока без консьюмеров) | [compose.yml](../compose.yml) |
| UFW allow 9999/tcp | [ufw роль](../ansible/roles/ufw/tasks/main.yml) |
| `tg_proxy_port: 9999` | [vars.yml](../ansible/group_vars/all/vars.yml) |
| Ключи `tg_ws_proxy_secret`, `vps_public_ip` (CHANGE_ME) | [vault.example.yml](../ansible/group_vars/all/vault.example.yml) |
| Ассерты ключей при включённом `tg_ws_proxy` (секрет — 32 hex) | [роль files](../ansible/roles/files/tasks/main.yml) |
| Гейтинг `TG_WS_PROXY_SECRET`/`VPS_PUBLIC_IP` в `.env` | [env.j2](../ansible/roles/files/templates/env.j2) |
| Ключи в контракте `.env` | [.env.example](../.env.example) + [check-env-example.sh](../scripts/check-env-example.sh) |

Не хватает для запуска: сервис `tg_ws_proxy` в compose.yml (блок ниже), `tg_ws_proxy` в
`vpsqa_enabled_apps`, два значения в vault (вносит владелец). Xray/OneXray — отдельный
прокси и отдельный сервис, см. [PROXY_FOREST.md](PROXY_FOREST.md).

## Как включить

1. Владелец генерирует секрет на control-машине: `openssl rand -hex 16` (32 hex).
2. Владелец: `make vault-edit` → вписать `tg_ws_proxy_secret` (шаг 1) и
   `vps_public_ip` (IPv4 сервера; тот же ключ нужен Xray/OneXray).
3. Агент добавляет сервис в compose.yml (блок ниже) и `tg_ws_proxy` в
   `vpsqa_enabled_apps`; владелец пушит в `origin/main` — хост обновляет код из origin.
4. Владелец: `make deploy HOST=vpsqa` — соберёт образ из пина, материализует `.env` и
   поднимет сервис (UFW-правило уже есть).
5. Проверка:

   ```bash
   ssh vpsqa 'cd /opt/vpsqa && docker compose ps tg_ws_proxy && docker compose port tg_ws_proxy 1443'
   ssh vpsqa 'cd /opt/vpsqa && docker compose logs tg_ws_proxy 2>&1 | grep "tg://proxy"'
   ```

   Ожидаемо: контейнер Up, порт `0.0.0.0:9999→1443`, в логах строка `tg://proxy?...`
   (строку с секретом в чат не вставлять).

Блок сервиса (PLAN 2.4, SPEC §4):

```yaml
  tg_ws_proxy:
    build: https://github.com/Flowseal/tg_ws_proxy.git#22e3bb111c68856f873bd1514be59afadc07e605
    restart: unless-stopped
    ports:
      - "${TG_PROXY_PORT:-9999}:1443"
    environment:
      TG_WS_PROXY_SECRET: ${TG_WS_PROXY_SECRET:?TG_WS_PROXY_SECRET is required}
    networks:
      - tgws_net
    read_only: true
    tmpfs:
      - /tmp
    cap_drop:
      - ALL
    security_opt:
      - no-new-privileges:true
    mem_limit: 256m
```

`TG_WS_PROXY_HOST/PORT/DC_IPS` не задаются: дефолты образа совпадают с контрактом
(`0.0.0.0`, `1443`, `2:149.154.167.220 4:149.154.167.220`). Если на live-прогоне
выяснится, что приложению нужна запись в ФС, снять `read_only` + `tmpfs` — единственная
правка. Пустой секрет недопустим: апстрим тогда генерирует random на каждый старт и
ссылка протухает — поэтому секрет только из vault.

## Ссылка для телефона

Контейнер печатает готовую ссылку с **контейнерным** IP и внутренним портом:

```
tg://proxy?server=172.17.0.2&port=1443&secret=dd…
```

Для телефона подставить публичный IPv4 (`vps_public_ip`, он же `VPS_PUBLIC_IP`
в `/opt/vpsqa/.env`) и наружный порт 9999:

```
tg://proxy?server=<IPv4>&port=9999&secret=dd…
```

Секрет в vault — 32 hex, в ссылке он с префиксом `dd`. На iPhone: отправить ссылку себе
в Saved Messages и нажать её либо вручную: **Настройки → Данные и хранилище → Прокси →
Добавить прокси → MTProto** (сервер, порт, секрет). Ссылка переживает рестарт
контейнера: секрет пинован из vault (SPEC §14.9). Ссылку не публиковать: она равнозначна
паролю прокси.

Если в это время включён VPN OneXray, Telegram уже идёт через Xray; MTProto-прокси в
Telegram лучше выключить, чтобы не было двойного пути. Xray — общесистемный прокси,
tg_ws_proxy — только Telegram.

## Нюансы

- Один из двух published-портов стека: 9999→1443; второй — 443/tcp у Xray (SPEC §3,
  §14.2). Docker публикует их в обход UFW: порты открыты всему интернету, защита —
  секрет MTProto и REALITY-аутентификация. Правило UFW в репо — декларация.
- Прогоняет только трафик Telegram; общесистемный прокси телефона — [PROXY_FOREST.md](PROXY_FOREST.md)
  (OneXray). Друг другу не мешают.
- Изоляция: сервис живёт только в `tgws_net`, остальной стек до него не достаёт (SPEC §2).
- Обновление апстрима: новый SHA в compose.yml, затем на хосте
  `docker compose build tg_ws_proxy && docker compose up -d tg_ws_proxy` — `up -d` сам
  уже собранный образ не пересобирает.
- Если MTProto начнут прижимать: у апстрима есть `TG_WS_PROXY_FAKE_TLS_DOMAIN`
  (fakeTLS-маскировка под TLS) и режимы CF-worker/CF-proxy; запасной путь для Telegram —
  OneXray из [PROXY_FOREST.md](PROXY_FOREST.md).
- Метрик нет (YAGNI, SPEC §11); HTTP-health нет — готовность по логам (`tg://proxy`) и
  подключению телефона.

Проверено 2026-12-17.
