# The tools that make Manta's deb, rpm and package repositories
# (scripts/linux-packages.sh). Nothing is compiled here: the packages carry
# the program from the finished AppImage.
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
        apt-utils dpkg-dev binutils \
        rpm createrepo-c \
        squashfs-tools desktop-file-utils gnupg xz-utils zstd \
    && rm -rf /var/lib/apt/lists/*
