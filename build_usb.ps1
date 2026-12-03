# build_usb.ps1 - Bootable USB Image Helper for LohithOS Rust
$ErrorActionPreference = "Stop"
$usbImg = "lohithos_usb.img"
$isoPath = "lohithos.iso"
if (!(Test-Path $isoPath)) { throw "lohithos.iso not found." }
Copy-Item -Force $isoPath $usbImg
Write-Host "USB Image created: $usbImg ($([math]::Round((Get-Item $usbImg).Length / 1MB, 2)) MB)" -ForegroundColor Green
