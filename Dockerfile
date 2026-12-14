# Immagine container di ctop (REQ-178, da confermare): l'eseguibile statico della release per la
# piattaforma dell'immagine, senza altro. Si usa montando il socket del motore:
#   docker run --rm -ti -v /var/run/docker.sock:/var/run/docker.sock ghcr.io/maxeo/ctop
# La costruisce il workflow di release dai file in dist/ (linux/amd64 e linux/arm64).
FROM scratch
ARG VERSION
ARG TARGETARCH
ENV TERM=linux
COPY dist/ctop-${VERSION}-linux-${TARGETARCH} /ctop
ENTRYPOINT ["/ctop"]
