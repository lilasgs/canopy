# Stage 1: Build
FROM rust:latest as builder
WORKDIR /app
COPY server/ .
RUN cargo build --release

# Stage 2: Runtime
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/canopy-server /usr/local/bin/
ENV DATABASE_URL=sqlite:///data/canopy.db
ENV STORAGE_PATH=/data/storage
ENV HOST=0.0.0.0
ENV PORT=8080
EXPOSE 8080
VOLUME /data
CMD ["canopy-server"]
