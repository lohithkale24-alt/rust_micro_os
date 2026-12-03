use alloc::format;
use alloc::string::String;
use alloc::vec;
use crate::arch::timer;
use crate::drivers::e1000;

pub const ETHERTYPE_ARP: u16 = 0x0806;
pub const ETHERTYPE_IPV4: u16 = 0x0800;

pub const IP_PROTO_ICMP: u8 = 0x01;
pub const IP_PROTO_UDP: u8 = 0x11;

const ICMP_TYPE_ECHO_REPLY: u8 = 0x00;
const ICMP_TYPE_ECHO_REQUEST: u8 = 0x08;

#[inline]
pub const fn ip4(a: u8, b: u8, c: u8, d: u8) -> u32 {
    (a as u32) | ((b as u32) << 8) | ((c as u32) << 16) | ((d as u32) << 24)
}

#[repr(C, packed)]
struct EthernetHeader {
    dest_mac: [u8; 6],
    src_mac: [u8; 6],
    ethertype: u16,
}

#[repr(C, packed)]
struct ArpPacket {
    hw_type: u16,
    proto_type: u16,
    hw_len: u8,
    proto_len: u8,
    opcode: u16,
    src_mac: [u8; 6],
    src_ip: u32,
    target_mac: [u8; 6],
    target_ip: u32,
}

#[repr(C, packed)]
struct Ipv4Header {
    version_ihl: u8,
    tos: u8,
    total_length: u16,
    id: u16,
    flags_fragment: u16,
    ttl: u8,
    protocol: u8,
    checksum: u16,
    src_ip: u32,
    dest_ip: u32,
}

#[repr(C, packed)]
struct IcmpHeader {
    kind: u8,
    code: u8,
    checksum: u16,
    id: u16,
    sequence: u16,
}

#[repr(C, packed)]
struct UdpHeader {
    src_port: u16,
    dest_port: u16,
    length: u16,
    checksum: u16,
}

pub struct NetConfig {
    pub my_ip: u32,
    pub gateway_ip: u32,
    pub subnet_mask: u32,
    pub dns_ip: u32,
    pub gateway_mac: [u8; 6],
    pub has_gateway_mac: bool,
    pub dhcp_configured: bool,
    pub is_wifi_bridge: bool,
    pub wifi_ssid: &'static str,
    pub ping_seq: u16,
    pub last_ping_replied: bool,
    pub last_ping_time_ms: u32,
    pub last_dns_ip: u32,
    pub last_dns_resolved: bool,
}

pub static mut NET: NetConfig = NetConfig {
    my_ip: ip4(10, 0, 2, 15),
    gateway_ip: ip4(10, 0, 2, 2),
    subnet_mask: ip4(255, 255, 255, 0),
    dns_ip: ip4(10, 0, 2, 3),
    gateway_mac: [0x52, 0x54, 0x00, 0x12, 0x35, 0x02],
    has_gateway_mac: true,
    dhcp_configured: true,
    is_wifi_bridge: true,
    wifi_ssid: "Host-WiFi (Bridged)",
    ping_seq: 1,
    last_ping_replied: false,
    last_ping_time_ms: 0,
    last_dns_ip: 0,
    last_dns_resolved: false,
};

fn ip_checksum(data: &[u8]) -> u16 {
    let mut acc: u32 = 0;
    let mut i = 0;
    while i + 1 < data.len() {
        let w = u16::from_le_bytes([data[i], data[i + 1]]) as u32;
        acc += w;
        i += 2;
    }
    if i < data.len() {
        acc += data[i] as u32;
    }
    while (acc >> 16) != 0 {
        acc = (acc & 0xFFFF) + (acc >> 16);
    }
    !(acc as u16)
}

pub fn ip_to_string(ip: u32) -> String {
    let b = ip.to_le_bytes();
    format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3])
}

pub fn str_to_ip(s: &str) -> u32 {
    let mut parts = [0u8; 4];
    let mut idx = 0usize;
    for b in s.bytes() {
        if b == b'.' {
            idx += 1;
            if idx >= 4 {
                break;
            }
        } else if b.is_ascii_digit() {
            parts[idx] = parts[idx].saturating_mul(10).saturating_add(b - b'0');
        } else if b != b' ' {
            break;
        }
    }
    ip4(parts[0], parts[1], parts[2], parts[3])
}

pub fn init() {
    unsafe {
        NET.my_ip = ip4(10, 0, 2, 15);
        NET.gateway_ip = ip4(10, 0, 2, 2);
        NET.subnet_mask = ip4(255, 255, 255, 0);
        NET.dns_ip = ip4(10, 0, 2, 3);
        NET.gateway_mac = [0x52, 0x54, 0x00, 0x12, 0x35, 0x02];
        NET.has_gateway_mac = true;
        NET.dhcp_configured = true;
        NET.is_wifi_bridge = true;
        NET.wifi_ssid = "Host-WiFi (Bridged)";
        NET.ping_seq = 1;
        NET.last_ping_replied = false;
        NET.last_ping_time_ms = 0;
        NET.last_dns_ip = 0;
        NET.last_dns_resolved = false;
    }
}

pub fn send_arp_request(target_ip: u32) {
    let mut pkt = [0u8; 42];
    let mac = e1000::mac();
    let my_ip = unsafe { NET.my_ip };

    unsafe {
        let eth = &mut *(pkt.as_mut_ptr() as *mut EthernetHeader);
        eth.dest_mac = [0xFF; 6];
        eth.src_mac = mac;
        eth.ethertype = ETHERTYPE_ARP.to_be();

        let arp = &mut *(pkt.as_mut_ptr().add(14) as *mut ArpPacket);
        arp.hw_type = 1u16.to_be();
        arp.proto_type = ETHERTYPE_IPV4.to_be();
        arp.hw_len = 6;
        arp.proto_len = 4;
        arp.opcode = 1u16.to_be();
        arp.src_mac = mac;
        arp.src_ip = my_ip;
        arp.target_mac = [0; 6];
        arp.target_ip = target_ip;
    }
    e1000::send_packet(&pkt);
}

pub fn send_ipv4_with_mac(dest_mac: [u8; 6], src_ip: u32, dest_ip: u32, proto: u8, payload: &[u8]) {
    let total_len = 14 + 20 + payload.len();
    let mut pkt = vec![0u8; total_len];
    let mac = e1000::mac();

    unsafe {
        let eth = &mut *(pkt.as_mut_ptr() as *mut EthernetHeader);
        eth.dest_mac = dest_mac;
        eth.src_mac = mac;
        eth.ethertype = ETHERTYPE_IPV4.to_be();

        let ip = &mut *(pkt.as_mut_ptr().add(14) as *mut Ipv4Header);
        ip.version_ihl = (4 << 4) | 5;
        ip.tos = 0;
        ip.total_length = ((20 + payload.len()) as u16).to_be();
        ip.id = 1u16.to_be();
        ip.flags_fragment = 0x4000u16.to_be();
        ip.ttl = 64;
        ip.protocol = proto;
        ip.checksum = 0;
        ip.src_ip = src_ip;
        ip.dest_ip = dest_ip;

        let csum = ip_checksum(&pkt[14..34]);
        let ip2 = &mut *(pkt.as_mut_ptr().add(14) as *mut Ipv4Header);
        ip2.checksum = csum;
    }

    pkt[34..].copy_from_slice(payload);
    e1000::send_packet(&pkt);
}

pub fn send_ipv4(dest_ip: u32, proto: u8, payload: &[u8]) {
    unsafe {
        send_ipv4_with_mac(NET.gateway_mac, NET.my_ip, dest_ip, proto, payload);
    }
}

pub fn send_udp(dest_ip: u32, src_port: u16, dest_port: u16, payload: &[u8], broadcast: bool) {
    let udp_len = 8 + payload.len();
    let mut buf = vec![0u8; udp_len];
    unsafe {
        let udp = &mut *(buf.as_mut_ptr() as *mut UdpHeader);
        udp.src_port = src_port.to_be();
        udp.dest_port = dest_port.to_be();
        udp.length = (udp_len as u16).to_be();
        udp.checksum = 0;
    }
    buf[8..].copy_from_slice(payload);
    if broadcast {
        send_ipv4_with_mac([0xFF; 6], 0, 0xFFFF_FFFF, IP_PROTO_UDP, &buf);
    } else {
        send_ipv4(dest_ip, IP_PROTO_UDP, &buf);
    }
}

pub fn send_ping(dest_ip: u32) {
    let mut icmp_bytes = [0u8; 8];
    unsafe {
        let seq = NET.ping_seq;
        NET.ping_seq = NET.ping_seq.wrapping_add(1);
        let icmp = &mut *(icmp_bytes.as_mut_ptr() as *mut IcmpHeader);
        icmp.kind = ICMP_TYPE_ECHO_REQUEST;
        icmp.code = 0;
        icmp.checksum = 0;
        icmp.id = 0x1337u16.to_be();
        icmp.sequence = seq.to_be();
        let csum = ip_checksum(&icmp_bytes);
        let icmp2 = &mut *(icmp_bytes.as_mut_ptr() as *mut IcmpHeader);
        icmp2.checksum = csum;

        NET.last_ping_replied = false;
        NET.last_ping_time_ms = timer::ticks() * 10;
    }
    send_ipv4(dest_ip, IP_PROTO_ICMP, &icmp_bytes);
}

pub fn dhcp_discover() {
    let mut dhcp = [0u8; 300];
    let mac = e1000::mac();
    dhcp[0] = 1;
    dhcp[1] = 1;
    dhcp[2] = 6;
    dhcp[4..8].copy_from_slice(&0x4C4F_4849u32.to_be_bytes());
    dhcp[28..34].copy_from_slice(&mac);
    dhcp[236..240].copy_from_slice(&[99, 130, 83, 99]);
    dhcp[240] = 53;
    dhcp[241] = 1;
    dhcp[242] = 1;
    dhcp[243] = 255;
    send_udp(0xFFFF_FFFF, 68, 67, &dhcp, true);
}

pub fn dns_query(domain: &str) {
    let mut pkt = vec![0u8; 12 + domain.len() + 2 + 4];
    pkt[0..2].copy_from_slice(&0xCAFEu16.to_be_bytes());
    pkt[2..4].copy_from_slice(&0x0100u16.to_be_bytes());
    pkt[4..6].copy_from_slice(&1u16.to_be_bytes());

    let mut pos = 12usize;
    for label in domain.split('.') {
        if label.is_empty() || pos + 1 + label.len() >= pkt.len() - 4 {
            continue;
        }
        pkt[pos] = label.len() as u8;
        pos += 1;
        pkt[pos..pos + label.len()].copy_from_slice(label.as_bytes());
        pos += label.len();
    }
    pkt[pos] = 0;
    pos += 1;
    pkt[pos..pos + 2].copy_from_slice(&1u16.to_be_bytes());
    pos += 2;
    pkt[pos..pos + 2].copy_from_slice(&1u16.to_be_bytes());
    pos += 2;

    unsafe {
        NET.last_dns_resolved = false;
        send_udp(NET.dns_ip, 53000, 53, &pkt[..pos], false);
    }
}

pub fn poll() {
    let mut buffer = [0u8; 2048];
    let len = e1000::receive_packet(&mut buffer);
    if len < 14 {
        return;
    }

    let ethertype = u16::from_be_bytes([buffer[12], buffer[13]]);
    if ethertype == ETHERTYPE_ARP && len >= 42 {
        let opcode = u16::from_be_bytes([buffer[20], buffer[21]]);
        let target_ip = u32::from_le_bytes([buffer[38], buffer[39], buffer[40], buffer[41]]);
        let src_ip = u32::from_le_bytes([buffer[28], buffer[29], buffer[30], buffer[31]]);
        let mut src_mac = [0u8; 6];
        src_mac.copy_from_slice(&buffer[6..12]);

        unsafe {
            if opcode == 1 && target_ip == NET.my_ip {
                let mut reply = [0u8; 42];
                let my_mac = e1000::mac();
                let r_eth = &mut *(reply.as_mut_ptr() as *mut EthernetHeader);
                r_eth.dest_mac = src_mac;
                r_eth.src_mac = my_mac;
                r_eth.ethertype = ETHERTYPE_ARP.to_be();

                let r_arp = &mut *(reply.as_mut_ptr().add(14) as *mut ArpPacket);
                r_arp.hw_type = 1u16.to_be();
                r_arp.proto_type = ETHERTYPE_IPV4.to_be();
                r_arp.hw_len = 6;
                r_arp.proto_len = 4;
                r_arp.opcode = 2u16.to_be();
                r_arp.src_mac = my_mac;
                r_arp.src_ip = NET.my_ip;
                r_arp.target_mac = src_mac;
                r_arp.target_ip = src_ip;
                e1000::send_packet(&reply);
            } else if opcode == 2 && src_ip == NET.gateway_ip {
                NET.gateway_mac.copy_from_slice(&buffer[22..28]);
                NET.has_gateway_mac = true;
            }
        }
    } else if ethertype == ETHERTYPE_IPV4 && len >= 34 {
        let ihl = ((buffer[14] & 0x0F) as usize) * 4;
        let proto = buffer[23];
        let total_len = u16::from_be_bytes([buffer[16], buffer[17]]) as usize;
        let ip_src = u32::from_le_bytes([buffer[26], buffer[27], buffer[28], buffer[29]]);

        let pay_start = 14 + ihl;
        if pay_start >= len {
            return;
        }
        let pay_end = (14 + total_len).min(len);

        if proto == IP_PROTO_ICMP && pay_start + 8 <= pay_end {
            let icmp_type = buffer[pay_start];
            if icmp_type == ICMP_TYPE_ECHO_REPLY {
                unsafe {
                    NET.last_ping_replied = true;
                    NET.last_ping_time_ms = (timer::ticks() * 10).saturating_sub(NET.last_ping_time_ms);
                }
            } else if icmp_type == ICMP_TYPE_ECHO_REQUEST {
                let mut reply = buffer[pay_start..pay_end].to_vec();
                reply[0] = ICMP_TYPE_ECHO_REPLY;
                reply[2] = 0;
                reply[3] = 0;
                let csum = ip_checksum(&reply);
                reply[2..4].copy_from_slice(&csum.to_le_bytes());
                send_ipv4(ip_src, IP_PROTO_ICMP, &reply);
            }
        } else if proto == IP_PROTO_UDP && pay_start + 8 <= pay_end {
            let src_port = u16::from_be_bytes([buffer[pay_start], buffer[pay_start + 1]]);
            let udp_pay = &buffer[pay_start + 8..pay_end];
            if src_port == 67 && udp_pay.len() >= 240 && udp_pay[0] == 2 {
                let yiaddr = u32::from_le_bytes([udp_pay[16], udp_pay[17], udp_pay[18], udp_pay[19]]);
                if yiaddr != 0 {
                    unsafe {
                        NET.my_ip = yiaddr;
                        NET.dhcp_configured = true;
                    }
                }
            } else if src_port == 53 && udp_pay.len() >= 16 {
                let ancount = u16::from_be_bytes([udp_pay[6], udp_pay[7]]);
                if ancount > 0 && udp_pay.len() >= 16 {
                    let n = udp_pay.len();
                    unsafe {
                        NET.last_dns_ip = ip4(udp_pay[n - 4], udp_pay[n - 3], udp_pay[n - 2], udp_pay[n - 1]);
                        NET.last_dns_resolved = true;
                    }
                }
            }
        }
    }
}
