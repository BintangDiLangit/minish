FROM rust:1.87-bookworm@sha256:251cec8da4689d180f124ef00024c2f83f79d9bf984e43c180a598119e326b84

RUN rustup target add --toolchain 1.87.0 aarch64-unknown-none-softfloat \
    && apt-get update \
    && apt-get install -y --no-install-recommends qemu-system-arm=1:7.2+dfsg-7+deb12u18+b3 \
    && rm -rf /var/lib/apt/lists/*
