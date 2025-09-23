use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;


fn handle_client(mut stream: TcpStream, address: String) {
println!("Connection from {}", address);


let mut buffer = [0u8; 1024];
match stream.read(&mut buffer) {
Ok(size) if size > 0 => {
let data = String::from_utf8_lossy(&buffer[..size]).trim().to_string();
println!("Received: {}", data);


if data.starts_with("new_instance") {
// Send "0" followed by null terminator
if let Err(e) = stream.write_all(b"0") {
eprintln!("Error sending response: {}", e);
}
if let Err(e) = stream.write_all(b"\0") {
eprintln!("Error sending null terminator: {}", e);
}
println!("Sent response: 0");
}


// Sleep like in the Python code
thread::sleep(Duration::from_secs(1));
}
Ok(_) => {
println!("Empty message from client {}", address);
}
Err(e) => {
eprintln!("Error reading from client {}: {}", address, e);
}
}


// Stream will be closed when dropped
println!("Connection with {} closed", address);
}


fn start_coordination_server() -> std::io::Result<()> {
let listener = TcpListener::bind("127.0.0.1:8080")?;
println!("Coordination server listening on 127.0.0.1:8080");


for stream in listener.incoming() {
match stream {
Ok(stream) => {
let address = stream
.peer_addr()
.map(|addr| addr.to_string())
.unwrap_or_else(|_| "unknown".to_string());


thread::spawn(move || {
handle_client(stream, address);
});
}
Err(e) => {
eprintln!("Server error: {}", e);
break;
}
}
}


Ok(())
}


fn main() {
if let Err(e) = start_coordination_server() {
eprintln!("Failed to start server: {}", e);
}
}