# Builds Babawus and runs its unit tests on a distribution with apt: Ubuntu (T-119).
# The image is given when building, for example --build-arg IMAGE=docker.io/library/ubuntu:26.04.
# common.sh lists the distributions and their images.
ARG IMAGE
FROM ${IMAGE}

# A mirror in place of Ubuntu's own, if given, a short timeout with retries (T-133), and
# apt-retry (T-208).
ARG UBUNTU_MIRROR=
COPY apt-setup.sh /usr/local/bin/
RUN UBUNTU_MIRROR="$UBUNTU_MIRROR" apt-setup.sh

# What building Babawus needs, and what its package depends on (crates/babawus/Cargo.toml),
# without udisks2, which only the tests on real file systems use, and they don't run here.
# libgtk-4-bin has the display that the window tests run on (T-253).
RUN apt-retry update \
    && DEBIAN_FRONTEND=noninteractive apt-retry install -y --no-install-recommends \
        build-essential pkg-config libgtk-4-dev curl ca-certificates \
        exfatprogs librsvg2-common libgtk-4-bin \
    && rm -rf /var/lib/apt/lists/*

COPY install-rust.sh /usr/local/bin/
RUN install-rust.sh
ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo PATH=/usr/local/cargo/bin:$PATH
