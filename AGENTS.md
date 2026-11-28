# Agent instructions

- Write commit messages according to [Conventional Commits](https://www.conventionalcommits.org).
- Commits should be granular and not too large. Each commit should focus on one component, not multiple (e.g., not front- and backend).
- Record every user-facing or API change under `## [Unreleased]` in `CHANGELOG.md`, in English, grouped as Added, Changed, Fixed or Removed.
- Every release has a version `MAJOR.MINOR.PATCH` following [Semantic Versioning](https://semver.org), and the site and the sync server always share it.
  1. Rename `## [Unreleased]` in `CHANGELOG.md` to `## [MAJOR.MINOR.PATCH] - YYYY-MM-DD` and start a new empty `## [Unreleased]` above it.
  2. Commit as `docs(release): vMAJOR.MINOR.PATCH`.
  3. Create an annotated tag `vMAJOR.MINOR.PATCH` on that commit whose message starts with the version `vMAJOR.MINOR.PATCH` as its top line, followed by a blank line and the version's section from `CHANGELOG.md`, e.g. `git tag -a v1.2.3 --cleanup=whitespace -F <file with the section>`. Without `--cleanup=whitespace`, git drops the `###` headings as comments.
- Follow the structure, conventions and release process in `CONTRIBUTING.md`.
