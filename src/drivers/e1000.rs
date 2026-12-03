use core::ptr::{read_volatile, write_volatile};
use crate::arch::io_wait;
use crate::mem::alloc_dma_aligned;
use super::pci::{self, PciDevice};

pub const E1000_VENDOR_INTEL: u16 = 0x8086;
pub const E1000_DEV_82540EM: u16 = 0x100E;
pub const E1000_DEV_82545EM: u16 = 0x100F;
pub const E1000_DEV_82543GC: u16 = 0x1004;

const REG_CTRL: u32 = 0x00000;
const REG_STATUS: u32 = 0x00008;
const REG_EEPROM: u32 = 0x00014;
const REG_ICR: u32 = 0x000C0;
const REG_IMASK: u32 = 0x000D0;
const REG_RCTRL: u32 = 0x00100;
const REG_TCTRL: u32 = 0x00400;
const REG_TIPG: u32 = 0x00410;
const REG_RXDESCLO: u32 = 0x02800;
const REG_RXDESCHI: u32 = 0x02804;
const REG_RXDESCLEN: u32 = 0x02808;
const REG_RXDESCHEAD: u32 = 0x02810;
const REG_RXDESCTAIL: u32 = 0x02818;
const REG_TXDESCLO: u32 = 0x03800;
const REG_TXDESCHI: u32 = 0x03804;
const REG_TXDESCLEN: u32 = 0x03808;
const REG_TXDESCHEAD: u32 = 0x03810;
const REG_TXDESCTAIL: u32 = 0x03818;
const REG_MTA: u32 = 0x05200;
const REG_RAL: u32 = 0x05400;
const REG_RAH: u32 = 0x05404;

const NUM_RX_DESC: usize = 32;
const NUM_TX_DESC: usize = 16;

#[repr(C)]
struct RxDesc {
    addr: u64,
    length: u16,
    checksum: u16,
    status: u8,
    errors: u8,
    special: u16,
}

#[repr(C)]
struct TxDesc {
    addr: u64,
    length: u16,
    cso: u8,
    cmd: u8,
    status: u8,
    css: u8,
    special: u16,
}

const _: () = assert!(core::mem::size_of::<RxDesc>() == 16);
const _: () = assert!(core::mem::size_of::<TxDesc>() == 16);

pub struct E1000Device {
    pub mmio_base: u32,
    pub mac: [u8; 6],
    pub link_up: bool,
    pub rx_cur: usize,
    pub tx_cur: usize,
    pub rx_packets: u32,
    pub tx_packets: u32,
    pub tx_timeouts: u32,
    pub pci_cmd: u16,
}

static mut NIC: E1000Device = E1000Device {
    mmio_base: 0,
    mac: [0x08, 0x00, 0x27, 0x12, 0x34, 0x56],
    link_up: false,
    rx_cur: 0,
    tx_cur: 0,
    rx_packets: 0,
    tx_packets: 0,
    tx_timeouts: 0,
    pci_cmd: 0,
};

static mut RX_DESCS: *mut RxDesc = core::ptr::null_mut();
static mut TX_DESCS: *mut TxDesc = core::ptr::null_mut();
static mut RX_BUFFERS: [*mut u8; NUM_RX_DESC] = [core::ptr::null_mut(); NUM_RX_DESC];
static mut TX_BUFFERS: [*mut u8; NUM_TX_DESC] = [core::ptr::null_mut(); NUM_TX_DESC];

#[inline(always)]
unsafe fn mmio_write32(reg: u32, val: u32) {
    write_volatile((NIC.mmio_base + reg) as *mut u32, val);
}

#[inline(always)]
unsafe fn mmio_read32(reg: u32) -> u32 {
    read_volatile((NIC.mmio_base + reg) as *const u32)
}

unsafe fn read_eeprom(addr: u8) -> u16 {
    mmio_write32(REG_EEPROM, 1 | ((addr as u32) << 8));
    let mut timeout = 100_000u32;
    loop {
        let val = mmio_read32(REG_EEPROM);
        if (val & (1 << 4)) != 0 || timeout == 0 {
            return ((val >> 16) & 0xFFFF) as u16;
        }
        timeout -= 1;
        io_wait();
    }
}

unsafe fn read_mac() {
    let v0 = read_eeprom(0);
    if v0 != 0 && v0 != 0xFFFF {
        let v1 = read_eeprom(1);
        let v2 = read_eeprom(2);
        NIC.mac = [
            (v0 & 0xFF) as u8,
            (v0 >> 8) as u8,
            (v1 & 0xFF) as u8,
            (v1 >> 8) as u8,
            (v2 & 0xFF) as u8,
            (v2 >> 8) as u8,
        ];
    } else {
        let ral = mmio_read32(REG_RAL);
        let rah = mmio_read32(REG_RAH);
        NIC.mac = [
            (ral & 0xFF) as u8,
            ((ral >> 8) & 0xFF) as u8,
            ((ral >> 16) & 0xFF) as u8,
            ((ral >> 24) & 0xFF) as u8,
            (rah & 0xFF) as u8,
            ((rah >> 8) & 0xFF) as u8,
        ];
    }

    if NIC.mac[0] == 0 && NIC.mac[1] == 0 && NIC.mac[2] == 0 {
        NIC.mac = [0x08, 0x00, 0x27, 0x12, 0x34, 0x56];
    }
}

pub fn init(pci_dev: &PciDevice) -> bool {
    unsafe {
        pci::enable_bus_master(pci_dev.bus, pci_dev.device, pci_dev.function);
        NIC.pci_cmd = pci::read_word(pci_dev.bus, pci_dev.device, pci_dev.function, 0x04);
        NIC.mmio_base = pci_dev.bar0 & !0xF;
        if NIC.mmio_base == 0 {
            return false;
        }
        NIC.rx_cur = 0;
        NIC.tx_cur = 0;
        NIC.rx_packets = 0;
        NIC.tx_packets = 0;
        NIC.tx_timeouts = 0;

        // Reset NIC and set Link Up (SLU | ASDE | FD)
        let ctrl = mmio_read32(REG_CTRL);
        mmio_write32(REG_CTRL, ctrl | (1 << 26));
        for _ in 0..10_000 {
            if (mmio_read32(REG_CTRL) & (1 << 26)) == 0 {
                break;
            }
            io_wait();
        }
        let ctrl2 = mmio_read32(REG_CTRL);
        mmio_write32(REG_CTRL, (ctrl2 | (1 << 6) | (1 << 5) | 1) & !(1 << 31) & !(1 << 3));

        // Disable interrupts (we poll cleanly) and clear pending causes
        mmio_write32(REG_IMASK, 0);
        let _ = mmio_read32(REG_ICR);

        read_mac();

        // Program RAL/RAH with Address Valid (bit 31)
        let ral = (NIC.mac[0] as u32)
            | ((NIC.mac[1] as u32) << 8)
            | ((NIC.mac[2] as u32) << 16)
            | ((NIC.mac[3] as u32) << 24);
        let rah = (NIC.mac[4] as u32) | ((NIC.mac[5] as u32) << 8) | (1 << 31);
        mmio_write32(REG_RAL, ral);
        mmio_write32(REG_RAH, rah);

        // Clear multicast table array (128 dwords)
        for i in 0..128 {
            mmio_write32(REG_MTA + i * 4, 0);
        }

        RX_DESCS = alloc_dma_aligned(core::mem::size_of::<RxDesc>() * NUM_RX_DESC, 16) as *mut RxDesc;
        TX_DESCS = alloc_dma_aligned(core::mem::size_of::<TxDesc>() * NUM_TX_DESC, 16) as *mut TxDesc;

        for i in 0..NUM_RX_DESC {
            RX_BUFFERS[i] = alloc_dma_aligned(2048, 16);
            write_volatile(&mut (*RX_DESCS.add(i)).addr, RX_BUFFERS[i] as u32 as u64);
            write_volatile(&mut (*RX_DESCS.add(i)).status, 0);
        }

        for i in 0..NUM_TX_DESC {
            TX_BUFFERS[i] = alloc_dma_aligned(2048, 16);
            write_volatile(&mut (*TX_DESCS.add(i)).addr, TX_BUFFERS[i] as u32 as u64);
            write_volatile(&mut (*TX_DESCS.add(i)).cmd, 0);
            write_volatile(&mut (*TX_DESCS.add(i)).status, 1);
        }

        mmio_write32(REG_RXDESCLO, RX_DESCS as u32);
        mmio_write32(REG_RXDESCHI, 0);
        mmio_write32(REG_RXDESCLEN, (NUM_RX_DESC * core::mem::size_of::<RxDesc>()) as u32);
        mmio_write32(REG_RXDESCHEAD, 0);
        mmio_write32(REG_RXDESCTAIL, (NUM_RX_DESC - 1) as u32);
        // RCTL: EN | SBP | UPE | MPE | BAM | SECRC
        mmio_write32(REG_RCTRL, (1 << 1) | (1 << 2) | (1 << 3) | (1 << 4) | (1 << 15) | (1 << 26));

        mmio_write32(REG_TXDESCLO, TX_DESCS as u32);
        mmio_write32(REG_TXDESCHI, 0);
        mmio_write32(REG_TXDESCLEN, (NUM_TX_DESC * core::mem::size_of::<TxDesc>()) as u32);
        mmio_write32(REG_TXDESCHEAD, 0);
        mmio_write32(REG_TXDESCTAIL, 0);
        mmio_write32(REG_TIPG, 0x0060_200A);
        // TCTL: EN | PSP | CT(0x0F) | COLD(0x40) | RTLC(1<<24)
        mmio_write32(REG_TCTRL, (1 << 1) | (1 << 3) | (0x0F << 4) | (0x40 << 12));

        NIC.link_up = (mmio_read32(REG_STATUS) & 0x02) != 0;
        true
    }
}

pub fn send_packet(data: &[u8]) -> bool {
    unsafe {
        if data.len() > 2048 || TX_DESCS.is_null() {
            return false;
        }
        let cur = NIC.tx_cur;
        core::ptr::copy_nonoverlapping(data.as_ptr(), TX_BUFFERS[cur], data.len());

        let desc = TX_DESCS.add(cur);
        write_volatile(&mut (*desc).length, data.len() as u16);
        write_volatile(&mut (*desc).cso, 0);
        write_volatile(&mut (*desc).css, 0);
        write_volatile(&mut (*desc).special, 0);
        write_volatile(&mut (*desc).status, 0);
        write_volatile(&mut (*desc).cmd, (1 << 0) | (1 << 1) | (1 << 3));

        NIC.tx_cur = (cur + 1) % NUM_TX_DESC;
        mmio_write32(REG_TXDESCTAIL, NIC.tx_cur as u32);

        let mut timeout = 200_000u32;
        while (read_volatile(&(*desc).status) & 0x01) == 0 && timeout > 0 {
            timeout -= 1;
            io_wait();
        }
        if timeout == 0 {
            NIC.tx_timeouts = NIC.tx_timeouts.wrapping_add(1);
            return false;
        }
        NIC.tx_packets = NIC.tx_packets.wrapping_add(1);
        true
    }
}

pub fn receive_packet(buf: &mut [u8]) -> usize {
    unsafe {
        if RX_DESCS.is_null() {
            return 0;
        }
        let cur = NIC.rx_cur;
        let desc = RX_DESCS.add(cur);
        if (read_volatile(&(*desc).status) & 0x01) == 0 {
            return 0;
        }
        let len = (read_volatile(&(*desc).length) as usize).min(buf.len());
        core::ptr::copy_nonoverlapping(RX_BUFFERS[cur], buf.as_mut_ptr(), len);
        write_volatile(&mut (*desc).status, 0);

        NIC.rx_cur = (cur + 1) % NUM_RX_DESC;
        mmio_write32(REG_RXDESCTAIL, cur as u32);
        NIC.rx_packets = NIC.rx_packets.wrapping_add(1);
        len
    }
}

pub fn mac() -> [u8; 6] {
    unsafe { NIC.mac }
}

pub fn stats() -> (bool, u32, u32) {
    unsafe {
        let link = if NIC.mmio_base != 0 {
            (mmio_read32(REG_STATUS) & 0x02) != 0
        } else {
            false
        };
        (link, NIC.rx_packets, NIC.tx_packets)
    }
}

pub fn debug_info() -> (u32, u16, u32, u32, u32) {
    unsafe {
        if NIC.mmio_base == 0 {
            return (0, 0, 0, 0, 0);
        }
        (
            NIC.mmio_base,
            NIC.pci_cmd,
            mmio_read32(REG_STATUS),
            mmio_read32(REG_TCTRL),
            NIC.tx_timeouts,
        )
    }
}
