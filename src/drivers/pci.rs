use crate::arch::{inl, outl};

const PCI_CONFIG_ADDRESS: u16 = 0xCF8;
const PCI_CONFIG_DATA: u16 = 0xCFC;
const MAX_PCI_DEVICES: usize = 64;

#[derive(Clone, Copy)]
pub struct PciDevice {
    pub bus: u8,
    pub device: u8,
    pub function: u8,
    pub vendor_id: u16,
    pub device_id: u16,
    pub class_id: u8,
    pub subclass_id: u8,
    pub prog_if: u8,
    pub header_type: u8,
    pub bar0: u32,
    pub irq: u8,
}

impl PciDevice {
    const fn empty() -> Self {
        Self {
            bus: 0,
            device: 0,
            function: 0,
            vendor_id: 0,
            device_id: 0,
            class_id: 0,
            subclass_id: 0,
            prog_if: 0,
            header_type: 0,
            bar0: 0,
            irq: 0,
        }
    }
}

static mut DEVICES: [PciDevice; MAX_PCI_DEVICES] = [PciDevice::empty(); MAX_PCI_DEVICES];
static mut DEVICE_COUNT: usize = 0;

#[inline]
fn pci_addr(bus: u8, slot: u8, func: u8, offset: u8) -> u32 {
    ((bus as u32) << 16)
        | ((slot as u32) << 11)
        | ((func as u32) << 8)
        | ((offset & 0xFC) as u32)
        | 0x8000_0000
}

pub fn read_dword(bus: u8, slot: u8, func: u8, offset: u8) -> u32 {
    unsafe {
        outl(PCI_CONFIG_ADDRESS, pci_addr(bus, slot, func, offset));
        inl(PCI_CONFIG_DATA)
    }
}

pub fn read_word(bus: u8, slot: u8, func: u8, offset: u8) -> u16 {
    let val = read_dword(bus, slot, func, offset);
    ((val >> ((offset & 2) * 8)) & 0xFFFF) as u16
}

pub fn read_byte(bus: u8, slot: u8, func: u8, offset: u8) -> u8 {
    let val = read_dword(bus, slot, func, offset);
    ((val >> ((offset & 3) * 8)) & 0xFF) as u8
}

pub fn write_word(bus: u8, slot: u8, func: u8, offset: u8, val: u16) {
    unsafe {
        outl(PCI_CONFIG_ADDRESS, pci_addr(bus, slot, func, offset));
        let mut current = inl(PCI_CONFIG_DATA);
        let shift = (offset & 2) * 8;
        current &= !(0xFFFF << shift);
        current |= (val as u32) << shift;
        outl(PCI_CONFIG_DATA, current);
    }
}

pub fn enable_bus_master(bus: u8, slot: u8, func: u8) {
    let mut cmd = read_word(bus, slot, func, 0x04);
    cmd |= 0x0007;
    write_word(bus, slot, func, 0x04, cmd);
}

pub fn scan() {
    unsafe {
        DEVICE_COUNT = 0;
        for bus in 0..8u8 {
            for slot in 0..32u8 {
                for func in 0..8u8 {
                    let vendor = read_word(bus, slot, func, 0x00);
                    if vendor == 0xFFFF || vendor == 0x0000 {
                        continue;
                    }
                    let device = read_word(bus, slot, func, 0x02);
                    let header_type = read_byte(bus, slot, func, 0x0E);

                    if DEVICE_COUNT < MAX_PCI_DEVICES {
                        DEVICES[DEVICE_COUNT] = PciDevice {
                            bus,
                            device: slot,
                            function: func,
                            vendor_id: vendor,
                            device_id: device,
                            header_type,
                            class_id: read_byte(bus, slot, func, 0x0B),
                            subclass_id: read_byte(bus, slot, func, 0x0A),
                            prog_if: read_byte(bus, slot, func, 0x09),
                            bar0: read_dword(bus, slot, func, 0x10),
                            irq: read_byte(bus, slot, func, 0x3C),
                        };
                        DEVICE_COUNT += 1;
                    }

                    if func == 0 && (header_type & 0x80) == 0 {
                        break;
                    }
                }
            }
        }
    }
}

pub fn find_device(vendor_id: u16, device_id: u16) -> Option<PciDevice> {
    unsafe {
        for i in 0..DEVICE_COUNT {
            if DEVICES[i].vendor_id == vendor_id
                && (device_id == 0xFFFF || DEVICES[i].device_id == device_id)
            {
                return Some(DEVICES[i]);
            }
        }
        None
    }
}

pub fn devices() -> &'static [PciDevice] {
    unsafe { &DEVICES[..DEVICE_COUNT] }
}
