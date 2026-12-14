#!/usr/bin/env bash
# Создаёт базы приложений на первом запуске (SPEC §7). Схемы создают сами
# приложения своими миграциями.
set -euo pipefail

: "${POSTGRES_USER:?POSTGRES_USER is required}"

psql -v ON_ERROR_STOP=1 --username "$POSTGRES_USER" --dbname postgres <<'SQL'
SELECT format('CREATE DATABASE %I OWNER %I', 'smlq_db', 'smlq_user')
WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = 'smlq_db')
\gexec

SELECT format('CREATE DATABASE %I OWNER %I', 'notekeeper_db', 'notekeeper_user')
WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = 'notekeeper_db')
\gexec

SELECT format('CREATE DATABASE %I OWNER %I', 'vpsqa_db', 'vpsqa_user')
WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = 'vpsqa_db')
\gexec

SELECT format('CREATE DATABASE %I OWNER %I', 'vlooper_db', 'vlooper_user')
WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = 'vlooper_db')
\gexec
SQL

for db in smlq_db notekeeper_db; do
  psql -v ON_ERROR_STOP=1 --username "$POSTGRES_USER" --dbname "$db" \
    -c 'CREATE EXTENSION IF NOT EXISTS vector'
done
