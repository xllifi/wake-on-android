use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};

pub fn send_magic_packet(
    mac: [u8; 6],
    dest: SocketAddr,
    bind_ip: Option<IpAddr>,
) -> io::Result<()> {
    let mut packet = [0u8; 102];
    packet[..6].fill(0xFF);
    for chunk in packet[6..].chunks_exact_mut(6) {
        chunk.copy_from_slice(&mac);
    }

    let local_ip = bind_ip.unwrap_or_else(|| {
        if dest.is_ipv4() {
            IpAddr::V4(Ipv4Addr::UNSPECIFIED)
        } else {
            IpAddr::V6(Ipv6Addr::UNSPECIFIED)
        }
    });
    let socket = UdpSocket::bind(SocketAddr::new(local_ip, 0))?;
    socket.set_broadcast(true)?;
    socket.send_to(&packet, dest)?;
    Ok(())
}
