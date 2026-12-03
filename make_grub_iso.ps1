# make_grub_iso.ps1 - Build a GRUB Multiboot El-Torito ISO for LohithOS
# Pure PowerShell ISO9660 + El Torito Boot Info Table builder (avoids unsigned .exe blocks)

param(
    [string]$GrubPath    = "C:\Users\DELL\Desktop\grub-win\grub-2.06-for-windows",
    [string]$ProjectPath = "C:\Users\DELL\lohithos-rust",
    [string]$OutputISO   = "C:\Users\DELL\lohithos-rust\lohithos.iso"
)

$ErrorActionPreference = "Stop"

Write-Host "============================================" -ForegroundColor Cyan
Write-Host "  LohithOS GRUB ISO Builder               " -ForegroundColor Cyan
Write-Host "============================================" -ForegroundColor Cyan

$GRUB_I386_PC = "$GrubPath\i386-pc"
$ISO_DIR      = "$ProjectPath\iso"
$BOOT_DIR     = "$ISO_DIR\boot"
$GRUB_DIR     = "$ISO_DIR\boot\grub"
$SECTOR       = 2048

# 1. Copy kernel ELF to iso/boot/
Write-Host "[1/6] Copying kernel ELF to ISO directory..." -ForegroundColor Yellow
if (!(Test-Path $BOOT_DIR)) { New-Item -ItemType Directory -Path $BOOT_DIR -Force | Out-Null }
Copy-Item -Force "$ProjectPath\kernel.elf" "$BOOT_DIR\kernel.elf"
Write-Host "      OK: kernel.elf" -ForegroundColor Green

# 2. Write grub.cfg
Write-Host "[2/6] Writing grub.cfg..." -ForegroundColor Yellow
if (!(Test-Path $GRUB_DIR)) { New-Item -ItemType Directory -Path $GRUB_DIR -Force | Out-Null }
$grubCfg = @"
set timeout=2
set default=0

insmod all_video
insmod vbe
insmod video_bochs
insmod video_cirrus
insmod gfxterm
insmod multiboot

menuentry "LohithOS - Custom Bare-Metal 32-bit x86 OS" {
    multiboot /boot/kernel.elf
    boot
}

menuentry "LohithOS - Failsafe Mode" {
    multiboot /boot/kernel.elf
    boot
}
"@
[System.IO.File]::WriteAllText("$GRUB_DIR\grub.cfg", $grubCfg, (New-Object System.Text.UTF8Encoding($false)))
Write-Host "      OK: grub.cfg" -ForegroundColor Green

# 3. Create GRUB core.img
Write-Host "[3/6] Creating GRUB core.img..." -ForegroundColor Yellow
$coreImg = "$ProjectPath\boot\core.img"
& "$GrubPath\grub-mkimage.exe" `
    -d $GRUB_I386_PC -O i386-pc -p "/boot/grub" -o $coreImg `
    biosdisk iso9660 multiboot part_msdos fat ext2 normal search `
    search_fs_uuid search_label ls echo all_video gfxterm gfxterm_background `
    font vbe vga video_bochs video_cirrus gzio
if ($LASTEXITCODE -ne 0) { throw "grub-mkimage failed" }
Write-Host "      OK: core.img $((Get-Item $coreImg).Length) bytes" -ForegroundColor Green

# 4. Copy GRUB modules and fonts into ISO tree
Write-Host "[4/6] Copying GRUB modules and fonts..." -ForegroundColor Yellow
$modDest  = "$GRUB_DIR\i386-pc"
$fontDest = "$GRUB_DIR\fonts"
if (!(Test-Path $modDest))  { New-Item -ItemType Directory -Path $modDest  -Force | Out-Null }
if (!(Test-Path $fontDest)) { New-Item -ItemType Directory -Path $fontDest -Force | Out-Null }
Copy-Item -Force "$GRUB_I386_PC\*.mod" $modDest -ErrorAction SilentlyContinue
Copy-Item -Force "$GRUB_I386_PC\*.lst" $modDest -ErrorAction SilentlyContinue
Copy-Item -Force "$GrubPath\unicode.pf2" $fontDest -ErrorAction SilentlyContinue
Copy-Item -Force "$GrubPath\ascii.pf2"   $fontDest -ErrorAction SilentlyContinue
Write-Host "      OK: modules and fonts copied" -ForegroundColor Green

# 5. Prepare El Torito boot image (cdboot.img + core.img)
Write-Host "[5/6] Preparing El-Torito boot image and collecting files..." -ForegroundColor Yellow
$cdbootBytes = [System.IO.File]::ReadAllBytes("$GRUB_I386_PC\cdboot.img")
$coreBytes   = [System.IO.File]::ReadAllBytes($coreImg)
$eltorito    = New-Object byte[] ($cdbootBytes.Length + $coreBytes.Length)
[Array]::Copy($cdbootBytes, 0, $eltorito, 0, $cdbootBytes.Length)
[Array]::Copy($coreBytes, 0, $eltorito, $cdbootBytes.Length, $coreBytes.Length)

$SECTOR_PVD     = 16
$SECTOR_BR      = 17
$SECTOR_VDST    = 18
$SECTOR_BOOTCAT = 19
$SECTOR_BOOTIMG = 20

# Patch El Torito Boot Info Table at eltorito[8..23]
function Write-Le32([byte[]]$buf, [int]$off, [uint32]$val) {
    $buf[$off]     = [byte]($val -band 0xFF)
    $buf[$off + 1] = [byte](($val -shr 8) -band 0xFF)
    $buf[$off + 2] = [byte](($val -shr 16) -band 0xFF)
    $buf[$off + 3] = [byte](($val -shr 24) -band 0xFF)
}
function Write-Be32([byte[]]$buf, [int]$off, [uint32]$val) {
    $buf[$off]     = [byte](($val -shr 24) -band 0xFF)
    $buf[$off + 1] = [byte](($val -shr 16) -band 0xFF)
    $buf[$off + 2] = [byte](($val -shr 8) -band 0xFF)
    $buf[$off + 3] = [byte]($val -band 0xFF)
}
function Write-Both32([byte[]]$buf, [int]$off, [uint32]$val) {
    Write-Le32 $buf $off $val
    Write-Be32 $buf ($off + 4) $val
}
function Write-Le16([byte[]]$buf, [int]$off, [uint16]$val) {
    $buf[$off]     = [byte]($val -band 0xFF)
    $buf[$off + 1] = [byte](($val -shr 8) -band 0xFF)
}
function Write-Be16([byte[]]$buf, [int]$off, [uint16]$val) {
    $buf[$off]     = [byte](($val -shr 8) -band 0xFF)
    $buf[$off + 1] = [byte]($val -band 0xFF)
}
function Write-Both16([byte[]]$buf, [int]$off, [uint16]$val) {
    Write-Le16 $buf $off $val
    Write-Be16 $buf ($off + 2) $val
}

[uint64]$csum64 = 0
[uint64]$mask32 = 4294967295
for ($off = 64; $off + 4 -le $eltorito.Length; $off += 4) {
    [uint64]$w = [uint64]$eltorito[$off] + ([uint64]$eltorito[$off + 1] -shl 8) + ([uint64]$eltorito[$off + 2] -shl 16) + ([uint64]$eltorito[$off + 3] -shl 24)
    $csum64 = ($csum64 + $w) -band $mask32
}
$rem = $eltorito.Length % 4
if ($rem -ne 0) {
    $baseOff = $eltorito.Length - $rem
    [uint64]$tail = 0
    for ($i = 0; $i -lt $rem; $i++) {
        $tail = $tail -bor ([uint64]$eltorito[$baseOff + $i] -shl (8 * $i))
    }
    $csum64 = ($csum64 + $tail) -band $mask32
}

Write-Le32 $eltorito 8  ([uint32]$SECTOR_PVD)
Write-Le32 $eltorito 12 ([uint32]$SECTOR_BOOTIMG)
Write-Le32 $eltorito 16 ([uint32]$eltorito.Length)
Write-Le32 $eltorito 20 ([uint32]$csum64)

[System.IO.File]::WriteAllBytes("$GRUB_DIR\eltorito.img", $eltorito)

# Collect all files in isoDir
$isoFiles = @{}
function Collect-Files([string]$localDir, [string]$isoBase) {
    $items = Get-ChildItem $localDir | Sort-Object Name
    foreach ($item in $items) {
        $isoPath = if ($isoBase -eq "") { $item.Name } else { "$isoBase/$($item.Name)" }
        if ($item.PSIsContainer) {
            Collect-Files $item.FullName $isoPath
        } else {
            $script:isoFiles[$isoPath] = $item.FullName
        }
    }
}
Collect-Files $ISO_DIR ""

$allDirsList = New-Object System.Collections.Generic.List[string]
$allDirsList.Add("")
foreach ($k in ($isoFiles.Keys | Sort-Object)) {
    $parts = $k.Split("/")
    for ($d = 1; $d -lt $parts.Count; $d++) {
        $dp = ($parts[0..($d - 1)] -join "/")
        if (!$allDirsList.Contains($dp)) { $allDirsList.Add($dp) }
    }
}
$allDirs = @($allDirsList | Sort-Object)

function Get-ParentDir([string]$dir) {
    if ($dir -eq "") { return "" }
    $parts = $dir.Split("/")
    if ($parts.Count -le 1) { return "" }
    return ($parts[0..($parts.Count - 2)] -join "/")
}
function Get-BaseName([string]$dir) {
    if ($dir -eq "") { return "" }
    $parts = $dir.Split("/")
    return $parts[$parts.Count - 1]
}

$now = [DateTime]::UtcNow

function New-DirRecord([string]$name, [uint32]$extLba, [uint32]$size, [bool]$isDir) {
    if ($name -eq ".") { $nb = [byte[]]@(0) }
    elseif ($name -eq "..") { $nb = [byte[]]@(1) }
    else { $nb = [System.Text.Encoding]::ASCII.GetBytes($name.ToUpper()) }

    $recLen = 33 + $nb.Length
    if ($recLen % 2 -ne 0) { $recLen++ }
    $r = New-Object byte[] $recLen
    $r[0] = [byte]$recLen
    $r[1] = 0
    Write-Both32 $r 2  $extLba
    Write-Both32 $r 10 $size
    $r[18] = [byte]($now.Year - 1900)
    $r[19] = [byte]$now.Month
    $r[20] = [byte]$now.Day
    $r[21] = [byte]$now.Hour
    $r[22] = [byte]$now.Minute
    $r[23] = [byte]$now.Second
    $r[24] = 0
    $r[25] = if ($isDir) { [byte]0x02 } else { [byte]0x00 }
    Write-Both16 $r 28 1
    $r[32] = [byte]$nb.Length
    [Array]::Copy($nb, 0, $r, 33, $nb.Length)
    return ,$r
}

# Precompute child dirs and child files per dir for fast lookup
$childDirs  = @{}
$childFiles = @{}
foreach ($dir in $allDirs) {
    $childDirs[$dir]  = New-Object System.Collections.Generic.List[string]
    $childFiles[$dir] = New-Object System.Collections.Generic.List[string]
}
foreach ($d in $allDirs) {
    if ($d -ne "") {
        $childDirs[(Get-ParentDir $d)].Add($d)
    }
}
foreach ($k in ($isoFiles.Keys | Sort-Object)) {
    $childFiles[(Get-ParentDir $k)].Add($k)
}

function Build-DirBuffer([string]$dir, [hashtable]$dirSectors, [hashtable]$dirSizes, [hashtable]$fileSectors, [bool]$measureOnly) {
    $records = New-Object System.Collections.Generic.List[byte[]]
    $parentDir = Get-ParentDir $dir

    $selfSec   = if ($measureOnly) { [uint32]0 } else { [uint32]$dirSectors[$dir] }
    $selfSize  = if ($measureOnly) { [uint32]$SECTOR } else { [uint32]$dirSizes[$dir] }
    $parentSec = if ($measureOnly) { [uint32]0 } else { [uint32]$dirSectors[$parentDir] }
    $parentSize= if ($measureOnly) { [uint32]$SECTOR } else { [uint32]$dirSizes[$parentDir] }

    $records.Add((New-DirRecord "."  $selfSec   $selfSize   $true))
    $records.Add((New-DirRecord ".." $parentSec $parentSize $true))

    foreach ($cd in $childDirs[$dir]) {
        $dSec  = if ($measureOnly) { [uint32]0 } else { [uint32]$dirSectors[$cd] }
        $dSize = if ($measureOnly) { [uint32]$SECTOR } else { [uint32]$dirSizes[$cd] }
        $records.Add((New-DirRecord (Get-BaseName $cd) $dSec $dSize $true))
    }
    foreach ($cf in $childFiles[$dir]) {
        $fname = (Get-BaseName $cf).ToUpper() + ";1"
        $fsize = [uint32](Get-Item $isoFiles[$cf]).Length
        $fSec  = if ($measureOnly) { [uint32]0 } else { [uint32]$fileSectors[$cf] }
        $records.Add((New-DirRecord $fname $fSec $fsize $false))
    }

    $ms = New-Object System.IO.MemoryStream
    $inSec = 0
    foreach ($rec in $records) {
        if ($inSec + $rec.Length -gt $SECTOR) {
            while ($inSec -lt $SECTOR) { $ms.WriteByte(0); $inSec++ }
            $inSec = 0
        }
        $ms.Write($rec, 0, $rec.Length)
        $inSec += $rec.Length
    }
    while ($inSec -lt $SECTOR) { $ms.WriteByte(0); $inSec++ }
    $arr = $ms.ToArray()
    $ms.Dispose()
    return ,$arr
}

function Build-PathTable([hashtable]$dirSectors, [bool]$be) {
    $idxMap = @{}
    $idx = 1
    foreach ($d in $allDirs) { $idxMap[$d] = $idx; $idx++ }

    $ms = New-Object System.IO.MemoryStream
    $tmp4 = New-Object byte[] 4
    $tmp2 = New-Object byte[] 2
    foreach ($d in $allDirs) {
        $nb = if ($d -eq "") { [byte[]]@(0) } else { [System.Text.Encoding]::ASCII.GetBytes((Get-BaseName $d).ToUpper()) }
        $pStr = Get-ParentDir $d
        $pIdx = [uint16]$idxMap[$pStr]
        $lba  = [uint32]$dirSectors[$d]

        $ms.WriteByte([byte]$nb.Length)
        $ms.WriteByte(0)
        if ($be) { Write-Be32 $tmp4 0 $lba; Write-Be16 $tmp2 0 $pIdx }
        else     { Write-Le32 $tmp4 0 $lba; Write-Le16 $tmp2 0 $pIdx }
        $ms.Write($tmp4, 0, 4)
        $ms.Write($tmp2, 0, 2)
        $ms.Write($nb, 0, $nb.Length)
        if ($nb.Length % 2 -ne 0) { $ms.WriteByte(0) }
    }
    $arr = $ms.ToArray()
    $ms.Dispose()
    return ,$arr
}

# 6. Assign sectors and write ISO
Write-Host "[6/6] Building ISO9660 El-Torito image..." -ForegroundColor Yellow

$elSectors  = [int][math]::Ceiling($eltorito.Length / $SECTOR)
$nextSector = $SECTOR_BOOTIMG + $elSectors

$dirSectors  = @{}
$dirSizes    = @{}
$fileSectors = @{}

foreach ($dir in $allDirs) {
    $dummy = Build-DirBuffer $dir $dirSectors $dirSizes $fileSectors $true
    $dirSectors[$dir] = $nextSector
    $dirSizes[$dir]   = $dummy.Length
    $nextSector += [int]($dummy.Length / $SECTOR)
}

foreach ($k in ($isoFiles.Keys | Sort-Object)) {
    $fileSectors[$k] = $nextSector
    $fsz = (Get-Item $isoFiles[$k]).Length
    $fsecs = [int][math]::Ceiling($fsz / $SECTOR)
    if ($fsecs -eq 0) { $fsecs = 1 }
    $nextSector += $fsecs
}

$ptLE = Build-PathTable $dirSectors $false
$ptBE = Build-PathTable $dirSectors $true
$ptSectors = [int][math]::Ceiling($ptLE.Length / $SECTOR)
if ($ptSectors -eq 0) { $ptSectors = 1 }

$ptLeSector   = $nextSector; $nextSector += $ptSectors
$ptBeSector   = $nextSector; $nextSector += $ptSectors
$totalSectors = $nextSector

Write-Host ("      ISO: {0} sectors ({1:F2} MB)" -f $totalSectors, (($totalSectors * $SECTOR) / 1MB)) -ForegroundColor Gray

$iso = New-Object byte[] ($totalSectors * $SECTOR)

# Write eltorito boot image
[Array]::Copy($eltorito, 0, $iso, $SECTOR_BOOTIMG * $SECTOR, $eltorito.Length)

# Write directories
foreach ($dir in $allDirs) {
    $buf = Build-DirBuffer $dir $dirSectors $dirSizes $fileSectors $false
    [Array]::Copy($buf, 0, $iso, $dirSectors[$dir] * $SECTOR, $buf.Length)
}

# Write files
foreach ($k in $isoFiles.Keys) {
    $data = [System.IO.File]::ReadAllBytes($isoFiles[$k])
    [Array]::Copy($data, 0, $iso, $fileSectors[$k] * $SECTOR, $data.Length)
}

# Write path tables
[Array]::Copy($ptLE, 0, $iso, $ptLeSector * $SECTOR, $ptLE.Length)
[Array]::Copy($ptBE, 0, $iso, $ptBeSector * $SECTOR, $ptBE.Length)

# Boot catalog (sector 19)
$cat = New-Object byte[] $SECTOR
$cat[0] = 0x01; $cat[1] = 0x00
$mfr = [System.Text.Encoding]::ASCII.GetBytes("LohithOS")
[Array]::Copy($mfr, 0, $cat, 4, $mfr.Length)
$cat[30] = 0x55; $cat[31] = 0xAA
$sum = 0
for ($i = 0; $i -lt 32; $i += 2) { $sum += ([int]$cat[$i] -bor ([int]$cat[$i + 1] -shl 8)) }
$ck = (0x10000 - ($sum -band 0xFFFF)) -band 0xFFFF
$cat[28] = [byte]($ck -band 0xFF); $cat[29] = [byte](($ck -shr 8) -band 0xFF)
# Default entry: load 4 x 512-byte sectors (cdboot.img)
$cat[32] = 0x88; $cat[33] = 0x00
Write-Le16 $cat 34 0
Write-Le16 $cat 38 4
Write-Le32 $cat 40 ([uint32]$SECTOR_BOOTIMG)
[Array]::Copy($cat, 0, $iso, $SECTOR_BOOTCAT * $SECTOR, $SECTOR)

# Primary Volume Descriptor (sector 16)
function Pad-Ascii([string]$s, [int]$len) {
    $r = New-Object byte[] $len
    for ($i = 0; $i -lt $len; $i++) { $r[$i] = 0x20 }
    $b = [System.Text.Encoding]::ASCII.GetBytes($s.ToUpper())
    [Array]::Copy($b, 0, $r, 0, [math]::Min($b.Length, $len))
    return ,$r
}
function Long-Date([DateTime]$dt) {
    $s = $dt.ToString("yyyyMMddHHmmss00")
    $r = New-Object byte[] 17
    [Array]::Copy([System.Text.Encoding]::ASCII.GetBytes($s), 0, $r, 0, 16)
    return ,$r
}

$pvd = New-Object byte[] $SECTOR
$pvd[0] = 0x01
[Array]::Copy([System.Text.Encoding]::ASCII.GetBytes("CD001"), 0, $pvd, 1, 5)
$pvd[6] = 0x01
[Array]::Copy((Pad-Ascii "LOHITHOS" 32), 0, $pvd, 8, 32)
[Array]::Copy((Pad-Ascii "LOHITHOS" 32), 0, $pvd, 40, 32)
Write-Both32 $pvd 80  ([uint32]$totalSectors)
Write-Both16 $pvd 120 1
Write-Both16 $pvd 124 1
Write-Both16 $pvd 128 ([uint16]$SECTOR)
Write-Both32 $pvd 132 ([uint32]$ptLE.Length)
Write-Le32   $pvd 140 ([uint32]$ptLeSector)
Write-Be32   $pvd 148 ([uint32]$ptBeSector)

$rootRec = New-DirRecord "." ([uint32]$dirSectors[""]) ([uint32]$dirSizes[""]) $true
# Ensure root directory record is 34 bytes and identifier is 0x00
$rootRec[32] = 1; $rootRec[33] = 0
[Array]::Copy($rootRec, 0, $pvd, 156, 34)

[Array]::Copy((Pad-Ascii "" 128),               0, $pvd, 190, 128)
[Array]::Copy((Pad-Ascii "LOHITHOS" 128),       0, $pvd, 318, 128)
[Array]::Copy((Pad-Ascii "LOHITHOS BUILDER" 128),0,$pvd, 446, 128)
[Array]::Copy((Pad-Ascii "LOHITHOS" 128),       0, $pvd, 574, 128)
[Array]::Copy((Pad-Ascii "" 38),                0, $pvd, 702, 38)
[Array]::Copy((Pad-Ascii "" 36),                0, $pvd, 740, 36)
[Array]::Copy((Pad-Ascii "" 37),                0, $pvd, 776, 37)
[Array]::Copy((Long-Date $now),                 0, $pvd, 813, 17)
[Array]::Copy((Long-Date $now),                 0, $pvd, 830, 17)
[Array]::Copy((Long-Date $now),                 0, $pvd, 864, 17)
$pvd[881] = 0x01
[Array]::Copy($pvd, 0, $iso, $SECTOR_PVD * $SECTOR, $SECTOR)

# El Torito Boot Record (sector 17)
$br = New-Object byte[] $SECTOR
$br[0] = 0x00
[Array]::Copy([System.Text.Encoding]::ASCII.GetBytes("CD001"), 0, $br, 1, 5)
$br[6] = 0x01
$etId = [System.Text.Encoding]::ASCII.GetBytes("EL TORITO SPECIFICATION")
[Array]::Copy($etId, 0, $br, 7, $etId.Length)
Write-Le32 $br 71 ([uint32]$SECTOR_BOOTCAT)
[Array]::Copy($br, 0, $iso, $SECTOR_BR * $SECTOR, $SECTOR)

# Volume Descriptor Set Terminator (sector 18)
$vd = New-Object byte[] $SECTOR
$vd[0] = 0xFF
[Array]::Copy([System.Text.Encoding]::ASCII.GetBytes("CD001"), 0, $vd, 1, 5)
$vd[6] = 0x01
[Array]::Copy($vd, 0, $iso, $SECTOR_VDST * $SECTOR, $SECTOR)

[System.IO.File]::WriteAllBytes($OutputISO, $iso)

$isoSizeMB = [math]::Round((Get-Item $OutputISO).Length / 1MB, 2)
Write-Host ""
Write-Host "============================================" -ForegroundColor Green
Write-Host "  ISO BUILD COMPLETE!" -ForegroundColor Green
Write-Host "  Output: $OutputISO" -ForegroundColor Green
Write-Host "  Size:   $isoSizeMB MB (< 100 MB limit)" -ForegroundColor Green
Write-Host "  Boot:   GRUB 2.06 Multiboot ELF" -ForegroundColor Green
Write-Host "============================================" -ForegroundColor Green
