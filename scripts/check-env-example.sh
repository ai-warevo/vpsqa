#!/usr/bin/env bash
# Сверяет состав ключей .env.example с контрактом SPEC §8.
set -euo pipefail
cd "$(dirname "$0")/.."

expected=(
  SMLQ_VERSION
  NOTEKEEPER_VERSION
  VLOOPER_VERSION
  HUEFY_VERSION
  TZ
  POSTGRES_PASSWORD
  SMLQ_DB_PASSWORD
  NOTEKEEPER_DB_PASSWORD
  VPSQA_DB_PASSWORD
  VLOOPER_DB_PASSWORD
  TG_BOT_TOKEN
  TG_ALLOWED_USER_IDS
  AI_LLM_URL
  AI_API_KEY
  AI_LLM_MODEL
  AI_EMBED_URL
  AI_EMBED_API_KEY
  AI_EMBED_MODEL
  VAULT_HOST_PATH
  VAULT_REPO_URL
  VAULT_SSH_KEY_PATH
  VAULT_GIT_SYNC_INTERVAL_SEC
  AW_DEVOPS_BOT_TOKEN
  ADMIN_TG_ID
  TG_PROXY_PORT
  TG_WS_PROXY_SECRET
  TG_PROXY_PUBLIC_IP
)

mapfile -t expected < <(printf '%s\n' "${expected[@]}" | LC_ALL=C sort)
mapfile -t actual < <(grep -E '^[A-Za-z_][A-Za-z0-9_]*=' .env.example | cut -d= -f1 | LC_ALL=C sort)

if [[ "${actual[*]}" != "${expected[*]}" ]]; then
  echo "Состав ключей .env.example не совпадает с SPEC §8:" >&2
  diff -u <(printf '%s\n' "${expected[@]}") <(printf '%s\n' "${actual[@]}") >&2 || true
  exit 1
fi
