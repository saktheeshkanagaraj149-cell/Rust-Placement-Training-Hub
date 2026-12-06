FROM rust:1-slim AS builder
WORKDIR /app

COPY Cargo.toml Cargo.lock ./
RUN mkdir src && printf 'fn main() {}' > src/main.rs
RUN cargo build --release

COPY src ./src
COPY templates ./templates
RUN touch src/main.rs && cargo build --release

FROM debian:bookworm-slim
RUN useradd --create-home --shell /usr/sbin/nologin app
WORKDIR /app

COPY --from=builder /app/target/release/placement-training-hub /usr/local/bin/placement-training-hub
COPY data ./data
COPY static ./static

USER app
EXPOSE 3000
ENV PTH_PORT=3000
CMD ["placement-training-hub"]
