# How Fennec is built and verified

## AI assistance

Fennec is written with AI models, and says so. A human frames the work, tries it and decides what goes in. Each commit
names the models that wrote it, as `Assisted-by: <tool>:<model>`. Trust comes from the checks below, which anyone can
run again, not from who wrote the code.

## What is checked, and how

| Requirement | Checked by |
|---|---|
| Format and lints | `just lint` (`cargo fmt`, `cargo clippy -D warnings`) |
| Rules, engine and server | `just test`; the server is tested through its API, with a fake engine and real git repositories |
| The sandbox | tests of `server/src/engine/sandbox.rs`, with the real `bwrap` |
| The page | `just test-web` (types, then Vitest) |
| Security claims | the table of [SECURITY.md](SECURITY.md) |
| No secret in the history | `just secrets`, in CI on every pull request, and in the pre-commit hook. `.gitleaksignore` lists one known finding, a fake token in a test of the first Fennec |
| Licences of the dependencies | `just licenses` |
| Coverage, advisories, outdated dependencies, duplication | `just evidence` writes them in `audit/evidence/`, and `vibecheck` compares them with [VIBECODING.md](VIBECODING.md) |
| Form of the commits | the git hook of `just setup`, and the title of each pull request in CI |
| How well the agent works | `just trial` gives it known tasks with the model that is loaded, and counts the checks passed, the time and the tokens |

## Continuous integration

- `ci.yml`, on each pull request: secrets, title, then the page, lints, licences and tests unless only documents changed.
- `convention.yml`, on `main`: writes the evidence again and commits it.
- `release-please.yml`, on `main`: prepares the release, then `build.yml` builds the binaries for Linux, x86_64 and
  aarch64, with their checksum and the licences of what they hold.
- `pages.yml`, on `main`: publishes `site/`.

## Not done yet

- No security or architecture audit of this Fennec: the ones in `audit/` are about the first one.
- No blind usability test, and no test that drives the page in a browser.
- The figures of `just trial` depend on the model and the machine, and none are published.
