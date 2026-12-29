# Packaged application checks

The Linux harness starts a private Xvfb display and a disposable home for each scenario. It checks actual XMP output, profile persistence, simulated Lightroom messages, cancellation, focus and window behavior. Close any other Huefletch bridge before running it. The simulated adapter binds only to loopback ports 50650 and 50651. Run on an isolated test machine with the application and adapter from the same build.

Use the dependencies in the packaged job in the Rust workflow. It downloads both archives, verifies their checksums and uses the original SDK test doubles pinned to Alpha 8. The 144 grading cases are from that revision's Shared/grade-vectors.csv and run across four ranges. Python and Lupa are test tools only.

    python qa/check.py packages/huefletch adapter/LightroomAdapter sdk/Tests
    python qa/check.py packages/huefletch adapter/LightroomAdapter sdk/Tests live mask delay

Run a paced hour of editing with the Rust protocol peer by selecting **soak** in the workflow dispatch form or running the following command locally. The command accepts HUEFLETCH_SOAK_SECONDS for shorter diagnostic runs.

    cargo test --locked --no-default-features --lib editing_soak -- --ignored --nocapture

These tests do not verify native event delivery, real Lightroom selections, hardware latency or physical MIDI. Use a disposable catalog for those tests.
