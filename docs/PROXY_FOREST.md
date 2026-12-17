# PROXY_FOREST.md — прокси для телефона: OneXray (VLESS + REALITY + Vision)

Общесистемный прокси для телефона: Chrome и остальные приложения идут через VPS.
Telegram-only MTProto — [PROXY_TGWS.md](PROXY_TGWS.md); выход с рабочей машины
(SOCKS5 + Chrome) — [PROXY_NOSOK.md](PROXY_NOSOK.md). Серверный контракт —
[SPEC.md §11.1](../SPEC.md), шаг включения — [PLAN.md 2.7](../PLAN.md).

## Сервер

Сервис ещё не добавлен в `compose.yml`, а `xray` выключен в `vpsqa_enabled_apps`: роли,
документация и `make xray-link` подготовлены; фактическое включение — PLAN 2.7.

- Сервис `xray`: Xray-core **v26.11.9**, официальный образ
  `ghcr.io/xtls/xray-core@sha256:9812e382e229e9ed63fd179bf1a4e3fe244c12ff3ae4fd8128745d79c87575ab`.
  Порт **443/tcp**, отдельная сеть `xray_net`, конфиг
  `/opt/vpsqa/configs/xray/config.json` (0640 root:65532; секреты не в `.env`, а в
  этом файле). Healthcheck нет: готовность — Up/порт/телефон.
- Протокол: **VLESS + REALITY + Vision**, транспорт RAW/TCP, `flow=xtls-rprx-vision`.
- SNI/target (`xray_reality_sni`) — **значение в локальном vault**, в репозитории
  конкретного домена нет. Критерии выбора: TLS 1.3 + H2 + X25519MLKEM768, без
  редиректа, желательно не общий CDN. Владелец вносит домен сам через
  `make vault-edit`; в `xray_reality_sni` — домен без схемы и порта.
- Успешная REALITY-аутентификация пропускает только владельца; остальной трафик
  уходит на target. Правило `geoip:private` не пускает клиента в приватные адреса.

## Клиент

- iPhone: **OneXray** — [App Store](https://apps.apple.com/us/app/onexray/id6745748773),
  [документация VLESS/REALITY](https://onexray.com/docs/protocols/vless/),
  [GitHub](https://github.com/YuanDevTeam/OneXray). Текущая версия требует iOS 16+;
  это клиент, а не прокси. Ставить только из официального App Store.
- Резервный клиент под ту же ссылку: **Happ** — https://happ.su/. Ставить только с
  официального сайта/App Store: в App Store есть клоны, в RU-сторе приложение может
  быть скрыто.
- Актуальный Xray-core требует X25519MLKEM768 в ClientHello: актуальный OneXray умеет;
  старые sing-box/Shadowrocket могут отвалиться. Проверяйте актуальность приложения.
- Fingerprint: **chrome** (запасной — firefox).

## Ссылка для OneXray

Сервер не печатает клиентскую ссылку. Владелец на control-машине:

```bash
make xray-link        # спросит пароль vault; печатает одну vless://-строку
```

Таргет читает **локальный** `vault.yml` и `vars.yml`, на сервер не ходит и ничего не
пишет; клиентская ссылка на хосте не хранится. Ссылка — секрет (UUID, публичный ключ,
shortId): не вставлять в чаты, логи и PR. Для запуска нужны заполненные
`xray_vless_uuid`, `xray_reality_public_key`, `xray_reality_short_id`,
`xray_reality_sni` и `vps_public_ip`.

Поля ссылки: VLESS, адрес = публичный IPv4, порт = `xray_port`, `encryption=none`,
`flow=xtls-rprx-vision`, `type=tcp`, `security=reality`, SNI = ваш домен,
`fp=chrome`, публичный ключ, shortId.

## OneXray на iPhone

1. Установить/обновить OneXray из App Store. Если приложение скрыто в регионе —
   официальный fallback Happ, но целевой клиент — OneXray.
2. OneXray → **Серверы → Добавить → импорт `vless://`** (вставить ссылку из
   `make xray-link`).
3. Выбрать сервер → **Connect**. iOS запросит разрешение на VPN-конфигурацию —
   разрешить; должен появиться значок VPN. Это системный VPN: Chrome и остальные
   приложения идут через Xray без отдельной настройки прокси в Chrome.
4. Маршрутизация: Smart Routing по умолчанию; если нужный заблокированный ресурс
   всё ещё идёт напрямую — переключить на «весь трафик через прокси»/добавить
   правило. Локальный прокси и LAN sharing не включать.
5. Проверка: в Chrome открыть `https://ifconfig.me` — должен быть IPv4 VPS;
   открыть заблокированный ресурс.

## Взаимодействие с Telegram-прокси

`xray`/OneXray и `tg-ws-proxy` независимы: первый — общесистемный, второй —
только MTProto для Telegram. Если VPN OneXray включён, Telegram уже идёт через
Xray; MTProto-прокси в настройках Telegram в этот момент лучше выключить, иначе
будет двойной путь. Наоборот, при выключенном OneXray Telegram можно пустить через
`tg-ws-proxy` по [PROXY_TGWS.md](PROXY_TGWS.md).

## Ротация и отладка

- Смена SNI/порта/ключей/UUID: `make vault-edit` (или `vars.yml` для `xray_port`) →
  `make deploy HOST=vpsqa`; владелец обработчиком перезапускает Xray; после этого
  заново получить ссылку `make xray-link` и переимпортировать её в OneXray.
- Если OneXray не подключается: проверить актуальность приложения, порт 443,
  совпадение UUID/shortId/SNI/public key, логи `docker compose logs xray`,
  отсутствие VPN-конфликта с другим профилем.
- Если не подходит target: заменить `xray_reality_sni` на другой домен, прошедший
  критерии, затем `make deploy` и новая ссылка.

## Отклонённая альтернатива (план B)

- **AmneziaWG** — нужен отдельный UDP-порт, привилегированный контейнер и не-RU Apple ID
  для клиента. Возвращаться, только если Reality начнут прижимать.

Проверено 2026-12-17.
