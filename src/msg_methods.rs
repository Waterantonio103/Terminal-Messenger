#![allow(unused)]

use std::{
    sync::{Arc, Mutex},
    io::{self, Write},
};

pub struct Server {
    pub clients : Arc<Mutex<Vec<std::net::TcpStream>>>,
}

impl Server {
    pub fn handle_message(&self, message : &str, sender_addr : &std::net::SocketAddr) {
        self.send_message(message, *sender_addr);
    }

    pub fn send_message(&self, message : &str, sender_addr : std::net::SocketAddr) {
        let mut clients = self.clients.lock().unwrap();

        clients.retain_mut(|client| {
            match client.peer_addr() {
                // Keep the sender, but don't echo through the server.
                Ok(addr) if addr == sender_addr => true,

                // Send to another client and remove it if writing fails.
                Ok(_) => writeln!(client, "{sender_addr}|{message}").is_ok(),

                // Remove invalid connections.
                Err(_) => false,
            }
        });
    }
}