# BOOTSTRAP.md — одноразовая подготовка хоста

Фактическое состояние хоста и минимальные команды, которыми оно получено. Всё, что здесь
записано, обязана воспроизводить роль `base`/`docker` из `ansible/` (Фаза 1.4). Расхождение
между этим файлом и плейбуком — дефект одного из них.

## Хост

- AdminVPS Pro, Амстердам (NL), KVM, IPv4, оплата в рублях, бесплатные бэкапы провайдера.
- 8 vCPU, 15 GiB RAM, 158 GiB NVMe (`/dev/vda1` — весь диск, 3 % занято), Ubuntu 26.04 LTS
  (коднейм `resolute`).
- Порты у провайдера: `22/tcp` и `9999/tcp` открыты; `23, 24, 25, 2525, 387, 465, 587/tcp`
  и `5060/udp` заблокированы (почту стек не отправляет).

## Swap — сделано 2026-12-14

Штатный `/swapfile` 512M + дополнительный `/swapfile-extra` 4G (16 ГБ RAM мало для vlooper
с OpenCode и тестами).

```bash
fallocate -l 4G /swapfile-extra
chmod 600 /swapfile-extra && mkswap /swapfile-extra && swapon /swapfile-extra
echo '/swapfile-extra none swap sw 0 0' >> /etc/fstab
echo 'vm.swappiness=10' > /etc/sysctl.d/99-swap.conf
sysctl --system
```

Проверка: `free -h` → `Swap: 4.5Gi`, used 0B; `swapoff -a && swapon -a` оставляет 4.5 GiB
(значит fstab корректен и переживёт ребут).

## Docker Engine — ожидает выполнения

Снапшот в панели провайдера делается до установки (сейчас состояние: чистый 26.04 + swap).
Репозиторий Docker для `resolute` существует, поэтому коднейм не подменяем.

```bash
set -euo pipefail
. /etc/os-release; echo "$VERSION_CODENAME"            # resolute
install -m 0755 -d /etc/apt/keyrings
curl -fsSL https://download.docker.com/linux/ubuntu/gpg -o /etc/apt/keyrings/docker.asc
chmod a+r /etc/apt/keyrings/docker.asc
echo "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/docker.asc] https://download.docker.com/linux/ubuntu ${VERSION_CODENAME} stable" \
  > /etc/apt/sources.list.d/docker.list
apt-get update
apt-get install -y docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin
```

Проверка: `docker run --rm hello-world` печатает `Hello from Docker!`; `docker compose version`
— v2.x; `docker info -f '{{.CgroupVersion}} {{.Driver}}'` → `2 overlay2`.

## Ещё не сделано (делает Ansible в Фазе 1.4)

- `/etc/docker/daemon.json`: логи `json-file` 10m × 3 (иначе диск забивается логами).
- `git`, `ansible-core`, коллекции; клон этого репозитория в `/opt/vpsqa` (read-only deploy key).
- Файрвол: вход только `22` и `9999`, в `DOCKER-USER`; fail2ban на ssh.
- Каталоги `/opt/vpsqa/{configs,secrets,vault,backups}` с правами из SPEC §6.
- `TZ=Asia/Krasnoyarsk` для планировщиков; cron бэкапов 04:00.
