# ビルド用ステージ
FROM rust:1-slim-bookworm AS builder
WORKDIR /app

# 依存関係のビルドに必要なパッケージ
RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config libssl-dev \
    && rm -rf /var/lib/apt/lists/*

COPY . .
RUN cargo build --release

# 実行用ステージ
FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/*

# Cargo.toml のパッケージ名 (traq-bot) に合わせたバイナリをコピー
COPY --from=builder /app/target/release/traq-bot /usr/local/bin/traq-bot

CMD ["traq-bot"]
