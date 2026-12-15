FROM rust:1-alpine AS builder
RUN apk add --no-cache musl-dev nodejs && rustup target add wasm32-unknown-unknown
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN cargo build --release -p pastanet-httpd
COPY package.json ./
COPY src ./src
COPY scripts ./scripts
RUN node ./scripts/build_prod.mjs

FROM alpine:3.21
RUN adduser -D -u 10001 pastanet
USER 10001
WORKDIR /app
ENV PASTANET_STATIC_DIR=/app/dist-prod
COPY --from=builder /src/target/release/pastanet-httpd /usr/local/bin/pastanet-httpd
COPY --from=builder /src/dist-prod /app/dist-prod
EXPOSE 4190
HEALTHCHECK --interval=30s --timeout=3s --start-period=2s --retries=3 CMD wget -qO- http://127.0.0.1:4190/healthz >/dev/null || exit 1
ENTRYPOINT ["/usr/local/bin/pastanet-httpd"]
