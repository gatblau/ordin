# Adds the language servers a person installs (ADR-131) to a test image, so the C-33 spike and the
# coding tests run against real servers. Ordin itself never installs them.
#
# Built on the server, once per base image:
#   docker build -f scripts/test-image/Dockerfile.lsp --build-arg BASE=ordin-ci:1.101 -t ordin-ci:1.101 .
#   docker build -f scripts/test-image/Dockerfile.lsp --build-arg BASE=ordin-rust:1.101 -t ordin-rust:1.101 .
ARG BASE=ordin-ci:1.101
FROM node:24-bookworm-slim AS node
FROM ${BASE}

ARG GO_VERSION=1.27.4
ARG GOPLS_VERSION=v0.24.0
ARG TSLS_VERSION=6.1.0
ARG TYPESCRIPT_VERSION=6.0.3

# Node and npm, for an image that has none (ordin-rust); ordin-ci already carries them.
COPY --from=node /usr/local/bin/node /tmp/node/node
COPY --from=node /usr/local/lib/node_modules /tmp/node/node_modules
RUN if ! command -v node >/dev/null; then \
      mv /tmp/node/node /usr/local/bin/node \
      && mv /tmp/node/node_modules /usr/local/lib/node_modules \
      && ln -sf /usr/local/lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm \
      && ln -sf /usr/local/lib/node_modules/npm/bin/npx-cli.js /usr/local/bin/npx; \
    fi && rm -rf /tmp/node

# Go and gopls.
RUN curl -fsSL "https://go.dev/dl/go${GO_VERSION}.linux-amd64.tar.gz" | tar -C /usr/local -xz
ENV PATH=/usr/local/go/bin:/usr/local/gopath/bin:$PATH \
    GOPATH=/usr/local/gopath
RUN go install "golang.org/x/tools/gopls@${GOPLS_VERSION}" && chmod -R a+rwX /usr/local/gopath

# rust-analyzer, through rustup as the person would.
RUN rustup component add rust-analyzer && rust-analyzer --version

# typescript-language-server with the TypeScript it needs.
RUN npm install -g "typescript-language-server@${TSLS_VERSION}" "typescript@${TYPESCRIPT_VERSION}" \
    && typescript-language-server --version

RUN go version && gopls version && node --version
