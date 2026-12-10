# Image de la CI locale d'agent-brain (scripts/ci-local.sh linux).
FROM debian:bookworm-slim
ENV LANG=C.UTF-8 LC_ALL=C.UTF-8
RUN apt-get update \
 && apt-get install -y --no-install-recommends git jq shellcheck nodejs ca-certificates bash coreutils procps \
 && rm -rf /var/lib/apt/lists/* \
 && useradd -m ci && mkdir -p /cache && chown ci /cache
# Utilisateur non root : certains tests vérifient des fichiers illisibles.
USER ci
RUN git config --global user.name "ci-local" && git config --global user.email "ci-local@localhost" \
 && git config --global --add safe.directory '*'
