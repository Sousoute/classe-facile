# Image du serveur de grammaire : un seul binaire, les pages et le contenu.
FROM rust:1-bookworm AS construction
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src src
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN useradd --system --uid 10001 grammaire && mkdir /donnees && chown grammaire /donnees
COPY --from=construction /src/target/release/grammaire-serveur /usr/local/bin/
COPY web /app/web
WORKDIR /app
ENV GRAMMAIRE_WEB=/app/web GRAMMAIRE_DONNEES=/donnees GRAMMAIRE_PORT=8080
USER grammaire
EXPOSE 8080
# Le contenu est vérifié au démarrage : un fichier JSON incohérent empêche de lancer.
CMD ["grammaire-serveur"]
