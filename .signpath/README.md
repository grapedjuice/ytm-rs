# SignPath configuration

These files are pasted into the SignPath project (slug `ytm-rs`) as artifact configurations, with these slugs:

- `artifact-configurations/exe.xml`: slug `exe`, for the app exe.
- `artifact-configurations/installer.xml`: slug `installer`, for the setup exe.

The release workflow (`.github/workflows/release.yml`) submits both with the signing policy `release-signing`. See [CODE_SIGNING.md](../CODE_SIGNING.md).
