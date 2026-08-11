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
    addgroup -S coolbot && \
    adduser -S -G coolbot coolbot && \
    mkdir -p /data && \
    chown -R coolbot:coolbot /app /data

ENV ENVIRONMENT=prod 

COPY --from=builder /app/target/release/coolbot /usr/local/bin/coolbot
COPY --chown=coolbot:coolbot config ./config

USER coolbot

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD pidof coolbot >/dev/null || exit 1

CMD ["coolbot"]
