FROM rust:1-alpine AS builder
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN cargo build --release -p pastanet-httpd

FROM alpine:3.21
RUN adduser -D -u 10001 pastanet
USER 10001
WORKDIR /app
ENV PASTANET_STATIC_DIR=/app/dist-dev
COPY --from=builder /src/target/release/pastanet-httpd /usr/local/bin/pastanet-httpd
COPY dist-dev /app/dist-dev
EXPOSE 4190
ENTRYPOINT ["/usr/local/bin/pastanet-httpd"]
