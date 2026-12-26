FROM node:26-bookworm-slim AS web
WORKDIR /app/ui
COPY ui/ .
RUN npm ci && npm run build
FROM rust:1-bookworm AS build
WORKDIR /app
COPY Cargo.* ./
COPY src src
COPY --from=web /app/ui/dist ui/dist
RUN cargo build --locked --release
FROM debian:bookworm-slim
RUN mkdir /data && chown 10001 /data
COPY --from=build /app/target/release/mtdash /usr/local/bin/
USER 10001
ENV MT_BIND=0.0.0.0:8787 DATABASE_URL=sqlite:///data/mt.db?mode=rwc
EXPOSE 8787
ENTRYPOINT ["mtdash"]
