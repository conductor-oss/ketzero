FROM rust:1-slim AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates/ crates/
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN useradd --create-home --uid 10001 qsim
WORKDIR /app
COPY --from=build /src/target/release/ketzero /app/ketzero
COPY --from=build /src/target/release/qsim4 /app/qsim4
COPY examples/ /app/examples
USER qsim
ENTRYPOINT ["/app/ketzero"]
CMD ["examples", "list"]
