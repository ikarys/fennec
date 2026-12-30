# The settings of this machine, FENNEC_MODEL_URL for one, can stand in .env
set dotenv-load

# Fennec: http://127.0.0.1:4780, or `just` alone
dev: web
    cargo run --release -p fennec

# The page, with hot reload, on top of a running `just dev`: http://localhost:5173
dev-web: install-web
    npm --prefix web run dev

# One file that holds everything: target/release/fennec
release: web
    cargo build --release -p fennec

# Install this build in ~/.local/bin, as a systemd user service that starts again
install: release
    FENNEC_LOCAL_BINARY=target/release/fennec sh install.sh

# Everything CI checks: must pass before a commit
check: web lint test test-web licenses

# Format and lints
lint:
    cargo fmt --all --check
    cargo clippy --all-targets -- -D warnings

# The tests in Rust, with a fake engine; the ones of the sandbox need bwrap, the ones of the search need rg
test:
    cargo test --workspace

# The types and the tests of the page
test-web: install-web
    npm --prefix web test

# Build the page into web/dist, which the binary embeds
web: install-web
    npm --prefix web run build

# The engine on known tasks, with the model that is loaded: just trial 3 bug page
trial *args: web
    cargo build --release -p fennec --bin fennec --example trial
    target/release/examples/trial {{args}}

# Every dependency the binary ships has a licence the AGPL can absorb
licenses: install-web
    python3 scripts/licenses.py check

# No secret in the history (the pre-commit hook scans what is staged)
secrets:
    gitleaks git --no-banner --redact .

# The evidence VIBECODING.md declares: coverage, advisories, outdated dependencies, duplication
evidence: web
    mkdir -p audit/evidence
    cargo llvm-cov --workspace --summary-only > audit/evidence/coverage.txt
    cargo audit --json > audit/evidence/audit.json
    python3 scripts/outdated.py > audit/evidence/outdated.txt
    npx -y jscpd@4.3.0 core engine server web/src --silent --reporters json --output audit/evidence

# The project site as GitHub Pages serves it: http://localhost:8080
site:
    python3 -m http.server -d site 8080

# Once per clone: the git hooks of the repository
setup:
    git config core.hooksPath .githooks

# Open the pull request that promotes develop to main (then release-please prepares the release)
promote:
    gh pr create --base main --head develop --title "chore: promote develop to main" --body "Promote develop to main."

# npm writes node_modules/.package-lock.json at each install: an older one means that the lock file changed
[private]
install-web:
    [ web/node_modules/.package-lock.json -nt web/package-lock.json ] || npm --prefix web ci
