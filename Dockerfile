FROM rust:bookworm AS builder

WORKDIR /app
COPY ./Cargo.toml ./Cargo.lock ./
COPY ./src ./src
RUN cargo build --release

FROM gcr.io/distroless/cc
COPY --from=builder /app/target/release/deye-exporter /deye-exporter

ENV TZ=Asia/Jakarta
EXPOSE 9120
USER nonroot
ENTRYPOINT ["/deye-exporter"]