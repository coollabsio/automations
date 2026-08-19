FROM node:24-alpine AS frontend-builder

ARG TARGETARCH
RUN apk add --no-cache curl tar && \
    case "${TARGETARCH}" in \
      amd64) aube_arch=x86_64 ;; \
      arm64) aube_arch=aarch64 ;; \
      *) echo "Unsupported architecture: ${TARGETARCH}" >&2; exit 1 ;; \
    esac && \
    curl -fsSL "https://github.com/jdx/aube/releases/download/v1.35.0/aube-v1.35.0-${aube_arch}-unknown-linux-musl.tar.gz" \
      | tar -xz -C /usr/local/bin && \
    aube --version

WORKDIR /build/site
COPY apps/site/package.json apps/site/aube-lock.yaml ./
RUN aube ci
COPY apps/site ./
RUN aubr build

WORKDIR /build/dashboard
COPY apps/web/package.json apps/web/aube-lock.yaml ./
RUN aube ci
COPY apps/web ./
RUN aubr build

FROM rust:1.96-alpine AS server-builder

RUN apk add --no-cache build-base
WORKDIR /build/server
COPY apps/server/Cargo.toml apps/server/Cargo.lock ./
COPY apps/server/migrations ./migrations
COPY apps/server/assets ./assets
COPY apps/server/src ./src
RUN cargo build --release --locked

FROM nginx:1.29-alpine

RUN apk add --no-cache ca-certificates && \
    addgroup -S coolbot && \
    adduser -S -G coolbot coolbot && \
    mkdir -p /app/config /data /srv/site /srv/dashboard /var/cache/nginx && \
    ln -s /data /app/data && \
    chown -R coolbot:coolbot /app /data /srv /var/cache/nginx /var/log/nginx

WORKDIR /app
ENV APP_ENV=production

COPY --from=server-builder /build/server/target/release/server /usr/local/bin/server
COPY --from=frontend-builder /build/site/.output/public /srv/site
COPY --from=frontend-builder /build/dashboard/dist /srv/dashboard
COPY --chown=coolbot:coolbot apps/server/config ./config
COPY deployment/nginx.conf /etc/nginx/nginx.conf
COPY deployment/entrypoint.sh /usr/local/bin/coolbot-entrypoint

USER coolbot
EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
    CMD wget -q -O /dev/null http://127.0.0.1:8080/ || exit 1

ENTRYPOINT ["coolbot-entrypoint"]
