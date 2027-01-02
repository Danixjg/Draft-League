# syntax=docker/dockerfile:1

# The web version (specs/12-web.md): the page, its program and a web server. There is no
# match data in the image. It reads yours when it starts: see compose.yaml.

FROM node:22-trixie-slim AS page
WORKDIR /src/ui
COPY ui/package.json ui/package-lock.json ./
RUN --mount=type=cache,target=/root/.npm \
    npm ci --no-audit --no-fund --loglevel=error
COPY ui ./
# Writes /src/target/web.
RUN npm run --silent build:web

FROM rust:1.100-slim-trixie AS programs
RUN rustup target add wasm32-unknown-unknown
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
# The build folder is a cache and not part of the image, so copy the results out of it.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --locked --release -p web --target wasm32-unknown-unknown \
    && cargo build --locked --release -p setup --bin site-data \
    && mkdir /out \
    && cp target/wasm32-unknown-unknown/release/web.wasm /out/breaking-league.wasm \
    && cp target/release/site-data /out/

FROM nginxinc/nginx-unprivileged:1.30-trixie AS runtime
LABEL org.opencontainers.image.title="Breaking League" \
      org.opencontainers.image.description="The web version, without match data" \
      org.opencontainers.image.source="https://github.com/Danixjg/Draft-League" \
      org.opencontainers.image.licenses="MIT"
COPY --from=page /src/target/web /page
COPY --from=programs /out/breaking-league.wasm /page/
COPY --from=programs /out/site-data /usr/local/bin/
COPY docker/nginx.conf /etc/nginx/nginx.conf
# The trained model goes here. A new volume takes over the owner.
USER root
RUN install -d -o 101 -g 101 /cache
USER 101
ENV STL_DATA_DIR=/data BL_CACHE_DIR=/cache BL_PORT=8080
VOLUME /cache
EXPOSE 8080
# The first start trains the model before the page is there.
HEALTHCHECK --start-period=5m --start-interval=2s --interval=30s --timeout=5s \
    CMD ["curl", "-fsSo", "/dev/null", "http://127.0.0.1:8080/breaking-league.data"]
ENTRYPOINT ["sh", "-c", "site-data /tmp/site && echo \"Open http://localhost:$BL_PORT\" && exec nginx -g 'daemon off;'"]
