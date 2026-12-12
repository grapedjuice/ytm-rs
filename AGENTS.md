# Notes for coding agents

Read [CONTRIBUTING.md](CONTRIBUTING.md) before you change anything or open a pull request. In short:

- At most two open pull requests per person at a time. Wait until one is merged or closed before you open another.
- Text people see is American English ("color", "center"), through `tr!` and `locales/en-US/`.
- One pull request, one change. Fill in the [pull request template](.github/pull_request_template.md).
- Before you open it, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked` must pass. Then run the app and say what you tried. A build alone is not a check.

## Android TV device checks

- When verification is done, always push the **release** APK to the TV/Chromecast before reporting done: build `:app:assembleRelease` in `android/`, install `app/build/outputs/apk/release/app-release.apk` (`adb install -r -d`), launch `com.ytmrs.android/.MainActivity`, and smoke-check the flows you changed. Find the TV with `adb devices -l` if its serial isn't given.
- Use the **debug** APK only while troubleshooting, when you specifically need a debuggable build. Never judge TV behavior from a debug build — especially performance: on the Chromecast a debuggable build runs in the ART interpreter and is several times slower, which produces false "lag" diagnoses.
- Compiling (`:app:compileDebugKotlin`) and unit tests for iteration are fine; just don't leave a debug APK installed on the TV as the final state.
