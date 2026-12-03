# setup_vbox.ps1 - Creates/Configures Oracle VirtualBox VM "LohithOS-Rust"
$ErrorActionPreference = "Stop"
$VB = "C:\Program Files\Oracle\VirtualBox\VBoxManage.exe"
$VM = "LohithOS-Rust"
$ISO = "C:\Users\DELL\lohithos-rust\lohithos.iso"

$existing = & $VB list vms | Select-String "`"$VM`""
if (-not $existing) {
    & $VB createvm --name $VM --ostype "Other" --register
}

& $VB modifyvm $VM --memory 256 --vram 32 --graphicscontroller vboxvga --boot1 dvd --boot2 none --boot3 none --boot4 none --nic1 nat --nictype1 82540EM --mouse ps2 --keyboard ps2 --audio-enabled off --defaultfrontend gui

$hasIde = & $VB showvminfo $VM --machinereadable | Select-String "storagecontrollername0"
if (-not $hasIde) {
    & $VB storagectl $VM --name "IDE Controller" --add ide
}

& $VB storageattach $VM --storagectl "IDE Controller" --port 0 --device 0 --type dvddrive --medium $ISO
Write-Host "VirtualBox VM '$VM' ready with $ISO" -ForegroundColor Green
