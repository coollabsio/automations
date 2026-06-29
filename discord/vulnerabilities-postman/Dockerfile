FROM rust:1.96-alpine AS builder

WORKDIR /app

RUN apk add --no-cache build-base

COPY Cargo.toml Cargo.lock ./
COPY config ./config
COPY src ./src

RUN cargo build --release --locked

FROM alpine:latest

WORKDIR /app

RUN apk add --no-cache ca-certificates && \
    addgroup -S postman && \
    adduser -S -G postman postman && \
    mkdir -p /data && \
    chown -R postman:postman /app /data

ENV ENVIRONMENT=prod 

COPY --from=builder /app/target/release/vulnerabilities-postman /usr/local/bin/vulnerabilities-postman
COPY --chown=postman:postman config ./config

USER postman

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD pidof vulnerabilities-postman >/dev/null || exit 1

CMD ["vulnerabilities-postman"]
