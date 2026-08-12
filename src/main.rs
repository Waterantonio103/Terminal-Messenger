#![allow(unused)]

// mod client_ui;
mod msg_methods;

use std::{
    env, fs::TryLockError::Error, io::{self, BufRead, BufReader, Read, Write}, net::{TcpListener, TcpStream}, sync::{Arc, Mutex}, thread,
};

use crate::msg_methods::*;

fn handle_client(mut stream : TcpStream, server : Arc<Server>) {
    let peer_addr: String = stream
        .peer_addr()
        .map_or_else(|_| "unknown".to_string(), |addr| addr.to_string());

    let sender_addr = stream.peer_addr().expect("Failed to pull peer address");
    let mut reader = BufReader::new(stream);

    println!("Handling connection from : {peer_addr}");

    let mut buffer = [0;1024];

    loop {
        let mut message = String::new();
        let bytes = reader.read_line(&mut message);

        match bytes {
            Ok(bytes) => {
                if bytes == 0 {
                    break;
                }

                let message = message.trim_end_matches(['\r','\n']);
                server.handle_message(message, &sender_addr);
            },
            Err(e) => {
                eprintln!("Unable to read from {peer_addr}: {e}");
                break;
            }
        }
    }

    server.clients
        .lock()
        .unwrap()
        .retain(|client| client.peer_addr().ok() != Some(sender_addr));

    println!("Connection finished for client: {peer_addr}");
}

fn main() {
    let addr = env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:7878".to_string());

    let clients : Arc<Mutex<Vec<TcpStream>>> = Arc::new(Mutex::new(Vec::new()));
    let server: Arc<Server> = Arc::new(Server {
        clients : Arc::clone(&clients),
    });

    let listener = TcpListener::bind(&addr)
        .expect("Failed to bind to address");

    println!("Server listening on {addr}");

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let server = Arc::clone(&server);

                let mut clients = clients.lock().unwrap();
                clients.push(stream.try_clone().unwrap());

                thread::spawn(move || {
                    handle_client(stream, server);
                });
            },
            Err(e) => {
                eprintln!("Failed to accept connection : {e}");
            },
        }
    }
}
