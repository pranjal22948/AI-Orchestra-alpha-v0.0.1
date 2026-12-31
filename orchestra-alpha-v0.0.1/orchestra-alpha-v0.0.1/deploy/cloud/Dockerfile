# AI Orchestra Headless Cloud — Minimal Non-Root Container (x86_64 & ARM64)
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd -r -u 10001 -m -d /var/lib/ai-orchestra -s /usr/sbin/nologin orchestra

COPY orchestra-core /usr/local/bin/orchestra-core
RUN chmod 0755 /usr/local/bin/orchestra-core

USER orchestra
WORKDIR /var/lib/ai-orchestra
ENV ORCHESTRA_DATA_ROOT=/var/lib/ai-orchestra \
    ORCHESTRA_CLOUD_PROFILE=micro-relay \
    MALLOC_ARENA_MAX=2 \
    MALLOC_TRIM_THRESHOLD_=65536

EXPOSE 7878
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --retries=3 \
    CMD /usr/local/bin/orchestra-core omega cloud-profile "$ORCHESTRA_CLOUD_PROFILE" || exit 1

ENTRYPOINT ["/usr/local/bin/orchestra-core"]
CMD ["serve", "--bind", "127.0.0.1:7878"]
