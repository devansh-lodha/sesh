# The public demo: the image CI publishes, in development mode with sample seshes. A host
# that builds from a Dockerfile builds this folder, which only pulls that image, so the
# build takes seconds and needs no Rust toolchain. Set SESH_HMAC_SECRET (32 or more random
# characters) and SESH_PUBLIC_URL in the host's own settings, never here: this repo is public.
FROM ghcr.io/devansh-lodha/sesh:latest
ENV SESH_DEV=1 SESH_DEMO_SESHES=1
