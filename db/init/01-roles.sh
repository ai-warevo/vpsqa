#!/usr/bin/env bash
# Создаёт роли приложений на первом запуске (SPEC §7). Пароли берутся из env,
# в аргументы процессов не передаются. Скрипт исполняется один раз на пустом pg_data.
set -euo pipefail

: "${POSTGRES_USER:?POSTGRES_USER is required}"
: "${SMLQ_DB_PASSWORD:?SMLQ_DB_PASSWORD is required}"
: "${NOTEKEEPER_DB_PASSWORD:?NOTEKEEPER_DB_PASSWORD is required}"
: "${VPSQA_DB_PASSWORD:?VPSQA_DB_PASSWORD is required}"
: "${VLOOPER_DB_PASSWORD:?VLOOPER_DB_PASSWORD is required}"

psql -v ON_ERROR_STOP=1 --username "$POSTGRES_USER" --dbname postgres <<'SQL'
\getenv smlq_password SMLQ_DB_PASSWORD
\getenv notekeeper_password NOTEKEEPER_DB_PASSWORD
\getenv vpsqa_password VPSQA_DB_PASSWORD
\getenv vlooper_password VLOOPER_DB_PASSWORD

SELECT format(
    'CREATE ROLE %I LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE PASSWORD %L',
    'smlq_user', :'smlq_password')
WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'smlq_user')
\gexec

SELECT format(
    'CREATE ROLE %I LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE PASSWORD %L',
    'notekeeper_user', :'notekeeper_password')
WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'notekeeper_user')
\gexec

SELECT format(
    'CREATE ROLE %I LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE PASSWORD %L',
    'vpsqa_user', :'vpsqa_password')
WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'vpsqa_user')
\gexec

SELECT format(
    'CREATE ROLE %I LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE PASSWORD %L',
    'vlooper_user', :'vlooper_password')
WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'vlooper_user')
\gexec
SQL
