# LohithOS - 100% Pure Rust Custom Operating System (`i686-unknown-none`)

Standalone local Rust build at `C:\Users\DELL\lohithos-rust` (keeps the C backup repository untouched).

## Build & Run
```powershell
cd C:\Users\DELL\lohithos-rust
powershell -ExecutionPolicy Bypass -File .\build.ps1
powershell -ExecutionPolicy Bypass -File .\setup_vbox.ps1
& "C:\Program Files\Oracle\VirtualBox\VBoxManage.exe" startvm "LohithOS-Rust"
```
