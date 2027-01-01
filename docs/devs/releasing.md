# Releasing

How a change reaches `main` and becomes a versioned release with Linux binaries.

## Branches and PRs

```text
feat/x
  -> PR to develop (CI once, title checked; squash merge, Conventional Commits title)
  -> develop (no CI again: it is what the PR tested)

just promote
  -> PR develop -> main (merge commit, never squash)
  -> push to main
  -> release-please opens "chore(main): release X.Y.Z"
     (updates Cargo.toml, Cargo.lock, version.txt, CHANGELOG.md)
  -> merging it tags vX.Y.Z and creates a draft release
  -> uploads the binaries, then publishes the draft
     (releases are immutable: a published release never changes)
  -> merges main back into develop
```

## Versions

- SemVer from Conventional Commits: `feat` -> minor, `fix` -> patch, `!` -> major.
- Before 1.0, a breaking change bumps the minor.
- Never edit versions by hand.

## Local protection

Run `just setup` once per clone. Two hooks, both bypassed by `--no-verify` (the human's escape hatch):

- `pre-push` refuses direct pushes to `main` and `develop`.
- `commit-msg` refuses, on `develop` and `main` only, a subject that is not a Conventional Commit
  (git's own merge, revert and autosquash subjects pass). Feature branches take any message
  (`wip` included): the PR is squashed under its title, and CI runs the same script on that title,
  so the rule lives in one place.

## Repo settings

One-time, done with `gh api`:

- Allow squash and merge commit; disable rebase merge.
- Delete branch on merge: off. Without branch protection it would delete `develop` when a promote PR merges; delete feature branches by hand.
- Allow Actions to create PRs (release-please needs it).

## Branch rulesets

`main` and `develop` each have a GitHub ruleset: no deletion, no force-push. The admin role
bypasses them.

The rulesets neither require a pull request nor require status checks. Workflows push to both
branches with `GITHUB_TOKEN`: `convention.yml` pushes the evidence to `main`, and the back-merge in
`release-please.yml` pushes to `develop`. On a personal repository, GitHub Actions cannot be a
bypass actor, so either rule would block those pushes. The local pre-push hook (`just setup`) refuses
direct pushes to both branches.

To require PRs and checks later, give those two workflows a GitHub App token and add the App as a
bypass actor.

## Installing a binary

```bash
curl -fsSL https://raw.githubusercontent.com/ikarys/fennec/main/install.sh | sh
```

`install.sh` resolves the latest release (or `FENNEC_VERSION`, a tag), checks the
`.sha256`, and installs `fennec` into `FENNEC_INSTALL_DIR` (default `~/.local/bin`). It only needs
`curl`, `tar` and `sha256sum`, and warns when glibc is too old, `bwrap`, `rg` or `git` is missing or the directory
is not in `PATH`.

The service is written by the binary it installed (`fennec service install`), so the unit has one source:
`server/src/service/unit.rs`. Every release since v0.2.3 has that command, the ones of the first Fennec included. With an
older one the script puts the binary in place, then fails and says to start it by hand.

With [mise](https://mise.jdx.dev): `mise use -g github:ikarys/fennec`. Its GitHub backend picks the
asset from the target in its name, so the release names must keep `<arch>-unknown-linux-gnu`. `fennec service install`
then runs it as a service, through the `latest` link of mise, which an upgrade keeps.

By hand: download the tarball and its `.sha256` from the release, run
`sha256sum -c fennec-<label>-<target>.tar.gz.sha256`, extract, run `./fennec --version`.

It needs glibc 2.35 or later (built on Ubuntu 22.04) `bwrap` for the command sandbox and `rg` for the searches.
Binaries are built from main only, when release-please cuts a release: never from develop.

On Ubuntu 23.10 and later, AppArmor forbids unprivileged user namespaces, so every
sandboxed command fails (`bwrap: loopback: Failed RTM_NEWADDR: Operation not permitted`
or `setting up uid map: Permission denied`). Either allow them for the whole host:

```bash
echo 'kernel.apparmor_restrict_unprivileged_userns=0' | sudo tee /etc/sysctl.d/60-bwrap-userns.conf
sudo sysctl --system
```

or give `bwrap` alone an AppArmor profile that grants `userns` (tighter, see
`/etc/apparmor.d/` on your release). CI uses the sysctl (`.github/workflows/ci.yml`).
