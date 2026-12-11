use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use smoltcp::iface::{Config, Interface, SocketSet};
use smoltcp::socket::{tcp, udp};
use smoltcp::time::Instant as SmolInstant;
use smoltcp::wire::{HardwareAddress, IpCidr, Ipv4Address};
use wgproxyrs::stack::PacketDevice;
use wgproxyrs::tunnel::{UdpTransport, WgTunnel};

pub(super) const PEER_IP: Ipv4Addr = Ipv4Addr::new(10, 0, 0, 1);
pub(super) const ECHO_PORT: u16 = 7777;

fn get_smol_now(epoch: Instant) -> SmolInstant {
    SmolInstant::from_millis(i64::try_from(epoch.elapsed().as_millis()).unwrap())
}

pub(super) fn spawn_peer(
    peer_private: [u8; 32],
    client_public: [u8; 32],
    bind: SocketAddr,
    client: SocketAddr,
    stop: Arc<AtomicBool>,
) -> JoinHandle<()> {
    let transport = UdpTransport::new(bind, client).unwrap();
    std::thread::spawn(move || {
        let epoch = Instant::now();
        let mut tunn = WgTunnel::new(peer_private, client_public, None, None, Box::new(transport));
        let mut device = PacketDevice::with_mtu(1280);
        let mut iface = Interface::new(
            Config::new(HardwareAddress::Ip),
            &mut device,
            get_smol_now(epoch),
        );
        iface.update_ip_addrs(|addrs| {
            addrs.push(IpCidr::new(PEER_IP.into(), 32)).unwrap();
        });
        iface
            .routes_mut()
            .add_default_ipv4_route(Ipv4Address::UNSPECIFIED)
            .unwrap();
        let mut sockets = SocketSet::new(Vec::new());
        let mut echo = tcp::Socket::new(
            tcp::SocketBuffer::new(vec![0; 8192]),
            tcp::SocketBuffer::new(vec![0; 8192]),
        );
        echo.listen(ECHO_PORT).unwrap();
        let echo = sockets.add(echo);
        let mut dns = udp::Socket::new(
            udp::PacketBuffer::new(vec![udp::PacketMetadata::EMPTY; 8], vec![0; 4096]),
            udp::PacketBuffer::new(vec![udp::PacketMetadata::EMPTY; 8], vec![0; 4096]),
        );
        dns.bind(53).unwrap();
        let dns = sockets.add(dns);
        let mut inbound = Vec::new();
        while !stop.load(Ordering::Relaxed) {
            inbound.clear();
            tunn.poll(&mut inbound);
            for packet in std::mem::take(&mut inbound) {
                device.push_rx(packet);
            }
            iface.poll(get_smol_now(epoch), &mut device, &mut sockets);
            for packet in device.drain_tx() {
                tunn.encapsulate_ip(&packet);
            }
            let sock = sockets.get_mut::<tcp::Socket<'_>>(echo);
            let mut buf = [0u8; 4096];
            if sock.can_recv() && sock.can_send() {
                let n = sock.recv_slice(&mut buf).unwrap();
                sock.send_slice(&buf[..n]).unwrap();
            }
            let sock = sockets.get_mut::<udp::Socket<'_>>(dns);
            if let Ok((query, meta)) = sock.recv() {
                let endpoint = meta.endpoint;
                if let Some(answer) = build_dns_answer(query) {
                    sock.send_slice(&answer, endpoint).unwrap();
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    })
}

fn build_dns_answer(query: &[u8]) -> Option<Vec<u8>> {
    let mut pos = 12;
    while let Some(&len) = query.get(pos) {
        pos += 1 + usize::from(len);
        if len == 0 {
            break;
        }
    }
    let mut answer = query.get(..2)?.to_vec();
    answer.extend_from_slice(&[0x81, 0x80, 0, 1, 0, 1, 0, 0, 0, 0]);
    answer.extend_from_slice(query.get(12..pos + 4)?);
    answer.extend_from_slice(&[0xC0, 0x0C, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4]);
    answer.extend_from_slice(&PEER_IP.octets());
    Some(answer)
}
