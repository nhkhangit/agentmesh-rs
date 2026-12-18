FROM rust:1-slim-bookworm AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY examples ./examples
COPY scripts ./scripts
RUN cargo build --release --bin agentmesh

FROM debian:bookworm-slim
RUN useradd -u 10001 -m agentmesh
WORKDIR /app
COPY --from=builder /app/target/release/agentmesh /usr/local/bin/agentmesh
USER 10001
ENV AGENTMESH_HOST=0.0.0.0 AGENTMESH_PORT=8090 AGENTMESH_DEMO=1
EXPOSE 8090
CMD ["agentmesh", "serve", "--host", "0.0.0.0", "--port", "8090", "--demo"]
