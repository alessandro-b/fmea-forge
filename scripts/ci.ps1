# CI gauntlet (brief section 4.5 order): fmt, clippy -D warnings, unit,
# property, n-version, snapshots. All must pass. (The golden-case validation
# suite runs in a private repository.)
# Snapshots are never auto-accepted here (INSTA_UPDATE forced off);
# reviewing a legitimate numeric change is a human step (cargo insta review).

$ErrorActionPreference = "Stop"
$env:Path = [System.Environment]::GetEnvironmentVariable("Path", "User") + ";" +
    [System.Environment]::GetEnvironmentVariable("Path", "Machine") + ";$env:USERPROFILE\.cargo\bin"
$env:INSTA_UPDATE = "no"

# Guard: the winlibs MinGW gcc must drive linking. rustc's bundled
# self-contained MinGW carries a different libm (~1 ULP drift on pow/exp)
# and would silently break bit-for-bit reproducibility of goldens/snapshots.
# .cargo/config.toml pins `linker = "gcc"`; this makes the failure explicit.
$gcc = Get-Command gcc -ErrorAction SilentlyContinue
if (-not $gcc) { Write-Error "gcc not found on PATH - winlibs MinGW is required for deterministic linking"; exit 1 }
Write-Host "== linker: $($gcc.Source)" -ForegroundColor Cyan

function Step($name, $cmd) {
    Write-Host "== $name" -ForegroundColor Cyan
    & $cmd
    if ($LASTEXITCODE -ne 0) { Write-Error "$name failed"; exit 1 }
}

# Guard: no secrets may ever be committed (project policy).
Write-Host "== secret guard" -ForegroundColor Cyan
$secrets = git grep -l -E "sk-ant-[A-Za-z0-9]" -- ':!*.pdf' 2>$null
if ($secrets) { Write-Error "possible API key committed in: $secrets"; exit 1 }

Step "cargo fmt --check" { cargo fmt --all -- --check }
Step "cargo clippy -D warnings" { cargo clippy --all-targets -- -D warnings }
Step "unit tests" { cargo test --lib }
Step "formula unit tests" { cargo test -p fides-core --test units }
Step "validate command tests" { cargo test -p cli --test validate }
Step "property tests" { cargo test -p fides-core --test properties }
Step "n-version tests" { cargo test -p fides-core --test nversion }
Step "snapshot tests" { cargo test -p cli --test snapshots }
Step "fmea derivation tests" { cargo test -p fmea-core }
Step "storage tests" { cargo test -p storage }
Step "phase-2 end-to-end" { cargo test -p cli --test phase2 }
Step "harness tests (mock only)" { cargo test -p harness }
Step "phase-3 end-to-end" { cargo test -p cli --test phase3 }
Step "phase-4 end-to-end" { cargo test -p cli --test phase4 }
Step "ldo-led worked example" { cargo test -p cli --test example_ldo_led }
Step "ui server tests" { cargo test -p cli --test ui }
# Guard: nothing AI-adjacent may enter the calculation path (brief section 3).
Write-Host "== harness isolation guard" -ForegroundColor Cyan
$tree = cargo tree -p fides-core -p fmea-core --prefix none 2>$null | Out-String
if ($tree -match "(?m)^harness ") { Write-Error "fides-core/fmea-core must not depend on harness"; exit 1 }

# Coverage tracking (brief section 4.5): requires `cargo install cargo-llvm-cov`
# and `rustup component add llvm-tools`. Optional stage, reported when present.
# A registered msvc toolchain is not enough — the VC++ linker must actually
# be installed (vswhere ships with any Visual Studio/Build Tools install).
$msvc = Test-Path "C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe"
if ((Get-Command cargo-llvm-cov -ErrorAction SilentlyContinue) -and $msvc) {
    Step "coverage (fides-core)" { cargo +stable-x86_64-pc-windows-msvc llvm-cov -p fides-core --summary-only }
} else {
    # windows-gnu ships no profiler runtime; see docs/decisions.md.
    Write-Host "== coverage skipped (requires an MSVC toolchain on this machine)" -ForegroundColor Yellow
}

Write-Host "CI gauntlet green." -ForegroundColor Green
