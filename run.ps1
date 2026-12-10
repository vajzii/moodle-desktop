param(
    [switch]$Release
)

$toolchainRoot = "$env:USERPROFILE\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib"
$gnullvmLibs = "$toolchainRoot\x86_64-pc-windows-gnullvm\lib\self-contained"
$gnuLibs = "$toolchainRoot\x86_64-pc-windows-gnu\lib\self-contained"

$env:RUSTFLAGS = "-C linker=rust-lld -C linker-flavor=ld.lld -C link-self-contained=yes -C target-feature=+crt-static -L native=$gnullvmLibs -L native=$gnuLibs"

if ($Release) {
    cargo +stable-x86_64-pc-windows-gnu run --release --target x86_64-pc-windows-gnullvm
} else {
    cargo +stable-x86_64-pc-windows-gnu run --target x86_64-pc-windows-gnullvm
}
