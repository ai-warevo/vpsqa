# BOOTSTRAP.md — как хост приводится к нужному состоянию

Пошаговая последовательность — [RUNBOOK.md](RUNBOOK.md). Ручной настройки сервера нет. Состояние хоста описано кодом: `ansible/site.yml` и роли
`ansible/roles/{base,docker,host,ufw}`. Один прогон — и хост соответствует контракту;
повторный прогон — `changed=0`. Любое изменение хоста начинается с правки роли, а не с
команды по ssh.

## Прогон

```bash
make setup                              # один раз: ansible-core + коллекции
make provision HOST=vpsqa               # хост; ключ и алиас — из ~/.ssh/config
make secrets HOST=vpsqa ARGS=--ask-vault-pass          # секреты из vault (docs/SECRETS.md)
```

Повторный прогон проверяет идемпотентность:

```bash
make provision HOST=<VPS_IPv4>
```

## Что делает плейбук

| Роль | Действия |
| --- | --- |
| `base` | `apt update`, базовые пакеты (git, curl, jq, make, unzip, gnupg, htop), `TZ=Asia/Krasnoyarsk`, swap 4G (`/swapfile-extra` + fstab), `vm.swappiness=10` |
| `docker` | официальный apt-репозиторий Docker, `docker-ce`, compose/builx-плагины, `/etc/docker/daemon.json` (логи `10m × 3`), проверка `hello-world` и `docker compose version` |
| `host` | каталоги `/opt/vpsqa/{configs,configs/smlq,configs/vlooper,secrets,vault,backups,scripts}` с правами из SPEC §6 |
| `ufw` | вход только 22/tcp, остальное deny |

## Хост

- AdminVPS Pro, Амстердам (NL), KVM, IPv4, оплата в рублях, бесплатные бэкапы провайдера.
- 8 vCPU, 15 GiB RAM, 158 GiB NVMe (`/dev/vda1` — весь диск), Ubuntu 26.04 LTS (`resolute`).
- Порты у провайдера: `22/tcp` и `9999/tcp` открыты; `23, 24, 25, 2525, 387, 465, 587/tcp`
  и `5060/udp` заблокированы (почту стек не отправляет).

## Ещё не сделано (следующие шаги PLAN.md)

- Клон этого репозитория в `/opt/vpsqa` (read-only deploy key) — роль `compose` в 1.4.
- Материализация `.env`/`configs/` из локального `ansible/group_vars/all/vault.yml` (ansible-vault, вне git) — 1.4.
- `DOCKER-USER` для публикуемых портов (9999) — шаг 2.4, вместе с `tg-ws-proxy`.
- fail2ban, cron бэкапов 04:00 — 1.4/4.1.
