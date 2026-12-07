# Library crate (no binary): this image only compiles and checks it.
# Build from the repository root: docker build -f crates/qsim4-core/Dockerfile .
FROM rust:1-slim AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates/ crates/
RUN cargo build --release --locked -p qsim4-core

FROM debian:bookworm-slim
RUN useradd --create-home --uid 10001 qsim
USER qsim
CMD ["true"]
