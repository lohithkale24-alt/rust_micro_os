use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone)]
pub struct VfsNode {
    pub name: String,
    pub data: Vec<u8>,
    pub is_directory: bool,
}

static mut FILES: Option<Vec<VfsNode>> = None;

fn files_mut() -> &'static mut Vec<VfsNode> {
    unsafe {
        if FILES.is_none() {
            FILES = Some(Vec::new());
        }
        FILES.as_mut().unwrap()
    }
}

pub fn init() {
    unsafe {
        FILES = Some(Vec::new());
    }

    create(
        "/docs/readme.txt",
        "=========================================\n\
                    LOHITHOS - PURE RUST         \n\
         =========================================\n\
         Welcome to LohithOS v2.0!\n\
         A genuine lightweight 32-bit x86 custom\n\
         operating system engineered in pure Rust.\n\
         - Kernel: #![no_std] Rust + global_asm!\n\
         - Graphics: VBE Linear Framebuffer 1024x768\n\
         - Network: Intel PRO/1000 MT (e1000) NIC\n\
         - Protocols: Ethernet, ARP, IPv4, ICMP, UDP\n\
         - Games: Snake, Snakes & Ladders, Speed Car\n\
         - Academic Project by Lohith / Rishika V.\n",
    );

    create(
        "/docs/features.txt",
        "- 100% Pure Rust bare-metal i686 kernel\n\
         - Double-buffered 32-bit composited GUI\n\
         - Interactive Desktop with Windows & Dock\n\
         - Full PS/2 Mouse & Keyboard Drivers\n\
         - Intel e1000 NIC, Ping, DHCP & DNS\n\
         - In-memory Hierarchical Virtual Filesystem\n\
         - GlobalAlloc Dynamic Kernel Heap Manager\n\
         - Built-in Retro Arcade Games & Utilities\n",
    );

    create(
        "/system/os_info.txt",
        "OS_NAME=LohithOS\n\
         VERSION=2.0-RUST\n\
         ARCH=i686-unknown-none (Bare Metal)\n\
         TARGET=Oracle VirtualBox / Bootable USB\n\
         COMPILER=rustc nightly (no_std + alloc)\n",
    );

    create(
        "/system/network.cfg",
        "INTERFACE=eth0 (Intel 82540EM PRO/1000)\n\
         IP=10.0.2.15\n\
         GATEWAY=10.0.2.2\n\
         SUBNET=255.255.255.0\n\
         DNS=10.0.2.3\n\
         WIFI_MODE=Host Wi-Fi Bridged NAT\n",
    );

    create(
        "/games/rules.txt",
        "1. Snake Food Bite: Arrow keys to steer, eat apples!\n\
         2. Snakes & Ladders: Roll dice, climb ladders, avoid snakes!\n\
         3. Speed Car: Arrow keys Left/Right to dodge traffic!\n",
    );
}

pub fn create(name: &str, content: &str) -> bool {
    let list = files_mut();
    if let Some(node) = list.iter_mut().find(|n| n.name == name) {
        node.data.clear();
        node.data.extend_from_slice(content.as_bytes());
        return true;
    }
    list.push(VfsNode {
        name: String::from(name),
        data: content.as_bytes().to_vec(),
        is_directory: false,
    });
    true
}

pub fn write(name: &str, data: &[u8]) -> bool {
    let list = files_mut();
    if let Some(node) = list.iter_mut().find(|n| n.name == name) {
        node.data.clear();
        node.data.extend_from_slice(data);
        return true;
    }
    list.push(VfsNode {
        name: String::from(name),
        data: data.to_vec(),
        is_directory: false,
    });
    true
}

pub fn find(name: &str) -> Option<&'static VfsNode> {
    files_mut().iter().find(|n| n.name == name)
}

pub fn list() -> &'static [VfsNode] {
    files_mut().as_slice()
}
