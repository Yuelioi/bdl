# BDL's bpi-rs snapshot

The workspace pins bpi-rs to the local 0.4.1 package built from commit
`6d96bf86e550f2d4d8ec0a0e486a1e2760bbe1e3`. The source is included here so
building BDL does not require a registry release or an adjacent SDK checkout.

Use the SDK's Cargo package as the source for `src/`, `README.md`, `LICENSE`,
the VCS metadata and the creator publishing guide included by the library.
Keep the normalized manifest, remove unshipped examples and test targets,
disable publishing and retain the bundled certificate dependency. Run SDK
model tests in the upstream workspace. This copy is excluded from BDL's
workspace membership.

## Bangumi playback parameters

Expose optional `drm_tech_type` on `BangumiVideoStreamParams`; existing SDK
defaults are unchanged. BDL requests mode 2 because the playback API can omit
movie 4K tracks without it. The parameter does not establish whether a returned
track is encrypted; the content-level `is_drm` flag alone does not establish that
either. This patch adds no license or decryption handling.

## Course response compatibility (BDL #5 / bpi-rs #15)

Upstream 0.4.0 includes the earlier fixes for nullable coupons, missing
discount descriptions and `accept_*` fields, and optional DRM/HLS metadata.
BDL rejects encrypted streams before creating download resources.

Upstream 0.4.1 uses signed integers for episode `watchedHistory` and course
`user_status.progress.last_time`. A negative watch position must not prevent
decoding the entire directory during episode refresh or pagination. Media IDs,
durations and release timestamps remain unsigned.

Regression fixtures live in `crates/bdl-core/tests/fixtures/cheese`.

## HTTP and video clients

Keep BDL's default direct connection and explicit proxy settings on both the
normal and raw response clients. With reqwest 0.13, use the bundled Mozilla
roots for SDK and BDL clients so Android does not require a JVM certificate
verifier. The SDK disables redirects and automatic retries on both pools.

Expose BDL's default User-Agent for media headers and `play_url_payload` for
BDL's playback response model. The SDK signs and sends the request.

## HTTP observation

The central transport has an optional task-local request observer. The SDK
routes WBI navigation and BDL's video metadata requests through it. The
observer holds a permit until the response has been inspected. Cancellation
drops the permit.
The opt-in observer can enable one retry for GET connection/timeouts or 502/503/504,
after two seconds; each attempt obtains a new permit. API restrictions never retry.
A local refusal before a send uses BpiError::RequestLimit. A timed limit
carries the remaining seconds. A per-invocation cap has no reset deadline.
This keeps the caller from interpreting a local stop as a new upstream failure.

This enables real HTTP request budgets and cross-process throttling for the CLI's
resolver calls (including WBI cache misses), without a TLS proxy, certificate
replacement, connection-count approximation, or modification of Cargo's registry.
It is not a blanket interceptor for every optional upstream module. CLI-used
resolver paths and their raw sends are covered by focused tests and source checks.

When updating bpi-rs, reapply/review these small changes against upstream and audit
new raw `.send()` paths; prefer removing the patch when upstream provides a hook.
