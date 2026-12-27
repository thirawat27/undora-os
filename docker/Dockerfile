# The base image of Undora OS for containers: apt with the packages of Debian and of Undora, and nothing else.
# `docker/context.sh` makes the folder that this file is built in.
FROM debian:trixie-slim

# As without this line, but text in any language can be read and written.
ENV LANG=C.UTF-8

COPY undora-archive-keyring.deb os-release /tmp/undora/

# The name of the system is diverted as the package undora does it, so an update of Debian does not take it back.
RUN set -eu; \
    apt-get update; \
    apt-get upgrade -y; \
    apt-get install -y --no-install-recommends ca-certificates /tmp/undora/undora-archive-keyring.deb; \
    dpkg-divert --quiet --package undora --rename --divert /etc/os-release.debian --add /etc/os-release; \
    install -m 644 /tmp/undora/os-release /etc/os-release; \
    apt-get clean; \
    rm -rf /tmp/undora /var/lib/apt/lists/* /var/log/apt/* /var/log/dpkg.log /var/cache/debconf/*-old

CMD ["bash"]
