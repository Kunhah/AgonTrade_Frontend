use std::env;

#[path = "../passwords.rs"]
mod passwords;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let password = env::args()
        .nth(1)
        .ok_or("usage: password_hash <password>")?;
    let hash = passwords::hash_password(&password)?;
    println!("{hash}");
    Ok(())
}
