# Code signing policy

Windows releases are built from this repository by [GitHub Actions](.github/workflows/release.yml); nothing is built or signed on a personal machine.

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).

What is signed: the Windows app (`ytm-rs.exe`) and its installer, for x64 and ARM64, in tagged releases only. Nightly builds are not signed.

## Team

- Committers and reviewers: [grapedjuice](https://github.com/grapedjuice)
- Approvers: [grapedjuice](https://github.com/grapedjuice)

Everyone on the team uses multi-factor authentication on GitHub and SignPath.

## Privacy

See [PRIVACY.md](PRIVACY.md).
