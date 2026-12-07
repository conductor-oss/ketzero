# Build from the repository root: docker build -f crates/qsim4-guide/Dockerfile .
FROM rust:1-slim AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates/ crates/
RUN cargo build --release --locked -p qsim4-guide

FROM debian:bookworm-slim
RUN useradd --create-home --uid 10001 qsim
WORKDIR /app
COPY --from=build /src/target/release/qsim4-guide-traces /app/qsim4-guide-traces
COPY examples/ /app/examples
USER qsim
ENTRYPOINT ["/app/qsim4-guide-traces"]
