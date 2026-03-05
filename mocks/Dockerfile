# Build from workspace root (context: .)
FROM rust:1.75-bookworm AS builder

WORKDIR /workspace

COPY Cargo.toml Cargo.lock* ./
COPY src ./src
COPY mocks ./mocks
COPY migrations ./migrations

# Build both mock binaries
RUN cargo build --release -p mocks --bin content-api && \
    cargo build --release -p mocks --bin profile-api

FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y ca-certificates libssl3 && rm -rf /var/lib/apt/lists/*

RUN useradd -r -s /bin/false appuser

WORKDIR /app

COPY --from=builder /workspace/target/release/content-api /app/content-api
COPY --from=builder /workspace/target/release/profile-api /app/profile-api

RUN chown -R appuser:appuser /app

USER appuser

EXPOSE 8081

CMD ["/app/content-api"]
