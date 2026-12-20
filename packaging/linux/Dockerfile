# Build environment for Linux: Rust and the system libraries that
# eframe/winit, rfd and the network crates look for when building.
# None of it has to be installed on the machine itself.
FROM rust:1-bookworm

RUN apt-get update && apt-get install -y --no-install-recommends \
        pkg-config cmake clang libclang-dev \
        libssl-dev libdbus-1-dev libudev-dev \
        libgtk-3-dev libglib2.0-dev \
        libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
        libx11-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
        libxcursor-dev libxi-dev libxrandr-dev \
        libgl1-mesa-dev libegl1-mesa-dev libvulkan-dev \
        libfontconfig1-dev libfreetype6-dev \
    && rm -rf /var/lib/apt/lists/* \
    && rustup component add clippy rustfmt

# Start test without a real screen (scripts/linux-smoke.sh): virtual
# X server, software rendering (llvmpipe/lavapipe), screenshot, input.
RUN apt-get update && apt-get install -y --no-install-recommends \
        xvfb xauth x11-utils xdotool imagemagick \
        libgl1 libegl1 libgl1-mesa-dri mesa-vulkan-drivers libvulkan1 \
        dbus dbus-x11 fonts-dejavu-core \
        zsh \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /work

# Test servers for the network backends (crates/vfs/tests): sshd for SFTP,
# Apache with mod_dav for WebDAV, vsftpd for FTP/FTPS, Samba for SMB and
# MinIO for S3. They only run during the tests, unprivileged on 127.0.0.1
# and a free port.
RUN apt-get update && apt-get install -y --no-install-recommends \
        openssh-server openssh-client \
        apache2 apache2-utils \
        vsftpd openssl \
        samba smbclient \
        procps locales \
    && rm -rf /var/lib/apt/lists/* \
    && sed -i 's/^# *\(de_DE.UTF-8\|en_US.UTF-8\)/\1/' /etc/locale.gen && locale-gen
# S3: MinIO is no longer distributed publicly (neither as a download nor as
# an image). RustFS is MinIO-compatible; minio-shim.sh gives it the name and
# the calls the tests expect. RustFS is built against musl.
RUN apt-get update && apt-get install -y --no-install-recommends musl \
    && rm -rf /var/lib/apt/lists/*
COPY --from=rustfs/rustfs:latest /usr/bin/rustfs /usr/local/bin/rustfs
COPY minio-shim.sh /usr/local/bin/minio
RUN chmod 755 /usr/local/bin/minio

# SMB on Linux goes through GVfs (gio mount, like Nemo and Nautilus): the
# daemons and FUSE for that. The SMB tests also need /dev/fuse in the
# container (scripts/linux-docker.sh passes it through when LINUX_FUSE=1).
RUN apt-get update && apt-get install -y --no-install-recommends \
        gvfs gvfs-backends gvfs-daemons gvfs-fuse libglib2.0-bin fuse3 \
        gnome-keyring libsecret-tools \
        poppler-utils ffmpeg ffmpegthumbnailer \
        bubblewrap \
        pcmanfm zip unzip \
    && rm -rf /var/lib/apt/lists/*

# Docker support: only the command line program. The tests against real
# containers (MANTA_TEST_CONTAINERS=1) talk to the machine's Docker service
# when LINUX_DOCKER_SOCKET=1 passes its socket through.
COPY --from=docker:cli /usr/local/bin/docker /usr/local/bin/docker

# AppImage (scripts/linux-appimage.sh): squashfs-tools packs the content,
# in front of it goes the static runtime of the AppImage project
# (type2-runtime). An AppImage needs no more; appimagetool is an AppImage
# itself and would need FUSE in the container. cwebp (package webp) lets the
# build embed the manual's screenshots as WebP instead of PNG.
RUN apt-get update && apt-get install -y --no-install-recommends \
        squashfs-tools desktop-file-utils webp \
    && rm -rf /var/lib/apt/lists/* \
    && curl -fsSL -o /usr/local/share/appimage-runtime-x86_64 \
        https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64 \
    && chmod 644 /usr/local/share/appimage-runtime-x86_64 \
    && sha256sum /usr/local/share/appimage-runtime-x86_64
