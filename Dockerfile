# Servidor de sincronización de SyncView. Construir desde la raíz del repositorio:
#   docker build -t syncview-server .
#   docker run --rm -p 8080:8080 syncview-server
FROM rust:1.101-slim-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked --package server

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /src/target/release/server /server
ENV SYNCVIEW_ADDRESS=0.0.0.0:8080
EXPOSE 8080
STOPSIGNAL SIGINT
ENTRYPOINT ["/server"]
