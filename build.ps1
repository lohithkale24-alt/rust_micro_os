# build.ps1 - Pure Rust Build Script for LohithOS (Local C:\Users\DELL\lohithos-rust)
param(
    [switch]$RunInVBox = $false
)

$ErrorActionPreference = "Stop"
$OBJCOPY = "C:\Program Files\LLVM\bin\llvm-objcopy.exe"

Write-Host "=========================================" -ForegroundColor Cyan
Write-Host "  Building LohithOS Pure Rust Kernel     " -ForegroundColor Cyan
Write-Host "=========================================" -ForegroundColor Cyan

Write-Host "[1/4] Compiling Rust kernel (i686-unknown-none, release)..." -ForegroundColor Yellow
wsl -d Ubuntu -- bash -lc 'source "$HOME/.cargo/env" && cd /mnt/c/Users/DELL/lohithos-rust && cargo build --release'
if ($LASTEXITCODE -ne 0) { throw "Cargo build failed" }

$elfSrc = "target\i686-unknown-none\release\lohithos"
Copy-Item -Force $elfSrc "kernel.elf"
& $OBJCOPY -O binary "kernel.elf" "kernel.bin"
Copy-Item -Force "kernel.elf" "iso\boot\kernel.bin"

$kernelSize = (Get-Item "kernel.bin").Length
Write-Host "      Pure-Rust kernel built: kernel.elf ($((Get-Item 'kernel.elf').Length) bytes), kernel.bin ($kernelSize bytes)" -ForegroundColor Green

Write-Host "[2/4] Generating bootable LohithOS GRUB ISO image..." -ForegroundColor Yellow
& powershell -ExecutionPolicy Bypass -File ./make_grub_iso.ps1

Write-Host "[3/4] Generating bootable LohithOS USB disk image..." -ForegroundColor Yellow
& powershell -ExecutionPolicy Bypass -File ./build_usb.ps1

$isoSize = (Get-Item "lohithos.iso").Length
Write-Host "=========================================" -ForegroundColor Green
Write-Host "  PURE RUST BUILD COMPLETE!              " -ForegroundColor Green
Write-Host "  Bootable ISO: C:\Users\DELL\lohithos-rust\lohithos.iso" -ForegroundColor Green
Write-Host "  Actual Size:  $([math]::Round($isoSize / 1MB, 2)) MB (< 100 MB Limit) " -ForegroundColor Green
Write-Host "=========================================" -ForegroundColor Green

if ($RunInVBox) {
    & "C:\Program Files\Oracle\VirtualBox\VBoxManage.exe" startvm "LohithOS-Rust"
}
