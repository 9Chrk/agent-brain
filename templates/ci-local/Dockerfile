# Image de la CI locale (scripts/ci-local.sh linux). Copier dans ci/Dockerfile et ne garder
# que la stack du projet. L'image est reconstruite automatiquement quand ce fichier change.
FROM debian:bookworm-slim
ENV LANG=C.UTF-8 LC_ALL=C.UTF-8
RUN apt-get update \
 && apt-get install -y --no-install-recommends git ca-certificates curl build-essential \
 && rm -rf /var/lib/apt/lists/*
# Rust :   FROM rust:1-bookworm (puis rustup component add clippy rustfmt)
# Node :   COPY --from=node:24-bookworm-slim /usr/local/bin/node /usr/local/bin/node
#          COPY --from=node:24-bookworm-slim /usr/local/lib/node_modules /usr/local/lib/node_modules
# Python : FROM python:3.12-slim-bookworm
RUN useradd -m ci && mkdir -p /cache && chown ci /cache
USER ci
RUN git config --global --add safe.directory '*'
