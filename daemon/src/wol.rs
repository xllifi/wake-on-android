use std::io;
use std::net::{SocketAddr, UdpSocket};

pub fn send_magic_packet(mac: [u8; 6], dest: SocketAddr) -> io::Result<()> {
    let mut packet = [0u8; 102];
    packet[..6].fill(0xFF);
    for chunk in packet[6..].chunks_exact_mut(6) {
        chunk.copy_from_slice(&mac);
    }

    let bind_addr = if dest.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    let socket = UdpSocket::bind(bind_addr)?;
    socket.set_broadcast(true)?;
    socket.send_to(&packet, dest)?;
    Ok(())
}
