# --- build stage (Alpine + musl, static binary) ---
FROM rust:1.96-alpine AS build
WORKDIR /app
# build-base gives gcc/make/musl-dev needed to compile `ring` and `onig`.
RUN apk add --no-cache build-base musl-dev curl
COPY Cargo.toml Cargo.lock* ./
COPY src ./src
RUN cargo build --release

# Bake the Model2Vec model (potion-base-2M, ~8MB) into the image so the running
# container never reaches out to Hugging Face at startup. Three files are all the
# local-path loader needs: config.json, tokenizer.json, model.safetensors.
RUN mkdir -p /opt/model && \
    for f in config.json tokenizer.json model.safetensors; do \
      curl -fsSL -o /opt/model/$f \
        "https://huggingface.co/minishlab/potion-base-2M/resolve/main/$f"; \
    done

# --- runtime stage ---
FROM alpine:3.20
RUN apk add --no-cache ca-certificates
COPY --from=build /app/target/release/mergecop /usr/local/bin/mergecop
COPY --from=build /opt/model /opt/model
# Point the duplicate-issue finder at the baked-in model by default. Override
# DUP_MODEL to use a different model (HF id or path); unset DUP_SOURCE_REPO to
# disable the feature entirely.
ENV DUP_MODEL=/opt/model
EXPOSE 8080
# Hit the app's /healthz endpoint (BusyBox wget ships with Alpine). `start-period`
# covers model load + startup catch-up before failures count against the container.
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
    CMD wget -q -O /dev/null http://127.0.0.1:8080/healthz || exit 1
ENTRYPOINT ["/usr/local/bin/mergecop"]
