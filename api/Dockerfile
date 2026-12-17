FROM rust:1-bookworm AS build
WORKDIR /app
# cache des dépendances
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo "fn main() {}" > src/main.rs && cargo build --release && rm -rf src
COPY src ./src
RUN touch src/main.rs && cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/* \
  && useradd -r -u 10001 app
WORKDIR /app
COPY --from=build /app/target/release/mpg-coach /usr/local/bin/mpg-coach
COPY seed ./seed
USER app
EXPOSE 3000
CMD ["mpg-coach"]
