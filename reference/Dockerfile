ARG BASE=ubuntu:24.04
FROM ${BASE}
ARG MICROMAMBA_FILE=micromamba-2.10.0-1.tar.bz2
ARG MICROMAMBA_SHA256=ac4e93e4e20c41525042e7c789efc6a3a615a954dfed52afebe83ddafe4199ad
RUN apt-get update \
    && apt-get install -y --no-install-recommends bzip2 ca-certificates curl fonts-dejavu-core libasound2t64 libdbus-glib-1-2 libgtk-3-0t64 libx11-xcb1 python3 \
    && rm -rf /var/lib/apt/lists/*
COPY firefox.lock /opt/firefox.lock
RUN curl -fsSL -o /tmp/micromamba.tar.bz2 "https://conda.anaconda.org/conda-forge/linux-64/${MICROMAMBA_FILE}" \
    && echo "${MICROMAMBA_SHA256}  /tmp/micromamba.tar.bz2" | sha256sum -c - \
    && tar -xjf /tmp/micromamba.tar.bz2 -C /usr/local bin/micromamba \
    && micromamba create -y -r /opt/mamba -p /opt/reference -f /opt/firefox.lock \
    && rm -rf /opt/mamba /tmp/micromamba.tar.bz2
ENV PATH=/opt/reference/bin:$PATH
CMD ["firefox", "--version"]
